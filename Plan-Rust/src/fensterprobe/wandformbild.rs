//! BIM-46 · Gebogene und geneigte Wände im echten Fenster. Das Prüfmodell steht
//! mit seinen Sollwerten in Plan-Rust/Test/BIM-46/Handrechnung.md, alle Maße
//! sind frei gewählt. Dieselben Aufträge laufen in den Tests.
use super::{dachbild, fachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    baukoerper::wandform::auftrag::{Auftrag, Bereich},
    detail::{Book, Spec},
    kern::{Doc, Item, Kind, Pt},
    werkbereich,
};
use serde_json::{json, Value};

pub(super) const NAMEN: [&str; 5] =
    ["Wandformen-Uebersicht", "Wandformen-Maske", "Wandformen-Grundriss", "Wandformen-Schnitt", "Wandformen-3D"];

pub(crate) const GENEIGT: u32 = 1;
pub(crate) const GEBOGEN: u32 = 2;
pub(crate) const GERADE: u32 = 3;

/// Drei Wände mit gleichem Aufbau und je einem Fenster, noch alle gerade.
pub(crate) fn modell() -> (Doc, Book) {
    let (mut doc, mut book) = (Doc::default(), Book::default());
    for (id, y, laenge) in [(GENEIGT, 0., 4.), (GEBOGEN, 4., 6.), (GERADE, 10., 4.)] {
        let wand = Item {
            id,
            kind: Kind::Wall,
            a: Pt::new(0., y),
            b: Pt::new(laenge, y),
            thick: 0.3,
            height: 2.5,
            ..Item::default()
        };
        let mitte = 0.5 * laenge;
        let fenster = Item {
            id: id + 10,
            kind: Kind::Window,
            a: Pt::new(mitte - 0.6, y),
            b: Pt::new(mitte + 0.6, y),
            height: 1.3,
            sill: 0.9,
            host: id,
            ..wand.clone()
        };
        doc.items.extend([wand, fenster]);
        let mut s = Spec::for_wall(300.);
        (s.outside, s.insulation, s.core, s.inside) = (15., 100., 170., 15.);
        book.walls.insert(id, s);
    }
    (doc, book)
}
pub(crate) fn neigen() -> Value {
    json!({"vorgang": "form", "wand": GENEIGT, "angabe": {"neigung": 0.1}})
}
pub(crate) fn biegen() -> Value {
    json!({"vorgang": "form", "wand": GEBOGEN, "angabe": {"stich": 1.0}})
}
pub(crate) fn auftrag(v: &Value) -> Auftrag {
    serde_json::from_value(v.clone()).expect("Auftrag")
}
pub(crate) fn tu(p: &mut Plan, v: &Value) -> String {
    werkbereich::ausfuehren::<Bereich>(p, &auftrag(v)).expect("Wandform")
}
/// Prüfmodell mit geneigter und gebogener Wand.
pub(crate) fn geformt() -> (Doc, Book) {
    let (doc, mut book) = modell();
    for v in [neigen(), biegen()] {
        book = auftrag(&v).anwenden(&doc, &book).expect("Wandform").0;
    }
    (doc, book)
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    fachbild::wohnhaus(p);
    p.section.open = false;
    let (doc, book) = modell();
    p.load_project(doc, book, "Wandformen");
    p.ng.agenda = false;
    p.perspective = false;
    p.view.single = false;
    p.tool(Tool::Select);
    p.select(None);
    p.fit = true;
    tu(p, &neigen());
    tu(p, &biegen());
    match ix {
        0 => werkbereich::oeffnen::<Bereich>(p),
        1 => p.wandform_oeffnen(GEBOGEN),
        2 => {}
        // Quer durch die Fenster der geneigten und der geraden Wand.
        3 => dachbild::schnitt(p, Pt::new(2., -1.), Pt::new(2., 11.)),
        _ => {
            p.perspective = true;
            p.view.pitch = 0.6;
            p.view.yaw = 0.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_wandformbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.wandformen.open, ix <= 1, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 3, "{}", NAMEN[ix]);
            assert_eq!(p.book.volumes.forms.0.len(), 2, "{}", NAMEN[ix]);
        }
    }
}
