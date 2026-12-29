//! HEI-03 · Fußbodenheizung in Bad und Wohnraum im echten Fenster. Der
//! Grundriss, alle Temperaturen, Stoffwerte und Quellen sind frei gewählt und
//! stehen in Plan-Rust/Test/HEI-03/Handrechnung.md. Dieselben Aufträge laufen
//! in den Tests.
use super::{fachbild, technikbild};
use crate::{
    app::{Plan, Tool},
    ausbau::{auftrag::Auftrag as Ausbauauftrag, Ort},
    detail::Book,
    fussbodenheizung::{Bereich, Vorgang},
    kern::{Doc, Item, Kind, Pt},
    werkbereich,
};
use serde_json::{json, Value};

pub(super) const NAMEN: [&str; 6] = [
    "Fussbodenheizung-Uebersicht",
    "Fussbodenheizung-Maske",
    "Fussbodenheizung-Grenze",
    "Fussbodenheizung-Veraltet",
    "Fussbodenheizung-Grundriss",
    "Fussbodenheizung-3D",
];

pub(crate) const WOHNRAUM: Pt = Pt { x: 1., y: 1. };
pub(crate) const BAD: Pt = Pt { x: 8.6, y: 1.2 };
pub(crate) const FLUR: Pt = Pt { x: 8.6, y: 4. };
/// Wand zwischen Wohnraum und Bad.
pub(crate) const TRENNWAND: u32 = 5;

/// Wohnraum 8,00 × 5,00 m, Bad 3,00 × 2,50 m und Flur 3,00 × 2,30 m, licht
/// gemessen. `trennung` ist die Achse der Wand zwischen Wohnraum und Bad.
pub(crate) fn zeichnung(trennung: f64) -> Doc {
    let mut d = Doc::default();
    for (a, b, u, v) in [
        (-0.1, -0.1, 11.3, -0.1),
        (11.3, -0.1, 11.3, 5.1),
        (11.3, 5.1, -0.1, 5.1),
        (-0.1, 5.1, -0.1, -0.1),
        (trennung, -0.1, trennung, 5.1),
        (trennung, 2.6, 11.3, 2.6),
    ] {
        d.items.push(Item {
            id: d.items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(a, b),
            b: Pt::new(u, v),
            thick: 0.2,
            height: 2.5,
            ..Item::default()
        });
    }
    d.items.push(Item {
        id: 7,
        kind: Kind::Door,
        a: Pt::new(9.2, 2.6),
        b: Pt::new(10.1, 2.6),
        thick: 0.2,
        height: 2.,
        host: 6,
        ..Item::default()
    });
    d
}

fn beleg() -> Value {
    json!({"quelle": "Synthetische Prüfangabe", "stand": "2026-12-28"})
}
pub(crate) fn wert(v: f64) -> Value {
    json!({"wert": v, "beleg": beleg()})
}
pub(crate) fn vorgaben() -> Value {
    let stoff = |name: &str, v: f64| json!({"stoff": name, "wert": v, "beleg": beleg()});
    json!({"vorgang": "vorgaben", "angabe": {
        "kreislaenge": wert(100.), "boden_aufenthalt": wert(28.), "boden_bad": wert(33.), "feldlaenge": wert(10.),
        "rohr": {"bezeichnung": "Beispielrohr 16 × 2", "aussen": 0.016, "wand": 0.002, "lambda": 0.35, "beleg": beleg()},
        "stoffe": [
            stoff("Zementestrich CT-C25-F4", 1.2), stoff("Feinsteinzeug im Dünnbett", 1.),
            stoff("Heizestrich CT-C30-F5", 1.2), stoff("Eichenparkett", 0.2)]}})
}
/// Verteiler in der unteren Wand des Flurs, er zeigt im Plan nach oben.
pub(crate) fn verteiler_flur() -> Value {
    json!({"vorgang": "verteiler", "angabe": {"ebene": 0, "ort": {"x": 10.7, "y": 5.06}, "drehung": 180.,
        "breite": 0.6, "tiefe": 0.12, "hoehe": 0.7}})
}
/// Verteiler in der oberen Wand des Wohnraums.
pub(crate) fn verteiler_wohnraum() -> Value {
    json!({"vorgang": "verteiler", "angabe": {"ebene": 0, "ort": {"x": 4., "y": -0.06}, "drehung": 0.,
        "breite": 0.6, "tiefe": 0.12, "hoehe": 0.7}})
}
pub(crate) fn wohnraum() -> Value {
    json!({"vorgang": "raum", "angabe": {"name": "Wohnraum", "ebene": 0, "punkt": {"x": WOHNRAUM.x, "y": WOHNRAUM.y},
        "verteiler": 2, "heizkreis": 1, "nutzung": "aufenthalt", "abstand": 0.15, "randabstand": 0.1}})
}
pub(crate) fn bad() -> Value {
    json!({"vorgang": "raum", "angabe": {"name": "Bad", "ebene": 0, "punkt": {"x": BAD.x, "y": BAD.y},
        "verteiler": 1, "heizkreis": 2, "nutzung": "bad", "abstand": 0.1, "randabstand": 0.1}})
}
pub(crate) fn vorgang(v: &Value) -> Vorgang {
    serde_json::from_value(v.clone()).expect("Vorgang")
}
pub(crate) fn tu(p: &mut Plan, v: &Value) -> String {
    werkbereich::ausfuehren::<Bereich>(p, &vorgang(v)).expect("Fußbodenheizung")
}

/// Grundriss mit Dusche, Kücheninsel, Bodenaufbau und Heizlast, noch ohne
/// Fußbodenheizung.
pub(crate) fn grundlage(p: &mut Plan, name: &str) {
    let mut book = Book::default();
    book.meta = crate::ausgabe::Meta::project(name);
    p.load_project(zeichnung(8.1), book, name);
    let mut b = p.book.clone();
    let einbauten = crate::moebel::probe_einbauten(&b, 0, Pt::new(10.725, 0.475), (Pt::new(4., 2.5), [2.4, 0.9]));
    b.volumes.furniture.extend(einbauten);
    for (typ, punkt) in [("FB-04", WOHNRAUM), ("FB-02", BAD)] {
        let a = Ausbauauftrag::Anlegen { ebene: 0, typ: typ.into(), ort: Ort::Raum { punkt }, waende: Vec::new() };
        b.ausbau = a.anwenden(&p.doc, &b).expect("Bodenaufbau").0;
    }
    p.try_commit_all(p.doc.clone(), b, false).expect("Einbauten");
    let kreise = [("Wohnen", 35., 28.), ("Bad", 35., 30.), ("Bad warm", 45., 40.)];
    p.heizlast_handrechnung(&[(WOHNRAUM, 20.), (BAD, 24.), (FLUR, 20.)], &kreise).expect("Heizlast");
}
pub(crate) fn alles(p: &mut Plan) {
    for v in [vorgaben(), verteiler_flur(), verteiler_wohnraum(), wohnraum(), bad()] {
        tu(p, &v);
    }
}
/// Rückt die Wand zwischen Wohnraum und Bad um 0,50 m nach links.
pub(crate) fn wand_versetzen(p: &mut Plan) {
    p.try_commit_all(zeichnung(7.6), p.book.clone(), false).expect("Versetzte Wand");
}

pub(super) fn screen(p: &mut Plan, ix: usize) {
    technikbild::schliessen(p);
    fachbild::wohnhaus(p);
    p.fussbodenheizung = Default::default();
    p.section.open = false;
    grundlage(p, "Fußbodenheizung");
    alles(p);
    p.ng.agenda = false;
    p.perspective = false;
    p.tool(Tool::Select);
    p.select(None);
    p.fit = true;
    match ix {
        0 => werkbereich::oeffnen::<Bereich>(p),
        1 => werkbereich::bearbeiten::<Bereich>(p, "BH-04"),
        2 => {
            // 45/40 °C führt im Bad über die zulässige Bodentemperatur.
            let mut v = bad();
            v["bauteil"] = json!("BH-04");
            v["angabe"]["heizkreis"] = json!(3);
            tu(p, &v);
            werkbereich::oeffnen::<Bereich>(p);
        }
        3 => {
            tu(p, &json!({"vorgang": "fuehrung", "bauteil": "BH-03", "art": "festhalten"}));
            wand_versetzen(p);
            werkbereich::oeffnen::<Bereich>(p);
        }
        4 => {}
        _ => {
            let mut v = vorgaben();
            v["angabe"]["rohre_in_3d"] = json!(true);
            tu(p, &v);
            p.perspective = true;
            p.view.pitch = -0.9;
            p.view.yaw = -0.4;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fussbodenheizung::verlegung;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_fussbodenheizung_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert_eq!(p.fussbodenheizung.open, ix < 4, "{}", NAMEN[ix]);
            let v = verlegung(&p.doc, &p.book);
            assert_eq!(v.raeume.len(), 2, "{}", NAMEN[ix]);
            assert_eq!(v.raeume.iter().any(|r| r.veraltet()), ix == 3, "{}", NAMEN[ix]);
        }
    }
}
