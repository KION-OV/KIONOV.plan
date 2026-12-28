//! LIVE-02 · Vordimensionierung und Auslastung beim Zeichnen.

use super::{Abbruch, Fach, Modellstand, Rechner, Stand};

pub(crate) struct Tragwerk;

impl Rechner for Tragwerk {
    fn fach(&self) -> Fach {
        Fach::Tragwerk
    }
    fn rechne(&self, _m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        if abbruch.gesetzt() {
            return Ok(None);
        }
        Ok(Some(Stand { offen: vec!["Noch nicht angebunden.".into()], ..Default::default() }))
    }
}
