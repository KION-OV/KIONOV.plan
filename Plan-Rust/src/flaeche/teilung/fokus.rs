//! Einzelansicht bei Platzmangel. Die Aufteilung und alle Kameras bleiben erhalten.
use super::*;

#[derive(serde::Serialize,serde::Deserialize,Clone, Copy, PartialEq, Default)]
pub(super) enum Fokus {
    #[default]
    Plan,
    Schnitt,
    Modell,
    Bezug,
    Vergleich,
}

impl Plan {
    pub(super) fn einzeln(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let p = &mut self.section.panes;
        let eng = r.width() < 610. || (r.height() < 320. && (p.horizontal || p.grid.active()));
        if !p.einzeln.unwrap_or(eng) {
            return false;
        }
        let schnitt = p.section_visible();
        let modell = p.model_visible();
        let vergleich = p.grid == raster::GridMode::Compare;
        let bezug = p.other;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut p.fokus,
                Fokus::Plan,
                self.book.level_name(self.book.index()),
            );
            if let Some(ix) = bezug {
                ui.selectable_value(&mut p.fokus, Fokus::Bezug, self.book.level_name(ix));
            }
            if schnitt {
                ui.selectable_value(&mut p.fokus, Fokus::Schnitt, "Schnitt");
            }
            if vergleich {
                ui.selectable_value(&mut p.fokus, Fokus::Vergleich, "Vergleich");
            }
            if modell {
                ui.selectable_value(&mut p.fokus, Fokus::Modell, "3D");
            }
            if ui
                .button("Alle zeigen")
                .on_hover_text("Zurück zur geteilten Ansicht")
                .clicked()
            {
                p.alle_zeigen();
            }
        });
        let flaeche = ui.available_rect_before_wrap();
        match p.fokus {
            Fokus::Modell if modell => self.model(ui, flaeche, true),
            Fokus::Bezug if bezug.is_some() => self.reference_plan(ui, bezug.unwrap()),
            Fokus::Schnitt if schnitt => {
                let profil = self.shared_profile();
                self.section_canvas(ui, &profil);
            }
            Fokus::Vergleich if vergleich => self.comparison_canvas(ui),
            _ => {
                self.section.panes.fokus = Fokus::Plan;
                self.canvas(ui);
            }
        }
        true
    }
}
