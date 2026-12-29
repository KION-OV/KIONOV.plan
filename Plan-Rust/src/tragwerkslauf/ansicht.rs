//! Rechenwerte am Bauteil: Abschnitt in den Eigenschaften und Farben im
//! Grundriss. Ein veraltetes Ergebnis liefert keine Werte.
use super::{falltitel, fenster::HINWEIS};
use crate::app::{bold, txt, Plan, SUB, TEAL, WARNUNG};
use crate::ausbau::ansicht::komma;
use crate::kern::{Kind, Pt};
use eframe::egui::*;

impl Plan {
    /// Abschnitt „Rechenwert“ für ein Bauteil. Ohne Lauf erscheint nichts.
    pub(crate) fn tragwerkslauf_eigenschaften(&self, ui: &mut Ui, key: &str) {
        let f = &self.tragwerkslauf;
        if !f.gerechnet() {
            return;
        }
        ui.add_space(4.);
        ui.separator();
        ui.label(bold("Rechenwert", 13.));
        let Some(e) = f.gueltig(self.tragwerkslauf_revision()) else {
            ui.label(
                txt("Veraltet. Im Fenster „Tragwerk · Probelauf“ neu rechnen.").color(WARNUNG),
            );
            return;
        };
        let Some(fall) = e.faelle.get(f.fall) else {
            return;
        };
        ui.label(txt(falltitel(&fall.name)).color(SUB));
        match fall.werte.get(key) {
            Some(w) => {
                ui.label(txt(format!(
                    "Weg {} mm · Moment {} kNm/m",
                    komma(w.weg_mm, 2),
                    komma(w.moment_knm_m, 1)
                )));
            }
            None => {
                ui.label(txt("Nicht tragend. Als Last auf der Platte angesetzt."));
            }
        }
        if e.ungeklaert.iter().any(|k| k == key) {
            ui.label(txt("Rolle nur nach Wanddicke angenommen.").color(WARNUNG));
        }
        ui.label(txt(HINWEIS).color(SUB));
    }

    /// KOD-06: Rechenwert dieses Bauteils. `None` ohne gültigen Lauf oder
    /// wenn der Lauf dafür keinen Wert liefert.
    pub(crate) fn tragwerkslauf_wert(&self, key: &str) -> Option<String> {
        let e = self.tragwerkslauf.gueltig(self.tragwerkslauf_revision())?;
        let fall = e.faelle.get(self.tragwerkslauf.fall)?;
        let w = fall.werte.get(key)?;
        let (weg, moment) = (komma(w.weg_mm, 2), komma(w.moment_knm_m, 1));
        Some(format!("{} · Weg {weg} mm · Moment {moment} kNm/m", falltitel(&fall.name)))
    }

    /// Tragende Wände des Geschosses nach ihrer größten Verschiebung färben.
    pub(crate) fn tragwerkslauf_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let f = &self.tragwerkslauf;
        if !f.offen {
            return;
        }
        let Some(fall) = f
            .gueltig(self.tragwerkslauf_revision())
            .and_then(|e| e.faelle.get(f.fall))
        else {
            return;
        };
        let groesst = fall.werte.values().fold(0., |m: f64, w| m.max(w.weg_mm));
        if groesst <= 0. {
            return;
        }
        let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
        for w in self.doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            let key = crate::tragangaben::wand(&self.book, w.id);
            let Some(v) = fall.werte.get(&key) else {
                continue;
            };
            let (a, b) = (map(w.a), map(w.b));
            let anteil = (v.weg_mm / groesst) as f32;
            let farbe = TEAL.lerp_to_gamma(WARNUNG, anteil);
            p.line_segment([a, b], Stroke::new(5_f32, farbe));
            if a.distance(b) > 70. {
                let galley = p.layout_no_wrap(
                    format!("{} mm", komma(v.weg_mm, 2)),
                    FontId::proportional(12.),
                    farbe,
                );
                let r = Rect::from_center_size(a + (b - a) * 0.5, galley.size() + vec2(8., 4.));
                p.rect_filled(r, 4., Color32::WHITE);
                p.galley(r.min + vec2(4., 2.), galley, farbe);
            }
        }
    }
}
