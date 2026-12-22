use super::*;
mod spaltenprobe;
mod wandregal;
#[test]
fn schrank_zeigen_klick_im_geteilten_plan() -> R<()> {
    use eframe::egui::{vec2, Event as UiEvent, Modifiers, PointerButton, Pos2, RawInput, Rect};
    for size in [vec2(1440., 900.), vec2(1280., 720.)] {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.cabinet_case(false)?;
        p.live.input.clear();
        let (slot, a, _) = p.twin_cabinets();
        p.fit = false;
        p.center = a;
        p.scale = 110.;
        let frame = |p: &mut Plan, events: Vec<UiEvent>| {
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
        for _ in 0..4 {
            let _ = frame(&mut p, vec![]);
        }
        let pos =
            p.area.center() + vec2((a.x - p.center.x) as f32, (a.y - p.center.y) as f32) * p.scale;
        assert!(p.area.contains(pos), "{pos:?} {:?}", p.area);
        for pressed in [true, false] {
            let _ = frame(
                &mut p,
                vec![
                    UiEvent::PointerMoved(pos),
                    UiEvent::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::default(),
                    },
                ],
            );
        }
        let old = p.book.volumes.furniture.clone();
        let result = say(&mut p, &c, "In dieser Spalte vier Regalböden.")?;
        assert!(
            result.contains("Spalte 2") && result.contains("4 Regalböden"),
            "{result} · {:?}",
            p.live.talk.log
        );
        assert_ne!(old[slot], p.book.volumes.furniture[slot]);
        p.undo_cabinet(false)?;
        assert_eq!(old, p.book.volumes.furniture);
    }
    Ok(())
}
#[cfg(windows)]
#[test]
#[ignore = "Synthetische Stimmen und lokaler Whisper-Dialog"]
fn schrank_zeigen_audio() -> R<()> {
    for (it, spoken) in [
        (
            false,
            "Dieser Schrank, vier Regalböden und drei Schubladen unten.",
        ),
        (
            true,
            "Questo armadio, quattro ripiani e tre cassetti in basso.",
        ),
    ] {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.cabinet_case(it)?;
        let wav = if it {
            zeigen::test_speech_it(spoken)
        } else {
            zeigen::test_speech_sample(spoken)
        };
        let mut input = crate::sprache::Dialog::start(
            crate::sprache::Preparation::default().for_book(&p.book),
            it,
            false,
        )?;
        let stop = std::sync::atomic::AtomicBool::new(false);
        let (text, marks) = input.hear(wav.clone(), &stop)?;
        println!("{text} · {marks:?}");
        assert_eq!(marks.len(), 1);
        assert!(marks[0] < 1800 && schrank::pointed(&text));
        let (_, aligned) = input.align_external(wav, spoken.into(), &stop, |_| {})?;
        println!("Lokale Zuordnung zum vorgegebenen Text {aligned:?}");
        assert_eq!(aligned.len(), 1);
        assert!(aligned[0].abs_diff(marks[0]) < 350);
        schrank_zeigen_case(&mut p, &c, it, &text, marks[0])?;
    }
    Ok(())
}
#[test]
fn schrank_zeigen_waehrend_og() -> R<()> {
    for (it, text) in [
        (
            false,
            "Dieser Schrank, vier Regalböden und drei Schubladen unten.",
        ),
        (
            true,
            "Questo armadio, colonna due, quattro ripiani e tre cassetti in basso.",
        ),
    ] {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.cabinet_case(it)?;
        schrank_zeigen_case(&mut p, &c, it, text, 700)?;
    }
    Ok(())
}
fn schrank_zeigen_case(p: &mut Plan, c: &Context, it: bool, line: &str, ms: u32) -> R<()> {
    use std::time::Duration;
    let (slot, a, b) = p.twin_cabinets();
    let before = p.book.volumes.furniture.clone();
    let start = Instant::now() - Duration::from_secs(8);
    let at = start + Duration::from_millis(u64::from(ms));
    let ix = p.book.index();
    p.live.points.cabinets.sample(at, Some((&p.book, ix, a)));
    p.live
        .points
        .cabinets
        .sample(at + Duration::from_millis(500), Some((&p.book, ix, b)));
    assert!(p.live.points.cabinets.resolve(start, &[ms + 250]).is_none());
    assert!(p
        .live
        .points
        .cabinets
        .resolve(start, &[ms, ms + 500])
        .is_none());
    draw(p);
    let upper = (p.doc.clone(), p.sel, p.anchor);
    let (tx, rx) = mpsc::sync_channel(1);
    p.live.points.inbox.push_back((
        start,
        Auftrag::live(line.to_owned(), "schrank".into(), tx),
        vec![ms],
    ));
    p.handle_pointer_speech(c);
    p.tick_talk(c)?;
    let (_, reply) = rx.try_recv().map_err(|e| e.to_string())?;
    println!("{}", reply.0);
    assert!(
        reply.0.contains(if it { "Colonna 2" } else { "Spalte 2" })
            && reply
                .0
                .contains(if it { "3 cassetti" } else { "3 Schubladen" })
    );
    let after = &p.book.volumes.furniture;
    assert_ne!(before[slot], after[slot]);
    assert_eq!(before.iter().zip(after).filter(|(l, r)| l != r).count(), 1);
    say(
        p,
        c,
        if it {
            "E in questa colonna cerniera a sinistra."
        } else {
            "Und in dieser Spalte Anschlag links."
        },
    )?;
    p.undo_cabinet(it)?;
    p.undo_cabinet(it)?;
    assert_eq!(p.book.volumes.furniture, before);
    assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    Ok(())
}
#[test]
fn schrank_oberkante_und_richtung() -> R<()> {
    let c = Context::default();
    for (it, move_line, wrong) in [
        (
            false,
            "Und in dieser Spalte Regalboden 4 auf 207 mm von oben und Fuge 2 auf 11 cm von oben.",
            "In dieser Spalte Regalboden 4 auf 1200 mm von oben.",
        ),
        (
            true,
            "E in questa colonna ripiano 4 a 207 mm dall’alto e fuga 2 a 11 cm dall'alto.",
            "In questa colonna ripiano 4 a 1200 mm dall'alto.",
        ),
    ] {
        let mut p = Box::new(Plan::new(&c));
        p.cabinet_case(it)?;
        let first = std::mem::take(&mut p.live.input);
        say(&mut p, &c, &first)?;
        let initial = p.book.volumes.furniture.clone();
        let report = say(&mut p, &c, move_line)?;
        assert!(
            report.contains("207 mm")
                && report.contains("110 mm")
                && report.contains(if it { "dall’alto" } else { "von oben" }),
            "{report}"
        );
        let next = p.book.volumes.furniture.clone();
        assert_ne!(initial, next);
        let query = if it {
            "In questa colonna misure?"
        } else {
            "In dieser Spalte Maße?"
        };
        let report = say(&mut p, &c, query)?;
        assert!(
            report.contains("4 207 mm") && report.contains("2 110 mm") && report.contains("20.0 %"),
            "{report}"
        );
        say(&mut p, &c, wrong)?;
        assert_eq!(p.book.volumes.furniture, next);
        p.undo_cabinet(it)?;
        assert_eq!(p.book.volumes.furniture, initial);
    }
    Ok(())
}
#[cfg(windows)]
#[test]
#[ignore = "Verbraucht ChatGPT-Kontingent für H1, zwei Agentenrollen"]
fn schrank_live_astra_de() -> R<()> {
    live_cabinet(false)
}
#[cfg(windows)]
#[test]
#[ignore = "Verbraucht ChatGPT-Kontingent für H1, zwei Agentenrollen"]
fn schrank_live_astra_it() -> R<()> {
    live_cabinet(true)
}
#[cfg(windows)]
fn live_cabinet(it: bool) -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_case(it)?;
    p.live.input.clear();
    let (spoken, follow, undo) = if it {
        ("Armadio al piano terra, camera uno, colonna due, quattro ripiani e tre cassetti in basso.",
         "E in questa colonna cerniera a sinistra e ripiano 1 a 25 cm e fuga 1 a 10 cm.",
         "Annulla modifica mobile.")
    } else {
        ("Schrank im Erdgeschoss, Schlafzimmer eins, Spalte zwei, vier Regalböden und drei Schubladen unten.",
         "Und in dieser Spalte Anschlag links und Regalboden 1 auf 250 mm und Fuge 1 auf 100 mm.",
         "Schrank zurück.")
    };
    let mut reference = Box::new(Plan::new(&c));
    reference.book = p.book.clone();
    reference.doc = p.doc.clone();
    let before = p.book.volumes.furniture.clone();
    let profile = crate::sprache::Preparation::default().for_book(&p.book);
    let mut input = crate::sprache::Dialog::start(profile, it, false)?;
    let wav = if it {
        zeigen::test_speech_it(spoken)
    } else {
        zeigen::test_speech_sample(spoken)
    };
    let (text, _) = input.hear(wav, &std::sync::atomic::AtomicBool::new(false))?;
    drop(input);
    let account = p.konto.astra_account()?;
    println!("KI-Agent · CAD-Konto {} · {text}", account.number());
    p.live.talk.active = true;
    p.live.talk.parallel = true;
    p.live.talk.account = Some(account);
    p.live.talk.local = false;
    let mut history = vec![before];
    let mut upper = None;
    for (i, (line, expected)) in [(text.as_str(), spoken), (follow, follow)]
        .into_iter()
        .enumerate()
    {
        let Some(schrank::Task::Done(result)) = reference.cabinet_task(expected, false) else {
            panic!()
        };
        let report = result?;
        assert!(report.contains("→"));
        let (tx, rx) = mpsc::sync_channel(1);
        let now = Instant::now();
        p.live.points.inbox.push_back((
            now,
            Auftrag::live(line.into(), "schrank".into(), tx),
            vec![],
        ));
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        assert!(p
            .live
            .talk
            .job
            .as_ref()
            .is_some_and(|j| j.cabinet.is_some() && j.parallel));
        if i == 0 {
            draw(&mut p);
            upper = Some((p.doc.clone(), p.sel, p.anchor));
        }
        while p.live.talk.job.is_some() {
            if now.elapsed().as_secs() > 150 {
                return Err("Zeitlimit".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
            p.tick_talk(&c)?;
        }
        let (_, reply) = rx.try_recv().map_err(|e| e.to_string())?;
        let log = p.live.talk.log.back().unwrap();
        println!("{log} · {:?}", now.elapsed());
        assert!(log.starts_with("KI-Agent") && log.contains("Tokens"));
        assert_eq!(reply.0, report);
        assert_eq!(p.book.volumes.furniture, reference.book.volumes.furniture);
        assert_eq!(
            history
                .last()
                .unwrap()
                .iter()
                .zip(&p.book.volumes.furniture)
                .filter(|(a, b)| a != b)
                .count(),
            1
        );
        assert_eq!(upper, Some((p.doc.clone(), p.sel, p.anchor)));
        history.push(p.book.volumes.furniture.clone());
    }
    history.pop();
    for old in history.into_iter().rev() {
        say(&mut p, &c, undo)?;
        assert_eq!(p.book.volumes.furniture, old);
        assert_eq!(upper, Some((p.doc.clone(), p.sel, p.anchor)));
    }
    Ok(())
}
#[test]
fn schrank_keine_verwechslung_nach_rueckfrage() -> R<()> {
    let c = Context::default();
    let mut p = demo(&c)?;
    let old = p.book.volumes.furniture.clone();
    assert!(p.cabinet_task("Schalte das Licht ein", true).is_none());
    assert!(say(
        &mut p,
        &c,
        "Schrank im EG Schlafen eins Spalte zwei Aufteilung?"
    )?
    .contains("Schlafen 1"));
    assert!(say(&mut p, &c, "Schrank im EG Spalte eins Anschlag links")?.contains("Mehrere"));
    assert!(say(&mut p, &c, "Und in dieser Spalte zwei Schubladen")?.contains("neu benennen"));
    let Some(schrank::Task::Agent(free)) = p.cabinet_task(
        "Schrank im EG Schlafen 1 Spalte zwei bitte mit einem zusätzlichen Regalboden ausstatten",
        true,
    ) else {
        panic!()
    };
    assert!(free
        .apply(
            &mut p,
            schrank::Change::decode(r#"{"boeden":4,"griff_prozent":60}"#)?
        )
        .is_err());
    assert_eq!(p.book.volumes.furniture, old);
    free.apply(&mut p, schrank::Change::decode(r#"{"boeden":4}"#)?)?;
    assert_ne!(p.book.volumes.furniture, old);
    p.undo_package()?;
    assert_eq!(p.book.volumes.furniture, old);
    Ok(())
}
#[test]
fn schrank_im_eg_dialog_und_ruecknahme() -> R<()> {
    let c = Context::default();
    for (it, follow, next, undo) in [
        (
            false,
            "Und in dieser Spalte eine Schublade mehr und Anschlag rechts.",
            "Und in dieser Spalte oben und Regalboden 1 auf 250 mm und Fuge 1 auf 100 mm.",
            "Schrank zurück.",
        ),
        (
            true,
            "E in questa colonna un cassetto in più e cerniera a destra.",
            "E in questa colonna in alto e ripiano 1 a 25 cm e fuga 1 a 10 cm.",
            "Annulla modifica mobile.",
        ),
    ] {
        let mut p = Box::new(Plan::new(&c));
        p.cabinet_case(it)?;
        let command = std::mem::take(&mut p.live.input);
        let old = p.book.volumes.furniture.clone();
        draw(&mut p);
        let upper = (p.doc.clone(), p.sel, p.anchor);
        let report = say(&mut p, &c, &command)?;
        assert!(
            report.contains("Schlafen 1") && report.contains("→") && report.contains("40 %"),
            "{report}"
        );
        let one = p.book.volumes.furniture.clone();
        assert_eq!(old.iter().zip(&one).filter(|(a, b)| a != b).count(), 1);
        let height = if it {
            "Il primo ripiano a 25 centimetri."
        } else {
            "Den ersten Regalboden auf 250 Millimeter."
        };
        assert!(say(&mut p, &c, height)?.contains("250 mm"));
        assert_ne!(p.book.volumes.furniture, one);
        p.undo_package()?;
        assert_eq!(p.book.volumes.furniture, one);
        let report = say(&mut p, &c, follow)?;
        assert!(report.contains(if it { "4 cassetti" } else { "4 Schubladen" }));
        let two = p.book.volumes.furniture.clone();
        let report = say(&mut p, &c, next)?;
        assert!(
            report.contains("250 mm") && report.contains("100 mm"),
            "{report}"
        );
        assert_ne!(p.book.volumes.furniture, two);
        say(&mut p, &c, undo)?;
        assert_eq!(p.book.volumes.furniture, two);
        p.undo_package()?;
        assert_eq!(p.book.volumes.furniture, one);
        say(&mut p, &c, undo)?;
        assert_eq!(p.book.volumes.furniture, old);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    Ok(())
}
#[test]
fn schrank_konflikt_und_steuerung() -> R<()> {
    let c = Context::default();
    let mut p = demo(&c)?;
    let old = p.book.volumes.furniture.clone();
    for line in [
        "Schrank im EG Spalte eins mit 2 Schubladen",
        "Schrank im EG Schlafen 1 Spalte 5 mit 2 Schubladen",
        "Regal im EG Spalte 1 mit 14 Schubladen",
        "Regal im EG Spalte zwei nicht 4 Regalböden",
        "Regal im EG Spalte 2 mit 4 Regalböden und Boden 1 auf 160 cm",
    ] {
        let _ = say(&mut p, &c, line)?;
        assert_eq!(p.book.volumes.furniture, old);
        assert!(p.cabinet_step().is_none());
    }
    let line = "Regal im EG Spalte 2 mit 3 Regalböden und unten 2 Schubladen";
    let Some(schrank::Task::Agent(stale)) = p.cabinet_task(line, true) else {
        panic!()
    };
    let payload = stale.payload();
    assert!(
        !payload.contains("Wohnen")
            && !payload.contains("storey")
            && !payload.contains("Bücherregal")
    );
    let cmd = r#"{"schubladen":2,"block_oben":false,"boeden":3}"#;
    assert!(stale
        .apply(&mut p, schrank::Change::decode(r#"{"boeden":4}"#)?)
        .is_err());
    assert!(schrank::Change::decode(r#"{"spalte":3}"#).is_err());
    say(&mut p, &c, line)?;
    let new = p.book.volumes.furniture.clone();
    assert_ne!(old, new);
    assert!(stale.apply(&mut p, schrank::Change::decode(cmd)?).is_err());
    let ix = old.iter().zip(&new).position(|(a, b)| a != b).unwrap();
    let mut manual = new.clone();
    manual[ix].size[2] -= 0.01;
    p.book.volumes.furniture = manual.clone();
    assert!(p.undo_cabinet(false).is_err());
    assert_eq!(p.book.volumes.furniture, manual);
    p.book.volumes.furniture = new;
    say(&mut p, &c, DE)?;
    let kitchen = p.book.volumes.furniture.clone();
    say(&mut p, &c, "Schrank zurück")?;
    let mut expected = kitchen;
    expected[ix] = old[ix].clone();
    assert_eq!(p.book.volumes.furniture, expected);
    p.undo_package()?;
    assert_eq!(p.book.volumes.furniture, old);
    Ok(())
}
#[test]
fn schrank_astra_rollen_und_og() -> R<()> {
    let c = Context::default();
    for (parallel, agree) in [(true, true), (true, false), (false, true)] {
        let mut p = demo(&c)?;
        let line = "Schrank im EG Schlafen 1 Spalte 3 mit 4 Regalböden";
        let Some(schrank::Task::Agent(k)) = p.cabinet_task(line, true) else {
            panic!()
        };
        let before = p.book.volumes.furniture.clone();
        let (tx, rx) = mpsc::channel();
        p.live.talk.job = Some(Job {
            cabinet: Some(k),
            kitchen: None,
            checked_epoch: None,
            _stop: Cancel::default(),
            rx,
            answers: [None, None],
            tokens: 0,
            parallel,
            line: line.into(),
            start: Instant::now(),
            base: None,
        });
        let send = |i, n| {
            tx.send((
                i,
                Ok(Reply {
                    text: json!({"boeden":n}).to_string(),
                    tokens: 10,
                }),
            ))
            .unwrap()
        };
        if parallel {
            send(1, if agree { 4 } else { 5 });
            p.tick_talk(&c)?;
            assert_eq!(before, p.book.volumes.furniture);
        }
        draw(&mut p);
        let upper = (p.doc.clone(), p.sel, p.anchor);
        send(0, 4);
        let result = p.tick_talk(&c);
        if agree {
            result?;
            assert_ne!(before, p.book.volumes.furniture);
            assert!(p.live.talk.log.back().unwrap().contains(if parallel {
                "20 Tokens"
            } else {
                "10 Tokens"
            }));
            p.undo_package()?;
        } else {
            assert!(result.is_err());
        }
        assert_eq!(before, p.book.volumes.furniture);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    Ok(())
}
const DE: &str = "Küche im EG, Modul drei mit vier Auszügen und Front in Kaschmirgrau.";
const IT: &str = "Cucina al piano terra, modulo tre con quattro cassetti e frontale U702.";
const UNDO: &str = "Letzte Küchenänderung zurück.";
#[test]
fn kueche_sprechweisen_und_massgrenzen() -> R<()> {
    let c = Context::default();
    for (start, depth) in [
        (
            "In der Küche im Erdgeschoss, Modul Nummer 3, 4 Holzschubladen.",
            "Und dort Kastentiefe fünfundvierzig Zentimeter.",
        ),
        (
            "Nella cucina al piano terra modulo numero tre quattro cassetti in legno.",
            "E nello stesso modulo profondità dei cassetti quarantacinque centimetri.",
        ),
        (
            "Küche EG Modul 3 vier Holzschubladen",
            "Und dort Schubladen 45cm tief",
        ),
    ] {
        let mut p = demo(&c)?;
        draw(&mut p);
        assert!(say(&mut p, &c, start)?.contains("25 → 46"));
        assert!(say(&mut p, &c, depth)?.contains("500 → 450"));
        let after = p.book.volumes.furniture.clone();
        for invalid in [
            "-40cm",
            "40,5 cm",
            "40cm oder 50 cm",
            "40 mm?",
            "nicht 40 cm",
            "35cm und Kastentiefe 40cm",
        ] {
            say(&mut p, &c, &format!("Und dort Kastentiefe {invalid}"))?;
            assert_eq!(after, p.book.volumes.furniture);
        }
    }
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "Lokale Stimmen und Whisper, Wechsel zwischen Schrank und Zeigebefehl"]
fn schrank_und_zeigebefehl_in_einer_sitzung() -> R<()> {
    let c = Context::default();
    let mut p = demo(&c)?;
    let profile = crate::sprache::Preparation::default().for_book(&p.book);
    let mut input = crate::sprache::Dialog::start(profile, false, false)?;
    let stop = std::sync::atomic::AtomicBool::new(false);
    let before = p.book.volumes.furniture.clone();
    let (line,marks)=input.hear(zeigen::test_speech_sample(
        "Schrank im Erdgeschoss, Schlafzimmer eins, Spalte zwei, vier Regalböden und drei Schubladen unten."),&stop)?;
    assert!(marks.is_empty());
    assert!(say(&mut p, &c, &line)?.contains("3 Schubladen"));
    let next = p.book.volumes.furniture.clone();
    assert_ne!(before, next);
    let (point, times) = input.hear(
        zeigen::test_speech_sample("Diese Wand mit dieser Wand verbinden."),
        &stop,
    )?;
    println!("{point} · {times:?}");
    assert!(point.to_lowercase().contains("verbinden") && times.len() == 2 && times[0] < times[1]);
    let negative = zeigen::test_speech_sample("Und in dieser Spalte nicht vier Schubladen.");
    if let Ok((text, marks)) = input.hear(negative, &stop) {
        println!("Verneinung · {text}");
        assert!(marks.is_empty() && text.to_lowercase().contains("nicht"));
        let _ = say(&mut p, &c, &text)?;
    }
    assert_eq!(next, p.book.volumes.furniture);
    let (line, marks) = input.hear(zeigen::test_speech_sample("Schrank zurück."), &stop)?;
    assert!(marks.is_empty());
    say(&mut p, &c, &line)?;
    assert_eq!(before, p.book.volumes.furniture);
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "Lokale synthetische Stimmen und Whisper, kein Mikrofon"]
fn schrank_whisper_h1() -> R<()> {
    let c = Context::default();
    let mut failures = Vec::new();
    for (it,lines) in [
        (false,["Schrank im Erdgeschoss, Schlafzimmer eins, Spalte zwei, vier Regalböden und drei Schubladen unten.","Und in dieser Spalte Anschlag links.","Schrank zurück."]),
        (true,["Armadio al piano terra, camera uno, colonna due, quattro ripiani e tre cassetti in basso.","E in questa colonna cerniera a sinistra.","Annulla modifica mobile."])
    ]{
        let mut p=demo(&c)?;
        p.live.talk.italian=it;
        draw(&mut p);
        let upper=(p.doc.clone(),p.sel,p.anchor);
        let profile=crate::sprache::Preparation::default().for_book(&p.book);
        let mut input=crate::sprache::Dialog::start(profile,it,false)?;
        let mut first=None;
        for (i,s) in lines.into_iter().enumerate(){
            let wav=if it{zeigen::test_speech_it(s)}else{zeigen::test_speech_sample(s)};
            let (line,_)=input.hear(wav,&std::sync::atomic::AtomicBool::new(false))?;
            println!("{s} => {line}");
            let result=say(&mut p,&c,&line).unwrap_or_default();
            let expected=if it{["3 cassetti","sinistra","annullata"]}else{["3 Schubladen","Anschlag links","zurückgenommen"]};
            if !result.contains(expected[i]){failures.push(line);}
            if i==0{first=Some(p.book.volumes.furniture.clone())}
        }
        assert_eq!(upper,(p.doc.clone(),p.sel,p.anchor));
        if first.as_ref()!=Some(&p.book.volumes.furniture){failures.push("Undo".into());}
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}
#[cfg(windows)]
#[test]
#[ignore = "Lokale Stimmen und Whisper, kein Mikrofon, keine Netzwerkverbindung"]
fn kueche_whisper_werkstatt() -> R<()> {
    let c = Context::default();
    let mut failures = vec![];
    for (it, phrases) in [
        (
            false,
            [
                "In der Küche im Erdgeschoss, Modul Nummer drei, vier Holzschubladen.",
                "Und dort Kastentiefe fünfundvierzig Zentimeter.",
                "Und dort wie viel Stauraum?",
                "Letzte Küchenänderung zurück.",
            ],
        ),
        (
            true,
            [
                "Cucina al piano terra, modulo numero tre, quattro cassetti in legno.",
                "E nello stesso modulo profondità cassetti quarantacinque centimetri.",
                "E nello stesso modulo misure interne?",
                "Annulla l'ultima modifica della cucina.",
            ],
        ),
    ] {
        let mut p = demo(&c)?;
        p.live.talk.italian = it;
        draw(&mut p);
        let upper = (p.doc.clone(), p.sel, p.anchor);
        let mut input = crate::sprache::Dialog::start(Default::default(), it, false)?;
        let sample = |s: &str| {
            if it {
                zeigen::test_speech_it(s)
            } else {
                zeigen::test_speech_sample(s)
            }
        };
        let mut wood = None;
        for (i, phrase) in phrases.iter().enumerate() {
            let wav = sample(phrase);
            let (line, marks) =
                input.hear(wav.clone(), &std::sync::atomic::AtomicBool::new(false))?;
            println!("{phrase} => {line}");
            let (tx, rx) = mpsc::sync_channel(1);
            p.live.points.inbox.push_back((
                Instant::now(),
                Auftrag::live(line.clone(), "werkstatt".into(), tx),
                marks,
            ));
            p.handle_pointer_speech(&c);
            if let Err(e) = p.tick_talk(&c) {
                println!("CAD {e}");
                p.live.talk.queue.clear();
                failures.push(line);
                continue;
            }
            let Ok((_, reply)) = rx.try_recv() else {
                failures.push(line);
                continue;
            };
            println!("CAD {}", reply.0);
            if !reply
                .0
                .contains(["25 → 46", "500 → 450", "194,0 l", "M03"][i])
            {
                failures.push(line);
                continue;
            }
            if i == 0 {
                wood = Some(p.book.volumes.furniture.clone())
            }
            let spoken = p.live.talk.readback().ok_or("Sprachantwort fehlt")?;
            println!("Stimme {spoken}");
            assert!(!spoken.contains('→') && !spoken.contains('×'));
            if i == 2 {
                assert!(spoken.contains(if it { "194,0 litri" } else { "194,0 Liter" }))
            }
            let answer = sample(&spoken);
            if let Some(dir) = std::env::var_os("KIONOV_ENT01_AUDIO_DIR") {
                let dir = std::path::PathBuf::from(dir);
                let lang = if it { "it" } else { "de" };
                for (role, data) in [("Auftrag", wav), ("CAD", answer)] {
                    std::fs::write(dir.join(format!("{lang}-{}-{role}.wav", i + 1)), data)
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        if failures.is_empty() {
            assert_eq!(Some(&p.book.volumes.furniture), wood.as_ref())
        }
        assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}
#[test]
fn kueche_holz_de_it_folgen() -> R<()> {
    let c = Context::default();
    for (it, line, depth, off) in [
        (
            false,
            "Küche im EG, Modul drei vier Holzschubkästen und Front U702.",
            "Und dort Kastentiefe 45 cm",
            "Und dort nur Fronten",
        ),
        (
            true,
            "Cucina al piano terra, modulo tre con quattro cassetti in legno e frontale U702.",
            "E nello stesso modulo profondità cassetti 45 cm",
            "E nello stesso modulo solo frontali",
        ),
    ] {
        let mut p = demo(&c)?;
        p.live.talk.italian = it;
        draw(&mut p);
        let before = p.book.volumes.furniture.clone();
        let upper = (p.doc.clone(), p.sel, p.anchor);
        assert!(say(&mut p, &c, line)?.contains("25 → 46"));
        let wood = p.book.volumes.furniture.clone();
        assert!(say(&mut p, &c, depth)?.contains("500 → 450"));
        let query = if it {
            "E nello stesso modulo misure interne?"
        } else {
            "Und dort wie viel Stauraum?"
        };
        let info = say(&mut p, &c, query)?;
        assert!(
            info.contains("802 × 420")
                && info.contains("135 / 153 / 152 / 136")
                && info.contains("194,0 l")
        );
        assert!(say(&mut p, &c, "Küche im EG Modul drei Maße?")?.contains("450 mm"));
        let after = p.book.volumes.furniture.clone();
        say(&mut p, &c, "Und dort Kastentiefe 800 mm")?;
        assert_eq!(p.book.volumes.furniture, after);
        assert!(say(&mut p, &c, off)?.contains("46 → 26"));
        say(&mut p, &c, UNDO)?;
        assert_eq!(p.book.volumes.furniture, after);
        say(&mut p, &c, UNDO)?;
        assert_eq!(p.book.volumes.furniture, wood);
        say(&mut p, &c, UNDO)?;
        assert_eq!(p.book.volumes.furniture, before);
        assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
    }
    Ok(())
}
fn demo(c: &Context) -> R<Box<Plan>> {
    let mut p = Box::new(Plan::new(c));
    p.furniture_demo()?;
    p.furnishing.open = false;
    p.live.open = true;
    p.live.talk.active = true;
    p.live.talk.local = true;
    p.live.talk.parallel = true;
    Ok(p)
}
fn draw(p: &mut Plan) {
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(1., 1.));
    p.place(Pt::new(2., 2.));
}
fn say(p: &mut Plan, c: &Context, line: &str) -> R<String> {
    let (tx, rx) = mpsc::sync_channel(1);
    p.live.points.inbox.push_back((
        Instant::now(),
        Auftrag::live(line.into(), "küche".into(), tx),
        vec![],
    ));
    p.handle_pointer_speech(c);
    p.tick_talk(c)?;
    let (_, reply) = rx.try_recv().map_err(|e| e.to_string())?;
    println!("{}", reply.0);
    Ok(reply.0)
}
#[test]
fn kueche_dialog_og_und_gezieltes_undo() -> R<()> {
    let c = Context::default();
    for (it, line, width, undo) in [
        (false, DE, "Und dort 80 cm breit.", UNDO),
        (
            true,
            IT,
            "E nello stesso modulo largo 80 cm.",
            "Annulla l'ultima modifica della cucina.",
        ),
    ] {
        let mut p = demo(&c)?;
        p.live.talk.italian = it;
        let before = p.book.volumes.furniture.clone();
        draw(&mut p);
        let upper = (p.doc.clone(), p.sel, p.anchor);
        let reply = say(&mut p, &c, line)?;
        assert!(reply.contains("3 → 4") && reply.contains("U702") && reply.contains("25 → 26"));
        let after = p.book.volumes.furniture.clone();
        assert_eq!(before.iter().zip(&after).filter(|(a, b)| a != b).count(), 1);
        assert!(say(&mut p, &c, width)?.contains("900 → 800"));
        assert!(say(&mut p, &c, "Küche im EG Modul 3 Maße?")?.contains("800 mm"));
        say(&mut p, &c, undo)?;
        assert_eq!(after, p.book.volumes.furniture);
        say(&mut p, &c, undo)?;
        assert_eq!(before, p.book.volumes.furniture);
        assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
    }
    Ok(())
}
#[test]
fn kueche_zwei_agenten_und_konflikt() -> R<()> {
    let c = Context::default();
    for (second, ok) in [(4, true), (2, false)] {
        let mut p = demo(&c)?;
        let before = p.book.volumes.furniture.clone();
        let Some(kueche::Task::Agent(k)) = p.kitchen_task(DE, true) else {
            panic!()
        };
        let data = k.payload();
        assert!(data.contains("U702") && !data.contains("storey") && !data.contains("Hanghaus"));
        let (tx, rx) = mpsc::channel();
        p.live.talk.job = Some(Job {
            cabinet: None,
            kitchen: Some(k),
            checked_epoch: None,
            _stop: Cancel::default(),
            rx,
            answers: [None, None],
            tokens: 0,
            parallel: true,
            line: DE.into(),
            start: Instant::now(),
            base: None,
        });
        let send = |i, n| {
            tx.send((
                i,
                Ok(Reply {
                    text: json!({"auszuege":n,"dekor":"U702"}).to_string(),
                    tokens: 12,
                }),
            ))
            .unwrap()
        };
        send(0, 4);
        p.tick_talk(&c)?;
        assert_eq!(before, p.book.volumes.furniture);
        draw(&mut p);
        send(1, second);
        let result = p.tick_talk(&c);
        if ok {
            result?;
            assert!(p.live.talk.log.back().unwrap().contains("24 Tokens"));
            let after = p.book.volumes.furniture.clone();
            assert_ne!(before, after);
            say(&mut p, &c, UNDO)?;
            assert_eq!(before, p.book.volumes.furniture);
            say(&mut p, &c, DE)?;
            assert_eq!(after, p.book.volumes.furniture);
        } else {
            assert!(result.is_err());
            assert_eq!(before, p.book.volumes.furniture);
        }
    }
    Ok(())
}
#[test]
fn kueche_keine_fremden_felder_oder_veralteten_auftraege() -> R<()> {
    let c = Context::default();
    let mut p = demo(&c)?;
    let before = p.book.volumes.furniture.clone();
    for request in [
        "Modul 3 nicht drei Auszüge",
        "Modul 3 vier Fachböden",
        "Modul 2 80 cm breit",
        "Modul 3 240 cm breit",
        "Modul 3 80,5 cm breit",
        "Modul 3 Modul 4 vier Auszüge",
        "Modul 3 Front U702 und 14 Auszüge",
    ] {
        say(&mut p, &c, &format!("Küche im EG {request}"))?;
        assert_eq!(before, p.book.volumes.furniture);
    }
    let Some(kueche::Task::Agent(k)) = p.kitchen_task(DE, true) else {
        panic!()
    };
    assert!(kueche::Change::decode(r#"{"modul":1}"#).is_err());
    assert!(k
        .apply(
            &mut p,
            kueche::Change::decode(r#"{"auszuege":3,"dekor":"U702"}"#)?
        )
        .is_err());
    say(&mut p, &c, "Küche im EG Modul 3 zwei Auszüge")?;
    let interim = p.book.volumes.furniture.clone();
    assert_ne!(interim, before);
    assert!(k
        .apply(
            &mut p,
            kueche::Change::decode(r#"{"auszuege":4,"dekor":"U702"}"#)?
        )
        .is_err());
    assert_eq!(interim, p.book.volumes.furniture);
    Ok(())
}
#[test]
#[ignore = "Zwei parallele Antworten am synthetischen Küchenmodul über das gewählte CAD-Konto"]
fn kueche_live_astra_h1() -> R<()> {
    live_kitchen(
        "Küche im EG, Modul drei, bitte gib mir vier Auszüge und die Front in Kaschmirgrau U702.",
        "25 → 26",
    )
}
#[test]
#[ignore = "Zwei parallele Antworten zur Holzschubkastenplanung im synthetischen H1"]
fn kueche_live_astra_holz() -> R<()> {
    live_kitchen("Küche im EG, Modul drei, bitte plane hier vier Holzschubkästen, jeweils 450 mm tief, mit Fronten in U702.","25 → 46")
}
fn live_kitchen(line: &str, change: &str) -> R<()> {
    let c = Context::default();
    let mut p = demo(&c)?;
    let account = p.konto.astra_account()?;
    println!("KI-Agent · CAD-Konto {}", account.number());
    p.live.talk.account = Some(account);
    p.live.talk.local = false;
    let before = p.book.volumes.furniture.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    let start = Instant::now();
    p.live.points.inbox.push_back((
        start,
        Auftrag::live(line.into(), "küche".into(), tx),
        vec![],
    ));
    p.handle_pointer_speech(&c);
    p.tick_talk(&c)?;
    assert!(p.live.talk.job.is_some());
    draw(&mut p);
    let upper = (p.doc.clone(), p.sel, p.anchor);
    while p.live.talk.job.is_some() {
        p.tick_talk(&c)?;
        if start.elapsed().as_secs() > 180 {
            return Err("Zeitlimit".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let (_, reply) = rx.try_recv().map_err(|e| e.to_string())?;
    println!(
        "{} · {:?}",
        p.live.talk.log.back().unwrap(),
        start.elapsed()
    );
    assert!(reply.0.contains("U702") && reply.0.contains("3 → 4") && reply.0.contains(change));
    if change == "25 → 46" {
        assert!(reply.0.contains("500 → 450"))
    }
    assert_eq!(
        before
            .iter()
            .zip(&p.book.volumes.furniture)
            .filter(|(a, b)| a != b)
            .count(),
        1
    );
    say(&mut p, &c, UNDO)?;
    assert_eq!(p.book.volumes.furniture, before);
    assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
    Ok(())
}
