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
