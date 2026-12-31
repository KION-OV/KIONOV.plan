//! Der Umriss bleibt bis zur ausdrücklichen Übernahme unangetastet.
use super::*;

pub(super) struct Vorschau {
    basis: Sketch,
    masse: XY,
    ergebnis: R<Sketch>,
}
impl Vorschau {
    fn berechnen(&mut self, blatt: XY) {
        self.ergebnis = self.basis.rechteck(self.masse).and_then(|neu| {
            if neu
                .lines
                .ring
                .iter()
                .any(|p| (0..2).any(|i| p[i] < -0.01 || p[i] > blatt[i] + 0.01))
            {
                return Err(
                    "Die neue Kontur reicht über das Blatt. Maße oder Bezug prüfen.".into(),
                );
            }
            Ok(neu)
        })
    }
}
impl Pad {
    pub(super) fn rechteck_anbieten(&mut self, ui: &mut Ui) -> R<bool> {
        let s = &self.state.0;
        if s.locked
            || s.lines.ring.len() != 4
            || !s.lines.luecken.is_empty()
            || s.placement().is_err()
        {
            return Ok(false);
        }
        if !ui
            .button("Rechteck aus vier Ecken …")
            .on_hover_text(
                "Wand 1 als Richtung verwenden. Breite und Tiefe vor der Übernahme prüfen.",
            )
            .clicked()
        {
            return Ok(false);
        }
        self.rechteck_start(s.rechteckmasse()?);
        Ok(true)
    }
    pub(super) fn rechteck_start(&mut self, masse: XY) {
        let mut v = Vorschau {
            basis: self.state.0.clone(),
            masse,
            ergebnis: Err(String::new()),
        };
        v.berechnen(self.size());
        self.reset_tool(Tool::Move);
        self.rechteck = Some(v);
    }
    pub(super) fn rechteck_zeigen(&mut self, ui: &mut Ui) -> bool {
        let blatt = self.size();
        let Some(mut v) = self.rechteck.take() else {
            return false;
        };
        if v.basis != self.state.0 {
            return false;
        }
        ui.label(bold("Rechteck aus vier Ecken", 16.));
        ui.label("Die erste Ecke und die Richtung von Wand 1 bleiben fest.");
        ui.strong(if v.basis.innen {
            "Lichte Raummaße"
        } else {
            "Maße auf den Wandachsen"
        });
        let x = number(ui, "Wand 1 in m", &mut v.masse[0], 0.30..=120.);
        let y = number(ui, "Quer dazu in m", &mut v.masse[1], 0.30..=120.);
        if x || y {
            v.berechnen(blatt)
        }
        if let Ok(neu) = &v.ergebnis {
            ui.label(format!("Rechteck · {:.2} m²", v.masse[0] * v.masse[1]).replace('.', ","));
            if let Ok(b) = v.basis.placement() {
                let max = v
                    .basis
                    .lines
                    .ring
                    .iter()
                    .zip(&neu.lines.ring)
                    .map(|(&p, &q)| b.world(p).dist(b.world(q)))
                    .fold(0., f64::max);
                ui.label(
                    format!("Größte Eckverschiebung · {:.1} cm", 100. * max).replace('.', ","),
                );
            }
            ui.small(
                "Grün zeigt den Vorschlag. Das Bild und die Maßstrecken bleiben an ihrer Stelle.",
            );
            if !neu.lines.inside.is_empty() {
                ui.small(
                    "Die Innenanschlüsse folgen den neuen Ecken. Die Lage der Trennwände prüfen.",
                );
            }
            if !neu.lines.cuts.is_empty() {
                ui.small("Öffnungsbreiten, Höhen und Brüstungen bleiben erhalten. Die Mittelpunkte folgen der Zeichnung.");
            }
        } else if let Err(grund) = &v.ergebnis {
            ui.colored_label(RED, grund);
        }
        if ui
            .add_enabled(v.ergebnis.is_ok(), egui::Button::new("Rechteck verwenden"))
            .clicked()
        {
            if let Ok(neu) = v.ergebnis {
                self.state.0 = neu;
                self.selected = None;
                self.reset_tool(Tool::Move);
            }
        } else if ui.button("Skizze behalten").clicked() {
            self.reset_tool(Tool::Move)
        } else {
            self.rechteck = Some(v)
        }
        true
    }
    pub(super) fn rechteck_zeichnen(&self, p: &egui::Painter, pos: impl Fn(XY) -> Pos2) {
        let Some(Ok(s)) = self.rechteck.as_ref().map(|q| q.ergebnis.as_ref()) else {
            return;
        };
        self.kontur_zeichnen(s, p, pos);
    }
    pub(super) fn kontur_zeichnen(&self, s: &Sketch, p: &egui::Painter, pos: impl Fn(XY) -> Pos2) {
        let farbe = Color32::from_rgb(0, 115, 81);
        for [a, b] in s.lines.edges() {
            p.line_segment([pos(a), pos(b)], Stroke::new(2.5_f32, farbe));
        }
        for (&q, &vor) in s.lines.ring.iter().zip(&self.state.0.lines.ring) {
            let ort = pos(q);
            p.line_segment([pos(vor), ort], Stroke::new(1.0_f32, farbe));
            p.circle_filled(ort, 4.5, WHITE);
            p.circle_stroke(ort, 4.5, Stroke::new(2.3_f32, farbe));
        }
        for &(wand, t, breite, fenster) in &s.lines.cuts {
            if let Some([a, b]) = s.lines.edges().nth(wand) {
                let halb = 0.5 * breite / dist(a, b);
                let balken = [pos(lerp(a, b, t - halb)), pos(lerp(a, b, t + halb))];
                p.line_segment(balken, Stroke::new(6.5_f32, WHITE));
                p.line_segment(
                    balken,
                    Stroke::new(if fenster { 4_f32 } else { 2_f32 }, farbe),
                );
            }
        }
    }
}
