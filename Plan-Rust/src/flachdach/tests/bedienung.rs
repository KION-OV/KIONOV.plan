//! Arbeitsbereich „Flachdachgefälle“ mit echten Eingabeereignissen im ganzen
//! Fenster.
use super::*;
use crate::einstieg::Action;
use eframe::egui::{
    vec2, Event, FullOutput, Id, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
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
    fn neu(groesse: Vec2, g: Option<Flachdach>) -> Self {
        // Das Fenster braucht die Schriften, die der Plan darin anlegt.
        let c = Context::default();
        let mut p = plan_in(&c, l_haus());
        if let Some(g) = g {
            setzen(&mut p, g);
        }
        let mut t = Self { p, c, groesse, zeit: 0. };
        t.ruhe();
        t.p.run_entry_action(Action::Flachdach);
        assert!(t.p.flachdach.open);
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
            let Shape::Text(t) = &s.shape else { return None };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == text && schirm.contains_rect(r) && s.clip_rect.expand(1.).contains_rect(r)).then_some(r.center())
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
        for _ in 0..80 {
            if let Some(q) = self.ort(text) {
                return q;
            }
            self.rad(-60.);
        }
        panic!("Nicht erreichbar bei {:?}: {text}", self.groesse)
    }
    fn maus(&mut self, q: Pos2, button: PointerButton) {
        self.bild(vec![Event::PointerMoved(q)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton { pos: q, button, pressed, modifiers: Modifiers::NONE };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.ruhe();
    }
    fn klick(&mut self, text: &str) {
        let q = self.finden(text);
        self.maus(q, PointerButton::Primary);
    }
    /// Klick im Gefälleplan, in Metern.
    fn plan(&mut self, x: f32, y: f32) {
        let (o, scale) = self.p.flachdach.blick.lage;
        self.maus(o + vec2(x, y) * scale, PointerButton::Primary);
    }
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.bild(vec![e], modifiers);
        }
        self.ruhe();
    }
    /// Klickt das Feld neben dieser Beschriftung an und schreibt. Die Einheit
    /// steht rechts vom Feld.
    fn neben(&mut self, name: &str, einheit: &str, text: &str) {
        let q = self.finden(name);
        let out = self.bild(vec![], Modifiers::NONE);
        let feld = out.shapes.iter().rev().find_map(|s| {
            let Shape::Text(t) = &s.shape else { return None };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == einheit && (r.center().y - q.y).abs() < 9. && r.left() > q.x).then_some(r.center() - vec2(60., 0.))
        });
        self.maus(feld.unwrap_or_else(|| panic!("Eingabefeld {name}")), PointerButton::Primary);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.ruhe();
    }
    fn angabe(&self) -> Option<&Flachdach> {
        super::super::finden(&self.p.book, "dach-f")
    }
}

#[test]
fn gefaelle_und_notweg_anlegen_mit_vorschau_und_ruecknahme() {
    let mut t = Tisch::neu(GROSS, None);
    let start = t.p.book.clone();
    t.klick("Gefälle anlegen …");
    t.finden("Gefälle in % eingeben.");
    t.klick("Übernehmen");
    assert!(t.angabe().is_none(), "Ohne Gefälle ist die Übernahme gesperrt");
    t.neben("Gefälle zum Ablauf", "%", "2");
    t.neben("Mindestdicke am Ablauf", "mm", "80");
    // 78,25 m², die Vorschau rechnet schon mit.
    let k = keil::rechnen(&daecher(&t.p.book)[0], &angabe(2., 80., vec![])).unwrap();
    t.finden(&format!("Größte Dicke: {} mm", zahl(k.groesste * 1000., 0)));
    assert!(t.p.book == start, "Die Vorschau ändert das Projekt nicht");
    assert!(t.p.flachdach.pending());
    t.klick("Übernehmen");
    assert_eq!(t.angabe(), Some(&Flachdach::neu("dach-f", 2., 80.)));

    // Der hervorgehobene nächste Schritt führt zum Notweg.
    t.klick("Notweg setzen …");
    t.finden("Klick nahe der Attika setzt den Notüberlauf.");
    // Ein Klick neben der Kante rückt an die Attika.
    t.plan(0.6, 4.);
    for (name, wert) in [("Lichte Breite", "400"), ("Lichte Höhe", "100"), ("Höhe über Abdichtung", "30")] {
        t.neben(name, "mm", wert);
    }
    t.klick("Übernehmen");
    let w = t.angabe().unwrap().notwege[0].clone();
    assert_eq!((w.name.as_str(), w.breite, w.hoehe, w.ueber), ("Notüberlauf 1", 400., 100., 30.));
    assert!(w.ort.dist(pt(0.25, 4.)) < 0.03, "{:?}", w.ort);
    // Klick auf den Notweg im Plan wählt ihn.
    t.plan(0.25, 4.);
    assert_eq!(t.p.flachdach.auswahl, Some(w.id));
    t.klick("Rückgängig");
    assert!(t.angabe().unwrap().notwege.is_empty());
    // Ein zweites Strg+Z greift nicht auf Schritte außerhalb zu.
    let stand = t.p.book.clone();
    t.taste(Key::Z, STRG);
    assert!(t.p.book == stand);
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, None);
    t.klick("Gefälle anlegen …");
    assert!(!t.p.flachdach.pending());
    t.neben("Gefälle zum Ablauf", "%", "2.5");
    t.finden("Gefälle in % mit Komma und ohne Tausenderpunkt eingeben.");
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(t.p.flachdach.open);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.flachdach.formular.is_some());
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    assert!(t.p.flachdach.formular.is_none() && t.angabe().is_none());
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(!t.p.flachdach.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    let g = angabe(2., 80., vec![weg("west", Wegart::Ueberlauf, (0.25, 4.), 30.), weg("ost", Wegart::Ueberlauf, (11.75, 4.), 30.)]);
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse, Some(g.clone()));
        assert_eq!(t.p.active_zone(), "entwurf");
        for text in ["Flachdachgefälle", "Schließen", "Keine Angabe offen", "Entwurf ohne Nachweis"] {
            assert!(t.ort(text).is_some(), "Fehlt bei {groesse:?}: {text}");
        }
        for text in [
            "Gefälle und Angaben ändern …",
            "Am höchsten Randpunkt über Belag",
            "Weiterer Notweg …",
            "Anstau bei verschlossenen Abläufen",
            "Dachentwässerung öffnen",
            "Gefälledämmung entfernen …",
        ] {
            t.finden(text);
        }
        // Beide Notwege sind im Plan vollständig beschriftet.
        if groesse == GROSS {
            for text in ["Notweg west · +30 mm", "Notweg ost · +30 mm"] {
                assert!(t.ort(text).is_some(), "Fehlt: {text}");
            }
        }
        t.klick("Gefälle und Angaben ändern …");
        for text in ["Abbrechen", "Übernehmen"] {
            assert!(t.ort(text).is_some(), "Fehlt bei {groesse:?}: {text}");
        }
        t.finden("Regenspende für den Notweg");
        t.klick("Abbrechen");
        t.klick("Gefälledämmung entfernen …");
        t.klick("Entfernen");
        assert!(t.angabe().is_none(), "{groesse:?}");
    }
}

#[test]
fn ohne_dach_fuehrt_der_bereich_zum_dachwerkzeug() {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.replace(crate::beispiel::haus(), "BIM-25");
    p.run_entry_action(Action::Flachdach);
    let mut t = Tisch { p, c, groesse: GROSS, zeit: 0. };
    t.ruhe();
    t.klick("Dach zeichnen");
    assert!(!t.p.flachdach.open);
    assert!(t.p.dach_aktiv());
}

#[test]
fn rechtsklick_am_dach_oeffnet_den_bereich() {
    // Freistehendes Flachdach neben dem Haus.
    let c = Context::default();
    let mut d = dach_ueber(&[(14., 0.), (18., 0.), (18., 5.), (14., 5.)], &[(16., 3.)], false);
    d.ueberstand = 0.5;
    let p = plan_in(&c, d);
    let mut t = Tisch { p, c, groesse: GROSS, zeit: 0. };
    t.ruhe();
    t.taste(Key::V, Modifiers::NONE);
    t.p.fit = true;
    t.ruhe();
    t.p.scale *= 0.5;
    t.p.center = pt(9., 3.);
    t.ruhe();
    let p = &t.p;
    let q = p.area.center() + vec2((16. - p.center.x) as f32, (-0.3 - p.center.y) as f32) * p.scale;
    t.maus(q, PointerButton::Secondary);
    let r: Rect = t.c.data(|d| d.get_temp(Id::new(("Kontext", "Gefälle und Notentwässerung …")))).expect("Menüpunkt fehlt");
    t.maus(r.center(), PointerButton::Primary);
    assert!(t.p.flachdach.open);
    assert_eq!(t.p.flachdach.dach, "dach-f");
    t.finden("Gefälle anlegen …");
}
