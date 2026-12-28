//! BIM-37 · Keller am Hang im echten Fenster. Das Prüfhaus ist erfunden, alle
//! Maße und Quellen sind frei gewählt. Dieselben Aufträge laufen in den Tests.
use super::{dachbild, fachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    detail::Book,
    gebaeude::House,
    gelaende::Site,
    kern::{Doc, Item, Kind, Pt},
    keller::{Bereich, Vorgang},
    werkbereich,
};
use serde_json::{json, Value};

pub(super) const NAMEN: [&str; 7] = [
    "Keller-Uebersicht",
    "Keller-Lichtschacht",
    "Keller-Unterbrechung",
    "Keller-Grundriss",
    "Keller-Schnitt",
    "Keller-3D",
    "Keller-tiefer",
];

/// Kellerfenster in der Nordwand.
pub(crate) const FENSTER: [u32; 2] = [21, 22];

/// Keller und Erdgeschoss, außen 10 × 8 m, am Hang mit 2 m Höhenunterschied.
/// Die Kellerwände haben die Kennungen 1 bis 4 ab Norden im Uhrzeigersinn.
pub(crate) fn modell() -> (Doc, Book) {
    let ecken = [Pt::new(0.15, 0.15), Pt::new(9.85, 0.15), Pt::new(9.85, 7.85), Pt::new(0.15, 7.85)];
    let wand = |i: usize| Item {
        id: i as u32 + 1,
        kind: Kind::Wall,
        a: ecken[i],
        b: ecken[(i + 1) % 4],
        thick: 0.3,
        height: 2.3,
        ..Item::default()
    };
    let mut doc = Doc { items: (0..4).map(wand).collect() };
    let mut h = House::new(&doc).expect("Umriss");
    h.add(&doc, true).expect("Erdgeschoss");
    h.resize(&mut doc, 1, 2.5).expect("Lichte Höhe");
    for (l, [platte, aufbau, estrich]) in h.levels.iter_mut().zip([[0.25, 0.15, 0.07], [0.2, 0.1, 0.05]]) {
        (l.plate.slab, l.plate.finish, l.plate.screed) = (platte, aufbau, estrich);
    }
    h.datum.ground = 1;
    for (id, x) in FENSTER.into_iter().zip([2.5, 7.5]) {
        doc.items.push(Item {
            id,
            kind: Kind::Window,
            a: Pt::new(x - 0.5, 0.15),
            b: Pt::new(x + 0.5, 0.15),
            thick: 0.3,
            height: 0.6,
            sill: 1.5,
            host: 1,
            ..Item::default()
        });
    }
    h.check(&doc).expect("Prüfhaus");
    (doc, Book { house: Some(h), ..Default::default() })
}
/// Ebene Fläche mit 0,25 m Gefälle je Meter nach Süden.
pub(crate) fn hang() -> Site {
    let punkte = [(-10., -8.), (20., -8.), (20., 16.), (-10., 16.)].map(|(x, y)| (Pt::new(x, y), -0.3 - 0.25 * y));
    Site::aus_hoehen(&punkte, "Synthetische Aufnahme").expect("Gelände")
}
pub(crate) fn am_hang() -> (Doc, Book) {
    let (doc, mut book) = modell();
    book.site = hang();
    (doc, book)
}

fn beleg() -> Value {
    json!({"quelle": "Synthetische Prüfangabe", "stand": "2026-12-27"})
}
pub(crate) fn abdichtung() -> Value {
    json!({"vorgang": "abdichtung", "angabe": {
        "boden": {"art": "bitumenbahn", "dicke": 0.008}, "wand": {"art": "dickbeschichtung", "dicke": 0.004},
        "lage": "unter", "anschluss": "hohlkehle", "sockel": {"meter": 0.3, "beleg": beleg()},
        "schutz": {"baustoff": "Noppenbahn", "dicke": 0.01},
        "eignung": {"einwirkungen": ["w1_1_e", "w1_2_e"], "beleg": beleg()}}})
}
pub(crate) fn wasser() -> Value {
    json!({"vorgang": "wasser", "angabe": {"einwirkung": "w1_2_e", "beleg": beleg()}})
}
pub(crate) fn drainage() -> Value {
    json!({"vorgang": "drainage", "angabe": {
        "abstand": 0.5, "durchmesser": 0.1, "tiefe": 0.2, "gefaelle": 0.005,
        "baustoff": "Drainrohr PVC mit Filtervlies", "ableitung": "Sickerschacht im Süden"}})
}
pub(crate) fn schacht(fenster: u32) -> Value {
    json!({"vorgang": "lichtschacht", "angabe": {
        "fenster": fenster, "breite": 1.2, "ausladung": 0.6, "unter": 0.15, "oberkante": -0.15, "wand": 0.1,
        "baustoff": "Stahlbeton", "rost": "Gitterrost verzinkt, gegen Abheben gesichert",
        "entwaesserung": "Ablauf an die Drainage", "anschluss": "Klemmflansch am Rahmen"}})
}
pub(crate) fn rohr() -> Value {
    json!({"vorgang": "durchdringung", "angabe": {
        "name": "Wasseranschluss", "ort": {"x": 0.2, "y": 5.0}, "hoehe": -2.4, "durchmesser": 0.1,
        "abdichtung": "Dichtflansch"}})
}
/// Alle Aufträge des Abnahmefalls in sinnvoller Reihenfolge.
pub(crate) fn auftraege() -> [Value; 6] {
    [abdichtung(), wasser(), drainage(), schacht(FENSTER[0]), schacht(FENSTER[1]), rohr()]
}
pub(crate) fn vorgang(v: &Value) -> Vorgang {
    serde_json::from_value(v.clone()).expect("Vorgang")
}
pub(crate) fn tu(p: &mut Plan, v: &Value) -> String {
    werkbereich::ausfuehren::<Bereich>(p, &vorgang(v)).expect("Kellerbauteil")
}
/// Neue lichte Höhe eines Geschosses. Wird der Keller höher, liegt er tiefer.
pub(crate) fn lichte_hoehe(p: &mut Plan, ebene: usize, licht: f64) {
    let (mut doc, mut book) = (p.doc.clone(), p.book.clone());
    book.house.as_mut().expect("Haus").resize(&mut doc, ebene, licht).expect("Höhe");
    p.try_commit_all(doc, book, false).expect("Geschosshöhe");
}

/// Prüfhaus mit allen Kellerbauteilen in der Übersicht.
pub(super) fn haus(p: &mut Plan, name: &str) {
    technikbild::schliessen(p);
    fachbild::wohnhaus(p);
    p.section.open = false;
    let (doc, mut book) = am_hang();
    book.meta = crate::ausgabe::Meta::project(name);
    p.load_project(doc, book, name);
    p.ng.agenda = false;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.perspective = false;
    p.view.single = false;
    p.tool(Tool::Select);
    p.select(None);
    p.fit = true;
    for v in auftraege() {
        tu(p, &v);
    }
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.keller = Default::default();
    haus(p, "Keller am Hang");
    match ix {
        0 => werkbereich::oeffnen::<Bereich>(p),
        1 => werkbereich::bearbeiten::<Bereich>(p, "LS-02"),
        2 => {
            // Ein Fenster verliert seinen Lichtschacht.
            tu(p, &json!({"vorgang": "entfernen", "bauteil": "LS-02"}));
            werkbereich::oeffnen::<Bereich>(p);
        }
        3 => {}
        // Durch Lichtschacht und Kellerfenster den Hang hinunter.
        4 => dachbild::schnitt(p, Pt::new(2.5, -2.), Pt::new(2.5, 10.)),
        5 => {
            p.perspective = true;
            p.view.pitch = -0.35;
            p.view.yaw = -0.5;
        }
        _ => {
            lichte_hoehe(p, 0, 2.6);
            werkbereich::oeffnen::<Bereich>(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_kellerbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.keller.open, matches!(ix, 0..=2 | 6), "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 4, "{}", NAMEN[ix]);
            let s = crate::keller::auswerten(&p.doc, &p.book).unwrap();
            assert_eq!(!s.befunde.is_empty(), ix == 2, "{}: {:?}", NAMEN[ix], s.befunde);
        }
    }
}
