//! Der sichtbare Ausschnitt hat keinen Einfluss auf Maßstab und Entwurfsdaten.
use super::*;

pub(super) struct Ausschnitt {
    faktor: f32,
    pan: egui::Vec2,
    hand: bool,
}
impl Default for Ausschnitt {
    fn default() -> Self {
        Self {
            faktor: 1.,
            pan: egui::Vec2::ZERO,
            hand: false,
        }
    }
}
impl Ausschnitt {
    pub(super) fn leiste(&mut self, ui: &mut Ui) {
        if ui.small_button("−").on_hover_text("Verkleinern").clicked() {
            self.zoom(0.8, egui::Vec2::ZERO);
        }
        if ui
            .small_button(format!("{:.0} %", 100. * self.faktor))
            .on_hover_text("Ganzes Blatt einpassen")
            .clicked()
        {
            *self = Self::default()
        }
        if ui.small_button("+").on_hover_text("Vergrößern").clicked() {
            self.zoom(1.25, egui::Vec2::ZERO);
        }
        if ui
            .selectable_label(self.hand, "Blatt bewegen")
            .on_hover_text(
                "Zum Zeichnen erneut ausschalten. Alternativ die mittlere Maustaste halten.",
            )
            .clicked()
        {
            self.hand = !self.hand;
        }
    }

    fn zoom(&mut self, q: f32, anker: egui::Vec2) {
        let alt = self.faktor;
        self.faktor = (alt * q).clamp(1., 16.);
        self.pan = anker + (self.pan - anker) * (self.faktor / alt);
    }

    pub(super) fn zeichnen(&self) -> bool {
        !self.hand
    }
    pub(super) fn werkzeug(&mut self) {
        self.hand = false;
    }

    pub(super) fn bild(
        &mut self,
        ui: &Ui,
        r: Rect,
        response: &egui::Response,
        bild: egui::Vec2,
    ) -> (Rect, f32) {
        let basis = (r.width() / bild.x).min(r.height() / bild.y).max(0.001);
        let verschieben = response.dragged_by(egui::PointerButton::Middle)
            || (self.hand && response.dragged_by(egui::PointerButton::Primary));
        if response.hovered() && !response.dragged() {
            if let Some(q) = response.hover_pos() {
                let (rad, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
                if rad.abs() > 0.01 || (pinch - 1.).abs() > 0.001 {
                    self.zoom((rad * 0.003).exp() * pinch, q - r.center());
                }
            }
        }
        if verschieben {
            self.pan += ui.input(|i| i.pointer.delta());
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if self.hand && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let z = basis * self.faktor;
        let size = bild * z;
        let grenze = (size - r.size()).max(egui::Vec2::ZERO) * 0.5;
        self.pan.x = self.pan.x.clamp(-grenze.x, grenze.x);
        self.pan.y = self.pan.y.clamp(-grenze.y, grenze.y);
        (Rect::from_center_size(r.center() + self.pan, size), z)
    }
}
