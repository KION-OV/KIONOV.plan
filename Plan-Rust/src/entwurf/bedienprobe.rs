use super::*;
#[test]
fn entwurf_aus_befehlssuche_bis_zur_uebernahme() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        d.p.replace(Default::default(), "Neu");
        d.p.open_commands();
        for _ in 0..4 {
            d.run(vec![]);
        }
        d.run(vec![Event::Text("Gebäude entwerfen".into())]);
        d.click_front("Gebäude entwerfen");
        assert!(d.p.concept.open);
        d.click_front("Lokal entwerfen");
        d.click_front("Fenster wählen");
        let out = d.run(vec![]);
        let label = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text().starts_with("F1   ·") => {
                    Some(t.galley.text().to_owned())
                }
                _ => None,
            })
            .expect("Fenster 1 im Auswahlmenü");
        d.click_front(&label);
        d.front_text("Brüstung");
        d.click_front("3D");
        d.front_text("Fenster 1");
        d.click_front("Grundriss");
        d.front_text("Fenster 1");
        d.click_front("Flächenvergleich");
        d.click_front("Nächste Variante");
        d.click_front("Flächenvergleich");
        assert!(d.p.doc.items.is_empty());
        d.click_front("Ins Modell übernehmen");
        assert!(!d.p.concept.open);
        assert!(d.p.doc.items.len() > 10);
        let rooms = crate::raeume::erkennen(&d.p.doc);
        let labels = crate::raumdaten::stamps(&d.p.book, 0, &rooms);
        assert!(labels
            .iter()
            .any(|s| s.info.name == "Wohnen" && s.info.target == 30.));
        assert!(d.p.apply_step(false).unwrap());
        assert!(d.p.doc.items.is_empty());
    }
}

#[test]
fn handskizze_aus_suche_freihand_zoom_und_abbruch() {
    for size in [vec2(2560., 1440.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        d.p.replace(Default::default(), "Handskizze");
        d.p.open_commands();
        for _ in 0..4 {
            d.run(vec![]);
        }
        d.run(vec![Event::Text("Handskizze".into())]);
        d.click_front("Handskizze");
        assert!(d.p.concept.open);
        d.click_front("Einzelraum");
        d.click_front("Freihand");
        let bild = |d: &Desk| {
            d.c.data(|m| m.get_temp::<Rect>(Id::new("ENT-03.Zeichenfläche")))
                .unwrap()
        };
        let r = bild(&d);
        let punkte = [
            [0.13, 0.12],
            [0.84, 0.12],
            [0.84, 0.43],
            [0.51, 0.43],
            [0.51, 0.81],
            [0.13, 0.81],
            [0.13, 0.12],
        ]
        .map(|[x, y]| r.min + vec2(x * r.width(), y * r.height()));
        let stift = |pressed| Event::PointerButton {
            pos: punkte[0],
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        d.run(vec![Event::PointerMoved(punkte[0]), stift(true)]);
        for k in punkte.windows(2) {
            for j in 1..=4 {
                d.run(vec![Event::PointerMoved(k[0].lerp(k[1], j as f32 / 4.))]);
            }
        }
        d.run(vec![stift(false)]);
        d.front_text("6");
        d.click_front("Zurück");
        d.click_front("Wiederholen");
        d.front_text("6");
        d.click_front("Wand 1");
        let alt = bild(&d);
        d.run(vec![Event::PointerMoved(alt.center())]);
        d.run(vec![Event::Zoom(1.25)]);
        assert!(bild(&d).width() > alt.width() * 1.20);
        d.click_front("125 %");
        assert!((bild(&d).width() - alt.width()).abs() < 1.);
        d.click_front("Schließen");
        assert!(!d.p.concept.open);
        assert!(d.p.doc.items.is_empty() && d.p.book.skizzen.is_empty());
    }
}
