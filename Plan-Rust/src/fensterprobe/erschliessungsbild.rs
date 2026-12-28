//! BIM-16 · Rampen, Schächte und Aufzüge im echten Fenster. Das Prüfhaus ist
//! synthetisch, alle Maße sind frei gewählt. Dieselben Aufträge laufen in den
//! Tests des Fachmoduls.
use super::{dachbild, fachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    detail::Book,
    erschliessung::{Auftrag, Bauteil, Einstieg},
    gebaeude::House,
    kern::{Doc, Item, Kind, Pt},
    treppe::Stair,
};
use serde_json::{json, Value};

pub(super) const NAMEN: [&str; 7] = [
    "Erschliessung-Uebersicht",
    "Erschliessung-Rampe",
    "Erschliessung-Aufzug",
    "Erschliessung-Befunde",
    "Erschliessung-Grundriss",
    "Erschliessung-Schnitt",
    "Erschliessung-3D",
];

/// Keller, Erd-, Ober- und Dachgeschoss mit 22 × 12 m Achsmaß und 3,00 m
/// Geschosshöhe. Treppen führen vom Erd- bis ins Dachgeschoss, in den Keller
/// noch nichts.
pub(crate) fn modell() -> (Doc, Book) {
    let ecken = [Pt::new(0., 0.), Pt::new(22., 0.), Pt::new(22., 12.), Pt::new(0., 12.)];
    let wand = |i: usize| Item {
        id: i as u32 + 1,
        kind: Kind::Wall,
        a: ecken[i],
        b: ecken[(i + 1) % 4],
        thick: 0.3,
        height: 2.7,
        ..Item::default()
    };
    let doc = Doc { items: (0..4).map(wand).collect() };
    let mut h = House::new(&doc).expect("Umriss");
    for _ in 1..4 {
        h.add(&doc, true).expect("Geschoss");
    }
    for l in &mut h.levels {
        (l.plate.slab, l.plate.finish, l.plate.screed) = (0.2, 0.1, 0.05);
    }
    h.datum.ground = 1;
    for (lower, x) in [(1, 3.), (2, 12.)] {
        let treppe = Stair {
            lower,
            start: Pt::new(x, 9.5),
            end: Pt::new(x + 4.08, 9.5),
            width: 1.04,
            rises: 18,
            covered: 3,
            ..Stair::sample()
        };
        h.set_stair(lower, Some(treppe));
    }
    h.check(&doc).expect("Prüfhaus");
    (doc, Book { house: Some(h), ..Default::default() })
}

fn punkte(p: &[(f64, f64)]) -> Value {
    p.iter().map(|(x, y)| json!({"x": x, "y": y})).collect()
}
/// Rampe vom Keller ins Erdgeschoss, 30 m Lauflänge auf 3 m Höhe.
pub(crate) fn rampe() -> Value {
    json!({"auftrag": "rampe", "angabe": {
        "name": "Kellerrampe", "von": 0, "punkte": punkte(&[(3., 2.), (21., 2.), (21., 5.), (3., 5.)]),
        "breite": 1.5, "lauf": 6.0, "podest": 1.5, "dicke": 0.2,
        "gelaender": {"art": "handlauf", "hoehe": 0.9}}})
}
/// Aufzug mit Halt in allen vier Geschossen.
pub(crate) fn aufzug() -> Value {
    json!({"auftrag": "schacht", "angabe": {
        "von": 0, "bis": 3, "kontur": punkte(&[(9., 7.), (10.6, 7.), (10.6, 8.8), (9., 8.8)]), "wand": 0.2,
        "aufzug": {"kabine_breite": 1.1, "kabine_tiefe": 1.4, "tuerseite": 2, "tuer_breite": 0.9,
            "tuer_hoehe": 2.1, "halte": [0, 1, 2, 3], "grube": 1.2, "sohle": 0.25, "kopf": 2.7, "vorplatz": 1.5}}})
}
/// Installationsschacht über alle Geschosse.
pub(crate) fn schacht() -> Value {
    json!({"auftrag": "schacht", "angabe": {
        "name": "Lüftung", "von": 0, "bis": 3,
        "kontur": punkte(&[(14., 7.), (14.8, 7.), (14.8, 7.6), (14., 7.6)]), "wand": 0.1}})
}
pub(crate) fn auftrag(v: &Value) -> Auftrag {
    Auftrag::aus_json(&v.to_string()).expect("Auftrag")
}
/// Neue lichte Höhe eines Geschosses, wie bei einer Änderung der Decke.
pub(crate) fn lichte_hoehe(p: &mut Plan, ebene: usize, licht: f64) {
    let (mut doc, mut book) = (p.doc.clone(), p.book.clone());
    book.house.as_mut().expect("Haus").resize(&mut doc, ebene, licht).expect("Höhe");
    p.try_commit_all(doc, book, false).expect("Geschosshöhe");
}

fn haus(p: &mut Plan) {
    technikbild::schliessen(p);
    fachbild::wohnhaus(p);
    p.section.open = false;
    let (doc, mut book) = modell();
    book.meta = crate::ausgabe::Meta::project("Erschließung");
    p.load_project(doc, book, "Erschließung");
    p.ng.agenda = false;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.perspective = false;
    p.view.single = false;
    p.tool(Tool::Select);
    p.select(None);
    p.fit = true;
    for v in [rampe(), aufzug(), schacht()] {
        auftrag(&v).ausfuehren(p).expect("Bauteil");
    }
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.erschliessung = Default::default();
    haus(p);
    match ix {
        0 => {
            p.switch_floor(1);
            p.erschliessung_oeffnen(Einstieg::Bauteil(Bauteil::Schacht(1)));
        }
        1 => p.erschliessung_bearbeiten(Bauteil::Rampe(1)),
        2 => p.erschliessung_bearbeiten(Bauteil::Schacht(1)),
        3 => {
            lichte_hoehe(p, 0, 2.4);
            p.erschliessung_oeffnen(Einstieg::Uebersicht);
        }
        4 => {}
        // Quer durch beide Rampenläufe und den Aufzug.
        5 => dachbild::schnitt(p, Pt::new(9.8, -1.), Pt::new(9.8, 13.)),
        _ => {
            p.view.single = true;
            p.perspective = true;
            p.view.pitch = 0.75;
            p.view.yaw = -0.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_erschliessungsbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.erschliessung.open, ix <= 3, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 5, "{}", NAMEN[ix]);
            assert_eq!(p.book.erschliessung.liste().len(), 3, "{}", NAMEN[ix]);
            let offen = crate::erschliessung::befunde(&p.doc, &p.book).len();
            assert_eq!(offen > 0, ix == 3, "{}", NAMEN[ix]);
        }
    }
}
