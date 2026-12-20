use super::*;

#[test]
fn hanghaus_gesamt_geschosswechsel_treppe_und_versatz()->R<()>{
    let c=Context::default();
    let mut p=Plan::new(&c);
    let timer=std::time::Instant::now();
    p.furnished_house_case()?;
    println!("H1 {:?} · {:?}",timer.elapsed(),p.notice);
    crate::moebel::audit_house(&p)?;
    let before=p.book.volumes.furniture.clone();
    let network=p.book.network.clone();
    let old=p.doc.clone();
    p.live.talk.submit("Richte das ganze Haus ein".into());
    p.tick_talk(&c)?;
    assert_eq!(before,p.book.volumes.furniture);
    assert!(p.switch_floor(2));
    let timer=std::time::Instant::now();
    p.live.talk.submit("Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche.".into());
    p.tick_talk(&c)?;
    println!("Versatz aus OG {:?} · {:?}",timer.elapsed(),p.notice);
    assert_eq!(p.book.index(),2);
    let eg=p.book.house.as_ref().unwrap().doc(&p.doc,1);
    assert!((find(eg,9).unwrap().a.x-find(&old,9).unwrap().a.x-0.4).abs()<1e-6);
    for f in before.iter().filter(|f|f.ix(&p.book)!=Some(1)){
        assert!(p.book.volumes.furniture.contains(f));
    }
    let path=std::env::temp_dir().join(format!("{}.kplan",crate::ausgabe::uid()));
    crate::modellkern::save(&path,&p.doc,&p.book,None)?;
    let loaded=crate::modellkern::load(&path);
    std::fs::remove_file(path).map_err(|e|e.to_string())?;
    let (d,b,_)=loaded?;
    let mut reopened=Plan::new(&c);
    reopened.load_project(d,b,"H1");
    crate::moebel::audit_house(&reopened)?;
    p.history(false);
    assert_eq!(before,p.book.volumes.furniture);
    assert_eq!(network,p.book.network);
    assert_eq!(p.book.house.as_ref().unwrap().doc(&p.doc,1),&old);
    Ok(())
}

#[test]
fn hanghaus_innenfenster_mit_zeile_und_sturz()->R<()>{
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.kitchen_wall_case()?;
    let start=p.doc.clone();
    let first=p.back.len();
    for dims in [[900,800,850,200,150],[900,800,1250,900,150],[900,800,1250,200,2000]]{
        assert!(p.interior_window(dims).is_err());
        assert_eq!(p.doc,start);
        assert_eq!(p.back.len(),first);
    }
    let report=p.interior_window([900,800,1250,200,150])?;
    assert!(report.contains("0.0240 m³"),"{report}");
    let old=p.doc.clone();
    let window=old.items.iter().find(|i|i.host==9 && i.kind==Kind::Window).unwrap();
    let id=window.id;
    let check=|p:&Plan|->R<()>{
        let w=find(&p.doc,9).unwrap();
        let o=find(&p.doc,id).unwrap();
        let parts=crate::schichten::stuerze(&p.doc,&p.book,w,&[o]);
        assert_eq!(parts.len(),1);
        assert!((parts[0].volumen()-0.024).abs()<1e-8);
        assert!((parts[0].unten-2.05).abs()<1e-8);
        assert!((parts[0].oben-2.25).abs()<1e-8);
        assert!(crate::schichten::rahmen_an(w,&p.book,o).is_some());
        let layers=p.layer_report(w,false)?;
        assert!(layers.contains("Sturzbereich"),"{layers}");
        Ok(())
    };
    check(&p)?;
    assert!(p.interior_window([900,800,1250,200,150]).is_err());
    assert_eq!(p.back.len(),first+1);
    p.history(false);
    assert_eq!(p.doc,start);
    p.live.talk.submit("Innenfenster über der Arbeitsplatte".into());
    p.tick_talk(&c)?;
    assert_eq!(p.doc,old);
    assert!(p.execute(&[Op::Move{id:9,dx:0.4,dy:0.}]),"{:?}",p.notice);
    check(&p)?;
    let after=(p.doc.clone(),p.book.volumes.furniture.clone(),p.book.network.clone());
    let moved=find(&p.doc,id).unwrap();
    assert!((window.a+Pt::new(0.4,0.)).dist(moved.a)<1e-7);
    p.history(false);
    p.live.talk.submit("Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche.".into());
    p.tick_talk(&c)?;
    assert_eq!(after,(p.doc.clone(),p.book.volumes.furniture.clone(),p.book.network.clone()));
    check(&p)?;
    p.window_command("innenfenster breite 80 cm")?;
    let updated=find(&p.doc,id).unwrap();
    assert!((updated.a.dist(updated.b)-0.8).abs()<1e-7);
    let path=std::env::temp_dir().join(format!("{}.kplan",crate::ausgabe::uid()));
    crate::modellkern::save(&path,&p.doc,&p.book,None)?;
    let loaded=crate::modellkern::load(&path);
    std::fs::remove_file(path).map_err(|e|e.to_string())?;
    let (doc,book,_)=loaded?;
    let o=find(&doc,id).unwrap();
    assert_eq!(book.walls[&9].opening_lintel(o),Some([200,150]));
    assert!((o.a.dist(o.b)-0.8).abs()<1e-7);
    p.history(false);
    check(&p)?;
    p.history(false);
    p.history(false);
    assert_eq!(p.doc,start);
    Ok(())
}

#[test]
fn hanghaus_fixierte_zeile_versatz_von_der_wand_weg()->R<()>{
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.kitchen_wall_case()?;
    let mut b=p.book.clone();
    // Isolierter Fall ohne weitere Stellplatzkonflikte im Wohnraum.
    b.volumes.furniture.retain(|f| f.sink_zone().is_some());
    assert_eq!(b.volumes.furniture.len(),1);
    b.volumes.furniture[0].automatic=false;
    p.try_commit_all(p.doc.clone(),b,false)?;
    let before=(p.doc.clone(),p.book.network.clone(),p.book.volumes.furniture.clone(),p.back.len());
    let reason=versatz::run(&mut p,"Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Wohnen").unwrap_err();
    assert!(reason.contains("Gerätenische") && reason.contains("Spülenmodul") && reason.contains("400 mm") && reason.contains("fixiert"),"{reason}");
    assert_eq!((p.doc.clone(),p.book.network.clone(),p.book.volumes.furniture.clone(),p.back.len()),before);
    assert!(p.execute(&[Op::Move{id:9,dx:-0.4,dy:0.}]),"{:?}",p.notice);
    assert_eq!(p.book.volumes.furniture,before.2);
    assert!(p.notice.as_ref().is_some_and(|(s,e,_)|*e && s.contains("400 mm")));
    let issues=|b:&crate::detail::Book| b.network.sections_on_wall(9,1).into_iter()
        .filter_map(|(id,_)|b.network.module_problem(id,b)).collect::<Vec<_>>();
    assert_eq!(issues(&p.book).len(),3);
    let path=std::env::temp_dir().join(format!("{}.kplan",crate::ausgabe::uid()));
    crate::modellkern::save(&path,&p.doc,&p.book,None)?;
    let loaded=crate::modellkern::load(&path);
    std::fs::remove_file(path).map_err(|e|e.to_string())?;
    assert_eq!(issues(&loaded?.1),issues(&p.book));
    p.history(false);
    assert_eq!(p.book.network,before.1);
    assert!(issues(&p.book).is_empty());
    p.history(true);
    assert_eq!(issues(&p.book).len(),3);
    Ok(())
}

#[test]
fn hanghaus_anschlussschnitt_und_wandauftrag()->R<()>{
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.kitchen_wall_case()?;
    p.live.talk.local=true;
    let start=p.axis();
    let before=(p.doc.clone(),p.book.network.clone(),p.book.volumes.furniture.clone());
    let moves=p.back.len();
    p.live.talk.submit("Schnitt durch den Abwasseranschluss.".into());
    p.tick_talk(&c)?;
    let cut=p.axis();
    assert_ne!(cut,start,"{:?}",p.live.talk.log.back());
    assert_eq!(p.back.len(),moves+1);
    let profile=p.shared_profile();
    let first=p.section_drawing(&profile);
    let now=std::time::Instant::now();
    p.live.talk.submit("Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche.".into());
    p.tick_talk(&c)?;
    assert_eq!(p.back.len(),moves+2);
    let shifted=p.axis();
    assert!((shifted.a.x-cut.a.x-0.4).abs()<1e-6);
    let model=now.elapsed();
    let updated=p.shared_profile();
    let second=p.section_drawing(&updated);
    assert!(!std::sync::Arc::ptr_eq(&first,&second));
    let fresh=now.elapsed();
    for _ in 0..100{
        let current=p.shared_profile();
        assert!(std::sync::Arc::ptr_eq(&second,&p.section_drawing(&current)));
    }
    println!("Wand und Anschlüsse {model:?}, mit Schnitt {fresh:?}, 100 weitere Abrufe {:?}",now.elapsed()-fresh);
    p.history(false);
    assert_eq!(p.axis(),cut);
    assert_eq!((p.doc.clone(),p.book.network.clone(),p.book.volumes.furniture.clone()),before);
    p.history(false);
    assert_eq!(p.axis(),start);
    Ok(())
}

#[test]
fn hanghaus_versatz_agent_und_hand() -> R<()> {
    for (it, line, dx) in [
        (
            false,
            "Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche.",
            0.4,
        ),
        (
            true,
            "Sposta la parete tra cucina e soggiorno al piano terra di 400 mm verso il soggiorno.",
            -0.4,
        ),
    ] {
        let (c, mut p) = sample()?;
        p.live.talk.italian = it;
        let id = Pair::resolve(&p, EXAMPLE)?.0.wall;
        let w = find(&p.doc, id).unwrap();
        let door = crate::kern::opening(&p.doc, id, (w.a + w.b) * 0.5, Kind::Door, 0.9)?;
        assert!(p.execute(&[Op::Add { item: door }]));
        let old = p.doc.clone();
        let cmd = Op::Move { id, dx, dy: 0. };
        assert!(p.execute(&[cmd]));
        let manual = p.doc.clone();
        let previous = old
            .items
            .iter()
            .find(|i| i.host == id && i.kind == Kind::Door)
            .unwrap();
        let moved = find(&manual, previous.id).unwrap();
        assert!(moved.a.dist(previous.a + Pt::new(dx, 0.)) < 1e-6);
        p.history(false);
        assert_eq!(p.doc, old);
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.));
        let upper = (p.doc.clone(), p.anchor);
        let count = p.back.len();
        p.live.talk.submit(line.into());
        p.tick_talk(&c)?;
        assert_eq!(p.book.plan(&p.doc, id), &manual);
        assert_eq!(p.back.len(), count + 1);
        assert_eq!((p.doc.clone(), p.anchor), upper);
        assert_eq!(p.book.rooms.pending(), 0);
        println!("{:?}", p.live.talk.log.back());
        let report = p.live.talk.log.back().unwrap();
        assert!(report.contains(if it { "Parete #9" } else { "Wand #9" }));
        assert!(report.contains(if it { "Cucina 13,23" } else { "Küche 13,23" }));
        assert!(report.contains(if it { "Pavimento +0,356 / −0,356" } else { "Belag +0,356 / −0,356" }));
        p.history(false);
        assert_eq!(p.book.plan(&p.doc, id), &old);
    }
    Ok(())
}

#[test]
fn hanghaus_versatz_eingerichtet() -> R<()> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.kitchen_wall_case()?;
    let original = p.book.volumes.furniture.clone();
    let before = (p.doc.clone(), p.book.clone());
    let id = Pair::resolve(&p, EXAMPLE)?.0.wall;
    assert!(p.execute(&[Op::Move {
        id,
        dx: 0.4,
        dy: 0.
    }]));
    let manual = (p.doc.clone(), p.book.volumes.furniture.clone());
    let wiring = p.book.network.clone();
    assert_ne!(wiring, before.1.network);
    let change = crate::moebel::follow(&before.0, &before.1, &p.doc, &p.book, p.book.index());
    assert!(
        manual.1 != original,
        "Keine Änderung der Möbel. {:?} {}",
        p.notice,
        change.describe()
    );
    p.history(false);
    p.live.talk.submit(
        "Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche".into(),
    );
    p.tick_talk(&c)?;
    assert_eq!(p.doc, manual.0);
    assert_eq!(p.book.volumes.furniture, manual.1);
    assert_eq!(p.book.network, wiring);
    assert!(p.live.talk.log.back().unwrap().contains("1,60 → 1,20 m"));
    assert!(p.live.talk.log.back().unwrap().contains("Betroffene Strecken (3) 3,05 → 2,65 m"));
    assert!(p.live.talk.log.back().unwrap().contains("Putz/Kern/Putz 10/100/10 mm"));
    assert!(p.live.talk.log.back().unwrap().contains("UK Decke bündig · Belag +0,464 / −0,464"));
    let report = p.live.talk.log.back().unwrap();
    assert!(report.contains("Küchenzeile") && report.contains("Kühlschrank"), "{report}");
    assert!(report.contains("Trinkwasser #") && report.contains("Abwasser #")
        && report.contains("2,67 %") && !report.contains("verfehlt"), "{report}");
    assert!(report.contains("Feinsteinzeug -1,") && report.contains("Eichenparkett +1,"), "{report}");
    println!("{:?}", p.live.talk.log.back());
    p.history(false);
    assert_eq!(p.book.volumes.furniture, original);
    assert_eq!(p.book.network, before.1.network);
    Ok(())
}

#[test]
fn hanghaus_versatz_ohne_eindeutiges_ziel_bleibt_unveraendert() -> R<()> {
    let (_, mut p) = sample()?;
    let before = p.doc.clone();
    for s in [
        "40 cm",
        "40 cm Richtung Bad",
        "40 Richtung Küche",
        "-40 cm Richtung Küche",
        "6 m Richtung Küche",
        "40 cm Richtung Küche und lösche die Tür",
    ] {
        assert!(versatz::run(
            &mut p,
            &format!("Verschiebe die Wand zwischen Küche und Wohnen im EG um {s}")
        )
        .is_err());
        assert_eq!(p.doc, before);
    }
    Ok(())
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 + parallele Astra-Prüfung, nur synthetischer H1-Entwurf"]
fn room_design_astra_voice() -> R<()> {
    let (c, mut p) = sample()?;
    let account = p.konto.astra_account()?;
    p.live.input.clear();
    let (pair, _) = Pair::resolve(&p, EXAMPLE)?;
    let eg = p.doc.clone();
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(1., 1.));
    p.place(Pt::new(2., 2.));
    p.live.talk.local = false;
    p.live.talk.parallel = true;
    p.live.talk.account = Some(account);
    let spoken="Mach aus der Wand zwischen Küche und Wohnen im Erdgeschoss eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter und prüfe den Anschluss an die Decke.";
    let audio = zeigen::test_speech_sample(spoken);
    let (at, line, _) = liveaudio::synthetic_turn(audio, false, None)?;
    let (actual, command) = Pair::resolve(&p, &line)?;
    assert_eq!(actual.wall, pair.wall);
    let intent = direkt::parse(&command, false)?.action;
    assert!(
        intent.tragend
            && intent.ziegel
            && intent.anschluss
            && intent.kern_mm == Some(250)
            && intent.tuer_mm == Some(900)
    );
    p.live.points.inbox.push_back((at, line.into(), vec![]));
    p.handle_pointer_speech(&c);
    p.tick_talk(&c)?;
    assert!(p
        .live
        .talk
        .job
        .as_ref()
        .is_some_and(|j| j.parallel && j.line.pair.is_some()));
    p.place(Pt::new(3., 2.));
    let upper = (p.doc.clone(), p.sel, p.anchor);
    let timer = Instant::now();
    while p.live.talk.job.is_some() {
        p.tick_talk(&c)?;
        if timer.elapsed().as_secs() > 120 {
            return Err("Astra-Zeitlimit".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let wall = pair.wall;
    let group = &p.live.talk.undo.last().ok_or("Änderung fehlt")?;
    println!("{} · {}", wall, group.readback(false));
    assert_eq!(p.book.walls[&wall].core, 250.);
    assert_eq!(p.book.feet[&wall], crate::platte::boden::Foot::Tragabsicht);
    assert!(group
        .report
        .as_ref()
        .unwrap()
        .finding(false)
        .contains("bündig"));
    assert!(group
        .finding(false)
        .content()
        .contains("Mittige Türöffnung 900"));
    assert!(p
        .live
        .talk
        .log
        .iter()
        .any(|s| s.contains("Planung + Kontrolle")));
    assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    p.undo_wall_step(wall)?;
    assert_eq!(p.book.plan(&p.doc, wall), &eg);
    assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    Ok(())
}

fn sample() -> R<(Context, Plan)> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.room_design_case()?;
    assert_eq!(p.book.index(), 1);
    assert_eq!(p.live.input, EXAMPLE);
    assert!(p.live.open && p.live.talk.active && p.live.talk.local && p.live.mic.is_none());
    assert_eq!(p.book.rooms.linked_labels().count(), 6);
    Ok((c, p))
}

#[test]
fn room_design_entry_click() -> R<()> {
    use eframe::egui::Event;
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(1024., 620.)] {
        let (c, mut p) = sample()?;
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
                (t.galley.text() == "Senden" && s.clip_rect.contains(pos)).then_some(pos)
            })
            .unwrap_or_else(|| panic!("Senden fehlt bei {size:?}"));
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
        assert_eq!(p.live.talk.undo.len(), 1, "{size:?} {}", p.live.error);
        assert!(p.live.talk.undo[0].report.is_some());
        assert!(p.live.input.is_empty() && p.live.mic.is_none());
        assert_eq!(p.book.index(), 1);
    }
    Ok(())
}

#[test]
fn room_design_paused_edit_rechecks_rooms() -> R<()> {
    let (c, mut p) = sample()?;
    p.live.talk.submit(EXAMPLE.into());
    p.prepare_named_wall()?;
    p.live.talk.hold();
    let line = p.live.talk.queue.front_mut().unwrap();
    assert_eq!(line.text, EXAMPLE);
    line.text = line.text.replace("Küche", "Garage");
    p.live.talk.resume();
    assert!(p.tick_talk(&c).is_err());
    assert!(p.live.talk.paused && p.live.target.is_none() && p.live.talk.undo.is_empty());
    Ok(())
}

#[test]
fn room_design_local_and_spoken() -> R<()> {
    for it in [false, true] {
        let (c, mut p) = sample()?;
        p.live.talk.italian = it;
        let eg = p.doc.clone();
        let site = p.book.site.clone();
        let line = if it { EXAMPLE_IT } else { EXAMPLE };
        let (pair, action) = Pair::resolve(&p, line)?;
        println!(
            "{} · {:?} · {}",
            pair.wall,
            p.book
                .rooms
                .named_rooms()
                .map(|(_, _, s)| s)
                .collect::<Vec<_>>(),
            action
        );
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 2.));
        p.place(Pt::new(2., 2.));
        let upper = (p.doc.clone(), p.sel, p.anchor);
        if it {
            p.live
                .points
                .inbox
                .push_back((Instant::now(), line.into(), vec![]));
            p.handle_pointer_speech(&c);
        } else {
            p.live.talk.submit(std::mem::take(&mut p.live.input));
        }
        p.tick_talk(&c)?;
        assert_eq!(p.live.target.as_ref().unwrap().base.wall, pair.wall);
        let d = p.book.plan(&p.doc, pair.wall);
        let wall = d.items.iter().find(|i| i.id == pair.wall).unwrap();
        let door = d
            .items
            .iter()
            .find(|i| i.host == pair.wall && i.kind == Kind::Door)
            .unwrap();
        assert_eq!(d.items.len(), eg.items.len() + 1);
        assert!((wall.thick - 0.28).abs() < 1e-8 && (door.a.dist(door.b) - 0.90).abs() < 1e-8);
        assert!(((wall.a + wall.b) * 0.5).dist((door.a + door.b) * 0.5) < 1e-8);
        assert_eq!(p.book.walls[&wall.id].core, 250.);
        assert_eq!(
            p.book.feet[&wall.id],
            crate::platte::boden::Foot::Tragabsicht
        );
        let report = p.live.talk.undo.last().unwrap().report.as_ref().unwrap();
        assert!(report.has_lintel(door.id));
        assert!(report
            .finding(it)
            .contains(if it { "a filo" } else { "bündig" }));
        assert_eq!(p.book.rooms.pending(), 0);
        assert_eq!(p.book.rooms.linked_labels().count(), 6);
        assert_eq!(p.book.site, site);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("kionov-room-{}-{nonce}.kplan", std::process::id()));
        assert!(!path.exists());
        crate::modellkern::save(&path, &p.doc, &p.book, None)?;
        let (doc, book, _) = crate::modellkern::load(&path)?;
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
        let mut copy = Plan::new(&c);
        copy.load_project(doc, book, "Prüfung");
        assert_eq!(Pair::resolve(&copy, line)?.0, pair);
        assert_eq!(copy.book.plan(&copy.doc, pair.wall), d);
        assert_eq!(p.live.talk.undo.len(), 1);
        p.undo_wall_step(pair.wall)?;
        assert_eq!(p.book.plan(&p.doc, pair.wall), &eg);
        assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    }
    Ok(())
}

#[test]
fn room_design_blocks_ambiguous_and_shared_segments() -> R<()> {
    let (c, mut p) = sample()?;
    let (pair, _) = Pair::resolve(&p, EXAMPLE)?;
    assert_eq!(
        Pair::resolve(&p, "Verifica la parete fra soggiorno e cucina")?
            .0
            .wall,
        pair.wall
    );
    for line in [
        "Wand zwischen Küche und Flur",
        "Wand zwischen Küche und Küche",
        "Wand zwischen Küche und Garage",
        "Wand zwischen Küche und Wohnen im OG",
        "Entferne die Wand zwischen Küche und Wohnen",
        "Non modificare la parete tra cucina e soggiorno",
        "Wand zwischen Bad und Wohnen im EG?",
    ] {
        assert!(Pair::resolve(&p, line).is_err(), "{line}");
    }
    p.live.target = Some(Target::read(&p, pair.wall)?);
    let doc = p.doc.clone();
    p.live.talk.submit("Wand zwischen Küche und Garage".into());
    p.live.talk.submit("Innenwand".into());
    assert!(p.tick_talk(&c).is_err());
    p.tick_talk(&c)?;
    assert!(p.live.talk.paused && p.live.target.is_none());
    assert_eq!(p.doc, doc);
    Ok(())
}

#[test]
fn room_design_checks_relationship_before_astra_commit() -> R<()> {
    use super::super::tests::{pending, response};
    let (c, mut p) = sample()?;
    p.live.talk.local = false;
    p.live.talk.submit(EXAMPLE.into());
    p.tick_talk(&c)?;
    let queued = p.live.talk.queue.front().unwrap();
    assert!(
        queued.pair.is_some() && !queued.text.contains("Küche") && !queued.text.contains("Wohnen")
    );
    let replies = pending(&mut p);
    let msg = r#"{"antwort":"Innenwand","innenwand":true,"spiegeln":false,"material":false,"kern_mm":250,"tuer_mm":900,"ziegel":true,"tragend":true,"anschluss":true}"#;
    replies.send((1, response(msg))).unwrap();
    p.tick_talk(&c)?;
    let before = p.doc.clone();
    let mut b = p.book.clone();
    b.rooms = Default::default();
    p.try_commit_all(p.doc.clone(), b, false)?;
    replies.send((0, response(msg))).unwrap();
    assert!(p.tick_talk(&c).is_err());
    p.live.talk.hold();
    assert_eq!(p.live.talk.queue.front().unwrap().original(), EXAMPLE);
    assert_eq!(p.doc, before);
    assert!(p.live.talk.undo.is_empty());
    Ok(())
}

#[test]
fn hanghaus_kuechentuer_und_wandversatz() -> Result<(), String> {
    let c = eframe::egui::Context::default();
    let mut p = Plan::new(&c);
    p.kitchen_wall_case()?;
    let state = |p: &Plan| {
        (
            p.doc.clone(),
            p.book.volumes.furniture.clone(),
            p.book.network.clone(),
        )
    };
    let old = state(&p);
    for width in [900, 850, 800] {
        let report = p.kitchen_door(width)?;
        println!("{report}");
        assert!(report.contains("Anschlusswert offen"));
        let fridge=p.book.volumes.furniture.iter().find(|f|f.ix(&p.book)==Some(1) && f.fridge_zone().is_some()).unwrap().id.clone();
        let point=p.book.network.fridge_point(&fridge,1)?.unwrap();
        assert!(p.book.network.module_problem(point.0,&p.book).is_none());
        let after = state(&p);
        p.fridge_command(false)?;
        assert_eq!(after,state(&p));
        let door = p
            .doc
            .items
            .iter()
            .find(|o| o.kind == Kind::Door && o.host == 9)
            .unwrap()
            .clone();
        assert!((door.a.dist(door.b) - f64::from(width) / 1000.).abs() < 1e-6);
        p.history(false);
        assert_eq!(old, state(&p));
        p.live.talk.submit(format!("Küchentür {} cm", width / 10));
        p.tick_talk(&c)?;
        assert_eq!(after, state(&p));
        p.live.talk.submit(
            "Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche.".into(),
        );
        p.tick_talk(&c)?;
        let moved = p.doc.items.iter().find(|o| o.id == door.id).unwrap();
        assert!((moved.a.x - door.a.x - 0.4).abs() < 1e-6, "{:?}", p.notice);
        assert_eq!(p.book.network.fridge_point(&fridge,1)?,Some(point));
        assert!(p.book.network.module_problem(point.0,&p.book).is_none());
        if width==900{
            let path=std::env::temp_dir().join(format!("{}.kplan",crate::ausgabe::uid()));
            crate::modellkern::save(&path,&p.doc,&p.book,None)?;
            let loaded=crate::modellkern::load(&path);
            std::fs::remove_file(path).map_err(|e|e.to_string())?;
            let (_,restored,_)=loaded?;
            assert_eq!(restored.network.fridge_point(&fridge,1)?,Some(point));
            assert!(restored.network.module_problem(point.0,&restored).is_none());
        }
        for (port, _) in p.book.network.sections_on_wall(9, p.book.index()) {
            assert!(p.book.network.module_problem(port, &p.book).is_none());
        }
        p.history(false);
        assert_eq!(after, state(&p));
        p.history(false);
        assert_eq!(old, state(&p));
    }
    Ok(())
}
