//! Arbeitsbereich „Leitungen & Hausanschlüsse“ mit echten Eingabeereignissen im
//! ganzen Fenster.
use super::*;
use crate::einstieg::Action;
use eframe::egui::{
    vec2, Event, FullOutput, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
};

const GROSS: Vec2 = vec2(1440., 900.);
const STRG: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

struct Tisch {
    p: Box<Plan>,
    c: Context,
    groesse: Vec2,
    zeit: f64,
}
impl Tisch {
    fn decken(groesse: Vec2) -> Self {
        let p = plan();
        let c = Context::default();
        // Der Programmstart richtet Schriften und Stil des Fensters ein.
        drop(Box::new(Plan::new(&c)));
        let mut t = Self { p, c, groesse, zeit: 0. };
        t.p.entry.open = false;
        t.ruhe();
        t
    }
    fn neu(groesse: Vec2) -> Self {
        let mut t = Self::decken(groesse);
        t.p.run_entry_action(Action::Aussenleitungen);
        assert!(t.p.aussenleitungen.open);
        t.ruhe();
        t
    }
    fn bild(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        self.zeit += 1. / 30.;
        self.c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.groesse)),
                time: Some(self.zeit),
                events,
                modifiers,
                focused: true,
                ..Default::default()
            },
            |c| self.p.ui(c),
        )
    }
    fn ruhe(&mut self) {
        for _ in 0..6 {
            self.bild(vec![], Modifiers::NONE);
        }
    }
    /// Mitte des ersten vollständig sichtbaren Texts in der Spalte.
    fn ort(&mut self, text: &str) -> Option<Pos2> {
        let schirm = Rect::from_min_size(Pos2::ZERO, self.groesse);
        let out = self.bild(vec![], Modifiers::NONE);
        out.shapes.iter().find_map(|s| {
            let Shape::Text(t) = &s.shape else {
                return None;
            };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == text && schirm.contains_rect(r) && s.clip_rect.expand(1.).contains_rect(r))
                .then_some(r.center())
        })
    }
    fn rad(&mut self, dy: f32) {
        let q = Pos2::new(self.groesse.x - 160., self.groesse.y * 0.7);
        let rad = Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0., dy), modifiers: Modifiers::NONE };
        self.bild(vec![Event::PointerMoved(q), rad], Modifiers::NONE);
        self.ruhe();
    }
    fn finden(&mut self, text: &str) -> Pos2 {
        if let Some(q) = self.ort(text) {
            return q;
        }
        for _ in 0..16 {
            self.rad(400.);
        }
        for _ in 0..120 {
            if let Some(q) = self.ort(text) {
                return q;
            }
            self.rad(-60.);
        }
        panic!("Nicht erreichbar bei {:?}: {text}", self.groesse)
    }
    fn maus(&mut self, q: Pos2) {
        self.bild(vec![Event::PointerMoved(q)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton { pos: q, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.ruhe();
    }
    fn klick(&mut self, text: &str) {
        let q = self.finden(text);
        self.maus(q);
    }
    /// Klick im Lageplan, in Metern.
    fn plan(&mut self, x: f32, y: f32) {
        let (o, scale) = self.p.aussenleitungen.blick.lage;
        self.maus(o + vec2(x, y) * scale);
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
    fn leitungen(&self) -> &Aussenleitungen {
        &self.p.book.aussenleitungen
    }
}

#[test]
fn ortung_anfordern_messen_und_zuruecknehmen() {
    let mut t = Tisch::neu(GROSS);
    t.finden("4 Ortungen nötig");
    t.klick("Ortung anfordern");
    assert_eq!(t.leitungen().ortungen[&1].ort, pt(20., 22.));
    t.klick("Messung eintragen …");
    t.finden("Messung an AL-02");
    // „Quelle“ ist Pflicht, vorher bleibt die Übernahme gesperrt.
    t.schreiben("Gemessener Wert", "1,10");
    t.klick("Übernehmen");
    assert_eq!(t.leitungen().leitungen[&2].punkte.len(), 2);
    t.schreiben("Ortungsprotokoll", "Synthetisches Protokoll");
    t.schreiben("Stand der Quelle", "2026-12-28");
    assert_eq!(t.leitungen().leitungen[&2].punkte.len(), 2, "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    let l = &t.leitungen().leitungen[&2];
    nah(l.punkte[1].hoehe.as_ref().unwrap().z, 99.8);
    assert!(t.leitungen().ortungen.is_empty());
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert_eq!((t.leitungen().leitungen[&2].punkte.len(), t.leitungen().ortungen.len()), (2, 1));
    assert!(t.p.aussenleitungen.open);
}

#[test]
fn neue_leitung_im_lageplan() {
    let mut t = Tisch::neu(GROSS);
    t.klick("Neue Leitung …");
    // Der zweite Klick fängt den Schacht.
    for (x, y) in [(30., 4.), (37.8, 11.9)] {
        t.plan(x, y);
    }
    t.schreiben("Bestandsplan, Aufmaß oder Auskunft", "Synthetischer Entwurf");
    t.schreiben("Stand der Quelle", "Fassung 1");
    t.klick("Übernehmen");
    let l = &t.leitungen().leitungen[&4];
    assert_eq!(l.punkte[1].an, Some(Anschluss::Schacht(1)));
    assert_eq!(l.punkte[1].ort, pt(38., 12.));
    assert!(l.punkte.iter().all(|p| p.hoehe.is_none()), "Höhen bleiben leer");
    assert_eq!(t.p.aussenleitungen.wahl, Some(Teil::Leitung(4)));
}

#[test]
fn auswahl_und_ungesicherte_eingaben() {
    let mut t = Tisch::neu(GROSS);
    t.plan(5., 12.);
    assert_eq!(t.p.aussenleitungen.wahl, Some(KANAL));
    t.plan(20., 26.);
    assert_eq!(t.p.aussenleitungen.wahl, Some(GAS));
    t.plan(38., 12.);
    assert_eq!(t.p.aussenleitungen.wahl, Some(Teil::Schacht(1)));
    t.klick("Schacht …");
    t.schreiben("Name des Schachts, wahlweise", "Kontrollschacht");
    assert!(t.p.aussenleitungen.pending());
    t.taste(Key::Escape, Modifiers::NONE);
    t.finden("Eingaben verwerfen?");
    t.klick("Verwerfen");
    t.klick("Schließen");
    assert!(!t.p.aussenleitungen.open);
}

/// Eine tiefere Baugrube meldet sich ohne Klick bei den Leitungen.
#[test]
fn gelaendeaenderung_wird_gemeldet() {
    let mut t = Tisch::decken(GROSS);
    let mut b = t.p.book.clone();
    b.site = Site::leitungsbeispiel(98.).unwrap();
    let d = t.p.doc.clone();
    t.p.try_commit_all(d, b, false).unwrap();
    t.ruhe();
    let (text, warnung) = t.p.notice.as_ref().map(|n| (n.0.clone(), n.1)).expect("Meldung");
    assert!(warnung && text.starts_with("AL-01 · Baugrube Keller"), "{text}");
    assert!(text.ends_with("Siehe „Leitungen & Hausanschlüsse“."), "{text}");
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse);
        for text in ["Leitungen & Hausanschlüsse", "Schließen", "4 Ortungen nötig"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        for text in ["Neue Leitung …", "Ortung anfordern", "AS-01 · Revisionsschacht"] {
            t.finden(text);
        }
        t.klick("Schacht …");
        t.finden("Herkunft von Lage und neuen Höhen");
        // Die Übernahme bleibt beim Blättern sichtbar.
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.aussenleitungen.open);
    }
}
