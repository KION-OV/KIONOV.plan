//! Öffnung in der Dachplatte unter dem Dachaufbau.
//!
//! Auf einem Flachdach über dem obersten Geschoss liegt der Aufbau auf der
//! Dachplatte des Gebäudes. Jeder gültige Einbau führt seine Öffnung lotrecht
//! durch diese Platte weiter. 3D, Schnitt, Mengen, Umbauregister und IFC lesen
//! sie hier. Gespeichert wird nichts, die Öffnung folgt immer dem Einbau.
use super::*;
use crate::teilgeschoss::{platte as tp, schnittflaeche};

/// Kleinere Überdeckungen in m² sind Rechenreste.
const REST: f64 = 1e-6;

/// Durchdrungene Dachplatte, Höhen über dem Bezugsgeschoss des Dachs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Durchbruch {
    pub unten: f64,
    pub oben: f64,
    /// Fläche der Öffnung innerhalb der Platte.
    pub flaeche: f64,
}
/// Öffnung eines Einbaus in der Dachplatte.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loch {
    pub id: String,
    pub name: String,
    /// Umriss des Einbaus. Über den Plattenrand kann er hinausreichen.
    pub ring: Vec<Pt>,
    pub flaeche: f64,
}

/// Durchbruch unter diesem Einbau. Ein geneigtes Dach steht über der Platte,
/// dort bleibt sie geschlossen.
pub(super) fn unter(b: &Book, s: &Stand) -> Option<Durchbruch> {
    let h = b.house.as_ref()?;
    let oben = h.levels.len() - 1;
    if s.ebene != Some(oben) || s.neigung > FLACH_BIS || !s.gueltig() || h.roof.depth() <= 0. {
        return None;
    }
    let flaeche = schnittflaeche(&s.umriss, &h.roof.outline);
    let unten = h.levels[oben].clear;
    (flaeche > REST).then(|| Durchbruch { unten, oben: unten + h.roof.depth(), flaeche })
}

pub(crate) fn loecher(b: &Book) -> Vec<Loch> {
    if b.house.is_none() {
        return Vec::new();
    }
    let loch = |s: Stand| {
        let flaeche = s.platte?.flaeche;
        Some(Loch { id: s.einbau.id, name: s.einbau.name, ring: s.umriss, flaeche })
    };
    auswerten(b).into_iter().filter_map(loch).collect()
}
pub(crate) fn ringe(b: &Book) -> Vec<Vec<Pt>> {
    loecher(b).into_iter().map(|l| l.ring).collect()
}
/// Fläche, die alle Öffnungen aus der Dachplatte nehmen. Gültige Einbauten
/// überschneiden sich nicht.
pub(crate) fn abzug(b: &Book) -> f64 {
    loecher(b).iter().map(|l| l.flaeche).sum()
}
/// Geschnittene Strecken der Dachplatte ohne die Öffnungen.
pub(crate) fn strecken(b: &Book, spans: Vec<(f64, f64)>, a: Pt, e: Pt) -> Vec<(f64, f64)> {
    tp::ohne(&ringe(b), spans, a, e)
}
/// Öffnungen der gültigen Einbauten eines Dachs, für die Schichten darüber.
pub(crate) fn im_dach(b: &Book, dach: &str) -> Vec<Vec<Pt>> {
    if b.dacheinbauten.is_empty() {
        return Vec::new();
    }
    umrisse(b, dach).into_iter().filter(|u| u.gueltig).map(|u| u.ring).collect()
}
