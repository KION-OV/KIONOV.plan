//! BIM-20 · Schmaler Zugang zu den Umbauoperationen für das
//! Referenzwohnhaus. Bestand, Eingriff und Umbauakte bleiben dieselben
//! Vorgänge wie im Umbaufenster.
use super::{eingriff, staende::Role, *};

type R<T> = Result<T, String>;

impl Plan {
    /// Hält den Arbeitsstand als Bestand fest.
    pub(crate) fn umbau_bestand(&mut self, quelle: &str) -> R<()> {
        self.record_stock(quelle)
    }
    /// Teilabbruch einer Wand des aktiven Geschosses, Maße ab Wandanfang.
    pub(crate) fn umbau_teilabbruch(&mut self, wand: u32, von: f64, bis: f64) -> R<()> {
        eingriff::preview(self, &[eingriff::Edit::Cut(wand, von, bis)])?.apply(self)
    }
    /// Legt den Arbeitsstand in der Umbauakte ab und nennt die Standnummer.
    pub(crate) fn umbau_stand(&mut self, bestand: bool, titel: &str) -> R<u32> {
        self.save_state(if bestand { Role::Survey } else { Role::Phase }, titel, None)
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zustand {
    Bestand,
    Rueckbau,
    Neubau,
}
/// Eine Zeile der Umbaubilanz mit dem Nettovolumen in m³.
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct Zeile {
    pub zustand: Zustand,
    pub ebene: usize,
    pub id: u32,
    pub volumen: f64,
}
#[cfg(test)]
pub(crate) fn bilanz(d: &Doc, b: &Book) -> Vec<Zeile> {
    Report::compare(&b.phases, &Baseline::read(d, b))
        .rows
        .iter()
        .filter_map(|r| {
            let zustand = match r.stage {
                Stock => Zustand::Bestand,
                Removed => Zustand::Rueckbau,
                Added => Zustand::Neubau,
                _ => return None,
            };
            Some(Zeile { zustand, ebene: r.ix, id: r.item.id, volumen: r.wall })
        })
        .collect()
}
/// Druckfertiges Umbaupaket zwischen zwei Ständen der Akte.
#[cfg(test)]
pub(crate) fn umbauplaene(p: &Plan, von: u32, bis: u32) -> R<ausgabe::Files> {
    ausdruck::package(p, von, bis)
}
