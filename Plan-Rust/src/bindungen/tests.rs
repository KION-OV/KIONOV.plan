use super::*;
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < EPS, "{a} statt {b}")
}
fn house() -> Plan {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_constraints();
    p
}
fn finish(p: &mut Plan) -> Result<(), String> {
    let s = std::mem::take(&mut p.constraints);
    p.finish_constraint(&s)
}
fn fixed(a: u32, b: u32, mm: f64) -> Draft {
    Draft {
        mode: Mode::Fixed,
        a: Pick {
            id: a,
            feature: Feature::Axis,
        },
        b: Pick {
            id: b,
            feature: Feature::Axis,
        },
        mm,
        ..Default::default()
    }
}
fn rows() -> Doc {
    Doc {
        items: (1..=3)
            .map(|id| {
                let y = f64::from(id) * 3.;
                Item {
                    id,
                    a: Pt::new(0., y),
                    b: Pt::new(6., y),
                    ..Default::default()
                }
            })
            .collect(),
    }
}
fn length(d: &Doc, id: u32) -> f64 {
    let i = find(d, id).unwrap();
    i.a.dist(i.b)
}
#[test]
fn flur_1500_auf_1600_mit_tueren_und_nachbarwaenden_ein_schritt() {
    let mut p = house();
    let old = p.doc.clone();
    let before = p.book.clone();
    let v = p.constraints.draft.prepare(&old, &before).unwrap();
    assert_eq!(p.doc, old);
    assert_eq!(p.book, before);
    assert_eq!(v.changed, [8, 11, 12, 16, 17, 37]);
    finish(&mut p).unwrap();
    assert_eq!(p.doc, v.d);
    for id in [8, 16, 17] {
        let new = find(&p.doc, id).unwrap();
        let was = find(&old, id).unwrap();
        near(new.a.y - was.a.y, 0.1);
        near(new.b.y - was.b.y, 0.1);
        near(new.a.x, was.a.x);
        near(new.b.x, was.b.x);
        assert_eq!(new.host, was.host);
    }
    for id in [11, 12] {
        let i = find(&p.doc, id).unwrap();
        near(i.a.y, 4.85);
        near(i.b.y, 8.);
    }
    near(length(&p.doc, v.dim), 1.6);
    let raw = crate::detail::encode(&p.doc, &p.book);
    let (d, b) = crate::detail::decode(raw.as_bytes()).unwrap();
    validate(&d, &b).unwrap();
    assert_eq!(b.constraints, p.book.constraints);
    p.history(false);
    assert_eq!(p.doc, old);
    assert_eq!(p.book, before);
    p.history(true);
    assert_eq!(p.doc, v.d);
    validate(&p.doc, &p.book).unwrap();
}
#[test]
fn widerspruch_nennt_beide_bindungen_und_aendert_nichts() {
    let mut p = house();
    finish(&mut p).unwrap();
    let old = p.doc.clone();
    let base = p.book.clone();
    // Eine zweite Achse fordert eine andere Position derselben Wand.
    p.open_constraints();
    p.constraints.draft = fixed(1, 8, 4700.);
    let err = finish(&mut p).unwrap_err();
    assert!(err.contains("B01") && err.contains("B02"), "{err}");
    assert_eq!(p.doc, old);
    assert_eq!(p.book, base);
    assert!(!p.execute(&[Op::Move {
        id: 8,
        dx: 0.,
        dy: 0.2
    }]));
    assert!(!p.execute(&[Op::Delete { id: 7 }]));
    assert!(!p.execute(&[Op::Delete { id: 37 }]));
    assert_eq!(p.doc, old);
    assert_eq!(p.book, base);
}
#[test]
fn mass_beim_speichern_geprueft_nicht_repariert() {
    let mut p = house();
    finish(&mut p).unwrap();
    let mut invalid = p.doc.clone();
    invalid.items.last_mut().unwrap().b.y += 0.1;
    assert!(validate(&invalid, &p.book).is_err());
    let raw = crate::detail::encode(&invalid, &p.book);
    assert!(crate::detail::decode(raw.as_bytes()).is_err());
    let mut b = p.book.clone();
    b.constraints.0[0].a.key = "fremd".into();
    assert!(validate(&p.doc, &b).is_err());
    let mut b = p.book.clone();
    b.constraints.0[0].distance = f64::NAN;
    assert!(validate(&p.doc, &b).is_err());
}
#[test]
fn kantenmass_reagiert_auf_wandstaerke_und_freigabe() {
    let d = rows();
    let mut draft = fixed(1, 2, 0.);
    draft.mode = Mode::Read;
    draft.a.feature = Feature::Plus;
    draft.b.feature = Feature::Minus;
    let v = draft.prepare(&d, &Book::default()).unwrap();
    near(length(&v.d, v.dim), 2.76);
    let mut w = v.d.items[0].clone();
    w.thick = 0.36;
    let mut next = kern::apply(&v.d, &[Op::Set { item: w }]).unwrap();
    check_active(&v.d, &v.b, &mut next).unwrap();
    near(length(&next, v.dim), 2.70);
    let mut remove = Draft::existing(&v.b.constraints.0[0], &next);
    remove.remove = true;
    let removed = remove.prepare(&next, &v.b).unwrap();
    assert!(removed.b.constraints.is_empty());
    assert_eq!(removed.d.items.len(), 3);
}
#[test]
fn laibungen_binden_und_oeffnungsbreite_nur_innerhalb_des_hosts_aendern() {
    let p = house();
    let mut draft = Draft::init(&p.doc, &[16]);
    draft.mode = Mode::Fixed;
    draft.mm = 1000.;
    let v = draft.prepare(&p.doc, &p.book).unwrap();
    near(length(&v.d, 16), 1.);
    near(length(&v.d, v.dim), 1.);
    near(find(&v.d, 16).unwrap().a.x, 2.2);
    assert_eq!(find(&v.d, 17), find(&p.doc, 17));
    draft.mm = 2500.;
    assert!(draft.prepare(&p.doc, &p.book).is_err());
}
#[test]
fn kettenfolge_vom_bezug_aus_und_rueckkopplung_gesperrt() {
    let d = rows();
    let v = fixed(2, 3, 3000.).prepare(&d, &Book::default()).unwrap();
    let w = fixed(1, 2, 3000.).prepare(&v.d, &v.b).unwrap();
    let mut next = kern::apply(
        &w.d,
        &[Op::Move {
            id: 1,
            dx: 0.,
            dy: 0.5,
        }],
    )
    .unwrap();
    check_active(&w.d, &w.b, &mut next).unwrap();
    for id in 1..=3 {
        near(find(&next, id).unwrap().a.y, f64::from(id) * 3. + 0.5);
    }
    let once = next.clone();
    let mut b = w.b.clone();
    follow(&w.d, &w.b, &mut next, &mut b).unwrap();
    assert_eq!(once, next);
    assert!(fixed(3, 1, 6000.).prepare(&next, &b).is_err());
    let part = Draft::existing(&b.constraints.0[1], &next).next_part(&next, &b);
    assert_eq!(part.a.id, 2);
}
#[test]
fn rechte_winkel_und_parallelitaet_an_schraeger_achse() {
    let mut d = rows();
    d.items[0].b.y += 2.;
    for mode in [Mode::Parallel, Mode::Square] {
        let mut r = fixed(1, 2, 0.);
        r.mode = mode;
        let v = r.prepare(&d, &Book::default()).unwrap();
        near(length(&v.d, 2), 6.);
        near(
            dot(dir(&v.d.items[0]), dir(&v.d.items[1])).abs(),
            if mode == Mode::Parallel { 1. } else { 0. },
        );
        assert_eq!(v.d.items.len(), 3);
        assert_eq!(d.items[1].a, v.d.items[1].a);
        validate(&v.d, &v.b).unwrap();
    }
}
#[test]
fn fortgesetzte_masslinie_bleibt_auch_nach_laengsverschiebung_gemeinsam() {
    let d = rows();
    let mut first = fixed(1, 2, 3000.);
    first.mode = Mode::Read;
    first.offset_mm = 440.;
    let v = first.prepare(&d, &Book::default()).unwrap();
    let mut second = Draft::existing(&v.b.constraints.0[0], &v.d).next_part(&v.d, &v.b);
    second.b = Pick::new(find(&v.d, 3).unwrap());
    let w = second.prepare(&v.d, &v.b).unwrap();
    let mut next = kern::apply(
        &w.d,
        &[Op::Move {
            id: 2,
            dx: 1.75,
            dy: 0.25,
        }],
    )
    .unwrap();
    check_active(&w.d, &w.b, &mut next).unwrap();
    let left = find(&next, v.dim).unwrap();
    let right = find(&next, w.dim).unwrap();
    near(left.b.dist(right.a), 0.);
    near(right.a.x, 3.44);
    near(right.a.y, 6.25);
    let mut b = w.b.clone();
    b.constraints.0[0].after = Some(2);
    assert!(validate(&next, &b).is_err());
}
#[test]
fn oberes_geschoss_bekommt_eigene_masskennung_und_bleibt_gebunden() {
    let mut p = house();
    *p.constraints = ConstraintUI::default();
    p.sample_house();
    let eg = p.doc.clone();
    assert!(p.switch_floor(1));
    p.open_constraints();
    p.constraints.draft = fixed(43, 44, 1600.);
    finish(&mut p).unwrap();
    let dim = p.book.constraints.0[0].dim;
    assert!(dim > 72);
    near(length(&p.doc, dim), 1.6);
    assert!(p.switch_floor(0));
    assert_eq!(p.doc, eg);
    validate(&p.doc, &p.book).unwrap();
}
#[test]
fn eingriff_im_hintergrund_verwirft_die_alte_vorschau() {
    let mut p = house();
    p.doc.items[0].height = 3.1;
    let old = p.doc.clone();
    assert!(finish(&mut p).is_err());
    assert_eq!(p.doc, old);
    assert!(p.book.constraints.is_empty());
}
#[test]
fn bedienung_per_maus_bei_zwei_fenstergroessen() {
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let mut time = 0.;
        let mut run = |p: &mut Plan, events: Vec<Event>| {
            time += 1. / 30.;
            c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    time: Some(time),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| {
                    if p.constraints.open {
                        p.constraints_ui(ctx)
                    }
                },
            )
        };
        let mut click = |p: &mut Plan, label: &str| {
            for _ in 0..3 {
                run(p, vec![]);
            }
            let frame = run(p, vec![]);
            let pos = frame
                .shapes
                .iter()
                .find_map(|cs| {
                    let Shape::Text(t) = &cs.shape else {
                        return None;
                    };
                    let center = t.pos + t.galley.size() * 0.5;
                    (t.galley.text() == label && cs.clip_rect.contains(center)).then_some(center)
                })
                .unwrap_or_else(|| panic!("{label} fehlt bei {size:?}"));
            run(p, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                run(
                    p,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        p.open_constraints();
        click(&mut p, "Flur  1,50 → 1,60 m");
        near(p.constraints.draft.mm, 1600.);
        near(find(&p.doc, 8).unwrap().a.y, 4.75);
        click(&mut p, "Übernehmen");
        assert!(!p.constraints.open);
        near(find(&p.doc, 8).unwrap().a.y, 4.85);
        p.open_constraints();
        click(&mut p, "Verwerfen");
        assert!(!p.constraints.open);
        p.history(false);
        near(find(&p.doc, 8).unwrap().a.y, 4.75);
        assert!(p.book.constraints.is_empty());
    }
}
