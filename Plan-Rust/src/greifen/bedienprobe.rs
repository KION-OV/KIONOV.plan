use super::*;
fn key(d: &mut Desk, key: Key) {
    for pressed in [true, false] {
        d.run(vec![Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    d.run(vec![]);
}
fn settle(d: &mut Desk) {
    for _ in 0..5 {
        d.run(vec![]);
    }
}
fn point(d: &mut Desk, x: f64, y: f64) {
    settle(d);
    let p = &d.p;
    let pos = p.area.center() + vec2((x - p.center.x) as f32, (y - p.center.y) as f32) * p.scale;
    assert!(p.area.contains(pos));
    d.press(pos)
}
fn stroke(d: &mut Desk, a: Pos2, b: Pos2) {
    d.run(vec![Event::PointerMoved(a)]);
    d.run(vec![Event::PointerButton {
        pos: a,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
    for i in 1..=4 {
        d.run(vec![Event::PointerMoved(a.lerp(b, i as f32 / 4.))]);
    }
    d.run(vec![Event::PointerButton {
        pos: b,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    settle(d);
}
fn start(size: Vec2) -> Desk {
    let mut d = Desk::new(size);
    let (doc, b) = crate::typen::probe::residence().unwrap();
    d.p.show_residence(doc, b);
    d.p.perspective = false;
    d.p.ng.auto = false;
    d.p.select(Some(125));
    d.p.open_commands();
    settle(&mut d);
    d.run(vec![Event::Text("Am Bauteil ändern".into())]);
    d.click_front("Am Bauteil ändern");
    settle(&mut d);
    assert!(d.p.grips.open);
    d
}
#[test]
fn massauftrag_mit_korrektur_und_ruecknahme() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = start(size);
        let doc = d.p.doc.clone();
        let b = d.p.book.clone();
        let small = size.x < 916.;
        d.click_front(if small { "Auftrag" } else { "Auftrag eingeben" });
        d.click_front("Beispieltext");
        d.click_front("Auftrag prüfen");
        d.click_front("Bisher");
        d.click_front("Vorschlag");
        d.click_front("Verwerfen");
        assert_eq!(doc, d.p.doc);
        d.click_front("Auftrag prüfen");
        d.click_front("In den Entwurf");
        for mode in ["Ansicht", "Schnitt", "Grundriss", "3D", "Schnitt"] {
            d.click_front(mode);
            assert_eq!(d.p.sel, Some(125))
        }
        settle(&mut d);
        let (_, point, _, _) = d.p.grips.mark(2);
        d.press(point);
        settle(&mut d);
        d.run(vec![Event::Text("108 cm".into())]);
        key(&mut d, Key::Enter);
        d.click_front("Maße prüfen");
        d.click_front("Korrigieren");
        d.click_front("Maße prüfen");
        assert_eq!(doc, d.p.doc);
        assert_eq!(b, d.p.book);
        d.click_front("Fenster übernehmen");
        assert!(!d.p.grips.open);
        assert_eq!(d.p.sel, Some(125));
        let v = crate::app::find(&d.p.doc, 125).unwrap();
        assert!(
            (v.sill - 1.08).abs() < 1e-8 && ((v.height + v.sill) - 2.30).abs() < 1e-8,
            "{v:?}"
        );
        assert!((v.a.y - 2.9).abs() < 1e-8 && (v.b.y - 5.5).abs() < 1e-8);
        d.p.history(false);
        assert_eq!(doc, d.p.doc);
        assert_eq!(b, d.p.book)
    }
}
#[test]
fn vier_griffe_mit_echten_zeigerereignissen() {
    let mut d = start(vec2(1440., 900.));
    let before = d.p.doc.clone();
    for (mode, k, delta) in [
        ("3D", 2, 0.12),
        ("Ansicht", 0, -0.26),
        ("Grundriss", 1, 0.14),
        ("Schnitt", 3, -0.08),
    ] {
        d.click_front(mode);
        settle(&mut d);
        let (pt, _, axis, f) = d.p.grips.mark(k);
        let next = pt + axis * (delta / f) as f32;
        assert!(pt.distance(next) > 5., "{mode}");
        stroke(&mut d, pt, next);
        assert!(d.p.grips.pending());
        assert_eq!(d.p.doc, before)
    }
    d.click_front("Maße prüfen");
    d.click_front("Fenster übernehmen");
    let v = crate::app::find(&d.p.doc, 125).unwrap();
    // Ausgang bei 2,8 .. 5,6. Beide Laibungen um 130 mm nach innen,
    // dazu der gemeinsame Versatz von 140 mm.
    assert!(
        (v.a.y - 3.07).abs() < 1e-8 && (v.b.y - 5.61).abs() < 1e-8,
        "{v:?}"
    );
    assert!(
        (v.sill - 0.84).abs() < 1e-8 && (v.height - 1.50).abs() < 1e-8,
        "{v:?}"
    );
    d.p.history(false);
    assert_eq!(d.p.doc, before)
}
#[test]
fn selbst_gezeichnetes_haus_bis_zum_griff() {
    let mut d = Desk::new(vec2(1440., 900.));
    d.p.replace(crate::kern::Doc::default(), "Gartenhaus");
    d.p.ng.auto = false;
    settle(&mut d);
    key(&mut d, Key::R);
    point(&mut d, 2., 1.5);
    point(&mut d, 8., 5.5);
    assert_eq!(d.p.doc.items.len(), 4);
    key(&mut d, Key::F);
    point(&mut d, 5., 1.5);
    assert_eq!(d.p.doc.items.len(), 5);
    key(&mut d, Key::V);
    point(&mut d, 5., 1.5);
    settle(&mut d);
    let id = d.p.sel.expect("Fenster markiert");
    let old = d.p.doc.clone();
    assert_eq!(
        crate::app::find(&old, id).unwrap().kind,
        crate::kern::Kind::Window
    );
    // UX-06: Seltene Befehle stehen im Menü „…“ im Kopf der Eigenschaften.
    d.click_front("…");
    d.click_front("Am Bauteil …");
    settle(&mut d);
    let (pt, _, dir, f) = d.p.grips.mark(0);
    stroke(&mut d, pt, pt + dir * (0.4 / f) as f32);
    d.click_front("Schließen");
    d.click_front("Weiterarbeiten");
    assert_eq!(old, d.p.doc);
    d.click_front("Maße prüfen");
    d.click_front("Fenster übernehmen");
    let v = crate::app::find(&d.p.doc, id).unwrap();
    let u = crate::app::find(&old, id).unwrap();
    assert!((v.a.dist(v.b) - u.a.dist(u.b) - 0.4).abs() < 1e-8, "{v:?}");
    d.p.history(false);
    assert_eq!(d.p.doc, old)
}
