use super::*;
#[test]
fn hanghaus_spuele_fenster_unterkante() -> Result<(), String> {
    let mut p = Plan::new(&Context::default());
    p.kitchen_wall_case()?;
    let g = p.book.network.clone();
    let tap = g
        .points
        .values()
        .find(|n| n.s == Water && n.role == Tap)
        .unwrap();
    // Auslass 20 mm innerhalb der Laibung, benachbarter Elektrobogen außerhalb.
    let mut w = crate::kern::opening(&p.doc, 9, tap.p + Pt::new(0., 0.18), Kind::Window, 0.40)?;
    w.sill = 0.5;
    w.height = 0.65;
    assert!(!p.execute(&[crate::kern::Op::Add { item: w.clone() }]));
    assert!(
        p.notice.as_ref().unwrap().0.contains("Trinkwasser"),
        "{:?}",
        p.notice
    );
    assert_eq!(p.book.network, g);
    w.sill = 1.4;
    assert!(
        p.execute(&[crate::kern::Op::Add { item: w }]),
        "{:?}",
        p.notice
    );
    p.history(false);
    assert_eq!(p.book.network, g);
    Ok(())
}
#[test]
fn hanghaus_spuele_anschluss_als_eine_aenderung() -> Result<(), String> {
    let mut p = Plan::new(&Context::default());
    p.kitchen_wall_case()?;
    let full = p.book.network.clone();
    assert!(p.connect_sink(9).is_err());
    assert_eq!(full, p.book.network);
    let mut g = full.clone();
    g.links.retain(|_, l| full.points[&l.a].s == Power);
    g.points.retain(|_, n| n.s == Power || n.role == Source);
    p.book.network = g.clone();
    let source = g.points.values().find(|n| n.s == Drain).unwrap().id;
    p.book.network.points.remove(&source);
    let missing = p.book.network.clone();
    assert!(p.connect_sink(9).unwrap_err().contains("Abwasser"));
    assert_eq!(p.book.network, missing);
    p.book.network = g.clone();
    p.book.network.points.get_mut(&source).unwrap().z = 0.1;
    let adverse = p.book.network.clone();
    assert!(p.connect_sink(9).unwrap_err().contains("unter"));
    assert_eq!(p.book.network, adverse);
    p.book.network = g.clone();
    p.select(Some(9));
    assert!(p.furniture_command("Spüle anschließen"));
    let ready = &p.book.network;
    assert_eq!(ready.links.len(), full.links.len(), "{:?}", p.notice);
    let (at, u, _) = p.sink_at(9)?;
    let row = p
        .book
        .volumes
        .furniture
        .iter()
        .find(|f| f.sink_zone().is_some())
        .unwrap();
    assert!(ready.sink_fits(row, u * 0.04));
    assert!(!ready.sink_fits(row, u * 0.20));
    for (s, offset, z) in PORTS {
        let tap = ready
            .points
            .values()
            .find(|n| n.s == s && n.role == Tap)
            .unwrap();
        assert!(tap.p.dist(at + u * offset) < 1e-6);
        assert_eq!(tap.z, z);
        let profile = crate::schnitt::Profil {
            a: tap.p - normal(u),
            b: tap.p + normal(u),
            len: 2.,
            ..Default::default()
        };
        let traces = ready.service_section(&p.book, &profile, 0., 2.);
        let ink = if s == Water { 0x00867c } else { 0x365b9d };
        assert!(traces.iter().any(|(trace,color)| *color==ink &&
            matches!(trace, crate::netze::schnitt::Trace::Node{id,device:true,..} if *id==tap.id)));
        assert!(traces.iter().any(|(trace,color)| *color==ink &&
            matches!(trace, crate::netze::schnitt::Trace::Run(x,y) if ((x[1]-y[1]).abs()-z).abs()<1e-6)));
    }
    for l in ready
        .links
        .values()
        .filter(|l| ready.points[&l.a].s == Drain)
    {
        assert!(ready.points[&l.a].z > ready.points[&l.b].z);
    }
    p.history(false);
    assert_eq!(p.book.network, g);
    Ok(())
}
