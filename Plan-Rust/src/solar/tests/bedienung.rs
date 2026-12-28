//! Arbeitsbereich „Solaranlage“ mit echten Eingabeereignissen im ganzen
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
        t.p.run_entry_action(Action::Solaranlage);
        assert!(t.p.solar.open);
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
            (t.galley.text() == text
                && schirm.contains_rect(r)
                && s.clip_rect.expand(1.).contains_rect(r))
            .then_some(r.center())
        })
    }
    /// Dreht das Mausrad über der Spalte, im schmalen Fenster über dem
    /// unteren Teil.
    fn rad(&mut self, dy: f32) {
        let q = Pos2::new(self.groesse.x - 160., self.groesse.y * 0.7);
        let rad = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., dy),
            modifiers: Modifiers::NONE,
        };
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
            let e = Event::PointerButton {
                pos: q,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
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
        let (o, scale) = self.p.solar.blick.lage;
        self.maus(o + vec2(x, y) * scale, PointerButton::Primary);
    }
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let e = Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            };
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
    fn quelle(&mut self) {
        self.schreiben("Datenblatt, Regelwerk oder Festlegung", "Synthetischer Prüfwert");
        self.schreiben("Ausgabe oder Datum", "BIM-22");
    }
    fn solar(&self) -> &Solaranlage {
        &self.p.book.solar
    }
}
/// Projekt mit Satteldach und Gaube, noch ohne Module.
fn nur_dach() -> Box<Plan> {
    let mut p = plan();
    let level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(Dach { level, ..satteldach(steil()) })).unwrap();
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(5.) }).unwrap();
    p
}
fn mit_anlage() -> Box<Plan> {
    let mut p = plan();
    anlage(&mut p);
    p
}

#[test]
fn vom_datenblatt_zum_belegten_feld() {
    let mut t = Tisch::neu(GROSS, nur_dach());
    t.klick("Modul eintragen …");
    t.schreiben("Bezeichnung laut Datenblatt", "Handmodul");
    t.schreiben("Breite in mm", "1000");
    t.schreiben("Länge in mm", "1700");
    t.schreiben("Leistung, sonst offen", "400");
    // Ohne Quelle bleibt die Übernahme gesperrt, der Grund steht daneben.
    t.finden("Datenblatt: Quelle eingeben.");
    t.klick("Übernehmen");
    assert!(t.solar().module.is_empty());
    t.quelle();
    t.klick("Übernehmen");
    assert_eq!(t.solar().module.len(), 1);
    assert!(t.solar().module[0].masse.is_none());

    // Dachfläche in der Aufsicht wählen und belegen.
    t.plan(1., 6.5);
    assert_eq!(t.p.solar.auswahl, Auswahl::Flaeche("sattel".into(), 0, 2));
    t.klick("Modulfeld auf dieser Fläche …");
    t.finden("Neigung 36,9°, Module liegen dachparallel");
    t.schreiben("Fuge in mm", "20");
    t.schreiben("Randabstand in m", "0,3");
    t.schreiben("Abstand zu Hindernissen in m", "0,2");
    t.quelle();
    t.finden("Vorschau: Feld 1 mit 12 Modulen belegt");
    assert!(t.solar().felder.is_empty(), "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    assert_eq!(t.solar().felder[0].plaetze.len(), 12);
    t.finden("Leistung 4,80 kWp");
    t.finden("Alle Module passen");
    t.finden("Offen: Modulmasse fehlt, Eigenlast offen");
    // Strg+Z nimmt genau diesen Schritt zurück.
    t.taste(Key::Z, STRG);
    assert!(t.solar().felder.is_empty() && t.solar().module.len() == 1);
    assert!(t.p.solar.open);
}

#[test]
fn verschobene_gaube_wird_gemeldet_und_neu_belegt() {
    let mut p = mit_anlage();
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(2.) }).unwrap();
    let mut t = Tisch::neu(GROSS, p);
    t.finden("6 Module ungültig");
    t.finden("Feld a: 6 von 12 Modulen ungültig, liegt auf der Schleppgaube und ein weiterer Grund.");
    t.klick("Neu belegen …");
    t.finden("Feld a neu belegen");
    t.klick("Übernehmen");
    assert_eq!(t.p.solar_stand().ungueltig(), 0);
    t.finden("Alle Module passen");
    t.klick("Rückgängig");
    assert_eq!(t.p.solar_stand().ungueltig(), 6);
    t.klick("Ungültige entfernen …");
    t.klick("Entfernen");
    assert_eq!(t.solar().felder[0].plaetze.len(), 6);
}

/// Die Fußzeile nennt rote Module nur, wenn es welche gibt.
#[test]
fn fusszeile_passt_zum_stand_der_module() {
    let mut p = mit_anlage();
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(2.) }).unwrap();
    for (p, text) in [
        (nur_dach(), "Klick wählt eine Dachfläche."),
        (mit_anlage(), "Klick wählt Dachfläche oder Modul."),
        (p, "Rote Module passen nicht mehr. Klick wählt Dachfläche oder Modul."),
    ] {
        Tisch::neu(GROSS, p).finden(text);
    }
}

#[test]
fn einzelne_module_weglassen() {
    let mut t = Tisch::neu(GROSS, mit_anlage());
    let mitte = |p: &Plan, i: usize| {
        let e = p.solar_stand().felder[0].plaetze[i].ecken;
        (((e[0].x + e[2].x) / 2.) as f32, ((e[0].y + e[2].y) / 2.) as f32)
    };
    for i in [0, 1] {
        let (x, y) = mitte(&t.p, i);
        t.plan(x, y);
    }
    assert!(matches!(&t.p.solar.auswahl, Auswahl::Feld(id, p) if id == "a" && p.len() == 2));
    t.finden("2 Module gewählt");
    t.klick("Weglassen");
    assert_eq!(t.solar().felder[0].plaetze.len(), 10);
    t.klick("Rückgängig");
    assert_eq!(t.solar().felder[0].plaetze.len(), 12);
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, nur_dach());
    t.klick("Modul eintragen …");
    assert!(!t.p.solar.pending());
    t.schreiben("Bezeichnung laut Datenblatt", "Handmodul");
    t.schreiben("Breite in mm", "1.000");
    t.finden("Breite als Zahl mit Komma eingeben, ohne Tausenderpunkt.");
    assert!(t.p.solar.pending());
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(t.p.solar.open);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.solar.formular.is_some());
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    assert!(t.p.solar.formular.is_none() && t.solar().module.is_empty());
    t.klick("Schließen");
    assert!(!t.p.solar.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [GROSS, vec2(1280., 720.), vec2(1024., 768.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse, mit_anlage());
        assert_eq!(t.p.active_zone(), "ausbau");
        // Kopf und Aufsicht stehen ohne Blättern im Fenster.
        for text in ["Solaranlage", "Schließen", "Alle Module passen"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        for text in ["Ändern …", "Neues Modulfeld …", "Neues Modul …"] {
            t.finden(text);
        }
        t.klick("Neues Modulfeld …");
        for text in ["Fuge in mm", "Randabstand in m", "Masse je Modul ist belegt"] {
            t.finden(text);
        }
        // Die Übernahme bleibt beim Blättern sichtbar.
        assert!(t.ort("Übernehmen").is_some(), "{groesse:?}");
        t.klick("Abbrechen");
        t.klick("Schließen");
        assert!(!t.p.solar.open);
    }
}

#[test]
fn flachdach_verlangt_reihen_und_sonnenhoehe() {
    let mut p = plan();
    let level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(Dach { level, ..flachdach() })).unwrap();
    p.solar_setzen(&[Vorgang::Modul { modul: pv() }]).unwrap();
    let mut t = Tisch::neu(GROSS, p);
    t.klick("Modulfeld anlegen …");
    // Die einzige Dachfläche und das einzige Modul sind schon gewählt.
    t.finden("Neigung 1,1°, Module stehen aufgeständert");
    t.klick("Querformat");
    t.schreiben("Fuge in mm", "20");
    t.schreiben("gegen die Waagerechte", "15");
    t.schreiben("0 oben, 90 rechts, 180 unten", "0");
    t.finden("Sonnenhöhe eingeben.");
    t.schreiben("Sonnenhöhe in °", "20");
    t.schreiben("Randabstand in m", "0,5");
    t.schreiben("Abstand zu Hindernissen in m", "0,2");
    t.quelle();
    t.finden("Reihenabstand 1,590 m, davon 0,624 m frei");
    t.klick("Übernehmen");
    assert_eq!(t.solar().felder[0].plaetze.len(), 20);
}

#[test]
fn ohne_dach_fuehrt_der_bereich_zum_dachwerkzeug() {
    let mut t = Tisch::neu(GROSS, plan());
    t.klick("Dach zeichnen");
    assert!(!t.p.solar.open);
    assert!(t.p.dach_aktiv());
}

#[test]
fn rechtsklick_am_dach_oeffnet_den_bereich_an_dieser_flaeche() {
    // Freistehendes Satteldach neben dem Haus.
    let mut p = plan();
    let mut d = satteldach(steil());
    d.level = p.book.identity.part("storey", 0);
    let ring: Vec<Pt> = d.umriss.iter().map(|q| *q + pt(14., 0.)).collect();
    d.umriss = ring.clone();
    d.teile[0].ring = ring;
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
    let mut t = Tisch::decken(GROSS, p);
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
    let r: Rect = t.c.data(|d| d.get_temp(Id::new(("Kontext", "Solaranlage …")))).expect("Menüpunkt fehlt");
    t.maus(r.center(), PointerButton::Primary);
    assert!(t.p.solar.open);
    assert_eq!(t.p.solar.auswahl, Auswahl::Flaeche("sattel".into(), 0, 2));
}

/// Vom Datenblatt zum geprüften Strang, nur mit Maus und Tastatur.
#[test]
fn strang_von_hand_anlegen() {
    let mut t = Tisch::neu(GROSS, mit_anlage());
    t.klick("Neuer Wechselrichter …");
    t.schreiben("Bezeichnung laut Datenblatt", "Handgerät");
    for (feld, wert) in [
        ("Umax in V", "1000"),
        ("MPP von", "200"),
        ("MPP bis", "800"),
        ("Imax in A", "26"),
        ("Isc,max in A", "40"),
        ("Anzahl", "2"),
    ] {
        t.schreiben(feld, wert);
    }
    t.quelle();
    t.klick("Übernehmen");
    assert_eq!(t.solar().wechselrichter.len(), 1);
    t.klick("Zelltemperaturen …");
    t.schreiben("Tiefstwert in °C", "-10");
    t.schreiben("Höchstwert in °C", "70");
    t.quelle();
    t.klick("Übernehmen");
    assert_eq!(t.solar().temperatur.as_ref().map(|t| (t.min, t.max)), Some((-10., 70.)));
    // Das einzige Feld und der einzige Wechselrichter sind schon gewählt.
    t.klick("Neuer Strang …");
    t.schreiben("Module je Strang", "12");
    t.schreiben("Anzahl parallel", "1");
    t.finden("Offen: Elektrische Kennwerte des Moduls fehlen");
    t.klick("Übernehmen");
    assert_eq!(t.solar().straenge[0].module, 12);
    // Strg+Z nimmt genau den Strang zurück.
    t.taste(Key::Z, STRG);
    assert!(t.solar().straenge.is_empty() && t.solar().wechselrichter.len() == 1);
}

#[test]
fn ost_west_im_formular() {
    let mut p = plan();
    let level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(Dach { level, ..flachdach() })).unwrap();
    p.solar_setzen(&[Vorgang::Modul { modul: pv() }]).unwrap();
    let mut t = Tisch::neu(GROSS, p);
    t.klick("Modulfeld anlegen …");
    t.klick("Querformat");
    t.klick("Ost-West, Rücken an Rücken");
    t.schreiben("Fuge in mm", "20");
    t.schreiben("gegen die Waagerechte", "10");
    t.schreiben("0 oben, 90 rechts, 180 unten", "90");
    t.finden("Abstand der Oberkanten eingeben.");
    t.schreiben("Oberkanten in mm", "40");
    t.schreiben("Gasse in m", "0,6");
    t.schreiben("Randabstand in m", "0,5");
    t.schreiben("Abstand zu Hindernissen in m", "0,2");
    t.quelle();
    t.finden("Abstand der Doppelreihen 2,610 m, davon 0,600 m frei");
    t.klick("Übernehmen");
    assert_eq!(t.solar().felder[0].plaetze.len(), 24);
    // Ohne belegten Standort bleibt der Schatten offen.
    t.finden("Offen: Breitengrad und Nordrichtung mit Quelle in der Sonnenanalyse ergänzen.");
    // Der Hinweis zu roten Modulen erscheint nur, wenn es welche gibt.
    assert!(t.ort("Klick wählt Dachfläche oder Modul.").is_some());
}
