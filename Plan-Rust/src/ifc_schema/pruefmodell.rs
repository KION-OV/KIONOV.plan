//! IFC-09 · Synthetisches Prüfmodell für beide Schemata. Die Sollmaße stehen
//! mit ihrer Herleitung in Test/IFC-09/Schemata.md und kommen nicht aus dem
//! Export.
//!
//! Achsrechteck 6 m × 4 m, Wände 360 mm × 2,50 m, ein Fenster in der ersten
//! Wand, Bodenplatte, Dachplatte, Streifen- und Einzelfundament sowie eine
//! Zuluftstrecke mit Zentrale und Auslass.
use crate::{
    ausgabe::Meta,
    baukoerper::gruendung::{Base, Footing, Form},
    detail::{Book, Spec},
    gebaeude::House,
    kern::{Doc, Item, Kind, Pt},
    vermessung::{Placement, System},
};
use serde_json::json;

pub(crate) const UID: &str = "KIONOV-IFC-09";
pub(crate) const STREIFEN: &str = "SF-1";
pub(crate) const EINZEL: &str = "EF-1";

pub(crate) fn modell() -> (Doc, Book, Meta) {
    let mut items = Vec::new();
    for (a, b) in [
        ((0., 0.), (6., 0.)),
        ((6., 0.), (6., 4.)),
        ((6., 4.), (0., 4.)),
        ((0., 4.), (0., 0.)),
    ] {
        items.push(Item {
            id: items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(a.0, a.1),
            b: Pt::new(b.0, b.1),
            thick: 0.36,
            height: 2.5,
            ..Default::default()
        });
    }
    items.push(Item {
        id: 5,
        kind: Kind::Window,
        a: Pt::new(2., 0.),
        b: Pt::new(3.2, 0.),
        thick: 0.36,
        height: 1.2,
        sill: 0.9,
        host: 1,
        ..Default::default()
    });
    let doc = Doc { items };
    let mut book = Book::default();
    book.house = Some(House::new(&doc).unwrap());
    for id in 1..=4 {
        book.walls.insert(id, Spec::for_wall(360.));
    }
    book.types = serde_json::from_value(json!({
        "definitions": {"1": {
            "kind": "wall",
            "name": "Außenwand 36",
            "mm": [360.0, 2500.0, 0.0],
            "assembly": {
                "material": "masonry",
                "wood": false,
                "outside": 10.0,
                "insulation": 160.0,
                "core": 175.0,
                "inside": 15.0,
                "recess": 155.0,
                "gap": 12.0,
                "overlap": 28.0
            }
        }},
        "links": {
            "1": {"source": 1, "local": 0},
            "2": {"source": 1, "local": 0},
            "3": {"source": 1, "local": 0},
            "4": {"source": 1, "local": 0}
        }
    }))
    .unwrap();
    let base = Base::floor(&book, 0);
    let mut streifen = Footing::new(
        base.clone(),
        Form::Strip,
        Pt::new(0., 0.),
        Pt::new(6., 0.),
        "Streifenfundament Nord".into(),
    );
    streifen.id = STREIFEN.into();
    streifen.width = 0.65;
    streifen.depth = 0.5;
    let mut einzel = Footing::new(
        base.clone(),
        Form::Pad,
        Pt::new(3., 1.5),
        Pt::new(3., 2.5),
        "Einzelfundament Mitte".into(),
    );
    einzel.id = EINZEL.into();
    einzel.width = 1.2;
    einzel.depth = 0.5;
    book.volumes.footings.bases.push(base);
    book.volumes.footings.items.extend([streifen, einzel]);
    let level = book.identity.key("storey/0");
    let punkt = |id: u32, name: &str, role: &str, x: f64| {
        json!({
            "id": id, "name": name, "s": "supply", "group": 1, "role": role,
            "ix": 0, "level": level, "p": {"x": x, "y": 1.0}, "z": 2.2,
            "load": null, "target": null, "factor": 1.0, "anchor": null
        })
    };
    book.network = serde_json::from_value(json!({
        "counter": 3,
        "points": {
            "1": punkt(1, "Zentrale 1", "source", 1.0),
            "2": punkt(2, "Auslass 2", "terminal", 4.0)
        },
        "links": {"3": {"id": 3, "a": 1, "b": 2, "size": [200.0, 100.0]}}
    }))
    .unwrap();
    let meta = Meta {
        project: "Prüfhaus IFC-09".into(),
        code: "IFC-09".into(),
        uid: UID.into(),
        ..Default::default()
    };
    (doc, book, meta)
}

/// Erfundener Bezugspunkt: der Planpunkt (1 | 2) liegt auf Ost 600 000 m,
/// Nord 5 200 000 m und Höhe 250 m, die lokale X-Achse ist um 30° gedreht.
pub(crate) fn bezug(faktor: f64) -> System {
    System {
        crs: "EPSG:25832".into(),
        height: "DHHN2016".into(),
        evidence: "Synthetischer Bezugspunkt IFC-09".into(),
        convergence: Some(-2.),
        placement: Placement {
            local: [1., 2., 0.],
            grid: [600_000., 5_200_000., 250.],
            angle: 30.,
            scale: faktor,
        },
        ..Default::default()
    }
}
