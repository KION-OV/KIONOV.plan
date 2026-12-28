//! LIVE-03 · Wärmeverluste und Energiebedarf, sobald Räume bestehen.

use super::{Abbruch, Fach, Modellstand, Rechner, Stand};

pub(crate) struct Energie;

impl Rechner for Energie {
    fn fach(&self) -> Fach {
        Fach::Energie
    }
    fn rechne(&self, _m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        if abbruch.gesetzt() {
            return Ok(None);
        }
        Ok(Some(Stand { offen: vec!["Noch nicht angebunden.".into()], ..Default::default() }))
    }
}
