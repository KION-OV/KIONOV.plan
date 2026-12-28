//! BIM-39 · Tore, Innentüren und Glastrennwand im echten Fenster. Beide Räume
//! entstehen über dieselben Fachoperationen wie von Hand. Maße nach
//! `Test/BIM-39/Pruefblatt.md`.
use crate::{
    app::{Plan, Tool},
    detail::Book,
    glaswand,
    kern::{Doc, Item, Kind, Pt},
    oeffnung::{Auftrag, Richtung},
};

pub(super) const NAMEN: [&str; 6] = [
    "Tore-Sturz-zu-niedrig",
    "Tore-3D",
    "Innentueren-Symbole",
    "Glastrennwand-Grundriss",
    "Glastrennwand-3D",
    "Glastrennwand-Schnitt",
];

fn laden(p: &mut Plan, name: &str, waende: &[([f64; 4], f64)], hoehe: f64) {
    let items = waende
        .iter()
        .zip(1..)
        .map(|((q, thick), id)| Item {
            id,
            kind: Kind::Wall,
            a: Pt::new(q[0], q[1]),
            b: Pt::new(q[2], q[3]),
            thick: *thick,
            height: hoehe,
            ..Item::default()
        })
        .collect();
    p.glaswand = Default::default();
    p.section.open = false;
    p.perspective = false;
    p.load_project(Doc { items, ..Doc::default() }, Book::default(), name);
}
fn setzen(p: &mut Plan, wand: u32, mitte: f64, bauart: &str, masse: Option<[f64; 2]>) -> u32 {
    Auftrag::Setzen {
        wand,
        mitte,
        bauart: bauart.into(),
        breite: masse.map(|m| m[0]),
        hoehe: masse.map(|m| m[1]),
        bruestung: None,
        band: None,
        richtung: Some(Richtung::Innen),
        verschattung: None,
    }
    .ausfuehren(p)
    .expect("Tür");
    p.doc.items.iter().map(|i| i.id).max().unwrap_or(0)
}
/// Garage, innen 3,50 × 6,00 m, mit Sektionaltor unter zu niedrigem Sturz.
fn garage(p: &mut Plan) -> u32 {
    let d = 0.3;
    laden(p, "Garage", &[([0., 0., 3.8, 0.], d), ([3.8, 0., 3.8, 6.3], d), ([3.8, 6.3, 0., 6.3], d), ([0., 6.3, 0., 0.], d)], 2.5);
    setzen(p, 1, 1.9, "tor_sektional", Some([2.5, 2.38]))
}
/// Büroraum, innen 6,00 × 5,00 m, mit Glastrennwand und Glastür.
pub(super) fn buero(p: &mut Plan) {
    let d = 0.2;
    laden(p, "Büro", &[([-0.1, -0.04, 6.1, -0.04], 0.08), ([6.1, -0.04, 6.1, 5.1], d), ([6.1, 5.1, -0.1, 5.1], d), ([-0.1, 5.1, -0.1, -0.04], d)], 3.);
    glaswand::Auftrag::alles(1, &Default::default()).ausfuehren(p).expect("Glastrennwand");
    setzen(p, 1, 1.6, "tuer_glas", None);
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    match ix {
        0 | 1 => {
            let id = garage(p);
            p.tool(Tool::Select);
            p.select((ix == 0).then_some(id));
        }
        2 => {
            // Je Wand eine Bauart, alle vier Symbole in einem Bild.
            let d = 0.2;
            laden(p, "Innentüren", &[([0., 0., 5., 0.], d), ([5., 0., 5., 4.], d), ([5., 4., 0., 4.], d), ([0., 4., 0., 0.], d)], 2.6);
            setzen(p, 1, 2.5, "tuer_pendel", None);
            setzen(p, 2, 2., "tuer_falt", None);
            setzen(p, 3, 2.5, "tuer_tasche", None);
            setzen(p, 4, 2., "tuer_glas", None);
            p.tool(Tool::Select);
        }
        3 => {
            buero(p);
            p.tool(Tool::Select);
            p.glaswand_oeffnen(1);
        }
        4 => buero(p),
        _ => {
            buero(p);
            // Längs durch den Raum, quer durch ein Glasfeld.
            super::dachbild::schnitt(p, Pt::new(2.6, -1.), Pt::new(2.6, 6.));
        }
    }
    if matches!(ix, 1 | 4) {
        p.perspective = true;
        p.view.pitch = 0.62;
        p.view.yaw = -0.5;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_zu_tueren_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.section.open, ix == 5, "{}", NAMEN[ix]);
            assert_eq!(p.book.glaswaende.is_empty(), ix < 3, "{}", NAMEN[ix]);
        }
    }
}
