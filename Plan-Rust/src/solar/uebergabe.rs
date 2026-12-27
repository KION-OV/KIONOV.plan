//! Übergabe an BUILDINGPHYSICS über die Projektion des gespeicherten Plans.
//!
//! Je Feld und Blickrichtung stehen Anzahl, Neigung, Azimut, Flächen und
//! Leistung bereit, dazu die Module als rechteckige Blöcke. Damit lässt sich
//! die Anlage dort ohne Abschreiben übernehmen. Der Ertrag entsteht nur in
//! BUILDINGPHYSICS. Was fehlt, ist `null` und steht unter „offen“.
use super::belegung::{auswerten, Feldstand, Platz};
use crate::detail::Book;
use crate::kern::Pt;
use serde_json::{json, Value};

/// Rechteckiger Block aus Modulen ohne Lücke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Block {
    pub spalten: u32,
    pub reihen: u32,
    pub mitte: Pt,
}
/// Teilt die gültigen Module einer Seite in möglichst wenige Blöcke: gleich
/// lange Folgen in aufeinanderfolgenden Reihen gehören zusammen.
pub(super) fn bloecke(f: &Feldstand, seite: usize) -> Vec<Block> {
    // Bei Doppelreihen folgt auf eine Reihe derselben Seite die übernächste.
    let schritt = f.seiten.len().max(1) as u32;
    let mut offen: Vec<(&Platz, &Platz, u32)> = Vec::new();
    for (von, bis) in super::schatten::zeilen(f).into_iter().filter(|z| z.0.seite == seite) {
        let passt = |x: &&mut (&Platz, &Platz, u32)| {
            x.0.platz[0] == von.platz[0]
                && x.1.platz[0] == bis.platz[0]
                && x.0.platz[1] + x.2 * schritt == von.platz[1]
        };
        match offen.iter_mut().find(passt) {
            Some(x) => (x.1, x.2) = (bis, x.2 + 1),
            None => offen.push((von, bis, 1)),
        }
    }
    let block = |(von, bis, reihen): (&Platz, &Platz, u32)| Block {
        spalten: bis.platz[0] - von.platz[0] + 1,
        reihen,
        mitte: (von.ecken[0] + bis.ecken[2]) * 0.5,
    };
    offen.into_iter().map(block).collect()
}

/// Angaben für die Projektion. `None` ohne Solaranlage.
pub(crate) fn uebergabe(b: &Book) -> Option<Value> {
    if b.solar.felder.is_empty() {
        return None;
    }
    let a = auswerten(b);
    let feld = |f: &Feldstand| {
        let x = b.solar.feld(&f.id)?;
        let m = b.solar.modul(&x.angabe.modul)?;
        let (breite, laenge) = m.mass(x.angabe.format);
        let fuge = x.angabe.fuge / 1000.;
        // Zwischen zwei Blockreihen derselben Seite, wie dort gemessen:
        // dachparallel in der Dachfläche, aufgeständert im Grundriss.
        let lichte = f.reihen.map_or(fuge, |r| r.abstand - r.tiefe);
        let seiten: Vec<_> = f
            .seiten
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let bloecke: Vec<_> = bloecke(f, i)
                    .iter()
                    .map(|k| json!({"spalten": k.spalten, "reihen": k.reihen, "mitte": k.mitte}))
                    .collect();
                json!({
                    "module": s.anzahl,
                    "neigung_grad": f.neigung,
                    // Ab Nord im Uhrzeigersinn, 0 bis unter 360.
                    "azimut_grad": s.azimut,
                    // Ab Süd, Ost negativ, wie im KlimaHaus-Programm.
                    "azimut_ab_sued_grad": s.azimut.map(|a| a - 180.),
                    "leistung_kwp": m.leistung.map(|l| l * s.anzahl as f64 / 1000.),
                    "bloecke": bloecke,
                })
            })
            .collect();
        Some(json!({
            "id": f.id,
            "name": f.name,
            "art": m.art,
            "dach": f.dachname,
            "ungueltige_module": f.ungueltig(),
            "nicht_pruefbar": f.fehler,
            "modul": {
                "name": m.name,
                // Entlang der Reihe und die Neigung hinauf.
                "breite_m": breite,
                "laenge_m": laenge,
                "flaeche_m2": m.flaeche(),
                "apertur_m2": m.apertur,
                "leistung_w": m.leistung,
                "quelle": m.beleg.quelle,
                "stand": m.beleg.stand,
            },
            "abstand_spalten_m": fuge,
            "abstand_reihen_m": lichte,
            "aufgestaendert": f.reihen.is_some(),
            "seiten": seiten,
            "offen": f.offen,
        }))
    };
    let felder: Vec<_> = a.felder.iter().filter_map(feld).collect();
    Some(json!({"schema": 1, "revision": b.solar.revision, "felder": felder}))
}
