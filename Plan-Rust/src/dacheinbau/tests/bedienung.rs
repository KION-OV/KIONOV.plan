//! BIM-24 · Arbeitsbereich „Dachfenster und Einbauten“ mit echten
//! Eingabeereignissen im ganzen Fenster. Alle Werte sind frei gewählte
//! Prüfwerte.
use super::super::fenster::Auswahl;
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
        t.p.run_entry_action(Action::Dacheinbauten);
        assert!(t.p.dacheinbau.open);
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
    /// Klick in der Aufsicht des Bereichs, in Metern.
    fn plan(&mut self, x: f32, y: f32) {
        let (o, scale) = self.p.dacheinbau.blick.lage;
        self.maus(o + vec2(x, y) * scale, PointerButton::Primary);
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
    fn liste(&self) -> &[Einbau] {
        &self.p.book.dacheinbauten.liste
    }
}
fn mit_fenster() -> Box<Plan> {
    let mut p = mit_dach(satteldach());
    im_satteldach(&mut p);
    p
}
/// Ein Klick trifft auf wenige Zentimeter genau.
#[track_caller]
fn nahe(ist: Pt, soll: Pt) {
    assert!(ist.dist(soll) < 0.03, "{ist:?} statt {soll:?}");
}

#[test]
fn vom_klick_auf_das_dach_zum_dachfenster() {
    let mut t = Tisch::neu(GROSS, mit_dach(satteldach()));
    t.plan(5., 6.);
    let Auswahl::Ort(dach, ort) = t.p.dacheinbau.auswahl.clone() else { panic!("Stelle gewählt") };
    assert_eq!(dach, "sattel");
    nahe(ort, pt(5., 6.));
    t.finden("Satteldach · Neigung 36,9°");
    // Am geneigten Dach gibt es weder Lichtkuppel noch Dachausstieg.
    assert!(t.ort("Lichtkuppel einsetzen …").is_none());
    t.klick("Dachfenster einsetzen …");
    t.schreiben("Breite in mm", "780");
    t.finden("Länge eingeben.");
    t.klick("Übernehmen");
    assert!(t.liste().is_empty(), "Unvollständige Angaben bleiben gesperrt");
    t.schreiben("Länge in mm", "1400");
    t.schreiben("Höhe in mm", "100");
    assert!(t.ort("Vorschau: Dachfenster 1 eingesetzt").is_some(), "Ohne Blättern sichtbar");
    assert!(t.liste().is_empty(), "Die Vorschau ändert das Projekt nicht");
    // Ein Klick in der Aufsicht versetzt den Einbau, der Grund steht sofort da.
    t.plan(5., 4.4);
    t.finden("Dachfenster 1 reicht über First.");
    t.plan(3., 6.);
    t.klick("Klapp-Schwingflügel");
    t.klick("Übernehmen");
    let [e] = t.liste() else { panic!("Genau ein Einbau") };
    assert_eq!((e.breite, e.laenge, e.hoehe), (0.78, 1.4, 0.1));
    nahe(e.ort, pt(3., 6.));
    assert_eq!(e.oeffnung, Some(Oeffnung::KlappSchwing));
    assert_eq!(oeffnungen(&t.p.book).len(), 1);
    t.finden("Öffnungen 1,09 m²");
    t.finden("Alle Einbauten passen");
    t.finden("Offen: Mindestabstand");
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert!(t.liste().is_empty() && oeffnungen(&t.p.book).is_empty());
    assert!(t.p.dacheinbau.open);
}

#[test]
fn runder_luefter_mit_belegtem_abstand() {
    let mut t = Tisch::neu(GROSS, mit_fenster());
    t.plan(5., 6.);
    t.klick("Lüfter einsetzen …");
    t.klick("Rund");
    t.schreiben("Breite in mm", "200");
    t.schreiben("Höhe in mm", "500");
    t.finden("Vorschau: Lüfter 1 eingesetzt");
    t.klick("Verlangter Abstand ist belegt");
    t.schreiben("Abstand in m", "0,5");
    // Ohne Quelle bleibt die Übernahme gesperrt.
    t.finden("Mindestabstand: Quelle eingeben.");
    t.schreiben("Datenblatt, Regelwerk oder Festlegung", "Synthetischer Prüfwert");
    t.schreiben("Ausgabe oder Datum", "BIM-24");
    t.klick("Übernehmen");
    let e = &t.liste()[1];
    assert!(e.rund && e.breite == 0.2 && e.laenge == 0.2);
    assert_eq!(e.abstand.as_ref().unwrap().beleg.quelle, "Synthetischer Prüfwert");
}

#[test]
fn ungueltiger_einbau_wird_gemeldet_und_versetzt() {
    let mut p = mit_fenster();
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(8.) }).unwrap();
    let mut t = Tisch::neu(GROSS, p);
    t.finden("1 Einbau ungültig");
    t.finden("Ungültig: überschneidet die Schleppgaube");
    t.klick("Ändern …");
    t.plan(6., 6.);
    t.finden("Vorschau: Dachfenster a geändert");
    t.klick("Übernehmen");
    assert!(t.p.dacheinbau_stand()[0].gueltig());
    t.finden("Alle Einbauten passen");
    t.klick("Rückgängig");
    assert!(!t.p.dacheinbau_stand()[0].gueltig());
    t.klick("Entfernen …");
    t.finden("Dachfenster a entfernen");
    t.klick("Entfernen");
    assert!(t.liste().is_empty());
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, mit_fenster());
    t.klick("Ändern …");
    assert!(!t.p.dacheinbau.pending());
    t.plan(4., 6.);
    assert!(t.p.dacheinbau.pending());
    t.taste(Key::Escape, Modifiers::NONE);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.dacheinbau.formular.is_some());
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    assert!(t.p.dacheinbau.formular.is_none());
    assert_eq!(t.liste()[0].ort, pt(2., 6.));
    t.klick("Schließen");
    assert!(!t.p.dacheinbau.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse, mit_fenster());
        assert_eq!(t.p.active_zone(), "entwurf");
        // Kopf und Aufsicht stehen ohne Blättern im Fenster.
        for text in ["Dachfenster und Einbauten", "Schließen", "Alle Einbauten passen"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        t.plan(6., 6.);
        t.klick("Kamin einsetzen …");
        for text in ["Breite in mm", "Höhe in mm", "Produktdaten sind belegt"] {
            t.finden(text);
        }
        // Grund und Übernahme bleiben beim Blättern sichtbar.
        for text in ["Breite eingeben.", "Übernehmen"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.dacheinbau.open);
    }
}

#[test]
fn flachdach_bietet_kuppel_und_ausstieg() {
    let mut t = Tisch::neu(GROSS, mit_dach(flachdach()));
    t.plan(6., 4.);
    t.finden("Dachausstieg einsetzen …");
    assert!(t.ort("Dachfenster einsetzen …").is_none());
    t.klick("Lichtkuppel einsetzen …");
    t.schreiben("Breite in mm", "1200");
    t.schreiben("Länge in mm", "1200");
    t.schreiben("Höhe in mm", "300");
    t.klick("Übernehmen");
    assert_eq!(t.liste()[0].art, Art::Lichtkuppel);
    t.finden("Öffnung in der Dachfläche 1,440 m²");
}

#[test]
fn ohne_dach_fuehrt_der_bereich_zum_dachwerkzeug() {
    let mut t = Tisch::neu(GROSS, plan());
    t.klick("Dach zeichnen");
    assert!(!t.p.dacheinbau.open);
    assert!(t.p.dach_aktiv());
}

/// Rechtsklick im Grundriss: am Dach öffnet er den Bereich, am Einbau dessen
/// eigenes Menü.
#[test]
fn rechtsklick_an_dach_und_einbau() {
    // Freistehendes Satteldach neben dem Haus.
    let mut d = satteldach();
    let ring: Vec<Pt> = d.umriss.iter().map(|q| *q + pt(14., 0.)).collect();
    d.umriss = ring.clone();
    d.teile[0].ring = ring;
    let mut p = mit_dach(d);
    p.dacheinbau_setzen(&[setzen(fenster("a", 19., 6.))]).unwrap();
    let mut t = Tisch::decken(GROSS, p);
    t.taste(Key::V, Modifiers::NONE);
    t.p.fit = true;
    t.ruhe();
    t.p.scale *= 0.5;
    t.p.center = pt(12., 4.);
    t.ruhe();
    let menue = |t: &mut Tisch, x: f64, y: f64, text: &str| {
        let p = &t.p;
        let q = p.area.center() + vec2((x - p.center.x) as f32, (y - p.center.y) as f32) * p.scale;
        assert!(p.area.contains(q));
        t.maus(q, PointerButton::Secondary);
        let r: Rect = t.c.data(|d| d.get_temp(Id::new(("Kontext", text)))).expect(text);
        t.maus(r.center(), PointerButton::Primary);
    };
    menue(&mut t, 16., 8.3, "Dachfenster und Einbauten …");
    assert!(matches!(&t.p.dacheinbau.auswahl, Auswahl::Ort(d, _) if d == "sattel"));
    t.klick("Schließen");
    menue(&mut t, 19., 6., "Einbau bearbeiten …");
    assert!(t.p.dacheinbau.open && t.p.dacheinbau.formular.is_some());
    t.klick("Abbrechen");
    t.klick("Schließen");
    menue(&mut t, 19., 6., "Einbau entfernen");
    assert!(t.liste().is_empty());
    t.p.history(false);
    assert_eq!(t.liste().len(), 1);
}
