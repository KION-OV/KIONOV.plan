//! BIM-40 · Reihe aus drei Häusern im echten Fenster. Das Haus und die Reihe
//! entstehen über dieselbe Fachoperation wie von Hand.
use super::{dachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    hausgruppe::beispiel,
    kern::Pt,
};

pub(super) const NAMEN: [&str; 7] = [
    "Haeuser-Formular",
    "Haeuser-Lageplan",
    "Haeuser-Grundriss",
    "Haeuser-3D",
    "Haeuser-Schnitt",
    "Haeuser-Raumliste",
    "Haeuser-IFC",
];

fn projekt(p: &mut Plan, reihe: bool) {
    technikbild::schliessen(p);
    p.hausgruppe = Default::default();
    p.section.open = false;
    p.out.open = false;
    let (d, b) = beispiel::haus().expect("Haus");
    p.load_project(d, b, "Reihenhaus");
    p.entry.open = false;
    p.perspective = false;
    p.tool(Tool::Select);
    p.fit = true;
    if reihe {
        p.hausgruppe_setzen(&beispiel::reihe()).expect("Reihe");
    }
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    projekt(p, ix > 0);
    match ix {
        0 => {
            p.hausgruppe_oeffnen();
            p.hausgruppe_formular_probe();
        }
        1 => p.hausgruppe_oeffnen(),
        // Das mittlere Haus in der Zeichnung, die Nachbarn blass daneben.
        2 => assert!(p.haus_wechseln("haus-2")),
        3 => {
            p.perspective = true;
            p.bau.gap = 0.;
            p.bau.cap = true;
            (p.view.yaw, p.view.pitch) = (-0.6, 0.5);
        }
        // Quer durch alle drei Häuser und beide Fugen.
        4 => dachbild::schnitt(p, Pt::new(-1.5, 3.), Pt::new(19.6, 3.)),
        n => {
            p.out.open = true;
            p.out.tab = if n == 5 { 1 } else { 4 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_reihe_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.hausgruppe.open, ix <= 1, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 4, "{}", NAMEN[ix]);
            assert_eq!(p.book.hausgruppe.haeuser.len(), if ix == 0 { 0 } else { 3 }, "{}", NAMEN[ix]);
        }
    }
}
