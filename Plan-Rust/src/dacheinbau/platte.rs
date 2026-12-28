//! Öffnung in der Dachplatte unter dem Dachaufbau.
//!
//! Auf einem Flachdach über dem obersten Geschoss liegt der Aufbau auf der
//! Dachplatte des Gebäudes. Jeder gültige Einbau führt seine Öffnung lotrecht
//! durch diese Platte weiter. 3D, Schnitt, Mengen, Umbauregister und IFC lesen
//! sie hier. Gespeichert wird nichts, die Öffnung folgt immer dem Einbau.
//!
//! BIM-37: Ein Schornstein öffnet die Dachplatte auch unter einem geneigten
//! Dach. Seine Öffnung kommt aus dem Zug und steht nur in `ringe` und `abzug`,
//! ein vom Zug geführter Kamin zählt deshalb nicht noch einmal.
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
    if s.gefuehrt || s.ebene != Some(oben) || s.neigung > FLACH_BIS || !s.gueltig() || h.roof.depth() <= 0. {
        return None;
    }
    let flaeche = schnittflaeche(&s.umriss, &h.roof.outline);
    let unten = h.levels[oben].clear;
    (flaeche > REST).then(|| Durchbruch { unten, oben: unten + h.roof.depth(), flaeche })
}

/// Öffnungen der eigenen Einbauten, ohne die Schornsteine.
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
/// Umrisse aller Öffnungen, eigene Einbauten und Schornsteine.
pub(crate) fn ringe(b: &Book) -> Vec<Vec<Pt>> {
    let zuege = b.house.as_ref().map_or_else(Vec::new, |h| tp::loecher(b, h.levels.len()));
    loecher(b).into_iter().map(|l| l.ring).chain(zuege).collect()
}
/// Fläche, die alle Öffnungen aus der Dachplatte nehmen. Gültige Einbauten
/// überschneiden sich weder untereinander noch mit einem Zug.
pub(crate) fn abzug(b: &Book) -> f64 {
    let zuege = b.house.as_ref().map_or(0., |h| tp::abzug(b, h.levels.len(), &h.roof.outline));
    loecher(b).iter().map(|l| l.flaeche).sum::<f64>() + zuege
}
/// Geschnittene Strecken der Dachplatte ohne die Öffnungen.
pub(crate) fn strecken(b: &Book, spans: Vec<(f64, f64)>, a: Pt, e: Pt) -> Vec<(f64, f64)> {
    tp::ohne(&ringe(b), spans, a, e)
}
/// Öffnungen der gültigen Einbauten eines Dachs, für die Schichten darüber.
pub(crate) fn im_dach(b: &Book, dach: &str) -> Vec<Vec<Pt>> {
    if leer(b) {
        return Vec::new();
    }
    umrisse(b, dach).into_iter().filter(|u| u.gueltig).map(|u| u.ring).collect()
}
