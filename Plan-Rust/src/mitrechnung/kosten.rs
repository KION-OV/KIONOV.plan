//! KOS-02 · Baukosten des ganzen Gebäudes ab dem ersten Strich.

use super::{Abbruch, Fach, Modellstand, Rechner, Stand};

pub(crate) struct Kosten;

impl Rechner for Kosten {
    fn fach(&self) -> Fach {
        Fach::Kosten
    }
    fn rechne(&self, _m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        if abbruch.gesetzt() {
            return Ok(None);
        }
        Ok(Some(Stand { offen: vec!["Noch nicht angebunden.".into()], ..Default::default() }))
    }
}
