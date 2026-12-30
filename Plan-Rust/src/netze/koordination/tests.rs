use super::route::evaluate;
use super::*;
fn sample() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_coordination();
    p
}
fn direct(p: &Plan) -> Vec<Hit> {
    let c = p.network.coord.cfg;
    let g = &p.network.draft;
    findings(c.axis(g, &p.book).unwrap(), c, g, &p.doc, &p.book)
}
#[test]
fn drei_kollisionen_zwei_reserven_und_zwei_getrennte_wege() {
    let mut p = sample();
    let hits = direct(&p);
    assert_eq!(hits.len(), 5);
    assert_eq!(hits.iter().filter(|h| h.hard).count(), 3);
    for (i, h) in hits.iter().enumerate() {
        assert!((h.p.x - 2. * (i as f64 + 1.)).abs() < EPS);
        assert!((h.z - 2.45).abs() < EPS);
        assert_eq!(h.depth, 0.16);
    }
    let st = &p.network.coord;
    let ways = &st.study.as_ref().unwrap().ways;
    assert_eq!(ways.len(), 2);
    assert!(ways[0].via[0].y < 4. && ways[1].via[0].y > 4.);
    let c = st.cfg;
    let g = &p.network.draft;
    let axis = c.axis(g, &p.book).unwrap();
    for w in ways {
        let q = evaluate(&w.via, axis, c, g, &p.doc, &p.book);
        assert!(q.free());
        assert!(q.length > axis.length());
        assert_eq!(q.bends, 2);
    }
    p.network.coord.cfg.tray = 0.;
    assert_eq!(direct(&p).len(), 3);
    p.network.coord.cfg.tray = 40.;
    p.network.coord.cfg.part = 0.;
    assert_eq!(direct(&p).len(), 3);
}
#[test]
fn manuell_verwerfen_einfuegen_und_ruecknahme() {
    let mut p = sample();
    let before = p.doc.clone();
    let mut e = std::mem::take(&mut p.network);
    let g = e.draft.clone();
    e.coord.index = 1;
    e.coord.reject();
    assert_eq!(g, e.draft);
    assert_eq!(e.coord.study.as_ref().unwrap().ways.len(), 1);
    let d = &p.doc;
    let b = &p.book;
    e.coord.search(&g, d, b, true).unwrap();
    assert!(e.coord.stage(&g, d, b).is_err());
    let via = vec![Pt::new(0.8, 1.3), Pt::new(11.2, 1.3)];
    let chosen = e.coord.index;
    assert_eq!(
        e.coord.study.as_ref().unwrap().ways[chosen].title,
        "Manuell"
    );
    e.coord.study.as_mut().unwrap().ways[chosen].via = via;
    e.draft = e.coord.stage(&g, d, b).unwrap();
    assert_eq!(e.draft.links.len(), 3);
    assert_eq!(e.draft.points.len(), 4);
    assert!(e.draft.links.values().all(|l| l.size == [250., 150.]));
    assert!((e.draft.analyze(d, b).length - 15.8).abs() < EPS);
    p.finish_network(&e).unwrap();
    assert_eq!(p.doc, before);
    assert_eq!(p.book.network, e.draft);
    p.history(false);
    assert!(p.book.network.is_empty());
    assert_eq!(p.doc, before);
}
#[test]
fn verschobene_wand_sperrt_alte_wege_neuberechnung_und_kein_weg() {
    let mut p = sample();
    let g = &mut p.network.draft;
    let st = &mut p.network.coord;
    let old = st.study.as_ref().unwrap().ways[0].via.clone();
    p.doc.items[4].a.y = 0.1;
    assert!(st.stale(g, &p.doc, &p.book));
    assert!(st
        .stage(g, &p.doc, &p.book)
        .unwrap_err()
        .contains("neu berechnen"));
    st.search(g, &p.doc, &p.book, false).unwrap();
    assert!(!st.stale(g, &p.doc, &p.book));
    assert_ne!(st.study.as_ref().unwrap().ways[0].via, old);
    assert!(st.stage(g, &p.doc, &p.book).is_ok());
    g.links.clear();
    p.doc.items[4].b.y = 7.9;
    st.search(g, &p.doc, &p.book, false).unwrap();
    assert!(st.study.as_ref().unwrap().ways.is_empty());
    assert!(st.stage(g, &p.doc, &p.book).is_err());
    assert!(g.links.is_empty());
}
#[test]
fn durchbruch_bleibt_anfrage_mit_objektbezug() {
    let mut p = sample();
    let hits = direct(&p);
    let c = p.network.coord.cfg;
    let d = p.doc.clone();
    assert!(Inquiry::new(c, &hits[4]).is_none());
    let r = Inquiry::new(c, &hits[0]).unwrap();
    assert!(r.current(&p.network.draft, &p.doc, &p.book));
    assert_eq!(r.size, [450., 350.]);
    p.network.draft.inquiries.push(r);
    let e = std::mem::take(&mut p.network);
    p.finish_network(&e).unwrap();
    let (doc, b) =
        crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(doc, d);
    let r = &b.network.inquiries[0];
    assert!(r.current(&b.network, &doc, &b));
    let view = r.wall_request(&doc, &b).unwrap();
    assert_eq!((view.wall, view.floor), (5, 0));
    assert!((view.station - 1.8).abs() < EPS);
    let mut changed = doc.clone();
    changed.items.push(crate::kern::Item {
        kind: Kind::Window, host: 5, id: 90, sill: 1.9, height: 0.9,
        a: Pt::new(2., 3.8), b: Pt::new(2., 4.3), ..Default::default()
    });
    assert!(!r.current(&b.network, &changed, &b));
    assert!(r.wall_request(&changed, &b).is_none());
    changed.items.pop();
    changed.items[4].b.y = 4.1;
    assert!(r.wall_request(&changed, &b).is_none());
    let mut removed = b.clone();
    removed.network.inquiries.clear();
    assert!(r.wall_request(&doc, &removed).is_none());
    p.doc.items[4].a.x += 0.7;
    p.doc.items[4].b.x += 0.7;
    assert!(!r.current(&b.network, &p.doc, &b));
    let mut invalid = b.network.clone();
    invalid.inquiries[0].size[0] = f64::NAN;
    assert!(invalid.validate().is_err());
}
#[test]
fn deckenoeffnung_und_echte_hoehe_beim_kreuzen() {
    use crate::baukoerper::{Body, Cut, Kind as BodyKind};
    let mut p = sample();
    p.doc.items.clear();
    let mut body = Body::new(
        BodyKind::Slab,
        vec![
            Pt::new(3., 3.),
            Pt::new(4., 3.),
            Pt::new(4., 5.),
            Pt::new(3., 5.),
        ],
        &p.book,
    );
    body.z = 2.5;
    p.book.volumes.bodies.push(body);
    assert!(direct(&p)[0].hard);
    p.book.volumes.bodies[0]
        .cuts
        .push(Cut::new(Pt::new(3.1, 3.2), Pt::new(3.9, 4.8)));
    let vertical = Edge {
        a: Pt::new(3.5, 4.),
        b: Pt::new(3.5, 4.),
        z0: 1.,
        z1: 3.,
    };
    let body = &p.book.volumes.bodies[0];
    assert!(volume_hit(vertical, 0.1, 0.1, body, &p.book).is_none());
    let shifted = Edge {
        a: Pt::new(3.05, 4.),
        b: Pt::new(3.05, 4.),
        ..vertical
    };
    assert!(volume_hit(shifted, 0.1, 0.1, body, &p.book).is_some());
    p.book.volumes.bodies.clear();
    for (z, count, hard) in [(2.45, 1, true), (2.60, 1, false), (2.85, 0, false)] {
        let g = &mut p.network.draft;
        let b = &p.book;
        let x = g.add(Power, 1, Source, 0, b, Pt::new(2., 2.), z);
        let y = g.add(Power, 1, Light, 0, b, Pt::new(2., 6.), z);
        let id = g.connect(x, y, b).unwrap();
        let hits = direct(&p);
        assert_eq!(hits.len(), count);
        if count > 0 {
            assert_eq!(hits[0].hard, hard);
            assert!(!hits[0].structure)
        }
        p.network.draft.links.remove(&id);
    }
}
#[test]
fn gefaelle_und_freigabezone_gelten_auch_fuer_handzeichnung() {
    let mut p = sample();
    p.doc.items.clear();
    let g = &mut p.network.draft;
    let c = &mut p.network.coord;
    g.links.clear();
    g.points.get_mut(&1).unwrap().s = Drain;
    let t = g.points.get_mut(&2).unwrap();
    t.s = Drain;
    t.role = Tap;
    c.search(g, &p.doc, &p.book, true).unwrap();
    assert!(c.stage(g, &p.doc, &p.book).is_err());
    g.points.get_mut(&2).unwrap().z += 0.4;
    c.search(g, &p.doc, &p.book, true).unwrap();
    c.study.as_mut().unwrap().ways[0].via = vec![Pt::new(6., 0.)];
    assert!(c.stage(g, &p.doc, &p.book).is_err());
    c.study.as_mut().unwrap().ways[0].via = vec![Pt::new(6., 1.)];
    let graph = c.stage(g, &p.doc, &p.book).unwrap();
    assert!(graph
        .links
        .values()
        .all(|l| graph.points[&l.a].z > graph.points[&l.b].z));
    assert!((graph.points[&4].z - 2.65).abs() < EPS);
}
#[test]
fn neue_hindernisse_erhalten_handgriff_und_sperren_seinen_verlauf() {
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.sample_coordination();
    let way = &mut p.network.coord.study.as_mut().unwrap().ways[0];
    way.manual = true;
    let kept = way.via.clone();
    p.doc.items[4].a.y = 0.1;
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 620.))),
            focused: true,
            ..Default::default()
        },
        |c| p.network_ui(c),
    );
    let e = &p.network;
    assert!(e.info.contains("neu berechnet"));
    let state = &e.coord;
    assert!(!state.stale(&e.draft, &p.doc, &p.book));
    assert_eq!(state.study.as_ref().unwrap().ways[state.index].via, kept);
    assert!(state.stage(&e.draft, &p.doc, &p.book).is_err());
    assert_eq!(e.draft.links.len(), 1);
}
#[test]
fn rechteckiger_steigstrang_muss_mit_beiden_kanten_durch_die_oeffnung() {
    let plate = crate::gebaeude::Plate::from_outline(
        vec![
            Pt::new(0., 0.),
            Pt::new(6., 0.),
            Pt::new(6., 5.),
            Pt::new(0., 5.),
        ],
        false,
    );
    let e = Edge {
        a: Pt::new(3., 2.),
        b: Pt::new(3., 2.),
        z0: 2.,
        z1: 4.,
    };
    let hole = Some((Pt::new(2.8, 1.8), Pt::new(3.2, 2.2)));
    assert!(plate_hit(e, 0.12, 0.09, &plate, 3., hole.as_slice(), &[]).is_none());
    assert!(plate_hit(e, 0.23, 0.09, &plate, 3., hole.as_slice(), &[]).is_some());
    assert!(plate_hit(e, 0.12, 0.23, &plate, 3., hole.as_slice(), &[]).is_some());
    assert!(plate_hit(e, 0.12, 0.09, &plate, 3., &[], &[]).is_some());
}
#[test]
fn maus_zieht_einen_vorschlag_ohne_die_zweite_variante_zu_aendern() {
    let ctx = Context::default();
    let mut p = Plan::new(&ctx);
    p.sample_coordination();
    let before = p.network.coord.study.as_ref().unwrap().ways.clone();
    let mut frame = 0;
    let mut run = |p: &mut Plan, events: Vec<Event>| {
        frame += 1;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 620.))),
                time: Some(frame as f64 / 30.),
                events,
                focused: true,
                ..Default::default()
            },
            |c| p.network_ui(c),
        );
    };
    for _ in 0..4 {
        run(&mut p, vec![])
    }
    let start = p.network.coord.test_handle.unwrap();
    let end = start + vec2(0., -13.);
    let click = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    run(&mut p, vec![Event::PointerMoved(start)]);
    run(&mut p, vec![click(start, true)]);
    run(&mut p, vec![Event::PointerMoved(end)]);
    run(&mut p, vec![click(end, false)]);
    let after = &p.network.coord.study.as_ref().unwrap().ways;
    assert!(after[0].manual);
    assert!(after[0].via[0].y < before[0].via[0].y);
    assert_eq!(after[1].via, before[1].via);
    assert!(p.book.network.is_empty());
    assert_eq!(p.network.draft.links.len(), 1);
}
/// BIM-47 · Öffnungen in der Dachplatte. Handrechnung in
/// Plan-Rust/Test/BIM-47/Handrechnung.md, Abschnitt 2. Lichtkuppel 1,20 × 1,20 m
/// bei 6 / 4, Lüfter Ø 200 mm bei 9 / 4.
#[test]
fn dacheinbauten_oeffnen_die_dachplatte_fuer_leitungen() {
    use crate::dacheinbau::tests::platte::{drei, flach_auf_platte};
    let mut p = flach_auf_platte();
    let steig = |x: f64, z1: f64| Edge { a: Pt::new(x, 4.), b: Pt::new(x, 4.), z0: 2., z1 };
    // Nur die Dachplatte zählt. Ohne Reserve, damit das Maß allein entscheidet.
    let treffer = |b: &Book, d: &Doc, e: Edge, size: [f64; 2]| {
        let c = Config { size, tray: 0., part: 0., ..Default::default() };
        findings(e, c, &b.network, d, b).into_iter().find(|h| h.title == "Dachplatte")
    };
    let oben = p.book.house.as_ref().unwrap().levels[0].clear;
    let kanal = steig(6., oben + 1.);
    assert!(treffer(&p.book, &p.doc, kanal, [250., 150.]).unwrap().hard);
    p.dacheinbau_setzen(&drei()).unwrap();
    let (d, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    for b in [&p.book, &b] {
        assert!(treffer(b, &d, kanal, [250., 150.]).is_none());
        // Kante bei 6,45 + 0,125 = 6,575 m liegt noch vor 6,60 m, 6,605 m nicht.
        assert!(treffer(b, &d, steig(6.45, oben + 1.), [250., 150.]).is_none());
        assert!(treffer(b, &d, steig(6.48, oben + 1.), [250., 150.]).unwrap().hard);
        // Ecke bei 70,7 mm passt in den Lüfter mit 100 mm Radius, 106,1 mm nicht.
        assert!(treffer(b, &d, steig(9., oben + 1.), [100., 100.]).is_none());
        assert!(treffer(b, &d, steig(9., oben + 1.), [150., 150.]).unwrap().hard);
    }
    // Waagerecht in der Platte: Die Öffnung endet bei 6,60 m, der Rest bis 7 m
    // hat seine Mitte bei 6,80 m.
    let z = oben + 0.1;
    let quer = |x: f64| Edge { a: Pt::new(5.5, 4.), b: Pt::new(x, 4.), z0: z, z1: z };
    assert!(treffer(&p.book, &p.doc, quer(6.5), [100., 100.]).is_none());
    let h = treffer(&p.book, &p.doc, quer(7.), [100., 100.]).unwrap();
    assert!(h.hard && (h.p.x - 6.8).abs() < 1e-6, "{h:?}");
    p.history(false);
    assert!(treffer(&p.book, &p.doc, kanal, [250., 150.]).is_some());
}
/// BIM-47 · Dreieckiger Luftraum mit der Schräge x + y = 5. Die Ecke der
/// Leitung liegt bei 2,6 + 1,6 = 4,2 im Luftraum und bei 3,05 + 2,05 = 5,1
/// über der Platte.
#[test]
fn luftraum_ist_frei_und_seine_schraege_begrenzt_die_leitung() {
    let eck = |x: f64, y: f64| vec![Pt::new(0., 0.), Pt::new(x, 0.), Pt::new(x, y), Pt::new(0., y)];
    let plate = crate::gebaeude::Plate::from_outline(eck(6., 5.), false);
    let ring = vec![vec![Pt::new(2., 1.), Pt::new(4., 1.), Pt::new(2., 3.)]];
    let steig = |x: f64, y: f64| Edge { a: Pt::new(x, y), b: Pt::new(x, y), z0: 2., z1: 4. };
    assert!(plate_hit(steig(2.5, 1.5), 0.1, 0.1, &plate, 3., &[], &ring).is_none());
    assert!(plate_hit(steig(2.95, 1.95), 0.1, 0.1, &plate, 3., &[], &ring).is_some());
    // Zwei aneinandergrenzende Öffnungen bilden eine gemeinsame.
    let treppe = [(Pt::new(1., 1.), Pt::new(2., 3.))];
    assert!(plate_hit(steig(2., 1.5), 0.1, 0.1, &plate, 3., &treppe, &ring).is_none());
    assert!(plate_hit(steig(2., 1.5), 0.1, 0.1, &plate, 3., &treppe, &[]).is_some());
}

/// Vier Geschosse mit 3 m Abstand. Höhen im Test relativ zum Kellerboden.
#[test]
fn trasse_an_rampe_schachtgrube_und_zugende() {
    use crate::fensterprobe::{erschliessungsbild as haus, schornsteinbild as kamin};
    let (d, b) = haus::modell();
    let mut plan = Box::new(Plan::new(&Context::default()));
    plan.load_project(d, b, "Kollisionsprüfung");
    for v in [haus::aufzug(), haus::rampe()] {
        haus::auftrag(&v).ausfuehren(&mut plan).unwrap();
    }
    let mut zug = kamin::zug();
    zug["angabe"]["ort"] = serde_json::json!({"x":17.0,"y":9.0});
    kamin::tu(&mut plan, &zug);
    let b = &plan.book;
    let h = b.house.as_ref().unwrap();
    let c = Config { size: [100., 100.], tray: 0., part: 0., ..Default::default() };
    let quer = |x, y: f64, z: f64| {
        let z = h.z(0) + z;
        Edge { a: Pt::new(x,y-0.25), b: Pt::new(x,y+0.25), z0: z, z1: z }
    };
    let oben = h.top() - h.z(0) + 1.6;
    for (e, soll) in [
        (quer(4.,5.,2.8), Some("rampe/1")),
        (quer(4.,5.,2.64), None),
        (quer(6.,1.25,1.18), Some("rampe/1")), // Handlauf bei 0,30 + 0,90
        (quer(9.8,7.9,-1.4), Some("schacht/1")),
        (quer(9.8,7.9,-1.51), None),
        (quer(9.8,7.9,7.), Some("schacht/1")),
        (quer(10.86,7.9,7.), None),
        (quer(17.,9.,oben-0.01), Some("schornstein/1")),
        (quer(17.,9.,oben+0.06), None),
    ] {
        let hits = findings(e,c,&b.network,&plan.doc,b);
        assert_eq!(hits.len(),usize::from(soll.is_some()),"{e:?} · {hits:?}");
        if let Some(key) = soll {
            assert_eq!(hits[0].key,key);
            assert!(hits[0].hard && !hits[0].structure);
        }
    }
    let steig = Edge { a: Pt::new(17.,9.), b: Pt::new(17.,9.), z0:h.top()-0.5, z1:h.top()+0.5 };
    let hits = findings(steig,c,&b.network,&plan.doc,b);
    assert_eq!(hits.len(),1,"{hits:?}");
    assert_eq!(hits[0].key,"schornstein/1");
    assert_eq!(hits[0].geschoss,Some(3));
}
