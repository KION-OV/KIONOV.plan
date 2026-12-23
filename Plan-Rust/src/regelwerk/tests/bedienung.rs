//! Arbeitsbereich „Regelprofile“ mit echten Eingabeereignissen im ganzen Fenster.
use super::*;
use eframe::egui::{
    vec2, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
};

struct Tisch {
    p: Box<Plan>,
    c: Context,
    groesse: Vec2,
    zeit: f64,
}
impl Tisch {
    fn neu(groesse: Vec2) -> Self {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.replace(crate::beispiel::haus(), "EUR-03");
        p.open_regeln();
        let mut t = Self {
            p,
            c,
            groesse,
            zeit: 0.,
        };
        t.ruhe();
        t
    }
    fn bild(&mut self, events: Vec<Event>) -> FullOutput {
        self.zeit += 1. / 30.;
        self.c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.groesse)),
                time: Some(self.zeit),
                events,
                focused: true,
                ..Default::default()
            },
            |c| self.p.ui(c),
        )
    }
    fn ruhe(&mut self) {
        for _ in 0..6 {
            self.bild(vec![]);
        }
    }
    /// Mitte des zuletzt gezeichneten, vollständig sichtbaren Texts.
    fn ort(&mut self, text: &str) -> Option<Pos2> {
        let schirm = Rect::from_min_size(Pos2::ZERO, self.groesse);
        let out = self.bild(vec![]);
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
    fn sichtbar(&mut self, text: &str) {
        let g = self.groesse;
        assert!(self.ort(text).is_some(), "Nicht sichtbar bei {g:?}: {text}");
    }
    fn klick(&mut self, text: &str) {
        let g = self.groesse;
        let q = self
            .ort(text)
            .unwrap_or_else(|| panic!("Nicht sichtbar bei {g:?}: {text}"));
        self.bild(vec![Event::PointerMoved(q)]);
        for pressed in [true, false] {
            self.bild(vec![Event::PointerButton {
                pos: q,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.ruhe();
    }
    fn esc(&mut self) {
        for pressed in [true, false] {
            self.bild(vec![Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.ruhe();
    }
}

#[test]
fn sperrgruende_sind_in_jeder_fenstergroesse_sichtbar() {
    for groesse in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut t = Tisch::neu(groesse);
        let mut liste: Vec<Vorgang> = beispiele::profile().into_iter().map(aufnehmen).collect();
        liste.push(Vorgang::Bezug {
            bezug: beispiele::bezug(),
        });
        t.p.regelwerk_ausfuehren(&liste).unwrap();
        t.ruhe();
        assert_eq!(t.p.active_zone(), "projekt");
        // Das erste Profil der Liste hat eine offene Lizenz.
        for text in [
            "Regelprofile",
            "Noch kein Regelstand eingefroren",
            "Fachliche Freigabe gesperrt · 2 Gründe",
            "Lizenz ist ungeklärt.",
        ] {
            t.sichtbar(text);
        }
    }
}

#[test]
fn laden_waehlen_einfrieren_und_gesperrte_freigabe() {
    let mut t = Tisch::neu(vec2(1440., 900.));
    t.klick("Beispielprofile laden");
    assert_eq!(t.p.book.regelwerk.profile.len(), beispiele::profile().len());
    assert_eq!(t.p.book.regelwerk.bezug, beispiele::bezug());
    // Ohne Auswahl ist Einfrieren gesperrt und der Grund steht daneben.
    t.sichtbar("Zuerst mindestens ein Profil für das Projekt wählen.");
    t.klick("Regelstand einfrieren …");
    assert!(t.p.regeln.formular.is_none());

    t.klick("Für das Projekt wählen");
    assert_eq!(t.p.book.regelwerk.auswahl.len(), 1);
    t.klick("Regelstand einfrieren …");
    assert!(t.p.regeln.formular.is_some() && !t.p.regeln.pending());
    if let Some(Vorgang::Einfrieren { datum, durch, .. }) = &mut t.p.regeln.formular {
        *datum = "2026-12-02".into();
        *durch = Akteur::Person {
            name: "Erika Muster".into(),
        };
    }
    assert!(t.p.regeln.pending());
    t.ruhe();
    // Der zuletzt gezeichnete gleichlautende Text ist die Schaltfläche.
    t.klick("Regelstand einfrieren");
    assert_eq!(t.p.book.regelwerk.staende.len(), 1);
    assert!(!t.p.regeln.pending());

    t.sichtbar("Gesperrt. Die Gründe stehen oben.");
    t.klick("Fachlich freigeben …");
    assert!(t.p.regeln.formular.is_none());
    assert!(t.p.book.regelwerk.freigegeben().is_none());
}

#[test]
fn offene_eingabe_haelt_den_bereich_fest() {
    let mut t = Tisch::neu(vec2(1280., 720.));
    t.klick("Ändern …");
    t.esc();
    assert!(!t.p.regeln.open, "Unveränderte Eingaben halten nicht auf");
    t.p.open_regeln();
    t.ruhe();
    t.klick("Ändern …");
    if let Some(Vorgang::Bezug { bezug }) = &mut t.p.regeln.formular {
        bezug.gebiet.land = "XA".into();
    }
    t.ruhe();
    t.esc();
    assert!(t.p.regeln.open && t.p.regeln.pending());
    t.sichtbar("Eingaben verwerfen?");
    t.klick("Verwerfen");
    assert!(t.p.regeln.open && !t.p.regeln.pending());
    assert!(t.p.book.regelwerk.is_empty());
    t.esc();
    assert!(!t.p.regeln.open);
}
