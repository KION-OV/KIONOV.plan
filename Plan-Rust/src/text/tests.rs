//! CAD-14 · Text setzen, ändern, beschriften, zurücknehmen, speichern und
//! drucken. Der Bedientest schickt echte Tasten-, Maus- und Texteingaben
//! durch die ganze Oberfläche.
use super::*;
use crate::{
    app::Plan,
    kern::{Item, Op},
    planblatt::Mark,
};
use eframe::egui::{vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

const UMLAUTE: &str = "Küche Ä Ö Ü ß\nCaffè perché più città";

fn wand(id: u32, a: Pt, b: Pt, dicke: f64) -> Item {
    Item {
        id,
        kind: Kind::Wall,
        a,
        b,
        thick: dicke,
        height: 2.6,
        ..Default::default()
    }
}
/// Raum 4 × 3 m aus vier Wänden. Wand 1 liegt oben.
fn raum() -> Doc {
    let p = [Pt::new(0., 0.), Pt::new(4., 0.), Pt::new(4., 3.), Pt::new(0., 3.)];
    Doc {
        items: (0..4).map(|i| wand(i as u32 + 1, p[i], p[(i + 1) % 4], 0.3)).collect(),
    }
}
fn plan() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.replace(raum(), "Text");
    p
}
fn frei(pos: Pt, inhalt: &str) -> Text {
    Text::neu(0, pos, inhalt, Stil::default())
}

#[test]
fn text_setzen_aendern_mit_umlauten_und_akzenten() {
    let mut p = plan();
    let id = Auftrag::Setzen { text: frei(Pt::new(1., 1.), "Bad") }.ausfuehren(&mut p).unwrap();
    assert_eq!(id, 1);
    let mut t = p.book.texte.get(id).unwrap().clone();
    t.inhalt = UMLAUTE.into();
    t.ausrichtung = Ausrichtung::Mitte;
    t.rahmen = true;
    Auftrag::Aendern { id, text: t }.ausfuehren(&mut p).unwrap();
    let t = p.book.texte.get(id).unwrap();
    assert_eq!(t.inhalt, UMLAUTE);
    assert_eq!(satz(&t.inhalt, t.groesse, t.ausrichtung).zeilen.len(), 2);
    // Helvetica in der PDF-Ausgabe kennt alle Zeichen.
    assert_eq!(zeichnen::pdf_text(UMLAUTE), UMLAUTE);
    assert_eq!(zeichnen::pdf_text("Ω≥"), "??");
    // Leerer Freitext und unsinnige Größe werden abgelehnt, nichts ändert sich.
    let vorher = p.book.texte.clone();
    assert!(Auftrag::Setzen { text: frei(Pt::new(0., 0.), "  ") }.ausfuehren(&mut p).is_err());
    let mut gross = frei(Pt::new(0., 0.), "x");
    gross.groesse = 80.;
    assert!(Auftrag::Setzen { text: gross }.ausfuehren(&mut p).is_err());
    assert_eq!(p.book.texte, vorher);
}

#[test]
fn papiergroesse_bleibt_in_zwei_massstaeben_gleich() {
    let mut p = plan();
    Auftrag::Setzen { text: frei(Pt::new(2., 1.5), "Wohnen") }.ausfuehren(&mut p).unwrap();
    let mut hoehen = vec![];
    for m in [50u32, 100] {
        let mut book = p.book.clone();
        book.meta.scale = m;
        let t = book.texte.get(1).unwrap();
        let g = zeichnen::geometrie(t, &lage(&p.doc, &book, t), m);
        hoehen.push(g.hoehe);
        let d = crate::planblatt::grundriss(&p.doc, &book, &book.meta, 0).unwrap();
        let marke = d
            .marks
            .iter()
            .find_map(|k| match k {
                Mark::Text(_, s, fs, ..) if s == "Wohnen" => Some(*fs),
                _ => None,
            })
            .expect("Text fehlt in der Planausgabe");
        assert!((marke - 3.5).abs() < 1e-6, "Papiergröße bei 1:{m}: {marke}");
    }
    // Im Modell ist der Text bei 1:100 doppelt so groß wie bei 1:50.
    assert!((hoehen[0] - 0.175).abs() < 1e-9);
    assert!((hoehen[1] - 0.35).abs() < 1e-9);
    // Das PDF entsteht mit Umlauten und Akzenten.
    let mut t = p.book.texte.get(1).unwrap().clone();
    t.inhalt = UMLAUTE.into();
    Auftrag::Aendern { id: 1, text: t }.ausfuehren(&mut p).unwrap();
    let pdf = crate::planblatt::pdf(&p.doc, &p.book, &p.book.meta).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
}

#[test]
fn etikett_folgt_wanddicke_und_lage() {
    let mut p = plan();
    let mut t = frei(Pt::new(0.5, -0.8), "");
    t.bezug = Some(Bezug::Bauteil { id: 1 });
    t.hinweis = Some(Pt::default());
    t.inhalt = aufloesen(&p.doc, &p.book, 0, Bezug::Bauteil { id: 1 }).unwrap().1;
    let id = Auftrag::Setzen { text: t }.ausfuehren(&mut p).unwrap();
    let l = lage(&p.doc, &p.book, p.book.texte.get(id).unwrap());
    assert!(l.inhalt.contains("d = 30 cm"), "{}", l.inhalt);
    assert_eq!(l.pos, Pt::new(2.5, -0.8));
    // Wanddicke ändern: Beschriftung aktualisiert sich ohne eigenen Schritt.
    let mut w = p.doc.items[0].clone();
    w.thick = 0.365;
    assert!(p.execute(&[Op::Set { item: w }]));
    let l = lage(&p.doc, &p.book, p.book.texte.get(id).unwrap());
    assert!(l.inhalt.contains("d = 36,5 cm"), "{}", l.inhalt);
    // Wand verschieben: Der Versatz zur Wand bleibt erhalten.
    assert!(p.execute(&[Op::Move { id: 1, dx: 0., dy: -0.5 }]));
    let l = lage(&p.doc, &p.book, p.book.texte.get(id).unwrap());
    assert!((l.pos.y - (-1.3)).abs() < 1e-9, "{:?}", l.pos);
    assert!((l.hinweis.unwrap().y - (-0.5)).abs() < 1e-9);
    // Gelöschte Wand: Die Beschriftung bleibt sichtbar und meldet sich.
    assert!(p.execute(&[Op::Delete { id: 1 }]));
    let l = lage(&p.doc, &p.book, p.book.texte.get(id).unwrap());
    assert!(l.verwaist && l.inhalt.ends_with("(?)"));
}

#[test]
fn raumbeschriftung_zeigt_flaeche() {
    let p = plan();
    let (anker, text) = aufloesen(&p.doc, &p.book, 0, Bezug::Raum { punkt: Pt::new(2., 1.5) }).unwrap();
    assert!(text.contains("m²"), "{text}");
    assert!(anker.dist(Pt::new(2., 1.5)) < 0.2);
    assert!(aufloesen(&p.doc, &p.book, 0, Bezug::Raum { punkt: Pt::new(9., 9.) }).is_none());
}

#[test]
fn verschieben_drehen_kopieren_loeschen_und_ruecknahme() {
    let mut p = plan();
    let id = Auftrag::Setzen { text: frei(Pt::new(1., 1.), "Flur") }.ausfuehren(&mut p).unwrap();
    let gesetzt = p.book.texte.clone();
    Auftrag::Verschieben { id, um: Pt::new(0.5, 0.) }.ausfuehren(&mut p).unwrap();
    Auftrag::Drehen { id, grad: 450. }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.texte.get(id).unwrap().drehung, 90.);
    let kopie = Auftrag::Kopieren { id, um: Pt::new(0., 1.) }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.texte.get(kopie).unwrap().pos, Pt::new(1.5, 2.));
    // Treffer im gedrehten Rahmen: senkrecht über dem Bezugspunkt.
    let t = p.book.texte.get(id).unwrap();
    let l = lage(&p.doc, &p.book, t);
    assert!(trifft(t, &l, 50, Pt::new(1.5, 0.9), 0.));
    assert!(!trifft(t, &l, 50, Pt::new(1.9, 1.), 0.));
    Auftrag::Loeschen { id }.ausfuehren(&mut p).unwrap();
    assert!(p.book.texte.get(id).is_none());
    for _ in 0..4 {
        p.history(false);
    }
    assert_eq!(p.book.texte, gesetzt);
    p.history(false);
    assert!(p.book.texte.is_empty());
    p.history(true);
    assert_eq!(p.book.texte, gesetzt);
}

#[test]
fn agent_nutzt_dieselben_auftraege() {
    let mut p = plan();
    let a: Auftrag = serde_json::from_str(
        r#"{"op":"setzen","text":{"ebene":0,"pos":{"x":1,"y":2},"inhalt":"Abstellraum","groesse":5,"ausrichtung":"mitte","rahmen":true}}"#,
    )
    .unwrap();
    let id = a.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.texte.get(id).unwrap().groesse, 5.);
    assert!(serde_json::from_str::<Auftrag>(r#"{"op":"loeschen","id":1,"extra":2}"#).is_err());
}

#[test]
fn speichern_und_wiederoeffnen() {
    let mut p = plan();
    assert!(!serde_json::to_string(&p.book).unwrap().contains("texte"), "Altprojekte bleiben unverändert");
    let mut t = frei(Pt::new(1., 1.), UMLAUTE);
    t.drehung = 30.;
    t.hinweis = Some(Pt::new(0.2, 0.2));
    Auftrag::Setzen { text: t }.ausfuehren(&mut p).unwrap();
    let mut e = frei(Pt::new(0., -1.), "");
    e.bezug = Some(Bezug::Bauteil { id: 2 });
    e.inhalt = "Wand".into();
    Auftrag::Setzen { text: e }.ausfuehren(&mut p).unwrap();
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let geladen = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    let (_, book, _) = geladen.unwrap();
    assert_eq!(book.texte, p.book.texte);
}

/// Oberfläche mit echten Eingaben.
struct Pult {
    c: Context,
    p: Plan,
    zeit: f64,
    mods: Modifiers,
}
impl Pult {
    fn neu() -> Self {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.replace(raum(), "Text");
        let mut d = Self { c, p, zeit: 0., mods: Modifiers::NONE };
        for _ in 0..3 {
            d.lauf(vec![]);
        }
        d
    }
    fn lauf(&mut self, events: Vec<Event>) {
        self.zeit += 1. / 30.;
        let _ = self.c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
                time: Some(self.zeit),
                focused: true,
                modifiers: self.mods,
                events,
                ..Default::default()
            },
            |c| self.p.ui(c),
        );
    }
    fn bild(&self, q: Pt) -> Pos2 {
        let s = self.p.scale;
        let o = self.p.area.center() - vec2(self.p.center.x as f32, self.p.center.y as f32) * s;
        o + vec2(q.x as f32, q.y as f32) * s
    }
    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        self.mods = modifiers;
        for pressed in [true, false] {
            self.lauf(vec![Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers }]);
        }
        self.mods = Modifiers::NONE;
        self.lauf(vec![]);
    }
    fn tippen(&mut self, t: &str) {
        self.lauf(vec![Event::Text(t.into())]);
    }
    fn klick(&mut self, q: Pt) {
        let pos = self.bild(q);
        self.lauf(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.lauf(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.lauf(vec![]);
    }
    fn doppelklick(&mut self, q: Pt) {
        // Ein Klick innerhalb von 0,6 s davor macht daraus einen Dreifachklick.
        for _ in 0..30 {
            self.lauf(vec![]);
        }
        let pos = self.bild(q);
        self.lauf(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false, true, false] {
            self.lauf(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.lauf(vec![]);
    }
    fn ziehen(&mut self, von: Pt, nach: Pt) {
        let (a, b) = (self.bild(von), self.bild(nach));
        self.lauf(vec![Event::PointerMoved(a)]);
        self.lauf(vec![Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        for k in 1..=6 {
            self.lauf(vec![Event::PointerMoved(a + (b - a) * k as f32 / 6.)]);
        }
        self.lauf(vec![Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
        self.lauf(vec![]);
    }
}

#[test]
fn bedientest_taste_klick_tippen_enter_doppelklick_ziehen_ruecknahme() {
    let mut d = Pult::neu();
    // Taste X startet das Textwerkzeug.
    d.taste(Key::X, Modifiers::NONE);
    assert!(d.p.text_aktiv(), "Textwerkzeug nicht aktiv");
    assert!(d.p.werkzeug_aktiv(crate::rahmen::Werkzeug::Text));
    // Klick in den Raum öffnet den Inline-Editor, Tippen und Enter setzen den Text.
    d.klick(Pt::new(1., 1.5));
    assert!(d.p.text.editor.is_some(), "Kein Inline-Editor");
    d.tippen("Küche");
    d.taste(Key::Enter, Modifiers::SHIFT);
    d.tippen("Caffè");
    d.taste(Key::Enter, Modifiers::NONE);
    assert!(d.p.text.editor.is_none());
    assert_eq!(d.p.book.texte.liste.len(), 1);
    let (&id, t) = d.p.book.texte.liste.iter().next().unwrap();
    assert_eq!(t.inhalt, "Küche\nCaffè");
    let pos = t.pos;
    // Esc verwirft einen begonnenen Text.
    d.klick(Pt::new(3., 2.5));
    d.tippen("weg");
    d.taste(Key::Escape, Modifiers::NONE);
    assert!(d.p.text.editor.is_none());
    assert_eq!(d.p.book.texte.liste.len(), 1);
    // Auswahlwerkzeug, Doppelklick auf den Text bearbeitet ihn inline.
    d.taste(Key::Escape, Modifiers::NONE);
    assert!(!d.p.text_aktiv());
    d.taste(Key::V, Modifiers::NONE);
    let mitte = pos + Pt::new(0.3, 0.);
    d.doppelklick(mitte);
    assert!(d.p.text.editor.as_ref().is_some_and(|e| e.id == Some(id)), "Doppelklick öffnet keinen Editor");
    d.tippen(" Süd");
    d.taste(Key::Enter, Modifiers::COMMAND);
    assert_eq!(d.p.book.texte.get(id).unwrap().inhalt, "Küche\nCaffè Süd");
    // Ziehen verschiebt den Text als ein Schritt.
    d.ziehen(mitte, mitte + Pt::new(1., 0.));
    let neu = d.p.book.texte.get(id).unwrap().pos;
    assert!((neu.x - pos.x - 1.).abs() < 0.11, "{pos:?} → {neu:?}");
    // Strg+Z nimmt Verschieben und Bearbeiten zurück.
    d.taste(Key::Z, Modifiers::COMMAND);
    assert_eq!(d.p.book.texte.get(id).unwrap().pos, pos);
    d.taste(Key::Z, Modifiers::COMMAND);
    assert_eq!(d.p.book.texte.get(id).unwrap().inhalt, "Küche\nCaffè");
    // Wahl und Entf löschen.
    d.klick(mitte);
    assert_eq!(d.p.text.gewaehlt, Some(id));
    d.taste(Key::Delete, Modifiers::NONE);
    assert!(d.p.book.texte.is_empty());
    d.taste(Key::Z, Modifiers::COMMAND);
    assert_eq!(d.p.book.texte.liste.len(), 1);
}

#[test]
fn bedientest_hinweis_und_beschriftung() {
    let mut d = Pult::neu();
    d.taste(Key::X, Modifiers::NONE);
    d.p.text_modus(bedienung::Modus::Hinweis);
    d.klick(Pt::new(0.5, 0.5));
    d.klick(Pt::new(2., 1.));
    d.tippen("Bestand prüfen");
    d.taste(Key::Enter, Modifiers::NONE);
    let t = d.p.book.texte.liste.values().next().unwrap().clone();
    assert_eq!(t.inhalt, "Bestand prüfen");
    assert!(t.hinweis.is_some_and(|h| h.dist(Pt::new(0.5, 0.5)) < 0.06), "{:?}", t.hinweis);
    // Beschriftung: Wand oben anklicken, dann die Lage.
    d.p.text_modus(bedienung::Modus::Etikett);
    d.klick(Pt::new(2., 0.));
    d.klick(Pt::new(2.5, 0.8));
    let e = d.p.book.texte.liste.values().find(|t| t.bezug.is_some()).unwrap().clone();
    assert_eq!(e.bezug, Some(Bezug::Bauteil { id: 1 }));
    assert!(e.inhalt.contains("30 cm"), "{}", e.inhalt);
    // Rechtsklick auf den Hinweistext öffnet sein Menü.
    d.taste(Key::Escape, Modifiers::NONE);
    d.taste(Key::V, Modifiers::NONE);
    let pos = d.bild(t.pos + Pt::new(0.3, 0.));
    d.lauf(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        d.lauf(vec![Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
    }
    d.lauf(vec![]);
    let ziel = d.p.masse.menue.map(|m| m.ziel);
    assert!(matches!(ziel, Some(crate::kontext::Ziel::Text(_))), "{ziel:?}");
}

/// PLN-07: Maßzahl ziehen, zurücknehmen und über Rechtsklick wieder lösen.
#[test]
fn bedientest_masszahl_versetzen() {
    let mut d = Pult::neu();
    let mut doc = raum();
    let (a, b) = (Pt::new(0., 0.8), Pt::new(4., 0.8));
    doc.items.push(Item { id: 9, kind: Kind::Dim, a, b, ..Default::default() });
    d.p.replace(doc, "Maß");
    for _ in 0..3 {
        d.lauf(vec![]);
    }
    let ansicht = schild::Ansicht::Grundriss { ebene: 0 };
    let (_, von) = d.p.schild_ort(ansicht, "mass:9").expect("Maßzahl im Bild");
    let nach = von + Pt::new(0.4, 0.5);
    d.ziehen(von, nach);
    assert_eq!(d.p.book.texte.lagen.len(), 1, "{:?}", d.p.notice);
    let lage = d.p.book.texte.lagen[&1].clone();
    assert_eq!(lage.schild, "mass:9");
    assert!(lage.ort.dist(nach) < 0.02, "{lage:?}");
    // Das Maß selbst liegt noch an seinem Platz.
    let mass = |p: &Plan| p.doc.items.iter().find(|i| i.id == 9).map(|i| (i.a, i.b));
    assert_eq!(mass(&d.p), Some((a, b)));
    let (_, ort) = d.p.schild_ort(ansicht, "mass:9").unwrap();
    assert!(ort.dist(nach) < 0.02, "{ort:?}");
    // Ein Schritt zurück und wieder vor.
    d.taste(Key::Z, Modifiers::COMMAND);
    assert!(d.p.book.texte.lagen.is_empty());
    d.p.history(true);
    d.lauf(vec![]);
    // Esc während des Ziehens verwirft die neue Lage.
    let (start, _) = d.p.schild_ort(ansicht, "mass:9").unwrap();
    d.lauf(vec![Event::PointerMoved(start)]);
    d.lauf(vec![Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    for k in 1..=4 {
        d.lauf(vec![Event::PointerMoved(start + vec2(12. * k as f32, 0.))]);
    }
    d.taste(Key::Escape, Modifiers::NONE);
    d.lauf(vec![Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    assert_eq!(d.p.book.texte.lagen[&1], lage);
    // Rechtsklick öffnet das Menü der Beschriftung.
    let (pos, _) = d.p.schild_ort(ansicht, "mass:9").unwrap();
    d.lauf(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        d.lauf(vec![Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
    }
    let ziel = d.p.masse.menue.map(|m| m.ziel);
    assert!(matches!(ziel, Some(crate::kontext::Ziel::Schild(1))), "{ziel:?}");
}
