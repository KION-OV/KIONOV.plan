//! Arbeitsbereich „Bestandslücken“ in vier Fensterbreiten und der Sprung zum
//! Bauteil.
use super::*;
use crate::laserscan::Frame;
use eframe::egui::{vec2, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};

struct Tisch {
    p: Box<Plan>,
    c: Context,
    groesse: Vec2,
    zeit: f64,
}
impl Tisch {
    /// Wand 101 ist gemessen und widerspricht dem Plan.
    fn neu(groesse: Vec2) -> Self {
        let mut vorlage = plan();
        messen(&mut vorlage, messung(WAND, Merkmal::Wandstaerke, 300., 2.));
        messen(&mut vorlage, messung(NACHBAR, Merkmal::Hoehe, 2900., 5.));
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.load_project(vorlage.doc.clone(), vorlage.book.clone(), "Fenster");
        let mut t = Self {
            p,
            c,
            groesse,
            zeit: 0.,
        };
        t.bild(vec![]);
        t
    }
    fn bild(&mut self, events: Vec<Event>) -> Vec<(String, Rect, Rect)> {
        self.zeit += 1. / 30.;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.groesse)),
            time: Some(self.zeit),
            events,
            focused: true,
            ..Default::default()
        };
        let p = &mut self.p;
        self.c
            .run(eingabe, |c| p.ui(c))
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    Rect::from_min_size(t.pos, t.galley.size()),
                    s.clip_rect,
                )),
                _ => None,
            })
            .collect()
    }
    /// Mitte eines vollständig sichtbaren Textes, der oberste zuerst.
    fn ort(&mut self, text: &str) -> Option<Pos2> {
        for _ in 0..4 {
            self.bild(vec![]);
        }
        let flaeche = Rect::from_min_size(Pos2::ZERO, self.groesse);
        self.bild(vec![])
            .iter()
            .rev()
            .find(|(t, r, clip)| {
                t == text && clip.expand(1.).contains_rect(*r) && flaeche.contains_rect(*r)
            })
            .map(|(_, r, _)| r.center())
    }
    fn klick(&mut self, text: &str) {
        let q = self
            .ort(text)
            .unwrap_or_else(|| panic!("Nicht sichtbar bei {:?}: {text}", self.groesse));
        self.bild(vec![Event::PointerMoved(q)]);
        for pressed in [true, false] {
            self.bild(vec![Event::PointerButton {
                pos: q,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.bild(vec![]);
    }
}

#[test]
fn alle_luecken_in_vier_breiten_mit_sprung_zum_bauteil() {
    for groesse in [
        vec2(1440., 900.),
        vec2(1280., 720.),
        vec2(1024., 620.),
        vec2(720., 640.),
    ] {
        let mut t = Tisch::neu(groesse);
        let modell = (t.p.doc.clone(), t.p.book.clone());
        t.p.bestandsluecken_oeffnen(None);
        for text in ["Bestandslücken", "Zum Plan", "Widerspruch"] {
            assert!(t.ort(text).is_some(), "{text} bei {groesse:?}");
        }
        // Zuerst die Wand, deren Messung auch zwei Laibungen klärt.
        assert!(t.ort("Wand #101 · Wandstärke").is_some(), "{groesse:?}");
        if t.ort("Im Plan zeigen").is_none() {
            assert_eq!(groesse.x, 720.);
            t.klick("Details");
        }
        t.klick("Im Plan zeigen");
        assert!(!t.p.bestandsluecken.open, "{groesse:?}");
        assert_eq!(t.p.sel, Some(WAND));
        assert_eq!((&t.p.doc, &t.p.book), (&modell.0, &modell.1));

        // Zurück in der Übersicht steht dieselbe Lücke wieder an.
        t.p.bestandsluecken_oeffnen(None);
        t.klick("Zum Plan");
        assert!(!t.p.bestandsluecken.open);
    }
}

#[test]
fn sprung_wechselt_das_geschoss() {
    let (d, b) = crate::wohnhaus::project().unwrap();
    let c = Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.load_project(d, b, "Wohnhaus");
    let ziel = p.book.level(122);
    let anderes = (0..p.book.house.as_ref().unwrap().levels.len())
        .find(|i| *i != ziel)
        .unwrap();
    assert!(p.switch_floor(anderes));
    assert!(p.stelle_zeigen(&c, &Stelle::neu(122, Merkmal::Laenge)));
    assert_eq!((p.book.index(), p.sel), (ziel, Some(122)));
    // Ein gelöschtes Bauteil lässt sich nicht zeigen.
    assert!(!p.stelle_zeigen(&c, &Stelle::neu(99_999, Merkmal::Laenge)));
}

/// Von Hand: Lage (1 | 2) ohne Drehung, die Achse läuft im Scan von 0 bis
/// 2,60 m bei y = 1 m. Im Plan zeigt y nach unten, die Mitte ist (2,30 | 1).
#[test]
fn sprung_zu_kandidaten_mit_und_ohne_lage() {
    let c = Context::default();
    let mut p = super::bauteile::mit_kandidaten();
    let s = Stelle::am_kandidaten(1, Merkmal::Einordnung);
    assert!(p.stelle_zeigen(&c, &s));
    assert!(p.center.dist(Pt::new(2.3, 1.)) < 1e-9);
    assert!(!p.scans.open);

    p.book.kandidaten.eintraege.get_mut(&1).unwrap().bezug = Frame::Station;
    assert!(p.stelle_zeigen(&c, &s));
    assert!(p.scans.open);
    let fehlt = Stelle::am_kandidaten(77, Merkmal::Einordnung);
    assert!(!p.stelle_zeigen(&c, &fehlt));
}
