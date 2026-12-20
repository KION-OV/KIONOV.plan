use super::*;
use crate::kern::{opening, Op};

#[test]
fn hanghaus_bogen_versatz_und_oeffnung() -> Result<(), String> {
    let mut p = Plan::new(&Context::default());
    p.kitchen_wall_case()?;
    let before = p.book.network.clone();
    let initial = p.doc.clone();
    let wall = find(&p.doc, 9).unwrap();
    let center = (wall.a + wall.b) * 0.5 + Pt::new(0., 0.325);
    let mut window = opening(&p.doc, 9, center, Kind::Window, 0.40)?;
    window.sill = 0.8;
    window.height = 0.7;
    assert!(!p.execute(&[Op::Add {
        item: window.clone()
    }]));
    let reason = &p.notice.as_ref().unwrap().0;
    assert!(reason.contains("trifft Öffnung"), "{reason}");
    assert_eq!(initial, p.doc);
    assert_eq!(p.book.network, before);
    window.sill = 1.4;
    assert!(p.execute(&[Op::Add { item: window }]), "{:?}", p.notice);
    p.history(false);
    assert!(
        p.execute(&[Op::Move {
            id: 9,
            dx: 0.4,
            dy: 0.
        }]),
        "{:?}",
        p.notice
    );
    assert!(
        p.notice.as_ref().unwrap().0.contains("3,05 → 2,65"),
        "{:?}",
        p.notice
    );
    let g = &p.book.network;
    assert_eq!(g.points.values().filter(|n| n.role == Elbow && n.s == Power).count(), 2);
    for (id, n) in &g.points {
        let old = &before.points[id];
        let dx = if n.role == Source { 0. } else { 0.4 };
        assert!(n.p.dist(old.p + Pt::new(dx, 0.)) < 1e-8);
        assert_eq!(n.z, old.z);
    }
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None)?;
    let loaded = crate::modellkern::load(&path);
    std::fs::remove_file(path).map_err(|e| e.to_string())?;
    assert_eq!(loaded?.1.network, *g);
    p.history(false);
    assert_eq!(p.book.network, before);
    assert_eq!(initial, p.doc);
    assert!(!p.execute(&[Op::Move {
        id: 9,
        dx: 1.75,
        dy: 0.
    }]));
    assert!(
        p.notice.as_ref().unwrap().0.contains("überholen"),
        "{:?}",
        p.notice
    );
    assert_eq!(p.book.network, before);
    Ok(())
}

#[test]
fn hanghaus_steckdose_leitung_und_ruecknahme() -> Result<(), String> {
    let mut p = Plan::new(&Context::default());
    p.room_design_case()?;
    sample_wall_socket(&mut p, 9, false)?;
    let old = p.book.network.clone();
    let w = find(&p.doc, 9).unwrap();
    let door = opening(&p.doc, 9, (w.a + w.b) * 0.5, Kind::Door, 0.9)?;
    assert!(!p.execute(&[Op::Add { item: door }]));
    assert_eq!(p.book.network, old);
    assert!(p.execute(&[Op::Move {
        id: 9,
        dx: 0.4,
        dy: 0.
    }]));
    let g = &p.book.network;
    let l = g.links.values().next().unwrap();
    assert_eq!(g.points[&l.a], old.points[&l.a]);
    assert!(g.points[&l.b].p.dist(old.points[&l.b].p + Pt::new(0.4, 0.)) < 1e-8);
    assert_eq!(g.points[&l.b].z, 0.35);
    assert!((g.length(l, &p.book) - 1.2).abs() < 1e-8);
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None)?;
    let loaded = crate::modellkern::load(&path);
    std::fs::remove_file(path).map_err(|e| e.to_string())?;
    let (doc, book, _) = loaded?;
    assert_eq!(book.network, *g);
    let m = book.network.points[&l.b].wall.as_ref().unwrap();
    assert_eq!(
        m.position(&book.network.points[&l.b], &doc, &book)?,
        g.points[&l.b].p
    );
    p.history(false);
    assert_eq!(p.book.network, old);
    Ok(())
}

#[test]
fn hanghaus_schalter_und_freier_punkt() -> Result<(), String> {
    let mut p = Plan::new(&Context::default());
    p.room_design_case()?;
    sample_wall_socket(&mut p, 9, false)?;
    let w = find(&p.doc, 9).unwrap();
    let mut n = p
        .book
        .network
        .points
        .values()
        .find(|n| n.role == Socket)
        .unwrap()
        .clone();
    n.role = Switch;
    n.wall = None;
    n.p = (w.a + w.b) * 0.5;
    assert!(Mount::nearest(&n, &p.doc, &p.book).is_err());
    n.p = n.p - Pt::new(w.thick * 0.5, 0.);
    let m = Mount::nearest(&n, &p.doc, &p.book)?;
    let mut flipped = p.doc.clone();
    let w = flipped.items.iter_mut().find(|w| w.id == 9).unwrap();
    std::mem::swap(&mut w.a, &mut w.b);
    assert!(m.position(&n, &flipped, &p.book)?.dist(n.p) < 1e-8);
    let mut stale = m.clone();
    stale.key.push('x');
    assert!(stale.position(&n, &p.doc, &p.book).is_err());
    assert!(!p.execute(&[Op::Move {
        id: 9,
        dx: 1.6,
        dy: 0.
    }]));
    Ok(())
}
