use super::*;

fn start() -> R<(Context, Box<Plan>, Item)> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.lintel_case(&c)?;
    let id = p.live.target.as_ref().unwrap().base.wall;
    let wall = p.doc.items.iter().find(|i| i.id == id).unwrap().clone();
    Ok((c, p, wall))
}

#[test]
fn wandform_measured_speech_and_width_undo() -> R<()> {
    let (c, mut p, w) = start()?;
    let old = p.wall_profile(w.id).ok_or("Keine Wandfläche")?;
    println!(
        "H1 #{} L={} H={} Netto={:?}",
        w.id, old.length, old.height, old.net
    );
    let heard = "Wie groß ist die Netzfläche dieser Wand?";
    assert!(auskunft::Question::parse(heard).is_none());
    assert!(auskunft::Question::spoken("Ändere die Netzfläche dieser Wand.").is_none());
    let epoch = p.revision.epoch();
    for (it, s) in [
        (false, "Wie groß ist die Nettofläche dieser Wand?"),
        (false, heard),
        (false, "Wie groß ist die Netto-Fläche dieser Wand?"),
        (true, "Qual è la superficie netta di questa parete?"),
    ] {
        let (tx, rx) = mpsc::sync_channel(1);
        p.live.talk.italian = it;
        let at = Instant::now();
        p.sample_pointer(Some(w.id), w.a, true);
        p.live
            .points
            .inbox
            .push_back((at, Auftrag::live(s.into(), "a".into(), tx), vec![0]));
        p.handle_pointer_speech(&c);
        let (key, answer1) = rx.try_recv().unwrap();
        assert_eq!(key, "a");
        assert!(answer1.0.ends_with(&answer(old.net, it)), "{}", answer1.0);
        assert!(!answer1.0.contains('#'));
        assert!(p.live.talk.queue.is_empty());
        assert_eq!(p.revision.epoch(), epoch);
    }
    p.live.talk.italian = false;
    p.live.talk.submit(std::mem::take(&mut p.live.input));
    p.tick_talk(&c)?;
    let new = p.wall_profile(w.id).unwrap();
    for i in 0..2 {
        assert!((old.net[i] - new.net[i] - 0.21).abs() < 1e-8);
    }
    p.undo_wall_step(w.id)?;
    assert!(p.wall_profile(w.id).unwrap() == old);
    Ok(())
}

#[test]
fn wandform_entry_click() -> R<()> {
    use eframe::egui::Event;
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(1024., 620.)] {
        let (c, mut p, _) = start()?;
        let epoch = p.revision.epoch();
        let draw = |p: &mut Plan, events| {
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
        let button = |p: &mut Plan, label: &str| {
            for _ in 0..3 {
                let _ = draw(p, vec![]);
            }
            let pos = draw(p, vec![])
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
                let _ = draw(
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
        button(&mut p, "Wandform");
        let preview = p.live.talk.preview.as_mut().unwrap();
        preview.edit = Aenderung {
            rise: [0, 700],
            lean: 80,
            splay: [100, 50],
        };
        button(&mut p, "Zurücksetzen");
        assert_eq!(p.live.talk.preview.as_ref().unwrap().edit.rise, [0, 0]);
        assert_eq!(p.revision.epoch(), epoch);
        assert!(p.live.mic.is_none());
        button(&mut p, "Wandform");
        p.live.talk.submit(std::mem::take(&mut p.live.input));
        p.tick_talk(&c)?;
        let _ = draw(&mut p, vec![]);
        assert!(p.live.talk.preview.is_none());
    }
    Ok(())
}
