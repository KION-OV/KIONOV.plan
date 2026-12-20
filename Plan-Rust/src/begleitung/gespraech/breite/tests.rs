use super::*;

#[cfg(windows)]
#[test]
#[ignore = "Rückfrage und Maßantwort über kostenpflichtige GPT-Live-API, synthetisches H1-Haus"]
fn door_width_live_dialog() -> R<()> {
    live_width(false)
}

#[cfg(windows)]
#[test]
#[ignore = "Italienischer Maßdialog über kostenpflichtige GPT-Live-API, synthetisches H1-Haus"]
fn door_width_live_dialog_it() -> R<()> {
    live_width(true)
}

#[cfg(windows)]
fn live_width(it: bool) -> R<()> {
    let (c, mut p) = ready(it)?;
    let (first, second) = if it {
        (
            zeigen::test_speech_it("Allarga la porta."),
            zeigen::test_speech_it("Di dieci centimetri."),
        )
    } else {
        (
            zeigen::test_speech_sample("Mach die Tür breiter."),
            zeigen::test_speech_sample("Um zehn Zentimeter."),
        )
    };
    let before = door(&p);
    let upper = (p.doc.clone(), p.sel, p.anchor);
    let mut calls = 0;
    let mut run = |work: &(Instant, String, Vec<u8>), id: &str| -> R<Befund> {
        let (tx, rx) = mpsc::sync_channel(1);
        let order = Auftrag::live(work.1.clone(), id.into(), tx);
        p.live.points.inbox.push_back((work.0, order, vec![]));
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        let (key, report) = rx.try_recv().map_err(|_| "Kein CAD-Befund")?;
        assert_eq!(key, id);
        calls += 1;
        if calls == 1 {
            assert!(report.content().contains("900") && report.content().ends_with('?'));
            assert_eq!(door(&p), before);
        } else {
            assert!(report.content().contains(if it {
                "Porta centrale 1000"
            } else {
                "Mittige Türöffnung 1000"
            }));
        }
        Ok(report)
    };
    liveaudio::synthetic_dialog(first, it, None, Some(&mut run), Some(second))?;
    assert_eq!(calls, 2);
    assert_eq!(p.live.talk.undo.len(), 2);
    let after = door(&p);
    assert_eq!(after.id, before.id);
    assert!((after.a.dist(after.b) - 1.).abs() < 1e-8);
    p.undo_wall_step(before.host)?;
    assert_eq!(door(&p), before);
    assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    Ok(())
}

fn send(c: &Context, p: &mut Plan, s: &str) -> R<()> {
    p.live
        .points
        .inbox
        .push_back((Instant::now(), s.into(), vec![]));
    p.handle_pointer_speech(c);
    p.tick_talk(c)
}

fn sample() -> R<(Context, Box<Plan>)> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.room_design_case()?;
    Ok((c, p))
}

fn ready(it: bool) -> R<(Context, Box<Plan>)> {
    let (c, mut p) = sample()?;
    p.live.input.clear();
    p.live.talk.italian = it;
    send(
        &c,
        &mut p,
        if it {
            raumbezug::EXAMPLE_IT
        } else {
            raumbezug::EXAMPLE
        },
    )?;
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(1., 1.));
    p.place(Pt::new(2., 2.));
    Ok((c, p))
}

fn door(p: &Plan) -> Item {
    let t = p.live.target.as_ref().unwrap();
    oeffnung::resolve(&t.base.members, t.base.wall, t.opening, Kind::Door)
        .unwrap()
        .clone()
}

#[test]
fn door_width_question_while_drawing() -> R<()> {
    for it in [true, false] {
        let (c, mut p) = ready(it)?;
        let before = door(&p);
        let eg = p.book.plan(&p.doc, before.host).clone();
        p.live.talk.local = false; // Dieselbe Maßprüfung auch bei aktiver Astra-Bearbeitung.
        send(
            &c,
            &mut p,
            if it {
                "Allarga la porta."
            } else {
                "Mach die Tür breiter."
            },
        )?;
        let reply = p.live.talk.readback().unwrap();
        assert!(reply.contains("900") && reply.ends_with('?'), "{reply}");
        assert_eq!(p.live.talk.undo.len(), 1);
        p.place(Pt::new(3., 2.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        send(
            &c,
            &mut p,
            if it {
                "Di dieci centimetri."
            } else {
                "Um zehn Zentimeter."
            },
        )?;
        let after = door(&p);
        assert_eq!(before.id, after.id);
        assert_eq!(before.back_swing, after.back_swing);
        assert!(((before.a + before.b) * 0.5).dist((after.a + after.b) * 0.5) < 1e-8);
        assert!(after.a.dist(before.a) < 0.051);
        assert!((after.a.dist(after.b) - 1.).abs() < 1e-8);
        assert_eq!(p.book.walls[&before.host].core, 250.);
        assert_eq!(p.book.rooms.linked_labels().count(), 6);
        assert_eq!(p.live.talk.undo.len(), 2);
        let report = p.live.talk.readback().unwrap();
        assert!(
            report.contains("1000") && report.contains("1300"),
            "{report}"
        );
        send(
            &c,
            &mut p,
            if it {
                "Annulla l'ultima modifica IA"
            } else {
                "Letzten KI-Schritt zurück"
            },
        )?;
        assert_eq!(p.book.plan(&p.doc, before.host), &eg);
        assert_eq!(p.live.talk.undo.len(), 1);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    Ok(())
}

#[test]
fn door_width_follow_up_in_astra_queue() -> R<()> {
    use super::super::tests::{pending, response};
    let (c, mut p) = sample()?;
    p.live.talk.local = false;
    let order = std::mem::take(&mut p.live.input);
    p.live.talk.submit(order);
    p.tick_talk(&c)?;
    let replies = pending(&mut p);
    let msg = r#"{"antwort":"Innenwand","innenwand":true,"spiegeln":false,"material":false,"kern_mm":250,"tuer_mm":900,"ziegel":true,"tragend":true,"anschluss":true}"#;
    replies.send((1, response(msg))).unwrap();
    send(&c, &mut p, "Mach die Tür zehn Zentimeter breiter.")?;
    assert_eq!(p.live.talk.queue.len(), 1);
    assert!(p.live.talk.undo.is_empty());
    assert!(p.switch_floor(2));
    replies.send((0, response(msg))).unwrap();
    p.tick_talk(&c)?;
    assert_eq!(p.live.talk.undo.len(), 2);
    assert!(p.live.talk.queue.is_empty());
    let d = door(&p);
    assert!((d.a.dist(d.b) - 1.).abs() < 1e-8);
    send(&c, &mut p, "Restringi la porta di 5 cm")?;
    send(&c, &mut p, "Verbreitere die Tür auf einen Meter")?;
    send(&c, &mut p, "Mach die Tür 0,95 m breit.")?;
    let d = door(&p);
    assert!((d.a.dist(d.b) - 0.95).abs() < 1e-8);
    assert_eq!(p.live.talk.undo.len(), 5);
    Ok(())
}

#[test]
fn door_width_rejects_stale_or_ambiguous_measurements() -> R<()> {
    for answer in [
        "auf 80 cm",
        "10",
        "um 0 cm",
        "um 10 cm oder 5 cm",
        "um 200 cm",
        "um -10 cm",
        "auf 1.2345 m",
        "auf 1,1 m?",
    ] {
        let (c, mut p) = ready(false)?;
        let before = door(&p);
        send(&c, &mut p, "Mach die Tür breiter")?;
        assert!(send(&c, &mut p, answer).is_err(), "{answer}");
        assert_eq!(door(&p), before);
        assert_eq!(p.live.talk.undo.len(), 1);
    }
    for case in 0..6 {
        let (c, mut p) = ready(false)?;
        send(&c, &mut p, "Mach die Tür schmaler")?;
        let door = door(&p);
        match case {
            0 => send(&c, &mut p, "Doch nicht")?,
            1 => {
                p.live.talk.width_question.as_mut().unwrap().at -=
                    std::time::Duration::from_secs(65)
            }
            2 => {
                p.live.talk.hold();
                p.live.talk.resume();
            }
            3 => {
                p.live.target = Some(Target::read(&p, door.id)?);
            }
            4 => {
                let mut b = p.book.clone();
                let mut changed = door.clone();
                changed.back_swing = !changed.back_swing;
                let plan =
                    crate::kern::apply(b.plan(&p.doc, door.host), &[Op::Set { item: changed }])?;
                let mut doc = p.doc.clone();
                let ix = b.level(door.host);
                ausbau::write_floor(&mut doc, &mut b, ix, plan)?;
                p.try_commit_all(doc, b, false)?;
            }
            _ => {
                p.undo_wall_step(door.host)?;
            }
        }
        let before = p.book.clone();
        assert!(send(&c, &mut p, "Um 5 cm").is_err());
        assert_eq!(p.book, before);
    }
    Ok(())
}
