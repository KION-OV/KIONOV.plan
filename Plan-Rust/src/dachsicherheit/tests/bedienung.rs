//! Arbeitsbereich „Dachsicherheit“ mit echten Eingabeereignissen im ganzen
//! Fenster. Alle Werte sind frei gewählte Prüfwerte.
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
        t.p.run_entry_action(Action::Dachsicherheit);
        assert!(t.p.dachsicherheit.open);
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
        let (o, scale) = self.p.dachsicherheit.blick.lage;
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
    fn teile(&self) -> &[Bauteil] {
        &self.p.book.dachsicherheit.bauteile
    }
}
fn mit(d: Dach, liste: &[Vorgang]) -> Box<Plan> {
    let mut p = plan();
    dach_setzen(&mut p, d);
    if !liste.is_empty() {
        p.dachsicherheit_setzen(liste).unwrap();
    }
    p
}

#[test]
fn von_den_grenzwerten_zum_vorschlag() {
    let mut t = Tisch::neu(GROSS, mit(satteldach(), &[]));
    t.finden(KEIN_NACHWEIS);
    t.klick("Grenzwerte eintragen …");
    t.schreiben("Randabstand der Anschlagpunkte in m", "2");
    // Ohne Quelle bleibt die Übernahme gesperrt, der Grund steht daneben.
    t.finden("Randabstand der Anschlagpunkte: Quelle eingeben.");
    t.klick("Übernehmen");
    assert!(t.p.book.dachsicherheit.is_empty());
    t.schreiben("Quelle zu Randabstand der Anschlagpunkte", "Synthetischer Prüfwert");
    t.schreiben("Stand zu Randabstand der Anschlagpunkte", "BIM-26");
    t.schreiben("Seillänge in m", "4");
    t.klick("Quelle übernehmen für Seillänge");
    t.klick("Übernehmen");
    let v = t.p.book.dachsicherheit.vorgabe("sattel").unwrap();
    assert_eq!(v.seillaenge.as_ref().unwrap().beleg.quelle, "Synthetischer Prüfwert");
    assert!(v.umwehrung.is_none() && v.freiraum.is_none());

    // Dachfläche in der Aufsicht wählen und Punkte vorschlagen lassen.
    t.plan(5., 6.);
    assert_eq!(t.p.dachsicherheit.auswahl, Auswahl::Flaeche("sattel".into(), 0, 2));
    t.klick("Anschlagpunkte vorschlagen …");
    t.finden("Vorschau: 5 Anschlagpunkte auf Satteldach Teil 1 · Traufe 3 vorgeschlagen");
    assert!(t.teile().is_empty(), "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    assert_eq!(t.teile().len(), 5);
    t.finden("Dachrand 44,50 m, davon 17,74 m offen");
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert!(t.teile().is_empty() && t.p.book.dachsicherheit.vorgaben.len() == 1);
    assert!(t.p.dachsicherheit.open);

    t.plan(5., 6.);
    t.klick("Schneefang vorschlagen …");
    t.schreiben("Abstand zur Traufe in m", "0,5");
    t.schreiben("Abstand zu den Seiten in m", "0,2");
    t.klick("Übernehmen");
    assert!(matches!(t.teile(), [Bauteil { lage: Lage::Schneefang { .. }, .. }]));
}

#[test]
fn weg_mit_klicks_zeichnen_aendern_und_entfernen() {
    let mut d = satteldach();
    d.gauben.push(gaube());
    let mut t = Tisch::neu(GROSS, mit(d, &[]));
    t.klick("+ Wartungsweg");
    t.finden("Mindestens zwei Wegpunkte anklicken.");
    t.plan(1., 6.);
    t.plan(9., 6.);
    t.schreiben("Breite in m", "0,6");
    t.finden("Weg 1: 1 Unterbrechung, zusammen 2,00 m (Schleppgaube).");
    t.klick("Übernehmen");
    let Lage::Wartungsweg { breite, punkte } = &t.teile()[0].lage else { panic!() };
    assert_eq!((*breite, punkte.len(), punkte[0].kante), (0.6, 2, 2));
    assert_eq!(punkte[0].ort, pt(1., 6.));
    t.finden("1 Mangel");
    // Ein Klick auf den Weg wählt ihn, dann ändern und entfernen.
    t.klick("Weg 1");
    assert_eq!(t.p.dachsicherheit.auswahl, Auswahl::Nichts);
    t.plan(2., 6.);
    assert!(matches!(&t.p.dachsicherheit.auswahl, Auswahl::Bauteil(_)));
    t.klick("Ändern …");
    t.plan(9., 3.);
    t.klick("Übernehmen");
    assert!(matches!(&t.teile()[0].lage, Lage::Wartungsweg { punkte, .. } if punkte.len() == 3));
    t.klick("Rückgängig");
    assert!(matches!(&t.teile()[0].lage, Lage::Wartungsweg { punkte, .. } if punkte.len() == 2));
    t.klick("Weg 1");
    t.klick("Entfernen …");
    t.klick("Entfernen");
    assert!(t.teile().is_empty());
}

#[test]
fn seil_und_gelaender_mit_klicks() {
    let liste = [grenzwerte("flach", 2., 3.), punkt("a", "flach", 2.36, 2.36), punkt("b", "flach", 9.64, 2.36)];
    let mut t = Tisch::neu(GROSS, mit(flachdach(), &liste));
    t.klick("+ Seilsystem");
    t.plan(2.36, 2.36);
    t.plan(9.64, 2.36);
    t.finden("Verlauf: Teil a – Teil b");
    t.klick("Übernehmen");
    assert_eq!(t.teile().len(), 3);
    // Der obere Rand im Plan ist erreicht. Ein Klick setzt das Geländer unten.
    t.klick("+ Geländer");
    t.plan(6., 7.64);
    t.finden("1 Abschnitt, im Grundriss 11,28 m");
    t.plan(6., 7.64);
    t.klick("Offene Dachränder übernehmen");
    t.schreiben("Höhe in m", "1,1");
    t.klick("Übernehmen");
    let d = t.p.dachsicherheit_stand();
    near(d.daecher[0].luecke().unwrap(), 0., 1e-6);
    assert_eq!(d.maengel(), 0, "{:?}", d.daecher[0].befunde);
    // Einen Punkt setzen, Raster 5 cm.
    t.klick("+ Anschlagpunkt");
    t.plan(6.01, 5.02);
    t.klick("Übernehmen");
    assert!(matches!(t.teile().last().unwrap().lage, Lage::Anschlagpunkt { ort } if ort.ort == pt(6., 5.)));
    // Auf dem Flachdach gibt es keinen Schneefang.
    assert!(t.ort("+ Schneefang").is_none());
}

/// Das zweite Ende rückt auf die Höhe des ersten.
#[test]
fn schneefang_mit_zwei_klicks_bleibt_parallel() {
    let mut t = Tisch::neu(GROSS, mit(satteldach(), &[]));
    t.klick("+ Schneefang");
    t.plan(1., 8.);
    t.plan(9., 7.6);
    t.klick("Übernehmen");
    let Lage::Schneefang { von, bis } = t.teile()[0].lage else { panic!() };
    assert_eq!((von.ort, bis.ort), (pt(1., 8.), pt(9., 8.)));
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, mit(satteldach(), &[]));
    t.klick("+ Wartungsweg");
    assert!(!t.p.dachsicherheit.pending());
    t.plan(1., 6.);
    t.plan(9., 6.);
    t.schreiben("Breite in m", "1.000");
    t.finden("Breite des Wegs als Zahl mit Komma eingeben, ohne Tausenderpunkt.");
    assert!(t.p.dachsicherheit.pending());
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(t.p.dachsicherheit.open);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.dachsicherheit.formular.is_some());
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    assert!(t.p.dachsicherheit.formular.is_none() && t.teile().is_empty());
    t.klick("Schließen");
    assert!(!t.p.dachsicherheit.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let liste = [grenzwerte("sattel", 2., 4.), punkt("a", "sattel", 5., 6.)];
        let mut t = Tisch::neu(groesse, mit(satteldach(), &liste));
        assert_eq!(t.p.active_zone(), "ausbau");
        // Kopf und Hinweis stehen ohne Blättern im Fenster.
        for text in ["Dachsicherheit", "Schließen", "1 Mangel", KEIN_NACHWEIS] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        for text in ["Teil a", "+ Anschlagpunkt", "+ Geländer", "Grenzwerte ändern …"] {
            t.finden(text);
        }
        t.klick("+ Geländer");
        for text in ["Höhe in m", "Offene Dachränder übernehmen"] {
            t.finden(text);
        }
        // Die Übernahme bleibt beim Blättern sichtbar.
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.dachsicherheit.open);
    }
}

#[test]
fn ohne_dach_fuehrt_der_bereich_zum_dachwerkzeug() {
    let mut t = Tisch::neu(GROSS, plan());
    t.klick("Dach zeichnen");
    assert!(!t.p.dachsicherheit.open);
    assert!(t.p.dach_aktiv());
}

#[test]
fn rechtsklick_am_dach_oeffnet_den_bereich_an_dieser_flaeche() {
    // Freistehendes Satteldach neben dem Haus.
    let mut d = satteldach();
    let ring: Vec<Pt> = d.umriss.iter().map(|q| *q + pt(14., 0.)).collect();
    d.umriss = ring.clone();
    d.teile[0].ring = ring;
    let mut t = Tisch::decken(GROSS, mit(d, &[]));
    t.taste(Key::V, Modifiers::NONE);
    t.p.fit = true;
    t.ruhe();
    t.p.scale *= 0.5;
    t.p.center = pt(12., 4.);
    t.ruhe();
    let p = &t.p;
    let q = p.area.center() + vec2((19. - p.center.x) as f32, (8.3 - p.center.y) as f32) * p.scale;
    assert!(p.area.contains(q));
    t.maus(q, PointerButton::Secondary);
    let r: Rect = t.c.data(|d| d.get_temp(Id::new(("Kontext", "Dachsicherheit …")))).expect("Menüpunkt fehlt");
    t.maus(r.center(), PointerButton::Primary);
    assert!(t.p.dachsicherheit.open);
    assert_eq!(t.p.dachsicherheit.auswahl, Auswahl::Flaeche("sattel".into(), 0, 2));
}
