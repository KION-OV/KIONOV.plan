//! BIM-11 · Bedientest mit echten Zeiger- und Tastatureingaben über
//! `Plan::ui`: Projektbrowser, Fenster, halbe Geschosshöhe, Teilgeschoss mit
//! getipptem Maß, Luftraum über das Rechtsklickmenü und über zwei Ecken,
//! Esc, Strg+Z und Strg+Y.
use super::bedienung::Was;
use super::Art;
use crate::{app::Plan, kern::Pt};
use eframe::egui::{vec2, Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

struct Ui {
    ctx: Context,
    plan: Plan,
    time: f64,
}
impl Ui {
    fn haus() -> Self {
        let ctx = Context::default();
        let plan = super::tests::haus_in(&ctx, 2);
        let mut ui = Self { ctx, plan, time: 0. };
        ui.plan.fit = true;
        for _ in 0..3 {
            ui.frame(vec![], Modifiers::NONE);
        }
        assert!(ui.plan.area.is_positive() && ui.plan.scale > 0.);
        ui
    }
    fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.time += 1. / 30.;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
            time: Some(self.time),
            focused: true,
            modifiers,
            events,
            ..Default::default()
        };
        let _ = self.ctx.run(input, |c| self.plan.ui(c));
    }
    fn pos(&self, x: f64, y: f64) -> Pos2 {
        let p = &self.plan;
        let pos = p.area.center() + vec2((x - p.center.x) as f32, (y - p.center.y) as f32) * p.scale;
        assert!(p.area.contains(pos), "Außerhalb der Zeichenfläche bei {x}, {y}");
        pos
    }
    fn maus(&mut self, pos: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![e], Modifiers::NONE);
        }
    }
    fn click(&mut self, x: f64, y: f64) {
        let pos = self.pos(x, y);
        self.maus(pos, PointerButton::Primary);
    }
    fn rechtsklick(&mut self, x: f64, y: f64) {
        let pos = self.pos(x, y);
        self.maus(pos, PointerButton::Secondary);
        self.frame(vec![], Modifiers::NONE);
    }
    fn key(&mut self, key: Key, ctrl: bool) {
        let modifiers = Modifiers { ctrl, command: ctrl, ..Default::default() };
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.frame(vec![e], modifiers);
        }
    }
    fn tippen(&mut self, t: &str) {
        self.frame(vec![Event::Text(t.into())], Modifiers::NONE);
    }
    /// Klick auf eine Schaltfläche aus Browser, Fenster oder Menü.
    fn knopf(&mut self, gruppe: &'static str, label: &str) {
        let r: Rect = self
            .ctx
            .data(|d| d.get_temp(Id::new((gruppe, label))))
            .unwrap_or_else(|| panic!("Schaltfläche fehlt: {label}"));
        self.maus(r.center(), PointerButton::Primary);
        self.frame(vec![], Modifiers::NONE);
    }
    fn oeffnungen_og(&self) -> Vec<String> {
        self.plan
            .book
            .decken
            .auf_ebene(1)
            .flat_map(|d| d.oeffnungen.iter().map(|o| o.name.clone()))
            .collect()
    }
}

#[test]
fn browser_fenster_zeichnen_menue_und_ruecknahme() {
    let mut ui = Ui::haus();
    let vorher = ui.plan.book.clone();
    let h = ui.plan.book.house.as_ref().unwrap();
    let halb = (h.z(1) - h.z(0)) / 2.;

    // Der Projektbrowser öffnet das Fenster.
    assert!(!ui.plan.teilg.fenster);
    ui.knopf("Teilgeschoss", "Browser");
    assert!(ui.plan.teilg.fenster, "Fenster über den Projektbrowser");
    ui.frame(vec![], Modifiers::NONE);

    // Halbe Geschosshöhe wählen und die Halbebene zeichnen: erste Ecke
    // klicken, Breite und Tiefe tippen.
    ui.knopf("Teilgeschoss", "½ Geschoss hoch");
    assert!((ui.plan.teilg.versatz - halb).abs() < 1e-9);
    ui.knopf("Teilgeschoss", "Teilgeschoss zeichnen");
    assert!(ui.plan.teilgeschoss_aktiv());
    assert_eq!(ui.plan.teilg.was, Was::Teilgeschoss);
    ui.click(0.5, 5.2);
    assert_eq!(ui.plan.teilg.start, Some(Pt::new(0.5, 5.2)));
    ui.tippen("2,5;2");
    assert_eq!(ui.plan.teilg.eingabe, "2,5;2");
    ui.key(Key::Enter, false);
    let t = ui.plan.book.teilebenen.teile.get(&1).cloned().expect("Teilgeschoss angelegt");
    assert!((t.versatz - halb).abs() < 1e-9);
    assert!((t.flaeche() - 5.).abs() < 1e-9, "{}", t.flaeche());
    assert!(t.kontur.contains(&Pt::new(0.5, 5.2)));
    assert!(t.decke.is_some_and(|d| ui.plan.book.decken.get(d).is_some()));
    assert!(!ui.plan.teilgeschoss_aktiv(), "nach dem Setzen zurück zur Auswahl");

    // Rechtsklick in das Arbeitszimmer: „Als Luftraum“ nimmt die Raumkontur.
    ui.rechtsklick(2.5, 1.5);
    ui.knopf("Kontext", "Als Luftraum");
    let b = ui.plan.book.teilebenen.bereiche.get(&1).cloned().expect("Luftraum angelegt");
    assert_eq!((b.art, b.ebene, b.bis), (Art::Luftraum, 0, 1));
    assert!(b.flaeche() > 10., "Raumkontur: {}", b.flaeche());
    assert_eq!(ui.oeffnungen_og(), vec!["Luftraum L-01".to_string()]);

    // Strg+Z schließt die Decke wieder, Strg+Y öffnet sie.
    ui.key(Key::Z, true);
    assert!(ui.plan.book.teilebenen.bereiche.is_empty());
    assert!(ui.oeffnungen_og().is_empty());
    assert!(ui.plan.book.teilebenen.teile.contains_key(&1), "die Halbebene bleibt");
    ui.key(Key::Y, true);
    assert_eq!(ui.oeffnungen_og().len(), 1);

    // Rechtsklick in den Luftraum schließt ihn über das Menü.
    ui.rechtsklick(2.5, 1.5);
    ui.knopf("Kontext", "Luftraum L-01 schließen");
    assert!(ui.plan.book.teilebenen.bereiche.is_empty());
    assert!(ui.oeffnungen_og().is_empty());

    // Luftraum über zwei Ecken zeichnen. Esc bricht das Werkzeug ab.
    ui.knopf("Teilgeschoss", "Luftraum zeichnen");
    assert!(ui.plan.teilgeschoss_aktiv());
    ui.key(Key::Escape, false);
    assert!(!ui.plan.teilgeschoss_aktiv());
    ui.knopf("Teilgeschoss", "Luftraum zeichnen");
    ui.plan.fit = true;
    ui.frame(vec![], Modifiers::NONE);
    ui.click(0.6, 1.1);
    ui.click(4.1, 3.1);
    let b = ui.plan.book.teilebenen.bereiche.values().next().cloned().expect("Luftraum gezeichnet");
    assert!((b.flaeche() - 7.).abs() < 1e-6, "{}", b.flaeche());
    assert_eq!(ui.oeffnungen_og().len(), 1);

    // Das Fenster entfernt die Halbebene samt Boden.
    let boden = t.decke.unwrap();
    ui.frame(vec![], Modifiers::NONE);
    ui.knopf("Teilgeschoss", "TG-01 entfernen");
    assert!(ui.plan.book.teilebenen.teile.is_empty());
    assert!(ui.plan.book.decken.get(boden).is_none());

    // Im Obergeschoss steht das Kreuz des Luftraums. Zurück bis zum Anfang.
    ui.plan.switch_floor(1);
    ui.frame(vec![], Modifiers::NONE);
    ui.plan.switch_floor(0);
    for _ in 0..5 {
        ui.key(Key::Z, true);
    }
    assert_eq!(ui.plan.book.teilebenen, vorher.teilebenen);
    assert_eq!(ui.plan.book.decken, vorher.decken);
}

impl Ui {
    /// Zieht mit gedrückter linker Taste von einem Modellpunkt zum anderen.
    fn ziehen(&mut self, von: (f64, f64), nach: (f64, f64)) {
        let (a, b) = (self.pos(von.0, von.1), self.pos(nach.0, nach.1));
        self.frame(vec![Event::PointerMoved(a)], Modifiers::NONE);
        let taste = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![taste(a, true)], Modifiers::NONE);
        for i in 1..=6 {
            let t = i as f32 / 6.;
            self.frame(vec![Event::PointerMoved(a + (b - a) * t)], Modifiers::NONE);
        }
        self.frame(vec![taste(b, false)], Modifiers::NONE);
        self.frame(vec![], Modifiers::NONE);
    }
}

#[test]
fn palette_taste_auswahl_und_griffe() {
    use crate::rahmen::Werkzeug;
    let mut ui = Ui::haus();
    let vorher = ui.plan.book.clone();
    // Taste Q startet das Werkzeug, weitere Q schalten die Art weiter.
    assert_eq!(Werkzeug::Luftraum.eintrag().taste, Some(Key::Q));
    ui.key(Key::Q, false);
    assert!(ui.plan.werkzeug_aktiv(Werkzeug::Luftraum) && ui.plan.teilg.fenster);
    assert_eq!(ui.plan.teilg.was, Was::Luftraum);
    ui.key(Key::Q, false);
    assert_eq!(ui.plan.teilg.was, Was::Ruecksprung);
    ui.key(Key::Q, false);
    assert_eq!(ui.plan.teilg.was, Was::Teilgeschoss);
    ui.key(Key::Q, false);
    assert_eq!(ui.plan.teilg.was, Was::Luftraum);
    ui.plan.fit = true;
    ui.frame(vec![], Modifiers::NONE);
    ui.click(0.6, 1.1);
    ui.click(4.1, 3.1);
    let b = ui.plan.book.teilebenen.bereiche.values().next().cloned().expect("Luftraum gezeichnet");
    assert!((b.flaeche() - 7.).abs() < 1e-6);
    assert!(!ui.plan.werkzeug_aktiv(Werkzeug::Luftraum));

    // Klick auf die Kante wählt den Luftraum, ein Klick daneben hebt auf.
    assert_eq!(ui.plan.teilg.wahl, None);
    ui.click(2.3, 1.1);
    assert_eq!(ui.plan.teilg.wahl, Some(super::Ziel::Bereich(b.id)));
    ui.click(2.3, 2.1);
    assert_eq!(ui.plan.teilg.wahl, None, "die Fläche selbst wählt nicht");
    ui.click(2.3, 1.1);

    // Der Eckgriff zieht das Rechteck größer. Ein Schritt im Verlauf.
    ui.ziehen((4.1, 3.1), (4.6, 3.6));
    let groesser = ui.plan.book.teilebenen.bereiche[&b.id].clone();
    assert!((groesser.flaeche() - 10.).abs() < 1e-6, "{}", groesser.flaeche());
    assert_eq!(groesser.kontur.len(), 4);
    let og: Vec<_> = ui.plan.book.decken.auf_ebene(1).flat_map(|d| d.oeffnungen.iter()).collect();
    assert!((crate::platte::flaeche(&og[0].kontur) - 10.).abs() < 1e-6, "die Deckenöffnung folgt");
    ui.key(Key::Z, true);
    assert!((ui.plan.book.teilebenen.bereiche[&b.id].flaeche() - 7.).abs() < 1e-6);
    ui.key(Key::Y, true);

    // Entf schließt den gewählten Luftraum.
    ui.click(2.3, 1.1);
    assert!(ui.plan.teilg.wahl.is_some());
    ui.key(Key::Delete, false);
    assert!(ui.plan.book.teilebenen.bereiche.is_empty());
    assert_eq!(ui.plan.teilg.wahl, None);
    for _ in 0..3 {
        ui.key(Key::Z, true);
    }
    assert_eq!(ui.plan.book.teilebenen, vorher.teilebenen);
    assert_eq!(ui.plan.book.decken, vorher.decken);
}

#[test]
fn griff_haelt_das_rechteck() {
    use super::griffe::ziehen;
    let k = vec![Pt::new(0., 0.), Pt::new(4., 0.), Pt::new(4., 2.), Pt::new(0., 2.)];
    assert_eq!(ziehen(&k, 2, Pt::new(5., 3.)), vec![Pt::new(0., 0.), Pt::new(5., 0.), Pt::new(5., 3.), Pt::new(0., 3.)]);
    assert_eq!(ziehen(&k, 0, Pt::new(-1., 1.)), vec![Pt::new(-1., 1.), Pt::new(4., 1.), Pt::new(4., 2.), Pt::new(-1., 2.)]);
    // Eine freie Kontur verschiebt nur die gezogene Ecke.
    let frei = vec![Pt::new(0., 0.), Pt::new(4., 0.), Pt::new(5., 2.), Pt::new(0., 2.)];
    assert_eq!(ziehen(&frei, 1, Pt::new(4.5, 0.5))[2], Pt::new(5., 2.));
}
