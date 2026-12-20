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
    let (doc, b) = crate::typen::probe::residence().unwrap();
    d.p.show_residence(doc, b);
    d.p.perspective = false;
    d.p.ng.auto = false;
    d.p.select(Some(125));
    d.p.open_commands();
    settle(&mut d);
    d.run(vec![Event::Text("Fensterfamilien".into())]);
    d.click_front("Fensterfamilien");
    settle(&mut d);
    assert!(d.p.families.open);
    d
}
#[test]
fn stulp_am_fenster_verschieben_und_gemeinsam_zuruecknehmen() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = start(size);
        let before = (d.p.doc.clone(), d.p.book.clone());
        let initial = d.p.families.handle().expect("Teilungsgriff");
        stroke(&mut d, initial, initial + vec2(16., 0.));
        let changed = d.p.families.handle().expect("Verschobener Stulp");
        assert!(
            changed.x > initial.x + 9.,
            "{size:?} {initial:?} {changed:?}"
        );
        d.click_front("Änderungen prüfen");
        if size.x < 999. {
            d.click_front("Ansicht");
        }
        d.click_front("Bisher");
        d.click_front("Ins Haus übernehmen");
        assert!(d.p.families.open);
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
        d.click_front("Vorschau");
        d.click_front("Bearbeiten");
        d.click_front("Änderungen prüfen");
        d.click_front("Ins Haus übernehmen");
        assert!(!d.p.families.open);
        assert_eq!(d.p.sel, Some(125));
        let (_, r, mask) = d.p.book.types.opening_family(125).unwrap();
        assert_eq!(mask, 7);
        assert!(r.share() > 500);
        assert!(d.p.book.types.opening_family(124).is_none());
        d.p.history(false);
        assert_eq!((d.p.doc.clone(), d.p.book.clone()), before);
    }
}
#[test]
fn zahlentext_verwerfen_korrigieren_und_ausfuehren() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = start(size);
        let before = (d.p.doc.clone(), d.p.book.clone());
        d.click_front("KI-Auftrag");
        d.click_front("Beispiel");
        d.click_front("Direkt zuordnen");
        d.click_front("Verwerfen");
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
        d.click_front("Direkt zuordnen");
        d.click_front("In den Entwurf");
        if size.x < 999. {
            d.click_front("Ansicht");
        }
        settle(&mut d);
        let p = d.p.families.handle().expect("Korrigierbarer Vorschlag");
        stroke(&mut d, p, p - vec2(13., 0.));
        d.click_front("Änderungen prüfen");
        assert_eq!((&d.p.doc, &d.p.book), (&before.0, &before.1));
        d.click_front("Ins Haus übernehmen");
        assert!(!d.p.families.open);
        let (_, r, _) = d.p.book.types.opening_family(125).unwrap();
        assert!(r.share() < 550);
        let a = r.dimension(2.8, 1.58, 0.72, 0.019).unwrap();
        assert_eq!((a.rim, a.post, a.active_a), (0.075, 0.1, true));
    }
}
#[test]
fn abgebrochener_entwurf_laesst_keine_neue_familie_zurueck() {
    let mut d = start(vec2(1260., 760.));
    let before = (d.p.doc.clone(), d.p.book.clone());
    let p = d.p.families.handle().unwrap();
    stroke(&mut d, p, p - vec2(16., 0.));
    d.click_front("Schließen");
    d.click_front("Zurück");
    assert!(d.p.families.open);
    d.click_front("Schließen");
    d.click_front("Entwurf verwerfen");
    assert!(!d.p.families.open);
    assert_eq!((d.p.doc.clone(), d.p.book.clone()), before);
}
