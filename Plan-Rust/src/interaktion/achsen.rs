//! BIM-33 · Achsenwerkzeug mit echten Zeiger- und Tastatureingaben: Taste I,
//! Raster per Klick, Achse ziehen, Maß tippen, Zwischenachse, Stütze am
//! Achskreuz und Rücknahme.
use super::*;
use crate::achsen::werkzeug::Modus;
use crate::achsen::{Glied, Schar};

impl TestUi {
    fn achsen_text(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
    }
    fn achsen_blick(&mut self) {
        self.plan.fit = false;
        self.plan.center = Pt::new(8., 4.5);
        self.plan.scale = 40.;
        self.frame(vec![], Modifiers::NONE);
    }
    fn achsen_lage(&self, name: &str) -> f64 {
        self.plan.book.achsen.achse(name).unwrap().2.lage
    }
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

#[test]
fn raster_setzen_achse_ziehen_tippen_und_stuetze_am_achskreuz() {
    let mut ui = TestUi::blank();
    ui.key(Key::I, false);
    assert!(ui.plan.achsen_aktiv());
    assert!(ui.plan.werkzeug_aktiv(crate::rahmen::Werkzeug::Achsen));
    assert_eq!(ui.plan.achsen.modus, Modus::Raster, "Ohne Raster beginnt das Werkzeug damit");
    ui.plan.achsen.felder = ["2 x 6".into(), "5".into()];
    ui.achsen_blick();
    ui.click(2., 2.);
    let r = &ui.plan.book.achsen.raster[0];
    assert_eq!((r.zahlen.len(), r.buchstaben.len(), r.ursprung), (3, 2, Pt::new(2., 2.)));
    assert_eq!(ui.plan.achsen.modus, Modus::Verschieben);

    // Achse 3 liegt bei x = 14 und wird 0,60 m nach rechts gezogen.
    ui.achsen_blick();
    let mitte = ui.plan.center;
    let von = ui.hover(14., 4.5);
    ui.button(von, true);
    ui.hover(14.3, 4.5);
    let bis = ui.hover(14.6, 4.5);
    ui.button(bis, false);
    nah(ui.achsen_lage("3"), 12.6);
    assert_eq!(ui.plan.center, mitte, "Das Blatt bleibt beim Ziehen einer Achse stehen");
    ui.key(Key::Z, true);
    nah(ui.achsen_lage("3"), 12.);
    assert!(ui.plan.achsen_aktiv(), "Nach der Rücknahme geht es mit Achsen weiter");

    // Anklicken, Maß tippen, Enter. Minus verschiebt nach links.
    ui.click(14., 4.5);
    ui.achsen_text("-0,5");
    ui.key(Key::Enter, false);
    nah(ui.achsen_lage("3"), 11.5);

    // I wechselt zum Einfügen. Zwischen 1 und 2 entsteht die Achse 1.1.
    ui.key(Key::I, false);
    assert_eq!(ui.plan.achsen.modus, Modus::Einfuegen(Schar::Zahlen));
    ui.click(5., 5.5);
    nah(ui.achsen_lage("1.1"), 3.);

    // Das Stützenwerkzeug fängt das Achskreuz 2/B und bindet die Stütze.
    ui.key(Key::C, false);
    assert!(!ui.plan.achsen_aktiv());
    ui.achsen_blick();
    ui.click(8.04, 6.97);
    assert_eq!(ui.plan.book.tragwerk.stuetzen[&1].fuss, Pt::new(8., 7.));
    let b = &ui.plan.book.achsen;
    assert_eq!(b.bindungen[&Glied::Stuetze(1)].text(b), "2 · B");
}
