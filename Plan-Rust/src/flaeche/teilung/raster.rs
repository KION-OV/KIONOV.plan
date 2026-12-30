//! Die Grundrisse teilen sich die linke Spalte. Rechts liegen die abgeleiteten Ansichten.
use super::*;

#[derive(serde::Serialize,serde::Deserialize,Clone, Copy, PartialEq, Default)]
pub(super) enum GridMode {
    #[default]
    Pair,
    Compare,
    PlanSectionModel,
    FloorsSection,
    FloorsSectionModel,
}

impl GridMode {
    pub(super) fn active(self) -> bool {
        self != Self::Pair
    }
    pub(super) fn model(self) -> bool {
        matches!(self, Self::PlanSectionModel | Self::FloorsSectionModel)
    }
    pub(super) fn needs_floor(self) -> bool {
        matches!(self, Self::FloorsSection | Self::FloorsSectionModel)
    }
    pub(super) fn single_floor(self) -> bool {
        matches!(self, Self::PlanSectionModel | Self::Compare)
    }
}

impl Panes {
    pub(super) fn columns(&mut self, ui: &mut Ui, r: Rect) -> (Rect, Option<Rect>) {
        if !self.grid.active() {
            return (r, None);
        }
        if self.column == 0. {
            self.column = 0.55;
        }
        let [left, right] = Self::divide(ui, r, false, &mut self.column, "Spalten");
        if self.gespiegelt { (right,Some(left)) } else { (left, Some(right)) }
    }
}
impl Plan {
    pub(crate) fn drei_ansichten(&mut self) {
        self.perspective = false;
        self.split_view(None, true);
        self.section.panes.grid = GridMode::PlanSectionModel;
        self.section.panes.fraction = 0.5;
    }
    pub(super) fn grid_menu(&mut self, ui: &mut Ui, other: Option<usize>) {
        for (title, grid) in [
            ("Grundriss + Schnitt + 3D", GridMode::PlanSectionModel),
            ("Zwei Geschosse + Schnitt", GridMode::FloorsSection),
            (
                "Zwei Geschosse + Schnitt + 3D",
                GridMode::FloorsSectionModel,
            ),
        ] {
            if ui
                .add_enabled(!grid.needs_floor() || other.is_some(), Button::new(title))
                .clicked()
            {
                if grid == GridMode::PlanSectionModel {
                    self.drei_ansichten();
                    ui.close_menu();
                    return;
                }
                let level = if grid.needs_floor() {
                    self.section.panes.other.or(other)
                } else {
                    None
                };
                self.split_view(level, true);
                self.section.panes.grid = grid;
                self.section.panes.fraction = 0.5;
                ui.close_menu();
            }
        }
    }
    pub(super) fn extra_views(&mut self, ui: &mut Ui, r: Rect) {
        let grid = self.section.panes.grid;
        let (section, model) = match grid {
            GridMode::Pair => return,
            GridMode::Compare => {
                let mut field = ui.new_child(UiBuilder::new().id_salt("Schnitt B")
                    .max_rect(r).layout(Layout::top_down(Align::Min)));
                field.set_clip_rect(r.intersect(ui.clip_rect()));
                self.comparison_canvas(&mut field);
                return;
            },
            GridMode::PlanSectionModel => (None, Some(r)),
            GridMode::FloorsSection => (Some(r), None),
            GridMode::FloorsSectionModel => {
                let [a, b] = Panes::divide(
                    ui,
                    r,
                    true,
                    &mut self.section.panes.row,
                    "Schnitt und Modell",
                );
                (Some(a), Some(b))
            }
        };
        for (is_model, rect) in [(false, section), (true, model)] {
            let Some(rect) = rect else { continue };
            let mut field = ui.new_child(
                UiBuilder::new()
                    .id_salt(("Zusatzansicht", is_model))
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            field.set_clip_rect(rect.intersect(ui.clip_rect()));
            field.painter().rect_filled(rect, 0., WHITE);
            field.horizontal(|u| {
                u.set_height(30.);
                u.add_space(6.);
                u.label(bold(if is_model { "3D" } else { "Schnitt A–A" }, 13.));
                if u.small_button("Fit").on_hover_text("Einpassen").clicked() {
                    if is_model {
                        self.view.home()
                    } else {
                        self.section.fit()
                    }
                }
                if is_model && u.available_width() > 106. && u.button("Maximieren").clicked() {
                    self.section.panes.maximieren(true);
                }
                if !is_model && u.available_width() > 84. && u.button("Vollbild").clicked() {
                    self.open_section();
                }
            });
            let body = field.available_rect_before_wrap();
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new(("Zusatzfläche", is_model)), body));
            if is_model {
                self.model(&mut field, body, true);
            } else {
                let profile = self.shared_profile();
                self.section_canvas(&mut field, &profile);
            }
        }
    }
}
