//! Navigation zwischen den Arbeitsbereichen mit echten Eingabeereignissen.
use super::*;

impl Desk {
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.run(vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
        self.ruhe();
    }
    fn ruhe(&mut self) {
        for _ in 0..8 {
            self.run(vec![]);
        }
    }
    fn haus(size: Vec2) -> Self {
        let mut d = Self::new(size);
        let (doc, book) = crate::wohnhaus::project().unwrap();
        d.p.show_residence(doc, book);
        d.ruhe();
        d
    }
}

#[test]
fn alle_ziele_direkt_hintereinander_ohne_schliessen() {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut d = Desk::haus(size);
        let before = (d.p.doc.clone(), d.p.book.clone());
        type Offen = fn(&Plan) -> bool;
        // Die Planausgabe ist wie Grundriss und 3D eine Grundansicht. Sie
        // bleibt beim Öffnen eines Bereichs darunter stehen.
        let ziele: [(&'static str, &str, Offen); 9] = [
            ("Aufmaß", "aufmass", |p| p.survey.open),
            ("Grundstück", "standort", |p| p.site.open),
            ("Planausgabe", "ausgabe", |p| p.sheets.open || p.out.open),
            ("Koordination", "koordination", |p| p.references.open),
            ("Analyse", "analyse", |p| p.analysis.open),
            ("Mengen und Kosten", "mengen", |p| p.costs.open),
            ("Baustelle", "baustelle", |p| p.field.open),
            ("Projekt", "projekt", |p| p.entry.open),
            ("Aufmaß", "aufmass", |p| p.survey.open),
        ];
        for (name, zone, offen) in ziele {
            d.navigate(name);
            d.ruhe();
            assert!(offen(&d.p), "{name} bei {size:?}");
            assert_eq!(d.p.active_zone(), zone, "{size:?}");
            let andere = ziele
                .iter()
                .filter(|z| z.0 != name && z.1 != "ausgabe" && (z.2)(&d.p))
                .count();
            assert_eq!(andere, 0, "Nur ein Bereich nach {name} bei {size:?}");
        }
        d.navigate("Architektur");
        d.ruhe();
        assert!(!crate::bereich::offen(&d.c), "{size:?}");
        assert_eq!((d.p.doc.clone(), d.p.book.clone()), before);
    }
}

#[test]
fn offene_eingabe_haelt_den_bereich_fest() {
    let mut d = Desk::new(vec2(1440., 900.));
    d.p.sample_costs();
    d.ruhe();
    assert!(d.p.costs.pending());
    d.navigate("Analyse");
    d.ruhe();
    assert!(d.p.costs.open && d.p.costs.pending() && !d.p.analysis.open);
    // Erst das ausdrückliche Verwerfen gibt den Weg frei.
    d.click_front("Verwerfen");
    d.ruhe();
    if d.p.costs.open {
        d.click_front("Ja, verwerfen");
        d.ruhe();
    }
    assert!(!d.p.costs.open);
    d.navigate("Analyse");
    d.ruhe();
    assert!(d.p.analysis.open);
}

#[test]
fn esc_und_befehlssuche_im_bereich() {
    let mut d = Desk::haus(vec2(1440., 900.));
    d.navigate("Mengen und Kosten");
    d.ruhe();
    d.taste(Key::K, Modifiers::COMMAND);
    assert!(d.p.entry.open && d.p.costs.open);
    // Die Suche liegt oben. Esc schließt nur sie.
    d.taste(Key::Escape, Modifiers::NONE);
    assert!(!d.p.entry.open && d.p.costs.open);
    d.taste(Key::K, Modifiers::COMMAND);
    d.run(vec![Event::Text("Aufmaß".into())]);
    d.ruhe();
    d.taste(Key::Enter, Modifiers::NONE);
    assert!(!d.p.costs.open && !d.p.entry.open);
    assert!(crate::bereich::offen(&d.c));
    d.taste(Key::Escape, Modifiers::NONE);
    assert!(!crate::bereich::offen(&d.c));
}
