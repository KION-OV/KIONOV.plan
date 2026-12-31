//! Fachaufträge für thermische Zonen. Fenster und KI-Agent verwenden denselben
//! [`Auftrag`]. Er wird vollständig geprüft, bevor der Projektstand wechselt,
//! und ist ein Schritt im Verlauf (Strg+Z).
//!
//! Die Konditionierung gilt auch in Heizlast und Analyse. Beide Stellen
//! schreibt der Auftrag im selben Schritt mit. Den Heizsollwert einer Zone
//! führt allein die Heizlast an den Räumen.
use super::vorschlag::{raumangaben, vorschlagen};
use super::{kennung, zahl, Innenlast, Konditionierung, Zone, R};
use crate::analyse::raumhuelle::Raumhuelle;
use crate::app::Plan;
use crate::detail::Book;
use crate::einheiten::{orte, Ort, Raumbezug};
use crate::heizlast::{Groesse, Quelle};
use crate::kern::Doc;
use crate::raumdaten::auftrag::Bezug;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Bildet Zonen für alle Räume, die noch keine haben.
    VorschlagUebernehmen,
    /// Neue Zone. Räume aus anderen Zonen wechseln hierher.
    Anlegen {
        name: String,
        konditionierung: Konditionierung,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        raeume: Vec<Raumbezug>,
    },
    /// Was fehlt, bleibt unverändert.
    Aendern {
        zone: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        konditionierung: Option<Konditionierung>,
    },
    /// Räume, Sollwerte und innere Lasten bleiben im Projekt.
    Entfernen { zone: u32 },
    Zuordnen { zone: u32, raeume: Vec<Raumbezug> },
    Loesen { raeume: Vec<Raumbezug> },
    /// Raumtemperatur in °C für alle Räume der Zone, gespeichert in der
    /// Heizlast.
    Heizsollwert { zone: u32, wert: f64, quelle: Quelle },
    /// Raumtemperatur in °C bei Kühlung.
    Kuehlsollwert { zone: u32, wert: f64, quelle: Quelle },
    /// Innere Last eines Raums in W, Personen, Geräte und Licht zusammen.
    InnereLast { raum: Raumbezug, wert: f64, quelle: Quelle },
    /// Die innere Last des Raums ist danach wieder offen.
    InnereLastEntfernen { raum: Raumbezug },
    /// Farben im Grundriss und in 3D auch ohne das Fenster zeigen.
    Anzeigen { sichtbar: bool },
}

/// Schlüssel eines Raums, der im Modell auch fehlen darf.
fn key_von(d: &Doc, b: &Book, r: &Raumbezug) -> R<String> {
    match &r.raum {
        Bezug::Schluessel(k) => Ok(k.clone()),
        _ => Ok(orte(d, &mut b.clone(), std::slice::from_ref(r))?.remove(0).key),
    }
}

fn fehlt(id: u32) -> String {
    format!("Die thermische Zone {} gibt es nicht.", kennung(id))
}
fn zone(b: &mut Book, id: u32) -> R<&mut Zone> {
    b.zonen.liste.get_mut(&id).ok_or_else(|| fehlt(id))
}
fn zuordnen(b: &mut Book, id: u32, orte: Vec<Ort>) -> R<()> {
    zone(b, id)?;
    for o in orte {
        for z in b.zonen.liste.values_mut() {
            z.raeume.remove(&o.key);
        }
        zone(b, id)?.raeume.insert(o.key, o.label);
    }
    Ok(())
}
fn neue_zone(b: &mut Book, name: &str, konditionierung: Konditionierung) -> R<u32> {
    let id = b.zonen.vergeben.checked_add(1).ok_or("Keine freie Kennung mehr.")?;
    b.zonen.vergeben = id;
    let raeume = BTreeMap::new();
    b.zonen.liste.insert(id, Zone { id, name: name.trim().to_owned(), konditionierung, kuehlsoll: None, raeume });
    Ok(id)
}
/// Heizlast und Analyse sagen zu jedem Raum einer Zone dasselbe wie die Zone.
fn beheizung_schreiben(b: &mut Book) {
    let Book { zonen, heizung, analysis, .. } = b;
    for z in zonen.liste.values() {
        let kalt = !z.konditionierung.beheizt();
        for (key, name) in &z.raeume {
            heizung.unbeheizt_setzen(key, name, kalt);
            if analysis.unbeheizt(key) != kalt {
                analysis.unbeheizt_setzen(key, kalt);
            }
        }
    }
}
fn vorschlag(d: &Doc, b: &mut Book) -> R<String> {
    let angaben = raumangaben(&Raumhuelle::fuer_zonen(d, b), b);
    if angaben.is_empty() {
        return Err("Im Projekt gibt es noch keinen geschlossenen Raum.".into());
    }
    let vorgaben = vorschlagen(b, &angaben, |key| b.zonen.zone_von(key).is_none());
    if vorgaben.is_empty() {
        return Err("Alle Räume gehören schon zu einer thermischen Zone.".into());
    }
    let mut n = 0;
    for v in vorgaben {
        let raeume: Vec<Raumbezug> =
            v.raeume.iter().map(|r| Raumbezug::schluessel(angaben[*r].ix, &angaben[*r].key)).collect();
        n += raeume.len();
        let orte = orte(d, b, &raeume)?;
        // Eine gleichnamige Zone mit derselben Konditionierung nimmt sie auf.
        let gleich = |name: &str| b.zonen.liste.values().find(|z| z.name.to_lowercase() == name.to_lowercase());
        let id = match gleich(&v.name).map(|z| (z.id, z.konditionierung == v.konditionierung)) {
            Some((id, true)) => id,
            Some(_) => {
                let frei = (2..).map(|i| format!("{} {i}", v.name)).find(|t| gleich(t).is_none());
                let name = frei.ok_or("Kein freier Name mehr.")?;
                neue_zone(b, &name, v.konditionierung)?
            }
            None => neue_zone(b, &v.name, v.konditionierung)?,
        };
        zuordnen(b, id, orte)?;
    }
    Ok(format!(
        "{} auf {} verteilt",
        crate::text::anzahl(n, "Raum", "Räume"),
        crate::text::anzahl(b.zonen.liste.len(), "thermische Zone", "thermische Zonen")
    ))
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Zonenauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt: der neue Projektstand und die
    /// Meldung.
    pub fn anwenden(&self, d: &Doc, book: &Book) -> R<(Book, String)> {
        let mut b = book.clone();
        let text = match self {
            Self::VorschlagUebernehmen => vorschlag(d, &mut b)?,
            Self::Anlegen { name, konditionierung, raeume } => {
                let id = neue_zone(&mut b, name, *konditionierung)?;
                if !raeume.is_empty() {
                    let orte = orte(d, &mut b, raeume)?;
                    zuordnen(&mut b, id, orte)?;
                }
                format!("Thermische Zone {} angelegt", name.trim())
            }
            Self::Aendern { zone: id, name, konditionierung } => {
                let z = zone(&mut b, *id)?;
                if let Some(n) = name {
                    z.name = n.trim().to_owned();
                }
                z.konditionierung = konditionierung.unwrap_or(z.konditionierung);
                if !z.konditionierung.gekuehlt() {
                    z.kuehlsoll = None;
                }
                format!("Thermische Zone {} geändert", z.name)
            }
            Self::Entfernen { zone: id } => {
                let z = b.zonen.liste.remove(id).ok_or_else(|| fehlt(*id))?;
                format!("Thermische Zone {} aufgelöst, die Räume bleiben", z.name)
            }
            Self::Zuordnen { zone: id, raeume } => {
                zone(&mut b, *id)?;
                let orte = orte(d, &mut b, raeume)?;
                let n = crate::text::anzahl(orte.len(), "Raum", "Räume");
                zuordnen(&mut b, *id, orte)?;
                format!("{n} der Zone {} zugeordnet", zone(&mut b, *id)?.name)
            }
            Self::Loesen { raeume } => {
                if raeume.is_empty() {
                    return Err("Mindestens einen Raum angeben.".into());
                }
                for r in raeume {
                    let key = key_von(d, book, r)?;
                    if !b.zonen.liste.values_mut().any(|z| z.raeume.remove(&key).is_some()) {
                        return Err("Dieser Raum gehört zu keiner thermischen Zone.".into());
                    }
                }
                format!("{} aus der Zone gelöst", crate::text::anzahl(raeume.len(), "Raum", "Räume"))
            }
            Self::Heizsollwert { zone: id, wert, quelle } => {
                let z = zone(&mut b, *id)?.clone();
                if !z.konditionierung.beheizt() {
                    return Err(format!("Die Zone {} ist unbeheizt und hat keinen Heizsollwert.", z.name));
                }
                // Verschwundene Räume bekommen keine neue Angabe.
                let da: Vec<_> = z.raeume.iter().filter(|(k, _)| b.rooms.im_modell(k)).collect();
                if da.is_empty() {
                    return Err(format!("Die Zone {} hat keinen Raum im Modell.", z.name));
                }
                b.heizung.temperatur_setzen(da.into_iter(), *wert, quelle)?;
                format!("Heizsollwert {} °C für die Zone {}", super::vorschlag::grad(*wert), z.name)
            }
            Self::Kuehlsollwert { zone: id, wert, quelle } => {
                if !zone(&mut b, *id)?.konditionierung.gekuehlt() {
                    return Err("Zuerst die Zone auf „Beheizt und gekühlt“ stellen.".into());
                }
                let k = b.zonen.kennwert(Some(Groesse::Raumtemperatur), *wert, quelle)?;
                let z = zone(&mut b, *id)?;
                z.kuehlsoll = Some(k);
                format!("Kühlsollwert {} °C für die Zone {}", super::vorschlag::grad(*wert), z.name)
            }
            Self::InnereLast { raum, wert, quelle } => {
                let ort = orte(d, &mut b, std::slice::from_ref(raum))?.remove(0);
                let text = format!("Innere Last {} W im Raum {}", zahl(*wert, 0), ort.label);
                last_setzen(&mut b, ort, *wert, quelle)?;
                text
            }
            Self::InnereLastEntfernen { raum } => {
                let key = key_von(d, book, raum)?;
                let l = b.zonen.lasten.remove(&key).ok_or("Für diesen Raum ist keine innere Last eingegeben.")?;
                format!("Innere Last im Raum {} entfernt", l.name)
            }
            Self::Anzeigen { sichtbar } => {
                b.zonen.sichtbar = *sichtbar;
                format!("Thermische Zonen im Plan {}", if *sichtbar { "eingeblendet" } else { "ausgeblendet" })
            }
        };
        beheizung_schreiben(&mut b);
        b.zonen.pruefe()?;
        b.heizung.pruefe()?;
        if b.zonen == book.zonen && b.heizung == book.heizung {
            return Err("Der Auftrag ändert nichts.".into());
        }
        Ok((b, text))
    }

    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let (book, text) = self.anwenden(&p.doc, &p.book)?;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}

fn last_setzen(b: &mut Book, ort: Ort, wert: f64, quelle: &Quelle) -> R<()> {
    let last = b.zonen.kennwert(None, wert, quelle)?;
    b.zonen.lasten.insert(ort.key, Innenlast { name: ort.label, last });
    Ok(())
}

/// Die Maske legt genau einen Wert für die gewählten Raumkennungen fest.
/// Auch bei einem Fehler am letzten Raum bleibt das Original unverändert.
pub(super) fn profil(
    d: &Doc, book: &Book, raeume: &[Raumbezug], temperatur: bool, wert: f64, quelle: &Quelle,
) -> R<Book> {
    let mut b = book.clone();
    let orte = orte(d, &mut b, raeume)?;
    if temperatur {
        if let Some(o) = orte.iter().find(|o| b.heizung.unbeheizt(&o.key)) {
            return Err(format!("{} ist unbeheizt.", o.label));
        }
        b.heizung.temperatur_setzen(orte.iter().map(|o| (&o.key, &o.label)), wert, quelle)?;
    } else {
        for ort in orte {
            last_setzen(&mut b, ort, wert, quelle)?;
        }
    }
    beheizung_schreiben(&mut b);
    b.zonen.pruefe()?;
    b.heizung.pruefe()?;
    Ok(b)
}
