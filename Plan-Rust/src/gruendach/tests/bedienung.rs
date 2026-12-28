//! Arbeitsbereich „Gründach“ mit echten Eingabeereignissen im ganzen Fenster.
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
    fn neu(groesse: Vec2, g: Option<Gruendach>) -> Self {
        // Das Fenster braucht die Schriften, die der Plan darin anlegt.
        let c = Context::default();
        let mut t = Self { p: plan_in(&c, g), c, groesse, zeit: 0. };
        t.ruhe();
        t.p.run_entry_action(Action::Gruendach);
        assert!(t.p.gruendach.open);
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
    /// Klick im Grundriss des Bereichs, in Metern.
    fn plan(&mut self, x: f32, y: f32) {
        let (o, scale) = self.p.gruendach.blick.lage;
        self.maus(o + vec2(x, y) * scale, PointerButton::Primary);
    }
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.bild(vec![e], modifiers);
        }
        self.ruhe();
    }
    /// Klickt das Feld rechts neben dieser Beschriftung an und schreibt.
    fn neben(&mut self, name: &str, text: &str) {
        let q = self.finden(name);
        // Eingabefelder stehen am rechten Rand der Spalte, dahinter die Einheit.
        let out = self.bild(vec![], Modifiers::NONE);
        let feld = out.shapes.iter().rev().find_map(|s| {
            let Shape::Text(t) = &s.shape else { return None };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == "mm" && (r.center().y - q.y).abs() < 9. && r.left() > q.x).then_some(r.left_center() - vec2(30., 0.))
        });
        self.maus(feld.expect("Eingabefeld"), PointerButton::Primary);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.ruhe();
    }
    fn gruen(&self) -> Option<&Gruendach> {
        super::super::finden(&self.p.book, "dach-l")
    }
}

#[test]
fn begruenung_anlegen_mit_vorschau_und_ruecknahme() {
    let mut t = Tisch::neu(GROSS, None);
    let start = t.p.book.clone();
    t.klick("Begrünung anlegen …");
    t.finden("Substrat in mm eingeben.");
    t.klick("Übernehmen");
    assert!(t.gruen().is_none(), "Ohne Substrat ist die Übernahme gesperrt");
    t.neben("Substrat", "100");
    t.finden("Begrünte Fläche: 78,25 m²");
    assert!(t.p.book == start, "Die Vorschau ändert das Projekt nicht");
    assert!(t.p.gruendach.pending());
    t.klick("Übernehmen");
    let g = t.gruen().expect("Begrünung");
    assert_eq!((g.felder.len(), g.felder[0].schichten.substrat), (1, 100.));
    // Als Nächstes fehlen die Streifen.
    t.finden("Streifen eintragen …");
    t.klick("Rückgängig");
    assert!(t.gruen().is_none());
    // Ein zweites Strg+Z greift nicht auf Schritte außerhalb zu.
    let stand = t.p.book.clone();
    t.taste(Key::Z, STRG);
    assert!(t.p.book == stand);
}

#[test]
fn auswahl_umriss_und_durchdringung_im_grundriss() {
    let mut t = Tisch::neu(GROSS, Some(begruenung()));
    t.plan(8., 4.);
    assert_eq!(t.p.gruendach.auswahl.as_deref(), Some("gruen"));
    t.plan(0.4, 4.);
    assert_eq!(t.p.gruendach.auswahl, None, "Kiesstreifen");
    // Weitere Fläche mit vier Klicks.
    t.klick("Weitere Fläche …");
    for (x, y) in [(7., 4.5), (9., 4.5), (9., 6.5), (7., 6.5)] {
        t.plan(x, y);
    }
    t.neben("Substrat", "200");
    t.klick("Übernehmen");
    let g = t.gruen().unwrap();
    assert_eq!((g.felder.len(), g.felder[1].umriss.len()), (2, 4));
    assert!(g.felder[1].umriss[0].dist(pt(7., 4.5)) < 0.03);
    t.taste(Key::Z, STRG);
    assert_eq!(t.gruen().unwrap().felder.len(), 1);
    // Lichtkuppel verschieben.
    let i = t.gruen().unwrap().durchdringungen[0].clone();
    t.p.gruendach.formular = Some(super::super::fenster::Formular::durchdringung(Some(&i)));
    t.ruhe();
    t.plan(8., 6.);
    t.klick("Übernehmen");
    assert!(t.gruen().unwrap().durchdringungen[0].ort.dist(pt(8., 6.)) < 0.03);
}

/// Streifen, Kies und Randprofil über das Formular.
#[test]
fn kies_und_randprofil_im_formular() {
    let mut g = begruenung();
    g.kies = 0.;
    let mut t = Tisch::neu(GROSS, Some(g));
    let mut ohne = daecher(&t.p.book)[0].clone();
    ohne.attika = None;
    t.p.dach_setzen(Aenderung::Attika { dach: ohne.id.clone(), attika: None }).unwrap();
    t.ruhe();
    t.klick("Angaben ändern …");
    t.neben("Kiesschüttung im Streifen", "70");
    t.neben("Höhe", "80");
    t.finden("Breite des Randprofils in mm eingeben.");
    t.neben("Breite", "2,5");
    t.klick("Übernehmen");
    let g = t.gruen().unwrap();
    assert_eq!((g.kies, g.rand), (70., Some(Randprofil { hoehe: 80., breite: 2.5 })));
    assert_eq!(g.angaben, werte(&DACHWERTE), "Die Angaben mit Quelle bleiben");
    t.finden("Randprofil");
    t.klick("Rückgängig");
    assert_eq!(t.gruen().unwrap().rand, None);
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, None);
    t.klick("Begrünung anlegen …");
    assert!(!t.p.gruendach.pending());
    t.neben("Substrat", "1.200");
    t.finden("Substrat in mm mit Komma und ohne Tausenderpunkt eingeben.");
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(t.p.gruendach.open);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.gruendach.formular.is_some());
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    assert!(t.p.gruendach.formular.is_none() && t.gruen().is_none());
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(!t.p.gruendach.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse, Some(begruenung()));
        assert_eq!(t.p.active_zone(), "entwurf");
        for text in ["Gründach", "Schließen", "Begrünt 54,97 m² von 78,25 m²", "Eigenlast wassergesättigt 108,03 kN", "Keine Angabe offen", "Entwurf ohne Nachweis"] {
            assert!(t.ort(text).is_some(), "Fehlt bei {groesse:?}: {text}");
        }
        for text in ["Weitere Fläche …", "Angaben ändern …", "Durchdringung setzen …", "Dachentwässerung öffnen", "Begrünung entfernen …"] {
            t.finden(text);
        }
        // Ohne offene Angabe steht nirgends „offen“, auch nicht bei der
        // Rückhaltung einer extensiven Fläche.
        for _ in 0..12 {
            t.rad(400.);
        }
        for _ in 0..30 {
            assert!(t.ort("offen").is_none(), "{groesse:?}");
            t.rad(-60.);
        }
        t.klick("Angaben ändern …");
        for text in ["Abbrechen", "Übernehmen"] {
            assert!(t.ort(text).is_some(), "Fehlt bei {groesse:?}: {text}");
        }
        t.finden("Abflussbeiwert Kiesstreifen");
        t.klick("Abbrechen");
        t.klick("Begrünung entfernen …");
        t.klick("Entfernen");
        assert!(t.gruen().is_none(), "{groesse:?}");
    }
}

#[test]
fn ohne_dach_fuehrt_der_bereich_zum_dachwerkzeug() {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.replace(crate::beispiel::haus(), "BIM-23");
    p.run_entry_action(Action::Gruendach);
    let mut t = Tisch { p, c, groesse: GROSS, zeit: 0. };
    t.ruhe();
    t.klick("Dach zeichnen");
    assert!(!t.p.gruendach.open);
    assert!(t.p.dach_aktiv());
}

#[test]
fn rechtsklick_am_dach_oeffnet_den_bereich() {
    // Freistehendes Flachdach neben dem Haus.
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.replace(crate::beispiel::haus(), "BIM-23");
    let mut d = l_dach();
    d.level = p.book.identity.part("storey", 0);
    d.umriss = vec![pt(14., 0.), pt(18., 0.), pt(18., 5.), pt(14., 5.)];
    d.teile[0].ring = d.umriss.clone();
    d.teile[0].kanten.truncate(4);
    d.ablaeufe.clear();
    d.attika = None;
    d.ueberstand = 0.5;
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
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
    let r: Rect = t.c.data(|d| d.get_temp(Id::new(("Kontext", "Begrünung …")))).expect("Menüpunkt fehlt");
    t.maus(r.center(), PointerButton::Primary);
    assert!(t.p.gruendach.open);
    assert_eq!(t.p.gruendach.dach, "dach-l");
    t.finden("Begrünung anlegen …");
}
