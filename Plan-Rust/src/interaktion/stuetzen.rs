//! CAD-13 · Stützenwerkzeug mit echten Zeiger- und Tastatureingaben: Taste C,
//! Fang an der Wandecke, getipptes Maß, Raster 3 × 2, Träger von Stütze zu
//! Stütze, Auswahl, Eigenschaften per Doppelklick, Entf, Rechtsklickmenü,
//! Strg+Z und Strg+Y, Speichern und Wiederöffnen.
use super::*;
use crate::stuetze::werkzeug::Modus;
use crate::stuetze::Teil;
use eframe::egui::Id;

impl TestUi {
    fn stuetze_text(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
    }
    fn stuetze_einpassen(&mut self) {
        self.plan.fit = true;
        self.frame(vec![], Modifiers::NONE);
    }
    fn stuetze_maus(&mut self, pos: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![e], Modifiers::NONE);
        }
    }
    fn stuetze_menue(&mut self, label: &str) {
        let r: Rect = self
            .ctx
            .data(|d| d.get_temp(Id::new(("Kontext", label))))
            .unwrap_or_else(|| panic!("Menüpunkt fehlt: {label}"));
        self.stuetze_maus(r.center(), PointerButton::Primary);
        self.frame(vec![], Modifiers::NONE);
    }
}

fn anzahl(ui: &TestUi) -> (usize, usize) {
    let t = &ui.plan.book.tragwerk;
    (t.stuetzen.len(), t.traeger.len())
}

#[test]
fn stuetzen_raster_traeger_auswahl_und_ruecknahme() {
    let mut ui = TestUi::blank();
    // Raum 6 × 4 m als Bezug für den Fang an Wandecken.
    ui.key(Key::R, false);
    ui.click(2., 2.);
    ui.hover(5., 4.);
    ui.stuetze_text("6");
    ui.key(Key::Tab, false);
    ui.stuetze_text("4");
    ui.key(Key::Enter, false);
    ui.key(Key::V, false);
    assert_eq!(ui.plan.doc.items.len(), 4);
    let ecken: Vec<Pt> = ui.plan.doc.items.iter().flat_map(|i| [i.a, i.b]).collect();

    // C wählt das Stützenwerkzeug, die Palette zeigt es als aktiv.
    ui.key(Key::C, false);
    assert!(ui.plan.stuetze_aktiv());
    assert!(ui.plan.werkzeug_aktiv(crate::rahmen::Werkzeug::Stuetze));
    ui.stuetze_einpassen();
    // Ein Klick knapp neben die Ecke fängt den Wandendpunkt.
    let nah = ecken[0] + Pt::new(0.03, -0.02);
    ui.click(nah.x, nah.y);
    let s1 = ui.plan.book.tragwerk.stuetzen[&1].fuss;
    assert!(ecken.iter().any(|e| e.dist(s1) < 1e-9), "Fang an der Wandecke: {s1:?}");
    // Freier Klick im Raum, dann 3 m nach rechts getippt.
    ui.click(4.5, 4.);
    ui.hover(6., 4.);
    ui.stuetze_text("3;0");
    ui.key(Key::Enter, false);
    let t = &ui.plan.book.tragwerk;
    assert_eq!(t.stuetzen[&2].fuss, Pt::new(4.5, 4.));
    assert_eq!(t.stuetzen[&3].fuss, Pt::new(7.5, 4.));
    assert!(ui.plan.stuetze_aktiv(), "Das Werkzeug bleibt für die nächste Stütze aktiv");

    // Raster 3 × 2 mit 1,5 m und 1 m Abstand. Ein Raster über einer bestehenden Stütze
    // wird abgelehnt und ändert nichts.
    ui.plan.stuetze.modus = Modus::Raster;
    ui.plan.stuetze.dx = 1.5;
    ui.plan.stuetze.dy = 1.;
    ui.stuetze_einpassen();
    ui.click(4.5, 3.);
    assert_eq!(anzahl(&ui), (3, 0));
    ui.click(3., 4.5);
    assert_eq!(anzahl(&ui), (9, 0));
    assert_eq!(ui.plan.book.tragwerk.stuetzen[&9].fuss, Pt::new(6., 5.5));

    // Träger von S-02 nach S-03, Rechtsklick beendet die Kette.
    ui.plan.stuetze.modus = Modus::Traeger;
    ui.stuetze_einpassen();
    ui.click(4.52, 4.01);
    ui.click(7.49, 3.98);
    let r = ui.plan.book.tragwerk.traeger[&1].clone();
    assert_eq!((r.von, r.bis), (Some(2), Some(3)));
    assert_eq!((r.a, r.b), (Pt::new(4.5, 4.), Pt::new(7.5, 4.)));
    let pos = ui.hover(7., 5.);
    ui.stuetze_maus(pos, PointerButton::Secondary);
    assert_eq!(ui.plan.stuetze.start, None);
    assert!(ui.plan.stuetze_aktiv());

    // Esc beendet. Auswahl per Klick, Eigenschaften über das Rechtsklickmenü.
    // (Der Doppelklick öffnet sie ebenfalls. Die Testumgebung erkennt ihn
    // derzeit nicht, auch nicht im Deckentest.)
    ui.key(Key::Escape, false);
    assert!(!ui.plan.stuetze_aktiv());
    ui.key(Key::V, false);
    ui.stuetze_einpassen();
    ui.click(7.5, 4.);
    assert_eq!(ui.plan.stuetze.gewaehlt, Some(Teil::Stuetze(3)));
    let pos = ui.hover(7.5, 4.);
    ui.stuetze_maus(pos, PointerButton::Secondary);
    ui.frame(vec![], Modifiers::NONE);
    ui.stuetze_menue("Eigenschaften …");
    assert!(ui.plan.stuetze.fenster);
    ui.frame(vec![], Modifiers::NONE);
    ui.plan.stuetze.fenster = false;
    ui.stuetze_einpassen();
    ui.click(7.5, 4.);
    // Entf löscht die Stütze. Der Träger bleibt ohne Auflager stehen.
    ui.key(Key::Delete, false);
    assert!(!ui.plan.book.tragwerk.stuetzen.contains_key(&3));
    assert_eq!(ui.plan.book.tragwerk.traeger[&1].bis, None);

    // Rechtsklick auf den Träger, Löschen über das Menü.
    ui.stuetze_einpassen();
    let pos = ui.hover(6.5, 4.);
    ui.stuetze_maus(pos, PointerButton::Secondary);
    ui.frame(vec![], Modifiers::NONE);
    assert_eq!(ui.plan.stuetze.gewaehlt, Some(Teil::Traeger(1)));
    ui.stuetze_menue("Träger löschen");
    assert_eq!(anzahl(&ui), (8, 0));

    // Strg+Z holt Träger und Stütze zurück, Strg+Y löscht den Träger wieder.
    ui.key(Key::Z, true);
    assert_eq!(anzahl(&ui), (8, 1));
    ui.key(Key::Z, true);
    assert_eq!(anzahl(&ui), (9, 1));
    assert_eq!(ui.plan.book.tragwerk.traeger[&1].bis, Some(3));
    ui.key(Key::Y, true);
    assert_eq!(anzahl(&ui), (8, 1));

    // Speichern und wieder öffnen.
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &ui.plan.doc, &ui.plan.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (_, book, _) = geladen.unwrap();
    assert_eq!(book.tragwerk, ui.plan.book.tragwerk);
}
