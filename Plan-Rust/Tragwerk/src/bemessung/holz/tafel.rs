//! Holztafelwände: Beplankung, Befestigungsabstand und Breite der Randrippen.
use super::*;
use crate::holztafel::{suche, Eingabe};

pub(super) fn suchen(a: &Auftrag, t: &Körper, e: &Eingabe) -> Vorschlag {
    match suche::suchen(&t.id, e, &a.stand.system, a.run, a.netz, a.lauf) {
        Err(grund) => Vorschlag::offen(t, 27, grund),
        Ok(x) => {
            let mut v = Vorschlag {
                bauteil: t.id.clone(),
                nachweis: 27,
                angaben: x.angaben,
                geprueft: x.geprueft,
                quellen: x.quellen,
                eingabe: x.eingabe,
                ..Default::default()
            };
            eintragen(&mut v, x.urteil);
            v
        }
    }
}
