//! PLN-07 · Angeordnete und versetzte Beschriftungen im echten Fenster.
use super::{hotelbild, kellerbild, technikbild};
use crate::{
    app::Plan,
    kern::{Item, Kind, Op, Pt},
    mitrechnung::dienst::Dienst,
    referenzgebaeude::{bauen, geschoss, wand, LISTE},
    text::{
        schild::{Ansicht, Handlage},
        Auftrag,
    },
};

pub(super) const NAMEN: [&str; 5] = [
    "Beschriftung-Hotel-OG1",
    "Beschriftung-Hotel-Schnitt",
    "Beschriftung-Keller",
    "Beschriftung-Versetzt",
    "Beschriftung-Versetzt-Wand-verschoben",
];

/// Referenzwohnhaus mit einem Maß, dessen Zahl südlich vom Haus steht.
fn versetzt(p: &mut Plan, schieben: bool) {
    let g = &LISTE[0];
    let mut q = bauen(g).expect(g.name);
    geschoss(&mut q, 1).expect("Erdgeschoss");
    p.show_reference(g, q);
    let id = p.doc.items.iter().map(|i| i.id).max().unwrap_or(0) + 1000;
    let (a, b) = (Pt::new(0., 8.), Pt::new(4., 8.));
    assert!(p.execute(&[Op::Add { item: Item { id, kind: Kind::Dim, a, b, ..Item::default() } }]));
    let id = p.doc.items.iter().rev().find(|i| i.kind == Kind::Dim).expect("Maß").id;
    let lage = Handlage {
        ansicht: Ansicht::Grundriss { ebene: p.book.index() },
        schild: format!("mass:{id}"),
        anker: Pt::new(2., 8.),
        ort: Pt::new(2., 10.5),
    };
    Auftrag::SchildVersetzen { id: None, lage }.ausfuehren(p).expect("Beschriftung");
    if schieben {
        let d = wand(p, (Pt::new(4., 5.9), Pt::new(4., 9.))).expect("Wand D");
        assert!(p.execute(&[Op::Move { id: d, dx: 0.5, dy: 0. }]));
        let mut mass = p.doc.items.iter().find(|i| i.id == id).expect("Maß").clone();
        mass.b.x = 4.5;
        assert!(p.execute(&[Op::Set { item: mass }]));
    }
    p.perspective = false;
    p.section.open = false;
    p.select(None);
    p.fit = true;
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    p.entry.open = false;
    p.mitrechnung.dienst = Dienst::default(); // ohne erfundene Prüfwerte
    match ix {
        0 => {
            hotelbild::screen(p, 1);
            hotelbild::screen(p, 4);
        }
        1 => {
            hotelbild::screen(p, 1);
            hotelbild::screen(p, 7);
        }
        2 => {
            kellerbild::haus(p, "Keller am Hang");
            p.perspective = false;
        }
        _ => versetzt(p, ix == 4),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_beschriftungsbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.section.open, ix == 1, "{}", NAMEN[ix]);
            assert_eq!(p.book.texte.lagen.len(), usize::from(ix >= 3), "{}", NAMEN[ix]);
        }
    }
}
