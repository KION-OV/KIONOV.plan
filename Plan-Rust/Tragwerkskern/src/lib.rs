//! Tragwerkskern von KIONOV.
//!
//! Die Quellen stammen aus KIONOV.struct. Der Kern liest ein PLAN-Projekt als
//! Abbild, ordnet Bauteile und Lasten zu, vernetzt das Gebäude und rechnet
//! linear. Er enthält keine Oberfläche, liest und schreibt keine Dateien und
//! führt keine Bemessung aus. Umfang und Abweichungen stehen in `Herkunft.md`.
pub mod anschluss;
pub mod bettung;
pub mod bilanz;
pub mod fem;
pub mod gebaeude;
pub mod kurve;
pub mod lauf;
pub mod linienlager;
pub mod norm;
pub mod plan;
pub mod polster;
pub mod polygon;
mod schnitt;
pub mod stabschnitt;
pub mod streckenlast;
pub mod system;

use std::collections::BTreeMap;

/// Zeile der PLAN-Objekttabelle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zeile {
    pub floor: u32,
    pub local: u32,
    pub class: String,
    pub host: Option<String>,
    pub payload: Vec<u8>,
}
/// Ein gespeicherter Projektstand von PLAN mit seiner Revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abbild {
    pub project: Vec<u8>,
    pub rows: BTreeMap<String, Zeile>,
    pub nummer: u64,
    pub digest: String,
}
