//! Arbeitsbereich „Häuser und Gebäudefugen“ mit echten Eingabeereignissen im
//! ganzen Fenster.
use super::*;
use crate::einstieg::Action;
use eframe::egui::{
    vec2, Event, FullOutput, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
};

const STRG: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

struct Tisch {
    p: Box<Plan>,
    c: Context,
    groesse: Vec2,
    zeit: f64,
}
impl Tisch {
    fn neu(groesse: Vec2, p: Box<Plan>) -> Self {
        let c = Context::default();
        // Der Programmstart richtet Schriften und Stil des Fensters ein.
        drop(Box::new(Plan::new(&c)));
        let mut t = Self { p, c, groesse, zeit: 0. };
        t.ruhe();
        t.p.run_entry_action(Action::Haeuser);
        assert!(t.p.hausgruppe.open);
        t.ruhe();
        t
    }
    fn bild(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        self.zeit += 1. / 30.;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.groesse)),
            time: Some(self.zeit),
            events,
            modifiers,
            focused: true,
            ..Default::default()
        };
        self.c.run(eingabe, |c| self.p.ui(c))
    }
    fn ruhe(&mut self) {
        for _ in 0..6 {
            self.bild(vec![], Modifiers::NONE);
        }
    }
    /// Mitte des zuletzt gezeichneten, vollständig sichtbaren Texts.
    fn ort(&mut self, text: &str) -> Option<Pos2> {
        let schirm = Rect::from_min_size(Pos2::ZERO, self.groesse);
        let out = self.bild(vec![], Modifiers::NONE);
        out.shapes.iter().rev().find_map(|s| {
            let Shape::Text(t) = &s.shape else { return None };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            let frei = schirm.contains_rect(r) && s.clip_rect.expand(1.).contains_rect(r);
            (t.galley.text() == text && frei).then_some(r.center())
        })
    }
    fn rad(&mut self, dy: f32) {
        let q = Pos2::new(self.groesse.x - 160., self.groesse.y * 0.7);
        let rad = Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0., dy), modifiers: Modifiers::NONE };
        self.bild(vec![Event::PointerMoved(q), rad], Modifiers::NONE);
        self.ruhe();
    }
    /// Sucht den Text und blättert dafür die Spalte durch.
    fn finden(&mut self, text: &str) -> Pos2 {
        if let Some(q) = self.ort(text) {
            return q;
        }
        for _ in 0..12 {
            self.rad(400.);
        }
        for _ in 0..60 {
            if let Some(q) = self.ort(text) {
                return q;
            }
            self.rad(-60.);
        }
        panic!("Nicht erreichbar bei {:?}: {text}", self.groesse)
    }
    fn klick(&mut self, text: &str) {
        let pos = self.finden(text);
        self.bild(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.ruhe();
    }
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.bild(vec![e], modifiers);
        }
        self.ruhe();
    }
    /// Klickt das leere Feld mit diesem Hinweistext an und schreibt hinein.
    fn schreiben(&mut self, feld: &str, text: &str) {
        self.klick(feld);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.ruhe();
    }
}

#[test]
fn doppelhaus_in_jeder_fenstergroesse() {
    for groesse in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 900.)] {
        let mut t = Tisch::neu(groesse, plan());
        t.klick("Reihe oder Doppelhaus …");
        // Ohne Fugenbreite steht der Grund da, übernommen wird nichts.
        t.finden("Breite der Gebäudefuge in mm eingeben.");
        t.klick("Übernehmen");
        assert!(t.p.book.hausgruppe.is_empty());
        t.schreiben("Breite eingeben", "40");
        t.schreiben("wie Außenwand", "175");
        t.klick("Übernehmen");
        assert_eq!(t.p.book.hausgruppe.haeuser.len(), 2, "{groesse:?}");
        near(t.p.book.hausgruppe.haeuser[1].lage.x, 6.04);
        t.finden("In der Zeichnung");
        // Das zweite Haus öffnen, der Bereich bleibt stehen.
        t.klick("Öffnen");
        assert_eq!(aktives(&t.p.book), Some(kennung(&t.p, 2).as_str()));
        assert!(t.p.hausgruppe.open);
        t.klick("Schließen");
        assert!(!t.p.hausgruppe.open);
    }
}

#[test]
fn ruecknahme_und_offene_eingaben() {
    let mut t = Tisch::neu(vec2(1440., 900.), plan());
    t.klick("Reihe oder Doppelhaus …");
    t.schreiben("Breite eingeben", "40");
    assert!(t.p.hausgruppe.pending());
    t.klick("Schließen");
    assert!(t.p.hausgruppe.open, "Offene Eingaben halten den Bereich offen");
    t.klick("Übernehmen");
    assert_eq!(t.p.book.hausgruppe.haeuser.len(), 2);
    t.taste(Key::Z, STRG);
    assert!(t.p.book.hausgruppe.is_empty() && t.p.hausgruppe.open);
    t.klick("Reihe oder Doppelhaus …");
    t.klick("Verwerfen");
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(!t.p.hausgruppe.open);
}
