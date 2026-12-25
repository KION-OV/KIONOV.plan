//! Decken und Wände aus Brettsperrholz. Gesucht wird der dünnste Typ der
//! hinterlegten Produktreihe.
use super::*;
use crate::brettsperrholz::{suche, Eingabe};

pub(super) fn suchen(a: &Auftrag, t: &Körper, e: &Eingabe) -> Vorschlag {
    match suche::suchen(&t.id, e, &a.stand.system, a.run, a.netz, a.lauf) {
        Err(grund) => Vorschlag::offen(t, 31, grund),
        Ok(x) => {
            let mut v = Vorschlag {
                bauteil: t.id.clone(),
                nachweis: 31,
                geprueft: x.geprueft,
                quellen: x.quellen,
                eingabe: x.eingabe,
                ..Default::default()
            };
            let [vorher, nachher] = x.aufbau;
            v.angaben.push(angabe("Aufbau", vorher, nachher, "", true));
            let [vorher, nachher] = x.dicke_mm.map(zahl);
            v.angaben.push(angabe("Dicke", vorher, nachher, "mm", true));
            eintragen(&mut v, x.urteil);
            v
        }
    }
}
