//! Eingaben im echten Fensterlayout. Die feste Testantwort wird nur hier
//! eingesetzt. Der lokale Sprachmodelltest läuft separat über die Programmdatei.
use super::*;
fn settle(d: &mut Desk) {
    for _ in 0..5 {
        d.run(vec![]);
    }
}
fn wait(d: &mut Desk) {
    let t = std::time::Instant::now();
    loop {
        d.run(vec![]);
        if d.p.studio.settled() {
            break;
        }
        assert!(t.elapsed().as_secs() < 120, "Vorschau fehlt.");
        std::thread::sleep(std::time::Duration::from_millis(32));
    }
    settle(d)
}
fn model(size: Vec2, via_search: bool) -> Desk {
    let mut d = Desk::new(size);
    crate::baukoerper::giebelprobe::screen(&mut d.p, 142).unwrap();
    settle(&mut d);
    if via_search {
        d.p.open_commands();
        settle(&mut d);
        d.run(vec![Event::Text("KI-Rendering".into())]);
        d.click_front("KI-Rendering");
    } else {
        d.click_front("Rendern");
    }
    settle(&mut d);
    assert!(d.p.studio.open, "Kein Bildfenster bei {size:?}");
    d
}
#[test]
fn material_von_hand_sowie_einstieg_und_ruecknahme() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = model(size, false);
        let b = d.p.book.clone();
        let doc = d.p.doc.clone();
        let initial = d.p.studio.probe_values().0;
        d.click_front("Licht und Material");
        d.click_front("Blaue Stunde");
        d.click_front("Lärche");
        let done = d.p.studio.probe_values().0;
        assert_eq!(done.sky, bildkern::Light::Blue);
        assert_eq!(done.paint.plaster, bildkern::licht::Plaster::Wood);
        assert_eq!(done.camera, initial.camera);
        d.click_front("Zurück");
        d.click_front("Zurück");
        assert_eq!(initial, d.p.studio.probe_values().0);
        d.click_front("Wiederholen");
        d.click_front("Kamera");
        d.click_front("Parallel");
        assert_eq!(
            d.p.studio.probe_values().0.camera.lens,
            bildkern::Lens::Parallel
        );
        d.click_front("Zum Plan");
        assert!(!d.p.studio.open);
        settle(&mut d);
        d.click_front("Rendern");
        settle(&mut d);
        assert_eq!(
            d.p.studio.probe_values().0.camera.lens,
            bildkern::Lens::Parallel
        );
        d.click_front("Schließen");
        assert!(!d.p.studio.open);
        assert_eq!(b, d.p.book);
        assert_eq!(doc, d.p.doc)
    }
}
#[test]
fn auftrag_verwerfen_korrigieren_und_uebernehmen() {
    let mut d = model(vec2(1280., 720.), true);
    let b = d.p.book.clone();
    let doc = d.p.doc.clone();
    let initial = d.p.studio.probe_values().0;
    wait(&mut d);
    d.click_front("Beispiel einsetzen");
    d.p.studio.probe_offer();
    settle(&mut d);
    d.click_front("Bisher");
    d.click_front("Variante");
    d.click_front("Schließen");
    d.click_front("Weiterarbeiten");
    d.click_front("Verwerfen");
    assert_eq!(initial, d.p.studio.probe_values().0);
    wait(&mut d);
    d.p.studio.probe_offer();
    settle(&mut d);
    d.click_front("Licht und Material");
    d.click_front("Salbeigrün");
    let corrected = d.p.studio.probe_values().0;
    assert_eq!(corrected.paint.plaster, bildkern::licht::Plaster::Sage);
    assert_eq!(initial.camera, corrected.camera);
    d.click_front("Änderungen");
    wait(&mut d);
    d.click_front("Übernehmen");
    assert!(!d.p.studio.probe_values().2);
    assert_eq!(corrected, d.p.studio.probe_values().0);
    d.click_front("Zurück");
    assert_eq!(initial, d.p.studio.probe_values().0);
    d.click_front("Wiederholen");
    assert_eq!(corrected, d.p.studio.probe_values().0);
    d.click_front("Ausgabe");
    d.click_front("Schließen");
    assert!(!d.p.studio.open);
    assert_eq!(b, d.p.book);
    assert_eq!(doc, d.p.doc)
}

#[test]
fn standort_im_plan_setzen_bewegen_und_zurueck() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = model(size, false);
        let old = (d.p.doc.clone(), d.p.book.clone());
        d.click_front("Kamera");
        d.click_front("Standpunkt");
        settle(&mut d);
        let recipe = d.p.studio.probe_values().0;
        let begin = recipe.camera.foot.unwrap();
        let box2 = d.p.studio.map_rect();
        assert!(box2.width() > 200. && box2.height() > 90.);
        if size.x < 1030. {
            d.click_front("Bild");
        }
        wait(&mut d);
        let (_, area, _, _) = d.p.studio.probe_values();
        assert!(area.width() > 60.);
        let at = area.center();
        d.run(vec![Event::PointerMoved(at)]);
        let key = |pressed| Event::Key {
            key: Key::W,
            physical_key: Some(Key::W),
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        d.run(vec![key(true)]);
        d.run(vec![key(false)]);
        settle(&mut d);
        let foot = d.p.studio.probe_values().0.camera.foot.unwrap();
        assert!(
            ((foot - begin).length() - 0.24).abs() < 0.0001,
            "{size:?} {foot:?} {begin:?}"
        );
        if size.x < 1030. {
            d.click_front("Einstellen")
        }
        settle(&mut d);
        let rect = d.p.studio.map_rect();
        d.press(rect.center() + vec2(rect.width() * 0.13, rect.height() * 0.15));
        settle(&mut d);
        assert_ne!(d.p.studio.probe_values().0.camera.foot.unwrap(), foot);
        d.click_front("Parallel");
        assert!(d.p.studio.probe_values().0.camera.foot.is_none());
        d.click_front("Schließen");
        assert_eq!((&old.0, &old.1), (&d.p.doc, &d.p.book))
    }
}

#[test]
fn waehlen_aufziehen_und_mit_maus_faerben() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = model(size, false);
        let doc = d.p.doc.clone();
        d.p.studio.landscape();
        wait(&mut d);
        let start = d.p.studio.probe_values().0;
        d.click_front("Licht und Material");
        d.click_front("Fläche wählen");
        wait(&mut d);
        let shop = d.p.studio.probe_field();
        assert!(shop.3, "{size:?} {shop:?}");
        let at = d.p.studio.point_on_image(14., -8.18, 2.77);
        d.press(at);
        wait(&mut d);
        let (choice, band, lines, pick, _) = d.p.studio.probe_field();
        assert!(
            choice.is_some() && !pick && band.is_none(),
            "{size:?} {choice:?}"
        );
        if size.x > 900. {
            assert!(lines > 24)
        }
        assert_eq!(d.p.studio.probe_values().0, start);
        d.click_front("Im Bild aufziehen");
        settle(&mut d);
        let a = d.p.studio.point_on_image(12.18, -8.18, 3.);
        let b = d.p.studio.point_on_image(16.18, -8.18, -0.18);
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        d.run(vec![Event::PointerMoved(a)]);
        d.run(vec![press(a, true)]);
        for n in 1..=4 {
            d.run(vec![Event::PointerMoved(a + (b - a) * ((n as f32) * 0.25))]);
        }
        d.run(vec![press(b, false)]);
        wait(&mut d);
        let (k, crop, _, _, drawing) = d.p.studio.probe_field();
        assert_eq!(k, choice);
        assert!(!drawing, "Auswahl {size:?}");
        let c = crop.unwrap();
        assert!(
            (c.size()[0] - 4.).abs() < 0.003
                && (c.level[0] + 0.18).abs() < 0.003
                && (c.level[1] - 3.).abs() < 0.003,
            "{size:?} {c:?}"
        );
        assert_eq!(d.p.studio.probe_values().0, start);
        d.click_front("Lärche");
        wait(&mut d);
        let done = d.p.studio.probe_values().0;
        let k = k.unwrap();
        assert_eq!(done.paint.surfaces.band(k), Some(c));
        assert_eq!(
            done.paint.surfaces.get(k),
            Some(bildkern::licht::Plaster::Wood)
        );
        assert_eq!(done.camera, start.camera);
        d.click_front("Zurück");
        assert_eq!(d.p.studio.probe_values().0, start);
        d.click_front("Wiederholen");
        assert_eq!(d.p.studio.probe_values().0, done);
        assert_eq!(d.p.doc, doc)
    }
}
