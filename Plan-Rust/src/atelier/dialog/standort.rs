//! Der kleine Grundriss und das gerenderte Bild steuern dieselbe Kamera.
use super::super::standort::Map;
use super::*;
use crate::kern::Pt;
use egui::{DragValue, Key, Pos2, Shape};

impl Session {
    pub(super) fn set_position(&mut self, level: usize) {
        let map = Map::from(&self.source, level);
        let mut next = self.recipe.camera;
        if let Err(e) = map.enter(&mut next, self.scene.as_ref().map(|s| &s.tree)) {
            self.error = e;
            return;
        }
        self.recipe.camera = next;
        self.map = Some(map);
    }
    fn position_ready(&mut self) {
        let index = Map::index(&self.source, &self.recipe.camera, self.scope);
        if self.map.as_ref().is_none_or(|m| m.level != index) {
            self.map = Some(Map::from(&self.source, index));
        }
    }
    pub(super) fn position_ui(&mut self, ui: &mut Ui) {
        self.position_ready();
        if let Some(h) = &self.source.book.house {
            let i = Map::index(&self.source, &self.recipe.camera, self.scope);
            let mut j = i;
            ui.horizontal(|ui| {
                if self.scope == Scope::Level {
                    ui.label(bold(h.name(i), 14.).color(NAVY));
                } else {
                    egui::ComboBox::from_id_salt("Bildstandort")
                        .width(134.)
                        .selected_text(h.name(i))
                        .show_ui(ui, |ui| {
                            for k in (0..h.levels.len()).rev() {
                                ui.selectable_value(&mut j, k, h.name(k));
                            }
                        });
                }
                ui.label(txt(format!("Höhe {:+.2} m", h.z(j))).size(13.).color(SUB));
            });
            if i != j {
                self.set_position(j)
            }
        }
        let Some(map) = self.map.as_ref() else { return };
        let cam = &mut self.recipe.camera;
        let width = ui.available_width().max(120.);
        let (r, response) = ui.allocate_exact_size(
            vec2(width, (width * 0.49).clamp(124., 201.)),
            Sense::click_and_drag(),
        );
        let sx = (map.hi.x - map.lo.x).max(0.01);
        let sy = (map.hi.y - map.lo.y).max(0.01);
        let scale = ((r.width() - 9.) / sx as f32).min((r.height() - 9.) / sy as f32);
        let draw = |p: Pt| {
            r.center() + vec2((p.x - map.middle.x) as f32, (p.y - map.middle.y) as f32) * scale
        };
        let unproject = |p: Pos2| {
            map.middle
                + Pt::new(
                    ((p.x - r.center().x) / scale) as f64,
                    ((p.y - r.center().y) / scale) as f64,
                )
        };
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair)
        }
        if response.clicked() || response.dragged() || response.drag_stopped() {
            if let Some(p) = response.interact_pointer_pos() {
                let from = if response.clicked() {
                    p
                } else {
                    ui.input(|s| s.pointer.press_origin())
                        .unwrap_or_else(|| draw(map.point(cam)))
                };
                let start = unproject(from);
                match map.room(cam, start, self.scene.as_ref().map(|s| &s.tree)) {
                    Ok(()) => {
                        map.place(cam, start);
                        if from.distance(p) > 4. {
                            Map::aim(cam, start, unproject(p))
                        }
                    }
                    Err(e) => self.error = e,
                }
            }
        }
        let g = ui.painter().with_clip_rect(r);
        g.rect_filled(r, 5., PAPER);
        g.rect_stroke(r, 5., Stroke::new(1_f32, EDGE), egui::StrokeKind::Inside);
        let at = map.point(cam);
        let origin = draw(at);
        let direction = |a: f32| vec2(-a.sin(), -a.cos());
        let yaw = cam.yaw.to_radians();
        let k = 36. / cam.mm / cam.zoom;
        let spread = 34_f32.min(r.height() * 0.32);
        let mut fan = vec![origin];
        for i in 0..=14 {
            let u = i as f32 / 14. - 0.5 + cam.pan[0];
            fan.push(origin + direction(yaw - (k * u).atan()) * spread)
        }
        g.add(Shape::convex_polygon(
            fan,
            Color32::from_rgba_unmultiplied(0, 151, 172, 46),
            Stroke::NONE,
        ));
        if !map.plate.is_empty() {
            g.add(Shape::closed_line(
                map.plate.iter().copied().map(draw).collect(),
                Stroke::new(1_f32, Color32::from_rgb(122, 145, 151)),
            ));
        }
        if let Some((a, b)) = map.hole {
            let sq = Rect::from_two_pos(draw(a), draw(b));
            let stroke = Stroke::new(0.9_f32, SUB);
            g.rect_stroke(sq, 0., stroke, egui::StrokeKind::Inside);
            g.line_segment([sq.min, sq.max], stroke);
        }
        for w in &map.walls {
            let t = (w.depth as f32 * scale).clamp(1.7, 11.);
            g.line_segment([draw(w.a), draw(w.b)], Stroke::new(t, NAVY));
            for &(a, b, _) in &w.doors {
                g.line_segment([draw(a), draw(b)], Stroke::new(t + 0.5, PAPER));
            }
        }
        for &(a, b, _) in &map.windows {
            g.line_segment(
                [draw(a), draw(b)],
                Stroke::new(2.4_f32, Color32::from_rgb(44, 179, 196)),
            );
        }
        g.arrow(
            origin,
            direction(yaw - (k * cam.pan[0]).atan()) * 27.,
            Stroke::new(1.65_f32, TEAL),
        );
        g.circle_filled(origin, 5.4, TEAL);
        g.circle_stroke(origin, 5.4, Stroke::new(1.5_f32, WHITE));
        self.map_area = r;
        let mut p = at;
        ui.horizontal_wrapped(|ui| {
            for (name, value) in [("X", &mut p.x), ("Y", &mut p.y)] {
                ui.label(txt(name).color(SUB).size(13.));
                ui.add(
                    DragValue::new(value)
                        .speed(0.025)
                        .fixed_decimals(3)
                        .suffix(" m"),
                );
            }
        });
        if p != at {
            match map.room(cam, p, self.scene.as_ref().map(|s| &s.tree)) {
                Ok(()) => map.place(cam, p),
                Err(e) => self.error = e,
            }
        }
        if self.scene.as_ref().is_some_and(|s| !s.m.has_site)
            && self.recipe.paint.site != bildkern::licht::Site::None
            && map.bottom + cam.eye < self.recipe.grade
        {
            help(ui,"Der Blick liegt unter dem Bildboden. Ohne modelliertes Gelände verdeckt er die Aussicht. Unter Licht und Material die Bodenhöhe prüfen oder „Kein Sockel“ wählen.");
        }
        let note = if !map.inside(map.point(cam)) {
            "Blick von außen. "
        } else {
            ""
        };
        help(
            ui,
            format!("{note}Klick setzt die Kamera. Ziehen legt die Blickrichtung fest."),
        );
    }
    pub(super) fn walk_keys(&mut self, ui: &Ui) {
        if self.recipe.camera.foot.is_none() || ui.ctx().wants_keyboard_input() {
            return;
        }
        let (f, r, slow) = ui.input(|s| {
            let key = |a: Key, b: Key| {
                if s.key_pressed(a) || s.key_pressed(b) {
                    1.
                } else {
                    0.
                }
            };
            if s.modifiers.command || s.modifiers.alt {
                return (0., 0., false);
            }
            (
                key(Key::W, Key::ArrowUp) - key(Key::S, Key::ArrowDown),
                key(Key::D, Key::ArrowRight) - key(Key::A, Key::ArrowLeft),
                s.modifiers.shift,
            )
        });
        if f == 0. && r == 0. {
            return;
        }
        self.position_ready();
        let Some(map) = self.map.as_ref() else { return };
        let distance = if slow { 0.05 } else { 0.24 };
        if let Err(e) = map.walk(
            &mut self.recipe.camera,
            f * distance,
            r * distance,
            self.scene.as_ref().map(|s| &s.tree),
        ) {
            self.error = e
        }
    }
}
