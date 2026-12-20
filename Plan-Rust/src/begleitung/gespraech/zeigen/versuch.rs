use super::*;

// Der H1-Referenzfall hat auf beiden Seiten 8,94456... m².
// Die Ausgabespur darf die Nachkommastellen einzeln aussprechen.
fn h1_area_reply(reply: &str) -> bool {
    let text = reply.to_lowercase().replace("8.94", "8,94")
        .replace("acht komma neun vier", "8,94")
        .replace("acht komma vierundneunzig", "8,94")
        .replace("quadratmeter", "m²").replace("leibung", "laibung");
    let words = text.split_whitespace().map(|w| w.trim_matches(['.', ':', ',', '!'])).collect::<Vec<_>>();
    words.windows(2).any(|w| w == ["8,94", "m²"])
        && text.contains("ohne laibung")
        && ["je seite", "pro seite", "jeder seite", "je wandseite", "pro wandseite"]
            .iter().any(|phrase| text.contains(phrase))
}

#[test]
fn wandform_area_spoken_decimals() {
    for (number, valid) in [
        ("8,94", true), ("8.94", true), ("acht Komma neun vier", true),
        ("acht Komma vierundneunzig", true), ("acht Komma vier neun", false),
        ("18,94", false), ("8,9405", false),
    ] {
        assert_eq!(h1_area_reply(&format!("Netto je Seite {number} Quadratmeter ohne Laibungen.")),valid);
    }
    assert!(!h1_area_reply("Netto je Seite 8,94 m² mit Laibungen."));
    assert!(!h1_area_reply("Insgesamt 8,94 m² ohne Laibungen."));
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 · kostenpflichtige Flächenfrage am synthetischen H1"]
fn wandform_live_finding() -> R<()> {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.lintel_case(&c)?;
    let id = p.live.target.as_ref().unwrap().base.wall;
    let wall = p.doc.items.iter().find(|i| i.id == id).unwrap().clone();
    let profile = crate::schichten::wandform::Profil::lesen(&p.doc,&p.book,&wall).unwrap();
    assert!(profile.net.iter().all(|n| format!("{n:.2}")=="8.94"));
    let tx = simulated_input(&mut p);
    let mut session = crate::sprache::Dialog::start(Default::default(),false,true)?;
    let old=(p.doc.clone(),p.book.clone(),p.revision.epoch());
    let mut cad=|work:&(Instant,String,Vec<u8>), key:&str| {
        let (line,marks)=session.align_external(work.2.clone(),work.1.clone(),&AtomicBool::new(false),|_|{})?;
        println!("Zeigezeit {marks:?} · {line}");
        assert_eq!(marks.len(),1);
        for ms in (0..work.2.len()/32).step_by(50) {
            p.live.points.frames.push_back(Sample {
                at:work.0+Duration::from_millis(ms as u64),pos:wall.a,
                hover:Some(wall.clone()),selected:None,floor:1,
            });
        }
        let (reply,rx)=mpsc::sync_channel(1);
        let order=Auftrag::live(line,key.into(),reply);
        tx.send(Event::Speech(work.0,order,marks)).unwrap();
        p.live.poll(&c);
        p.handle_pointer_speech(&c);
        let (received,report)=rx.try_recv().map_err(|_|"Kein Befund")?;
        assert_eq!(key,received);
        assert_eq!(report.content(),format!("Wand. {}",wandform::answer(profile.net,false)));
        Ok(report)
    };
    let wav=api_sample(false,"Wie groß ist die Nettofläche dieser Wand?");
    liveaudio::synthetic_probe(wav,false,None,Some(&mut cad),None,Some(&h1_area_reply))?;
    assert_eq!((p.doc.clone(),p.book.clone(),p.revision.epoch()),old);
    Ok(())
}

fn point_frame(c: &Context, p: &mut Plan, size: Vec2, pos: Pos2) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        focused: true,
        events: vec![eframe::egui::Event::PointerMoved(pos)],
        ..Default::default()
    };
    let _ = c.run(input, |ctx| p.ui(ctx));
}

#[test]
fn spoken_section_door_during_upper_floor_work() -> R<()> {
    for (size, full) in [
        (vec2(1440., 900.), false),
        (vec2(1280., 720.), false),
        (vec2(1024., 620.), false),
        (vec2(1440., 900.), true),
    ] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let wall = p.live.target.as_ref().unwrap().selection();
        let door = p
            .doc
            .items
            .iter()
            .find(|i| i.kind == Kind::Door && i.host == wall)
            .unwrap()
            .id;
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1., 2.));
        let tx = simulated_input(&mut p);
        if full {
            p.open_section();
        }
        for _ in 0..4 {
            point_frame(&c, &mut p, size, pos2(8., 8.));
        }
        let state = (
            p.doc.clone(),
            p.book.clone(),
            p.anchor,
            p.sel,
            p.revision.epoch(),
        );
        let point = |ix: usize, target: crate::schnittbild::Pick| {
            c.data(|d| d.get_temp::<Pos2>(Id::new(("Schnittobjekt", ix, format!("{target:?}")))))
                .unwrap()
        };
        let at = point(1, crate::schnittbild::Pick::Item(door));
        point_frame(&c, &mut p, size, at);
        let frame = p.live.points.frames.back().unwrap();
        assert_eq!(
            frame.hover.as_ref().map(|i| i.id),
            Some(door),
            "{size:?} {at:?}"
        );
        assert_eq!(frame.floor, 1);
        let spoken = frame.at - Duration::from_millis(650);
        point_frame(&c, &mut p, size, point(2, crate::schnittbild::Pick::Plate));
        let empty = p.live.points.frames.back().unwrap().at;
        assert!(p.live.points.at(empty).is_err());
        submit(
            &mut p,
            &c,
            &tx,
            spoken,
            "Wie breit ist diese Tür?",
            vec![650],
        );
        let answer = p.live.talk.next_spoken_answer().unwrap();
        assert!(answer.contains("900 Millimeter"), "{answer}");
        assert_eq!(p.live.target.as_ref().unwrap().selection(), wall);
        assert!(p.live.listening());
        assert_eq!(
            (
                p.doc.clone(),
                p.book.clone(),
                p.anchor,
                p.sel,
                p.revision.epoch()
            ),
            state
        );
    }
    Ok(())
}

#[test]
fn spoken_join_centers_existing_door_while_drawing_upstairs() -> R<()> {
    join_and_center(|_,line| Ok((line.to_owned(),vec![800,1800,2900])))
}

#[test]
#[cfg(windows)]
#[ignore = "Kostenpflichtige OpenAI API, nur synthetische Sprachbeispiele"]
fn live_api_hanghaus_join_and_center() -> R<()> {
    join_and_center(|it,line| {
        let mut session=crate::sprache::Dialog::start(Default::default(),it,true)?;
        let audio=api_sample(it,line);
        // Das Laden darf wie beim echten Mikrofon die Dauer des Satzes
        // nutzen. Die Messung selbst beginnt weiterhin am Satzende.
        let rate = u32::from_le_bytes(audio[28..32].try_into().unwrap());
        let duration = Duration::from_secs_f64((audio.len()-44) as f64 / rate as f64);
        println!("Aufnahmedauer {duration:?}");
        std::thread::sleep(duration);
        let t=Instant::now();
        let result=session.hear(audio,&AtomicBool::new(false))?;
        println!("{result:?} {:?}",t.elapsed());
        Ok(result)
    })
}

fn join_and_center(mut hear:impl FnMut(bool,&str)->R<(String, Vec<u32>)>) -> R<()> {
    let c = Context::default();
    for (it,line) in [
        (false,"Verbinde die ausgewählte Wand mit dieser Wand und setze die Tür wieder mittig."),
        (true,"Collega la parete selezionata a questa parete e centra la porta."),
    ] {
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        p.live.talk.italian=it;
        p.select(Some(208));
        let old=p.doc.clone();
        let door=old.items.iter().find(|i|i.host==208 && i.kind==Kind::Door).unwrap().clone();
        let tx=simulated_input(&mut p);
        let at=Instant::now()-Duration::from_secs(8);
        for ms in (0..4000).step_by(50) {
            p.sample_pointer(Some(9),Pt::new(5.6,1.5),true);
            p.live.points.frames.back_mut().unwrap().at=at+Duration::from_millis(ms);
        }
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(2.,2.));
        p.place(Pt::new(3.,3.));
        let upper=(p.doc.clone(),p.anchor,p.sel);
        let (heard,marks)=hear(it,line)?;
        submit(&mut p,&c,&tx,at,&heard,marks);
        let linked=p.book.plan(&p.doc,208).clone();
        assert_eq!(p.live.talk.joints.len(),1,"{:?}",p.live.talk.log);
        assert!(linked.items.contains(&door));
        assert_eq!(p.live.talk.queue.len(),1);
        p.tick_talk(&c)?;
        let eg=p.book.plan(&p.doc,208);
        let w=eg.items.iter().find(|i| i.id==208).unwrap();
        let moved=eg.items.iter().find(|i|i.id==door.id).unwrap();
        assert!((w.a.dist(w.b)-4.6).abs()<1e-6);
        assert!((moved.a.dist(moved.b)-0.9).abs()<1e-6);
        assert!((moved.opening_center(w)-2.3).abs()<1e-6);
        assert_eq!(p.book.walls[&208].core,250.);
        assert!(p.live.talk.undo.last().unwrap().report.is_some());
        assert_eq!((p.doc.clone(),p.anchor,p.sel),upper);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,208),&linked);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,208),&old);
        assert_eq!((p.doc.clone(),p.anchor,p.sel),upper);
    }
    Ok(())
}

#[test]
fn spoken_section_wall_changes_downstairs_and_undo_preserves_line() -> R<()> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.service_sample(&c)?;
    let wall = p.live.target.take().unwrap().selection();
    let before = p.doc.clone();
    let spec = p.book.walls[&wall].clone();
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Line));
    p.place(Pt::new(1., 2.));
    let tx = simulated_input(&mut p);
    let size = vec2(1440., 900.);
    for _ in 0..4 {
        point_frame(&c, &mut p, size, pos2(8., 8.));
    }
    let pos = c
        .data(|d| d.get_temp::<Pos2>(Id::new(("Schnittobjekt", 1usize, format!("Item({wall})")))))
        .unwrap();
    point_frame(&c, &mut p, size, pos);
    let frame = p.live.points.frames.back().unwrap();
    assert_eq!(frame.hover.as_ref().map(|w| w.id), Some(wall));
    let at = frame.at - Duration::from_millis(570);
    p.place(Pt::new(2., 2.));
    let upper = (p.doc.clone(), p.sel, p.anchor);
    submit(&mut p, &c, &tx, at, "Diese Wand.", vec![570]);
    assert_eq!(p.live.target.as_ref().unwrap().selection(), wall);
    submit(&mut p, &c, &tx, Instant::now(), "Putz 20 mm.", vec![]);
    p.tick_talk(&c)?;
    assert_eq!(p.book.walls[&wall].inside, 20.);
    assert_eq!(p.book.walls[&wall].core, 250.);
    assert_eq!(p.book.index(), 2);
    assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    p.undo_package()?;
    assert_eq!(p.book.walls[&wall], spec);
    assert_eq!(p.book.plan(&p.doc, wall), &before);
    assert_eq!((p.doc.clone(), p.sel, p.anchor), upper);
    Ok(())
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live-1.1 · kostenpflichtige API · nur synthetisches Audio"]
fn gpt_live_spoken_hanghaus() -> R<()> {
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.service_sample(&c)?;
    let tx=simulated_input(&mut p);
    let old=(p.doc.clone(),p.revision.epoch());
    let (at,text,wav)=crate::begleitung::liveaudio::synthetic_turn(api_sample(false,"Bitte prüfe den Wandanschluss."),false,None)?;
    let mut session=crate::sprache::Dialog::start(Default::default(),false,true)?;
    let (line,marks)=session.align_external(wav,text,&AtomicBool::new(false),|_|{})?;
    submit(&mut p,&c,&tx,at,&line,marks);
    p.tick_talk(&c)?;
    let (wall,report)=p.live.talk.inspection.as_ref().ok_or("Wandprüfung fehlt")?;
    println!("{}",report.summary(*wall,false));
    assert_eq!(*wall,208);
    assert_eq!((p.doc.clone(),p.revision.epoch()),old);
    Ok(())
}

#[test]
#[cfg(windows)]
fn gpt_live_results_follow_their_own_jobs() -> R<()> {
    use super::super::tests::{pending,response};
    for it in [false,true] {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.service_sample(&c)?;
        p.live.talk.italian=it;
        let tx=simulated_input(&mut p);
        let (send,results)=mpsc::sync_channel(4);
        let at=Instant::now()-Duration::from_secs(3);
        let eg=p.live.target.as_ref().unwrap().selection();
        let door=p.doc.items.iter().find(|i|i.host==eg && i.kind==Kind::Door).unwrap().id;
        let opening=p.doc.items.iter().find(|i|i.id==door).unwrap().clone();
        let spec=p.book.walls[&eg].clone();
        assert_eq!(spec.core,250.);
        p.sample_pointer(Some(door),Pt::new(1.,1.5),true);
        p.live.points.frames.back_mut().unwrap().at=at+Duration::from_millis(1400);
        let inject=|p:&mut Plan,id:&str,text:&str,offset,marks| {
            let order=Auftrag::live(text.into(),id.into(),send.clone());
            tx.send(Event::Speech(at+Duration::from_secs(offset),order,marks)).unwrap();
            p.live.poll(&c);
            p.handle_pointer_speech(&c);
        };
        inject(&mut p,"wall","Putz 20 mm.",0,vec![]);
        let replies=pending(&mut p);
        let msg=r#"{"antwort":"Nicht weitergeben ABC","innenwand":true,"spiegeln":false,"material":false,"putz_mm":20,"anschluss":true}"#;
        replies.send((1,response(msg))).unwrap();
        p.tick_talk(&c)?;
        assert!(results.try_recv().is_err());
        inject(&mut p,"door",if it {"Quanto è larga questa porta?"}else{"Wie breit ist diese Tür?"},1,vec![400]);
        let (id,measure)=results.try_recv().unwrap();
        assert_eq!(id,"door");
        assert!(measure.content().contains("900") && !measure.content().contains(&door.to_string()));
        replies.send((0,response(msg))).unwrap();
        p.tick_talk(&c)?;
        let (id,wall)=results.try_recv().unwrap();
        assert_eq!(id,"wall");
        let text=wall.content();
        println!("{text}");
        for expected in if it {["250","900","Intonaco 20","centrale","Una interferenza","2 interferenze","non verificata"]}
            else {["250","900","20 Millimeter Putz","Mittige","Eine Leitungskollision","2 Leitungskollisionen im Sturzbereich","ungeprüft"]} {
            assert!(text.contains(expected),"{text}");
        }
        assert!(!["208","140","ABC","Hanghaus","#","Token"].iter().any(|token|text.contains(token)));
        let mut expected=spec;
        expected.inside=20.;
        expected.outside=20.;
        // Book::store leitet die ungebundenen Fenster-Standardwerte von
        // der neuen Gesamtdicke ab. Die Tür hat ihre eigene Geometrie.
        expected.window_from(&Spec::for_wall(expected.total()));
        assert_eq!(p.book.walls[&eg],expected);
        // Die Öffnung durchdringt jetzt auch die beiden dickeren Putzlagen.
        // Lage, lichte Breite, Höhe, Typ und Bindung müssen identisch bleiben.
        let expected_door=Item{thick:0.290,..opening};
        assert_eq!(p.doc.items.iter().find(|i|i.id==door),Some(&expected_door));
        assert!(results.try_recv().is_err());
        inject(&mut p,"conflict","Putz 16 mm.",2,vec![]);
        let replies=pending(&mut p);
        replies.send((0,response(msg))).unwrap();
        replies.send((1,response(&msg.replace("20","16")))).unwrap();
        assert!(p.tick_talk(&c).is_err());
        assert_eq!(p.book.walls[&eg].inside,20.);
        assert!(results.try_recv().is_err());
        p.live.talk.hold();
        p.live.stop();
        assert!(!p.live.talk.queue.front().unwrap().requested());
    }
    Ok(())
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 · synthetische Sprachprobe mit freigegebenem CAD-Befund"]
fn gpt_live_speaks_inspection() -> R<()> {
    live_inspection(false)
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 · synthetische italienische Sprachprobe mit CAD-Befund"]
fn gpt_live_speaks_inspection_it() -> R<()> {
    live_inspection(true)
}

#[cfg(windows)]
fn live_inspection(it:bool) -> R<()> {
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.service_sample(&c)?;
    p.live.talk.italian=it;
    let tx=simulated_input(&mut p);
    let old=(p.doc.clone(),p.revision.epoch());
    let mut cad=|work:&(Instant,String,Vec<u8>), id:&str| {
        let (reply,results)=mpsc::sync_channel(1);
        let order=Auftrag::live(work.1.clone(),id.into(),reply);
        tx.send(Event::Speech(work.0,order,vec![])).unwrap();
        p.live.poll(&c);
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        let (key,result)=results.try_recv().map_err(|_|"Befund fehlt")?;
        assert_eq!(key,id);
        let expected=if it {["Una interferenza","2 interferenze con le linee in zona architrave"]}
            else {["Eine Leitungskollision","2 Leitungskollisionen im Sturzbereich"]};
        assert!(expected.iter().all(|s|result.content().contains(s)),"{}",result.content());
        Ok(result)
    };
    let words=if it {"Verifica il raccordo della parete."} else {"Bitte prüfe den Wandanschluss."};
    crate::begleitung::liveaudio::synthetic_session(api_sample(it,words),it,None,Some(&mut cad))?;
    assert_eq!(p.live.talk.inspection.as_ref().unwrap().0,208);
    assert_eq!((p.doc.clone(),p.revision.epoch()),old);
    Ok(())
}

#[test]
fn gpt_live_spoken_sizes_and_connections() -> R<()> {
    let de=direkt::parse("Mach aus dieser Wand eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter und prüfe den Anschluss an die Decke und arbeite die Details aus.",false)?.action;
    for ending in ["verifica il raccordo della parete","verifica i raccordi della parete"] {
        let line=format!("Trasforma questa parete in una parete interna portante in laterizio da venticinque centimetri e porta centrale da novanta centimetri e {ending}.");
        let it=direkt::parse(&line,true)?.action;
        assert_eq!(de,it);
        assert_eq!((it.kern_mm,it.tuer_mm),(Some(250),Some(900)));
        assert!(it.tragend && it.ziegel && it.anschluss && it.innenwand);
        assert!(direkt::parse(&line.replace("verifica","non verificare"),true).is_err());
    }
    Ok(())
}

#[test]
fn gpt_live_unrecognized_target_blocks_followups() -> R<()> {
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.service_sample(&c)?;
    let before=(p.doc.clone(),p.revision.epoch());
    let start=Instant::now();
    assert!(p.point_sentence(start,"Mach aus dieser Mantel tragende Innenwand mit 25 Zentimeter Ziegel und Tür mittig 90 Zentimeter.",&[6400]).is_err());
    assert!(p.point_sentence(start+Duration::from_secs(2),"Putz 20 mm.",&[]).is_err());
    assert_eq!((p.doc.clone(),p.revision.epoch()),before);
    assert!(p.live.talk.queue.is_empty());
    Ok(())
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 + zwei Astra-Anfragen am synthetischen Hanghaus"]
fn gpt_live_astra_hanghaus() -> R<()> {
    gpt_live_astra_order(false)
}

#[test]
#[cfg(windows)]
#[ignore = "GPT-Live 1.1 + zwei Astra-Anfragen · italienischer Wandauftrag"]
fn gpt_live_astra_hanghaus_it() -> R<()> {
    gpt_live_astra_order(true)
}

#[cfg(windows)]
fn gpt_live_astra_order(it:bool) -> R<()> {
    let c=Context::default();
    let mut p=Plan::new(&c);
    let (d,mut book)=crate::gelaende::erdarbeit::hanghaus::project()?;
    crate::netze::sample_link(&mut book,1,3.,1.15);
    p.load_project(d,book,"Wohnhaus am Hang");
    assert!(p.switch_floor(1));
    p.live.open=true;
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(1.,1.5));
    p.place(Pt::new(5.,1.5));
    let old=p.doc.clone();
    let wall=old.items.last().unwrap().clone();
    p.tool(Tool::Select);
    let tx=simulated_input(&mut p);
    p.live.talk.active=true;
    p.live.talk.parallel=true;
    p.live.talk.italian=it;
    p.live.talk.account=Some(p.konto.astra_account()?);
    p.live.target=None;
    let (start_tx,start_rx)=mpsc::channel();
    let words=if it {
        "Trasforma questa parete in una parete interna portante in laterizio da venticinque centimetri e porta centrale da novanta centimetri e verifica i raccordi della parete."
    }else{
        "Mach aus dieser Wand eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter und prüfe den Anschluss an die Decke und arbeite die Details aus."
    };
    let audio=api_sample(it,words);
    let worker=std::thread::spawn(move||crate::begleitung::liveaudio::synthetic_turn(audio,it,Some(start_tx)));
    let Ok(start)=start_rx.recv_timeout(Duration::from_secs(45)) else {
        worker.join().unwrap()?;
        return Err("GPT-Live nicht bereit.".into());
    };
    while start.elapsed()<Duration::from_secs(3){
        p.sample_pointer(Some(wall.id),wall.a,true);
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(2.,2.));
    p.place(Pt::new(3.,3.));
    let og=p.doc.items.last().unwrap().clone();
    p.sample_pointer(Some(og.id),og.a,true);
    let (at,text,wav)=worker.join().unwrap()?;
    let mut session=crate::sprache::Dialog::start(Default::default(),it,true)?;
    let (line,marks)=session.align_external(wav,text,&AtomicBool::new(false),|_|{})?;
    println!("Zeit ab Start {:?} · Zeigezeiten {marks:?} · {line}",at.duration_since(start));
    let parsed=direkt::parse(&line,it)?.action;
    assert!(parsed.tragend && parsed.ziegel && parsed.anschluss && parsed.kern_mm==Some(250) && parsed.tuer_mm==Some(900));
    submit(&mut p,&c,&tx,at,&line,marks);
    assert_eq!(p.live.target.as_ref().map(|t|t.selection()),Some(wall.id));
    p.tick_talk(&c)?;
    assert!(p.live.talk.job.as_ref().unwrap().parallel);
    p.place(Pt::new(4.,3.));
    let upper=(p.doc.clone(),p.sel,p.anchor);
    let timer=Instant::now();
    while p.live.talk.job.is_some() {
        p.tick_talk(&c)?;
        if timer.elapsed()>Duration::from_secs(120){return Err("Astra-Zeitlimit".into());}
        std::thread::sleep(Duration::from_millis(30));
    }
    println!("{:?}",p.live.talk.log);
    assert_eq!(p.live.talk.history.len(),1);
    assert_eq!(p.book.feet[&wall.id],crate::platte::boden::Foot::Tragabsicht);
    assert_eq!(p.book.walls[&wall.id].core,250.);
    assert!(p.live.talk.log.iter().any(|s|s.contains("Planung + Kontrolle") && s.contains("4.000/4.000") && s.contains("1550 / 900 / 1550")));
    assert_eq!(p.live.talk.undo.last().unwrap().report.as_ref().unwrap().network.count,1);
    assert_eq!((p.doc.clone(),p.sel,p.anchor),upper);
    p.undo_package()?;
    assert_eq!(p.book.plan(&p.doc,wall.id),&old);
    assert_eq!((p.doc.clone(),p.sel,p.anchor),upper);
    Ok(())
}

#[test]
#[cfg(windows)]
fn gpt_live_caption_is_not_a_command() -> R<()> {
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.service_sample(&c)?;
    let old=(p.doc.clone(),p.revision.epoch());
    let tx=simulated_input(&mut p);
    p.live.duplex=Some(Default::default());
    tx.send(Event::Connected).unwrap();
    tx.send(Event::Caption(false,"Putz 20 mm.".into())).unwrap();
    tx.send(Event::Caption(true,"Bitte prüfe".into())).unwrap();
    p.live.poll(&c);
    p.handle_pointer_speech(&c);
    p.tick_talk(&c)?;
    assert!(p.live.talk.queue.is_empty() && p.live.talk.inspection.is_none());
    let d=p.live.duplex.as_ref().unwrap();
    assert!(d.connected && d.model=="Putz 20 mm." && d.user=="Bitte prüfe");
    submit(&mut p,&c,&tx,Instant::now(),"Bitte prüfe den Wandanschluss.",vec![]);
    p.tick_talk(&c)?;
    assert_eq!(p.live.talk.inspection.as_ref().unwrap().0,208);
    assert_eq!((p.doc.clone(),p.revision.epoch()),old);
    let stop=p.live.mic.as_ref().unwrap().stop.clone();
    p.live.stop();
    assert!(stop.load(Ordering::Acquire) && p.live.duplex.is_none());
    Ok(())
}

#[test]
fn terrain_window_spoken_during_upper_floor_work() -> R<()> {
    terrain_window_speech(false)
}

#[cfg(windows)]
#[test]
#[ignore = "OpenAI API · zwei synthetische Sprachaufnahmen DE und IT"]
fn live_terrain_window_voice() -> R<()> {
    terrain_window_speech(true)
}

fn terrain_window_speech(online: bool) -> R<()> {
    for (it,words) in [(false,"Hebe dieses Fenster auf mindestens 90 Zentimeter über dem Gelände an."),
        (true,"Alza questa finestra ad almeno 90 centimetri sopra il terreno.")] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        p.live.talk.italian = it;
        let tx = simulated_input(&mut p);
        let old = p.doc.clone();
        let win = old.items.iter().find(|i|i.id==18).unwrap();
        let input = if online {
            #[cfg(windows)]
            {
                let mut session=crate::sprache::Dialog::start(Default::default(),it,true)?;
                let result=session.hear(api_sample(it,words),&AtomicBool::new(false))?;
                println!("{result:?}");
                result
            }
            #[cfg(not(windows))]
            unreachable!()
        } else { (words.to_owned(),vec![570]) };
        let at=Instant::now()-Duration::from_secs(8);
        for ms in (0..6400).step_by(50) {
            p.sample_pointer(Some(18),win.a,true);
            p.live.points.frames.back_mut().unwrap().at=at+Duration::from_millis(ms);
        }
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1.,2.));
        p.place(Pt::new(3.,4.));
        let upper=(p.doc.clone(),p.sel,p.anchor);
        #[cfg(windows)]
        let (channel,feedback)=mpsc::sync_channel(1);
        #[cfg(windows)]
        {
            let order=Auftrag::live(input.0,"terrain".into(),channel);
            tx.send(Event::Speech(at,order,input.1)).unwrap();
            p.live.poll(&c);
            p.handle_pointer_speech(&c);
        }
        #[cfg(not(windows))]
        submit(&mut p,&c,&tx,at,&input.0,input.1);
        assert_eq!(p.live.target.as_ref().map(|t|t.selection()),Some(18));
        p.tick_talk(&c)?;
        #[cfg(windows)]
        {
            let (id,spoken)=feedback.try_recv().unwrap();
            assert_eq!(id,"terrain");
            assert!(spoken.content().contains("949") && spoken.content().contains("900.3"));
        }
        let eg=p.book.plan(&p.doc,18);
        let after=eg.items.iter().find(|i|i.id==18).unwrap();
        let gap=p.book.site.opening_gap(eg,after,0.).unwrap();
        assert!((after.sill-0.949).abs()<1e-8,"{after:?} {gap:?}");
        assert_eq!(after.height,win.height);
        assert!((gap[0]-0.9003).abs()<1e-7 && (gap[1]-1.0938).abs()<1e-7);
        for other in old.items.iter().filter(|i|i.id!=18) {assert!(eg.items.contains(other));}
        assert!(p.live.talk.undo.last().unwrap().report.is_some());
        assert!(p.book.history.last().unwrap().changes.iter().any(|s|s.contains("Bestandsgelände")));
        let epoch=p.revision.epoch();
        p.live.talk.submit("Geländeabstand 90 cm".into());
        p.tick_talk(&c)?;
        assert!(p.raise_window(2.5,"Geländeabstand 250 cm".into()).is_err());
        assert_eq!(epoch,p.revision.epoch());
        p.undo_package()?;
        assert_eq!(&old,p.book.plan(&p.doc,18));
        assert_eq!((p.doc.clone(),p.sel,p.anchor),upper);
    }
    Ok(())
}

#[test]
fn spoken_ground_uses_outer_edge_and_preserves_floor() -> R<()> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_house();
    p.book.site = crate::gelaende::erdarbeit::hanghaus::project()?.1.site;
    p.live.open = true;
    p.live.talk.use_local();
    let tx = simulated_input(&mut p);
    let entry = p.doc.items.iter().find(|i| i.id == 13).unwrap().clone();
    let inner = p.doc.items.iter().find(|i| i.id == 14).unwrap();
    assert!(p.book.site.opening_gap(&p.doc, inner, 0.).is_none());
    // Außenkante bei Y=2-0,18. Referenz H1 = 640,10 + 0,01 X - 0,09 Y.
    for z in [0., 3.2] {
        let gap = p
            .book
            .site
            .opening_gap(&p.doc, &entry, z)
            .expect("Eingang H1");
        assert!(
            (gap[0] - (z - 0.0337)).abs() < 1e-7 && (gap[1] - (z - 0.0227)).abs() < 1e-7,
            "{gap:?}"
        );
    }
    let mut reversed = p.doc.clone();
    let host = reversed
        .items
        .iter_mut()
        .find(|w| w.id == entry.host)
        .unwrap();
    std::mem::swap(&mut host.a, &mut host.b);
    assert_eq!(
        p.book.site.opening_gap(&reversed, &entry, 0.),
        p.book.site.opening_gap(&p.doc, &entry, 0.)
    );
    let outline = crate::gelaende::Site::from_outline(&crate::platte::umriss(&p.doc)?, "Kataster")?;
    assert!(outline.opening_gap(&p.doc, &entry, 0.).is_none());
    p.sample_pointer(Some(entry.id), entry.a, true);
    let at = p.live.points.frames.back().unwrap().at - Duration::from_millis(570);
    assert!(p.switch_floor(1));
    let state = (p.doc.clone(), p.book.clone(), p.sel, p.revision.epoch());
    for (it, line, expected) in [
        (
            false,
            "Wie hoch liegt diese Tür über dem Gelände?",
            "23 bis 34 Millimeter unter",
        ),
        (
            true,
            "Quanto è alta questa porta rispetto al terreno?",
            "23 a 34 millimetri sotto",
        ),
    ] {
        p.live.talk.italian = it;
        submit(&mut p, &c, &tx, at, line, vec![570]);
        let answer = p.live.talk.next_spoken_answer().unwrap();
        assert!(answer.contains(expected), "{answer}");
    }
    assert_eq!(
        (p.doc.clone(), p.book.clone(), p.sel, p.revision.epoch()),
        state
    );
    Ok(())
}

#[test]
fn spoken_model_uses_visible_object_without_click() -> R<()> {
    let c = Context::default();
    let size = vec2(1024., 720.);
    let mut p = Plan::new(&c);
    p.sample_house();
    p.tool(Tool::Select);
    p.select(Some(21));
    p.view.yaw = 0.;
    p.aim_selection();
    p.perspective = true;
    p.view.renderer.set_cpu(true);
    p.live.open = true;
    p.live.talk.use_local();
    let tx = simulated_input(&mut p);
    let timer = Instant::now();
    loop {
        point_frame(&c, &mut p, size, pos2(8., 8.));
        if p.view.renderer.settled() {
            break;
        }
        assert!(timer.elapsed().as_secs() < 30);
        std::thread::sleep(Duration::from_millis(8));
    }
    let center = p.area.center();
    point_frame(&c, &mut p, size, center);
    let frame = p.live.points.frames.back().unwrap();
    let target = frame.hover.as_ref().expect("3D-Treffer");
    assert_eq!(target.id, 21);
    let question = match target.kind {
        Kind::Window => "Wie breit ist dieses Fenster?",
        Kind::Door => "Wie breit ist diese Tür?",
        Kind::Wall => "Wie lang ist diese Wand?",
        _ => unreachable!(),
    };
    let expected = format!("{:.0} Millimeter", target.a.dist(target.b) * 1000.);
    let at = frame.at - Duration::from_millis(700);
    let empty = p.area.left_bottom() + vec2(6., -6.);
    point_frame(&c, &mut p, size, empty);
    assert!(p
        .live
        .points
        .at(p.live.points.frames.back().unwrap().at)
        .is_err());
    submit(&mut p, &c, &tx, at, question, vec![700]);
    let answer = p.live.talk.next_spoken_answer().unwrap();
    assert!(answer.contains(&expected), "{answer}");
    assert_eq!(p.sel, Some(21));
    Ok(())
}

fn simulated_input(p: &mut Plan) -> mpsc::Sender<Event> {
    let (tx, events) = mpsc::channel();
    p.live.mic = Some(Mic {
        gate: Duplex::default(),
        stop: Arc::new(AtomicBool::new(false)),
        events,
    });
    p.live.talk.auto_speak = true;
    tx
}

fn submit(
    p: &mut Plan,
    c: &Context,
    tx: &mpsc::Sender<Event>,
    at: Instant,
    line: &str,
    marks: Vec<u32>,
) {
    tx.send(Event::Hearing).unwrap();
    tx.send(Event::Speech(at, line.into(), marks)).unwrap();
    p.live.poll(c);
    p.handle_pointer_speech(c);
}

#[test]
fn spoken_service_chain() -> R<()> {
    coordinate_by_audio(false,"Leitungen umlegen und Leuchte versetzen.".into(),vec![200,600,850,1200,1550])?;
    coordinate_by_audio(true,"Sposta la lampada e le linee elettriche.".into(),vec![])
}

#[test]
#[cfg(windows)]
#[ignore = "Lokale Spracherkennung mit eSpeak NG und Whisper"]
fn offline_service_chain() -> R<()> {
    for (it,words) in [(false,"Leitungen umlegen und Leuchte versetzen."),
        (true,"Sposta la lampada e le linee elettriche.")] {
        let mut session=crate::sprache::Dialog::start(Default::default(),it,false)?;
        let (text,marks)=session.hear(api_sample(it,words),&AtomicBool::new(false))?;
        println!("{text} {marks:?}");
        coordinate_by_audio(it,text,marks)?;
        let negative=if it {"Sposta la lampada e non deviare le linee."}
            else {"Leitungen umlegen und Leuchte nicht versetzen."};
        if let Ok((line,_))=session.hear(api_sample(it,negative),&AtomicBool::new(false)){
            println!("{negative} → {line}");
            let action=line.trim_end_matches(['.','!']).to_lowercase();
            assert!(!matches!(trasse::command(&action,it),Ok(Some(_))));
        }
    }
    Ok(())
}

fn coordinate_by_audio(it:bool,text:String,marks:Vec<u32>)->R<()> {
    let c=Context::default();
    let mut p=Plan::new(&c);
    p.service_sample(&c)?;
    let eg=p.doc.clone();
    p.live.talk.italian=it;
    let tx=simulated_input(&mut p);
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Line));
    p.place(Pt::new(1.,2.));
    #[cfg(windows)]
    let (channel,feedback)=mpsc::sync_channel(1);
    #[cfg(windows)]
    {
        let order=Auftrag::live(text,"route".into(),channel);
        tx.send(Event::Speech(Instant::now()-Duration::from_secs(5),order,marks)).unwrap();
        p.live.poll(&c);
        p.handle_pointer_speech(&c);
    }
    #[cfg(not(windows))]
    submit(&mut p,&c,&tx,Instant::now()-Duration::from_secs(5),&text,marks);
    p.tick_talk(&c)?;
    assert_eq!(p.live.talk.queue.len(),3);
    p.tick_talk(&c)?;
    p.place(Pt::new(2.,3.));
    let upper=p.doc.clone();
    let anchor=p.anchor;
    let start=Instant::now();
    while !p.live.talk.queue.is_empty() {
        p.tick_talk(&c)?;
        assert!(start.elapsed().as_secs()<60);
        std::thread::sleep(Duration::from_millis(5));
    }
    let r=&p.live.talk.inspection.as_ref().unwrap().1;
    assert_eq!((r.header_hits.count,r.network.count),(0,0));
    #[cfg(windows)]
    {
        let (id,spoken)=feedback.try_recv().unwrap();
        assert_eq!(id,"route");
        assert!(spoken.content().contains(if it {"Nessuna interferenza"} else {"Keine Leitungskollision"}));
        assert!(!spoken.content().contains("W-09") && !spoken.content().contains('#'));
        assert!(feedback.try_recv().is_err());
    }
    let reply=p.live.talk.next_spoken_answer().ok_or("Sprachantwort fehlt.")?;
    println!("{reply}");
    assert!(reply.contains("W-09") && reply.contains("#31"));
    assert_eq!(p.live.talk.routes.iter().map(|r|r.link).collect::<Vec<_>>(),[140,143,30]);
    let before = (p.book.clone(),p.axis(),p.revision.epoch(),p.sel);
    for (de,ita,check) in [
        ("Zeig mir den Durchbruch.", "Mostrami il foro.", "260"),
        ("Wo liegt der Durchbruch?", "Dove si trova il foro?", "2280"),
        ("Wie groß ist der Durchbruch?", "Quanto è grande il foro?", "240"),
        ("Ist der Durchbruch freigegeben?", "Il foro è approvato?", if it {"Nessuna autorizzazione"} else {"Keine Freigabe"}),
    ] {
        submit(&mut p,&c,&tx,Instant::now()-Duration::from_secs(2),if it {ita} else {de},vec![]);
        p.tick_talk(&c)?;
        let reply=p.live.talk.next_spoken_answer().unwrap();
        println!("{reply}");
        assert!(reply.contains(check),"{reply}");
    }
    for size in [vec2(1440.,900.),vec2(1280.,720.),vec2(1024.,620.)] {
        for _ in 0..4 {point_frame(&c,&mut p,size,pos2(8.,8.));}
        for section in [false,true] {
            let r=c.data(|d| d.get_temp::<Rect>(Id::new(("Anfrage",section)))).unwrap();
            assert!(Rect::from_min_size(Pos2::ZERO,size).contains_rect(r),"{r:?}");
            point_frame(&c,&mut p,size,r.center());
            let frame=p.live.points.frames.back().unwrap();
            assert_eq!((frame.floor,frame.hover.as_ref().map(|i|i.id)),(1,Some(9)),"{size:?} {section} {r:?}");
            let spoken = frame.at - Duration::from_millis(650);
            point_frame(&c,&mut p,size,pos2(8.,8.));
            let question = if it {"Quali fori sono previsti in questa parete?"}
                else {"Welche Durchbrüche hat diese Wand?"};
            submit(&mut p,&c,&tx,spoken,question,vec![650]);
            let answer = p.live.talk.next_spoken_answer().unwrap();
            assert!(answer.contains("260") && answer.contains("240"),"{answer}");
            assert_eq!(p.live.target.as_ref().unwrap().selection(),208);
        }
    }
    assert_eq!((p.book.clone(),p.axis(),p.revision.epoch(),p.sel),before);
    assert_eq!((&p.doc,p.anchor),(&upper,anchor));
    for _ in 0..3 {p.undo_package()?;}
    point_frame(&c,&mut p,vec2(1280.,720.),pos2(8.,8.));
    assert!(p.live.talk.review.is_none());
    assert_eq!(p.book.plan(&p.doc,208),&eg);
    assert_eq!(p.doc,upper);
    assert_eq!(p.anchor,anchor);
    Ok(())
}

#[test]
fn core_question_preserves_upper_floor() -> R<()> {
    check_core_questions(|_,q| Ok((q.to_string(),vec![650])))
}

#[cfg(windows)]
pub(super) fn api_sample(it: bool, q: &str) -> Vec<u8> {
    let mut wav = voice::sample_at(it, q, 155);
    // eSpeak schreibt bei stdout Platzhalter in die beiden Längenfelder.
    let len = wav.len() as u32;
    wav[4..8].copy_from_slice(&(len - 8).to_le_bytes());
    wav[40..44].copy_from_slice(&(len - 44).to_le_bytes());
    wav
}

#[cfg(windows)]
#[test]
#[ignore = "Kostenpflichtige OpenAI API, nur synthetische Sprachbeispiele"]
fn live_api_hanghaus() -> R<()> {
    let mut session: Option<(bool,crate::sprache::Dialog)> = None;
    check_core_questions(|it,q| {
        if session.as_ref().map(|s|s.0) != Some(it) {
            session = Some((it,crate::sprache::Dialog::start(Default::default(),it,true)?));
        }
        let wav=api_sample(it,q);
        let timer=Instant::now();
        let heard=session.as_mut().unwrap().1.hear(wav,&AtomicBool::new(false))?;
        println!("{heard:?} {:?}",timer.elapsed());
        Ok(heard)
    })
}

fn check_core_questions(mut hear: impl FnMut(bool,&str) -> R<(String,Vec<u32>)>) -> R<()> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.service_sample(&c)?;
    let id=p.live.target.as_ref().unwrap().selection();
    let w=p.doc.items.iter().find(|i|i.id==id).unwrap().clone();
    let tx=simulated_input(&mut p);
    let at=Instant::now()-Duration::from_secs(5);
    for ms in (0..4000).step_by(40) {
        p.sample_pointer(Some(id), w.a,true);
        p.live.points.frames.back_mut().unwrap().at=at+Duration::from_millis(ms);
    }
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Line));
    p.place(Pt::new(1.,2.));
    let old=(p.doc.clone(),p.book.clone(),p.anchor,p.revision.epoch());
    for (q,expect,it) in [
        ("Wie liegt diese Wand auf?", "7750.0 von 7750.0",false),
        ("Reicht diese Wand bis zur Decke?", "10000.0 von 10000.0",false),
        ("Come appoggia questa parete?", "7750.0 centimetri",true),
        ("Questa parete arriva al solaio?", "10000.0 centimetri",true),
    ] {
        p.live.talk.italian=it;
        let (line,marks)=hear(it,q)?;
        submit(&mut p,&c,&tx,at,&line,marks);
        let spoken=p.live.talk.next_spoken_answer().unwrap();
        assert!(spoken.contains(expect),"{spoken}");
        assert!(spoken.contains(if it {"Portata non verificata"} else {"Tragfähigkeit ungeprüft"}));
    }
    assert_eq!((p.doc.clone(),p.book.clone(),p.anchor,p.revision.epoch()),old);
    Ok(())
}

#[test]
fn speech_queue_answers_during_parallel_work_then_changes_only_the_pointed_wall() -> R<()> {
    use super::super::tests::{pending, response};
    for (it, size) in [(false,vec2(1280.,720.)), (true,vec2(1440.,900.))] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        p.live.talk.italian = it;
        let tx = simulated_input(&mut p);
        let at = Instant::now() - Duration::from_secs(8);
        let eg = p.live.target.as_ref().unwrap().selection();
        let door = p.doc.items.iter().find(|i| i.host == eg && i.kind == Kind::Door).unwrap().id;
        for (ms,id) in [(400,eg),(4400,door)] {
            p.sample_pointer(Some(id), Pt::new(1.,1.5), true);
            p.live.points.frames.back_mut().unwrap().at = at + Duration::from_millis(ms);
        }
        p.live.target = None;
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(2.,2.));
        p.place(Pt::new(4.,2.));
        let og = p.live.target.as_ref().unwrap().selection();
        let upper = (p.doc.clone(),p.sel,p.anchor);
        p.live.talk.submit("OG".into());
        let answers = pending(&mut p);
        let response_text = r#"{"antwort":"OK","innenwand":false,"spiegeln":false,"material":false}"#;
        answers.send((1,response(response_text))).unwrap();
        p.tick_talk(&c)?;
        let phrases = if it {
            ["Questa parete.", "Intonaco 20 mm.", "Quanto è larga questa porta?"]
        } else {
            ["Diese Wand.", "Putz 20 mm.", "Wie breit ist diese Tür?"]
        };
        for (i,phrase) in phrases.iter().enumerate() {
            submit(&mut p, &c, &tx, at + Duration::from_secs(2*i as u64), phrase,
                if i == 1 { vec![] } else { vec![400] });
        }
        assert_eq!(p.live.points.inbox.len(),2);
        assert_eq!(p.live.target.as_ref().unwrap().selection(),og);
        assert!(p.live.talk.job.is_some());
        assert!(p.live.talk.queue.is_empty());
        let out = c.run(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO,size)),
            ..Default::default()
        }, |ctx| p.live_bar(ctx));
        let title = format!("{} #{eg} · 2", if it { "In attesa" } else { "Wartet" });
        assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
            if t.galley.text()==title && s.clip_rect.contains(t.pos+t.galley.size()*0.5))));
        assert!(p.live.mic.as_ref().unwrap().gate.pause.load(Ordering::Acquire));
        assert!(p.live.talk.next_spoken_answer().unwrap().contains("900"));
        assert_eq!(p.book.walls[&eg].inside,15.);
        answers.send((0,response(response_text))).unwrap();
        p.tick_talk(&c)?;
        p.handle_pointer_speech(&c);
        assert_eq!(p.live.target.as_ref().unwrap().selection(),eg);
        assert_eq!(p.live.talk.queue.len(),1);
        p.tick_talk(&c)?;
        assert_eq!(p.book.walls[&eg].inside,20.);
        assert_eq!((p.doc.clone(),p.sel,p.anchor),upper);
        p.undo_package()?;
        assert_eq!(p.book.walls[&eg].inside,15.);
        assert_eq!((p.doc.clone(),p.sel,p.anchor),upper);
    }
    Ok(())
}

#[test]
fn speech_queue_selected_wall_and_pointed_undo_across_floors() -> R<()> {
    for it in [false,true] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        p.live.talk.italian = it;
        let tx = simulated_input(&mut p);
        let eg = p.live.target.as_ref().unwrap().selection();
        let at = Instant::now() - Duration::from_secs(8);
        p.select(Some(eg));
        p.sample_pointer(Some(9), Pt::new(5.6,1.5), true);
        p.live.points.frames.back_mut().unwrap().at = at + Duration::from_millis(400);
        let select = if it { "La parete selezionata." } else { "Die ausgewählte Wand." };
        p.live.target = None;
        submit(&mut p,&c,&tx,at,select,vec![400]);
        assert_eq!(p.live.target.as_ref().unwrap().selection(),eg);
        let change = if it { "Intonaco 20 mm." } else { "Putz 20 mm." };
        submit(&mut p,&c,&tx,at + Duration::from_secs(1),change,vec![]);
        p.tick_talk(&c)?;
        assert_eq!(p.book.walls[&eg].inside,20.);
        p.sample_pointer(Some(eg),Pt::new(1.,1.5),true);
        p.live.points.frames.back_mut().unwrap().at = at + Duration::from_millis(3400);
        p.live.target = None;
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(2.,2.));
        p.place(Pt::new(4.,2.));
        let og = p.live.target.as_ref().unwrap().selection();
        p.live.talk.submit(if it {"Parete interna"} else {"Innenwand"}.into());
        p.tick_talk(&c)?;
        let upper = (p.doc.clone(),p.sel,p.anchor,p.live.talk.history.clone());
        let no = if it { "Non annullare l'ultima modifica IA a questa parete." }
            else { "Mach den letzten KI-Schritt an dieser Wand nicht rückgängig." };
        let undo = if it { "Annulla l'ultima modifica IA a questa parete." }
            else { "Mach den letzten KI-Schritt an dieser Wand rückgängig." };
        let time = at + Duration::from_secs(3);
        assert!(p.point_sentence(time,no,&[400]).is_err());
        assert!(p.point_sentence(time,undo,&[]).is_err());
        assert_eq!(p.book.walls[&eg].inside,20.);
        submit(&mut p,&c,&tx,time,undo,vec![400]);
        assert_eq!(p.book.walls[&eg].inside,15.);
        assert_eq!(p.live.target.as_ref().unwrap().selection(),og);
        assert_eq!(p.live.talk.undo.last().unwrap().wall(),og);
        assert_eq!((p.doc.clone(),p.sel,p.anchor,p.live.talk.history.clone()),upper);
        assert!(p.live.talk.queue.is_empty() && p.live.talk.job.is_none());
        // Derselbe Treffer ist nach der ersten Rücknahme veraltet. Auch
        // ohne das gesprochene Kürzel darf kein älterer Stand folgen.
        let short = if it { "Annulla l'ultima modifica a questa parete." }
            else { "Mach die letzte Änderung an dieser Wand rückgängig." };
        assert!(p.point_sentence(time,short,&[400]).is_err());
        assert_eq!(p.book.walls[&eg].inside,15.);
        assert_eq!(p.live.target.as_ref().unwrap().selection(),og);
    }
    Ok(())
}

#[test]
#[cfg(windows)]
#[ignore = "OpenAI API, vier synthetische Aufnahmen, kein Mikrofon"]
fn live_api_selected_wall_and_pointed_undo() -> R<()> {
    let c = Context::default();
    for (it, select, undo) in [
        (false,"Die ausgewählte Wand.","Mach den letzten KI-Schritt an dieser Wand rückgängig."),
        (true,"La parete selezionata.","Annulla l'ultima modifica IA a questa parete."),
    ] {
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        p.live.talk.italian = it;
        let eg = p.live.target.as_ref().unwrap().selection();
        let tx = simulated_input(&mut p);
        let mut session = crate::sprache::Dialog::start(Default::default(), it, true)?;
        p.select(Some(eg));
        p.live.target = None;
        for (utterance, hit) in [(select,9),(undo,eg)] {
            let audio = api_sample(it,utterance);
            let at = Instant::now() - Duration::from_secs(6);
            p.live.points.frames.clear();
            for ms in (0..5500).step_by(50) {
                p.sample_pointer(Some(hit),Pt::new(1.,1.5),true);
                p.live.points.frames.back_mut().unwrap().at = at + Duration::from_millis(ms);
            }
            let (line,marks) = session.hear(audio,&AtomicBool::new(false))?;
            println!("{line} {marks:?}");
            assert_eq!(marks.len(),1);
            submit(&mut p,&c,&tx,at,&line,marks);
            assert!(p.live.talk.queue.is_empty(),"{:?}",p.live.talk.queue);
            assert_eq!(p.live.target.as_ref().map(Target::selection), Some(eg));
            if hit == 9 {
                p.live.talk.submit(if it {"Intonaco 20 mm"} else {"Putz 20 mm"}.into());
                p.tick_talk(&c)?;
                assert_eq!(p.book.walls[&eg].inside,20.);
            }
        }
        assert_eq!(p.book.walls[&eg].inside,15.,"{:?}",p.live.talk.log);
    }
    Ok(())
}

#[test]
fn speech_queue_lost_target_never_redirects_followups() -> R<()> {
    for failed_audio in [false,true] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let tx = simulated_input(&mut p);
        let at = Instant::now() - Duration::from_secs(8);
        let eg = p.live.target.as_ref().unwrap().selection();
        let before = (p.doc.clone(),p.book.clone(),p.revision.epoch());
        if failed_audio {
            tx.send(Event::Hearing).unwrap();
            tx.send(Event::LostTarget(at)).unwrap();
            tx.send(Event::Retry(at,"Keine Zeigezeit".into())).unwrap();
        } else {
            p.sample_pointer(Some(9),Pt::new(5.6,1.5),true);
            let frame = p.live.points.frames.back_mut().unwrap();
            frame.at = at + Duration::from_millis(400);
            frame.hover.as_mut().unwrap().height += 0.1;
            submit(&mut p,&c,&tx,at,"Diese Wand.",vec![400]);
        }
        for sec in [1,2] {
            submit(&mut p,&c,&tx,at + Duration::from_secs(sec),"Putz 20 mm.",vec![]);
            p.tick_talk(&c)?;
            assert!(p.live.talk.queue.is_empty() && p.live.talk.job.is_none());
            assert!(p.live.listening() && !p.live.points.lost.is_empty());
            assert_eq!((p.doc.clone(),p.book.clone(),p.revision.epoch()),before);
        }
        let now = at + Duration::from_secs(4);
        p.sample_pointer(Some(eg),Pt::new(1.,1.5),true);
        p.live.points.frames.back_mut().unwrap().at = now + Duration::from_millis(400);
        submit(&mut p,&c,&tx,now,"Diese Wand.",vec![400]);
        assert!(p.live.points.lost.is_empty());
        submit(&mut p,&c,&tx,now + Duration::from_secs(1),"Putz 20 mm.",vec![]);
        p.tick_talk(&c)?;
        assert_eq!(p.book.walls[&eg].inside,20.);
    }
    Ok(())
}

#[test]
fn speech_queue_keeps_separate_audio_gaps_in_one_frame() -> R<()> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.service_sample(&c)?;
    let tx = simulated_input(&mut p);
    let eg = p.live.target.as_ref().unwrap().selection();
    let at = Instant::now() - Duration::from_secs(8);
    let time = |s| at + Duration::from_secs(s);
    p.sample_pointer(Some(eg), Pt::new(1.,1.5), true);
    p.live.points.frames.back_mut().unwrap().at = time(2) + Duration::from_millis(400);
    for event in [
        Event::LostTarget(time(0)),
        Event::Speech(time(1), "Putz 20 mm.".into(), vec![]),
        Event::Speech(time(2), "Diese Wand.".into(), vec![400]),
        Event::Speech(time(3), "Putz 18 mm.".into(), vec![]),
        Event::LostTarget(time(4)),
        Event::Speech(time(5), "Putz 22 mm.".into(), vec![]),
    ] {
        tx.send(event).unwrap();
    }
    p.live.poll(&c);
    assert_eq!(p.live.points.lost, [time(0),time(4)]);
    p.handle_pointer_speech(&c);
    assert_eq!(p.live.points.lost,[time(4)]);
    assert_eq!(p.live.talk.queue,["Putz 18 mm."]);
    p.tick_talk(&c)?;
    assert_eq!(p.book.walls[&eg].inside,18.);
    for i in 6..1000 { p.live.points.lost_target(time(i)); }
    assert_eq!(p.live.points.lost,[time(4)]);
    Ok(())
}

#[test]
fn pointer_question_preserves_agent_and_drawing() -> R<()> {
    for it in [false, true] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        let wall = p.live.target.as_ref().unwrap().selection();
        let door = p
            .doc
            .items
            .iter()
            .find(|i| i.host == wall && i.kind == Kind::Door)
            .unwrap()
            .clone();
        let tx = simulated_input(&mut p);
        p.live.talk.italian = it;
        p.live.talk.submit("Putz 15 mm".into());
        let _pending = super::super::tests::pending(&mut p);
        let at = Instant::now() - Duration::from_secs(5);
        p.sample_pointer(Some(door.id), door.a, true);
        p.live.points.frames.back_mut().unwrap().at = at + Duration::from_millis(600);
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1., 2.));
        let before = (
            p.doc.clone(),
            p.book.clone(),
            p.sel,
            p.anchor,
            p.revision.epoch(),
        );
        let history = p.live.talk.history.clone();
        let question = if it {
            "Quanto è larga questa porta?"
        } else {
            "Wie breit ist diese Tür?"
        };
        submit(&mut p, &c, &tx, at, question, vec![600]);
        assert!(p.live.talk.job.is_some());
        assert_eq!(p.live.target.as_ref().unwrap().selection(), wall);
        assert!(p.live.talk.queue.is_empty() && p.live.points.inbox.is_empty());
        assert_eq!(p.live.talk.history, history);
        let reply = p.live.talk.next_spoken_answer().unwrap();
        assert!(
            reply.contains(if it {
                "Larghezza 900 millimetri"
            } else {
                "Breite 900 Millimeter"
            }),
            "{reply}"
        );
        // Unklare Zeiten dürfen nie auf die früher gebundene Wand zurückfallen.
        submit(&mut p, &c, &tx, at, question, vec![]);
        assert!(!p.live.talk.next_spoken_answer().unwrap().contains("900"));
        p.live.talk.general = true;
        let q = if it {
            "Dimmi, quanto è alta questa porta?"
        } else {
            "Sag mal, wie hoch ist diese Tür?"
        };
        submit(&mut p, &c, &tx, at, q, vec![600]);
        let reply = p.live.talk.next_spoken_answer().unwrap();
        assert!(reply.contains("2100"), "{reply}");
        assert!(p.live.talk.queue.is_empty());
        p.live.talk.general = false;
        assert_eq!(
            (
                p.doc.clone(),
                p.book.clone(),
                p.sel,
                p.anchor,
                p.revision.epoch()
            ),
            before
        );
        p.live.talk.job = None;
        p.live.talk.submit(
            if it {
                "Quanto è spessa questa parete?"
            } else {
                "Wie dick ist diese Wand?"
            }
            .into(),
        );
        p.live.talk.submit(
            if it {
                "Questa parete è portante?"
            } else {
                "Ist diese Wand tragend?"
            }
            .into(),
        );
        p.live.talk.reply_due = true;
        p.tick_talk(&c)?;
        assert_eq!(p.live.talk.queue.len(), 1);
        p.tick_talk(&c)?;
        assert!(p.live.talk.queue.is_empty());
        assert!(p.live.talk.next_spoken_answer().unwrap().contains("280"));
        let answer = p.live.talk.next_spoken_answer().unwrap();
        assert!(p.live.talk.reply_due);
        assert_eq!(p.live.talk.history, history);
        assert!(answer.contains(if it {
            "Portata non verificata"
        } else {
            "Tragfähigkeit ungeprüft"
        }));
        // Ist das gezeigte Türmaß inzwischen anders, keine alte Zahl ausgeben.
        p.live
            .points
            .frames
            .back_mut()
            .unwrap()
            .hover
            .as_mut()
            .unwrap()
            .height += 0.1;
        submit(&mut p, &c, &tx, at, question, vec![600]);
        let changed = p.live.talk.next_spoken_answer().unwrap();
        assert!(
            changed.contains(if it { "cambiato" } else { "geändert" }),
            "{changed}"
        );
        p.live.talk.answers_due.push_back(answer);
        p.live.stop();
        assert!(p.live.talk.answers_due.is_empty());
    }
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "Gespeichertes Astra-Konto, synthetisches Audio und Hanghaus, keine Mikrofonaufnahme"]
fn live_spoken_hanghaus_parallel() -> R<()> {
    parallel_hanghaus(false)
}

#[cfg(windows)]
#[test]
#[ignore = "Kostenpflichtige OpenAI API und gespeichertes Astra-Konto, nur synthetisches Hanghaus"]
fn live_transcribe_and_astra_parallel() -> R<()> {
    parallel_hanghaus(true)
}

#[cfg(windows)]
fn parallel_hanghaus(online: bool) -> R<()> {
    let c = Context::default();
    let mut p = Plan::new(&c);
    let (d, mut b) = crate::gelaende::erdarbeit::hanghaus::project()?;
    crate::netze::sample_link(&mut b, 1, 3., 1.15);
    p.load_project(d, b, "Wohnhaus am Hang");
    assert!(p.switch_floor(1));
    p.live.open = true;
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(1., 1.5));
    p.place(Pt::new(5., 1.5));
    let eg = p.doc.clone();
    let wall = eg.items.last().unwrap().clone();
    p.tool(Tool::Select);
    let tx = simulated_input(&mut p);
    p.live.talk.active = true;
    p.live.talk.parallel = true;
    p.live.talk.account = Some(p.konto.astra_account()?);
    p.live.target = None;

    let mut reserve = crate::sprache::Preparation::default();
    reserve.prepare(false);
    let words="Mach aus dieser Wand eine tragende Innenwand mit fünfundzwanzig Zentimeter Ziegel und Tür mittig neunzig Zentimeter. Prüfe den Anschluss an die Decke und arbeite die Details aus.";
    let audio = if online {
        api_sample(false, "Mach aus dieser Wand eine Innenwand mit fünfundzwanzig Zentimeter Ziegel. Sie soll tragend sein. Setze mittig eine neunzig Zentimeter Tür ein. Prüfe den Anschluss an die Decke und arbeite die Details aus.")
    } else {
        voice::sample(false, words)
    };
    let worker = std::thread::spawn(move || -> R<_> {
        let mut session = crate::sprache::Dialog::start(reserve,false,online)?;
        let (line, marks) = session.hear(audio, &AtomicBool::new(false))?;
        Ok((session, line, marks))
    });
    let at = Instant::now() - Duration::from_secs(14);
    for ms in (0..1600).step_by(50) {
        p.live.points.frames.push_back(Sample {
            at: at + Duration::from_millis(ms),
            pos: wall.a,
            hover: Some(wall.clone()),
            selected: None,
            floor: 1,
        });
    }
    assert!(p.switch_floor(2));
    p.tool(Tool::Draw(Kind::Wall));
    p.place(Pt::new(2., 2.));
    p.place(Pt::new(3., 3.));
    let og = p.doc.items.last().unwrap().clone();
    let (mut session, line, marks) = worker.join().unwrap()?;
    println!("Sprachauftrag {line} {marks:?}");
    // Nur ein vollständig erkanntes synthetisches Raumdetail übermitteln.
    let parsed = direkt::parse(&line, false)?.action;
    assert!(
        parsed.tragend
            && parsed.ziegel
            && parsed.anschluss
            && parsed.kern_mm == Some(250)
            && parsed.tuer_mm == Some(900)
    );
    submit(
        &mut p,
        &c,
        &tx,
        at,
        &line,
        marks,
    );
    assert_eq!(p.live.target.as_ref().unwrap().selection(), wall.id);
    p.tick_talk(&c)?;
    assert!(p.live.talk.job.as_ref().unwrap().parallel);
    p.place(Pt::new(4., 3.));
    let upper = p.doc.clone();
    let anchor = p.anchor;
    let q = "Wie lang ist diese Wand?";
    let question = if online { api_sample(false, q) } else { voice::sample(false, q) };
    let at = Instant::now() - Duration::from_secs(4);
    for ms in (0..3800).step_by(50) {
        p.live.points.frames.push_back(Sample {
            at: at + Duration::from_millis(ms),
            pos: og.a,
            hover: Some(og.clone()),
            selected: None,
            floor: 2,
        });
    }
    let question_started = Instant::now();
    let (line, marks) = session.hear(question, &AtomicBool::new(false))?;
    println!("Maßfrage {line} nach {:?}", question_started.elapsed());
    assert!(auskunft::Question::parse(&line).is_some(), "{line}");
    submit(
        &mut p,
        &c,
        &tx,
        at,
        &line,
        marks,
    );
    let reply = p.live.talk.next_spoken_answer().ok_or("Maßantwort fehlt")?;
    println!("OG {reply}");
    assert!(reply.contains("1414 Millimeter"));
    assert!(voice::sample(false, &reply).len() > 44);
    assert_eq!(p.live.target.as_ref().unwrap().selection(), wall.id);
    assert!(p.live.talk.history.is_empty());
    let order="Leitungen umlegen und Leuchte versetzen.";
    let audio=if online {api_sample(false,order)} else {voice::sample_at(false,order,155)};
    let (line,marks)=session.hear(audio,&AtomicBool::new(false))?;
    println!("Koordination {line}");
    let action=line.trim_end_matches(['.','!']).to_lowercase();
    assert_eq!(trasse::command(&action,false)?,Some(trasse::Command::Coordinate));
    submit(&mut p,&c,&tx,Instant::now()-Duration::from_secs(5),&line,marks);
    let timer = Instant::now();
    while p.live.talk.job.is_some() || p.live.talk.route.is_some() || !p.live.talk.queue.is_empty() || !p.live.points.inbox.is_empty()
    {
        p.handle_pointer_speech(&c);
        p.tick_talk(&c)?;
        if timer.elapsed().as_secs() > 180 {
            return Err("Zeitlimit".into());
        }
        std::thread::sleep(Duration::from_millis(35));
    }
    println!("{:?}", p.live.talk.log);
    assert_eq!(p.live.talk.history.len(), 1);
    assert!(p
        .live
        .talk
        .log
        .iter()
        .any(|s| s.contains("Planung + Kontrolle")
            && s.contains("4.000/4.000")
            && s.contains("1550 / 900 / 1550")));
    assert_eq!(
        p.book.feet[&wall.id],
        crate::platte::boden::Foot::Tragabsicht
    );
    assert_eq!(p.book.walls[&wall.id].core, 250.);
    let r = &p.live.talk.inspection.as_ref().unwrap().1;
    assert_eq!((r.network.count, r.header_hits.count), (0, 0));
    assert_eq!(p.live.talk.routes.len(), 2);
    let reply=p.live.talk.readback().unwrap();
    assert!(reply.contains("Leuchte #31") && reply.contains("W-09"));
    p.undo_package()?;
    assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.header_hits.count,1);
    assert_eq!(p.doc, upper);
    assert_eq!(p.anchor, anchor);
    p.undo_package()?;
    assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count, 1);
    p.undo_package()?;
    assert_eq!(p.book.plan(&p.doc, wall.id), &eg);
    assert_eq!(p.doc, upper);
    assert_eq!(p.anchor, anchor);
    Ok(())
}
