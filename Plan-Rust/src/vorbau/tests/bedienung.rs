//! BIM-38 · Arbeitsbereich „Vordächer und Wintergärten“ mit echten
//! Eingabeereignissen im ganzen Fenster. Alle Werte sind frei gewählte
//! Prüfwerte.
use super::super::fenster::Auswahl;
use super::*;
use crate::einstieg::Action;
use eframe::egui::{
    vec2, Context, Event, FullOutput, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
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
    fn neu(groesse: Vec2, p: Box<Plan>) -> Self {
        let c = Context::default();
        // Der Programmstart richtet Schriften und Stil des Fensters ein.
        drop(Box::new(Plan::new(&c)));
        let mut t = Self { p, c, groesse, zeit: 0. };
        t.ruhe();
        t.p.run_entry_action(Action::Vorbauten);
        assert!(t.p.vorbau.open);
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
    /// Mitte des zuletzt gezeichneten, vollständig sichtbaren Texts.
    fn ort(&mut self, text: &str) -> Option<Pos2> {
        let schirm = Rect::from_min_size(Pos2::ZERO, self.groesse);
        let out = self.bild(vec![], Modifiers::NONE);
        out.shapes.iter().rev().find_map(|s| {
            let Shape::Text(t) = &s.shape else {
                return None;
            };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == text && schirm.contains_rect(r) && s.clip_rect.expand(1.).contains_rect(r))
                .then_some(r.center())
        })
    }
    /// Dreht das Mausrad über der Spalte.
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
        for _ in 0..80 {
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
    /// Klick im Grundriss des Bereichs, in Metern.
    fn plan(&mut self, x: f32, y: f32) {
        let (o, scale) = self.p.vorbau.blick.lage;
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
}

#[test]
fn vom_klick_neben_die_wand_zum_vordach() {
    let mut t = Tisch::neu(GROSS, haus());
    // Außen vor der Nordwand.
    t.plan(5., -0.2);
    let Auswahl::Wand(s) = t.p.vorbau.auswahl.clone() else { panic!("Wand gewählt") };
    let nord = wand(&t.p, NORD).unwrap();
    assert_eq!((s.wand, s.seite), (nord, aussen(&t.p, nord)));
    t.klick("Vordach ansetzen …");
    t.klick("Blech");
    t.schreiben("Breite in m", "2,4");
    t.finden("Ausladung eingeben.");
    t.klick("Übernehmen");
    assert!(t.p.book.vorbauten.is_empty(), "Unvollständige Angaben bleiben gesperrt");
    t.schreiben("Ausladung in m", "1,2");
    t.schreiben("Anschluss in m", "2,4");
    t.schreiben("Gefälle in Grad", "5");
    t.schreiben("Dicke in mm", "80");
    t.klick("Auskragend");
    assert!(t.ort("Vorschau: Vordach 1 angesetzt").is_some(), "Ohne Blättern sichtbar");
    assert!(t.p.book.vorbauten.is_empty(), "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    let [v] = &t.p.book.vorbauten.vordaecher[..] else { panic!("Genau ein Vordach") };
    assert_eq!((v.breite, v.ausladung, v.dicke), (2.4, 1.2, 0.08));
    t.finden("Alles passt zum Plan");
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert!(t.p.book.vorbauten.is_empty() && t.p.vorbau.open);
}

#[test]
fn wintergarten_auf_beheizt_stellen() {
    let mut t = Tisch::neu(GROSS, abnahme());
    t.p.vorbau.auswahl = Auswahl::Nichts;
    t.klick("Schließen");
    t.p.vorbau_bearbeiten("garten-1");
    t.ruhe();
    assert!(!t.p.vorbau.pending());
    t.klick("Beheizt");
    assert!(t.p.vorbau.pending());
    t.finden("Vorschau: Wintergarten Süd geändert");
    t.klick("Übernehmen");
    assert_eq!(t.p.book.vorbauten.wintergaerten[0].beheizt, Some(true));
    garten_im_ausgang(&t.p);
    t.klick("Rückgängig");
    assert_eq!(t.p.book.vorbauten.wintergaerten[0].beheizt, Some(false));
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, haus());
    t.plan(5., 8.2);
    t.klick("Wintergarten anbauen …");
    t.schreiben("Breite in m", "4");
    t.taste(Key::Escape, Modifiers::NONE);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.vorbau.formular.is_some());
    t.klick("Abbrechen");
    assert!(t.p.vorbau.formular.is_none());
    t.klick("Schließen");
    assert!(!t.p.vorbau.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse, abnahme());
        assert_eq!(t.p.active_zone(), "entwurf");
        // Kopf und Grundriss stehen ohne Blättern im Fenster.
        for text in ["Vordächer und Wintergärten", "Schließen", "Alles passt zum Plan"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        t.plan(1.5, 8.2);
        t.klick("Wintergarten anbauen …");
        for text in ["Traufe in m", "Bodenplatte in mm", "Eigenlast ist belegt"] {
            t.finden(text);
        }
        // Grund und Übernahme bleiben beim Blättern sichtbar.
        assert!(t.ort("Übernehmen").is_some(), "Übernehmen bei {groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.vorbau.open);
    }
}

#[test]
fn ohne_wand_fuehrt_der_bereich_zum_wandwerkzeug() {
    let mut t = Tisch::neu(GROSS, leer("Leer"));
    t.klick("Wand zeichnen");
    assert!(!t.p.vorbau.open);
}
