//! BIM-23 · Gründach im echten Fenster. Dach, Attika, Abläufe und Begrünung
//! entstehen mit denselben Fachoperationen wie in der Bedienung. Lasten,
//! Beiwerte und Breiten sind frei gewählte Prüfwerte ohne Normbezug.
use super::dachbild::{dach, haus, schnitt};
use crate::{
    app::Plan,
    baukoerper::dach::{Ablauf, Aenderung, Form},
    einstieg::Action,
    gruendach::{Art, Durchdringung, Feld, Schichten, Vorgang},
    kern::Pt,
    trinkwasser::{block::Block, Angabe, Quelle},
};

pub(super) const NAMEN: [&str; 5] =
    ["Gruendachaufsicht", "Gruendachschnitt", "Gruendach-3D", "Gruendachbereich", "Gruendachformular"];

fn werte(liste: &[(&str, f64)]) -> Block {
    let mut b = Block::default();
    for (k, wert) in liste {
        let quelle = Quelle { titel: "Synthetischer Prüfwert".into(), stand: "BIM-23".into(), fundstelle: String::new() };
        b.angaben.insert(k.to_string(), Angabe { wert: *wert, quelle });
    }
    b
}

/// Flachdach mit Attika, zwei Abläufen, Lichtkuppel und zwei Begrünungen.
fn gruendach(p: &mut Plan) {
    let id = dach(p, Form::Flach);
    p.dach_attika(&id, Some(0.35)).expect("Attika");
    for (i, x) in [2., 10.].into_iter().enumerate() {
        let ablauf = Ablauf { id: format!("ablauf-{i}"), name: format!("Ablauf {}", i + 1), ort: Pt::new(x, 4.) };
        p.dach_setzen(Aenderung::Ablauf { dach: id.clone(), ablauf }).expect("Ablauf");
    }
    let feld = |name: &str, art: Art, umriss: Vec<Pt>, substrat: f64, lasten: [f64; 2], beiwert: f64| Vorgang::Feld {
        dach: id.clone(),
        feld: Feld {
            id: String::new(),
            name: name.into(),
            art,
            umriss,
            schichten: Schichten { substrat, draen: 25., schutz: 5., ..Default::default() },
            angaben: werte(&[
                ("trocken", lasten[0]),
                ("nass", lasten[1]),
                ("beiwert", beiwert),
                ("neigung", 5.),
                ("substrat", 80.),
            ]),
        },
        dachtyp: Some("gruendach-platte".into()),
    };
    let beet = [(6.8, 4.6), (9., 4.6), (9., 6.8), (6.8, 6.8)].map(|(x, y)| Pt::new(x, y)).to_vec();
    let kuppel = Durchdringung { id: String::new(), name: "Lichtkuppel".into(), ort: Pt::new(4., 6.), breite: 1., tiefe: 1. };
    for v in [
        feld("Dachgarten", Art::Extensiv, Vec::new(), 100., [1.2, 1.6], 0.4),
        feld("Staudenbeet", Art::Intensiv, beet, 220., [2.4, 3.3], 0.2),
        Vorgang::Durchdringung { dach: id.clone(), durchdringung: kuppel },
        Vorgang::Angaben {
            dach: id.clone(),
            kies: 60.,
            angaben: werte(&[
                ("rand", 0.5),
                ("ablauf", 0.4),
                ("durchdringung", 0.5),
                ("attika", 0.1),
                ("kies_trocken", 0.8),
                ("kies_nass", 0.9),
                ("kies_beiwert", 0.8),
            ]),
        },
    ] {
        p.gruendach_setzen(&v).expect("Begrünung");
    }
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    *p.gruendach = Default::default();
    haus(p);
    gruendach(p);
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
            p.run_entry_action(Action::Gruendach);
            if ix == 4 {
                p.gruendach_formular_probe();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    /// Die Ablaufnamen stehen im Grundriss auf hellem Grund über den Streifen.
    #[test]
    fn ablaufnamen_stehen_auf_eigenem_grund() {
        use eframe::egui::{vec2, FullOutput, Pos2, RawInput, Rect, Shape};
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        screen(&mut p, 0);
        let schirm = Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.)));
        let mut bild = FullOutput::default();
        for _ in 0..4 {
            bild = c.run(RawInput { screen_rect: schirm, ..Default::default() }, |c| {
                p.ui(c);
            });
        }
        let formen: Vec<_> = bild.shapes.iter().map(|s| &s.shape).collect();
        let namen: Vec<bool> = formen
            .windows(2)
            .filter_map(|w| match (w[0], w[1]) {
                (grund, Shape::Text(t)) if t.galley.text().starts_with("Ablauf ") => {
                    let r = Rect::from_min_size(t.pos, t.galley.size());
                    Some(matches!(grund, Shape::Rect(g) if g.rect.contains_rect(r)))
                }
                _ => None,
            })
            .collect();
        assert_eq!(namen, [true, true]);
    }

    #[test]
    fn jedes_gruendachbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            let g = crate::gruendach::alle(&p.book);
            assert_eq!((g.len(), g[0].felder.len()), (1, 2), "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 1, "{}", NAMEN[ix]);
            assert_eq!(p.gruendach.open, ix >= 3, "{}", NAMEN[ix]);
        }
    }
}
