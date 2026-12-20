use super::*;
use ansicht::Pad;
use eframe::egui::Context;
fn setup() -> (Plan, Pad) {
    let p = Plan::new(&Context::default());
    let mut d = Pad::new(&p);
    d.example().unwrap();
    (p, d)
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} ≠ {b}")
}
#[test]
fn keil_ist_im_modell_nur_nach_pruefung() {
    let (mut p, mut d) = setup();
    assert!(p.book.site.is_empty());
    assert!(d.apply(&mut p).is_err());
    d.prepare(&p, false).unwrap();
    assert!(p.book.site.is_empty());
    let before = p.book.clone();
    d.apply(&mut p).unwrap();
    let site = p.book.site.clone();
    let t = site.work.as_ref().unwrap().totals;
    near(t.cut, 36.);
    near(t.fill, 36.);
    assert_eq!(site.mesh().len(), 2);
    let q = site
        .mesh()
        .into_iter()
        .flat_map(|f| f.points)
        .map(|(_, z)| z.abs())
        .collect::<Vec<_>>();
    for z in q {
        near(z, 1.5)
    }
    p.history(false);
    assert_eq!(p.book, before);
    p.history(true);
    assert_eq!(p.book.site, site);
    let mut v = Pad::new(&p);
    v.form.design_3d = true;
    v.prepare(&p, false).unwrap();
    v.apply(&mut p).unwrap();
    assert!(p
        .book
        .site
        .mesh()
        .iter()
        .all(|f| f.points.iter().all(|i| i.1 == 0.)));
}
#[test]
fn falscher_bestand_und_manipulierte_menge_bleiben_gesperrt() {
    let (p, mut d) = setup();
    d.prepare(&p, false).unwrap();
    let s = d.confirm.unwrap();
    let mut r = s.clone();
    r.land.as_mut().unwrap().points[0].z += 0.1;
    assert!(r.validate().is_err());
    let mut r = s.clone();
    r.work.as_mut().unwrap().totals.cut += 0.01;
    assert!(r.validate().is_err());
    let mut r = s.clone();
    r.land = None;
    assert!(r.validate().is_err());
    let mut r = s.clone();
    r.work.as_mut().unwrap().interval = -1.;
    assert!(r.validate().is_err());
    let mut r = s.clone();
    r.work = None;
    let b = serde_json::to_value(&r).unwrap();
    assert!(b.get("work").is_none());
    assert_eq!(serde_json::from_value::<Site>(b).unwrap(), r)
}
#[test]
fn nur_gemeinsame_flaeche_und_hinweis_vor_uebernahme() {
    let (mut p, mut d) = setup();
    d.partial().unwrap();
    let q = d.valid().unwrap();
    let a = q.result.totals;
    near(a.cut, 24.);
    near(a.fill, 0.);
    near(a.outside_before, 72.);
    near(a.outside_after, 48.);
    assert_eq!(q.at(Point::new(0., 0.)), (Some(127.5), None));
    assert_eq!(q.at(Point::new(15., 0.)), (None, Some(129.)));
    d.prepare(&p, false).unwrap();
    assert!(d.apply(&mut p).is_err());
    d.accepted_gap = true;
    d.apply(&mut p).unwrap();
}
#[test]
fn ungueltige_zahlen_oder_verpasste_aktualisierung_nicht_uebernehmen() {
    let (mut p, mut d) = setup();
    d.prepare(&p, false).unwrap();
    d.form.plane[0] = "NaN".into();
    assert!(d.apply(&mut p).is_err());
    d.recalc();
    assert!(d.calc.is_none());
    assert!(d.prepare(&p, false).is_err());
    d.form.plane[0] = "0".into();
    d.form.levels = "0,00001".into();
    d.recalc();
    assert!(d.valid().is_err());
    d.form.levels = "0,25".into();
    d.recalc();
    let n = d.contours.len();
    assert!(n > 12);
    d.form.plane[2] = "129,25".into();
    assert!(d.prepare(&p, false).is_err());
    d.recalc();
    d.prepare(&p, false).unwrap();
    d.form.plane[2] = "129,26".into();
    assert!(d.apply(&mut p).is_err());
}
#[test]
fn freigabe_und_manuelle_aenderung_mit_einheit_de_und_it() {
    let (mut p, mut d) = setup();
    d.order(auftrag::EXAMPLE).unwrap();
    let g = d.proposal.as_ref().unwrap().request;
    near(g.z, 128.92);
    assert_eq!(d.form.grade().unwrap().z, 129.);
    let t = Trace::create(
        d.form.stock().unwrap(),
        d.form.grade().unwrap(),
        "Pianifica terreno in pareggio, Y meno 1 %, X 2 %",
    )
    .unwrap();
    assert_eq!(t.request, g);
    d.accept().unwrap();
    near(d.valid().unwrap().result.totals.surplus, 0.);
    d.form.plane[2] = "129,045".into();
    d.recalc();
    near(d.valid().unwrap().result.totals.surplus, -12.);
    d.prepare(&p, false).unwrap();
    d.apply(&mut p).unwrap();
    let mut s = p.book.site.clone();
    let w = s.work.as_mut().unwrap();
    assert!(w.origin.as_ref().unwrap().balance);
    w.origin.as_mut().unwrap().request.z += 0.2;
    assert!(s.validate().is_err());
    let mut d = Pad::new(&p);
    d.order("Planum auf 130,75 m mit X 1,5 % und Y 0 %")
        .unwrap();
    let v = d.proposal.as_ref().unwrap().request;
    near(v.z, 130.75);
    near(v.sx, 1.5);
    near(v.sy, 0.);
}
#[test]
fn mehrdeutiger_auftrag_ist_keine_aenderung() {
    let (p, mut d) = setup();
    for s in [
        "Plane Gelände auf 130 m",
        "Planum auf 0,25 X 0 % Y 0 %",
        "Gleiche Erdmengen X 2 % X 3 %",
        "Gleiche Erdmengen X 1 % Y 501 %",
        "Planum auf 45 m X 2 % Y 0 % und Haus drehen",
        "Pianifica terreno a 2 cm X 3 % Y 1 %",
    ] {
        assert!(d.order(s).is_err(), "{s}");
        assert!(d.proposal.is_none());
        assert!(p.book.site.is_empty())
    }
    d.order(auftrag::EXAMPLE).unwrap();
    d.task.push_str(" A");
    assert!(d.accept().is_err());
    assert!(p.book.site.is_empty())
}
