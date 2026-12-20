use super::*;
use super::{dialog::Pad, eingabe::Order};
use eframe::egui::Context;
fn test_home() -> Plan {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::typen::probe::residence().unwrap();
    p.show_residence(d, b);
    p
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-8, "{a} ≠ {b}")
}
fn set(p: &mut Plan) -> (String, Link) {
    let mut pad = Pad::new(p, None, true).unwrap();
    let v = pad.draft.build().unwrap();
    pad.target_edge(probe::edge(&v.calculate(&pad.book).unwrap()).unwrap())
        .unwrap();
    pad.prepare(p, false).unwrap();
    pad.submit(p).unwrap();
    let k = pad.key.clone();
    (k.clone(), p.book.cuts.0[&k].clone())
}
#[test]
fn zwei_hoehen_und_schraege_werkzeugflaechen() {
    let mut plan = test_home();
    let (k, q) = set(&mut plan);
    let b = &plan.book;
    let v = q.calculate(b).unwrap();
    let h = 4.53_f64;
    let w = 1.2;
    let d = 0.8;
    let net = 70. - 1.35 * 2.4 - w * d;
    near(v.tool_volume, h * w * d);
    near(v.volume(), net * 0.48);
    near(length(v.tracked.as_ref().unwrap()), w);
    let mut count = 0;
    for (i, t) in v.targets.iter().enumerate() {
        let thick = [0.26, 0.22][i];
        let top = [0., 3.33][i];
        assert_eq!(t.level, i + 1);
        assert!(t.result.closed());
        near(t.material, net * thick);
        near(t.overlap, w * d * thick);
        let rim = 2. * (w * (1. + (0.5 / h).powi(2)).sqrt() + d * (1. + (1.2 / h).powi(2)).sqrt());
        near(t.result.area, 2. * net + thick * (34. + 2. * 3.75 + rim));
        for z in [top - thick, top - 0.01, top - thick * 0.37, top] {
            let s = t.result.horizontal(z).unwrap();
            assert_eq!(s.rings.len(), 3);
            near(s.area, net);
            near(s.perimeter, 34. + 7.5 + 4.);
        }
        let section = t.result.vertical(p(21.6, 3.2), p(1.2, 0.5)).unwrap();
        assert_eq!(section.rings.len(), 2);
        let xs: Vec<_> = section
            .rings
            .iter()
            .flat_map(|r| &r.points)
            .filter(|x| (x.y - top).abs() < 1e-8)
            .map(|p| p.x)
            .collect();
        for sign in [-1., 1.] {
            let s = 1.3 * (top + 0.6) / h + sign * 0.65;
            assert!(xs.iter().any(|&v| (v - s).abs() < 1e-8));
        }
        let n = b.solids.mesh(b, 0., Some(i + 1)).len();
        count += t.result.faces.len();
        assert_eq!(n, t.result.faces.len());
    }
    assert_eq!(count, b.solids.mesh(b, 0., None).len());
    assert_eq!(b.cuts.0[&k], q);
    let txt = crate::detail::encode(&plan.doc, b);
    let (_, loaded) = crate::detail::decode(txt.as_bytes()).unwrap();
    assert_eq!(loaded, *b);
}
#[test]
fn gleicher_auftrag_von_hand_und_mit_massnummern() {
    let mut plan = test_home();
    let mut pad = Pad::new(&plan, None, true).unwrap();
    let mut manual = pad.draft.q.clone();
    manual.offset = [0.24, -0.08, 0.];
    let direct = Order::direct(eingabe::EXAMPLE, [0.; 3]).unwrap();
    let ai = Order::from(eingabe::LIVE, [0.; 3], Some("Prüfdaten".into()), [2, 3, 1]).unwrap();
    let ita = Order::direct("Sottrai cavedio X 240 mm, Y -80 mm, Z 0 mm", [1.; 3]).unwrap();
    for q in [&direct, &ai, &ita] {
        q.validate().unwrap();
        assert_eq!(q.offset, manual.offset);
        assert_eq!(q.operation, Operation::Difference);
    }
    pad.task = ai.task.clone();
    pad.receive(ai).unwrap();
    assert_eq!(
        manual.calculate(&pad.book).unwrap(),
        pad.shown().unwrap().calculate(&pad.book).unwrap()
    );
    pad.accept().unwrap();
    pad.draft.delta[0] = "320,5".into();
    pad.prepare(&plan, false).unwrap();
    let r = pad.review.clone().unwrap();
    pad.draft.delta[0] = "319,5".into();
    assert!(pad.submit(&mut plan).is_err());
    assert!(plan.book.cuts.is_empty());
    assert_eq!(r.after.as_ref().unwrap().offset, [0.3205, -0.08, 0.]);
    pad.prepare(&plan, false).unwrap();
    pad.submit(&mut plan).unwrap();
    let real = &plan.book.cuts.0[&pad.key];
    assert_eq!(real.origin.as_ref().unwrap().offset, manual.offset);
    assert_eq!(real.offset, [0.3195, -0.08, 0.]);
}
#[test]
fn mehrdeutigkeit_und_falsche_zuordnung_stoppen() {
    for s in [
        "Schacht abziehen oder vereinigen X 15 mm",
        "Schacht nicht abziehen X 15 mm",
        "Schacht abziehen X 1 mm X 4 mm",
        "Schacht abziehen Z 45 Grad",
        "Schacht abziehen senkrecht 4 mm",
        "Schacht abziehen X 1 mm und senden",
        "Schacht abziehen X 0,7 m",
    ] {
        assert!(Order::direct(s, [0.; 3]).is_err(), "{s}");
    }
    for ids in [[2, 2, 1], [3, 2, 1], [1, 2, 3], [2, 0, 1], [2, 3, 4]] {
        assert!(Order::from(eingabe::LIVE, [0.; 3], None, ids).is_err())
    }
    for (s, m) in [
        ("Vereinige Profilkörper X 1 mm", Operation::Union),
        ("Intersezione solidi Z -21 mm", Operation::Intersection),
    ] {
        assert!(eingabe::recognizes(s));
        assert_eq!(Order::direct(s, [0.; 3]).unwrap().operation, m);
    }
    let mut altered = Order::direct(eingabe::EXAMPLE, [0.; 3]).unwrap();
    altered.numbers.swap(0, 1);
    assert!(altered.validate().is_err())
}
#[test]
fn eine_aktion_enthaelt_alle_quellen_und_alle_ergebnisse() {
    let mut plan = test_home();
    let old = (plan.doc.clone(), plan.book.clone());
    let (k, link) = set(&mut plan);
    let result = plan.book.clone();
    plan.history(false);
    assert_eq!(plan.doc, old.0);
    assert_eq!(plan.book, old.1);
    plan.history(true);
    assert_eq!(plan.book, result);
    let mut pad = Pad::new(&plan, Some(&k), false).unwrap();
    assert!(pad.prepare(&plan, false).is_err());
    pad.prepare(&plan, true).unwrap();
    pad.submit(&mut plan).unwrap();
    assert!(plan.book.cuts.is_empty());
    assert_eq!(plan.book.solids, result.solids);
    assert_eq!(plan.book.sketches, result.sketches);
    plan.history(false);
    assert_eq!(plan.book, result);
    let s = &plan.book.solids.0[&link.tool].sketch;
    assert!(crate::profil::ProfileChange::preview(&plan, Some(s), None).is_err());
    assert!(super::super::modell::Receipt::prepare(&plan, Some(&link.tool), None, &[]).is_err());
}
#[test]
fn werkzeug_breiter_bezug_bleibt_aber_teilung_verlangt_klaerung() {
    let mut plan = test_home();
    let (k, link) = set(&mut plan);
    let mut change = Pad::new(&plan, Some(&k), false).unwrap();
    change.draft.delta[1] = "110".into();
    change.prepare(&plan, false).unwrap();
    let id = plan.book.solids.0[&link.tool].sketch.clone();
    let mut d = plan.book.sketches.0[&id].clone();
    let old = plan.book.clone();
    d.shape = d.shape.transform(|v| p(21. + (v.x - 21.) * 1.25, v.y));
    let issue = crate::profil::ProfileChange::preview(&plan, Some(&id), Some(d.clone())).unwrap();
    assert_eq!(issue.effects.len(), 4);
    issue.apply(&mut plan).unwrap();
    assert!(change.submit(&mut plan).is_err());
    let new = link.calculate(&plan.book).unwrap();
    near(length(&new.tracked.unwrap()), 1.5);
    near(new.volume(), (66.76 - 1.5 * 0.8) * 0.48);
    d.shape.outside.split(0, 0.5).unwrap();
    assert!(crate::profil::ProfileChange::preview(&plan, Some(&id), Some(d)).is_err());
    plan.history(false);
    assert_eq!(plan.book, old);
}
#[test]
fn einzelziel_vereinigung_und_schnitt_ohne_zweite_menge() {
    for op in [
        Operation::Union,
        Operation::Intersection,
        Operation::Difference,
    ] {
        let mut plan = test_home();
        let mut pad = Pad::new(&plan, None, true).unwrap();
        pad.draft.q.operation = op;
        if op == Operation::Union {
            assert!(pad.prepare(&plan, false).is_err())
        }
        pad.draft.q.targets.truncate(1);
        pad.prepare(&plan, false).unwrap();
        pad.submit(&mut plan).unwrap();
        let q = &plan.book.cuts.0[&pad.key];
        assert_eq!(plan.book.solids.0.len(), 2);
        assert_eq!(plan.book.sketches.0.len(), 2);
        let r = q.calculate(&plan.book).unwrap();
        let a = 66.76 * 0.26;
        let b = 0.96 * 4.53;
        let ab = 0.96 * 0.26;
        near(
            r.volume(),
            match op {
                Operation::Union => a + b - ab,
                Operation::Difference => a - ab,
                Operation::Intersection => ab,
            },
        );
        assert!(r.targets[0].result.closed())
    }
}
#[test]
fn keine_doppelte_rolle_kein_verlorenes_ziel() {
    let mut plan = test_home();
    let (k, link) = set(&mut plan);
    let mut pad = Pad::new(&plan, Some(&k), false).unwrap();
    pad.draft.q.reference = None;
    pad.draft.q.tool = link.targets[0].clone();
    assert!(pad.prepare(&plan, false).is_err());
    pad.draft.q.tool = link.tool.clone();
    pad.draft.delta[0] = "20000".into();
    assert!(pad.prepare(&plan, false).is_err());
    pad.draft.delta[0] = "NaN".into();
    assert!(pad.prepare(&plan, false).is_err());
    let mut b = plan.book.clone();
    b.cuts.0.insert(uid(), link.clone());
    assert!(b.cuts.validate(&b).is_err());
    let mut b = plan.book.clone();
    b.solids.0.remove(&link.tool);
    assert!(b.cuts.validate(&b).is_err());
    let mut b = plan.book.clone();
    b.cuts.0.get_mut(&k).unwrap().targets.clear();
    assert!(b.cuts.validate(&b).is_err());
    let mut b = plan.book.clone();
    b.sketches
        .0
        .get_mut(&b.solids.0[&link.tool].sketch)
        .unwrap()
        .shape
        .outside = Path::circle(p(21.6, 3.2), 0.45).unwrap();
    assert!(b.cuts.validate(&b).is_err());
}
#[test]
fn seitenwechsel_und_ausgabe_aendern_keine_geometrie() {
    let mut plan = test_home();
    let (k, link) = set(&mut plan);
    let pad = Pad::new(&plan, Some(&k), false).unwrap();
    let mut view = darstellung::View::default();
    let ctx = Context::default();
    view.update(&ctx, &plan.book, &pad.shown());
    let original = link.calculate(&plan.book).unwrap();
    for i in [0, 1] {
        view.index = i;
        for f in [0.2, 0.5, 0.8] {
            view.fraction = f;
            let z = view.z().unwrap();
            for suffix in ["svg", "csv", "json", "obj"] {
                assert!(!export::data(&link, &original, i, z, suffix)
                    .unwrap()
                    .is_empty())
            }
            assert_eq!(view.result().unwrap(), &original);
        }
    }
}
