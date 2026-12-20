use super::{Datum, Plane};
use crate::{
    app::Plan,
    ebenen::{revise, Edit},
    modellkern,
};
use eframe::egui::Context;

fn home() -> (Context, Plan) {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    (c, p)
}
fn eq(a: f64, b: f64) {
    assert!((a - b).abs() < 0.000001, "{a} <> {b}")
}
#[test]
fn keller_bleibt_zeichenbar_eg_und_bezuege_folgen_dem_gewaehlten_anker() {
    let (c, mut p) = home();
    let mut e = Edit::from(p.book.house.as_ref().unwrap());
    e.datum.ground = 1;
    e.datum.offset = 0.15;
    e.datum.planes = vec![
        Plane {
            label: "Baugrube".into(),
            anchor: None,
            offset: -4.65,
        },
        Plane {
            label: "Brüstung".into(),
            anchor: Some(0),
            offset: 0.9,
        },
    ];
    let d = revise(&p.doc, &p.book, &e).unwrap();
    assert!(d.follows.iter().any(|s| s.contains("1. UG")));
    assert_eq!(p.book.level_name(0), "EG");
    p.apply_revision(&c, d, false);
    let h = p.book.house.as_ref().unwrap();
    eq(h.z(0), -3.18);
    eq(h.z(1), 0.15);
    eq(h.plane_z(&h.datum.planes[1]), -2.28);
    assert_eq!(h.name(0), "1. UG");
    assert_eq!(p.book.level_label(0, 1, false), "Interrato 1");
    assert_eq!(p.book.level_label(0, 2, true), "Basement 1");
    assert_eq!(p.book.level_label(0, 3, false), "Sous-sol 1");
    assert_eq!(p.book.level_name(1), "EG");
    assert!(crate::geschossende::prepare(&p.doc, &p.book).is_err());
    let mut next = Edit::from(h);
    next.height += 0.175;
    let r = revise(&p.doc, &p.book, &next).unwrap();
    let h = r.book.house.as_ref().unwrap();
    eq(h.z(0), -3.355);
    eq(h.z(1), 0.15);
    eq(h.plane_z(&h.datum.planes[0]), -4.65);
    eq(h.plane_z(&h.datum.planes[1]), -2.455);
    p.apply_revision(&c, r, false);
    p.history(false);
    eq(p.book.house.as_ref().unwrap().z(0), -3.18);
    p.history(false);
    assert_eq!(p.book.level_name(0), "EG");
    eq(p.book.house.as_ref().unwrap().z(0), 0.);
    p.history(true);
    assert_eq!(p.book.level_name(0), "1. UG");
    let mut meta = p.book.meta.clone();
    meta.lang = 0;
    let ifc = crate::ifc::write(&p.doc, &p.book, &meta).unwrap();
    assert!(ifc
        .lines()
        .any(|s| s.contains("IFCBUILDINGSTOREY") && s.contains("1. UG") && s.contains("-3.18")));
    let wall = modellkern::BuildingModel::new(&p.doc, &p.book).unwrap();
    let id = wall.reference(19).unwrap();
    assert_eq!(wall.item(&id).unwrap().id, 19);
}
#[test]
fn neun_oberetagen_zwischengeschoss_und_ug_lassen_sich_oeffnen_und_rueckgaengig_machen() {
    let (c, mut p) = home();
    for _ in 2..12 {
        p.create_building(Some(true)).unwrap();
    }
    assert!(p.switch_floor(2));
    let mut e = Edit::from(p.book.house.as_ref().unwrap());
    e.datum.ground = 1;
    e.datum.names.insert(2, "Zwischengeschoss".into());
    e.datum.planes.push(Plane {
        label: "Podest".into(),
        anchor: Some(2),
        offset: 1.425,
    });
    let change = revise(&p.doc, &p.book, &e).unwrap();
    p.apply_revision(&c, change, false);
    assert!(p.switch_floor(10));
    assert_eq!(p.book.level_name(10), "9. OG");
    let h = p.book.house.as_ref().unwrap();
    assert_eq!(h.name(2), "Zwischengeschoss");
    for i in 1..12 {
        assert!(h.z(i) > h.z(i - 1))
    }
    let path = std::env::temp_dir().join(format!(
        "kionov-hoehentest-{}-{}.kplan",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let first = modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (doc, book, rev) = modellkern::load(&path).unwrap();
    assert_eq!(rev, first.revision);
    assert_eq!(book, p.book);
    assert_eq!(doc, p.doc);
    assert!(p.switch_floor(11));
    let top = p.doc.clone();
    p.remove_floor = true;
    p.confirm_floor_removal().unwrap();
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 11);
    let update = modellkern::save(&path, &p.doc, &p.book, Some(&rev)).unwrap();
    assert_eq!(update.removed, top.items.len());
    p.history(false);
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 12);
    assert_eq!(top, p.doc);
    let _ = std::fs::remove_file(path);
}
#[test]
fn defekte_hoehen_und_verwaiste_anker_werden_abgewiesen() {
    let (_, p) = home();
    for d in [
        Datum {
            offset: f64::NAN,
            ..Default::default()
        },
        Datum {
            ground: 2,
            ..Default::default()
        },
        Datum {
            planes: vec![Plane {
                label: "Falsch".into(),
                anchor: Some(2),
                offset: 0.,
            }],
            ..Default::default()
        },
        Datum {
            names: [(1, "eg".into())].into(),
            ..Default::default()
        },
    ] {
        let mut e = Edit::from(p.book.house.as_ref().unwrap());
        e.datum = d;
        assert!(revise(&p.doc, &p.book, &e).is_err());
    }
    let mut book = p.book.clone();
    book.house.as_mut().unwrap().datum.planes.push(Plane {
        label: "Anschluss".into(),
        anchor: Some(1),
        offset: -0.01,
    });
    assert!(crate::geschossende::prepare(&p.doc, &book)
        .unwrap_err()
        .contains("Anschluss"));
    let h = p.book.house.as_ref().unwrap();
    assert_eq!(h.datum, Datum::default());
    assert!(!serde_json::to_string(&h).unwrap().contains("\"datum\""));
}
