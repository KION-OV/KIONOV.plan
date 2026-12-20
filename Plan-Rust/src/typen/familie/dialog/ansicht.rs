//! Zweiflügeliges Fenster entlang der Wandachse von A nach B. Die
//! Teilung bezieht sich auf die Summe der beiden lichten Glasbreiten.
use super::*;
use crate::app::sem;
use egui::{Pos2, StrokeKind};
const SOFT: Color32 = Color32::from_rgb(244, 248, 249);
fn edge(g: &egui::Painter, r: Rect, width: f32, c: Color32) {
    g.rect_stroke(r, 0., Stroke::new(width, c), StrokeKind::Inside);
}
fn dim(g: &egui::Painter, p: Pos2, q: Pos2, value: String, inside: bool) {
    let u = (q - p).normalized();
    let v = vec2(-u.y, u.x);
    let col = if inside { TEAL } else { SUB };
    let label_middle = p + (q - p) * 0.5;
    let tick = |m: Pos2| {
        g.line_segment(
            [m - (u + v) * 3., m + (u + v) * 3.],
            Stroke::new(1.05_f32, col),
        );
    };
    g.line_segment([p - u * 5., q + u * 5.], Stroke::new(0.85_f32, col));
    tick(p);
    tick(q);
    let galley = g.layout_no_wrap(value, sem(12.5), col);
    if galley.size().dot(u).abs() + 9. < p.distance(q) {
        let area = Rect::from_center_size(label_middle, galley.size() + vec2(8., 4.));
        g.rect_filled(area, 2., SOFT);
        g.galley(label_middle - galley.size() * 0.5, galley, col);
    }
}
struct Outline {
    header: String,
    size: [f64; 3],
    gap: f64,
    layout: Option<Division>,
}
impl Pad {
    fn outline(&self) -> R<Outline> {
        let c = if !self.previous {
            self.offer
                .as_ref()
                .map_or(&self.draft.config, |q| &q.config)
        } else {
            &self.draft.config
        };
        let shown = self.shown.and_then(|id| {
            self.catalogue
                .iter()
                .find(|q| q.id == id)
                .zip(self.draft.selected.get(&id))
        });
        if self.previous {
            if let Some(r) = &self.receipt {
                let Some(change) = r
                    .rows
                    .iter()
                    .find(|v| Some(v.id) == self.shown)
                    .or_else(|| r.rows.first())
                else {
                    return Err("Kein Fenster in der Änderung.".into());
                };
                return Ok(Outline {
                    header: format!("{} · #{} · bisher", change.floor, change.id),
                    size: change.prior,
                    gap: change.gap_mm / 1000.,
                    layout: change.initial,
                });
            }
        }
        let (size, gap, header) = if let Some((q, mode)) = shown {
            (
                q.dimensions(c, *mode),
                q.gap.ok_or("Montagefuge fehlt.")?,
                format!("{} · #{} · {}", q.floor, q.id, mode.label()),
            )
        } else {
            (c.dims(), 0., "Typvorgabe · ohne Montagefuge".to_owned())
        };
        c.validate()?;
        Ok(Outline {
            header,
            size,
            gap,
            layout: Some(c.layout(size, gap)?),
        })
    }
    pub(super) fn canvas(&mut self, ui: &mut Ui, w: f32, h: f32) {
        self.handle = None;
        ui.set_width(w);
        let preview = self.outline();
        let tools = self.receipt.is_some() || self.offer.is_some();
        let prior = self.previous;
        ui.horizontal(|ui| {
            ui.set_height(27.);
            let mut shown = self.shown;
            if self.receipt.is_some() && self.draft.selected.get(&shown.unwrap_or(0)).is_none() {
                shown = self.draft.selected.keys().next().copied();
            }
            if self.pending.is_some()
                || self.draft.selected.is_empty()
                || self.draft.selected.len() == 1 && tools
            {
                let text = preview
                    .as_ref()
                    .map_or("Fensteransicht", |m| m.header.as_str());
                ui.add_sized(
                    vec2((w - if tools { 205. } else { 18. }).max(110.), 25.),
                    Label::new(bold(text, 14.)).truncate(),
                );
            } else {
                let text = preview.as_ref().map_or("Vorschau", |m| m.header.as_str());
                egui::ComboBox::from_id_salt("Fenster · Ansicht")
                    .selected_text(text)
                    .width((w - if tools { 224. } else { 129. }).clamp(122., 314.))
                    .truncate()
                    .show_ui(ui, |ui| {
                        if self.receipt.is_none() {
                            ui.selectable_value(&mut shown, None, "Typvorgabe");
                        }
                        for q in &self.catalogue {
                            if self.draft.selected.contains_key(&q.id) {
                                ui.selectable_value(
                                    &mut shown,
                                    Some(q.id),
                                    format!("{} · #{} · {}", q.floor, q.id, mm_fmt(q.own[0])),
                                );
                            }
                        }
                    });
            }
            if shown != self.shown {
                self.shown = shown
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tools {
                    ui.selectable_value(&mut self.previous, false, "Vorschau");
                    ui.selectable_value(&mut self.previous, true, "Bisher");
                } else {
                    ui.label(txt("A  →  B").color(SUB).size(12.));
                }
            })
        });
        if self.previous != prior {
            ui.ctx().request_repaint()
        }
        let height = (h - 39.).max(101.);
        let (area, response) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
        let g = ui.painter_at(area);
        g.rect_filled(area, 6., SOFT);
        let spec = match preview {
            Ok(v) => v,
            Err(e) => {
                let t = g.layout(e, sem(14.), RED, (area.width() - 60.).max(100.));
                g.galley(area.center() - t.size() * 0.5, t, RED);
                return;
            }
        };
        let [wide, tall, br] = spec.size.map(|v| v as f32);
        let gap = spec.gap as f32 * 1000.;
        let spare = if height > 260. { 166. } else { 64. };
        let scale = ((w - 187.).max(95.) / wide).min((height - spare).max(38.) / tall);
        let center = area.center() + vec2(-12., if height > 260. { -5. } else { 0. });
        let hole = Rect::from_center_size(center, vec2(wide, tall) * scale);
        let frame = hole.shrink(gap * scale);
        // Außenmaß, Profil und lichte Breiten in derselben Projektion.
        let auto = 65f32
            .min(0.2 * (wide - 2. * gap))
            .min(0.19 * (tall - 2. * gap));
        let rim = spec.layout.map_or(auto, |d| d.rim as f32 * 1000.);
        let inner = frame.shrink(rim * scale);
        let mat = Color32::from_rgb(235, 243, 245);
        g.rect_filled(hole, 0., WHITE);
        edge(&g, hole, 1., SUB);
        g.rect_filled(frame, 0., NAVY);
        g.rect_filled(inner, 0., mat);
        let mut sections = Vec::new();
        if let Some(d) = spec.layout {
            let x = frame.left() + d.from_frame as f32 * 1000. * scale;
            let post = d.post as f32 * 1000. * scale;
            let meet =
                Rect::from_center_size(pos2(x, inner.center().y), vec2(post, inner.height()));
            g.rect_filled(meet, 0., NAVY);
            sections.push((inner.left(), meet.left(), d.active_a));
            sections.push((meet.right(), inner.right(), !d.active_a));
            if height > 265. {
                let y = inner.bottom() + rim * scale + 25.;
                dim(
                    &g,
                    pos2(inner.left(), y),
                    pos2(meet.left(), y),
                    mm_fmt(d.left * 1000.),
                    true,
                );
                dim(
                    &g,
                    pos2(meet.right(), y),
                    pos2(inner.right(), y),
                    mm_fmt(d.right * 1000.),
                    true,
                );
                g.text(
                    pos2(area.center().x, area.bottom() - 20.),
                    Align2::CENTER_CENTER,
                    format!(
                        "Glaslichte   {} + {}    ×    {}     ·     {:.2} m²",
                        mm_fmt(d.left * 1000.),
                        mm_fmt(d.right * 1000.),
                        mm_fmt(d.height * 1000.),
                        d.glass_area()
                    )
                    .replace('.', ","),
                    sem(12.5),
                    TEAL,
                );
            }
            if self.editable()
                && !self.previous
                && matches!(self.page, Page::Profile | Page::Bounds | Page::List)
            {
                let grip = meet.center();
                let mut hit = meet.expand2(vec2((12. - post * 0.5).max(0.), 0.));
                hit = hit.intersect(area);
                let r = ui
                    .interact(hit, response.id.with("Teilung"), Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                    .on_hover_text("Stulp ziehen · Doppelklick für gleiche Glasbreiten");
                self.handle = Some(grip);
                if r.double_clicked() {
                    self.draft.config.share = 500;
                    self.clear()
                }
                if r.dragged() {
                    if let Some(mouse) = r.interact_pointer_pos() {
                        let c = &mut self.draft.config;
                        let sum = (inner.width() - post).max(0.001);
                        let limit = (c.minimum[0] as f32 * scale / sum * 1000.).ceil();
                        let available =
                            (c.low[0] as f32 - 2. * c.frame as f32 - c.post as f32).max(1.);
                        let low = limit
                            .max((c.minimum[0] as f32 * 1000. / available).ceil())
                            .clamp(100., 500.);
                        let v = ((mouse.x - inner.left() - post * 0.5) * 1000. / sum)
                            .round()
                            .clamp(low, 1000. - low) as u32;
                        c.share = v;
                        self.clear()
                    }
                }
                g.circle_filled(
                    grip,
                    if r.hovered() || r.dragged() { 8. } else { 6.5 },
                    TEAL,
                );
                g.circle_stroke(grip, 6.5, Stroke::new(1.65_f32, WHITE));
            }
        } else {
            let n = (((wide - gap * 2.) / 1300.).ceil() as u32).clamp(1, 20);
            let d = inner.width() / n as f32;
            for k in 0..n {
                let x = inner.left() + k as f32 * d;
                let half = rim * scale * 0.43;
                if k > 0 {
                    g.rect_filled(
                        Rect::from_center_size(
                            pos2(x, inner.center().y),
                            vec2(2. * half, inner.height()),
                        ),
                        0.,
                        NAVY,
                    );
                }
            }
            g.text(
                pos2(center.x, area.bottom() - 14.),
                Align2::CENTER_CENTER,
                "Bisherige automatische Teilung",
                sem(12.5),
                SUB,
            );
        }
        for (i, (a, b, active)) in sections.into_iter().enumerate() {
            let pane = Rect::from_min_max(pos2(a, inner.top()), pos2(b, inner.bottom()));
            let shade = if active {
                TEAL
            } else {
                Color32::from_rgb(119, 149, 160)
            };
            let low = if i == 0 { a } else { b };
            let high = if i == 0 { b } else { a };
            if pane.width() > 12. && pane.height() > 16. {
                g.line_segment(
                    [pos2(low, pane.top()), pos2(high, pane.center().y)],
                    Stroke::new(1.0_f32, shade),
                );
                g.line_segment(
                    [pos2(high, pane.center().y), pos2(low, pane.bottom())],
                    Stroke::new(1.0_f32, shade),
                );
            }
            if pane.width() > 100. && pane.height() > 56. {
                let label = if active { "Gehflügel" } else { "Standflügel" };
                g.rect_filled(
                    Rect::from_center_size(pane.center(), vec2(96., 24.)),
                    3.,
                    mat,
                );
                g.text(pane.center(), Align2::CENTER_CENTER, label, sem(13.), shade);
            }
        }
        let tick = |a: Pos2, b: Pos2| {
            g.line_segment(
                [a, b],
                Stroke::new(0.7_f32, Color32::from_rgb(151, 168, 180)),
            );
        };
        let y = hole.top() - if height > 260. { 32. } else { 16. };
        for x in [hole.left(), hole.right()] {
            tick(pos2(x, hole.top() - 5.), pos2(x, y - 6.));
        }
        dim(
            &g,
            pos2(hole.left(), y),
            pos2(hole.right(), y),
            mm_fmt(wide as f64),
            false,
        );
        let x = hole.right() + 49.;
        for y in [hole.top(), hole.bottom()] {
            tick(pos2(hole.right() + 4., y), pos2(x + 6., y));
        }
        dim(
            &g,
            pos2(x, hole.top()),
            pos2(x, hole.bottom()),
            mm_fmt(tall as f64),
            false,
        );
        if height > 330. {
            g.text(
                area.left_top() + vec2(15., 14.),
                Align2::LEFT_TOP,
                format!("BRH {}", mm_fmt(br as f64)),
                sem(12.5),
                SUB,
            );
            g.text(
                area.right_top() + vec2(-15., 14.),
                Align2::RIGHT_TOP,
                format!("Fuge {}", mm_fmt(gap as f64)),
                sem(12.5),
                SUB,
            );
        }
    }
}
