use super::*;

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 · synthetischer kombinierter Tür- und Leitungsauftrag"]
fn lintel_crossing_live_speech() -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.lintel_case(&c)?;
    p.live.input.clear();
    let audio = zeigen::test_speech_sample(
        "Mach die Tür zehn Zentimeter breiter und verlege die Leitung neben den Sturz.",
    );
    let (at, line, _) = liveaudio::synthetic_turn(audio, false, None)?;
    p.live.points.inbox.push_back((at, line.into(), vec![]));
    p.handle_pointer_speech(&c);
    p.tick_talk(&c)?;
    assert!(p.live.talk.route.is_some());
    wait(&c, &mut p)?;
    let t = &p.live.talk;
    assert_eq!(t.routes.len(), 1);
    assert_eq!(t.undo.len(), 2);
    assert!(t
        .undo
        .last()
        .unwrap()
        .finding(false)
        .content()
        .contains("Mittige Türöffnung 1000"));
    let q = &p.book.network.requests()[0];
    assert!(q.wall_request(&p.doc, &p.book).is_some());
    println!("{}", t.readback().unwrap());
    Ok(())
}

#[test]
fn lintel_crossing_conflict_between_search_and_apply() -> R<()> {
    let (c, mut p) = sample()?;
    let t = p.live.target.as_ref().unwrap();
    let wall = t.base.wall;
    let id = p
        .live
        .talk
        .undo
        .last()
        .unwrap()
        .report
        .as_ref()
        .unwrap()
        .header_hits
        .hits[0]
        .link;
    assert!(Diversion::beside_lintel(wall, 99999, p.doc.clone(), p.book.clone(), false).is_err());
    let pending = Diversion::beside_lintel(wall, id, p.doc.clone(), p.book.clone(), false)?;
    p.live.talk.submit("Mach die Tür 120 cm breit".into());
    p.tick_talk(&c)?;
    let orig = p.book.network.clone();
    assert!(pending.apply(&mut p, wall).is_err());
    assert_eq!(orig, p.book.network);
    assert!(p.book.network.requests().is_empty());
    Ok(())
}

fn sample() -> R<(Context, Box<Plan>)> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.lintel_case(&c)?;
    let report = p.live.talk.undo.last().unwrap().report.as_ref().unwrap();
    assert_eq!(report.header_hits.count, 0);
    assert_eq!(report.header_hits.checked, 1);
    assert_eq!(p.live.talk.undo.len(), 1);
    let line = std::mem::take(&mut p.live.input);
    p.live.talk.submit(line);
    p.tick_talk(&c)?;
    let report = p.live.talk.undo.last().unwrap().report.as_ref().unwrap();
    assert_eq!(report.header_hits.count, 1);
    Ok((c, p))
}

fn wait(c: &Context, p: &mut Plan) -> R<()> {
    let now = Instant::now();
    while p.live.talk.route.is_some() {
        p.tick_talk(c)?;
        assert!(now.elapsed().as_secs() < 30);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Ok(())
}

#[test]
fn lintel_crossing_h1() -> R<()> {
    for it in [false, true] {
        let (c, mut p) = sample()?;
        p.live.talk.italian = it;
        let wall = p.live.target.as_ref().unwrap().base.wall;
        let before = p.doc.clone();
        let original = p.book.network.clone();
        p.live
            .talk
            .submit(if it { BESIDE_IT } else { BESIDE_DE }.into());
        p.tick_talk(&c)?;
        assert!(p.live.talk.route.is_some());
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.));
        p.place(Pt::new(2., 2.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        wait(&c, &mut p)?;
        let (_, report) = p.live.talk.inspection.as_ref().unwrap();
        assert_eq!((report.network.count, report.header_hits.count), (0, 0));
        assert_eq!(p.book.plan(&p.doc, wall), &before);
        let q = &p.book.network.requests()[0];
        let r = q.wall_request(&p.doc, &p.book).unwrap();
        assert_eq!(r.wall, wall);
        assert_eq!(r.floor, 1);
        assert_eq!(r.size, [260., 240.]);
        assert!((r.z - 2.2).abs() < 1e-8);
        let d = p.live.talk.routes.last().unwrap();
        println!(
            "{} → {} m · {} · {}",
            d.before,
            d.after,
            r.station,
            p.live.talk.readback().unwrap()
        );
        assert!((d.before - 1.4).abs() < 0.00001 && (d.after - 1.75).abs() < 0.00001);
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "kionov-lintel-{}-{nonce}.kplan",
            std::process::id()
        ));
        assert!(!path.exists());
        crate::modellkern::save(&path, &p.doc, &p.book, None)?;
        let (doc, book, _) = crate::modellkern::load(&path)?;
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
        assert_eq!(book.network.requests().len(), 1);
        assert!(book.network.requests()[0]
            .wall_request(&doc, &book)
            .is_some());
        p.live.talk.submit(
            if it {
                "Annulla deviazione"
            } else {
                "Umleitung zurück"
            }
            .into(),
        );
        p.tick_talk(&c)?;
        assert!(p.book.network.requests().is_empty());
        assert_eq!(
            p.live.talk.inspection.as_ref().unwrap().1.header_hits.count,
            1
        );
        assert_eq!(p.book.plan(&p.doc, wall), &before);
        assert_eq!(p.book.network.requests(), original.requests());
        p.undo_wall_step(wall)?;
        let old = p
            .book
            .plan(&p.doc, wall)
            .items
            .iter()
            .find(|i| i.host == wall && i.kind == Kind::Door)
            .unwrap();
        assert!((old.a.dist(old.b) - 0.9).abs() < 1e-8);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    Ok(())
}

#[test]
fn lintel_crossing_compound_resume_and_stale_request() -> R<()> {
    for it in [true, false] {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.lintel_case(&c)?;
        p.live.input.clear();
        p.live.talk.italian = it;
        p.live.talk.submit(
            if it {
                "Allarga la porta di dieci centimetri e sposta la linea accanto all’architrave"
            } else {
                "Mach die Tür zehn Zentimeter breiter und verlege die Leitung neben den Sturz"
            }
            .into(),
        );
        p.tick_talk(&c)?;
        assert!(p.live.talk.route.is_some());
        p.live.talk.hold();
        assert!(p.live.talk.queue.front().unwrap().text.ends_with("#3"));
        p.live.talk.resume();
        p.tick_talk(&c)?;
        wait(&c, &mut p)?;
        let ticket = p.book.network.requests()[0].clone();
        assert_eq!(p.live.talk.undo.len(), 2);
        assert!(ticket.wall_request(&p.doc, &p.book).is_some());
        let get_width = |p: &Plan| {
            p.doc
                .items
                .iter()
                .find(|i| i.host == 9 && i.kind == Kind::Door)
                .map(|d| d.a.dist(d.b))
                .unwrap()
        };
        assert!((get_width(&p) - 1.).abs() < 1e-8);
        // Die Trasse selbst bleibt frei. Die Reserve überschneidet jetzt den Sturz.
        p.live.talk.submit("Mach die Tür 120 cm breit".into());
        p.tick_talk(&c)?;
        assert!((get_width(&p) - 1.2).abs() < 1e-8);
        assert_eq!(
            p.live
                .talk
                .undo
                .last()
                .unwrap()
                .report
                .as_ref()
                .unwrap()
                .header_hits
                .count,
            0
        );
        assert!(ticket.wall_request(&p.doc, &p.book).is_none());
        let invalid = p
            .live
            .talk
            .undo
            .last()
            .unwrap()
            .report
            .as_ref()
            .unwrap()
            .finding(it);
        assert!(
            invalid.contains(if it { "non più valida" } else { "veraltet" }),
            "{invalid}"
        );
        assert!(
            !invalid.contains("Keine Leitungskollision")
                && !invalid.contains("Nessuna interferenza")
        );
        let before = p.book.network.clone();
        assert!(p.undo_route(None).is_err());
        assert_eq!(p.book.network, before);
        p.undo_wall_step(9)?;
        assert!(ticket.wall_request(&p.doc, &p.book).is_some());
        p.undo_route(None)?;
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn lintel_crossing_spoken_reply() -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.lintel_case(&c)?;
    p.live.input.clear();
    let (tx, rx) = mpsc::sync_channel(3);
    for (tag, text) in [
        (
            "1",
            "Mach die Tür 10 cm breiter und verlege die Leitung neben den Sturz",
        ),
        ("2", "Welche Maße hat der Durchbruch?"),
        ("3", "Ist der Durchbruch freigegeben?"),
    ] {
        let order = Auftrag::live(text.into(), tag.into(), tx.clone());
        p.live
            .points
            .inbox
            .push_back((Instant::now(), order, vec![]));
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        if tag == "1" {
            assert!(rx.try_recv().is_err() && p.live.talk.route.is_some());
            wait(&c, &mut p)?;
        }
        let (id, report) = rx.try_recv().unwrap();
        assert_eq!(id, tag);
        let s = report.content();
        assert!(
            !s.contains("Wand 9") && !s.contains("EG") && !s.contains('#'),
            "{s}"
        );
        assert!(
            match tag {
                "1" => s.contains("1000") && s.contains("Durchbruchsanfrage offen"),
                "2" => s.contains("260 mal 240") && s.contains("offen"),
                _ => s.contains("Keine Freigabe"),
            },
            "{s}"
        );
    }
    Ok(())
}

#[test]
fn lintel_crossing_entry_click() -> R<()> {
    use eframe::egui::Event;
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(1024., 620.)] {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.lintel_case(&c)?;
        for label in ["Senden", "Umlegen + Durchbruch anfragen"] {
            let mut draw = |events| {
                c.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        focused: true,
                        events,
                        ..Default::default()
                    },
                    |ctx| p.ui(ctx),
                )
            };
            for _ in 0..3 {
                let _ = draw(vec![]);
            }
            let pos = draw(vec![])
                .shapes
                .iter()
                .find_map(|s| {
                    let Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    let pos = t.pos + t.galley.size() * 0.5;
                    (t.galley.text() == label && s.clip_rect.contains(pos)).then_some(pos)
                })
                .unwrap_or_else(|| panic!("{label} fehlt bei {size:?}"));
            for pressed in [true, false] {
                let _ = draw(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]);
            }
        }
        wait(&c, &mut p)?;
        assert_eq!(p.book.network.requests().len(), 1);
        assert_eq!(p.live.talk.undo.len(), 2);
        assert!(p.live.mic.is_none());
    }
    Ok(())
}
