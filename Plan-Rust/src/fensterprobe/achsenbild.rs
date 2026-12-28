//! BIM-33 · Achsraster im echten Fenster. Das Prüfgebäude ist synthetisch,
//! alle Maße sind frei gewählt und stehen mit Handrechnung in
//! Test/BIM-33/Achsraster.md. Dieselben Aufträge laufen in den Tests.
use super::{dachbild, fachbild, technikbild};
use crate::{
    achsen::{werkzeug::Modus, werkzeug::Zug, Auftrag},
    app::{Plan, Tool},
    baukoerper::gruendung::{Base, Footing, Form},
    detail::Book,
    gebaeude::House,
    kern::{Doc, Item, Kind, Pt},
    stuetze,
};

pub(super) const NAMEN: [&str; 6] = [
    "Achsraster-Grundriss",
    "Achsraster-Verschieben",
    "Achsraster-Teilraster",
    "Achsraster-Neu",
    "Achsraster-Schnitt",
    "Achsraster-3D",
];

pub(crate) const ZAHLEN: [f64; 5] = [0., 6., 12., 16.5, 22.5];
pub(crate) const BUCHSTABEN: [f64; 4] = [0., 5., 10., 15.];
pub(crate) const FUNDAMENT: &str = "EF-5B";

/// Drei Geschosse mit vier Außenwänden, je einem Fenster in den Wänden auf
/// den Achsen 5 und D und einer freien Innenwand im Erdgeschoss.
pub(crate) fn modell() -> (Doc, Book) {
    let p = Pt::new;
    let wand = |id: u32, a: Pt, b: Pt, thick: f64| Item { id, kind: Kind::Wall, a, b, thick, height: 3., ..Item::default() };
    let fenster = |id: u32, host: u32, a: Pt, b: Pt| Item {
        id,
        kind: Kind::Window,
        a,
        b,
        thick: 0.3,
        height: 1.4,
        sill: 0.9,
        host,
        ..Item::default()
    };
    let mut doc = Doc {
        items: vec![
            wand(1, p(0., 0.), p(22.5, 0.), 0.3),
            wand(2, p(22.5, 0.), p(22.5, 15.), 0.3),
            wand(3, p(0., 15.), p(22.5, 15.), 0.3),
            wand(4, p(0., 0.), p(0., 15.), 0.3),
            fenster(5, 2, p(22.5, 2.), p(22.5, 3.2)),
            fenster(6, 3, p(2., 15.), p(3.2, 15.)),
        ],
    };
    let mut h = House::new(&doc).expect("Umriss");
    for _ in 1..3 {
        h.add(&doc, true).expect("Geschoss");
    }
    doc.items.push(wand(90, p(9., 2.), p(9., 8.), 0.15));
    h.check(&doc).expect("Prüfgebäude");
    let mut book = Book { house: Some(h), ..Default::default() };
    let base = Base::floor(&book, 0);
    let mut einzel = Footing::new(base.clone(), Form::Pad, p(22.5, 4.4), p(22.5, 5.6), "Einzelfundament 5/B".into());
    einzel.id = FUNDAMENT.into();
    book.volumes.footings.bases.push(base);
    book.volumes.footings.items.push(einzel);
    (doc, book)
}
/// Raster 5 × 4 mit dem abweichenden Feld 3–4.
pub(crate) fn raster() -> Auftrag {
    Auftrag::Anlegen {
        ursprung: Pt::default(),
        drehung: 0.,
        felder_zahlen: vec![6., 6., 4.5, 6.],
        felder_buchstaben: vec![5.; 3],
        binden: true,
    }
}
/// Zwei Achsen je Richtung ab (30 | 0), um 30° gedreht.
pub(crate) fn teilraster() -> Auftrag {
    Auftrag::Anlegen {
        ursprung: Pt::new(30., 0.),
        drehung: 30.,
        felder_zahlen: vec![5.],
        felder_buchstaben: vec![4.],
        binden: true,
    }
}
/// 20 Stützen je Geschoss, eine freie Stütze und der Träger von 4/B nach 5/B.
pub(crate) fn tragwerk(p: &mut Plan) {
    for ebene in 0..3 {
        let punkte = BUCHSTABEN.iter().flat_map(|y| ZAHLEN.iter().map(|x| Pt::new(*x, *y))).collect();
        stuetze::Auftrag::Stuetzen { ebene, typ: stuetze::STANDARD_STUETZE.into(), punkte, drehung: 0. }
            .ausfuehren(p)
            .expect("Stützen");
    }
    for a in [
        stuetze::Auftrag::Stuetzen {
            ebene: 0,
            typ: stuetze::STANDARD_STUETZE.into(),
            punkte: vec![Pt::new(3., 2.5)],
            drehung: 0.,
        },
        stuetze::Auftrag::Traeger {
            ebene: 0,
            typ: stuetze::STANDARD_TRAEGER.into(),
            a: Pt::new(16.5, 5.),
            b: Pt::new(22.5, 5.),
            unter_decke: 0.,
        },
    ] {
        a.ausfuehren(p).expect("Tragwerk");
    }
}
/// Fertiges Prüfgebäude mit gebundenem Raster.
pub(crate) fn laden(p: &mut Plan) {
    let (doc, mut book) = modell();
    book.meta = crate::ausgabe::Meta::project("Achsraster");
    p.load_project(doc, book, "Achsraster");
    tragwerk(p);
    raster().ausfuehren(p).expect("Raster");
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    fachbild::wohnhaus(p);
    p.section.open = false;
    laden(p);
    p.ng.agenda = false;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.perspective = false;
    p.view.single = false;
    p.tool(Tool::Select);
    p.select(None);
    p.fit = true;
    let achse = |p: &Plan, name: &str| p.book.achsen.achse(name).expect("Achse").2.id;
    match ix {
        0 => {}
        1 => {
            p.achsen_starten();
            let id = achse(p, "5");
            p.achsen.gewaehlt = Some(id);
            p.achsen.zug = Some(Zug { achse: id, griff: 0., um: 0.6 });
            p.achsen.eingabe = "0,6".into();
        }
        2 => {
            teilraster().ausfuehren(p).expect("Teilraster");
            p.achsen_starten();
            p.achsen.raster = 2;
        }
        3 => {
            p.achsen_starten();
            p.achsen.modus = Modus::Raster;
            p.achsen.felder = ["2 x 6; 4,5; 6".into(), "3 x 5".into()];
        }
        4 => dachbild::schnitt(p, Pt::new(-1.5, 7.5), Pt::new(24., 7.5)),
        _ => {
            p.perspective = true;
            p.view.single = true;
            p.view.pitch = 0.9;
            p.view.yaw = -0.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_achsbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.achsen_aktiv(), (1..=3).contains(&ix), "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 4, "{}", NAMEN[ix]);
            assert_eq!(p.book.achsen.raster.len(), if ix == 2 { 2 } else { 1 }, "{}", NAMEN[ix]);
        }
    }
}
