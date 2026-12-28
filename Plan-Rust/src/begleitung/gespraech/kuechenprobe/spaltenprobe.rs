//! Synthetisches H1. Ein zweiter Auftrag geht schon während der ersten
//! Planung ein. Seine Adresse ergibt sich erst aus der ersten Änderung.
use super::*;

const COPY:&str="Dupliziere diese Spalte rechts und lichte Breite 48 cm und Anschlag links und drei Schubladen unten und Auszugsweg 75 Prozent.";
const FOLLOW: &str = "In questa colonna angolo di apertura a 60 gradi e quattro ripiani.";

#[test]
fn schrank_spaltenfolge_de_it() -> R<()> {
    sequence(false, Case::Columns)
}
#[cfg(windows)]
#[test]
#[ignore = "Verbraucht ChatGPT-Kontingent. Synthetisches H1, zwei serielle Aufträge mit je zwei parallelen Agentenrollen."]
fn schrank_spaltenfolge_astra_live() -> R<()> {
    sequence(true, Case::Columns)
}
#[test]
fn schrank_stellplatz_de_it() -> R<()> {
    sequence(false, Case::Placement)
}
#[cfg(windows)]
#[test]
#[ignore = "Verbraucht ChatGPT-Kontingent. Synthetisches H1, zwei serielle Aufträge mit je zwei parallelen Agentenrollen."]
fn schrank_stellplatz_astra_live() -> R<()> {
    sequence(true, Case::Placement)
}
#[test]
fn schrank_einzel_de_it() -> R<()> {
    sequence(false, Case::Parts)
}
#[cfg(windows)]
#[test]
#[ignore = "Zwei synthetische Aufträge mit paralleler Kontrolle über das in CAD gewählte ChatGPT-Konto."]
fn schrank_einzel_astra_live() -> R<()> {
    sequence(true, Case::Parts)
}
#[test]
fn schrank_platten_de_it() -> R<()> {
    sequence(false, Case::Boards)
}
#[cfg(windows)]
#[test]
#[ignore = "Zwei synthetische Plattenaufträge über das in CAD gewählte ChatGPT-Konto."]
fn schrank_platten_astra_live() -> R<()> {
    sequence(true, Case::Boards)
}
#[test]
fn schrank_werkstattkopie_de_it() -> R<()> {
    sequence(false, Case::Workshop)
}
#[cfg(windows)]
#[test]
#[ignore = "Zwei synthetische Werkstattaufträge über das in CAD gewählte ChatGPT-Konto."]
fn schrank_werkstattkopie_astra_live() -> R<()> {
    sequence(true, Case::Workshop)
}
#[test]
fn schrank_spiegel_de_it() -> R<()> {
    sequence(false, Case::Mirror)
}
#[cfg(windows)]
#[test]
#[ignore = "Zwei synthetische Spiegelungen über das in CAD gewählte ChatGPT-Konto."]
fn schrank_spiegel_astra_live() -> R<()> {
    sequence(true, Case::Mirror)
}
#[test]
fn schrank_vorbereitung_und_oeffnen_in_folge() -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    let original = p.book.volumes.furniture.clone();
    for line in [
        "Werkstattkopie vorbereiten.",
        "Per favore apri copia preparata.",
    ] {
        p.live.talk.submit(line.into());
    }
    p.tick_talk(&c)?;
    assert!(p.waiting_for_cut("Per favore apri copia preparata."));
    assert!(!p.waiting_for_cut("Spiegle diese Spalte"));
    assert!(!p.furnishing.open && p.live.talk.queue.len() == 1);
    let start = Instant::now();
    while !p.live.talk.queue.is_empty() {
        p.tick_talk(&c)?;
        if start.elapsed().as_secs() > 5 {
            return Err("Zeitlimit Öffnen".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(p.furnishing.open && !p.has_preparation());
    assert_eq!(p.book.volumes.furniture, original);
    Ok(())
}
#[test]
fn schrank_vorbereitung_og() -> R<()> {
    sequence(false, Case::Cut)
}
#[cfg(windows)]
#[test]
#[ignore = "Zwei synthetische Aufträge mit paralleler Kontrolle über das in CAD gewählte ChatGPT-Konto."]
fn schrank_vorbereitung_astra_live() -> R<()> {
    sequence(true, Case::Cut)
}
#[test]
fn schrank_rueckwand_og() -> R<()> {
    sequence(false, Case::Back)
}
#[cfg(windows)]
#[test]
#[ignore = "Zwei synthetische Aufträge mit paralleler Kontrolle über das in CAD gewählte ChatGPT-Konto."]
fn schrank_rueckwand_astra_live() -> R<()> {
    sequence(true, Case::Back)
}
#[test]
fn schrank_reihen_og() -> R<()> {
    sequence(false, Case::Rows)
}
#[cfg(windows)]
#[test]
#[ignore = "Zwei synthetische Aufträge mit paralleler Kontrolle über das in CAD gewählte ChatGPT-Konto."]
fn schrank_reihen_astra_live() -> R<()> {
    sequence(true, Case::Rows)
}
enum Case {
    Rows,
    Back,
    Cut,
    Mirror,
    Workshop,
    Boards,
    Columns,
    Placement,
    Parts,
}
#[cfg(windows)]
#[test]
#[ignore = "Lokale Spracherkennung mit synthetischen Stimmen DE und IT"]
fn schrank_einzel_audio() -> R<()> {
    row_audio(false)
}
#[cfg(windows)]
#[test]
#[ignore = "Lokale Spracherkennung mit synthetischen Stimmen DE und IT"]
fn schrank_reihen_audio() -> R<()> {
    row_audio(true)
}
#[cfg(windows)]
fn row_audio(copy: bool) -> R<()> {
    use std::time::Duration;
    let lines = if copy {
        [
            (false, "Kopiere diese Schublade nach oben."),
            (true, "Copia questo cassetto sopra."),
        ]
    } else {
        [
            (false, "Diese Schublade, Auszugsweg fünfzig Prozent."),
            (true, "Questo cassetto, estrazione al cinquanta percento."),
        ]
    };
    for (it, spoken) in lines {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.cabinet_perspective(it)?;
        let Some(schrank::Task::Done(setup)) =
            p.cabinet_task("In dieser Spalte drei Schubladen unten", false)
        else {
            panic!()
        };
        setup?;
        let before = p.book.volumes.furniture.clone();
        let wave = if it {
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
        let (text, marks) = input.hear(wave.clone(), &stop)?;
        println!("{text} · {marks:?}");
        let (_, aligned) = input.align_external(wave, spoken.into(), &stop, |_| {})?;
        assert_eq!(aligned.len(), 1);
        assert_eq!(marks.len(), 1);
        assert!(aligned[0].abs_diff(marks[0]) < 350 && marks[0] < 1800 && schrank::pointed(&text));
        let start = Instant::now() - Duration::from_secs(8);
        let time = start + Duration::from_millis(aligned[0].into());
        let second = p.drawer_pick(2).unwrap();
        let third = p.drawer_pick(3).unwrap();
        p.live.points.cabinets.record(time, Some(second));
        p.live
            .points
            .cabinets
            .record(time + Duration::from_millis(650), Some(third));
        p.perspective = false;
        draw(&mut p);
        let upper = (p.doc.clone(), p.sel, p.anchor);
        let (tx, rx) = mpsc::sync_channel(1);
        p.live
            .points
            .inbox
            .push_back((start, Auftrag::live(text, "schrank".into(), tx), marks));
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        let (_, reply) = rx.try_recv().map_err(|e| e.to_string())?;
        println!("{}", reply.0);
        assert!(reply.0.contains(if copy {
            if it {
                "Cassetto 2 · Copia sopra"
            } else {
                "Schublade 2 · Darüber kopieren"
            }
        } else if it {
            "Cassetto 2 Estrazione 50 %"
        } else {
            "Schublade 2 Auszug 50 %"
        }));
        assert_ne!(before, p.book.volumes.furniture);
        p.undo_cabinet(it)?;
        assert_eq!(before, p.book.volumes.furniture);
        assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
    }
    Ok(())
}
fn sequence(astra: bool, case: Case) -> R<()> {
    let movement = matches!(case, Case::Placement);
    let parts = matches!(case, Case::Parts);
    let boards = matches!(case, Case::Boards);
    let rear = matches!(case, Case::Back);
    let rows = matches!(case, Case::Rows);
    let cut = rear || matches!(case, Case::Cut);
    let workshop = cut || matches!(case, Case::Workshop);
    let mirror = matches!(case, Case::Mirror);
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    if parts || workshop || mirror || rows {
        let Some(schrank::Task::Done(r)) = p.cabinet_task(
            "In dieser Spalte vier Regalböden und drei Schubladen unten und Fuge 1 auf 160 mm",
            false,
        ) else {
            panic!()
        };
        r?;
    }
    if rear {
        let Some(schrank::Task::Done(r)) = p.cabinet_task(
            "Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm.",
            false,
        ) else {
            panic!()
        };
        r?;
    }
    if rows {
        for line in [
            "Schublade 2 Griff Knopf und Auszugsweg 45 Prozent",
            "Regalboden 3 Rücksprung 4 cm",
        ] {
            let Some(schrank::Task::Done(r)) = p.cabinet_task(line, false) else {
                panic!()
            };
            r?;
        }
    }
    let mut expected = Box::new(Plan::new(&c));
    expected.book = p.book.clone();
    expected.doc = p.doc.clone();
    let _ = expected.cabinet_task("Schrank im EG Schlafen eins Spalte zwei Aufteilung?", false);
    let mut history = vec![p.book.volumes.furniture.clone()];
    let mut reports = vec![];
    let commands = if rows {
        [
            "Kopiere die zweite Schublade nach oben.",
            "Il terzo ripiano inserisci sotto.",
        ]
    } else if rear {
        [
            "Teile die Rückwand für Garnica.",
            "Prepara copia in falegnameria con scocca Garnica e supporti mancanti Garnica e bordi a vista 1 mm.",
        ]
    } else if cut {
        [
            "Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm.",
            "Prepara copia in falegnameria con scocca Garnica e supporti mancanti Garnica e bordi a vista 1 mm.",
        ]
    } else if mirror {
        [
            "Dupliziere diese Spalte gespiegelt nach rechts und lichte Breite 360 mm.",
            "Specchia tutto l’armadio.",
        ]
    } else if workshop {
        [
            "Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm.",
            "Copia in falegnameria con scocca Garnica e bordi a vista 1 mm.",
        ]
    } else if boards {
        [
            "Plattenstärken Korpus 22 mm und Rückwand 8 mm.",
            "Spessori pannelli frontali 20 mm e ripiani 25 mm.",
        ]
    } else if parts {
        [
            "Die zweite Schublade Griff Knopf und Auszugsweg 45 Prozent.",
            "Il terzo ripiano arretramento di 4 cm.",
        ]
    } else if movement {
        [
            "Verschiebe den Sessel im EG Wohnen um 20 cm nach links.",
            "E ancora 90 gradi in senso orario.",
        ]
    } else {
        [COPY, FOLLOW]
    };
    for cmd in commands {
        let Some(schrank::Task::Done(r)) = expected.cabinet_task(cmd, false) else {
            panic!("Referenz fehlt: {cmd}")
        };
        let msg = r?;
        assert!(movement || boards || workshop || msg.contains('→'), "{msg}");
        reports.push(msg);
        let after = expected.book.volumes.furniture.clone();
        let before = history.last().unwrap();
        assert_eq!(before.len(), after.len());
        assert_eq!(
            before.iter().zip(&after).filter(|(l, r)| l != r).count(),
            usize::from(!workshop || history.len() == 1)
        );
        history.push(after);
    }
    if rows {
        assert!(
            reports[0].contains("4 Schubladen") && reports[0].contains("Darüber kopieren"),
            "{reports:?}"
        );
        assert!(
            reports[1].contains("5 ripiani") && reports[1].contains("Inserisci sotto"),
            "{reports:?}"
        );
    } else if mirror {
        assert!(
            reports[0].contains("Spiegelkopie rechts") && reports[0].contains("Spalte 3"),
            "{reports:?}"
        );
        assert!(
            reports[1].contains("Armadio specchiato") && reports[1].contains("Colonna 2"),
            "{reports:?}"
        );
    } else if cut {
        assert!(reports[1].contains("in preparazione"));
    } else if workshop {
        assert!(reports[0].contains("Korpus 22 mm"));
        assert!(
            reports[1].contains("36 pezzi")
                && reports[1].contains("Garnica")
                && reports[1].contains("Bordi a vista 1 mm")
        );
    } else if boards {
        assert!(reports[0].contains("Korpus 22 mm") && reports[0].contains("Rückwand 8 mm"));
        assert!(
            reports[1].contains("Scocca 22 mm")
                && reports[1].contains("Schienale 8 mm")
                && reports[1].contains("Frontali 20 mm")
                && reports[1].contains("Ripiani 25 mm")
        );
    } else if parts {
        assert!(reports[0].contains("Schublade 2 Auszug 45 % Knopf"));
        assert!(reports[1].contains("Ripiano 3 arretramento 40 mm"));
    } else if movement {
        assert!(reports[0].contains("200 mm links") && reports[1].contains("90 ° in senso orario"));
    } else {
        assert!(
            reports[0].contains("Kopie rechts")
                && reports[0].contains("Spalte 3")
                && reports[0].contains("Lichte Breite fest 480 mm")
                && reports[0].contains("75 %")
        );
        assert!(
            reports[1].contains("Colonna 3")
                && reports[1].contains("60°")
                && reports[1].contains("Larghezza netta fissa 480 mm")
                && reports[1].contains("4 ripiani")
        );
    }
    assert_eq!(p.book.volumes.furniture, history[0]);
    if astra {
        let account = p.konto.astra_account()?;
        println!(
            "H1 · CAD-Konto {} · 2 × Planung und Kontrolle",
            account.number()
        );
        p.live.talk.account = Some(account);
        p.live.talk.local = false;
    }
    p.live.talk.parallel = true;
    let mut receivers = Vec::new();
    for cmd in commands {
        let (tx, rx) = mpsc::sync_channel(1);
        p.live.points.inbox.push_back((
            Instant::now(),
            Auftrag::live(cmd.into(), "schrank".into(), tx),
            vec![],
        ));
        receivers.push(rx);
    }
    p.handle_pointer_speech(&c);
    assert_eq!(p.live.talk.queue.len(), 2);
    let start = Instant::now();
    p.tick_talk(&c)?;
    let running = |p: &Plan| {
        p.live
            .talk
            .job
            .as_ref()
            .is_some_and(|j| j.cabinet.is_some() && j.parallel)
    };
    if astra {
        assert!(running(&p));
        assert_eq!(p.book.volumes.furniture, history[0]);
    }
    p.perspective = false;
    draw(&mut p);
    assert_eq!(p.anchor, Some(Pt::new(2., 2.)));
    let upper = (p.doc.clone(), p.sel, p.anchor);
    assert!(upper.2.is_some());
    let mut last = start;
    for (i, rx) in receivers.into_iter().enumerate() {
        let reply = loop {
            match rx.try_recv() {
                Ok((_, msg)) => break msg,
                Err(mpsc::TryRecvError::Disconnected) => return Err("Rückmeldung fehlt.".into()),
                Err(mpsc::TryRecvError::Empty) => (),
            }
            if last.elapsed().as_secs() > 150 {
                return Err("Zeitlimit bei der Spaltenfolge.".into());
            }
            if astra {
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            p.tick_talk(&c)?;
        };
        let log = p
            .live
            .talk
            .log
            .iter()
            .rev()
            .find(|line| line.contains(&reply.0))
            .ok_or("Bericht fehlt.")?;
        println!("{} ms · {log}", last.elapsed().as_millis());
        last = Instant::now();
        if astra {
            assert!(
                log.starts_with("KI-Agent") && log.contains("Tokens") && !log.contains(" · 0 Tokens")
            );
            if i == 0 {
                assert!(running(&p));
            }
        }
        assert_eq!(reply.0, reports[i]);
        assert_eq!(p.book.volumes.furniture, history[i + 1]);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    assert!(p.live.talk.job.is_none() && p.live.talk.queue.is_empty());
    if cut {
        assert!(p.has_preparation() && !p.furnishing.open);
        p.place(Pt::new(4., 2.));
        assert_eq!(p.anchor, Some(Pt::new(4., 2.)));
        assert!(p.doc.items.len() > upper.0.items.len());
        let progress = (p.doc.clone(), p.sel, p.anchor);
        let start = Instant::now();
        let ready = loop {
            p.tick_talk(&c)?;
            if let Some(line) = p
                .live
                .talk
                .log
                .iter()
                .find(|line| line.contains("Taglio calcolato"))
            {
                break line.clone();
            }
            if start.elapsed().as_secs() > 5 {
                return Err(format!("Zuschnitt fehlt {:?}", p.live.talk.log));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        println!("{ready}");
        let pieces = if rear { "37 pezzi" } else { "36 pezzi" };
        for token in [pieces, "assegnati", "Garnica", "Bordi a vista 1 mm"] {
            assert!(ready.contains(token), "{ready}");
        }
        assert!(!p.furnishing.open);
        if rear {
            assert!(ready.contains("0 senza supporto · 0 fuori formato"));
            assert!(ready.contains("Garnica 30 assegnati"));
        } else {
            assert!(ready.contains("9 pannelli · 1 senza supporto · 0 fuori formato"));
            assert!(ready.contains("Garnica 28 assegnati"));
        }
        assert!(say(&mut p, &c, "Vorbereitete Kopie öffnen")?.contains(pieces));
        assert!(p.furnishing.open && !p.has_preparation());
        p.furnishing.open = false;
        say(&mut p, &c, "Möbel zurück.")?;
        assert_eq!(p.book.volumes.furniture, history[0]);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), progress);
        return Ok(());
    }
    if workshop {
        assert!(p.furnishing.open);
        p.furnishing.open = false;
        say(&mut p, &c, "Möbel zurück.")?;
        assert_eq!(p.book.volumes.furniture, history[0]);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
        return Ok(());
    }
    if !movement {
        assert!(say(&mut p, &c, "In dieser Spalte Freiraum?")?.contains("Keine Kollision"));
    }
    for (i, line) in [(1, "Annulla modifica mobile."), (0, "Möbel zurück.")] {
        say(&mut p, &c, line)?;
        assert_eq!(p.book.volumes.furniture, history[i]);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    Ok(())
}
