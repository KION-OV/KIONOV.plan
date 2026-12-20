//! Anbindung des Deckenwerkzeugs an die Zeichenfläche. Die Zeichenfläche
//! ruft [`Plan::decke_eingabe`] vor ihrer eigenen Klickauswertung und
//! [`Plan::decken_zeichnen`] nach den Bauteilen auf.
use super::werkzeug::{decke_bei, raum_kontur, Modus, Ziel};
use super::{Auftrag, Decke};
use crate::app::{Plan, Tool, EDGE, INK, RED, SOFT, SUB, TEAL, WHITE};
use crate::kern::Pt;
use eframe::egui::*;

impl Plan {
    /// Das Deckenwerkzeug ist gewählt. Es nutzt intern das Verschiebewerkzeug,
    /// damit die übrigen Zeichenwerkzeuge keine Klicks auswerten. Jeder
    /// Werkzeugwechsel beendet es dadurch von selbst.
    pub(crate) fn decke_aktiv(&self) -> bool {
        self.decke.aktiv && self.tool == Tool::Pan
    }

    /// Decke der aktiven Ebene unter dem Punkt.
    pub(crate) fn decke_bei(&self, p: Pt) -> Option<u32> {
        decke_bei(&self.book.decken, self.book.index(), p)
    }

    /// Palette „Decke“ oder Taste N.
    pub(crate) fn decke_starten(&mut self) {
        self.tool(Tool::Pan);
        self.decke.beenden();
        self.decke.aktiv = true;
        if self.decke.ziel == Ziel::Decke && super::deckentyp(self.decke.typ()).is_none() {
            self.decke.typ = None;
        }
        self.note(
            format!("Decke · {}", self.decke.modus.hinweis()),
            false,
        );
    }

    /// Öffnung in die gewählte Decke zeichnen. Schichten `None` heißt alle.
    pub(crate) fn decke_oeffnung_starten(&mut self, decke: u32, schichten: Option<Vec<usize>>) {
        self.decke_starten();
        self.decke.ziel = Ziel::Oeffnung(decke);
        self.decke.gewaehlt = Some(decke);
        self.decke.schichten = schichten;
        if matches!(self.decke.modus, Modus::Raum | Modus::Waende) {
            self.decke.modus = Modus::Rechteck;
        }
        self.note(
            format!("Öffnung in D-{decke:02} · {}", self.decke.modus.hinweis()),
            false,
        );
    }

    /// Unterkante einer neuen Decke: Die Oberkante des Belags liegt auf dem
    /// Fertigfußboden der Ebene.
    pub(crate) fn decke_unterkante(&self, ebene: usize, typ: &str) -> f64 {
        let z = self.book.house.as_ref().map_or(0., |h| h.z(ebene.min(h.levels.len() - 1)));
        z - super::deckentyp(typ).map_or(0., |t| t.dicke())
    }

    /// Schließt eine Kontur ab und führt den Auftrag aus.
    pub(crate) fn decke_abschliessen(&mut self, kontur: Vec<Pt>) -> Result<String, String> {
        let ebene = self.book.index();
        let uk = self.decke_unterkante(ebene, self.decke.typ());
        let auftrag = self.decke.auftrag(kontur, ebene, uk);
        let vorher = self.book.decken.naechste_id();
        match auftrag.ausfuehren(self) {
            Ok(t) => {
                if matches!(auftrag, Auftrag::Anlegen { .. }) {
                    self.decke.gewaehlt = Some(vorher);
                }
                Ok(t)
            }
            Err(e) => {
                self.note(e.clone(), true);
                Err(e)
            }
        }
    }

    /// Klicks und Tasten auf der Zeichenfläche. Liefert `true`, wenn das
    /// Deckenwerkzeug die Eingabe übernommen hat.
    pub(crate) fn decke_eingabe(
        &mut self,
        ui: &Ui,
        resp: &Response,
        raw: Pt,
        q: Pt,
        hit: Option<u32>,
    ) -> bool {
        let ebene = self.book.index();
        if !self.decke_aktiv() {
            if self.decke.aktiv {
                self.decke.beenden();
            }
            // Im Auswahlwerkzeug wählt ein Klick neben Bauteile die Decke.
            if self.tool == Tool::Select && resp.clicked() && !ui.input(|i| i.modifiers.shift) {
                self.decke.gewaehlt = hit
                    .is_none()
                    .then(|| decke_bei(&self.book.decken, ebene, raw))
                    .flatten();
                if self.decke.gewaehlt.is_none() {
                    self.decke.fenster = false;
                }
            }
            if self.tool == Tool::Select
                && resp.double_clicked()
                && hit.is_none()
                && self.decke.gewaehlt.is_some()
            {
                self.decke.fenster = true;
            }
            if let Some(id) = self.decke.gewaehlt.filter(|_| self.sel.is_none()) {
                if !ui.ctx().wants_keyboard_input()
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete))
                {
                    let _ = Auftrag::Entfernen { decke: id }.ausfuehren(self);
                    self.decke.gewaehlt = None;
                    self.decke.fenster = false;
                }
            }
            if self.book.decken.get(self.decke.gewaehlt.unwrap_or(0)).is_none() {
                self.decke.gewaehlt = None;
            }
            return false;
        }
        let tol = 10. / self.scale.max(1e-6) as f64;
        // Getippte Maße und Tasten, solange kein Textfeld den Fokus hat.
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
                self.decke.tippen(&t);
            }
            if zurueck && self.decke.eingabe.pop().is_none() {
                self.decke.punkte.pop();
            }
            if enter {
                if !self.decke.eingabe.trim().is_empty() {
                    match self.decke.punkt(q) {
                        Ok(p) => {
                            if let Some(k) = self.decke.setzen(p, tol) {
                                let _ = self.decke_abschliessen(k);
                            }
                        }
                        Err(e) => self.note(e, true),
                    }
                } else if let Some(k) = self.decke.schliessen() {
                    let _ = self.decke_abschliessen(k);
                }
            }
        }
        if resp.double_clicked() && self.decke.modus == Modus::Polygon {
            if let Some(k) = self.decke.schliessen() {
                let _ = self.decke_abschliessen(k);
            }
        } else if resp.clicked() {
            match self.decke.modus {
                Modus::Raum | Modus::Waende => {
                    match raum_kontur(self.current(), raw, self.decke.modus == Modus::Waende) {
                        Some(k) => {
                            let _ = self.decke_abschliessen(k);
                        }
                        None => self.note("Hier liegt kein geschlossener Raum. Rechteck oder Polygon verwenden.", true),
                    }
                }
                _ => match self.decke.punkt(q) {
                    Ok(p) => {
                        if let Some(k) = self.decke.setzen(p, tol) {
                            let _ = self.decke_abschliessen(k);
                        }
                    }
                    Err(e) => self.note(e, true),
                },
            }
        }
        if resp.secondary_clicked() {
            // Rechtsklick schließt das Polygon, bricht ab oder beendet.
            if let Some(k) = self.decke.schliessen() {
                let _ = self.decke_abschliessen(k);
            } else if !self.decke.abbrechen() {
                self.tool(Tool::Select);
            }
        }
        true
    }

    /// Decken der aktiven Ebene und die Vorschau des Werkzeugs.
    pub(crate) fn decken_zeichnen(&self, p: &Painter, r: Rect, o: Pos2, scale: f32, zeiger: Option<Pt>) {
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let ebene = self.book.index();
        for d in self.book.decken.auf_ebene(ebene) {
            let an = self.decke.gewaehlt == Some(d.id);
            umriss(p, d, map, an);
        }
        if !self.decke_aktiv() {
            return;
        }
        let Some(z) = zeiger else {
            return;
        };
        let m = self.decke.punkt(z);
        let ziel = m.as_ref().copied().unwrap_or(z);
        let farbe = if matches!(self.decke.ziel, Ziel::Oeffnung(_)) { RED } else { TEAL };
        let v = self.decke.vorschau(ziel);
        if v.len() >= 2 {
            let pts: Vec<Pos2> = v.iter().map(|&a| map(a)).collect();
            if self.decke.modus == Modus::Rechteck || v.len() >= 3 {
                p.add(Shape::closed_line(pts, Stroke::new(1.8f32, farbe)));
            } else {
                p.add(Shape::line(pts, Stroke::new(1.8f32, farbe)));
            }
        }
        for a in &self.decke.punkte {
            p.circle_filled(map(*a), 3.5, farbe);
        }
        if matches!(self.decke.modus, Modus::Raum | Modus::Waende) {
            if let Some(k) = raum_kontur(self.current(), z, self.decke.modus == Modus::Waende) {
                let pts: Vec<Pos2> = k.iter().map(|&a| map(a)).collect();
                p.add(Shape::closed_line(pts, Stroke::new(2f32, farbe)));
            }
        }
        let at = map(ziel);
        p.circle_filled(at, 5., WHITE);
        p.circle_stroke(at, 5., Stroke::new(1.8_f32, farbe));
        let text = self.decke_zeigertext(ziel, m.is_err());
        crate::flaeche::tag(p, r, at + vec2(14., 16.), &text, if m.is_ok() { farbe } else { RED });
    }

    fn decke_zeigertext(&self, m: Pt, fehler: bool) -> String {
        let w = &self.decke;
        if fehler {
            return format!("{}   ·   Maß prüfen", w.eingabe);
        }
        if !w.eingabe.is_empty() {
            return format!("{}   ·   Enter", w.eingabe);
        }
        let komma = |s: String| s.replace('.', ",");
        match (w.modus, w.punkte.last()) {
            (Modus::Rechteck, Some(a)) => komma(format!(
                "{:.3} × {:.3} m   ·   Breite;Tiefe tippen",
                (m.x - a.x).abs(),
                (m.y - a.y).abs()
            )),
            (Modus::Polygon, Some(a)) => komma(format!(
                "{:.3} m   ·   Ecke {}   ·   Enter schließt",
                a.dist(m),
                w.punkte.len() + 1
            )),
            (Modus::Raum | Modus::Waende, _) => "In den Raum klicken".into(),
            _ => match w.ziel {
                Ziel::Decke => format!("Erste Ecke · {}", super::deckentyp(w.typ()).map_or(w.typ().to_owned(), |t| t.name.clone())),
                Ziel::Oeffnung(d) => format!("Öffnung in D-{d:02} · erste Ecke"),
            },
        }
    }
}

/// Grundriss einer Decke: Fläche, Kontur, Öffnungen und Kennung.
fn umriss(p: &Painter, d: &Decke, map: impl Fn(Pt) -> Pos2, gewaehlt: bool) {
    let rand = if gewaehlt { TEAL } else { SUB };
    let pts: Vec<Pos2> = d.kontur.iter().map(|&a| map(a)).collect();
    if pts.len() < 3 {
        return;
    }
    // Leichte Fläche unter den Bauteilen, gestrichelte Kontur wie eine
    // Geschossdecke oberhalb der Schnittebene.
    let fuell = if gewaehlt { SOFT.gamma_multiply(0.55) } else { EDGE.gamma_multiply(0.18) };
    if let Ok(f) = super::geometrie::schicht(d, d.typ.schichten.len().saturating_sub(1)) {
        let mesh = flaechen_mesh(&f, &map, fuell);
        p.add(Shape::mesh(mesh));
    }
    let breite = if gewaehlt { 2.2f32 } else { 1.2 };
    let mut ring = pts.clone();
    ring.push(pts[0]);
    p.extend(Shape::dashed_line(&ring, Stroke::new(breite, rand), 9., 5.));
    for o in &d.oeffnungen {
        let q: Vec<Pos2> = o.kontur.iter().map(|&a| map(a)).collect();
        if q.len() < 3 {
            continue;
        }
        p.add(Shape::closed_line(q.clone(), Stroke::new(1.4f32, rand)));
        // Durchgehende Öffnungen mit Kreuz, teilweise mit einer Diagonale.
        let (a, b) = (q[0], q[q.len() / 2]);
        p.line_segment([a, b], Stroke::new(1f32, rand));
        if o.schichten.is_none() && q.len() >= 4 {
            p.line_segment([q[1], q[(q.len() / 2 + 1) % q.len()]], Stroke::new(1f32, rand));
        }
    }
    let n = pts.len() as f32;
    let c = pts.iter().fold(Pos2::ZERO, |s, a| s + a.to_vec2() / n);
    p.text(
        c,
        Align2::CENTER_CENTER,
        format!("D-{:02} · {}", d.id, d.typ.id),
        FontId::proportional(11.),
        if gewaehlt { TEAL } else { INK.gamma_multiply(0.7) },
    );
}

fn flaechen_mesh(f: &super::geometrie::Schichtflaeche, map: &impl Fn(Pt) -> Pos2, farbe: Color32) -> Mesh {
    let mut m = Mesh::default();
    for t in &f.dreiecke {
        let i = m.vertices.len() as u32;
        for a in t {
            m.colored_vertex(map(*a), farbe);
        }
        m.add_triangle(i, i + 1, i + 2);
    }
    m
}
