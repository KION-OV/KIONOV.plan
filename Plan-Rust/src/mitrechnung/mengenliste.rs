//! KOS-02 · Mengen je Bauteil als Zahlen mit dauerhafter Kennung.

use super::Modellstand;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Einheit {
    Stueck,
    Meter,
    Quadratmeter,
    Kubikmeter,
    Kilogramm,
}

/// Eine Menge eines Bauteils. Mehrere Posten können zum selben Bauteil gehören.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Posten {
    /// Dauerhafte Kennung, unabhängig von laufenden Nummern im Plan.
    pub kennung: String,
    pub geschoss: usize,
    /// Objektnummer im Geschoss, wenn der Posten zu einem Objekt gehört.
    pub objekt: Option<u32>,
    /// Bauteilart, etwa `wand/kern`, `wand/daemmung`, `decke/platte` oder `dach/eindeckung`.
    pub art: String,
    /// Schlüssel des Baustoffs, wie ihn Schichten und IFC verwenden.
    pub baustoff: Option<String>,
    pub bezeichnung: String,
    pub menge: f64,
    pub einheit: Einheit,
    /// Schicht- oder Bauteildicke in Metern, wenn der Preis davon abhängt.
    pub dicke: Option<f64>,
    /// Kurzer Rechenweg mit Abzügen.
    pub herleitung: String,
}

/// Alle Mengen des Projekts.
pub(crate) fn liste(_m: &Modellstand) -> Vec<Posten> {
    Vec::new()
}
