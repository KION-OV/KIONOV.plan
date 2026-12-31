//! ENT-03 · Bildschirmhilfe für blasse Bleistiftzeichnungen.
use super::*;

pub(super) fn anzeige(img: &image::GrayImage, kontrast: bool) -> egui::ColorImage {
    let size = [img.width() as usize, img.height() as usize];
    if !kontrast {
        return egui::ColorImage::from_gray(size, img.as_raw());
    }
    // Nur die Anzeige ändern. Die Erkennung und das Projekt verwenden
    // weiterhin die unveränderten Graustufen des aktuellen Ausschnitts.
    let mut hist = [0usize; 256];
    for &wert in img.as_raw() {
        hist[wert as usize] += 1;
    }
    let papier = {
        let mut summe = 0usize;
        hist.iter()
            .position(|&n| {
                summe += n;
                summe > size[0] * size[1] * 3 / 5
            })
            .unwrap_or(255) as u8
    };
    let pixel: Vec<_> = img
        .as_raw()
        .iter()
        .map(|&v| 255u8.saturating_sub(papier.saturating_sub(v).saturating_mul(4)))
        .collect();
    egui::ColorImage::from_gray(size, &pixel)
}

impl Pad {
    pub(super) fn ablegen(&self, ui: &Ui) -> R<Option<std::path::PathBuf>> {
        let dateien = ui.ctx().input(|i| i.raw.dropped_files.clone());
        if dateien.is_empty() {
            return Ok(None);
        }
        let [datei] = dateien.as_slice() else {
            return Err("Eine Zeichnung auf einmal ablegen.".into());
        };
        let pfad = datei
            .path
            .as_ref()
            .ok_or("Bitte ein Bild von diesem Gerät wählen.")?;
        if !pfad
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
        {
            return Err("Für die Handskizze eine PNG- oder JPEG-Datei ablegen.".into());
        }
        Ok(Some(pfad.clone()))
    }
    pub(super) fn vorschau_kanten(&mut self, ui: &mut Ui) -> bool {
        let Some(spur) = &self.spur else { return false };
        ui.label(bold("Eckpunkte vergleichen", 16.));
        ui.label(format!(
            "{} von {} Punkten liegen nach der Suche näher an einer Linie.",
            spur.versetzt.len(),
            spur.ring.len()
        ));
        ui.small("Der grüne Vorschlag liegt über der eigenen Zeichnung. Maßpunkte bleiben an ihrer bisherigen Bildposition.");
        if !spur.ohne_spur.is_empty() {
            let namen = spur
                .ohne_spur
                .iter()
                .map(|i| (i + 1).to_string())
                .collect::<Vec<_>>()
                .join(", ");
            ui.colored_label(RED,format!("Keine eindeutige Linie an Wand {namen}. Die angrenzenden Eckpunkte bleiben stehen."));
        }
        if ui.button("Grüne Kontur verwenden").clicked() {
            self.state.0.lines.ring = spur.ring.clone();
            self.spur = None;
            self.reset_tool(Tool::Move);
        } else if ui.button("Eigene Punkte behalten").clicked() {
            self.spur = None;
            self.reset_tool(Tool::Move);
        }
        true
    }

    pub(super) fn kanten_zeigen(&self, p: &egui::Painter, pos: impl Fn(XY) -> Pos2) {
        let Some(q) = &self.spur else { return };
        let gruen = Color32::from_rgb(0, 115, 81);
        for (i, (&a, &b)) in q.ring.iter().zip(q.ring.iter().cycle().skip(1)).enumerate() {
            let farbe = if q.ohne_spur.contains(&i) { RED } else { gruen };
            let (a, b) = (pos(a), pos(b));
            p.line_segment([a, b], Stroke::new(2.5_f32, farbe));
            if q.versetzt.contains(&i) {
                p.circle_filled(a, 5., WHITE);
                p.circle_stroke(a, 5., Stroke::new(2.5_f32, gruen));
            }
            p.text(
                a.lerp(b, 0.5) + vec2(7., -6.),
                Align2::LEFT_BOTTOM,
                format!("W{}", i + 1),
                FontId::proportional(14.),
                farbe,
            );
        }
    }
}
