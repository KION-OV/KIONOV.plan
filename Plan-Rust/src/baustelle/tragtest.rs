//! STR-01 · Liste der Tragangaben unter „Baustelle → Fachmodule → KIONOV.struct“
//! am tatsächlichen Einstieg. Das Auftragsregister wird nicht geöffnet.
use super::{planauftrag::APPS, *};

struct Tisch {
    c: Context,
    p: Box<Plan>,
    size: Vec2,
}
impl Tisch {
    /// Baustelle mit Reiter „Fachmodule“ und KIONOV.struct.
    fn neu(size: Vec2) -> Self {
        let c = Context::default();
        let q = crate::tragangaben::tests::rohbau();
        let mut p = Box::new(Plan::new(&c));
        p.load_project(q.doc.clone(), q.book.clone(), "STR-01 Prüfhaus");
        p.entry.open = false;
        p.open_field();
        p.field.tab = 3;
        p.field.module.app = APPS.iter().position(|a| a.0 == "struct").unwrap();
        Self { c, p, size }
    }
    fn bild(&mut self, events: Vec<Event>) -> FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events,
            focused: true,
            ..Default::default()
        };
        let p = &mut self.p;
        self.c.run(input, |c| p.ui(c))
    }
    /// Erster vollständig sichtbarer Text.
    fn sichtbar(&mut self, text: &str) -> Option<Pos2> {
        // Das Rollen läuft über mehrere Bilder nach.
        for _ in 0..14 {
            self.bild(vec![]);
        }
        let feld = Rect::from_min_size(Pos2::ZERO, self.size);
        self.bild(vec![]).shapes.iter().find_map(|s| {
            let Shape::Text(t) = &s.shape else {
                return None;
            };
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == text
                && s.clip_rect.expand(1.).contains_rect(r)
                && feld.contains_rect(r))
            .then_some(r.center())
        })
    }
    /// Rollt den Bereich nach unten, bis der Text zu sehen ist.
    fn ort(&mut self, text: &str) -> Pos2 {
        for _ in 0..60 {
            if let Some(q) = self.sichtbar(text) {
                return q;
            }
            let mitte = Pos2::new(self.size.x * 0.5, self.size.y * 0.5);
            self.bild(vec![
                Event::PointerMoved(mitte),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., -60.),
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        panic!("Nicht erreichbar bei {:?} · {text}", self.size)
    }
    fn klick(&mut self, text: &str) {
        let pos = self.ort(text);
        self.bild(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.bild(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.bild(vec![]);
    }
}

/// Zahl, Sprung, Auswahl und Übernehmen bleiben in allen Breiten erreichbar.
#[test]
fn liste_passt_in_alle_breiten() {
    for size in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut t = Tisch::neu(size);
        // Zehn Wände, unterste Platte, Decke über EG und Dachplatte.
        t.ort("13 ungeklärt · 0 tragend · 0 nicht tragend");
        t.ort("Zeigen");
        t.klick("Alle gezeigten wählen");
        t.ort("Angabe für 13 Bauteile");
        t.ort("Tragangaben übernehmen");
        assert!(t.p.field.error.is_empty());
        assert!(t.p.book.tragangaben.is_empty(), "Auswahl ändert nichts");
    }
}

/// Angabe für alle Bauteile, Rücknahme als ein Schritt.
#[test]
fn angabe_aus_der_liste_uebernehmen() {
    let mut t = Tisch::neu(vec2(1440., 900.));
    t.klick("Alle gezeigten wählen");
    t.klick("tragend");
    for (feld, wert) in [
        ("Quelle, z. B. Tragwerksplan", "Statik"),
        ("Stand, z. B. Index B oder Datum", "Index B"),
    ] {
        t.klick(feld);
        t.bild(vec![Event::Text(wert.into())]);
    }
    t.ort("Nachher: 0 ungeklärt · 13 tragend · 0 nicht tragend");
    assert!(t.p.book.tragangaben.is_empty(), "Vorschau ändert nichts");
    t.klick("Tragangaben übernehmen");
    assert_eq!(t.p.book.tragangaben.liste.len(), 13);
    assert!(t.p.field.open && t.p.field.error.is_empty());
    t.p.history(false);
    assert!(t.p.book.tragangaben.is_empty());
}

/// „Zeigen“ führt zum Bauteil. Danach geht es in derselben Liste weiter.
#[test]
fn sprung_und_zurueck_zur_liste() {
    let mut t = Tisch::neu(vec2(1440., 900.));
    t.klick("Zeigen");
    assert!(!t.p.field.open);
    assert_eq!(t.p.sel, Some(1), "Erste Zeile ist Wand 1");
    t.p.open_field();
    assert!(t.p.field.open);
    assert_eq!(t.p.field.tab, 3);
    assert_eq!(APPS[t.p.field.module.app].0, "struct");
    // Ohne vorherigen Sprung beginnt der Bereich wie bisher von vorn.
    t.p.field.open = false;
    t.p.open_field();
    assert_eq!(t.p.field.tab, 0);
}
