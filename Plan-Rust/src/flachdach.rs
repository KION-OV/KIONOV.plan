//! BIM-25 · Flachdachgefälle und Notentwässerung.
//!
//! Ein [`Flachdach`] ergänzt ein flaches Dach aus BIM-13 um eine keilförmige
//! Dämmung auf ebener Unterlage und um Notwege für das Regenwasser. Umriss,
//! Schichten, Attika und Abläufe bleiben beim Dach. Die Gefälleflächen entstehen
//! bei jeder Auswertung neu, deshalb folgen Hoch- und Kehllinien, Dicken und
//! Anstau jeder Änderung am Dach.
//!
//! Gefälle und Mindestdicke gibt die Planung vor. Mindestanschlusshöhe,
//! Regenspende und Abflussleistung sind Angaben mit Quelle. Das Programm kennt
//! dafür keine eigenen Werte. Was fehlt, ist offen. Lasten aus dem Anstau und
//! deren Nachweis gehören zum Tragwerk.
use crate::baukoerper::dach::{daecher, Dach};
use crate::detail::Book;
use crate::kern::Pt;
use crate::trinkwasser::block::{feld, Block, Form};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::sync::Arc;

mod ansicht;
mod anstau;
mod ergebnis;
mod fachauftrag; // KI-10
mod fenster;
mod keil;
mod luecken; // BIM-24
#[cfg(test)]
pub(crate) mod tests;
mod vorgang;

pub(crate) use ansicht::{belegte, flaechennetz, mengenzeilen, schnitt, tabelle, zeichnen, Schnittbild, Schnittlage};
#[allow(unused_imports)] // Übergabe an Tragwerk und Regenwasser.
pub(crate) use ergebnis::anstau;
pub(crate) use ergebnis::{anstautexte, auswerten, dateien, pruefhinweis, Ergebnis};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use keil::Keil;
pub(crate) use vorgang::Vorgang;

use anstau::Stau;
use ergebnis::zahl;

type R<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Wegart {
    /// Eigener Ablauf mit Aufkantung und freiem Auslauf.
    Ablauf,
    /// Öffnung durch die Attika.
    Ueberlauf,
}
impl Wegart {
    pub const ALLE: [Self; 2] = [Self::Ueberlauf, Self::Ablauf];
    pub fn name(self) -> &'static str {
        match self {
            Self::Ablauf => "Notablauf",
            Self::Ueberlauf => "Notüberlauf",
        }
    }
}

fn null(v: &f64) -> bool {
    *v == 0.
}
/// Notweg für das Regenwasser, wenn die Abläufe verschlossen sind. Maße in
/// Millimetern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Notweg {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub art: Wegart,
    /// Lage im Grundriss. Ein Überlauf liegt am Dachrand vor der Attika.
    pub ort: Pt,
    /// Lichte Breite des Überlaufs oder Durchmesser des Notablaufs.
    pub breite: f64,
    /// Lichte Höhe des Überlaufs. Null beim Notablauf.
    #[serde(default, skip_serializing_if = "null")]
    pub hoehe: f64,
    /// Unterkante des Einlaufs über der Abdichtung an dieser Stelle.
    pub ueber: f64,
    #[serde(default, skip_serializing_if = "Block::is_empty")]
    pub angaben: Block,
}

/// Gefälledämmung und Notentwässerung eines Dachs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Flachdach {
    /// Kennung des Dachs.
    pub dach: String,
    /// Gefälle jeder Dachfläche zum Ablauf in Prozent.
    pub gefaelle: f64,
    /// Dicke der Dämmung am Ablauf in Millimetern.
    pub mindestdicke: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notwege: Vec<Notweg>,
    /// Mindestanschlusshöhe und Regenspende.
    #[serde(default, skip_serializing_if = "Block::is_empty")]
    pub angaben: Block,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Flachdaecher {
    pub daecher: Vec<Flachdach>,
}
impl Flachdaecher {
    pub fn is_empty(&self) -> bool {
        self.daecher.is_empty()
    }
    /// Entfernt die Angaben eines gelöschten Dachs.
    pub fn dach_entfernt(&mut self, dach: &str) {
        self.daecher.retain(|g| g.dach != dach);
    }
    /// Prüfung beim Laden und vor jeder Übernahme. Sie gilt den Angaben selbst.
    /// Passt das Dach nicht mehr dazu, meldet es die Auswertung.
    pub fn pruefe(&self) -> R<()> {
        for (i, g) in self.daecher.iter().enumerate() {
            if self.daecher[..i].iter().any(|x| x.dach == g.dach) {
                return Err("Ein Dach hat zwei Gefälleangaben.".into());
            }
            g.pruefe()?;
        }
        Ok(())
    }
}

/// Belegte Angaben für das ganze Dach. Die Grenzen fangen nur Tippfehler ab.
pub(crate) const DACH: Form = Form {
    titel: "Belegte Angaben zum Dach",
    felder: &[
        feld("anschluss", "Mindestanschlusshöhe über Belag", "mm", 0., 1000.),
        feld("spende", "Regenspende für den Notweg", "l/(s·ha)", 1., 2000.),
    ],
    liste: "",
    spalten: &[],
    wahl: &[],
    bezug: "",
};
/// Belegte Angaben eines Notwegs, in der Regel vom Hersteller.
pub(crate) const WEG: Form = Form {
    titel: "Belegte Angaben zum Notweg",
    felder: &[
        feld("leistung", "Abflussleistung", "l/s", 0.01, 500.),
        feld("druckhoehe", "Druckhöhe bei dieser Leistung", "mm", 0., 500.),
    ],
    liste: "",
    spalten: &[],
    wahl: &[],
    bezug: "",
};

pub(crate) fn finden<'a>(b: &'a Book, dach: &str) -> Option<&'a Flachdach> {
    b.flachdach.daecher.iter().find(|g| g.dach == dach)
}
fn dach<'a>(b: &'a Book, id: &str) -> R<&'a Dach> {
    daecher(b).iter().find(|d| d.id == id).ok_or_else(|| "Das Dach fehlt.".into())
}

fn kennung_ok(id: &str) -> bool {
    (3..=72).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
fn name_ok(t: &str) -> bool {
    !t.trim().is_empty() && t.chars().count() <= 40 && !t.chars().any(char::is_control)
}
fn ort_ok(p: Pt) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e5 && p.y.abs() < 1e5
}

impl Notweg {
    pub fn pruefe(&self) -> R<()> {
        if !kennung_ok(&self.id) || !name_ok(&self.name) {
            return Err("Der Notweg braucht Kennung und Namen mit höchstens 40 Zeichen.".into());
        }
        let n = &self.name;
        if !ort_ok(self.ort) {
            return Err(format!("{n} · Die Lage ist ungültig."));
        }
        let mass = 20.0..=3000.;
        if !mass.contains(&self.breite) {
            let was = if self.art == Wegart::Ablauf { "Durchmesser" } else { "Breite" };
            return Err(format!("{n} · {was}: Einen Wert von 20 bis 3000 mm eingeben."));
        }
        if self.art == Wegart::Ueberlauf && !mass.contains(&self.hoehe) {
            return Err(format!("{n} · Höhe der Öffnung: Einen Wert von 20 bis 3000 mm eingeben."));
        }
        if self.art == Wegart::Ablauf && self.hoehe != 0. {
            return Err(format!("{n} · Ein Notablauf hat keine Öffnungshöhe."));
        }
        if !(0.0..=1000.).contains(&self.ueber) {
            return Err(format!("{n} · Höhe über der Abdichtung: Einen Wert von 0 bis 1000 mm eingeben."));
        }
        self.angaben.pruefe(&WEG, n)
    }
}
impl Flachdach {
    pub fn neu(dach: &str, gefaelle: f64, mindestdicke: f64) -> Self {
        Self { dach: dach.into(), gefaelle, mindestdicke, notwege: Vec::new(), angaben: Block::default() }
    }
    pub fn pruefe(&self) -> R<()> {
        // 8,7 % sind 5°, die Grenze für Flachdächer in BIM-13.
        if !(0.2..=8.7).contains(&self.gefaelle) {
            return Err("Gefälle: Einen Wert von 0,2 bis 8,7 % eingeben. Steiler gilt das Dach nicht mehr als flach.".into());
        }
        if !(10.0..=1000.).contains(&self.mindestdicke) {
            return Err("Mindestdicke am Ablauf: Einen Wert von 10 bis 1000 mm eingeben.".into());
        }
        if self.notwege.len() > 64 {
            return Err("Bis zu 64 Notwege je Dach.".into());
        }
        for (i, w) in self.notwege.iter().enumerate() {
            w.pruefe()?;
            if self.notwege[..i].iter().any(|x| x.id == w.id) {
                return Err("Zwei Notwege haben dieselbe Kennung.".into());
            }
        }
        self.angaben.pruefe(&DACH, "Flachdach")
    }
}

/// Gerechnete Gefälleflächen mit den Notwegen eines Dachs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stand {
    pub keil: Keil,
    pub stau: Stau,
}
type Merker = (Dach, Flachdach, R<Arc<Stand>>);
thread_local! {
    /// Grundriss, Schnitt und 3D fragen dasselbe Dach oft hintereinander ab.
    static LETZTE: RefCell<Vec<Merker>> = const { RefCell::new(Vec::new()) };
}
/// Ergebnis zu genau diesem Dach und diesen Angaben.
fn stand(d: &Dach, g: &Flachdach) -> R<Arc<Stand>> {
    let bekannt = LETZTE.with(|l| l.borrow().iter().find(|m| m.0 == *d && m.1 == *g).map(|m| m.2.clone()));
    if let Some(s) = bekannt {
        return s;
    }
    let neu = keil::rechnen(d, g).map(|keil| {
        let stau = anstau::rechnen(d, g, &keil);
        Arc::new(Stand { keil, stau })
    });
    LETZTE.with(|l| {
        let mut l = l.borrow_mut();
        if l.len() >= 16 {
            drop(l.remove(0));
        }
        l.push((d.clone(), g.clone(), neu.clone()));
    });
    neu
}
/// Gefälledämmung eines Dachs. `None` ohne Angabe oder solange sie nicht zum
/// Dach passt. Dann gilt überall der gleichmäßig dicke Aufbau aus BIM-13.
fn gueltig(b: &Book, d: &Dach) -> Option<Arc<Stand>> {
    stand(d, finden(b, &d.id)?).ok()
}
/// Kennungen aller Dachkörper, die eine Gefälledämmung in 3D, Schnitt und
/// Mengen ersetzt. Ohne Gefälleangabe leer.
pub(crate) fn ersetzte(b: &Book) -> Vec<&str> {
    if b.flachdach.is_empty() {
        return Vec::new();
    }
    daecher(b).iter().filter(|d| gueltig(b, d).is_some()).flat_map(|d| d.flaechen.iter().map(String::as_str)).collect()
}
