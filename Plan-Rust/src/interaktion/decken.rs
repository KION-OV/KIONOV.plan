//! BIM-12 · Deckenwerkzeug mit echten Zeiger- und Tastatureingaben: Decke per
//! Klick in den Raum, Öffnung über das Rechtsklickmenü mit getipptem Maß,
//! Polygon mit Länge, Eigenschaften per Doppelklick, Strg+Z und Strg+Y.
use super::*;
use crate::platte::decke::werkzeug::Modus;
use eframe::egui::Id;

impl TestUi {
    fn decke_text(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
    }
    fn decke_maus(&mut self, pos: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![e], Modifiers::NONE);
        }
    }
    /// Grundriss neu einpassen. Wenn sich die Zeichenfläche kurz ändert,
    /// etwa beim Kontextmenü, bleibt er sonst unter dem Zeiger stehen und
    /// die Modellkoordinaten des Tests wandern aus dem Bild.
    fn decke_einpassen(&mut self) {
        self.plan.fit = true;
        self.frame(vec![], Modifiers::NONE);
    }
    fn decke_menue(&mut self, label: &str) {
        let r: Rect = self
            .ctx
            .data(|d| d.get_temp(Id::new(("Kontext", label))))
            .unwrap_or_else(|| panic!("Menüpunkt fehlt: {label}"));
        self.decke_maus(r.center(), PointerButton::Primary);
        self.frame(vec![], Modifiers::NONE);
    }
}

fn flaeche(k: &[Pt]) -> f64 {
    crate::platte::flaeche(k)
}

#[test]
fn decke_im_raum_oeffnung_polygon_und_ruecknahme() {
    let mut ui = TestUi::blank();
    // Raum 6 × 4 m mit Wänden 0,36 m wie im Wandtest.
    ui.key(Key::R, false);
    ui.click(2., 2.);
    ui.hover(5., 4.);
    ui.decke_text("6");
    ui.key(Key::Tab, false);
    ui.decke_text("4");
    ui.key(Key::Enter, false);
    ui.key(Key::V, false);
    assert_eq!(ui.plan.doc.items.len(), 4);

    // N wählt das Deckenwerkzeug. Ein Klick in den Raum legt die Decke an.
    ui.key(Key::N, false);
    assert!(ui.plan.decke_aktiv());
    ui.plan.decke.modus = Modus::Raum;
    ui.decke_einpassen();
    ui.click(5., 4.);
    let d = ui.plan.book.decken.get(1).expect("Decke im Raum").clone();
    assert!((flaeche(&d.kontur) - 5.64 * 3.64).abs() < 1e-6, "{}", flaeche(&d.kontur));
    assert!(ui.plan.decke_aktiv(), "Das Werkzeug bleibt für die nächste Decke aktiv");

    // Auswahl, Rechtsklick auf die Decke, Öffnung durch alle Schichten.
    ui.key(Key::V, false);
    assert!(!ui.plan.decke_aktiv());
    ui.decke_einpassen();
    let pos = ui.hover(5., 4.);
    ui.decke_maus(pos, PointerButton::Secondary);
    ui.frame(vec![], Modifiers::NONE);
    assert_eq!(ui.plan.decke.gewaehlt, Some(1));
    ui.decke_menue("Öffnung durch alle Schichten");
    assert!(ui.plan.decke_aktiv());
    ui.decke_einpassen();
    ui.click(3., 3.);
    ui.hover(4., 4.);
    ui.decke_text("1;0,8");
    ui.key(Key::Enter, false);
    let d = ui.plan.book.decken.get(1).unwrap().clone();
    assert_eq!(d.oeffnungen.len(), 1);
    assert!(d.oeffnungen[0].schichten.is_none());
    assert!((flaeche(&d.oeffnungen[0].kontur) - 0.8).abs() < 1e-6);

    // Esc beendet das Werkzeug. Doppelklick auf die Decke öffnet die Eigenschaften.
    ui.key(Key::Escape, false);
    assert!(!ui.plan.decke_aktiv());
    ui.decke_einpassen();
    let pos = ui.hover(6., 5.);
    // egui zählt Klicks innerhalb von 0,6 s als Dreifachklick. Eine Sekunde warten.
    for _ in 0..30 {
        ui.frame(vec![], Modifiers::NONE);
    }
    for _ in 0..2 {
        ui.button(pos, true);
        ui.button(pos, false);
    }
    assert_eq!(ui.plan.decke.gewaehlt, Some(1));
    assert!(ui.plan.decke.fenster);
    for _ in 0..2 {
        ui.frame(vec![], Modifiers::NONE);
    }
    ui.plan.decke.fenster = false;

    // Polygon: Ecke, Länge 3 m nach rechts, Ecke, Enter schließt.
    ui.key(Key::N, false);
    ui.plan.decke.modus = Modus::Polygon;
    ui.decke_einpassen();
    ui.click(3., 3.);
    ui.hover(5., 3.);
    ui.decke_text("3");
    ui.key(Key::Enter, false);
    ui.click(6., 5.);
    ui.key(Key::Enter, false);
    let p = ui.plan.book.decken.get(2).expect("Polygondecke").clone();
    assert_eq!(p.kontur.len(), 3);
    assert!((flaeche(&p.kontur) - 3.).abs() < 1e-6, "{}", flaeche(&p.kontur));

    // Strg+Z nimmt Polygon und Öffnung zurück, Strg+Y stellt die Öffnung wieder her.
    ui.key(Key::Escape, false);
    ui.key(Key::Z, true);
    assert!(ui.plan.book.decken.get(2).is_none());
    ui.key(Key::Z, true);
    assert!(ui.plan.book.decken.get(1).unwrap().oeffnungen.is_empty());
    ui.key(Key::Y, true);
    assert_eq!(ui.plan.book.decken.get(1).unwrap().oeffnungen.len(), 1);

    // Speichern und wieder öffnen.
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &ui.plan.doc, &ui.plan.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (_, book, _) = geladen.unwrap();
    assert_eq!(book.decken, ui.plan.book.decken);
}
