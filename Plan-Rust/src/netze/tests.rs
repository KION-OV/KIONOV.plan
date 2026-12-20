use super::*;
fn sample() -> Plan {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_network();
    p
}
#[test]
fn plan_ifc_and_bill_use_same_committed_segments() {
    let mut p = sample();
    assert!(p.book.network.is_empty());
    let e = std::mem::take(&mut p.network);
    p.finish_network(&e).unwrap();
    let packet = ausgabe::package(&p.doc, &p.book).unwrap();
    let read = |suffix: &str| {
        String::from_utf8(
            packet
                .iter()
                .find(|(k, _)| k.ends_with(suffix))
                .unwrap()
                .1
                .clone(),
        )
        .unwrap()
    };
    let ifc = read(".ifc");
    let plan = read("Netz-00.svg") + &read("Netz-01.svg");
    let csv = read("Leistungsverzeichnis.csv");
    let mut raw = 0.;
    let mut count = 0;
    for row in csv.lines().skip(1) {
        let c = row.split(';').collect::<Vec<_>>();
        assert!(ifc.contains(&format!("{}('{}'", c[2], c[3])), "{}", row);
        assert!(plan.contains(c[1]));
        if c[4] == "m" {
            count += 1;
            raw += c[5].replace(',', ".").parse::<f64>().unwrap();
        }
    }
    let q = p.book.network.analyze(&p.doc, &p.book);
    assert_eq!(count, p.book.network.links.len());
    assert!((raw - q.length).abs() <= 0.00005 * count as f64);
    assert_eq!(ifc.matches("=IFCDISTRIBUTIONSYSTEM(").count(), 2);
}
#[test]
fn source_anchors_export_exactly_once() {
    let mut p = sample();
    p.network.draft = Network::default();
    p.network.draft.migrate(&p.doc, &p.book);
    let old = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    let e = std::mem::take(&mut p.network);
    p.finish_network(&e).unwrap();
    let new = crate::ifc::write(&p.doc, &p.book, &p.book.meta).unwrap();
    for product in ["=IFCLIGHTFIXTURE(", "=IFCAIRTERMINAL("] {
        assert_eq!(old.matches(product).count(), new.matches(product).count());
    }
}
#[test]
fn branches_two_levels_load_factor_and_open_end() {
    let p = sample();
    let g = &p.network.draft;
    g.validate().unwrap();
    let q = g.analyze(&p.doc, &p.book);
    assert_eq!(q.children[&2].len(), 2);
    assert_eq!(q.children[&6].len(), 2);
    assert!(q.errors[&8].iter().any(|e| e.contains("Offenes Ende")));
    let rise = g.links.values().find(|l| l.a == 4 && l.b == 5).unwrap();
    assert!((g.length(rise, &p.book) - p.book.house.as_ref().unwrap().z(1)).abs() < 1e-8);
    assert_eq!((q.sums[&1].load, q.sums[&1].design), (624., 324.));
    assert_ne!(q.rooms[&3], q.rooms[&7]);
    assert!(q.sums.values().any(|v| v.load == 75.));
    let files = g.files(&q, &p.book);
    assert_eq!(files.len(), 5);
    assert!(
        String::from_utf8_lossy(&files.iter().find(|(k, _)| k == "Schema.svg").unwrap().1)
            .contains("Prüfen")
    );
}
#[test]
fn branch_change_dupe_and_orphan_guard() {
    let mut p = sample();
    let g = &mut p.network.draft;
    assert!(g.connect(2, 1, &p.book).unwrap_err().contains("Doppelte"));
    g.points.get_mut(&3).unwrap().load = None;
    assert_eq!(g.analyze(&p.doc, &p.book).sums[&1].missing, 1);
    let id = g.add(Power, 2, Source, 0, &p.book, Pt::new(1., 1.), 1.);
    assert!(g.connect(id, 3, &p.book).is_err());
    g.detach(3);
    let lamp = g.points.get_mut(&3).unwrap();
    lamp.group = 2;
    lamp.load = Some(27.);
    lamp.p = Pt::new(1.7, 6.);
    g.connect(id, 3, &p.book).unwrap();
    let q = g.analyze(&p.doc, &p.book);
    assert_eq!(q.sums[&1].load, 600.);
    assert_eq!(q.sums[&id].load, 27.);
    assert!(q.rooms[&3].starts_with("0.04"));
    g.points.remove(&3);
    assert!(g.validate().is_err());
}
#[test]
fn migrate_once_preserve_anchor_move_undo_and_save() {
    let mut p = sample();
    p.network.draft = Network::default();
    let g = &mut p.network.draft;
    assert!(g.migrate(&p.doc, &p.book) > 4);
    assert_eq!(g.migrate(&p.doc, &p.book), 0);
    let n = g.points.values().next().unwrap().clone();
    let no = n.anchor.unwrap().0;
    let e = std::mem::take(&mut p.network);
    p.finish_network(&e).unwrap();
    assert!(p.execute(&[crate::kern::Op::Move {
        id: no,
        dx: 0.1,
        dy: 0.
    }]));
    assert!((p.book.network.points[&n.id].p.x - n.p.x - 0.1).abs() < 1e-8);
    let (_, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(p.book.network, b.network);
    p.history(false);
    assert_eq!(p.book.network.points[&n.id].p, n.p);
    p.history(false);
    assert!(p.book.network.is_empty());
}
#[test]
fn drain_and_missing_return() {
    let b = Book::default();
    let mut g = Network::default();
    let a = g.add(Drain, 1, Source, 0, &b, Pt::new(0., 0.), 0.5);
    let t = g.add(Drain, 1, Tap, 0, &b, Pt::new(2., 0.), 0.1);
    let line = g.connect(a, t, &b).unwrap();
    let f = g.add(Heat, 1, End, 0, &b, Pt::new(3., 1.), 0.2);
    let q = g.analyze(&Doc::default(), &b);
    assert!(q.status(line).contains("Gegengefälle"));
    assert!(q.status(f).contains("Rücklauf"));
    g.points.get_mut(&t).unwrap().z = 0.6;
    g.add(Return, 1, End, 0, &b, Pt::new(3., 1.1), 0.2);
    let q = g.analyze(&Doc::default(), &b);
    assert!(!q.status(line).contains("Gegengefälle"));
    assert!(!q.status(f).contains("Rücklauf"));
}
#[test]
fn can_draw_connect_and_open_schema() {
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.sample_workshop();
        p.open_network();
        let e = &mut p.network;
        e.drawing = true;
        e.connect_or_add(None, Pt::new(2., 1.), &p.book).unwrap();
        e.connect_or_add(None, Pt::new(3., 1.), &p.book).unwrap();
        assert_eq!(e.draft.links.len(), 1);
        for view in 0..3 {
            p.network.view = view;
            let out = c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |c| p.network_ui(c),
            );
            assert!(!out.shapes.is_empty());
            assert!(p.network.open);
        }
    }
}
