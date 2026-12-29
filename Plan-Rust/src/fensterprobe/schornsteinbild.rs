//! BIM-37 · Schornstein durch zwei Decken und das Satteldach im echten
//! Fenster. Grundlage ist der Keller am Hang, alle Maße und Quellen sind frei
//! gewählt. Dieselben Aufträge laufen in den Tests.
use super::{dachbild, kellerbild};
use crate::{
    app::Plan,
    baukoerper::dach::{Aenderung, Dach, Form, Kante, Teil, TYPEN},
    kern::Pt,
    schornstein::{Bereich, Vorgang},
    werkbereich,
};
use serde_json::{json, Value};

pub(super) const NAMEN: [&str; 6] = [
    "Schornstein-Uebersicht",
    "Schornstein-Maske",
    "Schornstein-Mangel",
    "Schornstein-Grundriss",
    "Schornstein-Schnitt",
    "Schornstein-3D",
];

pub(crate) const DACH: &str = "sattel";

/// Satteldach 10 × 8 m mit Neigung 3 : 4 und First bei y = 4.
pub(crate) fn dach(p: &mut Plan) {
    let ring = [(0., 0.), (10., 0.), (10., 8.), (0., 8.)].map(|(x, y)| Pt::new(x, y)).to_vec();
    let (t, g) = (Kante::Traufe, Kante::Giebel);
    let d = Dach {
        id: DACH.into(),
        name: "Satteldach".into(),
        level: p.book.identity.part("storey", 1),
        traufe: 3.,
        ueberstand: 0.5,
        typ: TYPEN[0].key.into(),
        form: Form::Sattel,
        umriss: ring.clone(),
        teile: vec![Teil { ring, kanten: vec![t, g, t, g], neigung: 0.75f64.atan().to_degrees(), profil: None }],
        gauben: Vec::new(),
        ablaeufe: Vec::new(),
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    };
    p.dach_setzen(Aenderung::Neu(d)).expect("Satteldach");
}

pub(crate) fn zug() -> Value {
    json!({"vorgang": "zug", "angabe": {
        "von": 0, "fuss": 0.0, "ort": {"x": 6.0, "y": 2.5}, "breite": 0.2, "tiefe": 0.2,
        "schalen": [
            {"art": "innenrohr", "dicke": 0.02, "baustoff": "Schamotte"},
            {"art": "daemmung", "dicke": 0.04, "baustoff": "Mineralfaser"},
            {"art": "mantel", "dicke": 0.06, "baustoff": "Leichtbeton"}],
        "fuge": 0.02, "ueber_dach": 1.6,
        "abstand": {"meter": 0.05, "beleg": {"quelle": "Synthetische Prüfangabe", "stand": "2026-12-28"}},
        "reinigung": [{"ebene": 0, "hoehe": 0.4, "breite": 0.15, "hoch": 0.3, "seite": 1}]}})
}
/// Ofen im Erdgeschoss, angeschlossen an den ersten Zug.
pub(crate) fn ofen() -> Value {
    json!({"vorgang": "feuerstaette", "angabe": {
        "art": "ofen", "ebene": 1, "ort": {"x": 6.0, "y": 3.6}, "breite": 0.5, "tiefe": 0.45, "hoehe": 1.1,
        "baustoff": "Stahl mit Schamotte", "anschluss": {"zug": 1, "hoehe": 1.5, "durchmesser": 0.15}}})
}
pub(crate) fn vorgang(v: &Value) -> Vorgang {
    serde_json::from_value(v.clone()).expect("Vorgang")
}
pub(crate) fn tu(p: &mut Plan, v: &Value) -> String {
    werkbereich::ausfuehren::<Bereich>(p, &vorgang(v)).expect("Schornstein")
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.keller = Default::default();
    p.schornstein = Default::default();
    kellerbild::haus(p, "Schornstein");
    dach(p);
    tu(p, &zug());
    tu(p, &ofen());
    match ix {
        0 => werkbereich::oeffnen::<Bereich>(p),
        1 => werkbereich::bearbeiten::<Bereich>(p, "ZU-01"),
        2 => {
            // Unter dem First passt der Zug in keine Dachfläche.
            let mut v = zug();
            v["bauteil"] = json!("ZU-01");
            v["angabe"]["ort"]["y"] = json!(3.9);
            v["angabe"]["ort"]["x"] = json!(7.5);
            tu(p, &v);
            werkbereich::oeffnen::<Bereich>(p);
        }
        3 => {
            p.switch_floor(1);
        }
        4 => dachbild::schnitt(p, Pt::new(6., -2.), Pt::new(6., 10.)),
        _ => {
            p.perspective = true;
            p.view.pitch = -0.35;
            p.view.yaw = -0.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_schornsteinbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.schornstein.open, ix < 3, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 4, "{}", NAMEN[ix]);
            let s = crate::schornstein::auswerten(&p.doc, &p.book).unwrap();
            assert_eq!(!s.befunde.is_empty(), ix == 2, "{}: {:?}", NAMEN[ix], s.befunde);
        }
    }
}
