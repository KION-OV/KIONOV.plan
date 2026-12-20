use super::*;
use crate::detail_ui::button;
use egui::{Align, Align2, Button, Color32, Layout, Rect, Sense, Stroke};
pub(super) mod flaeche;
mod seite;
mod standort;
fn title(ui: &mut Ui, msg: &str) {
    ui.label(bold(msg, 15.).color(NAVY));
}
fn help(ui: &mut Ui, msg: impl Into<String>) {
    ui.add(egui::Label::new(txt(msg.into()).size(13.).color(SUB)).wrap());
}
fn action(ui: &mut Ui, name: &str, w: f32, enabled: bool, primary: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| button(ui, w, name, primary))
        .inner
        .clicked()
}
fn switch(ui: &mut Ui, name: &str, active: bool) -> bool {
    let b = Button::new(bold(name, 13.).color(if active { TEAL } else { NAVY }))
        .stroke(Stroke::NONE)
        .fill(if active {
            Color32::from_rgb(220, 246, 249)
        } else {
            Color32::TRANSPARENT
        })
        .min_size(vec2(12., 30.))
        .corner_radius(9);
    ui.add(b).clicked()
}
impl Session {
    fn ask_close(&mut self) {
        if self.uncommitted() {
            self.confirm = true
        } else {
            self.close = true
        }
    }
    fn header(&mut self, ui: &mut Ui, small: bool) {
        ui.horizontal(|ui| {
            ui.set_height(35.);
            ui.label(bold("Rendern", 20.).color(NAVY));
            if !small {
                ui.separator();
                ui.label(
                    txt(format!("Revision {}", self.anchor.revision))
                        .size(13.)
                        .color(SUB),
                );
            }
            if self.source.book.house.is_some() {
                ui.add_enabled_ui(!self.stale && !self.uncommitted(), |ui| {
                    let mut pick = self.scope;
                    egui::ComboBox::from_id_salt("Bildumfang")
                        .width(121.)
                        .selected_text(self.scope.label())
                        .show_ui(ui, |ui| {
                            for s in Scope::ALL {
                                ui.selectable_value(&mut pick, s, s.label());
                            }
                        });
                    if pick != self.scope {
                        self.reset_scope(pick)
                    }
                });
            }
            if !small
                && self.scope == Scope::House
                && self.scene.as_ref().is_none_or(|s| !s.m.has_site)
            {
                use bildkern::licht::Site;
                let active = self.recipe.paint.site == Site::Park;
                let can = !self.offer.as_ref().is_some_and(|o| o.field.is_some())
                    && !self
                        .offer
                        .as_ref()
                        .is_some_and(|o| o.fixed && o.before.paint.site == Site::None);
                if can && switch(ui, "Voralpen", active) {
                    let before = self.recipe;
                    self.recipe.paint.site = if active { Site::Grass } else { Site::Park };
                    self.edit(before, false);
                }
            }
            if !small && self.offer.is_none() {
                if ui
                    .add_enabled(!self.undo.is_empty(), Button::new("Zurück"))
                    .on_hover_text("Letzte Bildänderung zurücknehmen")
                    .clicked()
                {
                    self.history(false)
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), Button::new("Wiederholen"))
                    .clicked()
                {
                    self.history(true)
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action(ui, "Schließen", 98., true, false) {
                    self.ask_close()
                }
                if action(
                    ui,
                    "Zum Plan",
                    96.,
                    !self.voice && !self.remote.open(),
                    false,
                ) {
                    self.minimize = true
                }
                if small && switch(ui, if self.side { "Bild" } else { "Einstellen" }, true) {
                    self.side = !self.side
                }
            });
        });
    }
    fn tools(&mut self, ui: &mut Ui, small: bool) {
        ui.horizontal(|ui| {
            ui.set_height(33.);
            for (p, name) in [
                (Panel::Camera, "Kamera"),
                (Panel::Finish, "Licht und Material"),
                (Panel::Agent, "KI-Rendering"),
                (Panel::File, "Ausgabe"),
            ] {
                if switch(ui, name, self.panel == p && (!small || self.side)) {
                    self.panel = p;
                    if p != Panel::Finish {
                        self.finish.pick = false;
                        self.finish.crop = false;
                        self.finish.begin = None;
                    }
                    self.side = true;
                }
            }
            if small && self.offer.is_none() {
                if ui
                    .add_enabled(!self.undo.is_empty(), Button::new("Zurück"))
                    .clicked()
                {
                    self.history(false)
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), Button::new("Wiederholen"))
                    .clicked()
                {
                    self.history(true)
                }
            }
            if !small {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.final_view.is_some() && self.offer.is_none() {
                        if switch(ui, "Renderbild", self.final_mode) {
                            self.final_mode = true;
                        }
                        if switch(ui, "Vorschau", !self.final_mode) {
                            self.final_mode = false;
                        }
                    }
                    if !self.final_mode && self.preview.pinned.is_some() {
                        self.compare_tools(ui)
                    }
                });
            }
        });
    }
    fn compare_tools(&mut self, ui: &mut Ui) {
        let wide = ui.layout().main_dir == egui::Direction::RightToLeft;
        let mut options = [
            (Compare::Before, "Bisher"),
            (Compare::Split, "Vergleich"),
            (Compare::After, "Variante"),
        ];
        if wide {
            options.reverse()
        }
        for (c, label) in options {
            if switch(ui, label, self.compare == c) {
                self.compare = c
            }
        }
    }
    fn picture(&mut self, ui: &mut Ui, h: f32, small: bool) {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        self.area = r;
        let canvas = ui.painter_at(r);
        canvas.rect_filled(r, 7, PAPER);
        if self.scene.is_none() && !self.final_mode {
            let msg = if self.prepare.is_some() {
                "Modell wird vorbereitet …"
            } else {
                "Keine Vorschau"
            };
            canvas.text(
                r.center(),
                Align2::CENTER_CENTER,
                msg,
                crate::app::sem(15.),
                SUB,
            );
            return;
        };
        let mut prior = None;
        let texture = if self.final_mode {
            self.final_view.as_ref().map(|q| q.texture.clone())
        } else {
            let after = self.preview.latest.as_ref().map(|q| q.texture.clone());
            let pin = self.preview.pinned.as_ref().map(|b| b.texture.clone());
            match self.compare {
                Compare::After => after,
                Compare::Before => pin.or(after),
                Compare::Split => {
                    prior = pin;
                    after
                }
            }
        };
        let area = r.shrink2(vec2(0., 2.));
        if let Some(texture) = texture {
            let size = texture.size_vec2();
            let scale = (area.width() / size.x).min(area.height() / size.y);
            let image = Rect::from_center_size(area.center(), size * scale);
            let uv = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
            canvas.image(texture.id(), image, uv, WHITE);
            self.surface_input(ui, &canvas, image, &response, small);
            if let Some(other) = prior {
                if let Some(pos) = response
                    .interact_pointer_pos()
                    .filter(|_| response.dragged() || response.clicked())
                {
                    self.split = ((pos.x - image.left()) / image.width()).clamp(0.01, 0.99)
                }
                let x = image.left() + self.split * image.width();
                let mut clip = image;
                clip.max.x = x;
                canvas
                    .with_clip_rect(clip)
                    .image(other.id(), image, uv, WHITE);
                canvas.vline(x, image.y_range(), Stroke::new(2.0_f32, WHITE));
                let at = egui::pos2(x, image.center().y);
                canvas.circle_filled(at, 14., WHITE);
                canvas.circle_stroke(at, 14., Stroke::new(1.0_f32, TEAL));
                for s in [-1., 1.] {
                    canvas.add(egui::Shape::line(
                        vec![
                            at + vec2(3. * s, -4.),
                            at + vec2(7. * s, 0.),
                            at + vec2(3. * s, 4.),
                        ],
                        Stroke::new(1.7_f32, TEAL),
                    ));
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal)
                }
            } else if !self.final_mode
                && !self.finish.pick
                && !self.finish.crop
                && !self.stale
                && self.compare == Compare::After
                && !self.offer.as_ref().is_some_and(|o| o.fixed)
            {
                let before = self.recipe;
                let camera = &mut self.recipe.camera;
                if response.hovered() {
                    ui.ctx().set_cursor_icon(if response.dragged() {
                        egui::CursorIcon::Grabbing
                    } else {
                        egui::CursorIcon::Grab
                    });
                    let scroll = ui.input(|s| s.smooth_scroll_delta.y);
                    if let Some(at) = response
                        .hover_pos()
                        .filter(|p| image.contains(*p) && scroll.abs() > 0.05)
                    {
                        camera.zoom_at(
                            (scroll * 0.0038).exp(),
                            (at.x - image.left()) / image.width(),
                            (at.y - image.top()) / image.height(),
                        )
                    }
                }
                if response.dragged() {
                    let delta = ui.input(|i| i.pointer.delta());
                    if ui.input(|i| i.modifiers.shift) {
                        camera.pan[0] = (camera.pan[0] - delta.x / image.width()).clamp(-4., 4.);
                        camera.pan[1] = (camera.pan[1] + delta.y / image.height()).clamp(-4., 4.);
                    } else {
                        camera.spin(-delta.x * 0.30, delta.y * 0.24);
                    }
                }
                if response.double_clicked() {
                    camera.reset()
                }
                if response.hovered() {
                    self.walk_keys(ui)
                }
                self.edit(before, true);
            }
        } else if let Some((_, e)) = &self.preview.fail {
            canvas.text(
                r.center(),
                Align2::CENTER_CENTER,
                e,
                crate::app::sem(13.),
                RED,
            );
        } else {
            canvas.text(
                r.center(),
                Align2::CENTER_CENTER,
                if self.preview.paused {
                    "Vorschau pausiert"
                } else {
                    "Licht wird berechnet …"
                },
                crate::app::sem(14.),
                SUB,
            );
        }

        let corner = |s: &str, x: f32, left: bool| {
            let f = canvas.layout_no_wrap(s.to_owned(), crate::app::sem(12.), WHITE);
            let size = f.size() + vec2(22., 14.);
            let origin = egui::pos2(if left { x } else { x - size.x }, r.top() + 12.);
            let rect = Rect::from_min_size(origin, size);
            canvas.rect_filled(rect, 6, Color32::from_rgba_unmultiplied(15, 29, 46, 231));
            canvas.galley(rect.min + vec2(11., 7.), f, WHITE);
        };
        if self.compare == Compare::Split && !self.final_mode && self.preview.pinned.is_some() {
            corner("Bisher", r.left() + 12., true);
            corner(
                if self.preview.waiting {
                    "Aktualisiert …"
                } else {
                    "Variante"
                },
                r.right() - 12.,
                false,
            );
        } else if self.final_mode {
            if let Some(v) = self.final_view.as_ref() {
                corner(
                    &format!(
                        "{} × {}   ·   {}",
                        v.image.raster.w,
                        v.image.raster.h,
                        v.image.card.engine.label()
                    ),
                    r.left() + 12.,
                    true,
                );
            }
        } else if self.preview.waiting || self.preview.paused {
            corner(
                if self.preview.paused {
                    "Pausiert"
                } else {
                    "Aktualisiert …"
                },
                r.left() + 12.,
                true,
            )
        }
        if self.finish.crop && !self.stale && !self.final_mode && !self.preview.waiting {
            corner("Zwei Ecken aufziehen", r.left() + 12., true);
        }
        if self.finish.pick && !self.stale && !self.final_mode && !self.preview.waiting {
            corner("Wandfläche anklicken", r.left() + 12., true);
        }
        if self.stale {
            corner("Früherer Modellstand", r.right() - 12., false)
        }
        let _ = small;
    }
    fn under(&mut self, ui: &mut Ui, small: bool) {
        ui.horizontal(|ui| {
            ui.set_height(34.);
            if small && self.preview.pinned.is_some() && !self.final_mode {
                self.compare_tools(ui)
            }
            if small && self.final_view.is_some() && self.offer.is_none() {
                if switch(
                    ui,
                    if self.final_mode {
                        "Zur Vorschau"
                    } else {
                        "Renderbild"
                    },
                    true,
                ) {
                    self.final_mode = !self.final_mode;
                }
            }
            if self.final_mode {
                if let Some(v) = &self.final_view {
                    if v.saved.is_none() && ui.button("Bild verwerfen").clicked() {
                        self.drop_result = true;
                    }
                    if !small {
                        let [w, h] = v.image.card.pixels;
                        ui.label(
                            txt(format!("{w} × {h} px  ·  {:.2} s", v.ms / 1000.))
                                .size(12.5)
                                .color(SUB),
                        );
                    }
                    if v.key.recipe != self.recipe {
                        ui.label(txt("Frühere Einstellungen").size(13.).color(SUB));
                    }
                }
            } else {
                if !small {
                    let t = if self.compare == Compare::Split {
                        "Trennlinie verschieben"
                    } else if self.offer.as_ref().is_some_and(|o| o.fixed) {
                        "Kamera fixiert"
                    } else {
                        if self.recipe.camera.foot.is_some() {
                            "Ziehen dreht  ·  Pfeiltasten gehen  ·  Umschalt für 5 cm"
                        } else {
                            "Ziehen dreht  ·  Umschalt verschiebt  ·  Mausrad zoomt"
                        }
                    };
                    ui.label(txt(t).size(12.5).color(SUB));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(b) = &self.preview.latest {
                        if !small && ui.available_width() > 320. {
                            ui.label(
                                txt(format!("{}  ·  {:.0} ms", b.route.label(), b.ms))
                                    .size(12.5)
                                    .color(SUB),
                            );
                        }
                    }
                    if ui
                        .button(if self.preview.paused {
                            "Fortsetzen"
                        } else {
                            "Pause"
                        })
                        .clicked()
                    {
                        if self.preview.paused {
                            self.preview.paused = false;
                            self.preview.fail = None
                        } else {
                            self.preview.halt()
                        }
                    }
                    if self.offer.is_none() && ui.button("Einpassen").clicked() {
                        let before = self.recipe;
                        self.recipe.camera.reset();
                        self.edit(before, false);
                    }
                });
            }
        });
    }
    fn bottom(&mut self, ui: &mut Ui, small: bool) {
        ui.horizontal(|ui| {
            ui.set_height(40.);
            if self.drop_result && self.output.is_none() {
                ui.label(txt("Renderbild verwerfen?").color(RED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if action(ui, "Verwerfen", 115., true, false) {
                        self.final_view = None;
                        self.final_mode = false;
                        self.drop_result = false;
                        self.info.clear();
                    }
                    if action(ui, "Behalten", 125., true, true) {
                        self.drop_result = false
                    }
                });
                return;
            }
            if self.confirm {
                ui.label(txt("Offene Bildarbeit verwerfen?").color(RED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if action(ui, "Verwerfen", 115., true, false) {
                        self.close = true;
                    }
                    if action(ui, "Weiterarbeiten", 146., true, true) {
                        self.confirm = false
                    }
                });
                return;
            }
            if let Some(t) = &self.output {
                let percent = (t.job.amount() as f32 / t.total.max(1) as f32).min(1.);
                ui.label(
                    txt(format!(
                        "{}   ·   {} s",
                        t.label,
                        t.job.start.elapsed().as_secs()
                    ))
                    .size(13.5),
                );
                ui.add(
                    egui::ProgressBar::new(percent)
                        .desired_width((ui.available_width() - 151.).max(95.))
                        .show_percentage(),
                );
                if action(ui, "Abbrechen", 114., true, false) {
                    t.job.cancel()
                }
                return;
            }
            let width = if self.offer.is_some() {
                272.
            } else if self.final_mode {
                213.
            } else if self.stale {
                170.
            } else {
                207.
            };
            let text = if !self.error.is_empty() {
                self.error.clone()
            } else if self.stale {
                "Modell geändert. Für ein neues Bild den aktuellen Stand laden.".into()
            } else if let Some((_, e)) = &self.preview.fail {
                e.to_owned()
            } else if !self.info.is_empty() {
                self.info.clone()
            } else if let Some(s) = &self.scene {
                let shown = if self.final_mode {
                    self.final_view
                        .as_ref()
                        .map(|f| f.key.recipe)
                        .unwrap_or(self.recipe)
                } else {
                    self.recipe
                };
                let park = !s.m.has_site && shown.paint.site == bildkern::licht::Site::Park;
                if park && !self.final_mode && !self.preview.paused && !bildkern::umfeld::ready() {
                    "Die Voralpenkulisse wird berechnet …".into()
                } else if park && small {
                    "Fiktive Kulisse · Voralpen".into()
                } else if park {
                    format!(
                        "{} Dreiecke   ·   Voralpen als fiktive Kulisse   ·   lokale Berechnung",
                        s.m.faces.len()
                    )
                } else if small {
                    format!("{} Flächen", s.m.faces.len())
                } else {
                    format!(
                        "{} Dreiecke   ·   {} Öffnungen mit Glas   ·   lokale Berechnung",
                        s.m.faces.len(),
                        s.m.counts[5] / 2
                    )
                }
            } else {
                "Lokale Berechnung".to_owned()
            };
            let col = if !self.error.is_empty() || self.preview.fail.is_some() {
                RED
            } else {
                SUB
            };
            ui.allocate_ui_with_layout(
                vec2((ui.available_width() - width).max(28.), 38.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(egui::Label::new(txt(&text).size(13.).color(col)).truncate())
                        .on_hover_text(text);
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.stale
                    && self.offer.is_none()
                    && self.final_view.as_ref().is_none_or(|v| v.saved.is_some())
                {
                    if action(ui, "Stand laden", 146., !self.uncommitted(), true) {
                        self.reload = true;
                    }
                } else if self.offer.is_some() {
                    let done = self.preview.status(&self.recipe)
                        && self.compare != Compare::Before
                        && !self.stale;
                    let reviewing = self.panel == Panel::Agent && (!small || self.side);
                    if reviewing {
                        if action(ui, "Übernehmen", 132., done, true) {
                            let res = self.decide(true);
                            self.check(res);
                        }
                    } else if action(ui, "Änderungen", 132., true, true) {
                        self.panel = Panel::Agent;
                        self.side = true;
                    }
                    if action(ui, "Verwerfen", 110., true, false) {
                        let res = self.decide(false);
                        self.check(res);
                    }
                } else if self.final_mode {
                    if action(ui, "PNG + Rezept sichern", 195., true, true) {
                        if let Some(dir) = rfd::FileDialog::new()
                            .set_title("Ordner für Bild und Rezept")
                            .pick_folder()
                        {
                            let result = self.save(ui.ctx(), dir);
                            self.check(result)
                        }
                    }
                } else if self.offer.is_none() && self.order.is_none() && !self.remote.open() {
                    let allowed = self.scene.is_some()
                        && !self.stale
                        && !self.voice
                        && self.recipe.validate().is_ok();
                    let unsaved = self.final_view.as_ref().is_some_and(|v| v.saved.is_none());
                    let label = if unsaved {
                        "Renderbild prüfen"
                    } else if self.panel == Panel::File {
                        "Bild berechnen"
                    } else {
                        "Zur Ausgabe"
                    };
                    if action(ui, label, 184., allowed || unsaved, true) {
                        if unsaved {
                            self.final_mode = true;
                            self.side = false
                        } else if self.panel != Panel::File || small && !self.side {
                            self.panel = Panel::File;
                            self.side = true;
                        } else {
                            let result = self.start_final(ui.ctx(), None);
                            self.check(result);
                            if small {
                                self.side = false
                            }
                        }
                    }
                }
            });
        });
    }
    pub(super) fn show(&mut self, p: &mut Plan, c: &Context) {
        self.map_area = egui::Rect::NOTHING;
        let screen = c.screen_rect().size();
        let size = screen - vec2(60., 60.);
        let small = size.x < 970.;
        let pad = 14.;
        if self.offer.is_none() && !self.confirm && !self.drop_result && !c.wants_keyboard_input() {
            if c.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::Z,
                ) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
            }) {
                self.history(true);
            } else if c.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                self.history(false);
            }
        }
        let modal = egui::Modal::new(egui::Id::new("render_atelier"))
            .frame(
                egui::Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1.0_f32, EDGE))
                    .corner_radius(9)
                    .inner_margin(pad),
            )
            .show(c, |ui| {
                // Im Modal kann die egui-Elternfläche nach unten unbeschränkt
                // sein. Jede Zeile erhält ihren eigenen endlichen Arbeitsraum.
                let (bounds, _) = ui.allocate_exact_size(size, Sense::hover());
                let section = |root: &mut Ui, id: &str, x: f32, y: f32, w: f32, h: f32| {
                    let r = Rect::from_min_size(bounds.min + vec2(x, y), vec2(w, h));
                    let mut row = root.new_child(
                        egui::UiBuilder::new()
                            .id_salt(id)
                            .max_rect(r)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    row.set_clip_rect(r.expand(1.).intersect(root.clip_rect()));
                    row.spacing_mut().item_spacing = vec2(8., 6.);
                    row
                };
                self.header(&mut section(ui, "Bildkopf", 0., 0., size.x, 40.), small);
                self.tools(&mut section(ui, "Bildleiste", 0., 45., size.x, 38.), small);
                let top = 86.;
                let body = size.y - top - 54.;
                let h = body - 40.;
                let x = bounds.left();
                let y = bounds.top();
                for offset in [41., size.y - 48.] {
                    ui.painter()
                        .hline(bounds.x_range(), y + offset, Stroke::new(1.0_f32, EDGE));
                }
                let side = if small {
                    size.x
                } else {
                    (size.x * 0.316).clamp(348., 420.)
                };
                let draw = if small { size.x } else { size.x - side - 24. };
                if !small || !self.side {
                    let mut viewport = section(ui, "Bildfenster", 0., top, draw, h);
                    self.picture(&mut viewport, h, small);
                    let mut hints = section(ui, "Bildfunktionen", 0., top + h + 3., draw, 37.);
                    self.under(&mut hints, small);
                } else {
                    self.area = Rect::NOTHING;
                }
                if !small {
                    ui.painter().vline(
                        x + draw + 12.,
                        y + top..=y + top + body,
                        Stroke::new(1.0_f32, EDGE),
                    );
                }
                if !small || self.side {
                    let mut controls = section(ui, "Bildoptionen", size.x - side, top, side, body);
                    self.side_ui(&mut controls, p, side, body, small);
                }
                self.bottom(
                    &mut section(ui, "Bildfreigabe", 0., size.y - 41., size.x, 41.),
                    small,
                );
            });
        if modal.should_close() && !self.close {
            if self.drop_result {
                self.drop_result = false
            } else if self.confirm {
                self.confirm = false
            } else if self.voice {
                p.dictation = None;
                self.voice = false
            } else {
                self.ask_close()
            }
        }
        if self.reload {
            self.reload = false;
            match Session::new(p, "") {
                Ok(new) => *self = new,
                Err(e) => self.error = e,
            }
        }
    }
}
