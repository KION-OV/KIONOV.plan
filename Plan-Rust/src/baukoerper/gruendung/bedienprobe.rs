use super::*;
fn settle(d: &mut Desk) {
    for _ in 0..5 {
        d.run(vec![]);
    }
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
    let (doc, b) = crate::baukoerper::giebelprobe::demo().unwrap();
    d.p.show_residence(doc, b);
    d.p.perspective = false;
    d.p.ng.open = false;
    d.p.ng.auto = false;
    d.p.select(None);
    d.p.notice = None;
    d.p.open_commands();
    settle(&mut d);
    d.run(vec![Event::Text("Gründung".into())]);
    d.click_front("Gründung");
    settle(&mut d);
    assert!(d.p.footing.open);
    if size.x < 999. {
        d.click_front("Eingabe")
    }
    d.click_front("Wohnhaus einrichten");
    settle(&mut d);
    assert_eq!(d.p.footing.summary().unwrap().1, 3);
    d
}
#[test]
fn stufengriff_zeichnen_schnitt_pruefen_und_gemeinsam_zuruecknehmen() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = start(size);
        let before = (d.p.doc.clone(), d.p.book.clone());
        let (a, _, total) = d.p.footing.summary().unwrap();
        let grip = a.expect("Stufengriff");
        assert!((total - 6.56).abs() < 1e-6);
        stroke(&mut d, grip, grip + vec2(0., 13.));
        let (moved, _, smaller) = d.p.footing.summary().unwrap();
        assert!(moved.unwrap().y > grip.y + 7. && smaller < total);
        d.click_front("Zurück");
        settle(&mut d);
        assert_eq!(d.p.footing.summary().unwrap().2, total);
        d.click_front("Wiederholen");
        settle(&mut d);
        assert_eq!(d.p.footing.summary().unwrap().2, smaller);
        d.click_front("Schnitt A–A");
        d.click_front("Blatt");
        d.click_front("Änderungen prüfen");
        d.click_front("Bisher");
        d.click_front("Ins Haus übernehmen");
        assert!(d.p.footing.open);
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
        d.click_front("Vorschau");
        d.click_front("Bearbeiten");
        d.click_front("Änderungen prüfen");
        d.click_front("Ins Haus übernehmen");
        assert!(!d.p.footing.open);
        assert_eq!(d.p.book.volumes.footings.total(), smaller);
        d.p.history(false);
        assert_eq!((d.p.doc.clone(), d.p.book.clone()), before);
        d.p.history(true);
        assert_eq!(d.p.book.volumes.footings.total(), smaller);
    }
}
#[test]
fn auftrag_ablehnen_und_uebernehmen_nach_manueller_stufe() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = start(size);
        let before = (d.p.doc.clone(), d.p.book.clone());
        let grip = d.p.footing.summary().unwrap().0.unwrap();
        stroke(&mut d, grip, grip + vec2(0., 13.));
        // Die erste, gerade verschobene Stufe entfernen. Die zweite muss bestehen bleiben.
        if size.x < 999. {
            d.click_front("Eingabe")
        }
        d.click_front("Maße");
        d.click_front("1 löschen");
        settle(&mut d);
        assert_ne!(d.p.footing.summary().unwrap().2, 6.56);
        d.click_front("KI-Auftrag");
        d.click_front("Beispiel");
        d.click_front("Direkt zuordnen");
        d.click_front("Ablehnen");
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
        d.click_front("Direkt zuordnen");
        d.click_front("In den Entwurf");
        if size.x < 999. {
            d.click_front("Ansicht");
        }
        d.click_front("Grundriss");
        settle(&mut d);
        assert!((d.p.footing.summary().unwrap().2 - 6.56).abs() < 1e-7);
        let handle = d.p.footing.summary().unwrap().0.unwrap();
        stroke(&mut d, handle, handle + vec2(0., 9.));
        let end = d.p.footing.summary().unwrap().2;
        assert!(end < 6.56);
        d.click_front("Änderungen prüfen");
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
        d.click_front("Ins Haus übernehmen");
        assert_eq!(end, d.p.book.volumes.footings.total());
    }
}
#[test]
fn verwerfen_erhaelt_alle_urspruenglichen_baukoerper() {
    let mut d = start(vec2(1024., 620.));
    let before = d.p.book.clone();
    d.click_front("Schließen");
    d.click_front("Weiterarbeiten");
    assert!(d.p.footing.open);
    d.click_front("Schließen");
    d.click_front("Verwerfen");
    assert!(!d.p.footing.open);
    assert_eq!(d.p.book, before);
}
