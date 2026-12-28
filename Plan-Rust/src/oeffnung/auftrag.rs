//! Gemeinsame Fachoperation für Türen, Fenster, Schiebeanlagen und ihre
//! Verschattung. Werkzeug, Eigenschaften, Rechtsklickmenü und Agent senden
//! denselben Auftrag. Er wird vollständig geprüft, bevor der Projektstand
//! wechselt, und landet als ein Schritt im Verlauf (Strg+Z).
//!
//! Eine Maßänderung ändert die Rohbauöffnung in der Zeichnung. Weil Stock,
//! Flügel, Kasten, Behang und Bestellliste daraus berechnet werden, stimmen
//! danach alle Darstellungen überein.
use super::{
    anschlag, anschlag_setzen, aussenseite, kennung, komma, pruefe, standard, vorlage, Ausstattung, Bezug,
    Fluegel, Oeffnungen, Rahmen, Richtung, Seite, Verschattung, Wandseite, R,
};
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Op, Pt};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    /// Setzt eine neue Öffnung der Bauart in die Wand des aktiven Geschosses.
    /// `mitte` ist der Abstand der Öffnungsmitte vom Wandanfang. Fehlende
    /// Maße kommen aus der Bauart.
    Setzen {
        wand: u32,
        mitte: f64,
        bauart: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        breite: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hoehe: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bruestung: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        band: Option<Seite>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        richtung: Option<Richtung>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        verschattung: Option<Verschattung>,
    },
    /// Wechselt die Bauart: Teilung und Rahmen folgen der Bauart. Maße,
    /// Anschlagrichtung und Verschattung bleiben.
    Bauart { id: u32, bauart: String },
    /// Ändert Breite, Höhe oder Brüstung. Die Mitte der Öffnung bleibt
    /// stehen. Mit Bezug Stock oder Licht wird die Rohbauöffnung passend
    /// zum gewünschten Maß nachgeführt.
    Masse {
        id: u32,
        #[serde(default)]
        bezug: Bezug,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        breite: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hoehe: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bruestung: Option<f64>,
    },
    /// Stellt Bandseite und Öffnungsrichtung ein.
    Anschlag {
        id: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        band: Option<Seite>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        richtung: Option<Richtung>,
    },
    /// Wechselt die Bandseite beziehungsweise spiegelt die Teilung.
    Spiegeln { id: u32 },
    Teilung { id: u32, fluegel: Vec<Fluegel> },
    Rahmen { id: u32, rahmen: Rahmen },
    /// Setzt, ändert oder entfernt (`null`) die Verschattung.
    Verschattung { id: u32, verschattung: Option<Verschattung> },
    /// BIM-39: Setzt oder entfernt (`null`) eine Angabe wie Beschlag oder
    /// Feuerschutz mit ihrer Quelle.
    Angabe { id: u32, art: crate::tuer::Angabenart, angabe: Option<crate::tuer::Angabe> },
    /// BIM-39: Platzbedarf eines Tors oder einer in der Wand laufenden Tür.
    /// Ohne Angabe (`null`) gilt er als offen und wird nicht geprüft.
    Raumbedarf { id: u32, raumbedarf: Option<crate::tuer::Raumbedarf> },
    /// Legt fest, welche Wandseite an dieser Öffnung außen ist.
    Aussenseite { id: u32, seite: Wandseite },
    /// Entfernt die Ausstattung. Die Öffnung selbst bleibt.
    Zuruecksetzen { id: u32 },
    /// Entfernt die Öffnung samt Ausstattung und schließt die Wand.
    Entfernen { id: u32 },
}

pub(super) fn oeffnung(doc: &Doc, id: u32) -> R<(&Item, &Item)> {
    let item = doc
        .items
        .iter()
        .find(|i| i.id == id && i.kind.is_opening())
        .ok_or_else(|| format!("Im aktiven Geschoss gibt es keine Tür und kein Fenster mit der Nummer {id}."))?;
    let wand = doc
        .items
        .iter()
        .find(|w| w.id == item.host && w.kind == Kind::Wall)
        .ok_or_else(|| format!("{}: Die Bezugswand fehlt.", kennung(item)))?;
    Ok((item, wand))
}

/// Nächste freie Nummer über alle Geschosse. Mit einer Nummer, die nur im
/// aktiven Geschoss frei ist, landete die Ausstattung bei einer fremden
/// Öffnung, weil die Übernahme die Öffnung danach umnummeriert.
pub(super) fn freie_nummer(doc: &Doc, book: &Book) -> R<u32> {
    let ebenen = book.house.iter().flat_map(|h| h.levels.iter().flat_map(|l| l.plan.items.iter()));
    let letzte = doc.items.iter().chain(ebenen).map(|i| i.id).max().unwrap_or(0);
    letzte.checked_add(1).ok_or_else(|| "Keine freie Kennung verfügbar.".into())
}

/// Ausstattung der Öffnung. Fehlt sie, entsteht sie aus der Standardbauart.
pub(super) fn ausstattung(doc: &Doc, alt: &Oeffnungen, item: &Item, wand: &Item) -> Ausstattung {
    alt.zu(item.id).cloned().unwrap_or_else(|| {
        let mut a = vorlage(standard(item.kind)).expect("Standardbauart").ausstattung();
        a.aussen = aussenseite(doc, wand, (item.a + item.b) * 0.5);
        a
    })
}

fn bauart(id: &str, kind: Kind) -> R<super::Vorlage> {
    let v = vorlage(id).ok_or_else(|| format!("Bauart „{id}“ unbekannt."))?;
    if v.kind != kind {
        return Err(format!(
            "„{}“ ist eine Bauart für {}.",
            v.titel,
            if v.kind == Kind::Door { "Türen" } else { "Fenster" }
        ));
    }
    Ok(v)
}

pub(super) fn endlich(v: Option<f64>, name: &str) -> R<()> {
    match v {
        Some(x) if !x.is_finite() || !(0. ..=1000.).contains(&x) => Err(format!("{name} ist kein gültiges Maß.")),
        _ => Ok(()),
    }
}

impl Auftrag {
    /// Einstieg für Agenten. Der Agentenkanal ist noch nicht angeschlossen.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Öffnungsauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt für das aktive Geschoss. Liefert
    /// die neue Zeichnung, die neuen Ausstattungen, die betroffene Öffnung
    /// und die Meldung.
    pub fn anwenden(&self, doc: &Doc, book: &Book, linked: bool) -> R<(Doc, Oeffnungen, Option<u32>, String)> {
        let alt = &book.oeffnungen;
        let mut neu = alt.clone();
        let setze = |item: Item| crate::anschluss::apply(doc, &[Op::Set { item }], linked);
        let (d, id, text) = match self {
            Self::Setzen { wand, mitte, bauart: b, breite, hoehe, bruestung, band, richtung, verschattung } => {
                let w = doc
                    .items
                    .iter()
                    .find(|w| w.id == *wand && w.kind == Kind::Wall)
                    .ok_or_else(|| format!("Im aktiven Geschoss gibt es keine Wand {wand}."))?;
                let v = vorlage(b).ok_or_else(|| format!("Bauart „{b}“ unbekannt."))?;
                endlich(*breite, "Die Breite")?;
                endlich(*hoehe, "Die Höhe")?;
                endlich(*bruestung, "Die Brüstung")?;
                let l = w.a.dist(w.b);
                if !mitte.is_finite() || *mitte < 0. || *mitte > l {
                    return Err(format!("Die Mitte liegt zwischen 0 und {} m ab Wandanfang.", komma(l, 3)));
                }
                let u = Pt::new((w.b.x - w.a.x) / l, (w.b.y - w.a.y) / l);
                let ort = w.a + u * *mitte;
                let mut item = crate::kern::opening(doc, w.id, ort, v.kind, breite.unwrap_or(v.masse[0]))?;
                item.height = hoehe.unwrap_or(v.masse[1]);
                item.sill = bruestung.unwrap_or(v.masse[2]);
                let mut a = v.ausstattung();
                a.aussen = aussenseite(doc, w, ort);
                a.verschattung = *verschattung;
                anschlag_setzen(&mut item, w, &mut a, *band, *richtung);
                let id = freie_nummer(doc, book)?;
                item.id = id;
                let d = crate::anschluss::apply(doc, &[Op::Add { item }], linked)?;
                neu.0.insert(id, a);
                let text = d
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .map(|i| format!("{} gesetzt · {}", kennung(i), v.titel))
                    .unwrap_or_default();
                (d, Some(id), text)
            }
            Self::Bauart { id, bauart: b } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let v = bauart(b, item.kind)?;
                let alt_a = ausstattung(doc, alt, item, wand);
                let (band, richtung) = anschlag(item, wand, &alt_a);
                let mut a = v.ausstattung();
                a.aussen = alt_a.aussen;
                a.verschattung = alt_a.verschattung;
                // BIM-39: Angaben bleiben. Der Raumbedarf gehört zur Flügelart.
                a.tuer.angaben = alt_a.tuer.angaben.clone();
                if crate::tuer::besonders(&a) == crate::tuer::besonders(&alt_a) {
                    a.tuer.raumbedarf = alt_a.tuer.raumbedarf.clone();
                }
                // Fenster behalten Öffnungsrichtung und Bandseite. Bei Türen
                // bestimmt beides das Bauteil der Zeichnung.
                if item.kind != Kind::Door && alt.zu(*id).is_some() {
                    let mut probe = item.clone();
                    anschlag_setzen(&mut probe, wand, &mut a, Some(band), Some(richtung));
                }
                let text = format!("{} · {}", kennung(item), v.titel);
                neu.0.insert(*id, a);
                (doc.clone(), Some(*id), text)
            }
            Self::Masse { id, bezug, breite, hoehe, bruestung } => {
                let (item, wand) = oeffnung(doc, *id)?;
                endlich(*breite, "Die Breite")?;
                endlich(*hoehe, "Die Höhe")?;
                endlich(*bruestung, "Die Brüstung")?;
                if breite.is_none() && hoehe.is_none() && bruestung.is_none() {
                    return Err("Der Auftrag nennt kein Maß.".into());
                }
                let a = if *bezug == Bezug::Rohbau && alt.zu(*id).is_none() {
                    None
                } else {
                    Some(ausstattung(doc, alt, item, wand))
                };
                let mut n = item.clone();
                if let Some(b) = *breite {
                    let b = a.as_ref().map_or(b, |a| a.rohbau_breite(*bezug, b));
                    if b < 0.001 {
                        return Err("Die Öffnung braucht eine Breite.".into());
                    }
                    n.set_opening_span(wand, item.opening_center(wand), b);
                }
                if let Some(h) = *hoehe {
                    n.height = a.as_ref().map_or(h, |a| a.rohbau_hoehe(*bezug, item.kind, h));
                }
                if let Some(s) = *bruestung {
                    n.sill = s;
                }
                let text = format!(
                    "{} · Rohbau {} × {} m",
                    kennung(item),
                    komma(n.a.dist(n.b), 3),
                    komma(n.height, 3)
                );
                if let Some(a) = a {
                    neu.0.insert(*id, a);
                }
                (setze(n)?, Some(*id), text)
            }
            Self::Anschlag { id, band, richtung } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let mut a = ausstattung(doc, alt, item, wand);
                let mut n = item.clone();
                anschlag_setzen(&mut n, wand, &mut a, *band, *richtung);
                let (b, r) = anschlag(&n, wand, &a);
                let text = format!("{} · Anschlag {} {}", kennung(item), b.titel(), r.titel());
                // Eine Tür ohne Ausstattung bleibt ohne: ihr Anschlag steht im Bauteil.
                if item.kind != Kind::Door || alt.zu(*id).is_some() {
                    neu.0.insert(*id, a);
                }
                (if n == *item { doc.clone() } else { setze(n)? }, Some(*id), text)
            }
            Self::Spiegeln { id } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let mut a = ausstattung(doc, alt, item, wand);
                let mut n = item.clone();
                if crate::tuer::besonders(&a).is_some() {
                    a.spiegeln(); // BIM-39
                } else if item.kind == Kind::Door {
                    let band = anschlag(item, wand, &a).0.andere();
                    anschlag_setzen(&mut n, wand, &mut a, Some(band), None);
                } else {
                    a.spiegeln();
                }
                let text = format!("{} · Anschlag {}", kennung(item), anschlag(&n, wand, &a).0.titel());
                if item.kind != Kind::Door || alt.zu(*id).is_some() {
                    neu.0.insert(*id, a);
                }
                (if n == *item { doc.clone() } else { setze(n)? }, Some(*id), text)
            }
            Self::Teilung { id, fluegel } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let mut a = ausstattung(doc, alt, item, wand);
                let vorher = crate::tuer::besonders(&a);
                a.fluegel = fluegel.clone();
                if crate::tuer::besonders(&a) != vorher {
                    a.tuer.raumbedarf = crate::tuer::besonders(&a).and_then(crate::tuer::raumbedarf); // BIM-39
                }
                let text = format!("{} · Teilung {}", kennung(item), a.teilung());
                neu.0.insert(*id, a);
                (doc.clone(), Some(*id), text)
            }
            Self::Rahmen { id, rahmen } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let mut a = ausstattung(doc, alt, item, wand);
                a.rahmen = *rahmen;
                let text = format!("{} · Rahmen {} mm", kennung(item), super::mm(rahmen.ansicht));
                neu.0.insert(*id, a);
                (doc.clone(), Some(*id), text)
            }
            Self::Verschattung { id, verschattung } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let mut a = ausstattung(doc, alt, item, wand);
                a.verschattung = *verschattung;
                let text = match verschattung {
                    Some(v) => format!("{} · {}", kennung(item), v.text()),
                    None => format!("{} · ohne Verschattung", kennung(item)),
                };
                neu.0.insert(*id, a);
                (doc.clone(), Some(*id), text)
            }
            Self::Angabe { id, art, angabe } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let mut a = ausstattung(doc, alt, item, wand);
                let text = match angabe {
                    Some(x) => {
                        a.tuer.angaben.insert(*art, x.clone());
                        format!("{} · {}: {}", kennung(item), art.titel(), x.wert)
                    }
                    None => {
                        a.tuer.angaben.remove(art);
                        format!("{} · {} offen", kennung(item), art.titel())
                    }
                };
                neu.0.insert(*id, a);
                (doc.clone(), Some(*id), text)
            }
            Self::Raumbedarf { id, raumbedarf } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let mut a = ausstattung(doc, alt, item, wand);
                a.tuer.raumbedarf = raumbedarf.clone();
                neu.0.insert(*id, a);
                let was = if raumbedarf.is_some() { "Raumbedarf eingetragen" } else { "Raumbedarf offen" };
                (doc.clone(), Some(*id), format!("{} · {was}", kennung(item)))
            }
            Self::Aussenseite { id, seite } => {
                let (item, wand) = oeffnung(doc, *id)?;
                let mut a = ausstattung(doc, alt, item, wand);
                a.aussen = *seite;
                neu.0.insert(*id, a);
                (doc.clone(), Some(*id), format!("{} · Außenseite gewechselt", kennung(item)))
            }
            Self::Zuruecksetzen { id } => {
                let (item, _) = oeffnung(doc, *id)?;
                neu.0.remove(id).ok_or_else(|| format!("{} hat keine Ausstattung.", kennung(item)))?;
                (doc.clone(), Some(*id), format!("{} · Ausstattung entfernt", kennung(item)))
            }
            Self::Entfernen { id } => {
                let (item, _) = oeffnung(doc, *id)?;
                let text = format!("{} entfernt", kennung(item));
                neu.0.remove(id);
                (crate::anschluss::apply(doc, &[Op::Delete { id: *id }], linked)?, None, text)
            }
        };
        if let Some(id) = id {
            let (item, wand) = oeffnung(&d, id)?;
            if let Some(a) = neu.zu(id) {
                pruefe(item, wand, a).map_err(|e| format!("{e} Keine Änderung."))?;
            }
        }
        Ok((d, neu, id, text))
    }

    /// Übernimmt den Auftrag in das Projekt als ein zurücknehmbarer Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<String> {
        if p.proposal.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let (d, oeffnungen, id, text) = self.anwenden(&p.doc, &p.book, p.linked)?;
        let d = if d == p.doc { d } else { p.checked_plan(d)? };
        let mut book: Book = p.book.clone();
        book.oeffnungen = oeffnungen;
        book.sync(&d);
        // Wandform (BIM-10): Wandkopf und schräge Laibung an der betroffenen Öffnung.
        if let Some((item, a)) = id.and_then(|id| Some((d.items.iter().find(|i| i.id == id)?, book.oeffnungen.zu(id)?))) {
            if let Some(wand) = d.items.iter().find(|w| w.id == item.host) {
                super::wandform::pruefe(&d, &book, item, wand, a)?;
            }
        }
        p.commit_floor_drawing(d, book, p.book.index(), None)?;
        let zusatz = id
            .and_then(|id| {
                let item = p.doc.items.iter().find(|i| i.id == id)?;
                let wand = p.doc.items.iter().find(|w| w.id == item.host)?;
                let m = super::wandform::masse_an(&p.book, item, wand, p.book.oeffnungen.zu(id)?);
                Some(format!(" · Stock {} × {} mm", super::mm(m.stock[0]), super::mm(m.stock[1])))
            })
            .unwrap_or_default();
        // BIM-39: Zu wenig Platz für ein Tor steht sofort in der Meldung.
        if let Some(h) = id.and_then(|id| crate::tuer::pruefung::pruefe(&p.doc, &p.book, id)?.hinweise.into_iter().next()) {
            p.note(format!("{text}{zusatz}. {h}"), true);
            return Ok(text);
        }
        p.note(format!("{text}{zusatz}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
