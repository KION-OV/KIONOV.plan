//! LIVE-01 · Fachrechnungen laufen beim Zeichnen mit.
//!
//! Diese Datei hält nur die gemeinsame Schnittstelle. Jedes Fach rechnet in
//! seiner eigenen Datei auf einer Kopie des Projekts, ohne Zugriff auf die
//! Oberfläche. Ein Ergebnis gilt nur für den Modellstand, für den es entstand.
#![allow(dead_code)]

mod anzeige;
pub(crate) mod dienst;
mod einzelheiten;
pub(crate) mod entscheidung; // LIVE-04
pub(crate) mod energie;
pub(crate) mod kosten;
pub(crate) mod leiste;
pub(crate) mod mengenliste;
pub(crate) mod messlauf;
pub(crate) mod prueffach;
pub(crate) mod raumluft;
#[cfg(test)]
mod tests;
pub(crate) mod tragwerk;

pub(crate) use leiste::Mitrechnung;

use crate::{detail::Book, kern::Doc};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

/// Fach in der Reihenfolge der Kennzahlenleiste.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Fach {
    Kosten,
    Tragwerk,
    Energie,
    Raumluft,
}

/// Verlässlichkeit eines Ergebnisses. Angenommene Eingaben sind kein Nachweis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Guete {
    /// Es fehlen Angaben, deshalb gibt es noch keinen Wert.
    #[default]
    Offen,
    /// Mit gekennzeichneten Startannahmen gerechnet.
    Ueberschlag,
    /// Alle Eingaben stammen aus dem Projekt.
    Gerechnet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stufe {
    Info,
    Warnung,
    Problem,
}

/// Rückmeldung in einfacher Sprache mit Bezug zum Bauteil.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Meldung {
    pub stufe: Stufe,
    /// Was ist los? Ohne Fachwissen verständlich.
    pub text: String,
    /// Was hilft?
    pub rat: Option<String>,
    /// Geschoss und Objektnummer, damit ein Klick zum Bauteil führt.
    pub ort: Option<(usize, u32)>,
}

/// Hauptwert für die Leiste, etwa 412.000 EUR oder 6,2 kW.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kennwert {
    pub name: String,
    pub wert: f64,
    pub einheit: String,
}

/// Ergebnis eines Fachs zu genau einem Modellstand.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stand {
    pub guete: Guete,
    /// Der erste Wert steht in der Leiste, die übrigen in den Einzelheiten.
    pub werte: Vec<Kennwert>,
    /// Verwendete Startannahmen mit ihrer Quelle.
    pub annahmen: Vec<String>,
    /// Fehlende Angaben. Sie werden nie durch null ersetzt.
    pub offen: Vec<String>,
    pub meldungen: Vec<Meldung>,
    /// PLN-10 · Wie weit der Hauptwert vom Budget oder vom letzten Stand
    /// entfernt ist.
    pub abstand: Option<Abstand>,
}
/// Abstand zu einem festen Bezug in einfacher Sprache.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Abstand {
    /// Für die Leiste, etwa „12.300 € über Budget“. Leer, wenn es keinen gibt.
    pub kurz: String,
    pub saetze: Vec<String>,
    /// Das Budget ist überschritten.
    pub warnt: bool,
}

/// Zeichen zum Abbrechen, sobald ein neuerer Modellstand vorliegt.
#[derive(Clone, Default)]
pub(crate) struct Abbruch(Arc<AtomicBool>);
impl Abbruch {
    pub fn setzen(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn gesetzt(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    /// Dasselbe Zeichen für Rechenkerne, die es selbst abfragen.
    pub fn zeichen(&self) -> &AtomicBool {
        &self.0
    }
}

/// Kopie des Projekts, auf der alle Fächer eines Laufs rechnen.
pub(crate) struct Modellstand {
    pub doc: Doc,
    pub book: Book,
    /// `epoch` und `current` aus `journal::Clock`.
    pub revision: [u64; 2],
}

pub(crate) trait Rechner: Send + Sync {
    fn fach(&self) -> Fach;
    /// Schnelle erste Rückmeldung vor [`Rechner::rechne`], etwa erkannte
    /// Spannweiten. `Ok(None)` heißt: kein Zwischenergebnis.
    fn sofort(&self, _m: &Modellstand, _abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        Ok(None)
    }
    /// Rechnet ohne Oberfläche. `Ok(None)` heißt abgebrochen.
    fn rechne(&self, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String>;
}

/// Alle Fächer, schnelle zuerst.
pub(crate) fn rechner() -> Vec<Arc<dyn Rechner>> {
    vec![
        Arc::new(kosten::Kosten),
        Arc::new(raumluft::Raumluft),
        Arc::new(energie::Energie),
        Arc::new(tragwerk::Tragwerk),
    ]
}
