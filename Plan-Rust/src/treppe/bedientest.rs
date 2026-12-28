//! Bedientest für das Treppenwerkzeug mit echten Eingabeereignissen:
//! G, Lauflinie ziehen, Länge tippen, Form wechseln, Rechtsklickmenü, Strg+Z.
use super::form::Form;
use crate::{app::Plan, kern::Pt};
use eframe::egui::{
    vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
};

struct Ui {
    ctx: Context,
    plan: Plan,
    time: f64,
}
impl Ui {
    fn haus() -> Self {
        let ctx = Context::default();
        let mut plan = Plan::new(&ctx);
        plan.sample_house();
        plan.notice = None;
        let mut ui = Self { ctx, plan, time: 0. };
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
    fn hover(&mut self, x: f64, y: f64) -> Pos2 {
        let pos = self.pos(x, y);
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        pos
    }
    fn button(&mut self, pos: Pos2, pressed: bool, button: PointerButton) {
        let e = Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![e], Modifiers::NONE);
    }
    fn click(&mut self, x: f64, y: f64) {
        let pos = self.hover(x, y);
        self.button(pos, true, PointerButton::Primary);
        self.button(pos, false, PointerButton::Primary);
    }
    /// Drücken, in Schritten ziehen, loslassen.
    fn ziehen(&mut self, a: (f64, f64), b: (f64, f64)) {
        let pa = self.hover(a.0, a.1);
        self.button(pa, true, PointerButton::Primary);
        let pb = self.pos(b.0, b.1);
        for k in 1..=6 {
            let q = pa + (pb - pa) * (k as f32 / 6.);
            self.frame(vec![Event::PointerMoved(q)], Modifiers::NONE);
        }
        self.button(pb, false, PointerButton::Primary);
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
    fn treppe(&self) -> Option<crate::treppe::Stair> {
        self.plan.book.house.as_ref().and_then(|h| h.stair(0)).cloned()
    }
}

// Antritt im Flur des Musterhauses, Lauf nach Norden.
const ANTRITT: (f64, f64) = (10.6, 7.5);

#[test]
fn g_ziehen_tippen_form_wechseln_und_zuruecknehmen() {
    let mut ui = Ui::haus();
    let vorher = ui.plan.book.clone();
    assert!(ui.treppe().is_none());

    // G startet das Zeichenwerkzeug statt des Editors.
    ui.key(Key::G, false);
    assert!(ui.plan.treppe_aktiv(), "Treppenwerkzeug aktiv");
    assert!(!ui.plan.st.open, "kein Editorfenster");
    assert!(ui.plan.werkzeug_aktiv(crate::rahmen::Werkzeug::Treppe));

    // Lauflinie vom Antritt nach Norden ziehen. Der Magnet rastet auf das
    // Regelmaß aus Geschosshöhe und Schrittmaß.
    let regel = {
        let h = ui.plan.book.house.as_ref().unwrap();
        let hoehe = h.z(1) - h.z(0);
        let n = (hoehe / 0.175).round();
        (n - 1.) * (0.63 - 2. * hoehe / n)
    };
    ui.ziehen(ANTRITT, (10.6, ANTRITT.1 - regel - 0.06));
    let s = ui.treppe().unwrap_or_else(|| panic!("Treppe gesetzt {regel} {:?}", ui.plan.notice.as_ref().map(|n| n.0.clone())));
    assert!((s.len() - regel).abs() < 1e-6, "Magnet auf {regel}: {}", s.len());
    let h = ui.plan.book.house.as_ref().unwrap();
    assert!(s.gerade());
    assert!(s.start.dist(Pt::new(ANTRITT.0, ANTRITT.1)) < 1e-6);
    let hoehe = h.z(1) - h.z(0);
    assert_eq!(s.rises, (hoehe / 0.175).round() as usize);
    assert!((2. * s.rise(h) + s.going() - 0.63).abs() < 1e-6, "Schrittmaß");
    assert!(s.air(h) >= 2.10 - 1e-9 && h.cut_area(1) > 0.);
    assert!(!ui.plan.treppe_aktiv(), "nach dem Setzen zurück zur Auswahl");

    // Strg+Z nimmt Lauf und Öffnung gemeinsam zurück.
    ui.key(Key::Z, true);
    assert!(ui.treppe().is_none());
    assert_eq!(ui.plan.book.house, vorher.house);

    // Antritt klicken, Länge 4 tippen, Enter: Austritt in Zeigerrichtung.
    ui.key(Key::G, false);
    ui.click(ANTRITT.0, ANTRITT.1);
    ui.hover(10.6, 5.0);
    ui.tippen("4");
    assert_eq!(ui.plan.st.zeichnen.eingabe, "4");
    ui.key(Key::Enter, false);
    let s = ui.treppe().expect("Treppe mit getippter Länge");
    assert!((s.len() - 4.0).abs() < 1e-6, "{}", s.len());
    assert!((s.end.y - (ANTRITT.1 - 4.)).abs() < 1e-6);
    ui.key(Key::Z, true);
    assert!(ui.treppe().is_none());

    // Form wechseln (Leertaste wie die Formwahl der Infoleiste), Breite per
    // Tab-Feld, dann L-Treppe über Antritt, Knick und Seite.
    ui.key(Key::G, false);
    ui.key(Key::Space, false);
    assert_eq!(ui.plan.st.zeichnen.form, Form::LPodest);
    ui.hover(10.0, 6.0);
    ui.key(Key::Tab, false);
    ui.tippen("1,1");
    ui.key(Key::Tab, false);
    assert!((ui.plan.st.zeichnen.breite - 1.1).abs() < 1e-9);
    ui.click(ANTRITT.0, ANTRITT.1);
    ui.click(10.6, 3.6);
    ui.click(9.0, 3.4);
    let s = ui
        .treppe()
        .unwrap_or_else(|| panic!("L-Treppe gesetzt {:?}", ui.plan.notice.as_ref().map(|n| n.0.clone())));
    assert_eq!(s.art.form, Form::LPodest);
    assert_eq!(s.art.knicke.len(), 1);
    assert!((s.width - 1.1).abs() < 1e-9);
    assert!(!s.linie().linksdrehung(1), "Wendung zur geklickten Seite");
    assert_eq!(s.stufen().iter().filter(|v| v.podest).count(), 1);

    // Typwechsel wie im Rechtsklickmenü, dann zweimal Strg+Z.
    let gesetzt = ui.plan.book.clone();
    super::auftrag::Auftrag::Bauart { geschoss: 0, nr: 0, bauart: super::form::Bauart::Holz }
        .ausfuehren(&mut ui.plan)
        .unwrap();
    ui.frame(vec![], Modifiers::NONE);
    ui.key(Key::Z, true);
    assert_eq!(ui.plan.book.house, gesetzt.house);
    ui.key(Key::Z, true);
    assert!(ui.treppe().is_none());
    assert_eq!(ui.plan.book.house, vorher.house);
}

#[test]
fn rechtsklick_auf_die_treppe_zeigt_die_treppenbefehle() {
    let mut ui = Ui::haus();
    ui.key(Key::G, false);
    ui.ziehen(ANTRITT, (10.6, 2.5));
    assert!(ui.treppe().is_some());
    ui.key(Key::V, false);
    let pos = ui.hover(10.6, 6.0);
    ui.button(pos, true, PointerButton::Secondary);
    ui.button(pos, false, PointerButton::Secondary);
    ui.frame(vec![], Modifiers::NONE);
    let menue = ui.plan.masse.menue.as_ref().map(|m| m.ziel);
    assert!(
        matches!(menue, Some(crate::kontext::Ziel::Treppe(k)) if k == crate::treppe::Kennung::from(0usize)),
        "Menü für die Treppe: {menue:?}"
    );
}

#[test]
fn rechtsklick_beendet_den_zug_und_esc_das_werkzeug() {
    let mut ui = Ui::haus();
    ui.key(Key::G, false);
    ui.click(ANTRITT.0, ANTRITT.1);
    assert_eq!(ui.plan.st.zeichnen.punkte.len(), 1);
    let pos = ui.hover(10.6, 5.0);
    ui.button(pos, true, PointerButton::Secondary);
    ui.button(pos, false, PointerButton::Secondary);
    assert!(ui.plan.st.zeichnen.punkte.is_empty());
    assert!(ui.plan.treppe_aktiv());
    ui.key(Key::Escape, false);
    assert!(!ui.plan.treppe_aktiv());
    assert!(ui.treppe().is_none());
}

/// BIM-27: Das Menü gehört zur Treppe unter dem Zeiger, nicht zum Geschosspaar.
#[test]
fn rechtsklick_trifft_jede_von_zwei_treppen() {
    let mut ui = Ui::haus();
    for treppe in [crate::treppe::Stair::sample(), crate::treppe::mehrfachtest::lauf_b()] {
        crate::treppe::auftrag::Auftrag::Setzen { treppe }.ausfuehren(&mut ui.plan).unwrap();
    }
    ui.key(Key::V, false);
    for (x, nr) in [(10.65, 0), (8.75, 1)] {
        ui.key(Key::Escape, false);
        let pos = ui.hover(x, 6.0);
        ui.button(pos, true, PointerButton::Secondary);
        ui.button(pos, false, PointerButton::Secondary);
        ui.frame(vec![], Modifiers::NONE);
        let menue = ui.plan.masse.menue.as_ref().map(|m| m.ziel);
        let soll = crate::treppe::Kennung { lower: 0, nr };
        assert!(matches!(menue, Some(crate::kontext::Ziel::Treppe(k)) if k == soll), "{x}: {menue:?}");
    }
}
