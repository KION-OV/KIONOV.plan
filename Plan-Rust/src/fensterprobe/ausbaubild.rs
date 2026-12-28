//! BIM-41 · Büroraum mit Hohlboden, Rasterdecke, Sockelleiste und Fliesen im
//! echten Fenster. Maße nach `Test/BIM-41/Pruefblatt.md`.
use crate::{
    app::{Plan, Tool},
    ausbau::{Auftrag, Ort, Revision},
    kern::Pt,
};

pub(super) const NAMEN: [&str; 4] =
    ["Ausbau-Buero-Grundriss", "Ausbau-Buero-Fenster", "Ausbau-Buero-3D", "Ausbau-Buero-Schnitt"];
const MITTE: Pt = Pt { x: 3., y: 2.5 };

fn anlegen(p: &mut Plan, typ: &str, waende: Vec<u32>) -> u32 {
    Auftrag::Anlegen { ebene: 0, typ: typ.into(), ort: Ort::Raum { punkt: MITTE }, waende }.ausfuehren(p).expect("Ausbau");
    p.book.ausbau.liste.keys().next_back().copied().expect("Bauteil")
}

fn raum(p: &mut Plan) {
    super::tuerbild::buero(p);
    let boden = anlegen(p, "FB-06", vec![]);
    Auftrag::Hoehe { ausbau: boden, hoehe: Some(0.16) }.ausfuehren(p).expect("Aufbauhöhe");
    Auftrag::Revision { ausbau: boden, oeffnungen: vec![Revision { punkt: Pt::new(5., 4.), mass: [0.6, 0.6] }] }
        .ausfuehren(p)
        .expect("Revisionsöffnung");
    let decke = anlegen(p, "DB-04", vec![]);
    Auftrag::Hoehe { ausbau: decke, hoehe: Some(2.6) }.ausfuehren(p).expect("Deckenhöhe");
    anlegen(p, "WB-04", vec![2]);
    anlegen(p, "SL-01", vec![2, 3, 4]);
    p.tool(Tool::Select);
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.ausbau.fenster = false;
    raum(p);
    match ix {
        1 => p.ausbau_oeffnen(MITTE),
        2 => {
            p.perspective = true;
            p.view.pitch = 0.62;
            p.view.yaw = -0.5;
        }
        3 => super::dachbild::schnitt(p, Pt::new(2.6, -1.), Pt::new(2.6, 6.)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_zum_ausbau_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.section.open, ix == 3, "{}", NAMEN[ix]);
            assert_eq!(p.ausbau.fenster, ix == 1, "{}", NAMEN[ix]);
            assert_eq!(p.book.ausbau.liste.len(), 4);
        }
    }
}
