use super::*;

fn stack_project() -> (Doc, Book) {
    use crate::detail::material::System;
    let (d, b) = project();
    let mut e = Edit::start(&d, &b, Kind::Wall, None, Some(1));
    e.def.name = "Nordwand 36".into();
    let mut s = Spec::for_wall(360.);
    s.assign_material(System::Clt);
    s.wood = true;
    s.overlap = 32.;
    s.recess = 121.;
    e.bind_assembly(&s);
    assert_eq!(e.def.mm[0], 360.);
    let p = e.trial(&d, &b).unwrap();
    assert_eq!((p.changes.stacks, p.changes.n), (8, 8));
    (p.doc, p.book)
}
#[test]
fn lokale_schichten_und_eigene_fensterlage_ueber_zwei_stockwerke() {
    use crate::detail::{material::System, Draft};
    let (d, b) = stack_project();
    let mut detail = Draft::new(&b, Basis::read(&d, 5).unwrap());
    assert_eq!(detail.spec.recess, 121.);
    detail.spec.recess = 105.;
    detail.spec.gap = 17.;
    let (d, b) = detail.checked(&d, &b).unwrap();
    assert_eq!(b.types.links[&1].local, 0);
    assert_eq!(b.walls[&1].recess, 121.);
    let mut manual = Draft::new(&b, Basis::read(&d, 3).unwrap());
    manual.spec.assign_material(System::Reinforced);
    let mut agent = manual.clone();
    agent.spec = agent.was.clone();
    let agent=crate::assistenz::parse(&agent,r#"{"set":{"material":"REINFORCED_CONCRETE"},"reason":"Kern beibehalten, Baustoff wechseln.","check":"Fensteranschluss und Sockel abgleichen."}"#).unwrap();
    assert_eq!(agent.spec, manual.spec);
    assert!(crate::assistenz::parse(
        &agent,
        r#"{"set":{"material":"STEEL_STUD_WALL","concrete":true},"reason":"Probe","check":"Probe"}"#
    )
    .is_err());
    let (d, b) = manual.checked(&d, &b).unwrap();
    assert_eq!(b.types.links[&3].local, 1);
    assert!(b.types.label(3).unwrap().contains("lokal Aufbau"));
    let mut p = Plan::new(&Context::default());
    p.load_project(d, b, "Wohnhaus · Probe");
    let (d, b) = (p.doc.clone(), p.book.clone());
    let mut e = Edit::start(&d, &b, Kind::Wall, Some(1), None);
    let mut s = b.walls[&1].clone();
    s.assign_material(System::TimberComposite);
    s.insulation += 45.;
    s.recess = 145.;
    e.def.mm[0] = s.total() as f64;
    e.def.assembly = Some(Assembly::from_spec(&s));
    let out = e.trial(&d, &b).unwrap();
    assert_eq!(
        (out.changes.stacks, out.changes.local, out.changes.windows),
        (7, 1, 1)
    );
    p.try_commit_all(out.doc, out.book, true).unwrap();
    let (doc, book) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(book.walls, p.book.walls);
    assert_eq!(book.walls[&3].material(), System::Reinforced);
    assert_eq!(book.walls[&3].total(), 360.);
    assert_eq!(book.walls[&1].total(), 405.);
    assert_eq!(book.walls[&12].material(), System::TimberComposite);
    for (n, expected) in [(5, 105.), (6, 145.)] {
        let w = book.spec(&Basis::read(&doc, n).unwrap());
        assert_eq!(w.material(), System::TimberComposite);
        assert_eq!(w.recess, expected);
        close(find(&doc, n).unwrap().thick, 0.405);
    }
    p.history(false);
    assert_eq!((&p.doc, &p.book), (&d, &b));
    p.history(true);
    assert_eq!(p.book.walls, book.walls);
    let mut t = Edit::start(&p.doc, &p.book, Kind::Wall, Some(1), None);
    t.rows.iter_mut().find(|r| r.item.id == 3).unwrap().local &= !1;
    let all = t.trial(&p.doc, &p.book).unwrap();
    assert_eq!(all.book.walls[&3].material(), System::TimberComposite);
    close(find(&all.doc, 3).unwrap().thick, 0.405);
}
#[test]
fn ungueltiger_anschluss_und_falsche_herkunft_werden_abgewiesen() {
    use crate::detail::material::System;
    let (d, mut b) = stack_project();
    let mut own = b.walls[&1].clone();
    own.recess = 220.;
    own.frame = 100.;
    b.windows.insert(5, own);
    let mut e = Edit::start(&d, &b, Kind::Wall, Some(1), None);
    let mut s = Spec::for_wall(240.);
    s.assign_material(System::SteelFrame);
    e.def.assembly = Some(Assembly::from_spec(&s));
    assert!(e.trial(&d, &b).is_err());
    e.def.mm[0] = 240.;
    let msg = e.trial(&d, &b).err().unwrap();
    assert!(msg.contains("F-05") && msg.contains("Rahmen"), "{msg}");
    assert_eq!(b.walls[&1].total(), 360.);
    let mut wrong = b.clone();
    wrong
        .walls
        .get_mut(&1)
        .unwrap()
        .assign_material(System::SteelFrame);
    assert!(wrong.types.validate_assemblies(&wrong.walls).is_err());
    assert!(crate::modellkern::BuildingModel::new(&d, &wrong).is_err());
    assert!(crate::ifc::write(&d, &wrong, &b.meta).is_err());
    wrong.sync(&d);
    assert_eq!(wrong.types.links[&1].local, 1);
    wrong.types.validate_assemblies(&wrong.walls).unwrap();
    let mut malformed = b.walls[&1].clone();
    malformed.concrete = true;
    assert!(malformed.range().is_err());
    e.remove = true;
    let detached = e.trial(&d, &b).unwrap();
    assert_eq!(detached.book.walls, b.walls);
    let next = Edit::start(&d, &detached.book, Kind::Wall, None, None);
    assert_ne!(next.id, 1);
}
#[test]
fn fuenf_konstruktionen_haben_eigene_materialcodes() {
    use crate::detail::material::System;
    let mut codes = BTreeSet::new();
    for m in System::ALL {
        let (d, b) = project();
        let mut e = Edit::start(&d, &b, Kind::Wall, None, Some(1));
        let mut s = Spec::for_wall(360.);
        s.assign_material(m);
        e.bind_assembly(&s);
        let out = e.trial(&d, &b).unwrap();
        assert!(codes.insert(m.code()));
        assert!(crate::schichten::mengen(&out.doc, &out.book)
            .iter()
            .any(|r| r.wall == 1 && r.material == m.name() && r.confirmed));
        let file = crate::ifc::write(&out.doc, &out.book, &b.meta).unwrap();
        assert_eq!(file.matches("=IFCMATERIALLAYER(").count(), 4);
        assert_eq!(file.matches("=IFCMATERIALLAYERSET(").count(), 1);
        assert_eq!(file.matches("=IFCMATERIALLAYERSETUSAGE(").count(), 8);
        assert_eq!(file.matches("=IFCWALLTYPE(").count(), 1);
        assert!(file.contains(m.code()));
        assert!(file.contains(".AXIS2.,.NEGATIVE.,0.18,$)"));
        assert_eq!(file.contains("ASSEMBLY_ENVELOPE"), m.envelope());
    }
}

use crate::{
    detail::{decode, encode},
    kern::{Op, Pt},
};

pub(super) fn project() -> (Doc, Book) {
    let mut d = Doc::default();
    for (x, y, u, v) in [
        (0., 0., 18., 0.),
        (18., 0., 18., 6.),
        (18., 6., 0., 6.),
        (0., 6., 0., 0.),
    ] {
        d.items.push(Item {
            id: d.items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(x, y),
            b: Pt::new(u, v),
            ..Default::default()
        });
    }
    for i in 0..6 {
        let x = 1. + i as f64 * 2.75;
        d.items.push(Item {
            id: i + 5,
            kind: Kind::Window,
            a: Pt::new(x, 0.),
            b: Pt::new(x + 1.2, 0.),
            host: 1,
            height: 1.5,
            sill: 0.9,
            ..Default::default()
        });
    }
    d.items.push(Item {
        id: 11,
        kind: Kind::Door,
        a: Pt::new(4.5, 6.),
        b: Pt::new(3.5, 6.),
        host: 3,
        height: 2.1,
        sill: 0.,
        ..Default::default()
    });
    let mut h = House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    (
        d,
        Book {
            house: Some(h),
            ..Default::default()
        },
    )
}
fn bound() -> (Doc, Book) {
    let (d, b) = project();
    let mut edit = Edit::start(&d, &b, Kind::Window, None, Some(5));
    edit.def.name = "Hoffenster".into();
    for row in &mut edit.rows {
        row.selected = true;
    }
    let result = edit.trial(&d, &b).unwrap();
    assert_eq!(result.changes.n, 12);
    assert_eq!(d, result.doc);
    (result.doc, result.book)
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 0.00001, "{a} statt {b}")
}

#[test]
fn twelve_windows_two_independent_exceptions_and_quantities_survive_reload() {
    let (d, b) = bound();
    let mut edit = Edit::start(&d, &b, Kind::Window, Some(1), None);
    for row in &mut edit.rows {
        if [5, 16].contains(&row.item.id) {
            row.local = 1;
        }
    }
    edit.def.mm[0] = 1400.;
    let t = edit.trial(&d, &b).unwrap();
    assert_eq!(
        (t.changes.n, t.changes.different, t.changes.local),
        (12, 10, 2)
    );
    assert_eq!((t.levels[&0].different, t.levels[&1].different), (5, 5));
    close(t.changes.area, 3.);
    close(t.changes.volume, -0.72);
    let (d, b) = decode(encode(&t.doc, &t.book).as_bytes()).unwrap();
    assert_eq!(b.types, t.book.types);
    for i in 0..2 {
        let level = floor(&d, b.house.as_ref(), i);
        for w in level.items.iter().filter(|w| w.kind == Kind::Window) {
            let label = b.types.label(w.id).unwrap();
            assert!(label.contains("Hoffenster"));
            if [5, 16].contains(&w.id) {
                assert!(label.contains("lokal Breite"));
                close(mm(w)[0], 1200.)
            } else {
                assert!(!label.contains("lokal"));
                close(mm(w)[0], 1400.)
            }
        }
    }
    // Eine lokale Breite darf nicht auch die Typ-Höhe blockieren.
    let mut edit = Edit::start(&d, &b, Kind::Window, Some(1), None);
    edit.def.mm = [1200., 1400., 900.];
    let same = edit.trial(&d, &b).unwrap();
    assert_eq!(same.changes.different, 12);
    let mut edit = Edit::start(&same.doc, &same.book, Kind::Window, Some(1), None);
    edit.def.mm[0] = 1350.;
    let t = edit.trial(&same.doc, &same.book).unwrap();
    assert_eq!(t.changes.different, 10);
    close(mm(find(&t.doc, 5).unwrap())[0], 1200.);
    close(mm(find(&t.doc, 5).unwrap())[1], 1400.);
}

#[test]
fn ordinary_edits_pin_only_the_affected_dimension_and_project_undo_is_atomic() {
    let (d, b) = bound();
    let mut p = Plan::new(&Context::default());
    p.load_project(d, b, "Typen");
    let mut i = find(&p.doc, 5).unwrap().clone();
    i.sill = 0.85;
    assert!(p.execute(&[Op::Set { item: i }]));
    assert_eq!(p.book.types.links[&5].local, 4);
    let old = (p.doc.clone(), p.book.clone());
    let mut e = Edit::start(&p.doc, &p.book, Kind::Window, Some(1), None);
    e.def.mm = [1350., 1450., 1000.];
    let t = e.trial(&p.doc, &p.book).unwrap();
    p.commit_all(t.doc, t.book, true);
    close(mm(find(&p.doc, 5).unwrap())[2], 850.);
    close(mm(find(&p.doc, 6).unwrap())[2], 1000.);
    p.history(false);
    assert_eq!((p.doc.clone(), p.book.clone()), old);
}

#[test]
fn wall_and_door_types_preserve_host_orientation_and_details() {
    let (d, b) = project();
    let mut e = Edit::start(&d, &b, Kind::Wall, None, Some(1));
    for row in &mut e.rows {
        row.selected = row.item.id == 1
    }
    e.def.mm[0] = 320.;
    let t = e.trial(&d, &b).unwrap();
    close(t.changes.volume, 3.456);
    assert!(t
        .doc
        .items
        .iter()
        .filter(|i| i.host == 1)
        .all(|i| i.thick == 0.32));
    let mut stored = b.clone();
    let basis = Basis::read(&d, 1).unwrap();
    stored.store(&basis, &b.spec(&basis));
    let mut e = Edit::start(&d, &stored, Kind::Wall, None, Some(1));
    e.def.mm[0] = 320.;
    assert!(e.trial(&d, &stored).is_err());
    let mut e = Edit::start(&d, &b, Kind::Door, None, Some(11));
    e.def.mm[0] = 1100.;
    let t = e.trial(&d, &b).unwrap();
    let door = find(&t.doc, 11).unwrap();
    assert_eq!(door.host, 3);
    close(door.a.x, 4.55);
    close(door.b.x, 3.45);
    assert_eq!(t.changes.different, 2);
}

#[test]
fn invalid_overlaps_and_stale_preview_have_no_effect() {
    let (d, b) = bound();
    let mut e = Edit::start(&d, &b, Kind::Window, Some(1), None);
    e.def.mm[0] = 3150.;
    assert!(e.trial(&d, &b).is_err());
    e.def.mm[0] = 1300.;
    let mut other = b.clone();
    other.meta.revision = "ZZ".into();
    assert!(e.trial(&d, &other).is_err());
    let mut wrong = b.clone();
    wrong.types.links.get_mut(&5).unwrap().local = 8;
    assert!(wrong.types.validate(&d, wrong.house.as_ref()).is_err());
    assert!(decode(encode(&d, &wrong).as_bytes()).is_err());
    wrong.types.links.get_mut(&5).unwrap().local = 0;
    wrong.types.definitions.get_mut(&1).unwrap().mm[0] = 3000.;
    assert!(decode(encode(&d, &wrong).as_bytes()).is_err());
    assert_eq!(b.types.links.len(), 12);
}

#[test]
fn copying_detaching_switching_and_deleting_are_independent() {
    let (mut d, mut b) = bound();
    b.types.copy(5, 35);
    let mut extra = find(&d, 5).unwrap().clone();
    extra.id = 35;
    extra.host = 3;
    extra.a.y = 6.;
    extra.b.y = 6.;
    d.items.push(extra);
    b.types.sync(&d, b.house.as_ref());
    assert_eq!(b.types.links[&35], b.types.links[&5]);
    d.items.retain(|i| i.id != 35);
    b.types.sync(&d, b.house.as_ref());
    assert!(b.types.label(35).is_none());
    let mut e = Edit::start(&d, &b, Kind::Window, None, Some(5));
    e.def.name = "Schmal".into();
    e.def.mm[0] = 1050.;
    let t = e.trial(&d, &b).unwrap();
    assert_eq!(t.book.types.links[&5].source, 2);
    assert_eq!(t.book.types.links[&6].source, 1);
    let mut e = Edit::start(&t.doc, &t.book, Kind::Window, Some(1), None);
    e.remove = true;
    let after = e.trial(&t.doc, &t.book).unwrap();
    assert_eq!(after.changes.detached, 11);
    assert_eq!(after.doc, t.doc);
    assert_eq!(after.book.types.links.len(), 1);
    assert!(after.book.types.label(5).unwrap().contains("Schmal"));
}
