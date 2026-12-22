//! H1, Wand 9 mit mitgeführtem Bücherregal und laufender Zeichnung im OG.
use super::*;

const START: &str = "Regal im EG Spalte zwei lichte Breite 480 mm und vier Regalböden";
const WALL: &str = "Kopiere den Aufbau Ziegel 25.";
const MORE: &str = "In questa colonna tre ripiani";
const WIDTH: &str = "In dieser Spalte Maße?";

const ASSEMBLY: &str =
    "Tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm und Wandanschluss prüfen.";

#[test]
fn schrank_wandregal_tuer_mittig() -> R<()> {
    opening(false, MORE)
}

#[cfg(windows)]
#[test]
#[ignore = "Lokale Spracherkennung mit synthetischer italienischer Stimme"]
fn schrank_wandregal_audio() -> R<()> {
    opening(false, &transcribe()?)
}

#[cfg(windows)]
fn transcribe() -> R<String> {
    let c = Context::default();
    let p = demo(&c)?;
    let mut input = crate::sprache::Dialog::start(
        crate::sprache::Preparation::default().for_book(&p.book),
        true,
        false,
    )?;
    let wav = zeigen::test_speech_it("In questa colonna, tre ripiani.");
    let (text, marks) = input.hear(wav, &std::sync::atomic::AtomicBool::new(false))?;
    println!("Mitschrift · {text} · {marks:?}");
    let clean = text
        .to_lowercase()
        .replace([',', '.'], "")
        .replace(" 3 ", " tre ");
    if clean.trim() != MORE.to_lowercase() {
        return Err("Mitschrift prüfen.".into());
    }
    Ok(text)
}

#[cfg(windows)]
#[test]
#[ignore = "Synthetische H1-Wand und Folgeauftrag zum Regal über das gewählte CAD-Konto"]
fn schrank_wandregal_astra_live() -> R<()> {
    opening(true, &transcribe()?)
}

fn opening(astra: bool, follow: &str) -> R<()> {
    let c = Context::default();
    let mut p = demo(&c)?;
    let original = p.book.volumes.furniture.clone();
    let eg = p.doc.clone();
    let wall = eg.items.iter().find(|i| i.id == 9).unwrap();
    let middle = (wall.a + wall.b) * 0.5;
    say(&mut p, &c, START)?;
    let fixed = p.book.volumes.furniture.clone();
    let slot = original
        .iter()
        .zip(&fixed)
        .position(|(a, b)| a != b)
        .unwrap();
    p.live.target = Some(Target::read(&p, 9)?);
    if astra {
        p.live.talk.account = Some(p.konto.astra_account()?);
        p.live.talk.local = false;
    }
    let mut replies = vec![];
    for line in [ASSEMBLY, follow] {
        let (tx, rx) = mpsc::sync_channel(1);
        p.live.points.inbox.push_back((
            Instant::now(),
            Auftrag::live(line.to_owned(), "umbau".into(), tx),
            vec![],
        ));
        replies.push(rx);
    }
    p.handle_pointer_speech(&c);
    let start = Instant::now();
    p.tick_talk(&c)?;
    if astra {
        assert!(p
            .live
            .talk
            .job
            .as_ref()
            .is_some_and(|j| j.parallel && j.base.is_some()))
    }
    draw(&mut p);
    let upper = (p.doc.clone(), p.sel, p.anchor);
    for (n, rx) in replies.into_iter().enumerate() {
        let answer = loop {
            match rx.try_recv() {
                Ok((_, answer)) => break answer,
                Err(mpsc::TryRecvError::Disconnected) => return Err("Antwort fehlt.".into()),
                Err(mpsc::TryRecvError::Empty) => (),
            }
            if start.elapsed().as_secs() > 180 {
                return Err("Zeitlimit".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
            p.handle_pointer_speech(&c);
            p.tick_talk(&c)?;
        };
        println!("{} ms · {}", start.elapsed().as_millis(), answer.0);
        if n == 0 {
            assert_ne!(p.book.volumes.furniture[slot], fixed[slot]);
            assert_eq!(p.book.walls[&9].core, 250.);
            assert_eq!(p.book.feet[&9], crate::platte::boden::Foot::Tragabsicht);
            let door = p
                .book
                .plan(&p.doc, 9)
                .items
                .iter()
                .find(|i| i.host == 9 && i.kind == Kind::Door)
                .ok_or("Tür fehlt")?;
            assert!((door.a.dist(door.b) - 0.9).abs() < 1e-8);
            assert!(((door.a + door.b) * 0.5).dist(middle) < 1e-8);
            assert!(p.live.talk.undo.last().unwrap().report.is_some());
        } else {
            assert!(answer.0.contains("3 ripiani") && answer.0.contains("480 mm"));
        }
        assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
    }
    if astra {
        let logs = p
            .live
            .talk
            .log
            .iter()
            .filter(|s| s.contains("Tokens"))
            .collect::<Vec<_>>();
        for line in &logs {
            println!("{line}")
        }
        assert_eq!(logs.len(), 2);
    }
    p.undo_wall_step(9)?;
    assert_eq!(p.book.plan(&p.doc, 9), &eg);
    let kept = say(&mut p, &c, WIDTH)?;
    assert!(kept.contains("3 Regalböden") && kept.contains("fest 480 mm"));
    p.undo_package()?;
    assert_eq!(p.book.volumes.furniture, fixed);
    p.undo_package()?;
    assert_eq!(p.book.volumes.furniture, original);
    assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
    Ok(())
}

#[test]
fn schrank_wandregal_beide_reihenfolgen() -> R<()> {
    let c = Context::default();
    for wall_first in [true, false] {
        let mut p = demo(&c)?;
        let original = p.book.volumes.furniture.clone();
        let eg = p.doc.clone();
        let name = say(&mut p, &c, START)?;
        assert!(name.contains("fest 480 mm"), "{name}");
        let fixed = p.book.volumes.furniture.clone();
        let slot = original
            .iter()
            .zip(&fixed)
            .position(|(a, b)| a != b)
            .unwrap();
        p.live.target = Some(Target::read(&p, 9)?);
        draw(&mut p);
        let upper = (p.doc.clone(), p.sel, p.anchor);
        let changed = say(&mut p, &c, WALL)?;
        assert!(changed.contains("Möbel verschoben"), "{changed}");
        let moved = p.book.volumes.furniture.clone();
        assert_ne!(fixed[slot], moved[slot]);
        assert_eq!(p.book.walls[&9].core, 250.);
        assert!(say(&mut p, &c, WIDTH)?.contains("fest 480 mm"));
        let next = say(&mut p, &c, MORE)?;
        assert!(
            next.contains("3 ripiani") && next.contains("480 mm"),
            "{next}"
        );
        let edited = p.book.volumes.furniture.clone();
        assert_ne!(moved[slot], edited[slot]);
        assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
        if wall_first {
            // Der ältere Wandschritt darf keine jüngeren Fächer löschen.
            say(&mut p, &c, "Letzter KI-Schritt an Wand 9 zurück.")?;
            assert_eq!(p.book.plan(&p.doc, 9), &eg);
            let result = say(&mut p, &c, WIDTH)?;
            assert!(
                result.contains("3 Regalböden") && result.contains("fest 480 mm"),
                "{result}"
            );
            say(&mut p, &c, "Schrank zurück.")?;
            assert_eq!(p.book.volumes.furniture, fixed);
            p.undo_package()?;
        } else {
            say(&mut p, &c, "Annulla modifica mobile.")?;
            assert_eq!(p.book.volumes.furniture, moved);
            // Jetzt liegt der Wandschritt zwischen der Originalteilung
            // und ihrer Rücknahme. Das Regal muss am neuen Ort bleiben.
            say(&mut p, &c, "Schrank zurück.")?;
            let result = say(&mut p, &c, WIDTH)?;
            assert!(result.contains("Breite automatisch"), "{result}");
            assert_ne!(p.book.volumes.furniture[slot], original[slot]);
            assert_eq!(p.book.walls[&9].core, 250.);
            p.undo_package()?;
        }
        assert_eq!(p.book.volumes.furniture, original);
        assert_eq!(p.book.plan(&p.doc, 9), &eg);
        assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
        assert!(p.cabinet_step().is_none());
        assert!(p.live.talk.undo.is_empty());
    }
    Ok(())
}

#[test]
fn schrank_wandregal_fremdaenderung_bleibt_konflikt() -> R<()> {
    let c = Context::default();
    let mut p = demo(&c)?;
    let base = p.book.volumes.furniture.clone();
    say(&mut p, &c, START)?;
    let slot = base
        .iter()
        .zip(&p.book.volumes.furniture)
        .position(|(a, b)| a != b)
        .unwrap();
    let Some(schrank::Task::Agent(stale)) = p.cabinet_task(MORE, true) else {
        panic!()
    };
    say(&mut p, &c, "Regal im EG Spalte zwei Maße?")?;
    p.live.target = Some(Target::read(&p, 9)?);
    draw(&mut p);
    say(&mut p, &c, WALL)?;
    assert!(stale
        .apply(&mut p, schrank::Change::decode(r#"{"boeden":3}"#)?)
        .is_err());
    say(&mut p, &c, MORE)?;
    let unchanged = p.book.volumes.furniture.clone();
    p.book.volumes.furniture[slot].size[2] -= 0.01;
    let manual = p.book.volumes.furniture.clone();
    assert!(p.undo_wall_step(9).is_err());
    assert!(p.undo_cabinet(false).is_err());
    assert_eq!(manual, p.book.volumes.furniture);
    assert_eq!(p.book.walls[&9].core, 250.);
    p.book.volumes.furniture = unchanged;
    p.undo_wall_step(9)?;
    assert!(say(&mut p, &c, WIDTH)?.contains("3 Regalböden"));
    Ok(())
}
