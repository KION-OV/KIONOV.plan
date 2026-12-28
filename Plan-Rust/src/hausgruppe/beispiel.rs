//! Synthetisches Haus der Abnahme: 6,00 × 10,00 m, zwei Geschosse, je Geschoss
//! zwei Räume. Die Maße stehen in Plan-Rust/Test/BIM-40/Handrechnung.md.
use super::vorgang::Muster;
use super::*;
use crate::gebaeude::{Floor, House, Plate};
use crate::kern::Kind;

fn geschoss(erste: u32, hoehe: f64, eg: bool) -> Doc {
    let p = Pt::new;
    let (l, r, o, u) = (0.15, 5.85, 0.15, 9.85);
    let wand = |n: u32, a: Pt, b: Pt, thick: f64| Item {
        id: erste + n,
        kind: Kind::Wall,
        a,
        b,
        thick,
        height: hoehe,
        ..Default::default()
    };
    let oeffnung = |n: u32, kind: Kind, host: u32, thick: f64, x: f64, y: f64, breite: f64, height: f64| Item {
        id: erste + n,
        kind,
        a: p(x - breite * 0.5, y),
        b: p(x + breite * 0.5, y),
        thick,
        height,
        sill: if kind == Kind::Window { 0.9 } else { 0. },
        host: erste + host,
        ..Default::default()
    };
    Doc {
        items: vec![
            wand(0, p(l, u), p(r, u), 0.3),
            wand(1, p(r, u), p(r, o), 0.3),
            wand(2, p(r, o), p(l, o), 0.3),
            wand(3, p(l, o), p(l, u), 0.3),
            wand(4, p(l, 5.), p(r, 5.), 0.12),
            if eg {
                oeffnung(5, Kind::Door, 0, 0.3, 1.5, u, 1.0, 2.1)
            } else {
                oeffnung(5, Kind::Window, 0, 0.3, 1.5, u, 1.2, 1.4)
            },
            oeffnung(6, Kind::Window, 2, 0.3, 3., o, 2., 1.4),
            oeffnung(7, Kind::Door, 4, 0.12, 3., 5., 0.9, 2.1),
        ],
    }
}

/// Das Haus vor der Aufteilung, mit vier gleich dicken Außenwänden.
pub(crate) fn haus() -> R<(Doc, Book)> {
    let doc = geschoss(1, 2.6, true);
    let oben = geschoss(11, 2.5, false);
    let mut h = House::new(&doc)?;
    let plate = Plate::from_outline(h.roof.outline.clone(), false);
    h.levels.push(Floor { clear: 2.5, plate, plan: oben.into() });
    h.check(&doc)?;
    let mut book = Book { house: Some(h), ..Default::default() };
    crate::identitaet::reconcile(&Doc::default(), &Book::default(), &doc, &mut book);
    book.sync(&doc);
    Ok((doc, book))
}

/// Die Reihe der Abnahme: das mittlere Haus gespiegelt und 0,40 m höher.
pub(crate) fn reihe() -> Vorgang {
    Vorgang::Reihe {
        anzahl: 3,
        muster: Muster::Gespiegelt,
        art: Art::Zweischalig,
        fuge: 0.04,
        schale: Some(0.175),
        hoehen: vec![0.4, 0.],
        stoff: "Mineralwolle".into(),
    }
}
