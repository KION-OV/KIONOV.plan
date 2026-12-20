use super::*;
use crate::{detail, kern::Op};
fn demo() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_phases();
    p
}
fn report(p: &Plan) -> Report {
    Report::compare(&p.book.phases, &Baseline::read(&p.doc, &p.book))
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}")
}
#[test]
fn door_moved_wall_removed_balanced_csv_and_plans_with_sections() {
    let p = demo();
    let q = report(&p);
    let qty = |stage| q.lines(0, stage).map(|r| r.wall).sum::<f64>();
    assert_eq!(
        q.lines(0, Removed)
            .filter(|r| r.item.kind == Kind::Door && !r.cut)
            .count(),
        1
    );
    assert_eq!(
        q.lines(0, Added)
            .filter(|r| r.item.kind == Kind::Door && !r.cut)
            .count(),
        1
    );
    close(qty(Removed), 1. * 2.1 * 0.24 + 3. * 3. * 0.12);
    close(qty(Added), 1. * 2.1 * 0.24);
    close(
        qty(Stock) - qty(Removed) + qty(Added),
        26. * 3. * 0.24 - 2.1 * 0.24 + 4. * 3. * 0.12,
    );
    assert_eq!(
        q.files(&p.book)
            .iter()
            .filter(|(k, _)| k.ends_with(".svg"))
            .count(),
        11
    );
    let csv = q.csv(&p.book);
    assert_eq!(csv.matches("Durchbruch").count(), 1);
    assert_eq!(csv.matches("Schließung").count(), 1);
    let (d, b) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(
        Report::compare(&b.phases, &Baseline::read(&d, &b)).csv(&b),
        csv
    );
}
#[test]
fn overlap_subtracted_in_both_directions_and_undo() {
    let mut p = demo();
    p.history(false);
    assert_eq!(report(&p).lines(0, Removed).count(), 0);
    assert!(p.execute(&[Op::Move {
        id: 3,
        dx: 0.25,
        dy: 0.
    }]));
    for stage in [Added, Removed] {
        close(
            report(&p).lines(0, stage).map(|r| r.wall).sum(),
            0.25 * 2.1 * 0.24,
        );
    }
    p.history(false);
    p.history(false);
    assert!(p.book.phases.is_empty());
    p.history(true);
    assert!(!p.book.phases.is_empty());
}
#[test]
fn demolition_deducts_opening_only_once_and_rejects_duplicate_keys() {
    let mut p = demo();
    p.history(false);
    assert!(p.execute(&[Op::Delete { id: 1 }]));
    let q = report(&p);
    assert!(!q.rows.iter().any(|r| r.cut));
    close(
        q.lines(0, Removed).map(|r| r.wall).sum(),
        (24. - 2.1) * 0.24,
    );
    let keys = &mut p.book.phases.0[0].keys;
    keys.insert(2, keys[&1].clone());
    assert!(p.book.phases.validate().is_err());
}
#[test]
fn modal_both_sizes() {
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.sample_phases();
        for _ in 0..3 {
            let out = c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |c| p.phases_ui(c),
            );
            assert!(!out.shapes.is_empty());
            assert!(p.phases.open);
        }
    }
}

#[test]
fn umbau_werkzeug_und_farbplan() {
    use super::werkzeug::Action;
    let mut p = demo();
    p.history(false);
    assert!(p.record_stock(&"x".repeat(65)).is_err());
    p.record_stock("Plan A & B").unwrap();
    let (_, saved) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(saved.phases.source(), "Plan A & B");
    assert!(report(&p).svg(0, Stock, &p.book).contains("A &amp; B"));
    let key = p.book.identity.key("item/3");
    let mut e = Editor {
        selected: Some(key.clone()),
        ..Default::default()
    };
    let rev = p.revision.epoch();
    let old = p.book.phases.clone();
    p.phase_action(&mut e, Action::Remove(key.clone(), rev))
        .unwrap();
    assert_eq!(p.book.phases, old);
    assert!(!p.doc.items.iter().any(|i| i.id == 3));
    let q = report(&p);
    assert!(q.lines(0, Added).any(|r| r.reason == "Schließung"));
    let svg = q.svg(0, Compare, &p.book);
    assert!(svg.contains("#ffd000") && svg.contains("#cf1e25"));
    assert!(!q.svg(0, Final, &p.book).contains("#ffd000"));
    assert!(!q.shown(0, Final).any(|r| r.item.id == 3));
    p.phase_action(&mut e, Action::Undo).unwrap();
    e.selected = Some(key.clone());
    assert!(p.phase_action(&mut e, Action::Remove(key, rev)).is_err());
    assert!(p.doc.items.iter().any(|i| i.id == 3));
    assert!(p
        .phase_action(&mut e, Action::Draw(Tool::Draw(Kind::Wall)))
        .unwrap());
    assert_eq!(p.tool, Tool::Draw(Kind::Wall));
}
#[test]
fn h1_umbau_datei() -> Result<(), String> {
    use crate::modellkern::{load, save};
    let Some(path) = std::env::var_os("KIONOV_UMBAU_ORDNER") else {
        return Ok(());
    };
    let dir = std::path::PathBuf::from(path);
    let (d, b, _) = load(&dir.join("KIONOV-Hanghaus-Ausbau-H1.kplan"))?;
    let mut p = Plan::new(&Default::default());
    p.load_project(d.clone(), b, "H1");
    assert_eq!(p.book.index(), 1);
    assert!(p.book.phases.is_empty());
    p.mark_stock()?;
    let baseline = p.book.phases.clone();
    let next = kern::apply(
        &p.doc,
        &[
            Op::Move {
                id: 7,
                dx: 0.65,
                dy: 0.,
            },
            Op::Move {
                id: 12,
                dx: -1.2,
                dy: 0.,
            },
        ],
    )?;
    p.commit_drawing(next)?;
    assert_eq!(baseline, p.book.phases);
    let q = report(&p);
    for stage in [Removed, Added] {
        assert_eq!(q.lines(1, stage).count(), 3);
    }
    assert_eq!(q.lines(0, Removed).count() + q.lines(2, Added).count(), 0);
    assert!(p.apply_step(false)?);
    assert_eq!(p.doc, d);
    assert!(p.apply_step(true)?);
    let file = dir.join("KIONOV-Hanghaus-Umbau-H1.kplan");
    if !file.try_exists().map_err(|e| e.to_string())? {
        save(&file, &p.doc, &p.book, None)?;
    }
    let (after, b, _) = load(&file)?;
    assert_eq!(b.phases, baseline);
    assert_eq!(after, p.doc);
    let files = export(&after, &b);
    assert_eq!(files, q.files(&b));
    for (name, data) in &files {
        let text = String::from_utf8_lossy(data);
        if name == "01-Gelb-Rot.svg" || name == "Schnitt-B-B-Gelb-Rot.svg" {
            assert!(
                text.contains("#ffd000") && text.contains("#cf1e25"),
                "{name}"
            );
        }
        if name == "Schnitt-A-A-Gelb-Rot.svg" {
            assert!(text.contains("#ffd000"));
        }
        if name == "01-Endstand.svg" {
            assert!(text.contains("polyline") && !text.contains("#cf1e25"));
        }
    }
    let folder = ausgabe::save_folder(&dir, "H1-Umbauplaene", files)?;
    println!("{} · {}", file.display(), folder.display());
    Ok(())
}

#[test]
fn akte_teilabbruch_und_aufmass() -> Result<(), String> {
    use super::eingriff::{preview, Edit};
    use super::staende::Role;
    let mut p = demo();
    p.history(false);
    assert!(p.save_state(Role::Permit, "", None).is_err());
    p.save_state(Role::Permit, "Übung · Referenz", None)?;
    let source = p.doc.clone();
    assert!(preview(&p, &[Edit::Cut(1, 1.3, 2.4)]).is_err());
    preview(&p, &[Edit::Cut(1, 0.25, 0.75)])?.apply(&mut p)?;
    assert_ne!(p.doc, source);
    let q = report(&p);
    close(q.lines(0, Removed).map(|r| r.wall).sum(), 0.5 * 3. * 0.24);
    assert_eq!(q.lines(0, Added).count(), 0);
    assert_ne!(p.doc.items.iter().find(|i| i.id == 3).unwrap().host, 1);
    assert!(preview(&p, &[Edit::Move(3, 0., -1.)]).is_err());
    let keep = preview(&p, &[Edit::Keep(1)])?;
    assert_eq!(keep.d, source);
    p.save_state(Role::Survey, "Aufmaß 1", None)?;
    assert!(keep.apply(&mut p).is_err());
    p.decide_state(1, 2, "teil/0/1", "Nachmessen", "Öffnung vor Ort prüfen")?;
    let (_, b) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes())?;
    assert_eq!(b.renovation, p.book.renovation);
    p.restore_state(1)?;
    assert_eq!(p.doc, source);
    assert_eq!(p.book.renovation.as_ref().unwrap().states.len(), 3);
    assert!(p.apply_step(false)?);
    assert_ne!(p.doc, source);
    Ok(())
}
#[test]
fn akte_sichtvergleich() -> Result<(), String> {
    use crate::raum::umbau::{draw, View};
    let mut p = demo();
    p.history(false);
    let v = eingriff::preview(&p, &[eingriff::Edit::Move(3, 3., 0.)])?;
    let axes = report(&p).axes(&p.book);
    let paint = |d: &Doc, b: &Book| {
        draw(
            (&p.doc, &p.book),
            (d, b),
            axes,
            View {
                index: 3,
                ..Default::default()
            },
            [480, 260],
        )
    };
    let red = |v: &[u8]| v[0] > 180 && v[1] < 100;
    let yellow = |v: &[u8]| v[0] > 200 && v[1] > 145 && v[2] < 30;
    let a = paint(&p.doc, &p.book);
    assert!(!a.chunks_exact(3).any(|c| red(c) || yellow(c)));
    let b = paint(&v.d, &v.b);
    assert!(b.chunks_exact(3).any(red));
    assert!(b.chunks_exact(3).any(yellow));
    Ok(())
}
#[test]
fn akte_h1_gesamt() -> Result<(), String> {
    use super::eingriff::{preview, Edit};
    use super::staende::Role;
    let Some(dir) = std::env::var_os("KIONOV_H1_AKTE") else {
        return Ok(());
    };
    let dir = std::path::PathBuf::from(dir);
    let (d, b, _) = crate::modellkern::load(&dir.join("KIONOV-Hanghaus-Ausbau-H1.kplan"))?;
    let mut p = Plan::new(&Default::default());
    p.load_project(d.clone(), b, "H1");
    p.save_state(Role::Permit, "H1 · fiktiver Genehmigungsplan P01", None)?;
    p.state_base(1)?;
    preview(&p, &[Edit::Move(11, 0.12, 0.)])?.apply(&mut p)?;
    p.save_state(Role::Survey, "H1 · synthetisches Aufmaß M01", None)?;
    let key = p.book.identity.key("item/11");
    p.decide_state(1, 2, &key, "Nachmessen", "Türlage 120 mm abweichend")?;
    p.state_base(2)?;
    if std::env::var_os("KIONOV_AKTE_LIVE").is_some() {
        let j = auftrag::start(
            &p,
            "Versetze Tür 12 um 120 cm nach Westen, Y bleibt gleich.",
        )?;
        let edits =
            j.rx.recv_timeout(std::time::Duration::from_secs(200))
                .unwrap()?;
        println!("KI {edits:?}");
        let auto = preview(&p, &edits)?;
        let manual = preview(&p, &[Edit::Move(12, -1.2, 0.)])?;
        assert_eq!(auto.d, manual.d);
    }
    preview(&p, &[Edit::Cut(9, 1.10, 2.60)])?.apply(&mut p)?;
    p.save_state(Role::Phase, "H1 · Rückbau Küche", None)?;
    preview(&p, &[Edit::Move(7, 0.65, 0.), Edit::Move(12, -1.2, 0.)])?.apply(&mut p)?;
    p.save_state(Role::Variant, "H1 · Innenumbau ohne Anbau", None)?;
    let addition = Edit::Wing(2, 5.3, 3.3, 3.);
    preview(&p, &[addition.clone()])?.apply(&mut p)?;
    assert!(preview(&p, &[addition]).is_err());
    assert_eq!(p.book.volumes.bodies.len(), 3);
    assert!(p.apply_step(false)?);
    assert_eq!(p.book.volumes.bodies.len(), 1);
    assert!(p.apply_step(true)?);
    p.save_state(Role::Variant, "H1 · Innenumbau mit Anbau", None)?;
    let file = dir.join("KIONOV-Hanghaus-Umbauakte-H1.kplan");
    if !file.try_exists().map_err(|e| e.to_string())? {
        crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    }
    let (doc, book, _) = crate::modellkern::load(&file)?;
    assert_eq!(doc, p.doc);
    let a = book.renovation.as_ref().unwrap();
    assert_eq!(a.states.len(), 5);
    assert_eq!(a.states[0].model()?.0, d);
    assert_eq!(a.states[4].model()?.0, doc);
    assert_eq!(
        a.decision(1, 2, &key),
        Some("Nachmessen · Türlage 120 mm abweichend".into())
    );
    println!("{} · {} Stände", file.display(), a.states.len());
    let mut loaded = Plan::new(&Default::default());
    loaded.load_project(doc, book, "Prüfung");
    let files = ausdruck::package(&loaded, 2, 5)?;
    for key in [
        "Bauteilflaechen.csv",
        "Raumflaechen.csv",
        "Oeffnungen.csv",
        "Entscheidungen.csv",
        "Umbauakte.html",
    ] {
        assert!(files.iter().any(|(n, v)| n == key && v.len() > 64));
    }
    let folder = ausgabe::save_folder(&dir, "H1-Umbauakte-Plaene", files)?;
    println!("Ausgabe {}", folder.display());
    Ok(())
}
