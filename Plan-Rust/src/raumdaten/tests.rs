use super::*;
use crate::{
    beispiel, detail,
    gebaeude::House,
    geschossende, identitaet, ifc,
    kern::{Item, Kind},
    mengen, planblatt,
    treppe::Stair,
};

fn wall(id: u32, x: f64, y: f64, xx: f64, yy: f64) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a: Pt::new(x, y),
        b: Pt::new(xx, yy),
        thick: 0.2,
        ..Item::default()
    }
}
fn rect(w: f64) -> Doc {
    Doc {
        items: vec![
            wall(1, 0., 0., w, 0.),
            wall(2, w, 0., w, 4.),
            wall(3, w, 4., 0., 4.),
            wall(4, 0., 4., 0., 0.),
        ],
    }
}
#[test]
fn zwanzigtausend_stempel_bleiben_speicherbar() {
    let d = rect(6.);
    let mut b = name_room(&d, &Book::default(), 0, "1", "Test");
    let mut r = b.rooms.records[0].clone();
    r.state = Status::Archived;
    for i in 1..20_000 {
        r.key = format!("room/0/alt/{i}");
        b.rooms.records.push(r.clone());
    }
    b.rooms.validate(&d, &b).unwrap();
    r.key = "room/0/alt/20000".into();
    b.rooms.records.push(r);
    assert!(b.rooms.validate(&d, &b).unwrap_err().contains("20.000"));
}
#[test]
fn virtuelle_liste_filtert_mit_originalindex_und_erhaelt_archiv_und_summen() {
    let d = rect(6.);
    let mut b = name_room(&d, &Book::default(), 0, "1", "Alt");
    b.rooms.records[0].state = Status::Review;
    let mut r = b.rooms.records[0].clone();
    r.state = Status::Archived;
    r.key.push_str("~2");
    b.rooms.records.push(r);
    let mut s = RoomUI::default();
    s.show(&d, &b, None);
    assert_eq!(s.free, vec![0]);
    let template = s.rows[0].clone();
    s.rows.resize(15_456, template);
    s.rows[15_455].stamp.info.name = "Atelier".into();
    let all = RoomList::new(&s, &b);
    assert_eq!(all.count, 15_456);
    assert_eq!(
        &all.entries[..3],
        &[Line::Review, Line::Stamp(Choice::Prior(0)), Line::Floor(0)]
    );
    assert_eq!(all.entries.last(), Some(&Line::Archive(1)));
    s.expanded = true;
    assert_eq!(
        RoomList::new(&s, &b).entries.last(),
        Some(&Line::Stamp(Choice::Prior(1)))
    );
    s.select(Choice::Current(15_455), &b);
    s.search = "ATELIER".into();
    let limited = RoomList::new(&s, &b);
    assert_eq!(
        limited.entries,
        vec![Line::Floor(0), Line::Stamp(Choice::Current(15_455))]
    );
    assert_eq!(limited.net, s.rows[0].room.flaeche);
    s.floor = Some(1);
    assert_eq!(RoomList::new(&s, &b).entries, vec![Line::Empty]);
    assert_eq!(s.selected, Some(Choice::Current(15_455)));
}
#[test]
fn gleiches_geschoss_mit_geaenderter_treppenoeffnung_erneuert_nettoflaeche() {
    let doc = beispiel::haus();
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    h.stairs.push(Stair::sample());
    let b = Book {
        house: Some(h),
        ..Book::default()
    };
    let rooms = places(&doc, &b);
    let n = rooms
        .iter()
        .position(|r| r.ix == 1 && platte::flaeche(&r.room.punkte) - r.room.flaeche > 3.)
        .unwrap();
    let base = name_room(&doc, &b, n, "G1", "Galerie");
    let mut changed = base.clone();
    changed.house.as_mut().unwrap().stairs.clear();
    reconcile(&doc, &base, &doc, &mut changed);
    assert!(
        (changed.rooms.records[0].last_area - base.rooms.records[0].last_area - 3.4944).abs()
            < 1e-6
    );
}
/// BIM-47: Ein neuer Schornstein erneuert die gemerkte Fläche des Raums.
#[test]
fn schornstein_erneuert_die_nettoflaeche() {
    let doc = beispiel::haus();
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    let b = Book { house: Some(h), ..Book::default() };
    let rooms = places(&doc, &b);
    let n = (0..rooms.len()).max_by(|a, b| rooms[*a].room.flaeche.total_cmp(&rooms[*b].room.flaeche)).unwrap();
    let base = name_room(&doc, &b, n, "W1", "Wohnen");
    let mut neu = base.clone();
    let angabe = crate::fensterprobe::schornsteinbild::zug()["angabe"].clone();
    let mut zug: crate::schornstein::Zug = serde_json::from_value(angabe).unwrap();
    zug.ort = rooms[n].room.mitte;
    neu.schornsteine.zuege.insert(1, zug);
    reconcile(&doc, &base, &doc, &mut neu);
    let [alt, neu] = [&base, &neu].map(|b| b.rooms.records[0].last_area);
    assert!((alt - neu - 0.1936).abs() < 1e-6, "{alt} {neu}");
}
fn name_room(d: &Doc, b: &Book, n: usize, number: &str, name: &str) -> Book {
    let mut ui = RoomUI::default();
    ui.show(d, b, Some(Choice::Current(n)));
    ui.fields = Info {
        number: number.into(),
        name: name.into(),
        usage: "Arbeit".into(),
        target: 22.25,
        offset: -0.085,
        finish: "Parkett".into(),
    };
    assert!(ui.pending());
    ui.update(d, b, false).unwrap()
}
fn changed(d: &Doc, b: &Book, next: &Doc) -> Book {
    let mut after = b.clone();
    identitaet::reconcile(d, b, next, &mut after);
    reconcile(d, b, next, &mut after);
    after.rooms.validate(next, &after).unwrap();
    after
}
fn preserved(d: &Doc, b: &Book) -> Book {
    let json = detail::encode(d, b);
    let (plan, after) = detail::decode(json.as_bytes()).unwrap();
    assert_eq!(d, &plan);
    assert_eq!(&after.rooms, &b.rooms);
    after
}

#[test]
fn move_and_split_one_wall_keep_stamp_and_ifc_identity() {
    let d = rect(6.);
    let original = Book::default();
    let key = places(&d, &original)[0].stamp.key.clone();
    let b = name_room(&d, &original, 0, "A.01", "Atelier");
    let bigger = rect(7.);
    let b = changed(&d, &b, &bigger);
    assert_eq!(b.rooms.pending(), 0);
    assert!((b.rooms.records[0].last_area - 6.8 * 3.8).abs() < 1e-8);
    let mut split = bigger.clone();
    split.items[0].b.x = 2.;
    split.items.push(wall(9, 2., 0., 7., 0.));
    split.items.reverse();
    let b = changed(&bigger, &b, &split);
    assert_eq!(b.rooms.pending(), 0);
    let b = preserved(&split, &b);
    let place = &places(&split, &b)[0];
    assert_eq!(place.stamp.info.name, "Atelier");
    assert_eq!(place.stamp.key, key);
    let guid = ifc::global_id(&b.meta.uid, "SPACE", &key);
    for (d, b) in [(&d, &original), (&split, &b)] {
        let file = ifc::write(d, b, &b.meta).unwrap();
        assert_eq!(file.matches(&guid).count(), 1);
    }
}

#[test]
fn split_merge_review_archive_reassign_preserves_both_names() {
    let d = rect(6.);
    let mut split = d.clone();
    split.items.push(wall(5, 3., 0., 3., 4.));
    let b = name_room(&d, &Book::default(), 0, "A.01", "Atelier");
    let original = b.rooms.records[0].key.clone();
    let divided = preserved(&split, &changed(&d, &b, &split));
    assert_eq!(divided.rooms.pending(), 1);
    let mut ui = RoomUI::default();
    ui.show(&split, &divided, None);
    assert_eq!(ui.selected, Some(Choice::Prior(0)));
    assert!(ui.update(&split, &divided, false).is_err());
    assert_eq!(ui.rows.len(), 2);
    ui.target = Some(0);
    let a = ui.update(&split, &divided, false).unwrap();
    let b = name_room(&split, &a, 1, "A.02", "Lager");
    let merged = preserved(&d, &changed(&split, &b, &d));
    assert_eq!(merged.rooms.pending(), 2);
    ui.show(&d, &merged, None);
    assert_eq!(ui.rows.len(), 1);
    assert_ne!(ui.rows[0].stamp.key, original);
    let archived = ui.update(&d, &merged, true).unwrap();
    assert_eq!(archived.rooms.pending(), 1);
    ui.show(&d, &archived, None);
    assert_eq!(ui.fields.name, "Lager");
    ui.target = Some(0);
    let linked = preserved(&d, &ui.update(&d, &archived, false).unwrap());
    assert_eq!(linked.rooms.pending(), 0);
    assert_eq!(places(&d, &linked)[0].stamp.info.name, "Lager");
    assert_eq!(linked.rooms.records[0].info.name, "Atelier");
    ui.show(&d, &linked, Some(Choice::Prior(0)));
    ui.target = Some(0);
    assert!(ui.update(&d, &linked, false).is_err());
    let divided = changed(&d, &linked, &split);
    ui.show(&split, &divided, Some(Choice::Prior(0)));
    ui.target = Some(1);
    let restored = ui.update(&split, &divided, false).unwrap();
    assert_eq!(places(&split, &restored)[1].stamp.key, original);
}

#[test]
fn invalid_duplicate_and_stale_edits_are_rejected() {
    let mut d = rect(6.);
    d.items.push(wall(5, 3., 0., 3., 4.));
    let b = name_room(&d, &Book::default(), 0, "A.01", "Atelier");
    let mut ui = RoomUI::default();
    ui.show(&d, &b, Some(Choice::Current(1)));
    ui.fields.number = "a.01".into();
    assert!(ui.update(&d, &b, false).is_err());
    ui.fields.number = "A.02".into();
    ui.fields.target = f64::NAN;
    assert!(ui.update(&d, &b, false).is_err());
    ui.fields.target = 12.;
    assert!(ui.update(&d, &Book::default(), false).is_err());
    ui.select(Choice::Current(0), &b);
    assert_eq!(ui.selected, Some(Choice::Current(1)));
    let mut bad = ui.update(&d, &b, false).unwrap();
    bad.rooms.records[1].slot = "room/0/999/1".into();
    assert!(detail::decode(detail::encode(&d, &bad).as_bytes()).is_err());
}

#[test]
fn lists_ifc_and_sheet_use_same_net_room_with_stair() {
    let mut doc = beispiel::haus();
    let mut h = House::new(&doc).unwrap();
    h.add(&doc, true).unwrap();
    h.stairs.push(Stair::sample());
    h.check(&doc).unwrap();
    let b = Book {
        house: Some(h),
        ..Book::default()
    };
    let rooms = places(&doc, &b);
    let n = rooms
        .iter()
        .position(|r| r.ix == 1 && platte::flaeche(&r.room.punkte) - r.room.flaeche > 3.)
        .unwrap();
    let v = rooms[n].room.flaeche;
    let mut b = preserved(&doc, &name_room(&doc, &b, n, "O.12", "Galerie"));
    let record = &b.rooms.records[0];
    assert!(matches("galerie parkett arbeit", &record.info, 1));
    assert!(!matches("galerie linoleum", &record.info, 1));
    let lists = mengen::tables(&doc, &b, &b.meta);
    let row = &lists[0].rows[n];
    assert_eq!(row.len(), lists[0].columns.len());
    assert_eq!(row[1], "O.12");
    assert_eq!(row[5], "3,4944");
    assert_eq!(row[6], format!("{v:.4}").replace('.', ","));
    assert_eq!(
        &row[8..],
        ["Galerie", "Arbeit", "22,2500", "-0,085", "Parkett"]
    );
    assert!(mengen::csv(&lists[0], &b.meta).contains("Galerie"));
    let doc_ifc = ifc::write(&doc, &b, &b.meta).unwrap();
    let dim = format!("{v:.10}");
    for text in [
        "'O.12'",
        "'Galerie'",
        "'Arbeit'",
        "'Parkett'",
        "IFCAREAMEASURE(22.25)",
        "IFCLENGTHMEASURE(-0.085)",
    ] {
        assert!(doc_ifc.contains(text), "{text}");
    }
    assert!(doc_ifc.contains(&format!(
        "'NetFloorArea',$,IFCAREAMEASURE({})",
        dim.trim_end_matches('0')
    )));
    let pages = String::from_utf8(planblatt::pdf_all(&doc, &b, &b.meta).unwrap()).unwrap();
    assert!(pages.contains("O.12") && pages.contains("Galerie"));
    assert!(pages.contains(&format!("{v:.2}").replace('.', ",")));
    b.house.as_mut().unwrap().switch(&mut doc, 1);
    assert_eq!(lists, mengen::tables(&doc, &b, &b.meta));
    let (lower, after) = geschossende::prepare(&doc, &b).unwrap();
    assert_eq!(after.rooms.pending(), 1);
    assert!(places(&lower, &after).iter().all(|r| !r.stamp.custom));
    assert_eq!(after.rooms.records[0].info.name, "Galerie");
}

#[test]
fn example_has_names_on_both_floors() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    p.sample_rooms();
    let rows = places(&p.doc, &p.book);
    assert!(rows.len() >= 8);
    assert!(rows
        .iter()
        .all(|r| r.stamp.custom && !r.stamp.info.name.is_empty()));
    assert!(rows
        .iter()
        .any(|r| r.ix == 0 && r.stamp.info.name == "Arbeitszimmer"));
    assert!(rows
        .iter()
        .any(|r| r.ix == 1 && r.stamp.info.name == "Galerie"));
    p.book.rooms.validate(&p.doc, &p.book).unwrap();
}

#[test]
fn modal_applies_one_undoable_change_at_both_desktop_sizes() {
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.replace(rect(6.), "Raumbuch");
        p.open_rooms();
        p.rooms.fields.name = "Atelier".into();
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut t = 0.;
        let mut run = |events: Vec<Event>| {
            t += 1. / 30.;
            c.run(
                RawInput {
                    screen_rect: Some(screen),
                    time: Some(t),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| p.rooms_ui(ctx),
            )
        };
        for _ in 0..5 {
            run(vec![]);
        }
        let out = run(vec![]);
        let center = out
            .shapes
            .iter()
            .rev()
            .find_map(|s| {
                let Shape::Text(text) = &s.shape else {
                    return None;
                };
                let r = Rect::from_min_size(text.pos, text.galley.size());
                (text.galley.text() == "Übernehmen"
                    && screen.contains_rect(r)
                    && s.clip_rect.expand(1.).contains_rect(r))
                .then_some(r.center())
            })
            .expect("Übernehmen sichtbar");
        run(vec![Event::PointerMoved(center)]);
        for pressed in [true, false] {
            run(vec![Event::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        run(vec![]);
        assert_eq!(places(&p.doc, &p.book)[0].stamp.info.name, "Atelier");
        assert!(!p.rooms.pending());
        *p.rooms = RoomUI::default();
        p.history(false);
        assert!(p.book.rooms.is_empty());
        p.history(true);
        assert_eq!(p.book.rooms.records[0].info.name, "Atelier");
    }
}
