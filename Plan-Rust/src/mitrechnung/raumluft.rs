//! LIVE-03 · Heizlast und Luftmengen je Raum, sobald Räume bestehen.

use super::{Abbruch, Fach, Modellstand, Rechner, Stand};

pub(crate) struct Raumluft;

impl Rechner for Raumluft {
    fn fach(&self) -> Fach {
        Fach::Raumluft
    }
    fn rechne(&self, _m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        if abbruch.gesetzt() {
            return Ok(None);
        }
        Ok(Some(Stand { offen: vec!["Noch nicht angebunden.".into()], ..Default::default() }))
    }
}
