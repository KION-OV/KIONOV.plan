//! Arbeitsbereich „Dachentwässerung“ mit echten Eingabeereignissen im
//! ganzen Fenster. Regenspende und Beiwert sind frei gewählte Prüfwerte.
use super::super::fenster::Auswahl;
use super::*;
use crate::app::Plan;
use crate::baukoerper::dach::{daecher, Aenderung};
use crate::einstieg::Action;
use eframe::egui::{
    vec2, Context, Event, FullOutput, Id, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2,
    RawInput, Rect, Shape, Vec2,
};

const GROSS: Vec2 = vec2(1440., 900.);
const STRG: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

struct Tisch {
    p: Box<Plan>,
    c: Context,
    groesse: Vec2,
    zeit: f64,
}
impl Tisch {
    /// L-Haus mit vier Abläufen. Der Bereich ist offen.
    fn neu(groesse: Vec2, angaben: Entwaesserung) -> Self {
        let mut t = Self::mit_dach(groesse, l_dach());
        t.p.book.regenwasser = angaben;
        t.p.run_entry_action(Action::Entwaesserung);
        assert!(t.p.entwaesserung.open);
        t.ruhe();
        t
    }
    fn mit_dach(groesse: Vec2, mut d: Dach) -> Self {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.replace(crate::beispiel::haus(), "REG-01");
        d.level = p.book.identity.part("storey", 0);
        p.dach_setzen(Aenderung::Neu(d)).unwrap();
        let mut t = Self {
            p,
            c,
            groesse,
            zeit: 0.,
        };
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
    /// Klick im Grundriss des Bereichs, in Metern.
    fn plan(&mut self, x: f32, y: f32) {
        let (o, scale) = self.p.entwaesserung.blick.lage;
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
        self.schreiben(
            "Regelwerk, Datensatz oder Festlegung",
            "Synthetischer Prüfwert",
        );
        self.schreiben("Ausgabe oder Datum", "REG-01");
    }
    fn angaben(&self) -> &Entwaesserung {
        &self.p.book.regenwasser
    }
}
/// Vollständiger Weg des Wassers, aber noch keine Regenspende.
fn ohne_regen() -> Entwaesserung {
    Entwaesserung {
        regen: None,
        ..l_haus().regenwasser
    }
}

#[test]
fn vom_vorschlag_bis_zum_abfluss_mit_vorschau_und_ruecknahme() {
    let mut t = Tisch::neu(GROSS, Entwaesserung::default());
    let start = t.p.book.clone();
    // 81 m² Haupthaus und 28 m² Anbau, beides noch ohne Weg.
    t.finden("Dachfläche 109,00 m²");
    t.finden("109,00 m² ohne Ablauf");
    t.klick("Rinnen und Fallrohre vorschlagen …");
    t.finden("Summen mit dieser Änderung");
    t.finden("Alle Flächen haben einen Ablauf");
    assert_eq!(t.p.book, start, "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    assert_eq!(t.angaben().rinnen.len(), 6);
    assert_eq!(t.angaben().fallrohre.len(), 4);
    t.finden("Abfluss aller Fallrohre ungeklärt");

    // Ohne Quelle ist die Übernahme gesperrt und der Grund steht daneben.
    t.klick("Regenspende eintragen …");
    t.schreiben("Wert in l/(s·ha)", "300");
    t.schreiben("Wert in min", "5");
    t.finden("Regenspende · Quelle fehlt.");
    t.klick("Übernehmen");
    assert!(t.angaben().regen.is_none());
    assert!(t.p.entwaesserung.formular.is_some());
    t.quelle();
    t.klick("Übernehmen");
    assert_eq!(t.angaben().regen, Some(regen(300.)));

    t.klick("Abflussbeiwert eintragen …");
    t.schreiben("Wert über 0 bis 1", "0,9");
    t.quelle();
    // 109 m² · 0,9 · 300 l/(s·ha) / 10 000 = 2,943 l/s
    t.finden("Abfluss aller Fallrohre 2,94 l/s");
    assert!(t.angaben().beiwerte.is_empty());
    t.klick("Übernehmen");
    near(t.angaben().beiwerte["dach-l"].wert, 0.9, 1e-12);
    t.finden("Abfluss aller Fallrohre 2,94 l/s");

    t.klick("Rückgängig");
    assert!(t.angaben().beiwerte.is_empty());
    assert!(t.angaben().regen.is_some(), "Nur der letzte Schritt");
    t.finden("Abfluss aller Fallrohre ungeklärt");
}

#[test]
fn zuordnung_im_grundriss_mit_strg_z() {
    let mut t = Tisch::neu(GROSS, l_haus().regenwasser);
    let sued = Traufe { teil: 0, kante: 0 };
    t.plan(4., 0.5);
    assert_eq!(
        t.p.entwaesserung.auswahl,
        Auswahl::Flaeche("dach-l".into(), sued)
    );
    t.klick("Zuordnung ändern …");
    // Mit offenem Formular ordnet der Klick zu, ohne das Projekt zu ändern.
    t.plan(4., 0.5);
    t.finden("Rinne sued · 1 bis 64 Traufen wählen.");
    t.plan(4., 0.5);
    t.plan(12.5, 1.5);
    assert_eq!(t.angaben().rinnen[0].ablaeufe, ["a-sw"]);
    t.finden("Vorschau: Rinne sued gesetzt");
    t.klick("Übernehmen");
    assert_eq!(t.angaben().rinnen[0].traufen, [sued]);
    assert_eq!(t.angaben().rinnen[0].ablaeufe, ["a-sw", "a-so"]);
    t.taste(Key::Z, STRG);
    assert_eq!(t.angaben().rinnen[0].ablaeufe, ["a-sw"]);
    // Ein zweites Strg+Z greift nicht auf Schritte außerhalb des Bereichs zu.
    let stand = t.p.book.clone();
    t.taste(Key::Z, STRG);
    assert_eq!(t.p.book, stand);
}

#[test]
fn flaeche_ohne_ablauf_ist_sichtbar_und_laesst_sich_anschliessen() {
    let mut angaben = l_haus().regenwasser;
    angaben.rinnen.retain(|r| r.id != "nord");
    let mut t = Tisch::neu(GROSS, angaben);
    let (a, _) = frisch(&t.p.book);
    let f = &a.netz.teilflaechen;
    let summe: f64 = a.netz.offen.iter().map(|&i| f[i].grund).sum();
    assert_eq!(a.netz.offen.len(), 2);
    t.finden(&format!("{} m² ohne Ablauf", zahl(summe, 2)));
    // Jede offene Fläche ist auch im Grundriss beschriftet.
    for &i in &a.netz.offen {
        t.finden(&format!("{} m² ohne Ablauf", zahl(f[i].grund, 2)));
    }
    t.plan(1.5, 7.8);
    let nord = Traufe { teil: 0, kante: 2 };
    assert_eq!(
        t.p.entwaesserung.auswahl,
        Auswahl::Flaeche("dach-l".into(), nord)
    );
    t.klick("Rinne an dieser Traufe …");
    t.plan(-0.5, 8.5);
    t.klick("Übernehmen");
    let neu = t.angaben().rinnen.last().unwrap();
    assert_eq!(
        (neu.traufen.as_slice(), neu.ablaeufe.len()),
        (&[nord][..], 1)
    );
    let (a, _) = frisch(&t.p.book);
    assert_eq!(a.netz.offen.len(), 1);
}

#[test]
fn neuer_ablauf_entsteht_im_dachmodell_und_ist_ein_schritt() {
    let mut t = Tisch::neu(GROSS, l_haus().regenwasser);
    t.klick("Neuer Ablauf …");
    t.finden("Lage X eingeben.");
    t.plan(4., -0.5);
    assert_eq!(daecher(&t.p.book)[0].ablaeufe.len(), 4);
    t.klick("Übernehmen");
    let liste = &daecher(&t.p.book)[0].ablaeufe;
    assert_eq!(liste.len(), 5);
    assert!(liste[4].ort.dist(pt(4., -0.5)) < 0.05);
    assert_eq!(liste[4].name, "Ablauf 5");
    t.klick("Rückgängig");
    assert_eq!(daecher(&t.p.book)[0].ablaeufe.len(), 4);
}

#[test]
fn ungesicherte_eingaben_halten_den_bereich_offen() {
    let mut t = Tisch::neu(GROSS, ohne_regen());
    t.klick("Regenspende eintragen …");
    assert!(!t.p.entwaesserung.pending());
    t.schreiben("Wert in l/(s·ha)", "1.200");
    t.finden("Regenspende als Zahl mit Komma eingeben, ohne Tausenderpunkt.");
    assert!(t.p.entwaesserung.pending());
    t.taste(Key::Escape, Modifiers::NONE);
    assert!(t.p.entwaesserung.open);
    t.finden("Eingaben verwerfen?");
    t.klick("Weiter bearbeiten");
    assert!(t.p.entwaesserung.formular.is_some());
    t.taste(Key::Escape, Modifiers::NONE);
    t.klick("Verwerfen");
    assert!(t.p.entwaesserung.formular.is_none());
    assert!(t.angaben().regen.is_none());
    t.klick("Schließen");
    assert!(!t.p.entwaesserung.open);
}

#[test]
fn bedienung_ist_in_jeder_fenstergroesse_erreichbar() {
    for groesse in [
        GROSS,
        vec2(1280., 720.),
        vec2(1024., 768.),
        vec2(720., 640.),
    ] {
        let mut t = Tisch::neu(groesse, ohne_regen());
        assert_eq!(t.p.active_zone(), "ausbau");
        // Kopf und Grundriss stehen ohne Blättern im Fenster.
        for text in [
            "Dachentwässerung",
            "Schließen",
            "Dachfläche 109,00 m²",
            "Entwurf ohne Nachweis und Rohrbemessung",
            "Pfeil zeigt die Fließrichtung, rote Flächen haben keinen Ablauf",
            "Regenspende eintragen …",
        ] {
            assert!(t.ort(text).is_some(), "Fehlt bei {groesse:?}: {text}");
        }
        for text in [
            "Summen je Fallrohr",
            "Eingaben mit Quelle",
            "Teilflächen",
            "Rinnen",
            "Abläufe",
            "Neuer Ablauf …",
        ] {
            t.finden(text);
        }
        t.klick("Regenspende eintragen …");
        for text in ["Abbrechen", "Übernehmen"] {
            assert!(t.ort(text).is_some(), "Fehlt bei {groesse:?}: {text}");
        }
        t.schreiben("Wert in l/(s·ha)", "300");
        t.schreiben("Wert in min", "5");
        t.quelle();
        t.klick("Übernehmen");
        assert_eq!(t.angaben().regen, Some(regen(300.)), "{groesse:?}");
    }
}

#[test]
fn ohne_dach_fuehrt_der_bereich_zum_dachwerkzeug() {
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.replace(crate::beispiel::haus(), "REG-01");
    p.run_entry_action(Action::Entwaesserung);
    let mut t = Tisch {
        p,
        c,
        groesse: GROSS,
        zeit: 0.,
    };
    t.ruhe();
    t.klick("Dach zeichnen");
    assert!(!t.p.entwaesserung.open);
    assert!(t.p.dach_aktiv());
}

#[test]
fn rechtsklick_am_dach_oeffnet_den_bereich_an_dieser_flaeche() {
    // Freistehendes Walmdach neben dem Haus. Der Klick trifft den Überstand.
    let ring = vec![pt(14., 0.), pt(18., 0.), pt(18., 5.), pt(14., 5.)];
    let mut d = l_dach();
    d.form = Form::Walm;
    d.umriss = ring.clone();
    d.teile.truncate(1);
    d.teile[0].ring = ring;
    d.ablaeufe.clear();
    let mut t = Tisch::mit_dach(GROSS, d);
    t.taste(Key::V, Modifiers::NONE);
    t.p.fit = true;
    t.ruhe();
    t.p.scale *= 0.5;
    t.p.center = pt(9., 3.);
    t.ruhe();
    let p = &t.p;
    let q = p.area.center() + vec2((16. - p.center.x) as f32, (-0.3 - p.center.y) as f32) * p.scale;
    assert!(p.area.contains(q));
    t.maus(q, PointerButton::Secondary);
    let r: Rect =
        t.c.data(|d| d.get_temp(Id::new(("Kontext", "Dachentwässerung …"))))
            .expect("Menüpunkt fehlt");
    t.maus(r.center(), PointerButton::Primary);
    assert!(t.p.entwaesserung.open);
    let sued = Traufe { teil: 0, kante: 0 };
    assert_eq!(
        t.p.entwaesserung.auswahl,
        Auswahl::Flaeche("dach-l".into(), sued)
    );
    t.finden("Ablauf setzen …");
}

/// REG-02: Zuordnung ändern, vormerken, übernehmen und zurücknehmen.
#[test]
fn rueckhaltung_mit_vorschau_und_ruecknahme() {
    let mut angaben = l_haus().regenwasser;
    angaben.rueckhaltung = super::speicher::rueck();
    let mut t = Tisch::neu(GROSS, angaben);
    t.klick("Rückhaltung");
    t.finden("Erforderliches Volumen 0,76 m³");
    t.finden("maßgebend");
    // 37,875 m² · 0,9 = 34,09 m²
    t.klick("Fallrohr rohr-nw · abflusswirksam 34,09 m²");
    assert!(t.p.entwaesserung.pending());
    // Mit offenen Eingaben bleibt die Seite stehen.
    t.klick("Dachflächen");
    t.finden("Zuerst die Eingaben übernehmen oder verwerfen.");
    let vorher = t.p.book.clone();
    t.klick("Vormerken");
    t.finden("Vorschau · noch nicht übernommen");
    assert_eq!(t.p.book, vorher, "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    assert_eq!(t.angaben().rueckhaltung.bezug.len(), 3);
    assert!(!t.p.entwaesserung.pending());
    t.finden("Angeschlossen, abflusswirksam 64,01 m²");
    t.klick("Rückgängig");
    assert_eq!(t.angaben().rueckhaltung.bezug.len(), 4);
    t.finden("Erforderliches Volumen 0,76 m³");
    t.klick("Dachflächen");
    t.finden("Summen je Fallrohr");
}

/// REG-03: Ergebnis der Mulde und offene Angaben ohne Boden.
#[test]
fn versickerung_im_arbeitsbereich() {
    let mut angaben = l_haus().regenwasser;
    angaben.versickerung = super::versickerung::mulde();
    let mut t = Tisch::neu(GROSS, angaben);
    t.klick("Versickerung");
    t.finden("Erforderliches Muldenvolumen 1,96 m³");
    t.finden("Einstauhöhe 0,20 m");
    let mut ohne = t.angaben().versickerung.clone();
    ohne.angaben.remove("kf");
    t.p.regenwasser_setzen(&[Vorgang::Versickerung { angabe: ohne }])
        .unwrap();
    t.ruhe();
    t.finden("Erforderliches Muldenvolumen ungeklärt");
    t.finden("Vorbemessung mit offenen Angaben");
    // Regenreihe der Rückhaltung: gleiches Ergebnis, die Maske zeigt die Wahl.
    let angabe = super::versickerung::geteilt();
    let rueck = Vorgang::Rueckhaltung {
        angabe: super::speicher::rueck(),
    };
    t.p.regenwasser_setzen(&[rueck, Vorgang::Versickerung { angabe }])
        .unwrap();
    t.ruhe();
    t.finden("Erforderliches Muldenvolumen 1,96 m³");
    t.finden("Wie bei der Rückhaltung");
    assert!(!t.p.entwaesserung.pending());
}

/// REG-04: Ein offenes Leitungsende bekommt über die Seite „Grundstück“ ein
/// Ziel. Vorschau, Übernahme und Rücknahme wie bei den anderen Seiten.
#[test]
fn ziel_eines_leitungsendes_eintragen() {
    let mut t = Tisch::mit_dach(GROSS, l_dach());
    t.p.entwaesserung_zeigen(2);
    t.ruhe();
    let start = t.angaben().clone();
    t.finden("Ohne Ziel");
    t.klick("Ziel eintragen");
    t.klick("Anschluss");
    t.schreiben("Kanal, Graben, Vorfluter …", "Kanal Süd");
    t.quelle();
    t.klick("Vorschau");
    t.finden("Vorschau · noch nicht übernommen");
    assert_eq!(*t.angaben(), start, "Die Vorschau ändert das Projekt nicht");
    t.klick("Übernehmen");
    let z = &t.angaben().verbund.ziele["AL-03"];
    assert_eq!(z.ziel.titel(), "Anschluss Kanal Süd");
    t.finden("30,00 m² · 0,60 l/s · 1,208 m³");
    t.klick("Rückgängig");
    assert_eq!(*t.angaben(), start);
}
