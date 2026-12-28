//! Fachaufträge für Nutzungseinheiten. Fenster und KI-Agent verwenden
//! denselben [`Auftrag`]. Er wird vollständig geprüft, bevor der Projektstand
//! wechselt, und ist ein Schritt im Verlauf (Strg+Z).
use super::profil::{eingebaut, Beleg, Posten, Profil, Profilart, Regel};
use super::{Einheit, Flaechenart, Freiart, Freiflaeche, Nutzung, Raumart, Wohnart, R};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Doc;
use crate::raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Ein Raum in einem Geschoss, von unten ab 0 gezählt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Raumbezug {
    pub geschoss: usize,
    pub raum: Bezug,
}
impl Raumbezug {
    pub fn schluessel(geschoss: usize, key: &str) -> Self {
        Self { geschoss, raum: Bezug::Schluessel(key.to_owned()) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Neue Einheit. Räume aus anderen Einheiten wechseln hierher.
    Anlegen {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        nummer: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
        nutzung: Nutzung,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        lage: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        raeume: Vec<Raumbezug>,
    },
    /// Was fehlt, bleibt unverändert.
    Aendern {
        einheit: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nummer: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nutzung: Option<Nutzung>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lage: Option<String>,
    },
    /// Räume und Platten bleiben im Modell.
    Entfernen { einheit: u32 },
    Zuordnen { einheit: u32, raeume: Vec<Raumbezug> },
    Loesen { raeume: Vec<Raumbezug> },
    /// Ohne Angabe gilt wieder der Vorschlag aus dem Raumnamen.
    Einstufen {
        raeume: Vec<Raumbezug>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        flaechenart: Option<Flaechenart>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wohnart: Option<Wohnart>,
    },
    /// Platte oder Rücksprung als Balkon, Terrasse oder andere Freifläche.
    Freiflaeche {
        einheit: u32,
        flaeche: String,
        art: Freiart,
        /// Eigener Anteil von 0 bis 1 statt des Profilwerts.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        anteil: Option<f64>,
    },
    FreiflaecheLoesen { flaeche: String },
    /// Wählt das Profil für seine Aufgabe, Wohnfläche oder Grundflächen.
    ProfilWaehlen { profil: String },
    /// Eigenes Profil als Kopie eines vorhandenen. Wird gleich gewählt.
    ProfilAnlegen { vorlage: String, schluessel: String, name: String, quelle: String, stand: String },
    /// Regel eines eigenen Profils. Ohne Wert ist sie offen.
    ProfilRegel {
        profil: String,
        posten: Posten,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wert: Option<f64>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        fundstelle: String,
    },
    ProfilEntfernen { profil: String },
    /// Farbigen Plan im Grundriss zeigen oder ausblenden.
    Anzeigen { sichtbar: bool },
    /// Farbigen Plan auf Planblatt, im Planbuch und im PDF ausgeben.
    Drucken { sichtbar: bool },
}

/// Gefundener Raum mit dauerhaftem Schlüssel.
struct Ort {
    key: String,
    label: String,
}

/// Sucht die Räume. Ein noch unbenannter Raum bekommt im selben Schritt seinen
/// Raumbucheintrag, damit die Zuordnung an einer dauerhaften Kennung hängt.
fn orte(d: &Doc, b: &mut Book, raeume: &[Raumbezug]) -> R<Vec<Ort>> {
    if raeume.is_empty() {
        return Err("Mindestens einen Raum angeben.".into());
    }
    let mut je_ebene: BTreeMap<usize, Vec<_>> = BTreeMap::new();
    let mut out: Vec<Ort> = Vec::new();
    let mut neu = Vec::new();
    for r in raeume {
        let anzahl = b.house.as_ref().map_or(1, |h| h.levels.len());
        if r.geschoss >= anzahl {
            return Err(format!("Das Geschoss {} gibt es nicht.", r.geschoss));
        }
        let hier = je_ebene.entry(r.geschoss).or_insert_with(|| {
            let doc = b.house.as_ref().map_or(d, |h| h.doc(d, r.geschoss));
            let gefunden = crate::raeume::erkennen(doc);
            let stempel = crate::raumdaten::stamps(b, r.geschoss, &gefunden);
            gefunden.into_iter().zip(stempel).collect()
        });
        let treffer = hier.iter().find(|(raum, s)| match &r.raum {
            Bezug::Punkt(p) => crate::teilgeschoss::innen(&raum.punkte, *p),
            Bezug::Nummer(n) => s.info.number.to_lowercase() == n.trim().to_lowercase(),
            Bezug::Schluessel(k) => s.key == *k,
        });
        let (_, s) = treffer.ok_or_else(|| {
            let wo = b.level_name(r.geschoss);
            match &r.raum {
                Bezug::Punkt(p) => format!(
                    "{wo}: Bei X {} · Y {} liegt kein geschlossener Raum.",
                    super::zahl(p.x, 2),
                    super::zahl(p.y, 2)
                ),
                Bezug::Nummer(n) => format!("{wo}: Den Raum {} gibt es nicht.", n.trim()),
                Bezug::Schluessel(_) => format!("{wo}: Der gesuchte Raum ist nicht mehr vorhanden."),
            }
        })?;
        if out.iter().any(|o| o.key == s.key) {
            return Err(format!("Der Raum {} steht doppelt im Auftrag.", s.info.label()));
        }
        if !s.custom {
            let mut a = Angabe::neu(r.geschoss, Bezug::Schluessel(s.key.clone()));
            a.nummer = Some(s.info.number.clone());
            neu.push(a);
        }
        out.push(Ort { key: s.key.clone(), label: s.info.label() });
    }
    if !neu.is_empty() {
        b.rooms = Raumauftrag::Benennen { raeume: neu }.anwenden(d, b)?.0;
    }
    Ok(out)
}

fn einheit(b: &mut Book, id: u32) -> R<&mut Einheit> {
    b.einheiten.liste.get_mut(&id).ok_or_else(|| format!("Die Nutzungseinheit NE-{id:02} gibt es nicht."))
}
fn zuordnen(b: &mut Book, id: u32, orte: Vec<Ort>) -> R<()> {
    einheit(b, id)?;
    for o in orte {
        for e in b.einheiten.liste.values_mut() {
            e.raeume.remove(&o.key);
        }
        einheit(b, id)?.raeume.insert(o.key, o.label);
    }
    Ok(())
}
fn kurz(t: &str) -> String {
    t.trim().to_owned()
}
fn anzahl(n: usize) -> String {
    if n == 1 {
        "1 Raum".into()
    } else {
        format!("{n} Räume")
    }
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Einheitenauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt: der neue Projektstand und die
    /// Meldung.
    pub fn anwenden(&self, d: &Doc, book: &Book) -> R<(Book, String)> {
        let mut b = book.clone();
        let text = match self {
            Self::Anlegen { nummer, name, nutzung, lage, raeume } => {
                let id = b.einheiten.vergeben.checked_add(1).ok_or("Keine freie Kennung mehr.")?;
                b.einheiten.vergeben = id;
                let neu = Einheit {
                    id,
                    nummer: kurz(nummer),
                    name: kurz(name),
                    nutzung: *nutzung,
                    lage: kurz(lage),
                    raeume: BTreeMap::new(),
                    freiflaechen: BTreeMap::new(),
                };
                let text = format!("Einheit {} angelegt", neu.titel());
                b.einheiten.liste.insert(id, neu);
                if !raeume.is_empty() {
                    let orte = orte(d, &mut b, raeume)?;
                    zuordnen(&mut b, id, orte)?;
                }
                text
            }
            Self::Aendern { einheit: id, nummer, name, nutzung, lage } => {
                let e = einheit(&mut b, *id)?;
                let vorher = e.titel();
                for (ziel, wert) in [(&mut e.nummer, nummer), (&mut e.name, name), (&mut e.lage, lage)] {
                    if let Some(w) = wert {
                        *ziel = kurz(w);
                    }
                }
                e.nutzung = nutzung.unwrap_or(e.nutzung);
                let nachher = e.titel();
                warmwasser_mitfuehren(&mut b, &vorher, &nachher);
                format!("Einheit {nachher} geändert")
            }
            Self::Entfernen { einheit: id } => {
                let e = b.einheiten.liste.remove(id);
                let e = e.ok_or_else(|| format!("Die Nutzungseinheit NE-{id:02} gibt es nicht."))?;
                format!("Einheit {} aufgelöst, Räume und Platten bleiben", e.titel())
            }
            Self::Zuordnen { einheit: id, raeume } => {
                einheit(&mut b, *id)?;
                let orte = orte(d, &mut b, raeume)?;
                let n = orte.len();
                zuordnen(&mut b, *id, orte)?;
                format!("{} zu {} zugeordnet", anzahl(n), einheit(&mut b, *id)?.titel())
            }
            Self::Loesen { raeume } => {
                if raeume.is_empty() {
                    return Err("Mindestens einen Raum angeben.".into());
                }
                for r in raeume {
                    // Ein Schlüssel darf auch zu einem verschwundenen Raum gehören.
                    let key = match &r.raum {
                        Bezug::Schluessel(k) => k.clone(),
                        _ => orte(d, &mut book.clone(), std::slice::from_ref(r))?.remove(0).key,
                    };
                    let weg = b.einheiten.liste.values_mut().any(|e| e.raeume.remove(&key).is_some());
                    if !weg {
                        return Err("Dieser Raum gehört zu keiner Einheit.".into());
                    }
                }
                format!("{} aus der Einheit gelöst", anzahl(raeume.len()))
            }
            Self::Einstufen { raeume, flaechenart, wohnart } => {
                let art = Raumart { flaeche: *flaechenart, wohnen: *wohnart };
                let orte = orte(d, &mut b, raeume)?;
                let n = orte.len();
                for o in orte {
                    if art == Raumart::default() {
                        b.einheiten.raumarten.remove(&o.key);
                    } else {
                        b.einheiten.raumarten.insert(o.key, art);
                    }
                }
                format!("{} eingestuft", anzahl(n))
            }
            Self::Freiflaeche { einheit: id, flaeche, art, anteil } => {
                let stand = super::rechnen(d, &b);
                let f = stand.freie.iter().find(|f| f.key == *flaeche);
                let f = f.ok_or("Diese Freifläche gibt es nicht. Zuerst eine freie Platte zeichnen.")?;
                let hoechstens = b.einheiten.profil(Profilart::Wohnflaeche).regel(Posten::from(*art)).hoechstens;
                if let (Some(a), Some(h)) = (anteil, hoechstens) {
                    if *a > h {
                        return Err(format!(
                            "{}: Das gewählte Profil lässt höchstens {} % zu.",
                            art.titel(),
                            super::zahl(h * 100., 0)
                        ));
                    }
                }
                einheit(&mut b, *id)?;
                for e in b.einheiten.liste.values_mut() {
                    e.freiflaechen.remove(flaeche);
                }
                let e = einheit(&mut b, *id)?;
                e.freiflaechen.insert(flaeche.clone(), Freiflaeche { art: *art, anteil: *anteil });
                format!("{} als {} zu {} zugeordnet", f.label, art.titel(), e.titel())
            }
            Self::FreiflaecheLoesen { flaeche } => {
                let weg = b.einheiten.liste.values_mut().any(|e| e.freiflaechen.remove(flaeche).is_some());
                if !weg {
                    return Err("Diese Freifläche gehört zu keiner Einheit.".into());
                }
                "Freifläche aus der Einheit gelöst".into()
            }
            Self::ProfilWaehlen { profil } => {
                let p = b.einheiten.finde_profil(profil).ok_or("Dieses Flächenprofil gibt es nicht.")?;
                let text = format!("{} nach {}", p.ergebnis, p.name);
                waehlen(&mut b, profil)?;
                text
            }
            Self::ProfilAnlegen { vorlage, schluessel, name, quelle, stand } => {
                let key = kurz(schluessel);
                if b.einheiten.finde_profil(&key).is_some() {
                    return Err(format!("Der Profilschlüssel {key} ist schon vergeben."));
                }
                let von = b.einheiten.finde_profil(vorlage).ok_or("Dieses Flächenprofil gibt es nicht.")?;
                let neu = Profil {
                    schluessel: key.clone(),
                    name: kurz(name),
                    quelle: kurz(quelle),
                    stand: kurz(stand),
                    ..von.clone()
                };
                neu.pruefe()?;
                let text = format!("Flächenprofil {} angelegt", neu.name);
                b.einheiten.profile.insert(key.clone(), neu);
                waehlen(&mut b, &key)?;
                text
            }
            Self::ProfilRegel { profil, posten, wert, fundstelle } => {
                let p = eigenes(&mut b, profil)?;
                let fundstelle = kurz(fundstelle);
                if wert.is_some() && fundstelle.is_empty() {
                    return Err(format!("{}: Zum Wert die Fundstelle angeben.", posten.titel()));
                }
                let beleg = if wert.is_some() { Beleg::Eigen } else { Beleg::Offen };
                p.regeln.insert(*posten, Regel { wert: *wert, hoechstens: None, beleg, fundstelle });
                format!("{} · {} geändert", p.name, posten.titel())
            }
            Self::ProfilEntfernen { profil } => {
                let name = eigenes(&mut b, profil)?.name.clone();
                b.einheiten.profile.remove(profil);
                for wahl in [&mut b.einheiten.wohnprofil, &mut b.einheiten.grundprofil] {
                    if wahl == profil {
                        wahl.clear();
                    }
                }
                format!("Flächenprofil {name} entfernt, es gilt wieder die Vorgabe")
            }
            Self::Anzeigen { sichtbar } => {
                b.einheiten.verborgen = !sichtbar;
                format!("Farbiger Plan {}", if *sichtbar { "eingeblendet" } else { "ausgeblendet" })
            }
            Self::Drucken { sichtbar } => {
                b.einheiten.auf_blatt = *sichtbar;
                format!("Farbiger Plan auf Planblatt und PDF {}geschaltet", if *sichtbar { "ein" } else { "aus" })
            }
        };
        b.einheiten.pruefe()?;
        if b.einheiten == book.einheiten {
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

fn waehlen(b: &mut Book, key: &str) -> R<()> {
    let art = b.einheiten.finde_profil(key).ok_or("Dieses Flächenprofil gibt es nicht.")?.art;
    // Die Vorgabe bleibt leer, damit das Projekt nichts Unnötiges speichert.
    let wert = if super::profil::vorgabe(art).schluessel == key { String::new() } else { key.to_owned() };
    match art {
        Profilart::Wohnflaeche => b.einheiten.wohnprofil = wert,
        Profilart::Grundflaeche => b.einheiten.grundprofil = wert,
    }
    Ok(())
}
fn eigenes<'a>(b: &'a mut Book, key: &str) -> R<&'a mut Profil> {
    if eingebaut().iter().any(|p| p.schluessel == key) {
        return Err("Mitgelieferte Profile bleiben unverändert. Zuerst ein eigenes Profil als Kopie anlegen.".into());
    }
    b.einheiten.profile.get_mut(key).ok_or_else(|| "Dieses Flächenprofil gibt es nicht.".into())
}

/// SAN-02 führt Nutzungseinheiten unter ihrer Bezeichnung. Beim Umbenennen
/// wandern ihre Angaben mit, solange der neue Name dort noch frei ist.
fn warmwasser_mitfuehren(b: &mut Book, vorher: &str, nachher: &str) {
    if vorher == nachher {
        return;
    }
    for w in b.trinkwasser.warm.values_mut() {
        if w.einheiten.contains_key(nachher) {
            continue;
        }
        if let Some(angaben) = w.einheiten.remove(vorher) {
            w.einheiten.insert(nachher.to_owned(), angaben);
        }
    }
}
