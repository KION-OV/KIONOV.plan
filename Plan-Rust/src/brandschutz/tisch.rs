//! Prüfhilfe für Bedientests: echte Zeiger- und Tastatureingaben über
//! `Plan::ui`. Klicks gehen auf die sichtbare Beschriftung.
use crate::app::Plan;
use crate::kern::Pt;
use eframe::egui::{
    vec2, Context, Event, FullOutput, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2,
    RawInput, Rect, Shape,
};

pub(crate) struct Tisch {
    c: Context,
    pub p: Box<Plan>,
    zeit: f64,
    /// Stelle, an der gerollt wird.
    anker: Option<Pos2>,
}
impl Tisch {
    pub fn neu(p: impl FnOnce(&Context) -> Box<Plan>) -> Self {
        let c = Context::default();
        let mut p = p(&c);
        p.notice = None;
        p.fit = true;
        Self {
            c,
            p,
            zeit: 0.,
            anker: None,
        }
    }
    fn bild(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        self.zeit += 0.1;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
            time: Some(self.zeit),
            events,
            modifiers,
            focused: true,
            ..Default::default()
        };
        self.c.run(eingabe, |c| self.p.ui(c))
    }
    /// Vollständig sichtbare Texte mit ihrer Mitte.
    pub fn texte(&mut self) -> Vec<(String, Pos2)> {
        for _ in 0..4 {
            self.bild(vec![], Modifiers::NONE);
        }
        let out = self.bild(vec![], Modifiers::NONE);
        out.shapes
            .iter()
            .filter_map(|s| {
                let Shape::Text(t) = &s.shape else {
                    return None;
                };
                // Bei rechtsbündigem Text liegt `pos` an der rechten Kante.
                let r = t.galley.rect.translate(t.pos.to_vec2());
                s.clip_rect
                    .expand(1.)
                    .contains_rect(r)
                    .then(|| (t.galley.text().to_owned(), r.center()))
            })
            .collect()
    }
    pub fn sieht(&mut self, teil: &str) -> bool {
        self.texte().iter().any(|(t, _)| t.contains(teil))
    }
    /// Legt fest, wo die folgenden Aufrufe rollen: am Ort dieses Textes.
    pub fn anker(&mut self, text: &str) {
        self.anker = Some(self.finde(text));
    }
    /// Rollt am Anker, bis `teil` in einem Text zu sehen ist.
    pub fn rollen(&mut self, teil: &str) {
        self.rollen_bis(teil, |t, teil| t.contains(teil));
    }
    fn rollen_bis(&mut self, teil: &str, passt: fn(&str, &str) -> bool) {
        let pos = self.anker.expect("Zuerst den Anker setzen");
        for schritt in [-90_f32, 90.] {
            for _ in 0..40 {
                if self.texte().iter().any(|(t, _)| passt(t, teil)) {
                    return;
                }
                let rad = Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., schritt),
                    modifiers: Modifiers::NONE,
                };
                self.bild(vec![Event::PointerMoved(pos), rad], Modifiers::NONE);
            }
        }
        panic!("Nicht erreichbar · {teil}");
    }
    /// Letzter Treffer, weil Fenster nach der Zeichenfläche gezeichnet werden.
    fn finde(&mut self, teil: &str) -> Pos2 {
        let texte = self.texte();
        texte
            .iter()
            .rfind(|(t, _)| t == teil)
            .or_else(|| texte.iter().rfind(|(t, _)| t.contains(teil)))
            .unwrap_or_else(|| panic!("Nicht sichtbar · {teil}"))
            .1
    }
    /// Rollt bis zur Beschriftung mit genau diesem Text und klickt sie.
    pub fn waehle(&mut self, text: &str) {
        self.rollen_bis(text, |t, teil| t == teil);
        self.klick(text);
    }
    pub fn klick(&mut self, text: &str) {
        let pos = self.finde(text);
        self.klick_bei(pos);
    }
    pub fn klick_bei(&mut self, pos: Pos2) {
        self.knopf(pos, PointerButton::Primary);
    }
    fn stelle(&self, ort: Pt) -> Pos2 {
        let (c, s) = (self.p.center, self.p.scale);
        let pos = self.p.area.center() + vec2((ort.x - c.x) as f32, (ort.y - c.y) as f32) * s;
        assert!(self.p.area.contains(pos), "Außerhalb der Zeichenfläche");
        pos
    }
    /// Rechtsklick auf einen Punkt im Grundriss.
    pub fn rechts(&mut self, ort: Pt) {
        let pos = self.stelle(ort);
        self.knopf(pos, PointerButton::Secondary);
    }
    /// BIM-34: Klick auf einen Punkt im Grundriss.
    pub fn links(&mut self, ort: Pt) {
        let pos = self.stelle(ort);
        self.knopf(pos, PointerButton::Primary);
    }
    fn knopf(&mut self, pos: Pos2, button: PointerButton) {
        self.bild(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        // Ein Hinweistext liegt nur im Bild seines Entstehens unter dem Zeiger.
        self.bild(vec![], Modifiers::NONE);
        for pressed in [true, false] {
            let e = Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.bild(vec![e], Modifiers::NONE);
        }
        self.bild(vec![], Modifiers::NONE);
    }
    /// Klickt in das Feld mit diesem Platzhalter und tippt den Text.
    pub fn tippen(&mut self, platzhalter: &str, text: &str) {
        self.waehle(platzhalter);
        self.bild(vec![Event::Text(text.into())], Modifiers::NONE);
        self.bild(vec![], Modifiers::NONE);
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
}
