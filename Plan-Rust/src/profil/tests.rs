use super::*;
use super::{
    dialog::Pad,
    modell::Receipt,
    skizze::{Handle, Sketch, Tool},
};
use eframe::egui::Context;
fn house() -> Plan {
    let mut plan = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    plan.show_residence(d, b);
    plan
}
fn add(plan: &mut Plan) -> String {
    let mut pad = Pad::new(plan, None).unwrap();
    pad.load_example();
    pad.prepare(plan, false).unwrap();
    let r = pad.check.take().unwrap();
    r.apply(plan).unwrap();
    r.key
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-10, "{a} zu {b}")
}
#[test]
fn alle_werkzeuge_von_hand_und_nach_teilung() {
    let mut q = Sketch::default();
    for a in [p(0., 0.), p(6., 0.), p(6., 2.)] {
        q.append(a).unwrap()
    }
    q.choose(Tool::Arc).unwrap();
    q.append(p(7., 3.)).unwrap();
    assert!(q.result().is_err());
    q.append(p(6., 4.)).unwrap();
    q.choose(Tool::Line).unwrap();
    q.append(p(6., 5.)).unwrap();
    q.append(p(4., 5.)).unwrap();
    q.choose(Tool::Cubic).unwrap();
    for a in [p(10. / 3., 6.), p(8. / 3., 6.), p(2., 5.)] {
        q.append(a).unwrap()
    }
    q.choose(Tool::Line).unwrap();
    for a in [p(2., 4.4), p(1., 4.4), p(1., 5.), p(0., 5.)] {
        q.append(a).unwrap()
    }
    assert!(matches!(q.result(), Ok(Measure::Trace(_))));
    q.close().unwrap();
    q.add_hole().unwrap();
    assert!(q.result().is_err());
    q.choose(Tool::Circle).unwrap();
    q.append(p(2., 2.)).unwrap();
    q.append(p(2.65, 2.)).unwrap();
    assert_eq!(q.geom, Some(niche()));
    let m = q.result().unwrap();
    close(m.area().unwrap(), 30.643473430653206);
    q.select(Some(Index::new(0, 5)));
    q.split().unwrap();
    close(q.result().unwrap().area().unwrap(), m.area().unwrap());
    q.select(Some(Index::new(1, 1)));
    q.remove_hole().unwrap();
    close(
        q.result().unwrap().area().unwrap(),
        30.4 + std::f64::consts::PI / 2.,
    );
    q.reopen().unwrap();
    assert!(q.result().unwrap().area().is_none());
}
#[test]
fn gemeinsamer_knoten_kreisboegen_und_splinegriffe() {
    let mut sk = Sketch::existing(niche());
    let i = Index::new(0, 0);
    sk.reposition(i, Handle::Start, p(0.1, 0.)).unwrap();
    assert_eq!(sk.current().unwrap().end(), p(0.1, 0.));
    assert!(sk.current().unwrap().closed());
    sk.reposition(Index::new(0, 4), Handle::End, p(4.125, 5.))
        .unwrap();
    let h = sk.handles(Index::new(0, 5));
    close(h[0].1.x, 4.125);
    close(h[1].1.x, 10. / 3. + 0.125);
    sk.reposition(Index::new(0, 2), Handle::Via, p(6., 3.))
        .unwrap();
    assert_eq!(sk.result().unwrap_err().why, Problem::Arc);
    sk.reposition(Index::new(0, 2), Handle::Via, p(7.25, 3.))
        .unwrap();
    assert!(sk.result().is_ok());
}
#[test]
fn korrektur_nach_pruefung_stabile_referenz_und_ruecknahme() {
    let mut plan = house();
    let initial = plan.record();
    let id = add(&mut plan);
    assert_eq!(plan.back.len(), 1);
    let original = plan.book.sketches.0[&id].clone();
    let mut edit = Pad::new(&plan, Some(&id)).unwrap();
    edit.state
        .sketch
        .reposition(Index::new(0, 2), Handle::Via, p(7.25, 3.))
        .unwrap();
    edit.prepare(&plan, false).unwrap();
    let r = edit.check.take().unwrap();
    let exp = Receipt::preview(&plan, Some(&id), None).unwrap();
    r.apply(&mut plan).unwrap();
    assert!(exp.apply(&mut plan).is_err());
    assert_eq!(plan.book.sketches.0.len(), 1);
    assert_eq!(plan.book.sketches.0[&id], r.after.unwrap());
    plan.history(false);
    assert_eq!(plan.book.sketches.0[&id], original);
    plan.history(false);
    assert_eq!(plan.book, initial.book);
    assert_eq!(plan.doc, initial.doc);
    plan.history(true);
    assert_eq!(plan.book.sketches.0[&id], original);
    let erase = Receipt::preview(&plan, Some(&id), None).unwrap();
    erase.apply(&mut plan).unwrap();
    assert!(plan.book.sketches.is_empty());
    assert!(plan.future.is_empty());
    plan.history(false);
    assert_eq!(plan.book.sketches.0[&id], original)
}
#[test]
fn profil_bleibt_mit_geschoss_verbunden_und_verschwindet_nicht() {
    let mut plan = house();
    let id = add(&mut plan);
    let req = crate::stapel::Request {
        mode: crate::stapel::Mode::Insert,
        source: 1,
        destination: 0,
        name: "UG 2".into(),
        clear: 2.7,
    };
    let plus = crate::stapel::prepare(plan.doc.clone(), plan.book.clone(), &req).unwrap();
    plan.commit_stack(plus).unwrap();
    assert_eq!(plan.book.sketches.0[&id].level(&plan.book), Some(2));
    plan.history(false);
    assert_eq!(plan.book.sketches.0[&id].level(&plan.book), Some(1));
    let mut b = plan.book.clone();
    b.sketches.0.get_mut(&id).unwrap().floor = "fehlend".into();
    assert!(plan.try_commit_all(plan.doc.clone(), b, false).is_err());
    assert_eq!(plan.book.sketches.0[&id].level(&plan.book), Some(1));
}
#[test]
fn export_nur_auf_passendem_geschoss_und_als_kurven() {
    let mut plan = house();
    let id = add(&mut plan);
    let svg = crate::export::svg_book(&plan.doc, &plan.book);
    assert!(svg.contains("KIONOV_PROFILE") && svg.contains(" A 1 1 ") && svg.contains(" C "));
    let dxf = crate::export::dxf_book(&plan.doc, &plan.book);
    assert!(
        dxf.contains("KIONOV_PROFILE") && dxf.contains("KIONOV_CUT") && dxf.contains("AcDbSpline")
    );
    let isolated = export::dxf(&plan.book.sketches.0[&id]).unwrap();
    assert_eq!(isolated.matches("\r\nAcDbArc\r\n").count(), 3);
    assert_eq!(isolated.matches("\r\nAcDbSpline\r\n").count(), 1);
    assert!(plan.switch_floor(0));
    assert!(!crate::export::svg_book(&plan.doc, &plan.book).contains("KIONOV_PROFILE"));
    assert!(!crate::export::dxf_book(&plan.doc, &plan.book).contains("KIONOV_CUT"))
}
#[test]
fn auftrag_akzeptiert_nur_angegebene_masse_mit_pruefbarer_herkunft() {
    let mut plan = house();
    let mut pad = Pad::new(&plan, None).unwrap();
    let it = "Rettangolo 6000×5000 mm da X 0 Y 0, foro 1300 mm a X 2000 Y 2000";
    let a = auftrag::direct(it).unwrap();
    assert_eq!(a.recipe, auftrag::direct(auftrag::EXAMPLE).unwrap().recipe);
    for msg in [
        "Rechteck 2 x 4 m ab X 10 Y 10",
        "Rechteck 4000 x 3000 mm ab X 0 Y 0, Schacht 1000 mm bei X 500 Y 1000",
        "Rechteck 6000 x 5000 mm ab X 900 Y 0 Schacht 0 mm bei X 500 Y 1000",
        "Rechteck 6e3 x 5e3 mm ab X 0 Y 1",
    ] {
        assert!(auftrag::direct(msg).is_err(), "{msg}")
    }
    pad.offer = Some(a.clone());
    pad.accept_offer().unwrap();
    assert!(plan.book.sketches.is_empty());
    pad.prepare(&plan, false).unwrap();
    pad.check.take().unwrap().apply(&mut plan).unwrap();
    let item = plan.book.sketches.0.values().next().unwrap();
    assert_eq!(item.source, Some(a));
    let mut b = plan.book.clone();
    b.sketches
        .0
        .values_mut()
        .next()
        .unwrap()
        .source
        .as_mut()
        .unwrap()
        .recipe
        .breite += 1.;
    assert!(b.sketches.validate(&b).is_err());
}
#[test]
fn offene_linie_hat_keine_flaeche_und_kein_loch() {
    let mut plan = house();
    let mut pad = Pad::new(&plan, None).unwrap();
    assert!(pad.edit(|s| s.append(p(0., 0.))));
    assert!(pad.edit(|s| s.append(p(1.2, 0.))));
    assert!(!pad.edit(Sketch::add_hole));
    assert!(pad.result.as_ref().unwrap().area().is_none());
    pad.prepare(&plan, false).unwrap();
    pad.check.take().unwrap().apply(&mut plan).unwrap();
    assert_eq!(plan.book.sketches.0.len(), 1);
}
impl Editor {
    pub(crate) fn reference(&self) -> Option<[f64; 2]> {
        self.pad
            .as_ref()?
            .aim
            .pin
            .map(|a| [a.origin().x, a.origin().y])
    }
    pub(crate) fn values(&self) -> (usize, f64, [f64; 2], bool, String) {
        let a = self.pad.as_ref().unwrap();
        let p = a.state.sketch.current();
        let t = p.map(Path::end).unwrap_or_default();
        let sheet = a
            .sheet
            .as_ref()
            .map(|s| format!("{:?} {:?} Z {}", s.mode, s.input, s.z))
            .unwrap_or_default();
        (
            p.map_or(0, |p| p.edges.len()),
            a.state.z,
            [t.x, t.y],
            a.sheet.is_some(),
            format!("{} · {sheet}", self.guide()),
        )
    }
}
impl Editor {
    pub(crate) fn spot(&self, x: f64, y: f64) -> eframe::egui::Pos2 {
        let v = self.pad.as_ref().unwrap().view;
        let q = v.pos(p(x, y));
        assert!(
            v.area.contains(q),
            "Punkt {q:?} außerhalb der Zeichnung {:?}",
            v.area
        );
        q
    }
    pub(crate) fn guide(&self) -> String {
        let v = self.pad.as_ref().unwrap();
        format!("{} · {:?} · {}", v.error, v.state.sketch, v.info)
    }
}
