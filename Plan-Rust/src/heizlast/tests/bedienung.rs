//! Fenster „Heizlast je Raum“ mit echten Eingabeereignissen im ganzen
//! Programm: Raum wählen, Quelle und Temperatur eintippen, vormerken,
//! übernehmen und zurücknehmen.
use super::*;
use crate::app::Plan;
use crate::einstieg::Action;
use eframe::egui::{
    vec2, Context, Event, FullOutput, Id, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2,
    RawInput, Rect, Shape, Vec2,
};

const SCHIRM: Vec2 = vec2(1440., 900.);
const STRG: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

struct Tisch {
    p: Box<Plan>,
    c: Context,
    zeit: f64,
}
impl Tisch {
    fn neu() -> Self {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.replace(zeichnung(3.), "HEI-01");
        p.run_entry_action(Action::Heizlast);
        assert!(p.heizlast.offen);
        let mut t = Self { p, c, zeit: 0. };
        t.ruhe();
        t
    }
    fn bild(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        self.zeit += 1. / 30.;
        self.c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCHIRM)),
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
        for _ in 0..8 {
            self.bild(vec![], Modifiers::NONE);
        }
    }
    fn fenster(&self) -> Rect {
        let r = self.c.memory(|m| m.area_rect(Id::new("heizlast")));
        r.expect("Fenster ist offen")
    }
    /// Lage eines vollständig sichtbaren Texts im Fenster.
    fn ort(&mut self, text: &str) -> Option<Rect> {
        let out = self.bild(vec![], Modifiers::NONE);
        let fenster = self.fenster();
        out.shapes.iter().rev().find_map(|s| {
            let Shape::Text(t) = &s.shape else {
                return None;
            };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == text
                && fenster.contains_rect(r)
                && s.clip_rect.expand(1.).contains_rect(r))
            .then_some(r)
        })
    }
    fn rad(&mut self, dy: f32) {
        let q = self.fenster().center();
        let rad = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., dy),
            modifiers: Modifiers::NONE,
        };
        self.bild(vec![Event::PointerMoved(q), rad], Modifiers::NONE);
        self.ruhe();
    }
    /// Sucht den Text und blättert dafür das Fenster durch.
    fn finden(&mut self, text: &str) -> Rect {
        if let Some(r) = self.ort(text) {
            return r;
        }
        for _ in 0..8 {
            self.rad(400.);
        }
        for _ in 0..40 {
            if let Some(r) = self.ort(text) {
                return r;
            }
            self.rad(-60.);
        }
        panic!("Nicht erreichbar: {text}")
    }
    fn maus(&mut self, q: Pos2) {
        self.bild(vec![Event::PointerMoved(q)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton {
                pos: q,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.ruhe();
    }
    fn klick(&mut self, text: &str) {
        let r = self.finden(text);
        self.maus(r.center());
    }
    /// Schreibt in das Feld rechts neben der Beschriftung.
    fn schreiben(&mut self, beschriftung: &str, text: &str) {
        let r = self.finden(beschriftung);
        self.maus(r.right_center() + vec2(30., 0.));
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.ruhe();
    }
    /// Schreibt in das leere Feld mit diesem Hinweistext.
    fn hinweis(&mut self, feld: &str, text: &str) {
        self.klick(feld);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.ruhe();
    }
    fn strg(&mut self, key: Key) {
        for pressed in [true, false] {
            let e = Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: STRG,
            };
            self.bild(vec![e], STRG);
        }
        self.ruhe();
    }
}

#[test]
fn raumtemperatur_mit_maus_und_tastatur() {
    let mut t = Tisch::neu();
    let zone = Raumhuelle::lesen(&t.p.doc, &t.p.book).zonen[0].clone();
    t.klick(&zone.name);
    assert_eq!(t.p.heizlast.raum.as_ref(), Some(&zone.key));

    // Ohne Quelle entsteht kein Auftrag, der Grund steht im Fenster.
    t.schreiben("Raumtemperatur", "20,5");
    assert_eq!(t.p.heizlast.felder.temperatur.text, "20,5");
    t.klick("Temperatur vormerken");
    assert!(!t.p.heizlast.pending());
    assert!(t.p.heizlast.felder.fehler.is_some());

    t.hinweis("etwa Projektvorgabe", "Beispielvorgabe");
    t.hinweis("Datum oder Index", "Index A");
    t.klick("Temperatur vormerken");
    assert!(t.p.heizlast.pending());
    assert!(t.p.book.heizung.is_empty(), "erst die Übernahme schreibt");

    t.klick("Übernehmen");
    assert!(!t.p.heizlast.pending());
    let k = t.p.book.heizung.raeume[&zone.key]
        .temperatur
        .clone()
        .unwrap();
    assert_eq!((k.wert, k.eingabe), (20.5, 1));
    assert_eq!(k.quelle, quelle());

    t.strg(Key::Z);
    assert!(
        t.p.book.heizung.is_empty(),
        "Strg+Z nimmt den Schritt zurück"
    );
}

#[test]
fn verwerfen_laesst_den_plan_unveraendert() {
    let mut t = Tisch::neu();
    let zone = Raumhuelle::lesen(&t.p.doc, &t.p.book).zonen[0].clone();
    t.p.heizlast_vormerken(vec![temperatur(&zone.key, 20.)])
        .unwrap();
    t.ruhe();
    t.klick("Verwerfen");
    assert!(!t.p.heizlast.pending());
    assert!(t.p.book.heizung.is_empty());
}

/// HEI-02: Heizkreis und Heizkörper mit Maus und Tastatur, ein Schritt zurück.
#[test]
fn heizkoerper_mit_maus_und_tastatur() {
    let mut t = Tisch::neu();
    let zone = Raumhuelle::lesen(&t.p.doc, &t.p.book).zonen[0].clone();
    t.klick(&zone.name);
    t.hinweis("etwa Projektvorgabe", "Beispielvorgabe");
    t.hinweis("Datum oder Index", "Index A");

    t.klick("Heizkreise");
    t.hinweis("Name", "Wohnen");
    t.schreiben("Vorlauf", "55");
    t.schreiben("Rücklauf", "45");
    t.klick("Heizkreis anlegen");
    assert!(t.p.heizlast.pending(), "{:?}", t.p.heizlast.felder.fehler);

    // Der einzige Heizkreis ist schon gewählt.
    t.klick("Heizkörper hinzufügen");
    t.schreiben("Normleistung", "1400");
    t.schreiben("Heizkörperexponent", "1,3");
    t.klick("Prüfung bei 75/65/20 °C");
    t.klick("Heizfläche vormerken");
    assert!(t.p.heizlast.felder.fehler.is_none(), "{:?}", t.p.heizlast.felder.fehler);
    assert!(t.p.book.heizung.is_empty(), "erst die Übernahme schreibt");

    t.klick("Übernehmen");
    let h = &t.p.book.heizung;
    let f = &h.raeume[&zone.key].heizflaechen[&1];
    assert_eq!((f.kreis, f.werte.len()), (Some(1), 5));
    assert_eq!(f.werte[&Groesse::Normleistung].wert, 1400.);
    assert_eq!((h.kreise[&1].vorlauf.wert, h.eingabe), (55., 1));

    t.strg(Key::Z);
    assert!(t.p.book.heizung.is_empty());
}
