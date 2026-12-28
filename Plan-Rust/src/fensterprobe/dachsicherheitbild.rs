//! BIM-26 · Absturzsicherung und Schneefang im echten Fenster. Satteldach und
//! Flachdach mit Attika entstehen über dieselben Fachoperationen wie von Hand.
//! Alle Werte und Quellen sind frei erfunden.
use super::dachbild;
use crate::{
    app::{Plan, Tool},
    baukoerper::dach::daecher,
    dachsicherheit::{Bauteil, Beleg, Grenze, Lage, Ort, Strecke, Vorgabe, Vorgang, Wert},
    kern::Pt,
};

pub(super) const NAMEN: [&str; 6] = [
    "Dachsicherheit-Satteldach",
    "Dachsicherheit-Flachdach",
    "Dachsicherheit-Formular",
    "Dachsicherheit-Aufsicht",
    "Dachsicherheit-3D",
    "Dachsicherheit-Schnitt",
];
/// Westseite des Haupthauses im Dachmodell.
const WEST: (usize, usize) = (0, 3);

fn grenzwerte(dach: &str, werte: &[(Grenze, f64)]) -> Vorgang {
    let mut v = Vorgabe { dach: dach.into(), ..Default::default() };
    for (g, wert) in werte {
        let beleg = Beleg { quelle: "Synthetische Festlegung".into(), stand: "Prüfstand 2026-12".into() };
        v.setzen(*g, Some(Wert { wert: *wert, beleg }));
    }
    Vorgang::Grenzwerte { grenzwerte: v }
}
fn teil(id: &str, name: &str, dach: &str, lage: Lage) -> Vorgang {
    Vorgang::Bauteil { bauteil: Bauteil { id: id.into(), name: name.into(), dach: dach.into(), lage } }
}
fn weg(id: &str, name: &str, dach: &str, punkte: &[(f64, f64)]) -> Vorgang {
    let punkte = punkte.iter().map(|p| Ort::neu((0, 0), Pt::new(p.0, p.1))).collect();
    teil(id, name, dach, Lage::Wartungsweg { breite: 0.6, punkte })
}
fn haus(p: &mut Plan, bild: usize) -> String {
    p.solar = Default::default();
    p.dachsicherheit = Default::default();
    dachbild::screen(p, bild);
    daecher(&p.book)[0].id.clone()
}
/// Anschlagpunkte und Schneefang als Vorschlag, dazu Seil und Wartungsweg.
fn satteldach(p: &mut Plan) {
    let d = haus(p, 0);
    let (teil_, kante) = WEST;
    p.dachsicherheit_setzen(&[
        grenzwerte(&d, &[(Grenze::Randabstand, 1.5), (Grenze::Seillaenge, 4.), (Grenze::Freiraum, 0.4)]),
        Vorgang::PunkteVorschlagen { id: "west".into(), dach: d.clone(), teil: teil_, kante },
        Vorgang::SchneefangVorschlagen { id: "fang".into(), dach: d.clone(), teil: teil_, kante, abstand: 0.6, seite: 0.3 },
        teil("seil", "Seil West", &d, Lage::Seilsystem { punkte: vec!["west-1".into(), "west-2".into()] }),
        weg("weg", "Weg 1", &d, &[(6., 0.6), (6., 7.4)]),
    ])
    .expect("Satteldach");
}
/// Zwei Punkte, ein Geländer an der Ostseite und ein Weg mit Knick. Ein Teil
/// des Dachrands bleibt mit Absicht offen.
fn flachdach(p: &mut Plan) {
    let d = haus(p, 4);
    let punkt = |id: &str, name: &str, x: f64, y: f64| {
        teil(id, name, &d, Lage::Anschlagpunkt { ort: Ort::neu((0, 0), Pt::new(x, y)) })
    };
    let werte = [(Grenze::Randabstand, 2.), (Grenze::Seillaenge, 4.), (Grenze::Umwehrung, 1.), (Grenze::Freiraum, 0.5)];
    p.dachsicherheit_setzen(&[
        grenzwerte(&d, &werte),
        punkt("ap1", "AP 1", 2.6, 2.6),
        punkt("ap2", "AP 2", 5.6, 5.4),
        weg("weg", "Weg 1", &d, &[(1., 4.), (8.6, 4.), (8.6, 6.8)]),
    ])
    .expect("Flachdach");
    let stand = p.dachsicherheit_stand();
    let ost: Vec<Strecke> =
        stand.daecher[0].rand.iter().filter(|r| r.a.x.min(r.b.x) > 11.).map(|r| Strecke { von: r.a, bis: r.b }).collect();
    let g = teil("gel", "Geländer Ost", &d, Lage::Gelaender { hoehe: 1.1, strecken: ost });
    p.dachsicherheit_setzen(&[g]).expect("Geländer");
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    match ix {
        0 => {
            satteldach(p);
            p.dachsicherheit_oeffnen(None);
        }
        1 => {
            flachdach(p);
            p.dachsicherheit_oeffnen(None);
        }
        2 => {
            flachdach(p);
            p.dachsicherheit_oeffnen(None);
            p.dachsicherheit_bearbeiten("weg");
        }
        3 => {
            satteldach(p);
            p.perspective = false;
            p.tool(Tool::Select);
        }
        4 => {
            flachdach(p);
            p.perspective = true;
            p.view.pitch = 0.62;
            p.view.yaw = -0.5;
        }
        _ => {
            satteldach(p);
            // Quer durch die Westtraufe, den Schneefang und den Wartungsweg.
            dachbild::schnitt(p, Pt::new(-1.5, 3.2), Pt::new(13.5, 3.2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_zur_dachsicherheit_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.dachsicherheit.open, ix <= 2, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 5, "{}", NAMEN[ix]);
            let stand = p.dachsicherheit_stand();
            assert!(stand.daecher.len() == 1 && stand.daecher[0].fehler.is_none(), "{}", NAMEN[ix]);
            // Offen bleibt nur der Dachrand, alle Bauteile liegen richtig.
            assert_eq!(stand.maengel(), 1, "{}: {:?}", NAMEN[ix], stand.daecher[0].befunde);
        }
        // Schneefang, Wartungsweg und die Punkte nahe der Schnittlinie.
        let z = crate::dachsicherheit::schnitt(&p.book, Pt::new(-1.5, 3.2), Pt::new(13.5, 3.2));
        assert!(!z.is_empty());
    }
}
