use super::*;
use egui::{ColorImage, Pos2, Rect, Sense, Stroke, TextureOptions};
const CYAN: Color32 = Color32::from_rgb(74, 239, 236);
const ACTIVE: Color32 = Color32::from_rgb(255, 215, 85);
fn label(b: &Batch, k: usize) -> String {
    let f = &b.choice.frames[k];
    if let Some(t) = f.time_ms {
        format!("Bild {} · {:.1} s", k + 1, t as f64 / 1000.)
    } else {
        format!("{} · {}", k + 1, b.originals[k].capture.name)
    }
}
pub(super) fn texture(
    ctx: &Context,
    cache: &mut std::collections::BTreeMap<usize, TextureHandle>,
    batch: &Batch,
    k: usize,
) -> TextureHandle {
    if cache.len() > 8 && !cache.contains_key(&k) {
        cache.clear()
    }
    cache
        .entry(k)
        .or_insert_with(|| {
            let im = &batch.photos[k].image;
            ctx.load_texture(
                format!("Aufmaß · {k}"),
                ColorImage::from_rgb([im.width() as usize, im.height() as usize], im.as_raw()),
                TextureOptions::LINEAR,
            )
        })
        .clone()
}
pub(super) fn fit(boxed: Rect, t: &TextureHandle) -> Rect {
    let size = t.size_vec2();
    let factor = (boxed.width() / size.x).min(boxed.height() / size.y);
    Rect::from_center_size(boxed.center(), size * factor)
}
pub(super) fn uv(at: Rect, p: [f64; 2], q: Quality) -> Pos2 {
    at.left_top()
        + vec2(
            at.width() * p[0] as f32 / q.size[0] as f32,
            at.height() * p[1] as f32 / q.size[1] as f32,
        )
}
pub(super) fn image_rect(ui: &Ui, at: Rect, tex: &TextureHandle) {
    ui.painter().image(
        tex.id(),
        at,
        Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
        Color32::WHITE,
    );
}
impl Editor {
    pub(super) fn compare_view(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let Some(b) = self.batch.as_mut() else { return };
        if b.choice.links.is_empty() {
            ui.label(txt(
                "Keine verbundenen Ansichten. Unter Bilder die Auswahl prüfen.",
            ));
            return;
        }
        self.left = self.left.min(b.choice.links.len() - 1);
        let count = b.choice.links.len();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.left > 0, Button::new("Vorheriges"))
                .clicked()
            {
                self.left -= 1;
                self.point = None
            }
            ui.label(bold(format!("Paar {} von {}", self.left + 1, count), 14.));
            if ui
                .add_enabled(self.left + 1 < count, Button::new("Nächstes"))
                .clicked()
            {
                self.left += 1;
                self.point = None
            }
            if w > 720. {
                let link = &b.choice.links[self.left];
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        txt(format!(
                            "{} von {} Treffern · {:.0} % Bildfläche",
                            link.active(),
                            link.pair.candidates,
                            100. * link.pair.coverage
                        ))
                        .color(SUB),
                    )
                });
            }
        });
        let l = &b.choice.links[self.left];
        let (i, j) = (l.left, l.right);
        let indices = [i, j];
        let textures = indices.map(|k| texture(ui.ctx(), &mut self.texture, b, k));
        ui.columns(2, |cols| {
            for n in 0..2 {
                cols[n].add(Label::new(bold(label(b, indices[n]), 13.)).truncate());
            }
        });
        let (panel, resp) = ui.allocate_exact_size(vec2(w, (h - 145.).max(96.)), Sense::click());
        let mid = panel.center().x;
        let mut a = panel;
        let mut c = panel;
        a.max.x = mid - 4.;
        c.min.x = mid + 4.;
        ui.painter()
            .rect_filled(panel, 4., Color32::from_rgb(233, 239, 242));
        let bounds = [fit(a, &textures[0]), fit(c, &textures[1])];
        for n in 0..2 {
            image_rect(ui, bounds[n], &textures[n])
        }
        let [q, r] = indices.map(|k| b.choice.frames[k].quality);
        let positions = |p: &vision::Match| [uv(bounds[0], p.a, q), uv(bounds[1], p.b, r)];
        let points = &l.pair.inliers;
        let cursor = resp.hover_pos();
        let mut hover = None;
        if let Some(mouse) = cursor {
            let mut distance = 12.;
            for (ix, m) in points.iter().enumerate() {
                for screen in positions(m) {
                    let d = mouse.distance(screen);
                    if d < distance {
                        distance = d;
                        hover = Some(ix)
                    }
                }
            }
        }
        if resp.clicked() {
            self.point = hover
        }
        let pick = self
            .point
            .unwrap_or_else(|| {
                points
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, m)| m.distance)
                    .map(|p| p.0)
                    .unwrap_or_default()
            })
            .min(points.len().saturating_sub(1));
        self.point = Some(pick);
        let lattice = if w > 900. { 25. } else { 18. };
        let mut occupied = BTreeSet::new();
        let painter = ui.painter_at(panel);
        for (ix, m) in points.iter().enumerate() {
            if ix == pick || Some(ix) == hover || l.removed.contains(&ix) {
                continue;
            }
            let [x, y] = positions(m);
            if !occupied.insert(((x.x / lattice) as i32, (x.y / lattice) as i32)) {
                continue;
            }
            for p in [x, y] {
                painter.circle_filled(p, 2.4, Color32::from_black_alpha(170));
                painter.circle_filled(p, 1.45, CYAN);
            }
        }
        for ix in [Some(pick), hover].into_iter().flatten() {
            let col = if l.removed.contains(&ix) {
                Color32::from_rgb(245, 103, 92)
            } else if ix == pick {
                ACTIVE
            } else {
                Color32::WHITE
            };
            let [a, b] = positions(&points[ix]);
            painter.line_segment([a, b], Stroke::new(2.6_f32, Color32::from_black_alpha(110)));
            painter.line_segment([a, b], Stroke::new(1.25_f32, col));
            for p in [a, b] {
                painter.circle_stroke(p, 7., Stroke::new(4.0_f32, Color32::from_black_alpha(180)));
                painter.circle_stroke(p, 7., Stroke::new(2.0_f32, col));
                painter.circle_filled(p, 2., col);
            }
        }
        let link = &mut b.choice.links[self.left];
        ui.horizontal(|ui| {
            let m = &link.pair.inliers[pick];
            ui.label(bold(
                format!("Punkt {} von {}", pick + 1, link.pair.inliers.len()),
                13.,
            ));
            if ui.button("−").on_hover_text("Vorheriger Punkt").clicked() {
                self.point = Some((pick + link.pair.inliers.len() - 1) % link.pair.inliers.len())
            }
            if ui.button("+").on_hover_text("Nächster Punkt").clicked() {
                self.point = Some((pick + 1) % link.pair.inliers.len())
            }
            ui.label(txt(format!("Abweichung {:.2} px", m.error)).size(13.));
            let out = link.removed.contains(&pick);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(if out {
                        "Punkt wieder aufnehmen"
                    } else {
                        "Punkt verwerfen"
                    })
                    .clicked()
                {
                    if out {
                        link.removed.remove(&pick);
                    } else {
                        link.removed.insert(pick);
                    }
                    self.dirty = true;
                    b.choice.depth = None;
                    self.heat = Default::default();
                    self.note.clear();
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("{} Paare aktiv", link.active()), 13.).color(TEAL));
            ui.label(
                txt(format!(
                    "Bewegung {:.1} px · {}",
                    link.pair.motion,
                    if link.pair.planar {
                        "Ebene oder Drehung möglich"
                    } else {
                        "Tiefenprüfung ausstehend"
                    }
                ))
                .size(13.)
                .color(SUB),
            );
        });
        if h > 320. {
            ui.label(
                txt("Einen Punkt links oder rechts wählen. Die gelbe Linie zeigt seine Zuordnung.")
                    .size(12.)
                    .color(SUB),
            );
        }
    }
    pub(super) fn choose_view(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let Some(b) = self.batch.as_ref() else { return };
        let len = b.choice.frames.len();
        let side = (w * 0.37).clamp(246., 316.);
        let sw = w - side - 14.;
        let mut changed = false;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(side, h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                ui.label(bold(
                    format!(
                        "{} Bilder · {} verbunden",
                        len,
                        if b.choice.links.is_empty() {
                            0
                        } else {
                            b.choice.indices().len()
                        }
                    ),
                    14.,
                ));
                ui.label(txt("Haken = beim Abgleich prüfen").size(12.).color(SUB));
                ScrollArea::vertical()
                    .id_salt("Bildfolge")
                    .max_height(h - 55.)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, o) in b.choice.frames.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let mut active = !self.rejected.contains(&i);
                                if ui
                                    .checkbox(&mut active, "")
                                    .on_hover_text("In die Prüfung aufnehmen")
                                    .changed()
                                {
                                    if active {
                                        self.rejected.remove(&i);
                                    } else {
                                        self.rejected.insert(i);
                                    }
                                    self.active = i;
                                    changed = true
                                }
                                let t = if let Some(ms) = o.time_ms {
                                    format!("{:.1} s", ms as f64 / 1000.)
                                } else {
                                    format!("{:02}", i + 1)
                                };
                                let msg = if !active {
                                    "Abgewählt"
                                } else if o.reason == Some(Rejected::Manual) {
                                    "Neu prüfen"
                                } else if o.reason.is_none() && b.choice.links.is_empty() {
                                    "Ohne Anschluss"
                                } else {
                                    o.reason.map(|v| v.label()).unwrap_or("Verwendet")
                                };
                                if ui
                                    .selectable_label(
                                        self.active == i,
                                        RichText::new(format!("{t}   {msg}"))
                                            .size(13.)
                                            .color(if msg == "Verwendet" { TEAL } else { INK }),
                                    )
                                    .clicked()
                                {
                                    self.active = i;
                                }
                            });
                        }
                    });
            });
            ui.vertical(|ui| {
                ui.set_width(sw);
                let i = self.active.min(len - 1);
                let o = &b.choice.frames[i];
                let tex = texture(ui.ctx(), &mut self.texture, b, i);
                ui.add(Label::new(bold(label(b, i), 14.)).truncate());
                let (r, _) = ui.allocate_exact_size(vec2(sw, (h - 120.).max(85.)), Sense::hover());
                ui.painter()
                    .rect_filled(r, 5., Color32::from_rgb(233, 239, 242));
                image_rect(ui, fit(r, &tex), &tex);
                ui.label(
                    txt(format!(
                        "{} × {} px · {} Merkmale",
                        o.original[0], o.original[1], o.quality.features
                    ))
                    .size(13.),
                );
                ui.label(
                    txt(format!(
                        "Schärfe {:.2} · Kontrast {:.2} · {:.0} % Raster",
                        o.quality.focus,
                        o.quality.contrast,
                        o.quality.coverage * 100.
                    ))
                    .size(12.)
                    .color(SUB),
                );
                ui.add(
                    Label::new(
                        txt(match o.reason {
                            Some(Rejected::Blur) => "Langsamer gehen und Kamera ruhig halten.",
                            Some(Rejected::Same) => "Diese Blickrichtung ist bereits enthalten.",
                            Some(Rejected::Contrast | Rejected::Few) => {
                                "Mehr Licht oder markante Punkte aufnehmen."
                            }
                            Some(Rejected::Manual) => "Manuell aus der Serie genommen.",
                            Some(Rejected::Overlap) => {
                                "Zwischenansicht zur letzten Position ergänzen."
                            }
                            None => "Die Schärfe allein ist kein Maß für die Tiefe.",
                        })
                        .size(12.)
                        .color(SUB),
                    )
                    .truncate(),
                );
            });
        });
        if changed {
            self.note="Für die neue Auswahl den Abgleich wiederholen. Manuell verworfene Punkte werden neu bewertet.".into();
            self.bad = false;
        }
    }
}
