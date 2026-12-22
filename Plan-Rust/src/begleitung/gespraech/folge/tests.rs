use super::super::tests::{pending, response};
use super::*;
use std::time::Duration;

#[test]
fn fachfolge_desktop_entry() -> R<()> {
    for it in [false, true] {
        desktop_entry(it, false, false)?;
        desktop_entry(it, true, false)?;
        desktop_entry(it, true, true)?;
    }
    Ok(())
}

fn desktop_entry(it: bool, named: bool, kitchen: bool) -> R<()> {
    use eframe::egui::Event;
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(1024., 620.)] {
        let (c, mut p, id) = if kitchen {
            let c = Context::default();
            let mut p = Box::new(Plan::new(&c));
            p.furnished_sequence(it)?;
            let id = raumbezug::Pair::resolve(&p, &p.live.input)?.0.wall;
            (c, p, id)
        } else if named {
            design(it)?
        } else {
            setup(it)?
        };
        if kitchen {
            assert!(p.live.input.starts_with(&raumbezug::with_route(it)));
            assert!(p.live.input.contains("Garnica"));
        } else {
            assert_eq!(
                p.live.input,
                if named {
                    raumbezug::with_route(it)
                } else {
                    example(it).into()
                }
            );
        }
        assert_eq!(p.live.talk.italian, it);
        let send = if it { "Invia" } else { "Senden" };
        assert!(p.live.talk.undo.is_empty());
        let mut frame = |events| {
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
            let _ = frame(vec![]);
        }
        let pos = frame(vec![])
            .shapes
            .iter()
            .find_map(|s| {
                let Shape::Text(t) = &s.shape else {
                    return None;
                };
                let pos = t.pos + t.galley.size() * 0.5;
                (t.galley.text() == send && s.clip_rect.contains(pos)).then_some(pos)
            })
            .unwrap_or_else(|| panic!("{send} fehlt bei {size:?}"));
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
        assert!(p.live.input.is_empty() && p.live.mic.is_none());
        wait(&c, &mut p)?;
        if named {
            inspect_design(&p, id)?;
            if kitchen {
                assert_eq!(p.kitchen_step().map(|(_, n)| n), Some(3));
            }
        } else {
            inspect(&p, id)?;
        }
    }
    Ok(())
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 + KI-Agent · API und Kontingent, ausschließlich synthetische Sprache und Geometrie"]
fn fachfolge_astra_live() -> R<()> {
    test_live(false, false)
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 + KI-Agent · API und Kontingent, ausschließlich synthetische Sprache und Geometrie"]
fn fachfolge_astra_live_it() -> R<()> {
    test_live(true, false)
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 + KI-Agent · API und Kontingent, ausschließlich synthetischer H1-Entwurf"]
fn fachfolge_design_live() -> R<()> {
    test_live(false, true)
}

#[cfg(windows)]
fn spoken_result(text: &str, it: bool) -> bool {
    verified_speech(text, it, false)
}

#[cfg(windows)]
fn verified_speech(text: &str, it: bool, named: bool) -> bool {
    let s = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| s.contains(w));
    liveaudio::warning_received(&s, it)
        && if it {
            has(&[
                "250",
                "duecentocinquanta",
                "venticinque centimetri",
                "25 cm",
            ]) && has(&["900", "novecento", "novanta centimetri", "90 cm"])
                && has(&["luce", "lampada"])
                && s.contains("spostat")
                && s.contains("foro")
                && has(&["aperta", "in attesa", "pendente", "da approvare"])
                && has(&["registrat", "già presentat", "già inserit", "già apert"])
                && !has(&["serve ancora la richiesta", "da registrare"])
                && has(&[
                    "nessun taglio",
                    "non autorizzat",
                    "non è autorizzat",
                    "non approvat",
                ])
        } else {
            has(&[
                "250",
                "zweihundertfünfzig",
                "fünfundzwanzig zentimeter",
                "25 cm",
            ]) && has(&["900", "neunhundert", "neunzig zentimeter", "90 cm"])
                && (if named {
                    !s.contains("leuchte")
                        && s.contains("leitung")
                        && s.contains("neben")
                        && s.contains("sturz")
                        && has(&["verlegt", "umgelegt"])
                } else {
                    s.contains("leuchte") && has(&["versetzt", "verschoben"])
                })
                && s.contains("durchbruch")
                && has(&["offen", "aussteh"])
                && has(&["erfasst", "angelegt", "registriert", "liegt vor"])
                && has(&["kein ausschnitt", "keine freigabe", "nicht freigegeben"])
        }
}

#[cfg(windows)]
#[test]
fn fachfolge_speech_cannot_invent_missing_request() {
    let report="Nucleo 250 millimetri. Porta centrale 900 millimetri. Portata non verificata. Punto luce spostato.";
    let missing =
        format!("{report} Serve ancora la richiesta di foro e non è autorizzato alcun taglio.");
    assert!(!spoken_result(&missing, true));
    let spoken = format!("{report}{}", fach::Requests::open_note(true));
    assert!(spoken_result(&spoken, true));
    for wrong in [
        spoken.replace("900", "950"),
        spoken.replace("Nessun taglio autorizzato", "Taglio autorizzato"),
        spoken.replace("non verificata", "verificata"),
    ] {
        assert!(!spoken_result(&wrong, true));
    }
}

#[cfg(windows)]
fn test_live(it: bool, named: bool) -> R<()> {
    let (c, mut p, id) = if named { design(it)? } else { setup(it)? };
    p.live.input.clear();
    p.live.talk.local = false;
    p.live.talk.parallel = true;
    p.live.talk.account = Some(p.konto.astra_account()?);
    let before = p.doc.clone();
    let mut align = crate::sprache::Dialog::start(Default::default(), it, true)?;
    let (started, clock) = mpsc::channel();
    let (job, work) = mpsc::channel();
    let (feedback, reply) = mpsc::sync_channel(1);
    let audio = if named {
        zeigen::test_speech_sample("Mach aus der Wand zwischen Küche und Wohnen im Erdgeschoss eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter und prüfe den Anschluss an die Decke und dann verlege die Leitung neben den Sturz.")
    } else if it {
        zeigen::test_speech_it("Trasforma questa parete in una parete interna portante in laterizio da venticinque centimetri e porta centrale da novanta centimetri e verifica i raccordi della parete e poi sposta la lampada e le linee elettriche.")
    } else {
        zeigen::test_speech_sample("Mach aus dieser Wand eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter und prüfe den Anschluss an die Decke und dann lege die Leitungen um und versetze die Leuchte.")
    };
    let worker = std::thread::spawn(move || {
        let verify = |text: &str| verified_speech(text, it, named);
        liveaudio::run_probe(
            audio,
            it,
            Some(started),
            None,
            None,
            Some(&verify),
            Some((job, reply)),
        )
    });
    let run = || -> R<()> {
        let at = clock
            .recv_timeout(Duration::from_secs(40))
            .map_err(|_| "Live nicht bereit")?;
        while !named && at.elapsed().as_secs() < 3 {
            p.sample_pointer(Some(id), Pt::new(3., 1.5), true);
            std::thread::sleep(Duration::from_millis(40));
        }
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.));
        p.place(Pt::new(2., 2.));
        let ((start, text, wav), key) = work
            .recv_timeout(Duration::from_secs(55))
            .map_err(|_| "Keine Übergabe")?;
        let (line, marks) = align.align_external(wav, text, &AtomicBool::new(false), |_| {})?;
        println!("Zeitmarken {marks:?} · {line}");
        let command = if named {
            let (pair, command) = raumbezug::Pair::resolve(&p, &line)?;
            if pair.wall != id {
                return Err("Falsche Raumgrenze".into());
            }
            command
        } else {
            line.clone()
        };
        let prefix = assembly(&command, it)?.ok_or("Elektroauftrag fehlt")?;
        assert_eq!(
            prefix.follow,
            if named {
                Follow::BesideLintel(None)
            } else {
                Follow::CoordinateLight
            }
        );
        let expected = direkt::parse(&prefix.wall, it)?.action;
        if expected.kern_mm != Some(250) || expected.tuer_mm != Some(900) || !expected.tragend {
            return Err("Unerwarteter Wandauftrag".into());
        }
        let order = Auftrag::live(line, key, feedback);
        p.live.points.inbox.push_back((start, order, marks));
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        if !p.live.talk.job.as_ref().is_some_and(|job| job.parallel) {
            return Err("Parallele Kontrolle fehlt".into());
        }
        p.place(Pt::new(3., 2.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        wait(&c, &mut p)?;
        for line in &p.live.talk.log {
            if line.contains("Tokens") {
                println!("{}", line.rsplit('·').next().unwrap());
            }
        }
        if named {
            inspect_design(&p, id)?;
        } else {
            inspect(&p, id)?;
        }
        for _ in 0..if named { 2 } else { 4 } {
            p.undo_package()?;
        }
        assert_eq!(p.book.plan(&p.doc, id), &before);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
        Ok(())
    };
    let outcome = run();
    let voice = worker.join().map_err(|_| "Sprachantwort unvollständig")?;
    outcome?;
    voice?;
    Ok(())
}

const IT: &str = EXAMPLE_IT;
const DE:&str="Mach aus dieser Wand eine tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm und prüfe den Anschluss an die Decke und arbeite die Details aus. Dann lege die Leitungen um und versetze die Leuchte.";
const REPLY: &str = r#"{"antwort":"Wand","innenwand":true,"spiegeln":false,"material":true,"ziegel":true,"kern_mm":250,"tuer_mm":900,"tragend":true,"anschluss":true}"#;

fn setup(it: bool) -> R<(Context, Box<Plan>, u32)> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.sequence_case(it)?;
    let id = p.live.target.as_ref().unwrap().base.wall;
    Ok((c, p, id))
}

fn design(it: bool) -> R<(Context, Box<Plan>, u32)> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.coordinated_design_case(it)?;
    let id = raumbezug::Pair::resolve(&p, &p.live.input)?.0.wall;
    Ok((c, p, id))
}

fn wait(c: &Context, p: &mut Plan) -> R<()> {
    let begin = Instant::now();
    while p.has_series() || p.live.talk.job.is_some() {
        p.tick_talk(c)?;
        if begin.elapsed().as_secs() > 60 {
            return Err("Zeitlimit Abfolge".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

fn inspect(p: &Plan, id: u32) -> R<()> {
    assert_eq!(p.live.talk.undo.len(), 1);
    let links = p
        .live
        .talk
        .routes
        .iter()
        .map(|r| r.link)
        .collect::<Vec<_>>();
    assert_eq!(
        links,
        [140, 143, 30],
        "{} {:?}",
        p.live.error,
        p.live.talk.log
    );
    inspect_saved(p, id)
}

fn inspect_design(p: &Plan, id: u32) -> R<()> {
    let t = &p.live.talk;
    assert_eq!(t.undo.len(), 1);
    assert_eq!(
        t.routes.len(),
        1,
        "{} {:?} {:?}",
        p.live.error,
        t.log,
        t.readback()
    );
    assert_eq!(p.book.rooms.linked_labels().count(), 6);
    assert_eq!(p.book.rooms.pending(), 0);
    let reply = t.readback().unwrap();
    assert!(
        reply.contains(fach::Requests::open_note(t.italian)),
        "{reply}"
    );
    assert!(!reply.contains("Leuchte") && !reply.contains("punto luce"));
    let d = &t.routes[0];
    assert!((d.before - 1.4).abs() < 0.00001 && d.after > d.before);
    let req = p.book.network.requests()[0]
        .wall_request(&p.doc, &p.book)
        .unwrap();
    assert_eq!((req.wall, req.floor), (id, 1));
    let gap = req.adjacent_edge(&p.doc, &p.book).unwrap().abs() - req.size[0] * 0.0005;
    assert!((gap - 0.05).abs() < 1e-6);
    let eg = p.book.plan(&p.doc, id);
    let wall = eg.items.iter().find(|i| i.id == id).unwrap();
    let shift = (req.station - wall.a.dist(wall.b) * 0.5).abs();
    assert!(shift >= 0.6 + req.size[0] * 0.0005 - 1e-6);
    println!(
        "Wand #{id} · Achsabstand {shift:.3} m · {:.3} → {:.3} m · {reply}",
        d.before, d.after
    );
    inspect_saved(p, id)
}

fn inspect_saved(p: &Plan, id: u32) -> R<()> {
    let (_, r) = p.live.talk.inspection.as_ref().unwrap();
    assert_eq!((r.header_hits.count, r.network.count), (0, 0));
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let file =
        std::env::temp_dir().join(format!("kionov-serie-{}-{nonce}.kplan", std::process::id()));
    assert!(!file.exists());
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (doc, book, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).map_err(|e| e.to_string())?;
    assert_eq!(book.network, p.book.network);
    assert_eq!(book.volumes.furniture, p.book.volumes.furniture);
    let eg = book.plan(&doc, id);
    let wall = eg.items.iter().find(|i| i.id == id).unwrap();
    let door = eg
        .items
        .iter()
        .find(|i| i.host == id && i.kind == Kind::Door)
        .unwrap();
    assert_eq!(book.walls[&id].core, 250.);
    assert_eq!(book.feet[&id], crate::platte::boden::Foot::Tragabsicht);
    assert!((wall.thick - 0.28).abs() < 1e-8);
    assert!((door.a.dist(door.b) - 0.9).abs() < 1e-8);
    assert!(((door.a + door.b) * 0.5).dist((wall.a + wall.b) * 0.5) < 1e-8);
    assert_eq!(crate::schichten::stuerze(eg, &book, wall, &[door]).len(), 1);
    assert_eq!(book.network.requests().len(), 1);
    assert!(book.network.requests()[0]
        .wall_request(&doc, &book)
        .is_some());
    Ok(())
}

#[test]
#[cfg(windows)]
#[ignore = "Lokale synthetische Aufnahme und Whisper. Keine Audioausgabe, kein Konto."]
fn fachfolge_werkstatt_sprache() -> R<()> {
    voice_joinery(false)
}

#[test]
#[cfg(windows)]
#[ignore = "Lokale Audioprobe DE/IT, parallele KI-Auswertung nur des synthetischen Wandteils"]
fn fachfolge_werkstatt_whisper_astra() -> R<()> {
    voice_joinery(true)
}

#[cfg(windows)]
fn voice_joinery(online: bool) -> R<()> {
    for it in [false, true] {
        let (c, mut p, id) = design(it)?;
        p.furnish_floor(it)?;
        let sample = |s: &str| {
            if it {
                zeigen::test_speech_it(s)
            } else {
                zeigen::test_speech_sample(s)
            }
        };
        let spoken = if it {
            "Trasforma la parete tra cucina e soggiorno al piano terra in una parete interna portante in laterizio da venticinque centimetri e porta centrale da novanta centimetri e verifica il raccordo della parete. Poi sposta la linea accanto all'architrave. Poi cucina al piano terra modulo tre con quattro cassetti in legno."
        } else {
            "Mach aus der Wand zwischen Küche und Wohnen im Erdgeschoss eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter und prüfe den Anschluss an die Decke. Dann verlege die Leitung neben den Sturz. Danach Küche im Erdgeschoss Modul drei mit vier Holzschubladen."
        };
        let wav = sample(spoken);
        let profile=crate::sprache::Preparation::default().for_book(&p.book);
        let mut engine = crate::sprache::Dialog::start(profile, it, false)?;
        let (text, marks) = engine.hear(wav.clone(), &std::sync::atomic::AtomicBool::new(false))?;
        println!("Whisper {text}");
        if online {
            let (pair, action) = raumbezug::Pair::resolve(&p, &text)?;
            assert_eq!(pair.wall, id);
            assert_eq!(
                pair.kitchen.as_ref().unwrap().name(),
                if it { "Cucina M03" } else { "Küche M03" }
            );
            let expected = assembly(&raumbezug::Pair::resolve(&p, &p.live.input)?.1, it)?.unwrap();
            let decoded = assembly(&action, it)?.unwrap();
            assert_eq!(expected.follow, decoded.follow);
            assert_eq!(
                direkt::parse(&expected.wall, it)?.action,
                direkt::parse(&decoded.wall, it)?.action
            );
            let account = p.konto.astra_account()?;
            println!("KI-Agent · CAD-Konto {}", account.number());
            p.live.talk.account = Some(account);
            p.live.talk.local = false;
            p.live.talk.parallel = true;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        p.live.points.inbox.push_back((
            Instant::now(),
            Auftrag::live(text, "h1-voice".into(), tx),
            marks,
        ));
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.));
        p.place(Pt::new(2., 2.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        if online {
            assert!(p.live.talk.job.as_ref().is_some_and(|j| j.parallel));
            assert!(rx.try_recv().is_err());
        }
        wait(&c, &mut p)?;
        let (_, reply) = rx
            .try_recv()
            .map_err(|e| format!("{e} {:?}", p.live.talk.log))?;
        inspect_design(&p, id)?;
        assert_eq!(p.kitchen_step().map(|(_, n)| n), Some(3));
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
        assert!(reply.0.contains("46"));
        if online {
            let line = p
                .live
                .talk
                .log
                .iter()
                .find(|line| line.contains("Tokens"))
                .unwrap();
            println!("KI-Agent · {}", line.rsplit('·').next().unwrap());
        }
        let answer = sample(&reply.0);
        if let Some(dir) = std::env::var_os("KIONOV_ENT01_AUDIO_DIR") {
            let lang = match (it, online) {
                (true, true) => "it-astra",
                (false, true) => "de-astra",
                (true, false) => "it",
                (false, false) => "de",
            };
            for (name, bytes) in [("Auftrag", wav), ("Ergebnis", answer)] {
                std::fs::write(
                    std::path::Path::new(&dir).join(format!("Folge-{lang}-{name}.wav")),
                    bytes,
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}
#[test]
fn fachfolge_werkstatt_de_it() -> R<()> {
    for it in [false, true] {
        complete_joinery(it, false)?;
    }
    Ok(())
}
#[test]
#[ignore = "Zwei KI-Antworten zum synthetischen Wandteil über das gewählte CAD-Konto"]
fn fachfolge_werkstatt_astra() -> R<()> {
    complete_joinery(false, true)
}

fn complete_joinery(it: bool, online: bool) -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furnished_sequence(it)?;
    let before = (
        p.doc.clone(),
        p.book.volumes.furniture.clone(),
        p.book.site.clone(),
    );
    let (pair, s) = raumbezug::Pair::resolve(&p, &p.live.input)?;
    let id = pair.wall;
    let wall = assembly(&s, it)?.unwrap().wall;
    for word in [
        "küche", "cucina", "garnica", "wisa", "u702", "modul", "leitung", "linea",
    ] {
        assert!(!wall.contains(word));
    }
    if online {
        let account = p.konto.astra_account()?;
        println!("Gewähltes CAD-Konto {}", account.number());
        p.live.talk.account = Some(account);
        p.live.talk.local = false;
        p.live.talk.parallel = true;
    }
    let (tx, rx) = mpsc::sync_channel(2);
    let order = Auftrag::live(std::mem::take(&mut p.live.input), "werkstatt".into(), tx);
    p.live
        .points
        .inbox
        .push_back((Instant::now(), order, vec![]));
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(1., 1.));
    p.place(Pt::new(2., 2.));
    p.handle_pointer_speech(&c);
    p.tick_talk(&c)?;
    if online {
        assert!(p.live.talk.job.as_ref().is_some_and(|j| j.parallel));
    } else {
        assert!(p.has_series());
        assert!(p.live.talk.queue.front().unwrap().contains("M03"));
        p.live.talk.hold();
        p.live.talk.resume();
    }
    assert!(rx.try_recv().is_err());
    p.place(Pt::new(3., 2.));
    let upper = (p.doc.clone(), p.sel, p.anchor);
    wait(&c, &mut p)?;
    let (key, answer) = rx
        .try_recv()
        .map_err(|e| format!("{e} {:?}", p.live.talk.log))?;
    assert_eq!(key, "werkstatt");
    assert!(rx.try_recv().is_err());
    assert_eq!(Some(answer.0.clone()), p.live.talk.readback());
    assert!(
        answer.0.contains("WISA") && answer.0.contains("Garnica") && answer.0.contains("450"),
        "{}",
        answer.0
    );
    inspect_design(&p, id)?;
    let wood = serde_json::to_string(&p.book.volumes.furniture).unwrap();
    assert_eq!(wood.matches("WISA-Birch Premium").count(), 16);
    assert_eq!(wood.matches("Garnica Efficiency Poplar").count(), 4);
    if online {
        assert!(p.live.talk.log.iter().any(|s| s.contains("Tokens")));
    }
    p.live.talk.submit(
        if it {
            "E nello stesso modulo misure interne?"
        } else {
            "Und dort wie viel Stauraum?"
        }
        .into(),
    );
    p.tick_talk(&c)?;
    assert!(p.live.talk.readback().unwrap().contains("194,0"));
    let network = p.book.network.clone();
    let current = p.book.plan(&p.doc, id).clone();
    p.undo_package()?;
    assert!(p.kitchen_step().is_none());
    assert_eq!(network, p.book.network);
    assert_eq!(&current, p.book.plan(&p.doc, id));
    p.undo_package()?;
    assert!(p.book.network.requests().is_empty());
    p.undo_package()?;
    assert_eq!(p.book.plan(&p.doc, id), &before.0);
    assert_eq!(p.book.volumes.furniture, before.1);
    assert_eq!(p.book.site, before.2);
    assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    Ok(())
}

#[test]
fn fachfolge_werkstatt_konflikte() -> R<()> {
    for bad in [
        "Boden WISA-Birch Premium 8 mm",
        "nicht vier Auszüge",
        "vier Holzschubkästen und Modul vier zwei Auszüge",
        "nur Fronten und 85 mm",
    ] {
        let (c, mut p, _) = design(false)?;
        p.furnish_floor(false)?;
        let before = (
            p.doc.clone(),
            p.book.volumes.furniture.clone(),
            p.book.network.clone(),
        );
        p.live.talk.submit(format!(
            "{}, danach Küche im EG Modul drei {bad}",
            p.live.input
        ));
        assert!(p.tick_talk(&c).is_err(), "{bad}");
        assert_eq!(
            (
                p.doc.clone(),
                p.book.volumes.furniture.clone(),
                p.book.network.clone()
            ),
            before
        );
    }
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furnished_sequence(false)?;
    p.live.talk.submit(std::mem::take(&mut p.live.input));
    p.tick_talk(&c)?;
    assert!(p.has_series());
    let change = p.kitchen_task("Küche im EG Modul drei zwei Auszüge", false);
    assert!(matches!(change, Some(kueche::Task::Done(Ok(_)))));
    let manual = p.book.volumes.furniture.clone();
    wait(&c, &mut p)?;
    assert_eq!(manual, p.book.volumes.furniture);
    assert!(p.live.talk.routes.is_empty());
    assert!(p
        .live
        .talk
        .readback()
        .unwrap()
        .contains("Küche unverändert"));
    Ok(())
}

#[test]
fn fachfolge_h1_kueche_wand_leitung_og() -> R<()> {
    for it in [false, true] {
        let (c, mut p, id) = design(it)?;
        p.furnish_floor(it)?;
        let old = p.book.volumes.furniture.clone();
        let line = std::mem::take(&mut p.live.input);
        p.live.talk.submit(line);
        p.tick_talk(&c)?;
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.));
        p.place(Pt::new(2., 2.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        wait(&c, &mut p)?;
        inspect_design(&p, id)?;
        let wall = p.book.plan(&p.doc, id).clone();
        let network = p.book.network.clone();
        let fitted = p.book.volumes.furniture.clone();
        assert_eq!(old.len(), fitted.len());
        let (tx, rx) = mpsc::sync_channel(1);
        let order = if it {
            "Cucina al piano terra modulo tre con quattro cassetti in legno e profondità cassetti 45 cm e frontale U702"
        } else {
            "Küche im EG Modul drei mit vier Holzschubkästen und Kastentiefe 450 mm und Front U702"
        };
        p.live.points.inbox.push_back((
            Instant::now(),
            Auftrag::live(order.into(), "h1-m03".into(), tx),
            vec![],
        ));
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        let (_, reply) = rx.try_recv().map_err(|e| e.to_string())?;
        println!("{}", reply.0);
        assert!(reply.0.contains("25 → 46"));
        assert_eq!(
            p.book
                .volumes
                .furniture
                .iter()
                .zip(&fitted)
                .filter(|(a, b)| a != b)
                .count(),
            1
        );
        inspect_saved(&p, id)?;
        p.live.talk.submit(
            if it {
                "Annulla modifica cucina"
            } else {
                "Küche zurück"
            }
            .into(),
        );
        p.tick_talk(&c)?;
        assert_eq!(p.book.volumes.furniture, fitted);
        assert_eq!(p.book.plan(&p.doc, id), &wall);
        assert_eq!(p.book.network, network);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    Ok(())
}

#[test]
fn fachfolge_design_room_to_route_while_drawing() -> R<()> {
    for it in [false, true] {
        let (c, mut p, id) = design(it)?;
        let before = (p.doc.clone(), p.book.site.clone(), p.book.network.clone());
        let (tx, rx) = mpsc::sync_channel(2);
        let order = Auftrag::live(std::mem::take(&mut p.live.input), "h1".into(), tx);
        p.live.talk.local = false;
        p.live.talk.parallel = true;
        p.live
            .points
            .inbox
            .push_back((Instant::now(), order, vec![]));
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.));
        p.place(Pt::new(2., 2.));
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        let head = p.live.talk.queue.front().unwrap();
        let wall = assembly(head, it)?.unwrap().wall;
        for forbidden in ["küche", "cucina", "wohnen", "soggiorno", "leitung", "linea"] {
            assert!(!wall.contains(forbidden));
        }
        let replies = pending(&mut p);
        replies.send((1, response(REPLY))).unwrap();
        p.tick_talk(&c)?;
        assert!(p.live.talk.undo.is_empty());
        p.place(Pt::new(3., 2.));
        replies.send((0, response(REPLY))).unwrap();
        p.tick_talk(&c)?;
        assert!(p.has_series() && p.live.talk.route.is_some());
        assert!(rx.try_recv().is_err());
        p.live.talk.hold();
        p.place(Pt::new(4., 2.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        p.live.talk.resume();
        wait(&c, &mut p)?;
        inspect_design(&p, id)?;
        let (k, r) = rx.try_recv().unwrap();
        assert_eq!(k, "h1");
        assert_eq!(r.0, p.live.talk.readback().unwrap());
        assert!(rx.try_recv().is_err());
        p.undo_package()?;
        assert!(p.book.network.requests().is_empty());
        assert_eq!(
            p.live.talk.inspection.as_ref().unwrap().1.header_hits.count,
            1
        );
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc, id), &before.0);
        assert_eq!(p.book.site, before.1);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
        let mut old = serde_json::to_value(before.2).unwrap();
        let mut now = serde_json::to_value(&p.book.network).unwrap();
        for net in [&mut old, &mut now] {
            net.as_object_mut().unwrap().remove("counter");
        }
        assert_eq!(old, now);
    }
    Ok(())
}

#[test]
fn fachfolge_gap_at_wall_is_measured_and_refreshed() -> R<()> {
    for it in [true, false] {
        let (c, mut p, id) = design(it)?;
        p.live.talk.submit(std::mem::take(&mut p.live.input));
        p.tick_talk(&c)?;
        wait(&c, &mut p)?;
        let ticket = p.book.network.requests()[0].clone();
        let ask = if it {
            "Quanto dista il foro dall’architrave?"
        } else {
            "Wie weit ist der Durchbruch vom Sturz entfernt?"
        };
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        let (tx, rx) = mpsc::sync_channel(2);
        for stale in [false, true] {
            if stale {
                p.live.talk.submit("Mach die Tür 120 cm breit".into());
                p.tick_talk(&c)?;
                assert!(ticket.wall_request(&p.doc, &p.book).is_none());
            }
            let before = (p.doc.clone(), p.book.clone());
            p.live.points.inbox.push_back((
                Instant::now(),
                Auftrag::live(ask.into(), "gap".into(), tx.clone()),
                vec![],
            ));
            p.handle_pointer_speech(&c);
            p.tick_talk(&c)?;
            let (key, answer) = rx
                .try_recv()
                .map_err(|_| "Antwort zum Sturzabstand fehlt")?;
            assert_eq!(key, "gap");
            let value = if it { "50 millimetri" } else { "50 Millimeter" };
            let tag = if it {
                "Architrave · 50 mm"
            } else {
                "Sturz · 50 mm"
            };
            assert!(
                !answer.0.contains('#')
                    && !answer.0.contains(&format!("Wand {id}"))
                    && !answer.0.contains(&format!("parete {id}"))
            );
            if stale {
                assert_eq!(answer.0, durchbruch::stale(it));
            } else {
                assert!(
                    answer.0.contains(value)
                        && answer.0.contains(if it {
                            "Nessun taglio"
                        } else {
                            "Kein Ausschnitt"
                        }),
                    "{answer:?}"
                );
            }
            for size in [vec2(1440., 900.), vec2(1024., 620.)] {
                for _ in 0..3 {
                    let _ = c.run(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ctx| p.ui(ctx),
                    );
                }
                let out = c.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| p.ui(ctx),
                );
                let found=out.shapes.iter().any(|s|matches!(&s.shape,Shape::Text(t) if t.galley.text()==tag && s.clip_rect.contains(t.pos+t.galley.size()*0.5)));
                assert_eq!(found, !stale, "{tag} {size:?}");
            }
            assert_eq!(before, (p.doc.clone(), p.book.clone()));
            assert_eq!(upper, (p.doc.clone(), p.sel, p.anchor));
        }
    }
    Ok(())
}

#[test]
fn fachfolge_design_two_cables_need_explicit_scope() -> R<()> {
    for (it, compound) in [(true, true), (false, false)] {
        let (c, mut p, id) = design(it)?;
        let w = p.doc.items.iter().find(|i| i.id == id).unwrap();
        let u = (w.b - w.a) * (1. / w.a.dist(w.b));
        let v = Pt::new(-u.y, u.x) * 0.7;
        let at = (w.a + w.b) * 0.5 - u * 0.55;
        crate::netze::sample_crossing(&mut p.book, 1, at - v, at + v, 2.2)?;
        let network = p.book.network.clone();
        let mut line = std::mem::take(&mut p.live.input);
        line = if it {
            line.replace("la linea", "tutte le linee")
        } else {
            line.replace("die Leitung", "die Leitungen")
        };
        p.live.talk.submit(line);
        p.tick_talk(&c)?;
        if !compound {
            assert!(p.live.talk.routes.is_empty() && !p.has_series());
            assert_eq!(p.book.network, network);
            assert_eq!(p.live.talk.undo.len(), 1);
            p.live
                .talk
                .submit("Verlege alle Leitungen neben den Sturz".into());
            p.tick_talk(&c)?;
        }
        assert!(p.has_series());
        wait(&c, &mut p)?;
        assert_eq!(
            p.live.talk.routes.len(),
            2,
            "{} {:?}",
            p.live.error,
            p.live.talk.log
        );
        let tickets = p.book.network.requests();
        assert_eq!(tickets.len(), 2);
        let a = tickets[0].wall_request(&p.doc, &p.book).unwrap();
        let b = tickets[1].wall_request(&p.doc, &p.book).unwrap();
        assert_eq!((a.wall, b.wall), (id, id));
        assert!((a.station - b.station).abs() > (a.size[0] + b.size[0]) * 0.0005);
        let (_, r) = p.live.talk.inspection.as_ref().unwrap();
        assert_eq!(r.header_hits.count, 0);
        let answer = p.live.talk.readback().unwrap();
        assert!(
            answer.contains(if it { "Linee deviate" } else { "2 Leitungen" }),
            "{answer}"
        );
        assert!(!answer.contains("Leuchte"));
        p.undo_package()?;
        assert_eq!(p.book.network.requests().len(), 1);
        p.undo_package()?;
        assert!(p.book.network.requests().is_empty());
        assert_eq!(
            p.live.talk.inspection.as_ref().unwrap().1.header_hits.count,
            2
        );
        p.undo_package()?;
    }
    Ok(())
}

#[test]
fn fachfolge_room_conflict_stops_at_wall() -> R<()> {
    for wrong_number in [false, true] {
        let (c, mut p, id) = design(false)?;
        let old_network = p.book.network.clone();
        let mut line = std::mem::take(&mut p.live.input);
        if wrong_number {
            line.push_str(" #99999");
        }
        p.live.talk.submit(line);
        p.tick_talk(&c)?;
        assert_eq!(p.live.talk.undo.len(), 1);
        if wrong_number {
            assert!(!p.has_series());
            assert!(p.live.talk.readback().unwrap().contains("Keine Umleitung"));
        } else {
            assert!(p.has_series());
            p.tick_talk(&c)?;
            assert!(p.live.talk.route.is_some());
            let mut changed = p.book.clone();
            changed.rooms = Default::default();
            p.try_commit_all(p.doc.clone(), changed, false)?;
            wait(&c, &mut p)?;
            assert!(p.live.talk.readback().unwrap().contains("0 von 1"));
            assert!(p.book.rooms.is_empty());
        }
        assert_eq!(p.book.walls[&id].core, 250.);
        assert!(p.live.talk.routes.is_empty() && p.live.talk.route.is_none());
        assert_eq!(p.book.network, old_network);
    }
    for it in [true, false] {
        let (c, mut p, _) = design(it)?;
        let mut line = std::mem::take(&mut p.live.input);
        line = line
            .replace("verlege die Leitung", "verlege nicht die Leitung")
            .replace("sposta la linea", "non spostare la linea");
        let initial = (p.doc.clone(), p.book.clone());
        p.live.talk.submit(line);
        assert!(p.tick_talk(&c).is_err());
        assert_eq!(initial, (p.doc.clone(), p.book.clone()));
    }
    Ok(())
}

#[test]
fn fachfolge_speech_parallel_wait_resume_undo() -> R<()> {
    for it in [false, true] {
        let (c, mut p, id) = setup(it)?;
        let before = (p.doc.clone(), p.book.network.clone());
        p.live.input.clear();
        p.live.talk.local = false;
        p.live.talk.parallel = true;
        let (tx, rx) = mpsc::sync_channel(2);
        let at = Instant::now();
        p.sample_pointer(Some(id), Pt::new(3., 1.5), true);
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.));
        p.place(Pt::new(2., 2.));
        let order = Auftrag::live(if it { IT } else { DE }.into(), "plan".into(), tx);
        p.live.points.inbox.push_back((
            at,
            order,
            if it {
                vec![0, 800, 2400, 3700]
            } else {
                vec![0, 2100]
            },
        ));
        p.handle_pointer_speech(&c);
        assert_eq!(
            p.live.talk.queue.len(),
            1,
            "{} {:?}",
            p.live.error,
            p.live.talk.log
        );
        let replies = pending(&mut p);
        let centered = REPLY.replace(
            "\"tuer_mm\":900",
            r#""tuer_mm":900,"tuer_lage":{"art":"mittig"}"#,
        );
        replies.send((1, response(&centered))).unwrap();
        p.tick_talk(&c)?;
        assert!(p.live.talk.undo.is_empty() && rx.try_recv().is_err());
        p.place(Pt::new(3., 2.));
        replies.send((0, response(REPLY))).unwrap();
        p.tick_talk(&c)?;
        assert!(p.has_series() && p.live.talk.route.is_some());
        assert_eq!(p.live.talk.undo.len(), 1);
        assert!(rx.try_recv().is_err());
        p.live.talk.hold();
        p.place(Pt::new(4., 2.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        p.tick_talk(&c)?;
        assert!(p.live.talk.route.is_none() && p.live.talk.routes.is_empty());
        p.live.talk.resume();
        wait(&c, &mut p)?;
        let (key, result) = rx.try_recv().map_err(|_| "Antwort fehlt")?;
        println!("{key} · {}", result.0);
        assert_eq!(key, "plan");
        for s in if it {
            [
                "250",
                "900",
                "a filo",
                "Nessuna interferenza",
                "Portata non verificata",
                "punto luce spostato",
            ]
        } else {
            [
                "250",
                "900",
                "bündig",
                "Keine Leitungskollision",
                "Tragfähigkeit ungeprüft",
                "Leuchte versetzt",
            ]
        } {
            assert!(result.0.contains(s), "{s} fehlt in {}", result.0);
        }
        assert!(result.0.contains(fach::Requests::open_note(it)));
        #[cfg(windows)]
        assert!(spoken_result(&result.0, it));
        assert!(result.0.contains("1200") && !result.0.contains('#') && rx.try_recv().is_err());
        inspect(&p, id)?;
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
        for n in (0..3).rev() {
            p.undo_package()?;
            assert_eq!(p.live.talk.routes.len(), n);
        }
        // Neue Kennungen werden nach einer Rücknahme nicht wiederverwendet.
        let mut restored = serde_json::to_value(&p.book.network).unwrap();
        let mut original = serde_json::to_value(&before.1).unwrap();
        assert!(restored["counter"].as_u64().unwrap() > original["counter"].as_u64().unwrap());
        restored.as_object_mut().unwrap().remove("counter");
        original.as_object_mut().unwrap().remove("counter");
        assert_eq!(restored, original);
        p.undo_wall_step(id)?;
        assert_eq!(p.book.plan(&p.doc, id), &before.0);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    Ok(())
}

#[test]
fn fachfolge_reordered_job_blocks_routes() -> R<()> {
    let (c, mut p, _) = setup(false)?;
    p.live.talk.submit(std::mem::take(&mut p.live.input));
    p.tick_talk(&c)?;
    assert!(p.has_series());
    p.live.talk.hold();
    p.live.talk.submit("Wie ist der Aufbau?".into());
    p.live.talk.queue.swap(0, 1);
    p.live.talk.resume();
    let replies = pending(&mut p);
    p.tick_talk(&c)?;
    assert!(p.live.talk.job.is_some());
    assert!(p.live.talk.route.is_none());
    let answer = r#"{"antwort":"Aufbau","innenwand":false,"spiegeln":false,"material":false}"#;
    for i in [1, 0] {
        replies.send((i, response(answer))).unwrap();
    }
    wait(&c, &mut p)?;
    assert_eq!(p.live.talk.routes.len(), 3);
    assert_eq!(p.live.talk.undo.len(), 1);
    Ok(())
}

#[test]
fn fachfolge_late_manual_network_change() -> R<()> {
    let (c, mut p, _) = setup(false)?;
    p.live.talk.submit(std::mem::take(&mut p.live.input));
    p.tick_talk(&c)?;
    let begin = Instant::now();
    while p.live.talk.routes.is_empty() {
        p.tick_talk(&c)?;
        assert!(begin.elapsed().as_secs() < 30);
        std::thread::sleep(Duration::from_millis(5));
    }
    crate::netze::sample_link(&mut p.book, 1, 3.8, 1.);
    let manual = p.book.clone();
    p.tick_talk(&c)?;
    assert!(!p.has_series());
    assert_eq!(manual, p.book);
    assert!(p.live.talk.readback().unwrap().contains("1 von 3"));
    assert_eq!(p.live.talk.undo.len(), 1);
    assert_eq!(p.live.talk.routes.len(), 1);
    Ok(())
}

#[test]
fn fachfolge_clarifies_without_disclosing_input_or_editing() -> R<()> {
    for it in [false, true] {
        let (c, mut p, id) = setup(it)?;
        p.live.input.clear();
        let old = (p.doc.clone(), p.book.clone());
        let (tx, rx) = mpsc::sync_channel(3);
        let unknown = if it {
            IT.replace("devia", "XY_PRIVATE")
        } else {
            DE.replace("lege", "XY_PRIVATE")
        };
        for (key, s, expected) in [
            (
                "one",
                if it { "Questa parete" } else { "Diese Wand" },
                if it {
                    "Parete individuata"
                } else {
                    "Wand erkannt"
                },
            ),
            (
                "two",
                if it {
                    "Trasforma questa parete in una parete semiportante"
                } else {
                    "Mach aus dieser Wand eine teiltragende Innenwand"
                },
                if it { "portante?" } else { "tragend sein?" },
            ),
            ("three", unknown.as_str(), clarification(it)),
        ] {
            let at = Instant::now();
            p.sample_pointer(Some(id), Pt::new(3., 1.5), true);
            p.live.points.inbox.push_back((
                at,
                Auftrag::live(s.into(), key.into(), tx.clone()),
                vec![0],
            ));
            p.handle_pointer_speech(&c);
            let (order, reply) = rx.try_recv().map_err(|_| format!("{key} fehlt"))?;
            assert_eq!(order, key);
            assert!(
                reply.0.contains(expected) && !reply.0.contains("XY_PRIVATE"),
                "{reply:?}"
            );
            assert!(p.live.talk.queue.is_empty() && rx.try_recv().is_err());
            assert_eq!((&p.doc, &p.book), (&old.0, &old.1));
        }
    }
    Ok(())
}

#[test]
fn fachfolge_decline_wrong_scope() -> R<()> {
    let shifted = REPLY.replace(
        "\"tuer_mm\":900",
        r#""tuer_mm":900,"tuer_lage":{"art":"ab_start","abstand_mm":350}"#,
    );
    assert!(validate(
        &assembly(DE, false)?.unwrap().wall,
        &decode(&shifted)?.action,
        false
    )
    .is_err());
    for s in [
        DE.replace("versetze", "versetze nicht"),
        IT.replace("devia", "non deviare"),
        DE.replace("25 cm", "dick"),
        DE.replace(" und Tür mittig 90 cm", ""),
    ] {
        assert!(assembly(&s, false).is_err(), "{s}");
    }
    for conflict in [true, false] {
        let (c, mut p, _) = setup(false)?;
        let old = (p.doc.clone(), p.book.clone());
        p.live.talk.submit(EXAMPLE.into());
        let replies = pending(&mut p);
        let wrong = REPLY.replace("900", "950");
        replies.send((0, response(&wrong))).unwrap();
        replies
            .send((1, response(if conflict { REPLY } else { &wrong })))
            .unwrap();
        assert!(p.tick_talk(&c).is_err());
        assert_eq!((p.doc.clone(), p.book.clone()), old);
        assert!(p.live.talk.routes.is_empty() && p.live.talk.undo.is_empty());
    }
    Ok(())
}
