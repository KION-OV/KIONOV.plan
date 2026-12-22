//! Freien Bereich zeichnen: Fußbodenaufbau oder Deckenbekleidung als Polygon,
//! unabhängig von Räumen. Der Abschluss geht als [`Auftrag::Anlegen`] mit
//! [`Ort::Bereich`] über dieselbe Fachoperation wie Dialog und Agent. Der
//! Bereich endet an Wänden und Wandbekleidungen.
use super::*;
use crate::app::{Plan, Tool, RED, TEAL, WHITE};
use crate::platte::decke::werkzeug::Modus;
use eframe::egui::*;

impl Plan {
    /// Das Werkzeug läuft intern im Verschiebewerkzeug wie die Decke. Jeder
    /// Werkzeugwechsel beendet es.
    pub(crate) fn ausbau_bereich_aktiv(&self) -> bool {
        self.ausbau.bereich.is_some() && self.tool == Tool::Pan
    }

    /// Startet das Zeichnen eines freien Bereichs mit diesem Typ.
    pub(crate) fn ausbau_bereich_starten(&mut self, typ: &str) {
        let Some(t) = super::typ(typ).filter(|t| t.art != Art::Wand) else {
            self.note(format!("{typ} lässt sich nicht als freier Bereich zeichnen."), true);
            return;
        };
        self.tool(Tool::Pan);
        self.ausbau.zeichnen = Default::default();
        self.ausbau.zeichnen.modus = Modus::Polygon;
        self.ausbau.bereich = Some(t.id.clone());
        self.ausbau.fenster = false;
        self.note(format!("Freier Bereich · {} · {}", t.titel(), Modus::Polygon.hinweis()), false);
    }

    pub(crate) fn ausbau_bereich_abschliessen(&mut self, kontur: Vec<Pt>) {
        let Some(typ) = self.ausbau.bereich.clone() else { return };
        let a = Auftrag::Anlegen { ebene: self.book.index(), typ, ort: Ort::Bereich { kontur }, waende: vec![] };
        if let Err(e) = a.ausfuehren(self) {
            self.note(e, true);
        }
    }

    /// Klicks und Tasten auf der Zeichenfläche. Liefert `true`, wenn das
    /// Werkzeug die Eingabe übernommen hat.
    pub(crate) fn ausbau_bereich_eingabe(&mut self, ui: &Ui, resp: &Response, q: Pt) -> bool {
        if !self.ausbau_bereich_aktiv() {
            if self.ausbau.bereich.is_some() {
                self.ausbau.bereich = None;
                self.ausbau.zeichnen.abbrechen();
            }
            return false;
        }
        let tol = 10. / self.scale.max(1e-6) as f64;
        if !ui.ctx().wants_keyboard_input() {
            let (texte, enter, zurueck) = ui.input(|i| {
                let t: Vec<String> = i
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        Event::Text(s) if !i.modifiers.command => Some(s.clone()),
                        Event::Paste(s) => Some(s.trim().to_owned()),
                        _ => None,
                    })
                    .collect();
                (t, i.key_pressed(Key::Enter), i.key_pressed(Key::Backspace))
            });
            for t in texte {
                self.ausbau.zeichnen.tippen(&t);
            }
            if zurueck && self.ausbau.zeichnen.eingabe.pop().is_none() {
                self.ausbau.zeichnen.punkte.pop();
            }
            if enter {
                if !self.ausbau.zeichnen.eingabe.trim().is_empty() {
                    match self.ausbau.zeichnen.punkt(q) {
                        Ok(p) => {
                            if let Some(k) = self.ausbau.zeichnen.setzen(p, tol) {
                                self.ausbau_bereich_abschliessen(k);
                            }
                        }
                        Err(e) => self.note(e, true),
                    }
                } else if let Some(k) = self.ausbau.zeichnen.schliessen() {
                    self.ausbau_bereich_abschliessen(k);
                }
            }
        }
        if resp.double_clicked() {
            if let Some(k) = self.ausbau.zeichnen.schliessen() {
                self.ausbau_bereich_abschliessen(k);
            }
        } else if resp.clicked() {
            match self.ausbau.zeichnen.punkt(q) {
                Ok(p) => {
                    if let Some(k) = self.ausbau.zeichnen.setzen(p, tol) {
                        self.ausbau_bereich_abschliessen(k);
                    }
                }
                Err(e) => self.note(e, true),
            }
        }
        if resp.secondary_clicked() {
            // Rechtsklick schließt das Polygon, bricht ab oder beendet.
            if let Some(k) = self.ausbau.zeichnen.schliessen() {
                self.ausbau_bereich_abschliessen(k);
            } else if !self.ausbau.zeichnen.abbrechen() {
                self.tool(Tool::Select);
            }
        }
        true
    }

    /// Vorschau der laufenden Kontur am Zeiger.
    pub(crate) fn ausbau_bereich_vorschau(&self, p: &Painter, map: impl Fn(Pt) -> Pos2) {
        if !self.ausbau_bereich_aktiv() {
            return;
        }
        let w = &self.ausbau.zeichnen;
        let z = self.cursor;
        let m = w.punkt(z);
        let ziel = m.as_ref().copied().unwrap_or(z);
        let v = w.vorschau(ziel);
        if v.len() >= 2 {
            let pts: Vec<Pos2> = v.iter().map(|&a| map(a)).collect();
            let s = Stroke::new(1.8f32, TEAL);
            p.add(if v.len() >= 3 { Shape::closed_line(pts, s) } else { Shape::line(pts, s) });
        }
        for a in &w.punkte {
            p.circle_filled(map(*a), 3.5, TEAL);
        }
        let at = map(ziel);
        p.circle_filled(at, 5., WHITE);
        p.circle_stroke(at, 5., Stroke::new(1.8_f32, TEAL));
        let typ = self.ausbau.bereich.as_deref().and_then(super::typ).map_or(String::new(), |t| t.titel());
        let text = match (m.is_err(), w.punkte.last()) {
            (true, _) => format!("{}   ·   Maß prüfen", w.eingabe),
            (false, _) if !w.eingabe.is_empty() => format!("{}   ·   Enter", w.eingabe),
            (false, Some(a)) => {
                format!("{:.3} m   ·   Ecke {}   ·   Enter schließt", a.dist(ziel), w.punkte.len() + 1).replace('.', ",")
            }
            (false, None) => format!("Erste Ecke · {typ}"),
        };
        crate::flaeche::tag(p, p.clip_rect(), at + vec2(14., 16.), &text, if m.is_ok() { TEAL } else { RED });
    }
}
