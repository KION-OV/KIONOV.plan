//! BIM-42 · Halle und Tiefgarage im echten Fenster. Das Prüfprojekt ist
//! synthetisch, alle Maße sind frei gewählt. Dieselben Aufträge laufen in den
//! Tests des Fachmoduls.
use super::{dachbild, fachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    detail::Book,
    gebaeude::House,
    halle::{Auftrag, Bauteil, Einstieg},
    kern::{Doc, Item, Kind, Pt},
};
use serde_json::{json, Value};

pub(super) const NAMEN: [&str; 8] = [
    "Halle-Uebersicht",
    "Halle-Formular",
    "Tiefgarage-Engstelle",
    "Tiefgarage-Formular",
    "Halle-Grundriss",
    "Tiefgarage-Grundriss",
    "Halle-Schnitt",
    "Halle-3D",
];

/// Unter- und Erdgeschoss mit 25,30 × 16,00 m im Lichten und 2,60 m lichter
/// Höhe. Der Nullpunkt ist die Innenecke.
pub(crate) fn modell() -> (Doc, Book) {
    let (l, b, w) = (25.45, 16.15, -0.15);
    let ecken = [Pt::new(w, w), Pt::new(l, w), Pt::new(l, b), Pt::new(w, b)];
    let wand = |i: usize| Item {
        id: i as u32 + 1,
        kind: Kind::Wall,
        a: ecken[i],
        b: ecken[(i + 1) % 4],
        thick: 0.3,
        height: 2.6,
        ..Item::default()
    };
    let doc = Doc { items: (0..4).map(wand).collect() };
    let mut h = House::new(&doc).expect("Umriss");
    h.add(&doc, true).expect("Geschoss");
    h.datum.ground = 1;
    h.check(&doc).expect("Prüfhaus");
    (doc, Book { house: Some(h), ..Default::default() })
}

fn punkt(x: f64, y: f64) -> Value {
    json!({"x": x, "y": y})
}
fn stab(breite: f64, tiefe: f64) -> Value {
    json!({"querschnitt": {"form": "rechteck", "breite": breite, "tiefe": tiefe}, "stoff": "B"})
}
/// Halle 30 × 15 m mit sechs Rahmen, Sandwichwand, Trapezblechdach und Tor.
pub(crate) fn halle(ebene: usize, x: f64, y: f64) -> Value {
    json!({"auftrag": "halle", "angabe": {
        "name": "Lager", "ebene": ebene, "ursprung": punkt(x, y),
        "achsen": {"art": "abstand", "anzahl": 6, "abstand": 6.0},
        "breite": 15.0, "hoehe": 6.0, "stuetze": stab(0.4, 0.4), "binder": stab(0.3, 0.9), "giebelfelder": 3,
        "wand": {"aufbau": {"art": "sandwich", "dicke": 0.12, "blech_aussen_mm": 0.6, "blech_innen_mm": 0.5, "kern": "M"},
            "breite": 1.0, "laenge": 6.5},
        "dach": {"aufbau": {"art": "trapezblech", "profilhoehe": 0.135, "blech_mm": 0.88, "ueberdeckung": 0.2},
            "breite": 1.0, "laenge": 12.5},
        "oeffnungen": [{"seite": "giebel2", "von": 5.7, "breite": 4.0, "hoehe": 4.5}]}})
}
/// Stützenreihe der Garage mit 30 × 30 cm.
pub(crate) fn reihe(x: f64, y: f64, richtung: f64, anzahl: usize, abstand: f64) -> Value {
    json!({"anfang": punkt(x, y), "richtung": richtung, "anzahl": anzahl, "abstand": abstand, "stab": stab(0.3, 0.3)})
}
/// Vier Reihen mit je fünf Stellplätzen beidseits einer Fahrgasse. `eng`
/// stellt eine weitere Stütze an den Rand von Stellplatz 3.
pub(crate) fn garage(eng: bool) -> Value {
    let plaetze: Vec<Value> = [(0., 0.), (12.8, 0.), (0., 11.), (12.8, 11.)]
        .map(|(x, y)| json!({"anfang": punkt(x, y), "anzahl": 5, "breite": 2.5, "laenge": 5.0}))
        .to_vec();
    let mut stuetzen = vec![reihe(12.65, 2.5, 90., 2, 11.)];
    if eng {
        stuetzen.push(reihe(5.15, 2.5, 0., 1, 5.));
    }
    json!({"auftrag": "garage", "angabe": {
        "name": "Untergeschoss", "ebene": 0, "reihen": plaetze,
        "gassen": [{"von": punkt(0., 8.), "bis": punkt(25.3, 8.), "breite": 6.0}], "stuetzen": stuetzen}})
}
pub(crate) fn auftrag(v: &Value) -> Auftrag {
    Auftrag::aus_json(&v.to_string()).expect("Auftrag")
}

fn projekt(p: &mut Plan) {
    technikbild::schliessen(p);
    fachbild::wohnhaus(p);
    p.section.open = false;
    let (doc, mut book) = modell();
    book.meta = crate::ausgabe::Meta::project("Halle und Tiefgarage");
    p.load_project(doc, book, "Halle und Tiefgarage");
    p.ng.agenda = false;
    p.bau.gap = 0.;
    p.bau.cap = true;
    p.perspective = false;
    p.view.single = false;
    p.tool(Tool::Select);
    p.select(None);
    // Die Halle steht 6 m neben dem Gebäude im Erdgeschoss.
    for v in [garage(true), halle(1, 0., 22.)] {
        auftrag(&v).ausfuehren(p).expect("Bauteil");
    }
    p.fit = true;
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    p.halle = Default::default();
    projekt(p);
    let ebene = usize::from(!matches!(ix, 2 | 3 | 5));
    p.switch_floor(ebene);
    p.fit = true;
    match ix {
        0 => p.halle_oeffnen(Einstieg::Uebersicht),
        1 => p.halle_bearbeiten(Bauteil::Halle(1)),
        2 => p.halle_oeffnen(Einstieg::Bauteil(Bauteil::Garage(1))),
        3 => p.halle_bearbeiten(Bauteil::Garage(1)),
        4 | 5 => {}
        // Quer durch die Halle zwischen zwei Rahmen.
        6 => dachbild::schnitt(p, Pt::new(9., 20.), Pt::new(9., 40.)),
        _ => {
            p.perspective = true;
            p.view.pitch = 0.6;
            p.view.yaw = -0.6;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_hallenbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.halle.open, ix <= 3, "{}", NAMEN[ix]);
            assert_eq!(p.section.open, ix == 6, "{}", NAMEN[ix]);
            // Nur der zu schmale Stellplatz ist offen.
            assert_eq!(crate::halle::befunde(&p.doc, &p.book).len(), 1, "{}", NAMEN[ix]);
        }
    }
}
