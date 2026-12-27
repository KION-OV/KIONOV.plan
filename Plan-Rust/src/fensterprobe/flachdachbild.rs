//! BIM-25 · Flachdachgefälle im echten Fenster. Dach, Attika, Abläufe,
//! Gefälledämmung und Notwege entstehen mit denselben Fachoperationen wie in
//! der Bedienung. Alle Kennwerte sind frei gewählte Prüfwerte ohne Normbezug.
use super::dachbild::{dach, haus, schnitt};
use crate::{
    app::Plan,
    baukoerper::dach::{Ablauf, Aenderung, Form},
    einstieg::Action,
    flachdach::{Notweg, Vorgang, Wegart},
    kern::Pt,
    trinkwasser::{block::Block, Angabe, Quelle},
};

pub(super) const NAMEN: [&str; 5] = [
    "Flachdachgefaelle-Aufsicht",
    "Flachdachgefaelle-Schnitt",
    "Flachdachgefaelle-3D",
    "Flachdachgefaelle-Bereich",
    "Flachdachgefaelle-Formular",
];

fn werte(liste: &[(&str, f64)]) -> Block {
    let mut b = Block::default();
    for (k, wert) in liste {
        let quelle = Quelle { titel: "Synthetischer Prüfwert".into(), stand: "BIM-25".into(), fundstelle: String::new() };
        b.angaben.insert(k.to_string(), Angabe { wert: *wert, quelle });
    }
    b
}

/// Flachdach mit Attika, zwei Abläufen, 2 % Gefälle, Notüberlauf im Westen und
/// Notablauf im Osten.
fn gefaelle(p: &mut Plan) {
    let id = dach(p, Form::Flach);
    p.dach_attika(&id, Some(0.35)).expect("Attika");
    for (i, x) in [2., 10.].into_iter().enumerate() {
        let ablauf = Ablauf { id: format!("ablauf-{i}"), name: format!("Ablauf {}", i + 1), ort: Pt::new(x, 4.), durchmesser: None };
        p.dach_setzen(Aenderung::Ablauf { dach: id.clone(), ablauf }).expect("Ablauf");
    }
    let weg = |art: Wegart, x: f64, breite: f64, hoehe: f64| Vorgang::Notweg {
        dach: id.clone(),
        notweg: Notweg {
            id: String::new(),
            name: String::new(),
            art,
            ort: Pt::new(x, 4.),
            breite,
            hoehe,
            ueber: 40.,
            angaben: werte(&[("leistung", 2.5), ("druckhoehe", 35.)]),
        },
    };
    for v in [
        Vorgang::Gefaelle {
            dach: id.clone(),
            gefaelle: 2.,
            mindestdicke: 80.,
            angaben: werte(&[("anschluss", 150.), ("spende", 300.)]),
        },
        weg(Wegart::Ueberlauf, 0.3, 400., 100.),
        weg(Wegart::Ablauf, 10.8, 100., 0.),
    ] {
        p.flachdach_setzen(&v).expect("Gefälle");
    }
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    *p.flachdach = Default::default();
    haus(p);
    gefaelle(p);
    match ix {
        0 => p.perspective = false,
        1 => schnitt(p, Pt::new(-1., 4.), Pt::new(13., 4.)),
        2 => {
            p.perspective = true;
            p.view.pitch = 0.75;
            p.view.yaw = -0.65;
        }
        _ => {
            p.perspective = false;
            p.run_entry_action(Action::Flachdach);
            if ix == 4 {
                p.flachdach_formular_probe();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_flachdachbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            let g = &p.book.flachdach.daecher;
            assert_eq!((g.len(), g[0].notwege.len()), (1, 2), "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 1, "{}", NAMEN[ix]);
            assert_eq!(p.flachdach.open, ix >= 3, "{}", NAMEN[ix]);
        }
    }
}
