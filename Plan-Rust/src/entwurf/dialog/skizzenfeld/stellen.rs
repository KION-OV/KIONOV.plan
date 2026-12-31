//! Unklare Linien in einer Innenwand werden erst nach Zuordnung zu Öffnungen.
use super::*;

impl Sketch {
    fn bezug(&self, [a, b]: [XY; 2]) -> Option<(usize, f64, f64)> {
        let mut kandidaten = self.lines.edges().enumerate().filter_map(|(i, e)| {
            if self.locked && i < self.lines.ring.len() {
                return None;
            }
            let (p, u) = project(e, a);
            let (q, v) = project(e, b);
            if dist(p, a) > 1. || dist(q, b) > 1. || dist(p, q) < 1. {
                return None;
            }
            Some((i, (u + v) * 0.5, dist(p, q)))
        });
        let kandidat = kandidaten.next()?;
        kandidaten.next().is_none().then_some(kandidat)
    }

    pub(super) fn zuordnen(&mut self, fenster: Option<bool>) -> R<Option<usize>> {
        let &luecke = self.lines.luecken.first().ok_or("Keine offene Stelle.")?;
        let mut neu = None;
        if let Some(art) = fenster {
            let (i, t, breite) = self.bezug(luecke).ok_or(
                "Wand geändert. Stelle verwerfen und die Öffnung auf der aktuellen Wand setzen.",
            )?;
            let [a, b] = self.lines.edges().nth(i).ok_or("Wand fehlt.")?;
            if self
                .lines
                .cuts
                .iter()
                .any(|&(nr, p, w, _)| i == nr && dist(a, b) * (p - t).abs() < (w + breite) * 0.5)
            {
                return Err("Diese Stelle überschneidet eine vorhandene Öffnung.".into());
            }
            neu = Some(self.lines.cuts.len());
            self.lines.cuts.push((i, t, breite, art));
        }
        self.lines.luecken.remove(0);
        Ok(neu)
    }
}

impl Pad {
    pub(super) fn stellen(&mut self, ui: &mut Ui) -> R<()> {
        let s = &mut self.state.0;
        let Some(&[a, b]) = s.lines.luecken.first() else {
            return Ok(());
        };
        ui.separator();
        let anzahl = s.lines.luecken.len();
        let fund = s.bezug([a, b]);
        let name = if let Some((i, _, _)) = fund {
            let breite = s
                .wandmass([a, b])
                .map(|m| format!(" · {:.2} m", dist(a, b) * m).replace('.', ","))
                .unwrap_or_default();
            format!("Stelle A an Wand {}{breite}", i + 1)
        } else {
            "Stelle A liegt neben der aktuellen Wand.".into()
        };
        ui.colored_label(RED, name);
        ui.small(format!(
            "Noch {anzahl} unklare Stellen. Die farbige Markierung zeigt die erste im Bild."
        ));
        let mut antwort = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(fund.is_some(), egui::Button::new("Tür"))
                .clicked()
            {
                antwort = Some(Some(false))
            }
            if ui
                .add_enabled(fund.is_some(), egui::Button::new("Fenster"))
                .clicked()
            {
                antwort = Some(Some(true))
            }
            if ui.button("Ohne Öffnung").clicked() {
                antwort = Some(None)
            }
        });
        if let Some(art) = antwort {
            self.selected = s.zuordnen(art)?;
        }
        Ok(())
    }
}
