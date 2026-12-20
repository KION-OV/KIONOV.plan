use super::*;
use super::{
    ausgabe::Output,
    dialog::{eingabe, Inputs, Pad},
    modell::Receipt,
};
use eframe::egui::Context;
fn plan() -> Plan {
    let mut v = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    v.show_residence(d, b);
    v
}
fn add(v: &mut Plan, k: usize) -> String {
    let mut pad = Pad::new(v, None).unwrap();
    pad.example(k);
    pad.prepare(v, false).unwrap();
    let r = pad.review.unwrap();
    r.apply(v).unwrap();
    r.key
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-8, "{a} <> {b}")
}
#[test]
fn drei_beispiele_haben_rechnerisch_unabhaengige_schnitte() {
    let mut p = plan();
    let cap = 0.42 * 0.43 + 0.5 * std::f64::consts::PI * 0.21f64.powi(2)
        - std::f64::consts::PI * 0.085f64.powi(2);
    for k in 0..3 {
        let id = add(&mut p, k);
        let piece = &p.book.solids.0[&id];
        let curve = piece.geometry(&p.book.sketches).unwrap();
        let q = curve.quantities;
        let effective = [
            0.24,
            1.76 * std::f64::consts::PI * 1.5,
            8. + std::f64::consts::PI,
        ][k];
        let a = if k == 0 {
            30. + 1. + std::f64::consts::PI * (0.5 - 0.65f64.powi(2)) - 0.6
        } else {
            cap
        };
        near(q.volume, a * effective);
        near(
            curve.horizontal_area(q.z0 + 0.625 * q.height).unwrap(),
            if k == 0 { a } else { effective * (0.42 - 0.17) },
        );
        assert_eq!(&Inputs::from(piece.clone()).build().unwrap(), piece);
        let rows = Output::new(&p.book, piece, &p.book.sketches, 0.625, 0.002).unwrap();
        assert!(rows
            .data("svg")
            .unwrap()
            .contains("class=\"KIONOV_PROFILE\""));
        assert!(rows.data("obj").unwrap().contains("g Mantel"));
        assert_eq!(rows.data("csv").unwrap().lines().count(), 13);
        assert!(rows.data("json").unwrap().contains("\"geschlossen\": true"));
        assert!(rows.data("ifc").is_err());
    }
}
#[test]
fn gleiches_mass_aus_hand_und_sprache_auf_alle_drei_wege() {
    let p = plan();
    for k in 0..3 {
        let mut a = Pad::new(&p, None).unwrap();
        a.example(k);
        a.task = auftrag::example(a.draft.base.form.motion).into();
        a.direct().unwrap();
        assert!(p.book.solids.is_empty());
        a.accept().unwrap();
        let mut v = Inputs::from(eingabe::example(k, &a.floor).0);
        let manual: &[(usize, &str)] = match k {
            0 => &[(0, "-80"), (1, "320"), (2, "120"), (3, "35")],
            1 => &[
                (0, "450"),
                (2, "5400"),
                (3, "4200"),
                (4, "1250"),
                (5, "25"),
                (6, "240"),
            ],
            _ => &[(0, "630"), (7, "120")],
        };
        for &(i, text) in manual {
            v.field[i] = text.into()
        }
        assert_eq!(a.draft.build().unwrap().form, v.build().unwrap().form);
        a.prepare(&p, false).unwrap();
        assert!(a.review.as_ref().unwrap().will.unwrap().volume > 0.);
    }
}
#[test]
fn geschossbindung_und_zusammengesetzte_ruecknahme() {
    let mut p = plan();
    let orig = p.book.clone();
    let k = add(&mut p, 2);
    let first = p.book.clone();
    p.history(false);
    assert_eq!(p.book, orig);
    p.history(true);
    assert_eq!(p.book, first);
    let id = p.book.solids.0[&k].sketch.clone();
    let rail = p.book.solids.0[&k].guide.clone().unwrap();
    let req = crate::stapel::Request {
        mode: crate::stapel::Mode::Insert,
        source: 1,
        destination: 0,
        name: "UG 2".into(),
        clear: 2.7,
    };
    let plus = crate::stapel::prepare(p.doc.clone(), p.book.clone(), &req).unwrap();
    p.commit_stack(plus).unwrap();
    for key in [&id, &rail] {
        assert_eq!(p.book.sketches.0[key].level(&p.book), Some(2))
    }
    assert_eq!(p.book.solids.0[&k], first.solids.0[&k]);
    assert!(p.book.solids.mesh(&p.book, 0., Some(1)).is_empty());
    assert!(!p.book.solids.mesh(&p.book, 0., Some(2)).is_empty());
    p.history(false);
    assert!(crate::profil::ProfileChange::preview(&p, Some(&id), None).is_err());
    assert!(crate::profil::ProfileChange::preview(&p, Some(&rail), None).is_err());
    let mut b = p.book.clone();
    b.sketches.0.remove(&rail);
    assert!(p.try_commit_all(p.doc.clone(), b, false).is_err());
    assert_eq!(p.book, first);
}
#[test]
fn folgeaenderungen_und_einzelne_freigabe() {
    let mut p = plan();
    let k = add(&mut p, 0);
    let v = p.book.solids.0[&k].clone();
    let mut other = v.clone();
    other.form.base = 0.45;
    let r = Receipt::prepare(&p, None, Some(other), &[]).unwrap();
    r.apply(&mut p).unwrap();
    let a = p.book.clone();
    let pending = Receipt::prepare(&p, Some(&k), None, &[]).unwrap();
    let mut d = p.book.sketches.0[&v.sketch].clone();
    d.shape.holes.clear();
    let change = crate::profil::ProfileChange::preview(&p, Some(&v.sketch), Some(d)).unwrap();
    assert_eq!(change.effects.len(), 2);
    change.apply(&mut p).unwrap();
    assert!(pending.apply(&mut p).is_err());
    assert_eq!(p.book.solids, a.solids);
    near(
        v.geometry(&p.book.sketches).unwrap().quantities.volume
            - v.geometry(&a.sketches).unwrap().quantities.volume,
        0.24 * std::f64::consts::PI * 0.65f64.powi(2),
    );
    p.history(false);
    assert_eq!(p.book, a);
}
#[test]
fn ausschluss_widerspruechlicher_auftraege_und_ungueltiger_parameter() {
    let mut p = plan();
    let k = add(&mut p, 1);
    let mut w = Pad::new(&p, Some(&k)).unwrap();
    w.task = auftrag::example(w.draft.base.form.motion).to_owned();
    w.direct().unwrap();
    w.task.push('!');
    assert!(w.accept().is_err());
    w.task.pop();
    w.accept().unwrap();
    let mut b = w.draft.build().unwrap();
    b.origin.as_mut().unwrap().request.base += 0.2;
    assert!(Receipt::prepare(&p, Some(&k), Some(b), &[]).is_err());
    w.draft.field[4] = "0".into();
    assert!(w.prepare(&p, false).is_err());
    w.draft.field[4] = "55 mm".into();
    w.draft.field[5] = "5 mm".into();
    assert!(w.draft.build().is_err());
    w.draft.field[5] = "17°".into();
    w.draft.field[6] = "0".into();
    assert!(w.prepare(&p, false).is_err());
    w.draft.field[6] = "180°".into();
    w.prepare(&p, false).unwrap();
    p.history(false);
    assert!(w.review.unwrap().apply(&mut p).is_err());
}
#[test]
fn projektformat_ohne_oder_mit_profilkoerper() {
    let mut p = plan();
    assert!(!serde_json::to_value(&p.book)
        .unwrap()
        .as_object()
        .unwrap()
        .contains_key("solids"));
    let id = add(&mut p, 1);
    let old = p.book.clone();
    // Die stabilen Kennungen gehören zum Projekt, der innere Modellblock allein trägt sie nicht.
    let json = crate::detail::encode(&p.doc, &p.book);
    let (drawing, new) = crate::detail::decode(json.as_bytes()).unwrap();
    assert_eq!(drawing, p.doc);
    assert_eq!(new.identity, old.identity);
    assert_eq!(old, new);
    new.solids.validate(&new).unwrap();
    let mut b = new.clone();
    let v = b.solids.0.get_mut(&id).unwrap();
    v.sketch = "unbekannt".into();
    assert!(b.solids.validate(&b).is_err());
    let mut b = new.clone();
    let v = b.solids.0.get_mut(&id).unwrap();
    v.name = " ".into();
    assert!(b.solids.validate(&b).is_err());
}
#[test]
fn die_freigabe_bleibt_bei_sichtwechseln_gleich() {
    let p = plan();
    let mut a = Pad::new(&p, None).unwrap();
    a.example(0);
    a.prepare(&p, false).unwrap();
    let volume = a.review.as_ref().unwrap().will.unwrap().volume;
    for i in 0..3 {
        a.view.resolution = i;
        a.view.fraction = i as f64 / 2.;
        let item = a.shown().unwrap();
        let g = item.geometry(&a.profiles).unwrap();
        let m = g.skin(a.view.eps(), 120000).unwrap();
        assert!(m.closed());
        near(g.quantities.volume, volume);
        near(
            g.horizontal_area(a.view.fraction * g.quantities.height)
                .unwrap(),
            g.quantities.section_area,
        );
    }
}
