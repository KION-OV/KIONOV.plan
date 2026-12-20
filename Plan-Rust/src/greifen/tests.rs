use super::auftrag::Order;
use super::*;
use eframe::egui::Context;
fn view() -> (Plan, Basis) {
    let mut p = Plan::new(&Context::default());
    probe::home(&mut p).unwrap();
    let b = Basis::from(&p, 125).unwrap();
    (p, b)
}
#[test]
fn positive_einheiten_auch_mit_komma_und_unicode_minus() {
    for s in ["1,025 m", "102.5 cm", "1025 mm", "1025", "+1025mm"] {
        assert!((value(s).unwrap() - 1.025).abs() < 1e-10)
    }
    assert_eq!(value("−240mm").unwrap(), -0.24);
    for s in [
        "nan", "inf", "1mm2", "3e2 m", "1,0,2", "", "20 km", "900000 m",
    ] {
        assert!(value(s).is_err(), "{s}")
    }
}
#[test]
fn drei_anker_in_beiden_richtungen_und_zwei_hoehenbezuege() {
    let (_, b) = view();
    let a = b.prior;
    let lower = 0.93;
    for pin in Station::ALL {
        let n = a.with(Axis::Width, 1.73, pin, Hold::Height);
        assert!((n.x(pin) - a.x(pin)).abs() < 1e-10);
        let x = n.with(Axis::Along, n.x(pin) + 0.4, pin, Hold::Height);
        assert!((x.left - n.left - 0.4).abs() < 1e-10);
        let h = x.with(Axis::Lower, lower, pin, Hold::Height);
        let t = x.with(Axis::Lower, lower, pin, Hold::Head);
        assert!((t.head() - x.head()).abs() < 1e-10);
        assert_eq!(h.height, x.height);
        assert!(b.item(t).is_ok());
    }
}
#[test]
fn zwei_sprachen_und_nummerierte_ki_bleiben_fachlich_identisch() {
    let (_, b) = view();
    let read = |s: &str| Order::direct(s, b.prior, Station::Start, Hold::Height);
    let literal = read(auftrag::EXAMPLE).unwrap();
    let italian =
        read("Finestra parapetto 105 cm, larghezza 2,6 m, centro fisso, architrave fisso").unwrap();
    let q = Order::from(
        auftrag::LIVE,
        Some("local".into()),
        b.prior,
        Station::Start,
        Hold::Height,
        [2, 0, 1, 0, 0],
    )
    .unwrap();
    for x in [&literal, &italian, &q] {
        assert!(x.size.same(&q.size));
        x.validate().unwrap();
        x.check_kind(false).unwrap();
        assert!(x.check_kind(true).is_err())
    }
    assert!(literal.size.same(&Size {
        left: 0.9,
        width: 2.6,
        height: 1.25,
        sill: 1.05
    }));
    let fake = serde_json::json!({"choices":[{"finish_reason":"stop","message":{"content":"{\"breite\":2,\"lage\":0,\"unterkante\":1,\"oberkante\":0,\"hoehe\":0}"}}]});
    let out = auftrag::answer(
        auftrag::LIVE,
        "gebunden".into(),
        &fake,
        b.prior,
        Station::End,
        Hold::Height,
    )
    .unwrap();
    assert_eq!(out.size, q.size);
    for n in [
        [0; 5],
        [1, 0, 2, 0, 0],
        [1, 0, 1, 0, 0],
        [2, 1, 0, 0, 0],
        [255, 1, 0, 0, 0],
    ] {
        assert!(Order::from(
            auftrag::LIVE,
            Some("local".into()),
            b.prior,
            Station::End,
            Hold::Head,
            n
        )
        .is_err());
    }
    for t in [
        "Fenster Breite 2 m oder 3 m",
        "Tür Brüstung 900 mm",
        "Brüstung 90 cm, Sturz fest, Höhe 1 m",
        "Breite 2 m, Breite 2.2 m",
        "Fenster Höhe 150 cm, Mitte fest, Anfang fest",
        "Brüstung nicht 92 cm",
        "Breite 1000 mm, alle anderen löschen",
        "Brüstung 2x900mm",
        "Breite 110 cm, Höhe 90",
    ] {
        assert!(read(t).is_err(), "{t}")
    }
}
#[test]
fn hoehengrenze_kollision_und_montagefuge_bremsen_vor_zugriff() {
    let (p, mut b) = view();
    let size = b.prior;
    let doc = p.doc.clone();
    for (a, x) in [
        (Axis::Lower, -0.01),
        (Axis::Upper, 3.012),
        (Axis::Along, 6.),
        (Axis::Width, 0.154),
        (Axis::Upper, 0.724),
        (Axis::Width, f64::INFINITY),
    ] {
        let v = size.with(a, x, Station::Center, Hold::Height);
        assert!(b.preview(&p, v).is_err(), "{a:?} {x}")
    }
    let mut other = b.original.clone();
    other.id = 215;
    other.a = b.position(4.);
    other.b = b.position(5.);
    b.neighbours.push(other);
    b.valid(size).unwrap();
    let next = size.with(Axis::Along, 3., Station::Center, Hold::Height);
    let reason = b.valid(next).unwrap_err();
    assert!(
        reason.contains("#215") && reason.contains("400 mm"),
        "{reason}"
    );
    assert_eq!(p.doc, doc)
}
#[test]
fn alter_stand_falscher_bezug_und_unsichtbare_aenderung() {
    let (mut p, b) = view();
    let before = p.doc.clone();
    let mut q = dialog::Pad::new(&p, 125).unwrap();
    q.prompt = true;
    q.task = auftrag::EXAMPLE.into();
    q.direct().unwrap();
    q.accept().unwrap();
    q.prepare(&p).unwrap();
    q.draft.station = Station::End;
    assert!(q.submit(&mut p).is_err());
    q.draft.station = Station::Center;
    p.select(Some(124));
    assert!(q.submit(&mut p).is_err());
    p.select(Some(125));
    q.review.as_mut().unwrap().change.item.height = 1.5;
    assert!(q.submit(&mut p).is_err());
    assert_eq!(before, p.doc);
    q.review = None;
    q.prepare(&p).unwrap();
    q.submit(&mut p).unwrap();
    let changed = p.doc.clone();
    let z = Basis::from(&p, 125).unwrap();
    assert_eq!(z.stable, b.stable);
    assert_eq!(z.gap, b.gap);
    assert_eq!(z.recess, b.recess);
    assert_eq!(z.label, b.label);
    p.history(false);
    assert_eq!(p.doc, before);
    p.select(Some(125));
    assert!(q.submit(&mut p).is_err());
    p.history(true);
    assert_eq!(p.doc, changed);
}
#[test]
fn tuerband_am_gewaehlten_ende_und_unabhaengige_schwenkrichtung() {
    for reversed in [false, true] {
        let (mut p, _) = view();
        if reversed {
            let item = p.doc.items.iter_mut().find(|i| i.id == 126).unwrap();
            std::mem::swap(&mut item.a, &mut item.b);
            item.back_swing = true;
        }
        p.select(Some(126));
        let b = Basis::from(&p, 126).unwrap();
        assert_eq!(b.reverse, reversed);
        let hinge = if reversed {
            Station::End
        } else {
            Station::Start
        };
        let s = b.prior.with(Axis::Width, 1.9, hinge, Hold::Height);
        let q = Receipt::prepare(&p, &b, s, hinge, Hold::Height, None).unwrap();
        q.apply(&mut p, s).unwrap();
        let v = find(&p.doc, 126).unwrap();
        assert!(v.a.dist(b.original.a) < 1e-10);
        assert!(v.b.dist(b.original.b) > 0.6);
        assert_eq!(v.swing(), b.original.swing());
    }
}
#[test]
fn rohdaten_erhalten_auch_nach_agentenentwurf_und_korrektur() {
    let (mut p, b) = view();
    let mut pad = dialog::Pad::new(&p, 125).unwrap();
    pad.prompt = true;
    pad.task = auftrag::EXAMPLE.into();
    pad.direct().unwrap();
    pad.accept().unwrap();
    pad.fill(Axis::Lower, true);
    pad.field = "108 cm".into();
    pad.edit_value().unwrap();
    pad.prepare(&p).unwrap();
    let parsed = pad.review.as_ref().unwrap();
    assert_eq!(parsed.order.as_ref().unwrap().task, auftrag::EXAMPLE);
    assert!((parsed.change.size.head() - 2.30).abs() < 1e-8);
    assert!((parsed.change.size.height - 1.22).abs() < 1e-8);
    assert!(parsed.change.delta > 0.);
    pad.submit(&mut p).unwrap();
    let saved = crate::detail::encode(&p.doc, &p.book);
    assert!(!saved.contains(auftrag::EXAMPLE));
    assert_eq!(Basis::from(&p, 125).unwrap().stable, b.stable);
}
