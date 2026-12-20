use super::*;
use crate::app::NAVY;

fn mark(p: &Painter, pos: Pos2, r: f32, hold: bool) {
    if hold {
        let v = Rect::from_center_size(pos, Vec2::splat(2. * r));
        p.rect_stroke(v, 1, Stroke::new(4f32, WHITE), StrokeKind::Middle);
        p.rect_stroke(
            v,
            1,
            Stroke::new(2f32, Color32::from_rgb(174, 76, 15)),
            StrokeKind::Middle,
        );
    } else {
        p.circle_stroke(pos, r, Stroke::new(4f32, WHITE));
        p.circle_stroke(pos, r, Stroke::new(2f32, TEAL));
    }
}
fn instructions(ui: &mut Ui, h: f32) {
    let w = ui.available_width();
    let (a, _) = ui.allocate_exact_size(vec2(w, (h * 0.52).clamp(115., 237.)), Sense::hover());
    let p = ui.painter();
    p.rect_filled(a, 8, PAPER);
    let scale = (a.height() / 8.0).min(w / 15.);
    let mid = a.center();
    let arrow = |v: Pos2, d: Vec2| p.arrow(v, d, Stroke::new(1.7f32, TEAL));
    for (k, yaw) in [-0.51, 0., 0.51].into_iter().enumerate() {
        let center = mid + vec2((k as f32 - 1.) * scale * 4.6, 0.);
        let proj = |x: f32, y: f32| {
            let x = x * 0.395;
            let y = y * 0.395;
            let f = (if k == 1 { 1.15 } else { 0.95 }) * scale / (1. + x * yaw * 0.22);
            center + vec2(x + y * yaw * 0.23, y - x * yaw * 0.34) * f
        };
        let corners = vec![
            proj(-5., -3.5),
            proj(5., -3.5),
            proj(5., 3.5),
            proj(-5., 3.5),
        ];
        p.add(Shape::convex_polygon(
            corners,
            WHITE,
            Stroke::new(1f32, EDGE),
        ));
        for i in 0..COUNT {
            let [x, y] = board(i);
            p.circle_filled(proj(x as f32, y as f32), (0.063 * scale).max(0.9), NAVY);
        }
    }
    arrow(mid + vec2(-1., 2.8) * scale, vec2(-2., 0.) * scale);
    arrow(mid + vec2(1., 2.8) * scale, vec2(2., 0.) * scale);
    ui.add_space(6.);
    ui.label(bold("Ein Objektiv, verschiedene Blickwinkel", 16.));
    ui.label(txt("Messfeld flach auflegen. Mindestens fünf Fotos von vorn, von der Seite und schräg von oben aufnehmen. Auch die Bildränder nutzen."));
    ui.label(txt(
        "Zoom, Auflösung und Fokus beibehalten. Alle 48 Punkte mit weißem Rand aufnehmen.",
    ));
}
impl Editor {
    fn connect(&mut self, where_px: Point) {
        let Some(source) = self.images.get(self.index) else {
            return;
        };
        let Some(marks) = self.corners.as_mut() else {
            return;
        };
        let Some(m) = source
            .marks
            .iter()
            .min_by(|a, b| distance(where_px, a.point).total_cmp(&distance(where_px, b.point)))
        else {
            return;
        };
        if distance(where_px, m.point)
            > f64::from(source.photo.size[0].max(source.photo.size[1])) * 0.045
        {
            self.say(true, "Etwas näher an die Mitte des Eckpunkts klicken.");
            return;
        }
        if marks.contains(&m.point) {
            self.say(true, "Diese Ecke ist schon gewählt.");
            return;
        }
        marks.push(m.point);
        self.note.clear();
        if marks.len() < 4 {
            return;
        }
        let corners = [marks[0], marks[1], marks[2], marks[3]];
        let mut photo = source.photo.clone();
        let res = messfeld::assign(corners, &source.marks).and_then(|points| {
            photo.centers = points;
            photo.check()
        });
        match res {
            Err(e) => {
                marks.clear();
                self.say(true, e);
            }
            Ok(()) => {
                let s = &mut self.images[self.index];
                s.photo = photo;
                s.error.clear();
                s.active = true;
                self.corners = None;
                self.reset_result();
                self.say(
                    false,
                    "Alle 48 Marken zugeordnet. Zuordnung im Bild prüfen.",
                );
            }
        }
    }
    fn photo_view(&mut self, ui: &mut Ui, h: f32) {
        let i = self.index;
        let s = &self.images[i];
        let aligned = s.error.is_empty();
        let size = s.photo.size;
        let key = &s.photo.digest;
        let n = self.images.len();
        if self.texture.as_ref().is_none_or(|(k, _)| k != key) {
            self.texture = Some((
                key.clone(),
                ui.ctx()
                    .load_texture("Kamerabild", s.thumbnail.clone(), TextureOptions::LINEAR),
            ))
        }
        let tex = &self.texture.as_ref().unwrap().1;
        let mut j = i;
        let mut on = s.active;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(i > 0, Button::new("‹"))
                .on_hover_text("Vorheriges Foto")
                .clicked()
            {
                j -= 1
            }
            ComboBox::from_id_salt("Feldbild")
                .width((ui.available_width() - 174.).clamp(90., 310.))
                .truncate()
                .selected_text(format!("{} / {n} · {}", i + 1, s.photo.name))
                .show_ui(ui, |ui| {
                    for (id, m) in self.images.iter().enumerate() {
                        ui.selectable_value(
                            &mut j,
                            id,
                            format!(
                                "{} · {} · {}",
                                id + 1,
                                m.photo.name,
                                if !m.error.is_empty() {
                                    "Prüfen"
                                } else if m.active {
                                    "48 / 48"
                                } else {
                                    "Aus"
                                }
                            ),
                        );
                    }
                });
            if ui
                .add_enabled(i + 1 < n, Button::new("›"))
                .on_hover_text("Nächstes Foto")
                .clicked()
            {
                j += 1
            }
            ui.add_enabled(
                aligned && self.corners.is_none(),
                Checkbox::new(&mut on, "Verwenden"),
            );
        });
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), (h - 118.).max(122.)),
            if self.corners.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let p = ui.painter_at(r);
        p.rect_filled(r, 6, PAPER);
        let full = vec2(size[0] as f32, size[1] as f32);
        let ratio = ((r.width() - 6.) / full.x).min((r.height() - 6.) / full.y);
        let dest = Rect::from_center_size(r.center(), full * ratio);
        let point = |xy: Point| dest.left_top() + vec2(xy[0] as f32, xy[1] as f32) * ratio;
        p.image(
            tex.id(),
            dest,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
        let radius = (dest.height() / 80.).clamp(3., 7.);
        let mut clicked = None;
        if let Some(selected) = &self.corners {
            for m in &s.marks {
                p.circle_stroke(point(m.point), radius, Stroke::new(1.5f32, TEAL));
            }
            for (k, &m) in selected.iter().enumerate() {
                p.circle_filled(point(m), 10., NAVY);
                p.text(
                    point(m),
                    Align2::CENTER_CENTER,
                    (k + 1).to_string(),
                    FontId::proportional(13.),
                    WHITE,
                );
            }
            if response.clicked() {
                if let Some(a) = response
                    .interact_pointer_pos()
                    .filter(|a| dest.contains(*a))
                {
                    let d = (a - dest.left_top()) / ratio;
                    clicked = Some([f64::from(d.x), f64::from(d.y)]);
                }
            }
            response.on_hover_cursor(CursorIcon::Crosshair);
            ui.label(
                bold(
                    format!(
                        "Ecke {} von 4 · Zuerst über 8 Punkte, dann über 6, dann zurück.",
                        selected.len() + 1
                    ),
                    13.,
                )
                .color(TEAL),
            );
            if ui.button("Zuordnung abbrechen").clicked() {
                self.corners = None;
                self.note.clear()
            }
        } else {
            if aligned {
                for row in s.photo.centers.chunks(NX) {
                    p.add(Shape::line(
                        row.iter().copied().map(point).collect(),
                        Stroke::new(1f32, Color32::from_rgba_unmultiplied(0, 120, 140, 110)),
                    ));
                }
                for (id, &xy) in s.photo.centers.iter().enumerate() {
                    mark(&p, point(xy), radius, control(id));
                }
                let sample = self.result.as_ref().and_then(|pr| {
                    pr.samples
                        .iter()
                        .find(|f| f.photo.digest == *key)
                        .map(|v| (pr.lens, v))
                });
                ui.horizontal(|ui| {
                    for (b, t) in [(false, "37 Anpassung"), (true, "11 Kontrolle")] {
                        let (a, _) = ui.allocate_exact_size(vec2(12., 16.), Sense::hover());
                        mark(ui.painter(), a.center(), 4., b);
                        ui.label(txt(t));
                    }
                    if let Some((l, f)) = sample {
                        let max = f
                            .photo
                            .centers
                            .iter()
                            .enumerate()
                            .filter(|(k, _)| control(*k))
                            .filter_map(|(k, &xy)| {
                                ausgleich::predict(l, &f.pose, k).map(|p| distance(xy, p))
                            })
                            .fold(0., f64::max);
                        ui.label(bold(format!("max. {} px", number(max, 3)), 12.).color(TEAL))
                            .on_hover_text("Größte Kontrollabweichung dieses Fotos");
                    }
                });
            } else {
                for m in &s.marks {
                    p.circle_stroke(point(m.point), radius, Stroke::new(1.5f32, RED));
                }
                ui.colored_label(RED, &s.error);
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(format!("{} × {} px", size[0], size[1])))
                    .on_hover_text(format!("SHA-256 · {key}"));
                if ui
                    .add_enabled(s.marks.len() >= COUNT, Button::new("Ecken zuordnen"))
                    .clicked()
                {
                    self.corners = Some(vec![]);
                }
                if ui.small_button("Hash kopieren").clicked() {
                    ui.ctx().copy_text(key.clone())
                }
            });
        }
        if on != s.active {
            self.images[i].active = on;
            self.reset_result()
        }
        if let Some(pt) = clicked {
            self.connect(pt)
        }
        if i != j {
            self.index = j;
            self.corners = None;
            self.texture = None
        }
    }
    pub(super) fn picture(&mut self, ui: &mut Ui, h: f32) {
        ScrollArea::vertical()
            .id_salt("Bildprüfung")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.images.is_empty() {
                    instructions(ui, h)
                } else {
                    self.photo_view(ui, h)
                }
                if !self.errors.is_empty() {
                    ui.label(bold("Übersprungene Dateien", 13.).color(RED));
                    for e in &self.errors {
                        ui.label(txt(e));
                    }
                }
            });
    }
}
