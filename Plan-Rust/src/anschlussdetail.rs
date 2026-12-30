//! DET-03 · Dämmung und Abdichtung am Fenster- und Türanschluss.
//! DET-04 · Befestigung und Sonnenschutz, siehe [`befestigung`].
//!
//! Das Modul liest die Kanten und Schichten aus DET-02 und leitet daraus den
//! Verlauf von Dämmung, innerer und äußerer Abdichtung ab. Gespeichert werden
//! nur Eingaben mit ihrer Quelle ([`Detail`]). Verlauf, Unterbrechungen und
//! offene Punkte entstehen bei jedem Lesen neu.
//!
//! Alle Maße in Millimetern. Orte sind `[tiefe, ab]`: `tiefe` zählt von der
//! fertigen Außenfläche der Wand nach innen, `ab` von der Rohbaukante in die
//! Öffnung. Das gilt für Sohlbank, Laibung und Sturz gleich.
//!
//! Feuchte, Luftdichtheit und Schlagregen werden nicht berechnet. Das leistet
//! KIONOV.buildingphysics. Auch die Tragfähigkeit der Befestigung wird nicht
//! berechnet. Hier stehen die Anforderung und der Beleg dazu.
use crate::{
    anschlusskante::{aus, Fensteranschluss, Hoehenart, Hoehenlage},
    app::find,
    detail::{Basis, Book, Spec},
    detailauftrag::Anschluss,
    kern::{Doc, Item, Kind},
    oeffnung::Ausstattung,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[cfg(test)]
mod agententest; // KI-10
#[cfg(test)]
mod bedientest;
#[cfg(test)]
mod beschriftungstest; // DET-06
mod befehl;
mod befestigung; // DET-04
#[cfg(test)]
mod befestigungstest; // DET-04
mod eingabe;
mod fachauftrag; // KI-10
mod fenster;
mod sprache;
#[cfg(test)]
mod sprachtest;
mod teilfreigabe; // DET-06
#[cfg(test)]
mod tests;
mod verlauf;
mod zeichnung;

pub(crate) use befehl::{Befehl, Paket};
pub(crate) use eingabe::*;
pub(crate) use fachauftrag::{lage as anschlusslage, FACHAUFTRAG}; // Lage: KI-16
pub(crate) use fenster::{merke, Werkzeug};
pub(crate) use teilfreigabe::{
    lagen as gruppenlagen, Bearbeiten, Gruppe, Gruppenwahl, Wahl, FACHAUFTRAG as SERIENAUFTRAG,
};
pub(crate) use zeichnung::zusatz;

type R<T> = Result<T, String>;

/// Die drei Anschlüsse einer Öffnung.
pub(crate) const INNENWAND: &str = "Die Öffnung liegt in einer Innenwand. Dort gibt es keinen äußeren Anschluss."; // KI-16
pub(crate) const ANSCHLUESSE: [Anschluss; 3] = [Anschluss::Fensterbank, Anschluss::Laibung, Anschluss::Sturz];

/// Alles Gespeicherte zu einer Öffnung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Detail {
    #[serde(skip_serializing_if = "Abdichtung::leer")]
    pub abdichtung: Abdichtung,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub freigabe_abdichtung: BTreeMap<Anschluss, Freigabe>,
    #[serde(skip_serializing_if = "Befestigung::leer")]
    pub befestigung: Befestigung,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub freigabe_befestigung: BTreeMap<Anschluss, Freigabe>,
}
impl Detail {
    pub(crate) fn leer(&self) -> bool {
        *self == Self::default()
    }
    fn pruefe(&self) -> R<()> {
        self.abdichtung.pruefe()?;
        self.befestigung.pruefe()?;
        self.freigabe_abdichtung.values().chain(self.freigabe_befestigung.values()).try_for_each(Freigabe::pruefe)
    }
}

/// Anschlussdetails aller Öffnungen nach Bauteilnummer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Anschlussdetails(BTreeMap<u32, Detail>);
impl Anschlussdetails {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn zu(&self, id: u32) -> Option<&Detail> {
        self.0.get(&id)
    }
    /// Ein leeres Detail entfernt den Eintrag.
    fn setzen(&mut self, id: u32, d: Detail) {
        if d.leer() {
            self.0.remove(&id);
        } else {
            self.0.insert(id, d);
        }
    }
    /// Entfernt Details, deren Öffnung es nicht mehr gibt.
    pub(crate) fn abgleichen(&mut self, arten: &HashMap<u32, Kind>) {
        self.0.retain(|id, _| arten.get(id).is_some_and(|k| k.is_opening()));
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        self.0.iter().try_for_each(|(id, d)| d.pruefe().map_err(|e| format!("Öffnung {id:02}: {e}")))
    }
}

/// Modellstand einer Öffnung, aus dem alle Ergebnisse folgen.
#[derive(Clone, Debug)]
pub(crate) struct Grundlage {
    pub daten: Fensteranschluss,
    pub spec: Spec,
    pub lage: Hoehenlage,
    /// Fenstertyp mit Teilung und Verschattung, falls gewählt.
    pub typ: Option<Ausstattung>,
    pub tuer: bool,
    /// Die Unterkante liegt auf dem Fertigfußboden.
    pub bodentief: bool,
    /// Für die Wand ist kein Aufbau gespeichert, nur die Vorlage nach Dicke.
    pub vorlage: bool,
    /// Bogen, Anlauf oder veränderliche Dicke der Wand.
    pub wandform: bool,
}
impl Grundlage {
    pub(crate) fn neu(doc: &Doc, book: &Book, id: u32) -> R<Self> {
        let plan = book.plan(doc, id);
        let item = find(plan, id).filter(|i| i.kind.is_opening()).ok_or("Diese Öffnung gibt es nicht mehr.")?;
        let tuer = item.kind == Kind::Door;
        let basis = if tuer {
            // DET-02 kennt nur Fenster. Für den Schnitt zählen Lage und Maße der
            // Öffnung, deshalb liest es die Tür hier wie ein bodentiefes Fenster.
            let items: Vec<Item> = plan
                .items
                .iter()
                .filter(|i| i.id == item.host || i.host == item.host)
                .map(|i| if i.id == id { Item { kind: Kind::Window, ..i.clone() } } else { i.clone() })
                .collect();
            Basis::read(&Doc { items }, id)
        } else {
            Basis::read(plan, id)
        }
        .ok_or("Die Bezugswand der Öffnung fehlt.")?;
        let mut spec = book.spec(&basis);
        if spec.partition() {
            return Err(INNENWAND.into());
        }
        if tuer {
            // Der Sturz einer Tür folgt der Wandvorgabe, der eines Fensters nicht.
            let sturz = spec.lintel_for(id);
            spec.set_door_lintel(id, sturz);
        }
        let daten = aus(&basis, &spec, book, book.freiraeume.zu(id))?;
        let bruestung = daten.schnitt(Anschluss::Fensterbank).and_then(|t| t.hoehe(Hoehenart::BruestungRoh));
        let form = book.volumes.forms.0.get(&basis.wall);
        Ok(Self {
            lage: Hoehenlage::neu(book, id, &spec),
            typ: book.oeffnungen.zu(id).cloned(),
            bodentief: bruestung.is_some_and(|z| z.abs() < verlauf::RAUSCHEN),
            vorlage: !book.walls.contains_key(&basis.wall),
            wandform: form.is_some_and(|p| p.bow != 0. || p.lean != 0. || p.end_depth.is_some()),
            daten,
            spec,
            tuer,
        })
    }
    pub(crate) fn kennung(&self) -> String {
        format!("{}-{:02}", if self.tuer { "T" } else { "F" }, self.daten.fenster)
    }
    /// Die Unterkante heißt bei Türen und bodentiefen Fenstern Schwelle.
    pub(crate) fn name(&self, a: Anschluss) -> &'static str {
        match a {
            Anschluss::Fensterbank if self.bodentief => "Schwelle",
            _ => a.name(),
        }
    }
    /// Stand des Modells für einen Anschluss, ohne die Eingaben dieses Moduls.
    /// Die Lage der Öffnung entlang der Wand gehört nicht dazu.
    fn modellstand(&self, a: Anschluss) -> String {
        let stand = self.daten.schnitt(a).map_or("", |t| t.stand.as_str());
        let aufbau = if a == Anschluss::Fensterbank && self.bodentief { self.lage.aufbau } else { 0. };
        let d = &self.daten;
        format!("{stand}|{aufbau}|{}|{}|{}|{:?}", self.vorlage, self.wandform, d.wanddicke, d.schichten)
    }
    /// Verschattung und Teilung. DET-01 führt nur den Kasten als Merkmal.
    fn typstand(&self) -> String {
        format!("{:?}", self.typ.as_ref().map(|t| (t.verschattung, t.fluegel.len())))
    }
    /// Stand über alle drei Anschlüsse. Ein Vorschlag gilt nur für ihn.
    pub(crate) fn stand(&self) -> String {
        kurzhash(&format!("{}\n{}", ANSCHLUESSE.map(|a| self.modellstand(a)).join("\n"), self.typstand()))
    }
}

/// PLN-12: Freigaben von Anschlussdetails, die nach einer Änderung nicht mehr
/// gelten, mit der Nummer der Öffnung.
pub(crate) fn veraltete(doc: &Doc, book: &Book) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for (id, d) in &book.anschlussdetails.0 {
        if d.freigabe_abdichtung.is_empty() && d.freigabe_befestigung.is_empty() {
            continue;
        }
        let g = match Grundlage::neu(doc, book, *id) {
            Ok(g) => g,
            Err(e) => {
                out.push((*id, format!("Öffnung {id:02} · {e}")));
                continue;
            }
        };
        for a in ANSCHLUESSE {
            for (was, stand) in [
                ("Abdichtung", verlauf::ableiten(&g, &d.abdichtung, a).freigabe(Some(d))),
                ("Befestigung", befestigung::ableiten(&g, &d.abdichtung, &d.befestigung, a).freigabe(Some(d))),
            ] {
                if matches!(stand, Freigabestand::Veraltet(_)) {
                    out.push((*id, format!("{} · {} · Die Freigabe der {was} gilt nach einer Änderung nicht mehr", g.kennung(), g.name(a))));
                }
            }
        }
    }
    out
}

fn kurzhash(text: &str) -> String {
    crate::aufnahme::depot::digest(text.as_bytes())[..16].to_string()
}

/// Zustand einer Freigabe gegenüber dem aktuellen Stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Freigabestand {
    Offen,
    Gueltig(String),
    /// Modell oder Eingabe haben sich seit der Freigabe geändert.
    Veraltet(String),
}
fn freigabestand(f: Option<&Freigabe>, stand: &str) -> Freigabestand {
    match f {
        None => Freigabestand::Offen,
        Some(f) if f.stand == stand => Freigabestand::Gueltig(f.name.clone()),
        Some(f) => Freigabestand::Veraltet(f.name.clone()),
    }
}
