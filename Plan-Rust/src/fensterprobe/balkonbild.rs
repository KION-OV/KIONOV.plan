//! BIM-32 · Balkone im echten Fenster. Das Prüfhaus ist synthetisch, alle
//! Maße und Lasten sind frei gewählt. Dieselben Aufträge laufen in den Tests
//! des Fachmoduls.
use super::{dachbild, erschliessungsbild, fachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    balkon::{Auftrag, Einstieg, Kennung},
    detail::Spec,
    kern::{Item, Kind, Pt},
};
use serde_json::{json, Value};

pub(super) const NAMEN: [&str; 6] = [
    "Balkone-Uebersicht",
    "Balkone-Formular",
    "Balkone-Grundriss",
    "Balkone-Schnitt",
    "Balkone-3D",
    "Balkone-Umbau", // BIM-47
];

/// Lädt das Prüfhaus der Erschließung mit 22 × 12 m Achsmaß. Im Erdgeschoss,
/// Ebene 1, hat die Südwand einen festen Aufbau und eine Fenstertür.
pub(crate) fn laden(p: &mut Plan) {
    let (doc, book) = erschliessungsbild::modell();
    p.load_project(doc, book, "Balkone");
    p.switch_floor(1);
    let (mut doc, mut book) = (p.doc.clone(), p.book.clone());
    let sued = doc.items.iter().find(|w| w.kind == Kind::Wall && w.a.y > 11.9 && w.b.y > 11.9).expect("Südwand");
    let (host, frei) = (sued.id, doc.items.iter().map(|i| i.id).max().unwrap_or(0) + 900);
    let mut s = Spec::for_wall(300.);
    (s.outside, s.insulation, s.core, s.inside) = (15., 100., 170., 15.);
    book.walls.insert(host, s);
    doc.items.push(Item {
        id: frei,
        kind: Kind::Door,
        a: Pt::new(6.5, 12.),
        b: Pt::new(7.5, 12.),
        thick: 0.3,
        height: 2.2,
        host,
        ..Item::default()
    });
    p.try_commit_all(doc, book, false).expect("Prüfhaus mit Fenstertür");
}

/// Auskragender Balkon vor der Südwand mit allen Angaben.
pub(crate) fn sued() -> Value {
    json!({"auftrag": "balkon", "angabe": {
        "name": "Süd", "art": "balkon", "ebene": 1,
        "umriss": [{"x": 5.0, "y": 12.15}, {"x": 9.0, "y": 12.15}, {"x": 9.0, "y": 13.95}, {"x": 5.0, "y": 13.95}],
        "oberkante": -0.02, "dicke": 0.2,
        "gefaelle": {"prozent": 2.0, "nach": 2},
        "abdichtung": {"art": "schicht", "stoff": "Prüfbahn", "dicke": 0.005},
        "belag": {"art": "schicht", "stoff": "Prüfplatten", "dicke": 0.04},
        "gelaender": {"art": "gelaender", "hoehe": 1.0},
        "lagerung": "auskragend", "trennung": 0.08,
        "entwaesserung": {"weg": "rinne", "ziel": "Fallrohr Süd"},
        "lasten": {"nutzlast": 4.0, "ausbaulast": 1.2, "holmlast": 0.5,
            "quelle": "Synthetische Festlegung", "stand": "Fassung A"}}})
}
/// Balkon ein Geschoss höher, nur mit Umriss und Platte.
pub(crate) fn knapp() -> Value {
    json!({"auftrag": "balkon", "angabe": {
        "name": "Obergeschoss", "art": "balkon", "ebene": 2,
        "umriss": [{"x": 5.0, "y": 12.15}, {"x": 9.0, "y": 12.15}, {"x": 9.0, "y": 13.95}, {"x": 5.0, "y": 13.95}],
        "oberkante": -0.02, "dicke": 0.2}})
}
pub(crate) fn auftrag(v: &Value) -> Auftrag {
    Auftrag::aus_json(&v.to_string()).expect("Auftrag")
}

fn haus(p: &mut Plan) {
    technikbild::schliessen(p);
    fachbild::wohnhaus(p);
    p.section.open = false;
    p.phases.open = false;
    laden(p);
    p.ng.agenda = false;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.perspective = false;
    p.view.single = false;
    p.tool(Tool::Select);
    p.select(None);
    p.fit = true;
    for v in [sued(), knapp()] {
        auftrag(&v).ausfuehren(p).expect("Balkon");
    }
}

/// BIM-47: BK-01 wird dicker, BK-02 entfällt, BK-03 ist neu.
fn umbau(p: &mut Plan) {
    p.umbau_bestand("Aufnahme").expect("Bestand");
    let mut dicker = sued();
    dicker["bauteil"] = json!("BK-01");
    dicker["angabe"]["dicke"] = json!(0.25);
    let mut neu = knapp();
    neu["angabe"]["name"] = json!("Neu");
    neu["angabe"]["ebene"] = json!(1);
    neu["angabe"]["umriss"] =
        json!([{"x": 12.0, "y": 12.15}, {"x": 15.0, "y": 12.15}, {"x": 15.0, "y": 13.65}, {"x": 12.0, "y": 13.65}]);
    for v in [dicker, neu, json!({"auftrag": "entfernen", "bauteil": "BK-02"})] {
        auftrag(&v).ausfuehren(p).expect("Umbau");
    }
    p.run_entry_action(crate::einstieg::Action::Phases);
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.balkone = Default::default();
    haus(p);
    match ix {
        0 => p.balkone_oeffnen(Einstieg::Balkon(Kennung(1))),
        1 => p.balkon_bearbeiten(Kennung(1)),
        2 => {}
        // Quer durch Balkon, Fenstertür und Decke.
        3 => dachbild::schnitt(p, Pt::new(7., -1.), Pt::new(7., 15.)),
        5 => umbau(p),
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
    fn jedes_balkonbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.balkone.open, ix <= 1, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 3, "{}", NAMEN[ix]);
            assert_eq!(p.phases.open, ix == 5, "{}", NAMEN[ix]);
            assert_eq!(p.book.balkone.liste.len(), 2, "{}", NAMEN[ix]);
        }
    }
}
