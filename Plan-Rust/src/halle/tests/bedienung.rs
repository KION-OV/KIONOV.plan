//! Arbeitsbereich „Hallen und Tiefgaragen“ mit echten Eingabeereignissen im
//! ganzen Fenster. Alle Werte sind frei gewählte Prüfwerte.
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
    /// Projekt im Fenster, ohne den Bereich zu öffnen.
    fn decken(groesse: Vec2, p: Box<Plan>) -> Self {
        let c = Context::default();
        // Der Programmstart richtet Schriften und Stil des Fensters ein.
        drop(Box::new(Plan::new(&c)));
        let mut t = Self { p, c, groesse, zeit: 0. };
        t.ruhe();
        t
    }
    fn neu(groesse: Vec2, p: Box<Plan>) -> Self {
        let mut t = Self::decken(groesse, p);
        t.p.run_entry_action(Action::Hallenbau);
        assert!(t.p.halle.open);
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
    /// Dreht das Mausrad über der Spalte, im schmalen Fenster über dem
    /// unteren Teil.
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
    /// Klick im Grundriss des Bereichs, in Metern.
    fn plan(&mut self, x: f32, y: f32) {
        let (o, scale) = self.p.halle.blick.lage;
        self.maus(o + vec2(x, y) * scale, PointerButton::Primary);
    }
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.bild(vec![e], modifiers);
        }
        self.ruhe();
    }
    /// Schreibt in das Feld unter dieser Beschriftung und ersetzt den Inhalt.
    fn schreiben(&mut self, name: &str, text: &str) {
        let q = self.finden(name);
        // Das Feld steht direkt unter seiner Beschriftung.
        self.maus(q + vec2(0., 22.), PointerButton::Primary);
        self.taste(Key::A, STRG);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.ruhe();
    }
    fn bauteile(&self) -> &Hallenbau {
        &self.p.book.hallenbau
    }
}
/// Projekt mit dem Untergeschoss als aktivem Geschoss.
fn im_keller(mut p: Box<Plan>) -> Box<Plan> {
    p.switch_floor(0);
    assert_eq!(p.book.index(), 0);
    p
}

#[test]
fn halle_anlegen_und_rahmenabstand_aendern() {
    let mut t = Tisch::neu(GROSS, leer());
    t.klick("Neue Halle …");
    t.finden("Startwerte sind Vorschläge zum Weiterarbeiten, keine Normwerte.");
    assert!(t.bauteile().is_empty(), "Die Vorschau ändert das Projekt nicht");
    t.plan(0., 0.);
    t.klick("Übernehmen");
    let a = t.bauteile().hallen[&1].angabe.clone();
    assert_eq!((a.achsen.lagen().len(), a.laenge(), a.breite), (6, 30., 15.));
    assert_eq!((t.p.book.tragwerk.stuetzen.len(), t.p.book.tragwerk.traeger.len()), (16, 6));
    t.finden("Keine offenen Punkte");
    t.finden("Aufteilung 6 Rahmen im Abstand von 6,00 m");

    t.klick("Ändern …");
    t.schreiben("Rahmenabstand in m", "5");
    t.klick("Übernehmen");
    nah(t.bauteile().hallen[&1].angabe.laenge(), 25.);
    t.finden("Aufteilung 6 Rahmen im Abstand von 5,00 m");
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert!(t.p.halle.open);
    assert!(t.bauteile().hallen[&1].angabe == a);
}

#[test]
fn tiefgarage_mit_der_maus() {
    let mut t = Tisch::neu(GROSS, im_keller(haus()));
    t.klick("Neue Tiefgarage …");
    t.plan(5., 2.);
    t.klick("Fahrgasse hinzufügen");
    // Nach dem Anfang der Fahrgasse setzt der nächste Klick ihr Ende.
    t.plan(1., 10.);
    t.plan(24., 10.);
    t.klick("Übernehmen");
    let a = &t.bauteile().garagen[&1].angabe;
    assert_eq!((a.reihen.len(), a.plaetze().len(), a.gassen.len()), (1, 5, 1));
    assert!(a.reihen[0].anfang.dist(Pt::new(5., 2.)) < 0.05, "{a:?}");
    assert!(a.gassen[0].bis.dist(Pt::new(24., 10.)) < 0.05, "{a:?}");
    t.finden("Keine offenen Punkte");
    t.finden("Lichte Höhe 2,60 m unter der Decke");
}

/// Eine Stütze aus dem Tragwerk engt einen Stellplatz ein. Die Meldung kommt
/// ohne Klick.
#[test]
fn engstelle_wird_gemeldet_und_entfernt() {
    let mut p = haus();
    tu(&mut p, &probe::garage(false));
    let mut t = Tisch::decken(GROSS, im_keller(p));
    let mut book = t.p.book.clone();
    let mut s = book.tragwerk.stuetzen[&1].clone();
    (s.id, s.typ, s.fuss) = (book.tragwerk.naechste_stuetze(), "Eigen".into(), Pt::new(5.15, 2.5));
    book.tragwerk.stuetzen.insert(s.id, s);
    t.p.try_commit_all(t.p.doc.clone(), book, false).unwrap();
    t.ruhe();
    let (text, warnung) = t.p.notice.as_ref().map(|n| (n.0.clone(), n.1)).expect("Meldung");
    assert!(warnung && text.starts_with("TG-01 · Stellplatz 3 wird durch S-03 zu schmal, es bleiben 2,20 m."), "{text}");
    t.p.run_entry_action(Action::Hallenbau);
    t.ruhe();
    t.finden("1 offener Punkt");
    t.klick("Entfernen …");
    t.finden("TG-01 · Untergeschoss mit Stützen und Bindern entfernen");
    t.klick("Entfernen");
    assert!(t.bauteile().is_empty());
    assert_eq!(t.p.book.tragwerk.stuetzen.len(), 1);
    t.klick("Rückgängig");
    assert_eq!(t.bauteile().garagen.len(), 1);
}

#[test]
fn eingriff_im_tragwerk_nachfuehren() {
    let mut p = voll();
    let mut book = p.book.clone();
    let id = book.hallenbau.hallen[&1].teile["S1-1"];
    book.tragwerk.stuetzen.get_mut(&id).unwrap().fuss.x += 0.3;
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    let mut t = Tisch::neu(GROSS, p);
    t.finden("1 offener Punkt");
    t.klick("Nachführen …");
    t.finden("Stützen und Binder nachführen");
    t.klick("Nachführen");
    t.finden("Keine offenen Punkte");
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, leer());
    t.klick("Neue Halle …");
    assert!(!t.p.halle.pending());
    // Ohne Achspunkt bleibt die Übernahme gesperrt.
    t.klick("Übernehmen");
    assert!(t.bauteile().is_empty());
    t.schreiben("Name", "Lager");
    assert!(t.p.halle.pending());
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(t.p.halle.open);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.halle.formular.is_some());
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    assert!(t.p.halle.formular.is_none());
    t.klick("Schließen");
    assert!(!t.p.halle.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse, im_keller(voll()));
        assert_eq!(t.p.active_zone(), "entwurf");
        // Kopf und Grundriss stehen ohne Blättern im Fenster.
        for text in ["Hallen und Tiefgaragen", "Schließen", "Keine offenen Punkte"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        for text in ["Neue Halle …", "Neue Tiefgarage …", "TG-01 · Untergeschoss"] {
            t.finden(text);
        }
        t.klick("Neue Halle …");
        for text in ["Rahmenabstand in m", "Dämmkern", "Überdeckung am Stoß in m", "Öffnung hinzufügen"] {
            t.finden(text);
        }
        // Die Übernahme bleibt beim Blättern sichtbar.
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.halle.open);
    }
}

#[test]
fn rechtsklick_im_grundriss() {
    let mut t = Tisch::decken(GROSS, im_keller(voll()));
    t.p.perspective = false;
    t.taste(Key::V, Modifiers::NONE);
    t.p.fit = true;
    t.ruhe();
    let ort = |p: &Plan, x: f64, y: f64| {
        p.area.center() + vec2((x - p.center.x) as f32, (y - p.center.y) as f32) * p.scale
    };
    let eintrag = |t: &Tisch, text: &'static str| -> Rect {
        t.c.data(|d| d.get_temp(Id::new(("Kontext", text)))).unwrap_or_else(|| panic!("{text} fehlt"))
    };
    // Auf einem Stellplatz der Garage.
    let q = ort(&t.p, 3.75, 13.);
    t.maus(q, PointerButton::Secondary);
    let r = eintrag(&t, "TG-01 ändern …");
    t.maus(r.center(), PointerButton::Primary);
    assert_eq!(t.p.halle.wahl, Some(Bauteil::Garage(1)));
    assert!(t.p.halle.formular.is_some());
}
