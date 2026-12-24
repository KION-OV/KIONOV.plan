//! Das Fenster „Kanäle und Formteile“ mit echten Klicks. Grundlage ist das
//! Beispielhaus mit einem synthetischen Zuluftstrang.
use super::*;
use eframe::egui::*;

const GROESSE: Vec2 = Vec2::new(1440., 1000.);

pub(super) struct Tisch {
    c: Context,
    pub p: Box<Plan>,
    zeit: f64,
}
impl Tisch {
    /// Zuluftstrang mit zwei Auslässen, alle Angaben belegt und übernommen.
    /// Das Fenster ist offen.
    pub fn neu() -> Self {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.load_project(crate::beispiel::haus(), Book::default(), "Haus am Hof");
        p.sample_rooms();
        let m = Modell::lesen(&p.doc, &p.book);
        let raum = |n: &str| m.raeume.iter().find(|r| r.name.contains(n)).unwrap();
        let (a, g) = (raum("Arbeitszimmer"), raum("Gästezimmer"));
        let abzweig = (a.mitte + g.mitte) * 0.5 + Pt::new(0.37, 0.53);
        let mut book = p.book.clone();
        let start = abzweig + Pt::new(2., 0.);
        book.network = pruefstrang(&book, start, abzweig, &[a.mitte, g.mitte]);
        book.lueftung = luft(&[(a.key.as_str(), 30.), (g.key.as_str(), 50.)]);
        for r in book.lueftung.raeume.values_mut() {
            r.name = "Raum".into();
        }
        let doc = p.doc.clone();
        p.try_commit_all(doc, book, false).unwrap();
        let mut liste = vec![dichte(1.2)];
        for (id, d) in [(5, 160.), (6, 100.), (7, 125.)] {
            liste.push(rund(id, d, None));
            liste.push(reibungszahl(id, 0.025));
        }
        liste.push(teil(5, 1, "ohne Formteil", 0., None, None));
        liste.push(teil(6, 1, "Abzweig", 1.2, None, Some(2)));
        liste.push(teil(7, 1, "Abzweig", 0.8, None, Some(2)));
        p.kanal_ausfuehren(&liste).unwrap();
        p.kanal_oeffnen();
        let mut t = Self { c, p, zeit: 0. };
        t.bild(vec![]);
        t
    }
    fn bild(&mut self, events: Vec<Event>) -> FullOutput {
        self.zeit += 0.1;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, GROESSE)),
            time: Some(self.zeit),
            events,
            focused: true,
            ..Default::default()
        };
        self.c.run(eingabe, |c| self.p.ui(c))
    }
    /// Mitten aller vollständig sichtbaren Texte, von oben nach unten.
    pub fn orte(&mut self, text: &str) -> Vec<Pos2> {
        for _ in 0..4 {
            self.bild(vec![]);
        }
        let out = self.bild(vec![]);
        let mut orte: Vec<Pos2> = out
            .shapes
            .iter()
            .filter_map(|s| {
                let Shape::Text(t) = &s.shape else {
                    return None;
                };
                let r = Rect::from_min_size(t.pos, t.galley.size());
                (t.galley.text() == text && s.clip_rect.expand(1.).contains_rect(r))
                    .then_some(r.center())
            })
            .collect();
        orte.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        orte
    }
    fn rolle(&mut self, y: f32) {
        self.bild(vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., y),
            modifiers: Modifiers::NONE,
        }]);
    }
    /// Sichtbare Treffer. Steht der Text an anderer Stelle im Fenster, wird
    /// dort mit dem Mausrad gesucht, wo der Zeiger zuletzt war: zuerst ganz
    /// nach oben, dann schrittweise nach unten.
    pub fn suche(&mut self, text: &str) -> Vec<Pos2> {
        let orte = self.orte(text);
        if !orte.is_empty() {
            return orte;
        }
        self.rolle(5000.);
        for _ in 0..24 {
            let orte = self.orte(text);
            if !orte.is_empty() {
                return orte;
            }
            self.rolle(-120.);
        }
        vec![]
    }
    /// Feld über seinen Platzhalter anklicken und füllen.
    pub fn fuelle(&mut self, platzhalter: &str, text: &str) {
        self.klick(platzhalter);
        self.bild(vec![Event::Text(text.into())]);
    }
    /// Der unterste Treffer zählt. So trifft der Klick das Fenster und nicht
    /// eine gleich lautende Beschriftung in der Kopfzeile.
    pub fn klick(&mut self, text: &str) {
        let orte = self.suche(text);
        let pos = *orte
            .last()
            .unwrap_or_else(|| panic!("Nicht sichtbar: {text}"));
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
    /// Alle Beschriftungen des Strangs im Grundriss bei 40 Bildpunkten je
    /// Meter.
    pub fn grundriss(&self) -> Vec<String> {
        // Mit den Schriften des Plans.
        let out = self.c.run(RawInput::default(), |c| {
            let p = c.layer_painter(LayerId::background());
            self.p.kanal_zeichnen(&p, pos2(0., 0.), 40.);
        });
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect()
    }
}
