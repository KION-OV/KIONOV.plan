//! Bedienung des Fensters „Trinkwassernetz“.
//! Punkte und Strecken wie im Prüfnetz, alle Werte synthetisch.
use super::modell::{eingaben, plan_in};
use super::*;
use crate::app::Plan;
use crate::trinkwasser::fenster::{Reiter, Tat};
use eframe::egui::*;

pub(crate) const GROSS: Vec2 = Vec2::new(1440., 900.);

pub(crate) struct Tisch {
    c: Context,
    pub p: Box<Plan>,
    groesse: Vec2,
    zeit: f64,
}
impl Tisch {
    pub fn neu(groesse: Vec2) -> Self {
        let c = Context::default();
        let p = plan_in(&c);
        Self {
            c,
            p,
            groesse,
            zeit: 0.,
        }
    }
    pub fn bild(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        self.zeit += 0.1;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.groesse)),
            time: Some(self.zeit),
            events,
            modifiers,
            focused: true,
            ..Default::default()
        };
        self.c.run(eingabe, |c| self.p.ui(c))
    }
    /// Mitten aller vollständig sichtbaren Texte, von oben nach unten.
    pub fn orte(&mut self, text: &str) -> Vec<Pos2> {
        for _ in 0..4 {
            self.bild(vec![], Modifiers::NONE);
        }
        let flaeche = Rect::from_min_size(Pos2::ZERO, self.groesse);
        let out = self.bild(vec![], Modifiers::NONE);
        let mut orte: Vec<Pos2> = out
            .shapes
            .iter()
            .filter_map(|s| {
                let Shape::Text(t) = &s.shape else {
                    return None;
                };
                let r = Rect::from_min_size(t.pos, t.galley.size());
                (t.galley.text() == text
                    && s.clip_rect.expand(1.).contains_rect(r)
                    && flaeche.contains_rect(r))
                .then_some(r.center())
            })
            .collect();
        orte.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        orte
    }
    pub fn sieht(&mut self, text: &str) -> bool {
        !self.orte(text).is_empty()
    }
    /// Der oberste Treffer zählt.
    pub fn klick(&mut self, text: &str) {
        let orte = self.orte(text);
        let pos = *orte
            .first()
            .unwrap_or_else(|| panic!("Nicht sichtbar bei {:?} · {text}", self.groesse));
        self.bild(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.bild(vec![], Modifiers::NONE);
    }
    /// Feld über seinen Platzhalter anklicken und füllen.
    pub fn fuelle(&mut self, platzhalter: &str, text: &str) {
        self.klick(platzhalter);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
    }
    pub fn taste(&mut self, key: Key, strg: bool) {
        let modifiers = Modifiers {
            ctrl: strg,
            command: strg,
            ..Default::default()
        };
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
    }
    pub fn vorschlag(&mut self, liste: &[Vorgang]) {
        let json = serde_json::to_string(liste).unwrap();
        self.p.trinkwasser_vorschlag(&json).unwrap();
    }
    /// Netz mit einem Ring über die Entnahmestellen „nah“ und „fern“.
    pub fn ring(&mut self) -> u32 {
        let mut b = self.p.book.clone();
        let id = b.network.probe_verbinden(NAH, FERN, &self.p.book);
        let d = self.p.doc.clone();
        self.p.try_commit_all(d, b, false).unwrap();
        id
    }
    /// Nur die Anzeige im Grundriss, 20 Bildpunkte je Meter.
    pub fn grundriss(&self) -> Vec<Shape> {
        self.male(|p, maler| p.trinkwasser_zeichnen(maler, NULL, 20.))
    }
    pub fn male(&self, zeichne: impl Fn(&Plan, &Painter)) -> Vec<Shape> {
        let out = self.c.run(RawInput::default(), |c| {
            zeichne(&self.p, &c.layer_painter(LayerId::background()));
        });
        out.shapes.into_iter().map(|s| s.shape).collect()
    }
}

/// Lage von Punkt 1 im Bild.
pub(crate) const NULL: Pos2 = Pos2::new(20., 300.);

#[test]
fn zahlen_mit_komma_und_ohne_mehrdeutigen_punkt() {
    use crate::trinkwasser::felder::{eingabetext, lesen};
    assert_eq!(lesen(" 42,5 ", "Wert").unwrap(), 42.5);
    assert_eq!(lesen("1200", "Wert").unwrap(), 1200.);
    for t in ["", "1.200", "42.5", "abc", "NaN", "inf", "1,2,3"] {
        assert!(lesen(t, "Wert").is_err(), "{t}");
    }
    for v in [0.1, 204.557_682_527_9, 400., 1e6] {
        assert_eq!(lesen(&eingabetext(v), "Wert").unwrap(), v);
    }
}

#[test]
fn befehlssuche_oeffnet_das_fenster_ueber_dem_grundriss() {
    let mut t = Tisch::neu(GROSS);
    assert!(!t.p.trinkwasser.offen && !t.p.trinkwasser.pending());
    t.p.perspective = true;
    t.bild(vec![], Modifiers::NONE);
    t.taste(Key::K, true);
    t.bild(vec![Event::Text("Trinkwassernetz".into())], Modifiers::NONE);
    assert!(t.sieht("Trinkwassernetz"));
    t.taste(Key::Enter, false);
    assert!(t.p.trinkwasser.offen && !t.p.perspective);
    for text in ["Trinkwasser 01", "Teilstrecken", "Versorgung"] {
        assert!(t.sieht(text), "{text}");
    }
}

#[test]
fn leitungsnetze_fuehren_zum_fenster_und_zurueck() {
    let mut t = Tisch::neu(GROSS);
    t.p.open_network();
    t.klick("Trinkwassernetz");
    assert!(t.p.trinkwasser.offen && !t.p.network.open);
    assert!(t.sieht("Teilstrecken"));
    t.p.trinkwasser_tat(Tat::Netz(Some(FERN)));
    assert!(t.p.network.open && !t.p.trinkwasser.offen);
}

#[test]
fn projekt_ohne_netz_erklaert_den_naechsten_schritt() {
    let mut t = Tisch::neu(GROSS);
    let mut b = t.p.book.clone();
    b.network = Default::default();
    let d = t.p.doc.clone();
    t.p.try_commit_all(d, b, false).unwrap();
    t.p.trinkwasser_oeffnen();
    assert!(t.sieht("Noch kein Trinkwassernetz"));
    t.klick("Leitungsnetze öffnen");
    assert!(t.p.network.open);
}

/// Von der leeren Maske über die Vorschau bis zur Rücknahme mit Strg+Z.
#[test]
fn versorgungsdruck_eingeben_uebernehmen_und_zuruecknehmen() {
    let mut t = Tisch::neu(GROSS);
    let vorher = t.p.book.clone();
    t.p.trinkwasser_oeffnen();
    t.klick("Versorgung");
    t.fuelle("offen", "400");
    // Ohne Quelle entsteht kein Vorgang.
    t.klick("Vormerken");
    let f = &t.p.trinkwasser;
    assert!(f.entwurf.is_empty());
    assert!(f.felder.fehler.as_ref().unwrap().contains("Quelle"));

    for wert in [None, Some("1000")] {
        if let Some(w) = wert {
            t.fuelle("offen", w);
        }
        t.fuelle("etwa Datenblatt", "Synthetischer Prüffall");
        t.fuelle("Stand", "2026-12-23");
    }
    t.klick("Vormerken");
    assert_eq!(t.p.trinkwasser.felder.fehler, None);
    assert_eq!(
        t.p.trinkwasser.entwurf,
        [Vorgang::Versorgung {
            strang: 1,
            druck: angabe(400_000.),
            dichte: angabe(1000.),
        }]
    );
    // Vorschau: Der Plan ist unverändert, ungesicherte Arbeit ist gemeldet.
    assert_eq!(t.p.book, vorher);
    assert!(t.p.trinkwasser.pending());
    assert!(t.sieht("Vorschau · noch nicht übernommen"));

    t.klick("Übernehmen");
    assert!(!t.p.trinkwasser.pending());
    let s = &t.p.book.trinkwasser.straenge[&1];
    assert_eq!(s.druck, Some(angabe(400_000.)));
    assert!(!t.sieht("Vorschau · noch nicht übernommen"));
    t.taste(Key::Z, true);
    assert!(t.p.book.trinkwasser.is_empty());
}

#[test]
fn verwerfen_laesst_den_plan_unveraendert() {
    let mut t = Tisch::neu(GROSS);
    let vorher = t.p.book.clone();
    t.vorschlag(&eingaben());
    assert!(t.sieht("Alle Eingaben belegt"));
    t.klick("Verwerfen");
    assert!(!t.p.trinkwasser.pending());
    assert_eq!(t.p.book, vorher);
    assert!(!t.sieht("Alle Eingaben belegt"));
    assert!(t.p.trinkwasser_vorschlag("[]").is_err());
    assert!(t.p.trinkwasser_vorschlag("{").is_err());
}

/// Offene Eingaben gehen beim Wechsel der Ansicht nicht verloren.
#[test]
fn wechsel_wartet_auf_offene_eingaben() {
    let mut t = Tisch::neu(GROSS);
    t.p.trinkwasser_oeffnen();
    t.klick("Versorgung");
    t.fuelle("offen", "350");
    t.klick("Rohre");
    assert_eq!(t.p.trinkwasser.reiter, Reiter::Versorgung);
    assert_eq!(t.p.trinkwasser.felder.inhalt.druck.wert, "350");
    assert!(t.p.trinkwasser.pending());
    t.klick("Zurücksetzen");
    t.klick("Rohre");
    assert_eq!(t.p.trinkwasser.reiter, Reiter::Rohre);
    assert!(!t.p.trinkwasser.pending());
}

/// Durchfluss und Quelle ändern sich gemeinsam, auch im Leitungsnetz.
#[test]
fn durchfluss_aendert_leitungsnetz_und_beleg_in_einem_schritt() {
    let mut t = Tisch::neu(GROSS);
    t.p.trinkwasser_ausfuehren(&eingaben()).unwrap();
    let vorher = t.p.book.clone();
    t.p.trinkwasser_oeffnen();
    t.klick("Entnahmestellen");
    t.p.trinkwasser_tat(Tat::Entnahme(Some(NAH)));
    t.bild(vec![], Modifiers::NONE);
    let i = &mut t.p.trinkwasser.felder.inhalt;
    assert_eq!(
        (i.menge.wert.as_str(), i.druck.wert.as_str()),
        ("360", "100")
    );
    i.menge.wert = "300".into();
    i.gleichzeitigkeit = "0,5".into();
    i.druck.wert = "120,5".into();
    t.klick("Vormerken");
    assert_eq!(
        t.p.trinkwasser.entwurf,
        [
            Vorgang::Durchfluss {
                strang: 1,
                entnahme: NAH,
                menge: 300.,
                gleichzeitigkeit: 0.5,
                quelle: quelle(),
            },
            Vorgang::Mindestdruck {
                strang: 1,
                entnahme: NAH,
                druck: angabe(120_500.),
            },
        ]
    );
    assert_eq!(t.p.book, vorher);
    t.klick("Übernehmen");
    assert_eq!(t.p.book.network.probe_gewicht(NAH), (Some(300.), 0.5));
    let a = auswerten(&t.p.doc, &t.p.book).remove(0);
    assert!(a.vollstaendig(), "{:?}", a.offen);
    t.p.history(false);
    assert_eq!(t.p.book.network, vorher.network);
    assert_eq!(t.p.book.trinkwasser, vorher.trinkwasser);
}

/// Neues Rohr, danach Rohr und Einzelwiderstand an einer Teilstrecke.
#[test]
fn kennlinie_und_einzelwiderstand_mit_quelle() {
    use crate::trinkwasser::felder::{Quellfelder, Teil};
    let mut t = Tisch::neu(GROSS);
    t.p.trinkwasser_oeffnen();
    t.klick("Rohre");
    let i = &mut t.p.trinkwasser.felder.inhalt;
    i.kennung = "P20".into();
    i.bezeichnung = "Prüfrohr".into();
    i.innen = "16".into();
    i.linie = [["0", "0"], ["1440", "2500"], ["", ""]]
        .map(|p| p.map(String::from))
        .to_vec();
    i.quelle = Quellfelder::von(&quelle());
    t.klick("Vormerken");
    assert_eq!(t.p.trinkwasser.felder.fehler, None);
    assert_eq!(t.p.trinkwasser.rohr.as_deref(), Some("P20"));

    t.klick("Teilstrecken");
    t.p.trinkwasser_tat(Tat::Strecke(7));
    t.bild(vec![], Modifiers::NONE);
    let i = &mut t.p.trinkwasser.felder.inhalt;
    i.rohr = Some("P20".into());
    i.widerstaende.push(Teil {
        bezeichnung: "Bogen".into(),
        werte: ["2,5".into(), "3".into()],
        quelle: Default::default(),
    });
    // Der Beiwert ohne Quelle wird abgelehnt.
    t.klick("Vormerken");
    assert_eq!(t.p.trinkwasser.entwurf.len(), 1);
    t.klick("Letzte Quelle");
    t.klick("Vormerken");
    assert_eq!(t.p.trinkwasser.felder.fehler, None);
    assert_eq!(t.p.trinkwasser.entwurf.len(), 2);
    t.klick("Übernehmen");
    let k = &t.p.book.trinkwasser;
    assert_eq!(k.rohre["P20"].kennlinie.len(), 2);
    let s = &k.straenge[&1].strecken[&7];
    assert_eq!(s.rohr.as_deref(), Some("P20"));
    assert_eq!(
        s.widerstaende,
        [Einzelwiderstand {
            bezeichnung: "Bogen".into(),
            zeta: 2.5,
            anzahl: 3,
            quelle: quelle(),
        }]
    );
}
