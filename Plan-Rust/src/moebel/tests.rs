use super::*;
use eframe::egui::*;

fn sample() -> Result<(Context, Box<Plan>), String> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furniture_case()?;
    Ok((c, p))
}
#[test]
fn moebel_hanghaus() -> Result<(), String> {
    let (_c, mut p) = sample()?;
    let report = p.furnish(None, planung::Use::Auto, false)?;
    println!("{report}");
    let items = p.book.volumes.furniture.clone();
    let spaces = planung::spaces(&p.doc, &p.book);
    for space in &spaces {
        if space.info.name.starts_with("Schlafen") {
            assert!(
                items
                    .iter()
                    .any(|f| f.family == Family::Bed && space.contains(f.centre)),
                "Bett fehlt in {} {:?}",
                space.title(),
                space.room.punkte
            );
        }
        println!(
            "{} {:?}",
            space.title(),
            items
                .iter()
                .filter(|f| space.contains(f.centre))
                .map(|f| f.name())
                .collect::<Vec<_>>()
        );
    }
    assert!(items.len() >= 10, "{}", items.len());
    for f in &items {
        assert_eq!(f.ix(&p.book), Some(p.book.index()));
        assert!(spaces
            .iter()
            .any(|r| r.fits(f, &p.doc, &p.book, &items, true)));
        assert!(f.automatic);
    }
    let ifc = crate::ifc::write(&p.doc, &p.book, &p.book.meta)?;
    assert!(crate::export::svg_book(&p.doc, &p.book).contains("MOEBEL"));
    assert!(crate::export::dxf_book(&p.doc, &p.book).contains("MOEBEL"));
    assert_eq!(ifc.matches("=IFCFURNISHINGELEMENT(").count(), items.len());
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (_, b, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).map_err(|e| e.to_string())?;
    assert_eq!(b.volumes.furniture, items);
    let steps = p.back.len();
    p.furnish_floor(true)?;
    assert_eq!(p.back.len(), steps);
    assert_eq!(items, p.book.volumes.furniture);
    p.history(false);
    assert!(p.book.volumes.furniture.is_empty());
    p.history(true);
    assert_eq!(p.book.volumes.furniture, items);
    Ok(())
}

#[test]
fn moebel_desktop() -> Result<(), String> {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(1024., 620.)] {
        let (c, mut p) = sample()?;
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let mut frame = |events| {
            c.run(
                RawInput {
                    screen_rect: Some(screen),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| p.ui(ctx),
            )
        };
        for _ in 0..4 {
            let _ = frame(vec![]);
        }
        let out = frame(vec![]);
        let find = |s: &str| {
            out.shapes
                .iter()
                .find_map(|shape| {
                    let Shape::Text(t) = &shape.shape else {
                        return None;
                    };
                    let m = t.pos + t.galley.size() * 0.5;
                    (t.galley.text() == s && shape.clip_rect.contains(m) && screen.contains(m))
                        .then_some(m)
                })
                .unwrap_or_else(|| panic!("{s} fehlt bei {size:?}"))
        };
        let pos = find("Automatisch einrichten");
        find("Sofa");
        find("Bauteile");
        find("Einpassen");
        for pressed in [true, false] {
            let _ = frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        let _ = frame(vec![]);
        assert!(p.book.volumes.furniture.len() >= 10, "{size:?}");
    }
    Ok(())
}

#[test]
fn moebel_library_and_parts() {
    for kind in Family::ALL {
        let mut f = Piece::new(*kind, "eg".into());
        f.angle = 0.61;
        f.centre = Pt::new(9., -21.);
        let mesh = f.mesh(-3.);
        assert!(!mesh.is_empty());
        assert_eq!(mesh.len() % 12, 0);
        let mut max = -3.0_f64;
        for face in mesh {
            for (p, z) in face.points {
                let u = f.axis();
                assert!(dot(u, p - f.centre).abs() <= f.size[0] / 2. + 1e-8);
                assert!(dot(normal(u), p - f.centre).abs() <= f.size[1] / 2. + 1e-8);
                max = max.max(z);
            }
        }
        assert!((max + 3. - f.size[2]).abs() < 1e-8);
        assert!(validate(&[f.clone()], None).is_ok());
        assert!(validate(&[f.clone(), f.clone()], None).is_err());
        f.size[0] = f64::NAN;
        assert!(validate(&[f], None).is_err());
    }
    let entries = crate::library::Library::examples();
    assert!(!entries.is_empty());
    for e in &entries {
        assert!(matches_wall(
            e,
            &format!("{} {}", e.wall.id, e.materials[1].name)
        ));
        assert!(!matches_wall(e, "xyz-nulltreffer"));
    }
}
#[test]
fn moebel_einzelraum_manuell_und_sprachauftrag() -> Result<(), String> {
    let (_c, mut p) = sample()?;
    let spaces = planung::spaces(&p.doc, &p.book);
    let r = spaces.iter().find(|r| r.info.name == "Wohnen").unwrap();
    p.furnish(Some(&r.key), planung::Use::Work, false)?;
    let mut pieces = p.book.volumes.furniture.clone();
    assert!(pieces.iter().any(|f| f.family == Family::Desk));
    assert!(pieces.iter().all(|f| r.contains(f.centre)));
    let first = &mut pieces[0];
    first.finish = Finish::Clay;
    first.size[0] -= 0.1;
    first.automatic = false;
    let changed = first.clone();
    p.set_pieces(pieces)?;
    assert!(!p.furniture_command("Bitte die Wohnung nicht möblieren"));
    assert!(p.furniture_command("Arreda il piano!"));
    assert!(p.book.volumes.furniture.contains(&changed));
    let before = p.book.volumes.furniture.clone();
    assert!(p.furniture_command("Bitte richte das Geschoss ein."));
    assert_eq!(p.book.volumes.furniture, before);
    assert_eq!(
        variants(&before).iter().map(|v| v.3).sum::<usize>(),
        before.len()
    );
    let mut invalid = before.clone();
    invalid[0].level = "unbekannt".into();
    assert!(p.set_pieces(invalid).is_err());
    assert_eq!(p.book.volumes.furniture, before);
    assert!(p.switch_floor(2));
    assert!(!crate::export::svg_book(&p.doc, &p.book).contains("MOEBEL"));
    assert!(p.switch_floor(1));
    assert!(crate::export::svg_book(&p.doc, &p.book).contains("MOEBEL"));
    Ok(())
}

#[test]
fn moebel_handzeichnung() -> Result<(), String> {
    let (c, mut p) = sample()?;
    fn draw(c: &Context, p: &mut Plan, events: Vec<Event>) -> FullOutput {
        c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                focused: true,
                events,
                ..Default::default()
            },
            |ctx| p.ui(ctx),
        )
    }
    let find = |p: &mut Plan, text: &str| {
        let _ = draw(&c, p, vec![]);
        draw(&c, p, vec![])
            .shapes
            .into_iter()
            .find_map(|s| {
                let Shape::Text(t) = s.shape else { return None };
                let m = t.pos + t.galley.size() * 0.5;
                (t.galley.text() == text && s.clip_rect.contains(m)).then_some(m)
            })
            .unwrap_or_else(|| panic!("{text} nicht sichtbar"))
    };
    let mouse = |p: &mut Plan, pos, pressed| {
        let _ = draw(
            &c,
            p,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    };
    let click = |p: &mut Plan, text: &str| {
        let pos = find(p, text);
        mouse(p, pos, true);
        mouse(p, pos, false);
        pos
    };
    let _ = draw(&c, &mut p, vec![]);
    click(&mut p, "Sessel");
    let start = click(&mut p, "Wohnen");
    assert_eq!(p.book.volumes.furniture.len(), 1);
    let placed = p.book.volumes.furniture[0].clone();
    assert_eq!(placed.family, Family::Chair);
    click(&mut p, "90° drehen");
    let rotated = p.book.volumes.furniture[0].clone();
    assert_ne!(rotated.angle, placed.angle);
    // Nach dem Wechsel zur Eigenschaftsleiste den tatsächlichen Auswahlrahmen greifen.
    let selection = draw(&c, &mut p, vec![]);
    let centre = selection
        .shapes
        .iter()
        .rev()
        .find_map(|s| {
            let Shape::Path(path) = &s.shape else {
                return None;
            };
            let rect = Rect::from_points(&path.points);
            (path.closed
                && path.points.len() == 4
                && path.stroke.width == 2.
                && rect.width() > 30.
                && rect.width() < 80.
                && rect.height() > 30.
                && rect.height() < 80.)
                .then_some(rect.center())
        })
        .expect("Auswahlrahmen des Sessels");
    assert!(start.distance(centre) < 2.);
    // UX-06: Ohne die Auftragszeile ist die Zeichenfläche 50 px höher und
    // der eingepasste Maßstab größer. Die Wege bleiben im Plan gleich lang
    // (rund 0,43 m und 0,21 m), `k` rechnet sie auf den Maßstab um.
    let k = p.scale / 43.78;
    mouse(&mut p, centre, true);
    // Der gesperrte Weg führt mit Abstand über die Raumkante.
    let blocked = centre + vec2(21., 10.) * k * 1.25;
    let _ = draw(&c, &mut p, vec![Event::PointerMoved(blocked)]);
    mouse(&mut p, blocked, false);
    assert_eq!(p.book.volumes.furniture[0], rotated);
    let next = draw(&c, &mut p, vec![]);
    let reason = next
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text().contains(&format!("{} · ", rotated.name())) => Some(t.galley.text()),
            _ => None,
        })
        .unwrap();
    println!("{reason}");
    mouse(&mut p, centre, true);
    let moved = centre - vec2(21., 0.) * k;
    let _ = draw(&c, &mut p, vec![Event::PointerMoved(moved)]);
    mouse(&mut p, moved, false);
    let edited = &p.book.volumes.furniture[0];
    assert_eq!(edited.id, placed.id);
    assert!(
        edited.centre.dist(placed.centre) > 0.1,
        "Start {centre:?} · Ende {moved:?} · {edited:?}"
    );
    click(&mut p, "Entfernen");
    assert!(p.book.volumes.furniture.is_empty());
    click(&mut p, "Zurück");
    assert_eq!(p.book.volumes.furniture.len(), 1);
    Ok(())
}

#[test]
fn moebel_material_im_raum_oder_geschoss() -> Result<(), String> {
    let (_, mut p) = sample()?;
    p.furniture_demo()?;
    let mut items = p.book.volumes.furniture.clone();
    let source = items
        .iter_mut()
        .find(|f| f.family == Family::Night)
        .unwrap();
    source.finish = Finish::Oak;
    let source = source.clone();
    items
        .iter_mut()
        .filter(|i| i.family == Family::Night && i.id != source.id)
        .for_each(|i| i.automatic = false);
    p.set_pieces(items.clone())?;
    let rooms = planung::spaces(&p.doc, &p.book);
    let room = rooms.iter().find(|s| s.contains(source.centre)).unwrap();
    for (scope, count) in [(Some(room), 1), (None, 3)] {
        p.copy_finish(&source, scope)?;
        let mut changed = 0;
        for (f, old) in p.book.volumes.furniture.iter().zip(&items) {
            if f != old {
                changed += 1;
                assert!(scope.is_none_or(|s| s.contains(f.centre)));
                assert_eq!(f.family, Family::Night);
                assert_eq!(
                    *f,
                    Piece {
                        finish: Finish::Oak,
                        ..old.clone()
                    }
                );
            }
        }
        assert_eq!(changed, count);
        p.history(false);
        assert_eq!(p.book.volumes.furniture, items);
    }
    Ok(())
}
#[test]
fn hanghaus_kuechenwand_40_cm() -> Result<(), String> {
    let (_, mut p) = sample()?;
    p.furnish(None, planung::Use::Auto, false)?;
    let original = p.book.volumes.furniture.clone();
    let kitchen = original
        .iter()
        .find(|f| f.family == Family::Kitchen)
        .unwrap();
    let n = normal(kitchen.axis());
    let old = p.doc.clone();
    let wall = old
        .items
        .iter()
        .find(|w| {
            w.kind == Kind::Wall
                && dot(w.b - w.a, n).abs() < 1e-6
                && (dot(kitchen.centre - w.a, n) - (kitchen.size[1] + w.thick) * 0.5 - 0.02).abs()
                    < 0.001
                && dot(w.a - kitchen.centre, kitchen.axis())
                    * dot(w.b - kitchen.centre, kitchen.axis())
                    < 0.
        })
        .expect("Rückwand der Küche");
    for distance in [-0.40, 0.40] {
        let delta = n * distance;
        let moved = crate::anschluss::apply(
            &old,
            &[crate::kern::Op::Move {
                id: wall.id,
                dx: delta.x,
                dy: delta.y,
            }],
            true,
        )?;
        let change = follow(&old, &p.book, &moved, &p.book, p.book.index());
        println!("Wand {} · {distance} · {}", wall.id, change.describe());
        p.commit_drawing(moved)?;
        let new = p
            .book
            .volumes
            .furniture
            .iter()
            .find(|f| f.id == kitchen.id)
            .unwrap();
        assert!(new.centre.dist(kitchen.centre + delta) < 1e-6);
        if distance > 0. {
            let (a, b) = change.moves.iter().find(|(f, _)| f.family == Family::Fridge)
                .expect("Der Kühlschrank braucht einen neuen Stellplatz.");
            assert!((a.centre.dist(b.centre) - 0.34).abs() < 1e-6);
            assert!(change.blocked.iter().any(|(f, _)| f.family == Family::Shower));
        }
        assert_eq!(new.shop, kitchen.shop);
        let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
        crate::modellkern::save(&path, &p.doc, &p.book, None)?;
        let loaded = crate::modellkern::load(&path);
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
        let (doc, book, _) = loaded?;
        assert_eq!(doc, p.doc);
        assert_eq!(book.volumes.furniture, p.book.volumes.furniture);
        p.history(false);
        assert_eq!(p.doc, old);
        assert_eq!(p.book.volumes.furniture, original);
    }
    // Bei freiem Stellplatz muss auch der Versatz nach innen exakt gelingen.
    p.set_pieces(vec![kitchen.clone()])?;
    let delta = n * 0.40;
    let moved = crate::anschluss::apply(
        &old,
        &[crate::kern::Op::Move {
            id: wall.id,
            dx: delta.x,
            dy: delta.y,
        }],
        true,
    )?;
    p.commit_drawing(moved)?;
    assert!(
        p.book.volumes.furniture[0]
            .centre
            .dist(kitchen.centre + delta)
            < 1e-6
    );
    p.history(false);
    let mut fixed = kitchen.clone();
    fixed.automatic = false;
    p.set_pieces(vec![fixed.clone()])?;
    let moved = crate::anschluss::apply(
        &old,
        &[crate::kern::Op::Move {
            id: wall.id,
            dx: -delta.x,
            dy: -delta.y,
        }],
        true,
    )?;
    p.commit_drawing(moved)?;
    assert_eq!(p.book.volumes.furniture, vec![fixed]);
    Ok(())
}
#[test]
fn moebel_wand_verschieben_und_fixieren() -> Result<(), String> {
    let (_, mut p) = sample()?;
    p.furniture_demo()?;
    let old = p.doc.clone();
    let next = crate::kern::apply(
        &old,
        &[crate::kern::Op::Move {
            id: 9,
            dx: -0.08,
            dy: 0.,
        }],
    )?;
    let original = p.book.volumes.furniture.clone();
    let v = follow(&old, &p.book, &next, &p.book, p.book.index());
    println!("W9 verschieben · {}", v.describe());
    assert!(!v.moves.is_empty());
    let id = v.moves[0].0.id.clone();
    let mut items = original.clone();
    items.iter_mut().find(|f| f.id == id).unwrap().automatic = false;
    p.set_pieces(items.clone())?;
    let blocked = follow(&old, &p.book, &next, &p.book, p.book.index());
    assert!(blocked.blocked.iter().any(|(f, _)| f.id == id));
    p.commit_drawing(next)?;
    assert_eq!(
        p.book.volumes.furniture.iter().find(|f| f.id == id),
        items.iter().find(|f| f.id == id)
    );
    p.history(false);
    assert_eq!(p.doc, old);
    assert_eq!(p.book.volumes.furniture, items);
    Ok(())
}
#[test]
fn moebel_wand_versatz() -> Result<(), String> {
    let (_, mut p) = sample()?;
    p.furniture_demo()?;
    let original = p.book.volumes.furniture.clone();
    let old = p.doc.clone();
    let mut resolved = 0;
    for wall in old.items.iter().filter(|w| w.kind == Kind::Wall) {
        let mut item = wall.clone();
        item.thick = if wall.thick < 0.24 { 0.28 } else { 0.52 };
        let next = crate::kern::apply(&old, &[crate::kern::Op::Set { item }])?;
        let start = std::time::Instant::now();
        let change = follow(&old, &p.book, &next, &p.book, p.book.index());
        println!(
            "W{} {:.3} · {:?} · {} {}",
            wall.id,
            wall.thick,
            start.elapsed(),
            change.summary(false),
            change.describe()
        );
        if !change.blocked.is_empty() || change.moves.is_empty() {
            continue;
        }
        let prev = p.back.len();
        p.commit_drawing(next)?;
        assert_eq!(prev + 1, p.back.len());
        let after = p.book.volumes.furniture.clone();
        assert_ne!(after, original);
        for (f, before) in after.iter().zip(&original) {
            let mut clone = f.clone();
            clone.centre = before.centre;
            assert_eq!(clone, *before);
        }
        assert!(planung::conflicts(&p.doc, &p.book, &planung::spaces(&p.doc, &p.book)).is_empty());
        p.history(false);
        assert_eq!(p.doc, old);
        assert_eq!(p.book.volumes.furniture, original);
        p.history(true);
        assert_eq!(p.book.volumes.furniture, after);
        p.history(false);
        resolved += 1;
    }
    assert!(resolved > 0);
    Ok(())
}
#[test]
fn moebel_neue_wand_und_tuerbereich() -> Result<(), String> {
    let (_, mut p) = sample()?;
    p.furniture_demo()?;
    let spaces = planung::spaces(&p.doc, &p.book);
    assert!(planung::conflicts(&p.doc, &p.book, &spaces).is_empty());
    let mut d = p.doc.clone();
    let f = &p.book.volumes.furniture[0];
    let wall = d.items.iter_mut().find(|i| i.kind == Kind::Wall).unwrap();
    wall.a = f.centre;
    wall.b = f.centre + Pt::new(1., 0.);
    assert!(planung::conflicts(&d, &p.book, &spaces).contains(&f));
    let door = p
        .doc
        .items
        .iter()
        .find(|i| {
            if i.kind != Kind::Door {
                return false;
            }
            let u = normal(i.b - i.a) * (0.55 / i.a.dist(i.b));
            [u, u * (-1.)]
                .iter()
                .all(|v| spaces.iter().any(|r| r.contains((i.a + i.b) * 0.5 + *v)))
        })
        .unwrap();
    let mut blocked = f.clone();
    blocked.family = Family::Night;
    blocked.size = Family::Night.data().1;
    let u = normal(door.b - door.a) * (0.55 / door.a.dist(door.b));
    for v in [u, u * (-1.)] {
        blocked.centre = (door.a + door.b) * 0.5 + v;
        assert!(spaces.iter().any(|s| s.contains(blocked.centre)));
        assert!(!spaces
            .iter()
            .any(|s| s.fits(&blocked, &p.doc, &p.book, &[], false)));
    }
    Ok(())
}

#[test]
fn moebel_varianten_h1() -> Result<(), String> {
    let (_, mut p) = sample()?;
    p.furniture_demo()?;
    let mut before = p.book.volumes.furniture.clone();
    before[0].automatic = false;
    p.set_pieces(before.clone())?;
    let rev = p.revision.epoch();
    let t = std::time::Instant::now();
    let mut v = planung::varianten::compare(&p.doc, p.book.clone(), rev, None, 60, &false.into())?;
    println!("{} Kandidaten in {:?}", v.trials, t.elapsed());
    for x in &v.choices {
        println!(
            "{} geändert, {} Türen, {:.2} m², {:.2} m, offen {:?}",
            x.changes,
            x.paths.doors,
            x.paths.area(),
            x.paths.length,
            x.paths.blocked.iter().map(|(_, n)| n).collect::<Vec<_>>()
        );
    }
    assert!(v.choices.len() >= 2);
    assert!(v.trials > 3);
    assert!(v.choices[0].paths.doors >= 10);
    for i in 1..v.choices.len() {
        v.select(i);
        assert_eq!(v.preview.volumes.furniture[0], before[0]);
        for (f, g) in v.preview.volumes.furniture.iter().zip(&before) {
            assert_eq!(f.id, g.id);
            if v.choices[i].resized == 0 {
                assert_eq!(f.size, g.size);
            }
            assert_eq!(f.finish, g.finish);
        }
        let rooms = planung::spaces(&p.doc, &v.preview);
        assert!(planung::conflicts(&p.doc, &v.preview, &rooms).is_empty());
        assert_eq!(p.book.volumes.furniture, before);
    }
    let previous = p.back.len();
    println!("{}", v.optimise(&mut p, LayoutRequest::default())?);
    assert_eq!(p.back.len(), previous + 1);
    assert_ne!(p.book.volumes.furniture, before);
    p.history(false);
    assert_eq!(p.book.volumes.furniture, before);
    assert!(v.apply(&mut p, 1, false).is_err());
    Ok(())
}

#[test]
fn moebel_varianten_im_fenster() -> Result<(), String> {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 620.),
    ] {
        let (c, mut p) = sample()?;
        p.furniture_demo()?;
        let initial = p.book.volumes.furniture.clone();
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let frame = |p: &mut Plan, events| {
            c.run(
                RawInput {
                    screen_rect: Some(screen),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| p.ui(ctx),
            )
        };
        let click = |p: &mut Plan, label: &str| {
            let now = std::time::Instant::now();
            let pos = loop {
                let out = frame(p, vec![]);
                if let Some(pos) = out.shapes.iter().find_map(|s| {
                    let Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    let m = t.pos + t.galley.size() * 0.5;
                    (t.galley.text() == label && s.clip_rect.contains(m) && screen.contains(m))
                        .then_some(m)
                }) {
                    break pos;
                }
                assert!(now.elapsed().as_secs() < 10, "{label} fehlt bei {size:?}");
                std::thread::sleep(std::time::Duration::from_millis(12));
            };
            for pressed in [true, false] {
                let _ = frame(
                    p,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        for _ in 0..4 {
            let _ = frame(&mut p, vec![]);
        }
        click(&mut p, "Varianten");
        click(&mut p, "Variante 1");
        assert_eq!(p.book.volumes.furniture, initial);
        click(&mut p, "Übernehmen");
        assert_ne!(p.book.volumes.furniture, initial);
        click(&mut p, "Zurück");
        assert_eq!(p.book.volumes.furniture, initial);
        click(&mut p, "Möbel mitführen");
        assert!(p.furnishing.freeze);
        let mut item = p.doc.items.iter().find(|i| i.id == 9).unwrap().clone();
        item.thick = 0.28;
        p.commit_drawing(crate::kern::apply(
            &p.doc,
            &[crate::kern::Op::Set { item }],
        )?)?;
        assert_eq!(p.book.volumes.furniture, initial);
        click(&mut p, "Stellplätze prüfen");
        click(&mut p, "Abbrechen");
        assert_eq!(p.book.volumes.furniture, initial);
        click(&mut p, "Stellplätze prüfen");
        click(&mut p, "Umstellen");
        assert_ne!(p.book.volumes.furniture, initial);
        assert!(planung::conflicts(&p.doc, &p.book, &planung::spaces(&p.doc, &p.book)).is_empty());
        click(&mut p, "Zurück");
        assert_eq!(p.book.volumes.furniture, initial);
        click(&mut p, "Zurück");
        click(&mut p, "Bauteile");
        click(&mut p, "Baustoffe");
        click(&mut p, "Variante anlegen");
        click(&mut p, "Verwerfen");
        click(&mut p, "‹ Bauteile");
        click(&mut p, "Ziegel 25");
        assert!(p.types.open);
        click(&mut p, "Abbrechen");
        assert!(!p.types.open);
        assert_eq!(p.book.volumes.furniture, initial);
    }
    Ok(())
}

#[test]
fn moebel_kompakt_und_konflikt() -> Result<(), String> {
    let (_, mut p) = sample()?;
    p.furniture_demo()?;
    let initial = p.book.volumes.furniture.clone();
    let v = planung::varianten::compare(
        &p.doc,
        p.book.clone(),
        p.revision.epoch(),
        None,
        60,
        &false.into(),
    )?;
    for (i, x) in v.choices.iter().enumerate() {
        println!(
            "H1 {i}: {} Versuche, {} Änderungen, {} neue Maße, {:.2} m², {:.2} m, offen {:?}",
            v.trials,
            x.changes,
            x.resized,
            x.paths.area(),
            x.paths.length,
            x.paths.blocked.iter().map(|(_, n)| n).collect::<Vec<_>>()
        );
    }
    let i = v
        .choices
        .iter()
        .position(|x| x.resized > 0)
        .expect("Kompakte Alternative für H1");
    assert!(v.choices[i].paths.blocked.is_empty());
    assert_eq!(v.choices[i].resized, 5);
    assert_eq!(initial.len(), 19);
    v.apply(&mut p, i, false)?;
    assert_ne!(p.book.volumes.furniture, initial);
    p.history(false);
    assert_eq!(p.book.volumes.furniture, initial);
    let v = planung::varianten::compare(
        &p.doc,
        p.book.clone(),
        p.revision.epoch(),
        None,
        60,
        &false.into(),
    )?;
    v.optimise(&mut p, LayoutRequest::default())?;
    let mut updated = p.book.volumes.furniture.clone();
    for (a, b) in updated.iter().zip(&initial) {
        assert_eq!(a.size, b.size);
    }
    let moved = updated
        .iter_mut()
        .zip(&initial)
        .find(|(a, b)| a.centre != b.centre)
        .unwrap()
        .0;
    moved.automatic = false;
    p.set_pieces(updated.clone())?;
    assert!(p.undo_layout(false).is_err());
    assert_eq!(p.book.volumes.furniture, updated);
    Ok(())
}
