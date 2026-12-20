use super::*;
use crate::{gebaeude::Plane, modellkern};
use eframe::egui::Context;

fn home() -> Plan {
    let mut p = Plan::new(&Context::default());
    let (doc, book) = crate::wohnhaus::project().unwrap();
    p.show_residence(doc, book);
    p
}
fn block() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    for _ in 2..12 {
        p.create_building(Some(true)).unwrap();
    }
    assert!(p.switch_floor(9));
    p
}
fn request(p: &Plan, mode: Mode, source: usize, destination: usize) -> Request {
    Request {
        mode,
        source,
        destination,
        ..Request::new(p.book.house.as_ref().unwrap())
    }
}
fn change(p: &Plan, r: &Request) -> Result<Change> {
    prepare(p.doc.clone(), p.book.clone(), r)
}
fn fail(p: &Plan, r: &Request, text: &str) {
    let message = match change(p, r) {
        Ok(_) => panic!("Ungültiger Auftrag akzeptiert {r:?}"),
        Err(e) => e,
    };
    assert!(message.contains(text), "{message}");
}
fn round_trip(p: &Plan) {
    let json = crate::detail::encode(&p.doc, &p.book);
    let (d, b) = crate::detail::decode(json.as_bytes()).unwrap();
    assert_eq!((&d, &b), (&p.doc, &p.book));
    let path = std::env::temp_dir().join(format!("stapel-{}.kplan", crate::ausgabe::uid()));
    let first = modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (doc, book, rev) = modellkern::load(&path).unwrap();
    assert_eq!(rev, first.revision);
    assert_eq!((&doc, &book), (&p.doc, &p.book));
    std::fs::remove_file(path).unwrap();
}
fn ifc_storey(p: &Plan, i: usize) -> String {
    let key = p.book.identity.key(&format!("storey/{i}"));
    let id = crate::ifc::global_id(&p.book.meta.uid, "BUILDINGSTOREY", &key);
    let step = crate::ifc_check::checked(&p.doc, &p.book, &p.book.meta)
        .unwrap()
        .0;
    assert!(step.contains(&format!("IFCBUILDINGSTOREY('{id}'")));
    id
}
#[test]
fn keller_unter_dem_bestehenden_keller_erhaelt_alle_anker_und_guid() {
    let mut p = home();
    let previous = (p.doc.clone(), p.book.clone());
    let old = previous.1.house.as_ref().unwrap();
    let guid = ifc_storey(&p, old.datum.ground);
    let mut r = request(&p, Insert, old.datum.ground, 0);
    r.clear = 2.45;
    r.name = "Tiefkeller".into();
    let c = change(&p, &r).unwrap();
    assert_eq!(c.rows.len(), 4);
    assert!(
        c.notes.iter().any(|v| v.contains("72 Technikpunkte")),
        "{:?}",
        c.notes
    );
    assert_eq!((&p.doc, &p.book), (&previous.0, &previous.1));
    p.finish_stack(c).unwrap();
    let h = p.book.house.as_ref().unwrap();
    assert_eq!(h.active, 0);
    assert!(p.doc.items.is_empty());
    assert_eq!(h.name(0), "Tiefkeller");
    assert_eq!(h.datum.ground, 2);
    for i in 0..3 {
        assert!((h.z(i + 1) - old.z(i)).abs() < 1e-8);
        assert_eq!(old.doc(&previous.0, i), h.doc(&p.doc, i + 1));
        for kind in ["storey", "slab", "floor"] {
            let k = format!("{kind}/{i}");
            if kind == "floor" && old.levels[i].plate.finish == 0. {
                continue;
            }
            assert_eq!(
                previous.1.identity.key(&k),
                p.book.identity.key(&format!("{kind}/{}", i + 1))
            );
        }
    }
    assert_eq!(h.stairs.iter().map(|s| s.lower).collect::<Vec<_>>(), [1, 2]);
    for (a, b) in h.datum.planes.iter().zip(&old.datum.planes) {
        assert_eq!(a.anchor, b.anchor.map(|i| i + 1));
        assert!((h.plane_z(a) - old.plane_z(b)).abs() < 1e-8);
    }
    assert_eq!(p.book.rooms.pending(), previous.1.rooms.pending());
    assert_eq!(p.book.survey, previous.1.survey);
    assert_eq!(p.book.structure, previous.1.structure);
    assert_eq!(p.book.level(125), 2);
    assert_eq!(ifc_storey(&p, 2), guid);
    assert_ne!(ifc_storey(&p, 0), guid);
    round_trip(&p);
    let after = (p.doc.clone(), p.book.clone());
    p.history(false);
    assert_eq!((&p.doc, &p.book), (&previous.0, &previous.1));
    p.history(true);
    assert_eq!((&p.doc, &p.book), (&after.0, &after.1));
}
#[test]
fn verschieben_und_loeschen_von_zwischengeschossen_halten_identitaeten() {
    let mut p = block();
    let orig = p.book.clone();
    let first = p.doc.clone();
    let id = first.items[0].id;
    let r = request(&p, Move, 9, 2);
    let c = change(&p, &r).unwrap();
    p.finish_stack(c).unwrap();
    assert_eq!(p.book.index(), 2);
    assert_eq!(p.doc, first);
    assert_eq!(p.book.level(id), 2);
    assert_eq!(
        p.book.identity.key("storey/2"),
        orig.identity.key("storey/9")
    );
    assert_eq!(
        p.book.identity.key("storey/3"),
        orig.identity.key("storey/2")
    );
    round_trip(&p);
    let intermediate = p.book.clone();
    let r = request(&p, Remove, 1, 1);
    let c = change(&p, &r).unwrap();
    assert!(c.destructive);
    assert!(c.rows.iter().any(|x| x.after == "Entfällt" && x.points > 0));
    p.finish_stack(c).unwrap();
    assert_eq!(p.book.index(), 1);
    assert_eq!(p.doc, first);
    assert_eq!(
        p.book.identity.key("storey/1"),
        orig.identity.key("storey/9")
    );
    assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 11);
    round_trip(&p);
    p.history(false);
    assert_eq!(p.book, intermediate);
    p.history(false);
    assert_eq!(p.book, orig);
}
#[test]
fn gesperrte_bezuege_und_veraltete_vorschau_bleiben_unveraendert() {
    let mut p = home();
    let before = p.book.clone();
    fail(&p, &request(&p, Remove, 1, 0), "Erdgeschoss");
    fail(&p, &request(&p, Insert, 1, 1), "Treppe");
    fail(&p, &request(&p, Move, 2, 1), "Treppe");
    fail(&p, &request(&p, Remove, 0, 0), "Bezugsebene");
    fail(&p, &request(&p, Remove, 2, 0), "Technikpunkt");
    fail(&p, &request(&p, Move, 1, 1), "andere Zielposition");
    let mut r = request(&p, Insert, 1, 0);
    r.name = "EG".into();
    fail(&p, &r, "eindeutigen Namen");
    r.name.clear();
    r.clear = f64::NAN;
    fail(&p, &r, "lichte Höhe");
    assert_eq!(p.book, before);
    let c = change(&p, &request(&p, Insert, 1, 0)).unwrap();
    p.book.meta.revision = "ZZ".into();
    assert!(p.finish_stack(c).unwrap_err().contains("seit der Vorschau"));
    assert_eq!(p.book.meta.revision, "ZZ");
    assert_eq!(p.book.house, before.house);
}
#[test]
fn bestehende_numerische_kennungen_bleiben_nach_wiederholtem_platzwechsel_stabil() {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    p.book.identity = Default::default();
    let h = p.book.house.as_mut().unwrap();
    h.datum.planes.push(Plane {
        label: "Podest".into(),
        anchor: Some(1),
        offset: 1.425,
    });
    fail(&p, &request(&p, Remove, 1, 0), "Bezugsebene");
    let c = change(&p, &request(&p, Insert, 0, 0)).unwrap();
    p.finish_stack(c).unwrap();
    assert_eq!(p.book.identity.key("storey/1"), "storey/0");
    assert_eq!(p.book.identity.part("storey", 1), "0");
    assert_eq!(p.book.identity.part("storey", 2), "1");
    assert_eq!(p.book.identity.key("rooms/2"), "rooms/1");
    let token = p.book.identity.key("storey/0");
    assert!(token.starts_with('k'));
    round_trip(&p);
    let c = change(&p, &request(&p, Move, 2, 0)).unwrap();
    p.finish_stack(c).unwrap();
    assert_eq!(p.book.identity.key("storey/0"), "storey/1");
    assert_eq!(p.book.identity.key("storey/1"), token);
    assert_eq!(p.book.identity.key("storey/2"), "storey/0");
    assert_eq!(
        p.book.house.as_ref().unwrap().datum.planes[0].anchor,
        Some(0)
    );
    round_trip(&p);
}

#[test]
fn stapel_kenngroessen_und_zeichnungen_bleiben_bei_gemischten_eingriffen_zusammen() {
    let mut p = block();
    let source = (p.doc.clone(), p.book.clone());
    let h = p.book.house.as_ref().unwrap();
    let mut oracle: Vec<(String, Doc)> = (0..h.levels.len())
        .map(|i| {
            (
                p.book.identity.key(&format!("storey/{i}")),
                h.doc(&p.doc, i).clone(),
            )
        })
        .collect();
    let mut ever: HashSet<_> = oracle.iter().map(|(k, _)| k.clone()).collect();
    let ground = oracle[0].0.clone();
    for step in 0..28 {
        let n = oracle.len();
        let mut from = (step * 7 + 1) % n;
        let mode = match step % 7 {
            0 | 4 => Insert,
            1 | 6 => Remove,
            _ => Move,
        };
        if mode == Remove && oracle[from].0 == ground {
            from = (from + 1) % n
        }
        let to = if mode == Insert {
            (step * 3) % (n + 1)
        } else {
            (from + 1 + step % (n - 1)) % n
        };
        let r = request(&p, mode, from, to);
        let c = change(&p, &r).unwrap();
        p.finish_stack(c).unwrap();
        match mode {
            Insert => {
                let token = p.book.identity.key(&format!("storey/{to}"));
                assert!(ever.insert(token.clone()));
                oracle.insert(to, (token, Doc::default()));
            }
            Remove => {
                oracle.remove(from);
            }
            Move => {
                let entry = oracle.remove(from);
                oracle.insert(to, entry);
            }
        }
        let h = p.book.house.as_ref().unwrap();
        assert_eq!(h.levels.len(), oracle.len());
        assert_eq!(oracle[h.datum.ground].0, ground);
        for (i, (token, d)) in oracle.iter().enumerate() {
            assert_eq!(p.book.identity.key(&format!("storey/{i}")), *token);
            assert_eq!(h.doc(&p.doc, i), d);
        }
        let bytes = crate::detail::encode(&p.doc, &p.book);
        let (doc, book) = crate::detail::decode(bytes.as_bytes()).unwrap();
        assert_eq!((&doc, &book), (&p.doc, &p.book));
    }
    for _ in 0..28 {
        p.history(false)
    }
    assert_eq!((&p.doc, &p.book), (&source.0, &source.1));
}
