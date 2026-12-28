//! Arbeitsbereich „Erschließung“ mit echten Eingabeereignissen im ganzen
//! Fenster. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::einstieg::Action;
use eframe::egui::{
    vec2, Event, FullOutput, Id, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
};

pub(crate) const GROSS: Vec2 = vec2(1440., 900.);
pub(crate) const STRG: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

pub(crate) struct Tisch {
    pub p: Box<Plan>,
    c: Context,
    groesse: Vec2,
    zeit: f64,
}
impl Tisch {
    /// Projekt im Fenster, ohne den Bereich zu öffnen.
    pub(crate) fn decken(groesse: Vec2, p: Box<Plan>) -> Self {
        let c = Context::default();
        // Der Programmstart richtet Schriften und Stil des Fensters ein.
        drop(Box::new(Plan::new(&c)));
        let mut t = Self { p, c, groesse, zeit: 0. };
        t.ruhe();
        t
    }
    fn neu(groesse: Vec2, p: Box<Plan>) -> Self {
        let mut t = Self::decken(groesse, p);
        t.p.run_entry_action(Action::Erschliessung);
        assert!(t.p.erschliessung.open);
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
    pub(crate) fn ruhe(&mut self) {
        for _ in 0..6 {
            self.bild(vec![], Modifiers::NONE);
        }
    }
    /// Mitte des zuletzt gezeichneten, vollständig sichtbaren Texts.
    pub fn ort(&mut self, text: &str) -> Option<Pos2> {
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
    pub(crate) fn finden(&mut self, text: &str) -> Pos2 {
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
    pub(crate) fn maus(&mut self, q: Pos2, button: PointerButton) {
        self.bild(vec![Event::PointerMoved(q)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton { pos: q, button, pressed, modifiers: Modifiers::NONE };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.ruhe();
    }
    pub(crate) fn klick(&mut self, text: &str) {
        let q = self.finden(text);
        self.maus(q, PointerButton::Primary);
    }
    /// Klick im Grundriss des Bereichs, in Metern.
    fn plan(&mut self, x: f32, y: f32) {
        let (o, scale) = self.p.erschliessung.blick.lage;
        self.maus(o + vec2(x, y) * scale, PointerButton::Primary);
    }
    pub(crate) fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let e = Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers };
            self.bild(vec![e], modifiers);
        }
        self.ruhe();
    }
    /// Klickt das leere Feld mit diesem Hinweistext an und schreibt hinein.
    pub(crate) fn schreiben(&mut self, feld: &str, text: &str) {
        self.klick(feld);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.ruhe();
    }
    fn bauteile(&self) -> &Erschliessung {
        &self.p.book.erschliessung
    }
}
/// Prüfhaus mit dem Keller als aktivem Geschoss.
fn im_keller(mut p: Box<Plan>) -> Box<Plan> {
    p.switch_floor(0);
    assert_eq!(p.book.index(), 0);
    p
}

#[test]
fn rampe_und_aufzug_mit_der_maus() {
    let mut t = Tisch::neu(GROSS, im_keller(leer()));
    let ug = befund::geschoss(&t.p.book, 0);
    t.finden(&format!("Ohne Verbindung: {ug}."));
    t.klick("Neue Rampe …");
    t.finden("Startwerte sind Vorschläge zum Weiterarbeiten, keine Normwerte.");
    t.schreiben("Name der Rampe, wahlweise", "Kellerrampe");
    for (x, y) in [(3., 2.), (21., 2.), (21., 5.), (3., 5.)] {
        t.plan(x, y);
    }
    t.finden("Steigung 10,00 %");
    t.finden("Lauflänge 30,00 m in 7 Läufen");
    assert!(t.bauteile().is_empty(), "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    // Dieselben Angaben wie im Auftrag des Agenten.
    let Auftrag::Rampe { angabe, .. } = probe::auftrag(&probe::rampe()) else { unreachable!() };
    assert_eq!(t.bauteile().rampen[&1].angabe, angabe);
    t.finden("Keine offenen Punkte");

    t.klick("Neuer Aufzug …");
    for (x, y) in [(9., 7.), (10.6, 8.8)] {
        t.plan(x, y);
    }
    t.klick("unten");
    t.klick("Übernehmen");
    let a = &t.bauteile().schaechte[&1].angabe;
    assert_eq!((a.von, a.bis, a.seitenname(a.aufzug.as_ref().unwrap().tuerseite)), (0, 3, "unten".into()));
    nah(crate::platte::flaeche(&a.kontur), 2.88);
    // Der vorgeschlagene Schachtkopf ist höher als das Geschoss, die Dicke der
    // Grubensohle hat keinen Vorschlag.
    t.finden("2 offene Punkte");
    t.finden("Alle Ebenen sind stufenlos erreichbar.");
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert!(t.bauteile().schaechte.is_empty() && t.bauteile().rampen.len() == 1);
    assert!(t.p.erschliessung.open);
}

#[test]
fn deckenaenderung_wird_gemeldet_und_nachgefuehrt() {
    let mut t = Tisch::decken(GROSS, voll());
    probe::lichte_hoehe(&mut t.p, 0, 2.4);
    t.ruhe();
    let (text, warnung) = t.p.notice.as_ref().map(|n| (n.0.clone(), n.1)).expect("Meldung");
    assert!(warnung && text.starts_with("RA-01 · Die Steigung beträgt jetzt 9,00 %"), "{text}");
    assert!(text.ends_with("Unter „Erschließung“ nachführen."), "{text}");

    t.p.run_entry_action(Action::Erschliessung);
    t.ruhe();
    t.finden("3 offene Punkte");
    t.finden("RA-01 · Kopfhöhe 1,86 m unter 2,10 m.");
    t.klick("Nachführen …");
    t.finden("Öffnungen und Steigung nachführen");
    t.klick("Nachführen");
    t.finden("Keine offenen Punkte");
    t.klick("Rückgängig");
    t.finden("3 offene Punkte");
}

#[test]
fn bauteil_waehlen_aendern_und_entfernen() {
    let mut t = Tisch::neu(GROSS, im_keller(voll()));
    t.plan(9.8, 7.9);
    assert_eq!(t.p.erschliessung.wahl, Some(Bauteil::Schacht(1)));
    t.plan(14.4, 7.3);
    assert_eq!(t.p.erschliessung.wahl, Some(Bauteil::Schacht(2)));
    t.plan(12., 2.);
    assert_eq!(t.p.erschliessung.wahl, Some(Bauteil::Rampe(1)));
    // Der erste Eintrag der Liste ist die Rampe.
    t.klick("Ändern …");
    t.finden("Rampe ändern");
    t.klick("Geländer");
    t.klick("Übernehmen");
    let g = t.bauteile().rampen[&1].angabe.gelaender;
    assert_eq!(g, Gelaender::Gelaender { hoehe: 0.9 });
    t.klick("Entfernen …");
    t.finden("RA-01 · Kellerrampe entfernen");
    t.klick("Entfernen");
    assert!(t.bauteile().rampen.is_empty() && t.bauteile().schaechte.len() == 2);
    assert!(!t.p.book.teilebenen.bereiche.values().any(|b| b.art == Art::Rampe));
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, im_keller(leer()));
    t.klick("Neue Rampe …");
    assert!(!t.p.erschliessung.pending());
    t.schreiben("Name der Rampe, wahlweise", "Kellerrampe");
    t.finden("Die Lauflinie im Grundriss anklicken, vom unteren zum oberen Ende.");
    // Ohne Lauflinie bleibt die Übernahme gesperrt.
    t.klick("Übernehmen");
    assert!(t.bauteile().is_empty());
    assert!(t.p.erschliessung.pending());
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(t.p.erschliessung.open);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.erschliessung.formular.is_some());
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    assert!(t.p.erschliessung.formular.is_none());
    t.klick("Schließen");
    assert!(!t.p.erschliessung.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse, im_keller(voll()));
        assert_eq!(t.p.active_zone(), "entwurf");
        // Kopf und Grundriss stehen ohne Blättern im Fenster.
        for text in ["Erschließung", "Schließen", "Keine offenen Punkte"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        for text in ["Neue Rampe …", "Neuer Aufzug …", "Neuer Schacht …", "SC-02 · Lüftung"] {
            t.finden(text);
        }
        t.klick("Neuer Aufzug …");
        for text in ["Kabinenbreite in m", "Freie Fläche vor der Tür in m", "Schachtkopf in m", "Grubensohle in m", "Grubenwände in m"] {
            t.finden(text);
        }
        // Die Übernahme bleibt beim Blättern sichtbar.
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.erschliessung.open);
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
    // Freie Fläche im Raum.
    let q = ort(&t.p, 18.5, 8.5);
    t.maus(q, PointerButton::Secondary);
    let r = eintrag(&t, "Schacht oder Aufzug hier …");
    t.maus(r.center(), PointerButton::Primary);
    assert!(t.p.erschliessung.open);
    let ecke = t.p.erschliessung.formular.as_ref().unwrap().punkte()[0];
    assert!(ecke.dist(pt(18.5, 8.5)) < 0.08, "{ecke:?}");
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    t.klick("Schließen");
    // Auf dem Aufzug.
    let q = ort(&t.p, 9.8, 7.9);
    t.maus(q, PointerButton::Secondary);
    let r = eintrag(&t, "SC-01 ändern …");
    t.maus(r.center(), PointerButton::Primary);
    assert_eq!(t.p.erschliessung.wahl, Some(Bauteil::Schacht(1)));
    assert!(t.p.erschliessung.formular.is_some());
}
