//! Orientierung in der Kamerabahn. Jeder Raumpunkt verweist auf reale Bildpaare.
use super::ansicht::{fit, image_rect, texture, uv};
use super::*;
use aufmasskern::raumlage::{Solution, Visibility};
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2};
const CYAN: Color32 = Color32::from_rgb(67, 213, 230);
const GOLD: Color32 = Color32::from_rgb(255, 201, 97);
const PALE: Color32 = Color32::from_rgb(174, 199, 210);
const BG: Color32 = Color32::from_rgb(16, 27, 44);
const WHITE: Color32 = Color32::from_rgb(246, 249, 250);

pub(super) struct Space {
    pub flags: Vec<Visibility>,
    pub p: usize,
    pub eye: usize,
    center: [f64; 3],
    span: f32,
    yaw: f32,
    tilt: f32,
    zoom: f32,
    shift: Vec2,
    reliable: bool,
    marks: bool,
}
impl Default for Space {
    fn default() -> Self {
        Self {
            flags: vec![],
            p: 0,
            eye: 0,
            center: [0.; 3],
            span: 1.,
            yaw: -0.47,
            tilt: 0.35,
            zoom: 1.,
            shift: Vec2::ZERO,
            reliable: false,
            marks: true,
        }
    }
}
fn decimal(n: f64, d: usize) -> String {
    format!("{n:.d$}").replace('.', ",")
}
impl Space {
    pub(super) fn from(s: &Solution) -> Self {
        let flags = s.visibility();
        let mut v = Self {
            flags,
            ..Default::default()
        };
        v.p = (0..v.flags.len())
            .filter(|&i| v.flags[i].good())
            .max_by_key(|&i| s.points[i].views.len())
            .unwrap_or(0);
        let mut lo = [0.; 3];
        let mut hi = [0.; 3];
        for i in 0..3 {
            let mut coords = s.points.iter().map(|p| p.xyz[i]).collect::<Vec<_>>();
            coords.sort_unstable_by(f64::total_cmp);
            let d = coords.len() / 100;
            lo[i] = coords[d];
            hi[i] = coords[coords.len() - 1 - d];
            for shot in &s.poses {
                lo[i] = lo[i].min(shot.center[i]);
                hi[i] = hi[i].max(shot.center[i])
            }
        }
        v.center = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
        v.span = (0..3)
            .map(|i| (hi[i] - lo[i]).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(0.1) as f32;
        v
    }
    fn reset(&mut self, top: bool) {
        self.yaw = if top { 0. } else { -0.47 };
        self.tilt = if top {
            std::f32::consts::FRAC_PI_2
        } else {
            0.35
        };
        self.zoom = if top { 0.96 } else { 1. };
        self.shift = Vec2::ZERO;
    }
    fn project(&self, r: Rect, p: [f64; 3]) -> (Pos2, f32) {
        let [x, y, z]: [f32; 3] = std::array::from_fn(|i| (p[i] - self.center[i]) as f32);
        let (a, b) = self.yaw.sin_cos();
        let (c, d) = self.tilt.sin_cos();
        let vx = x * b + z * a;
        let vz = z * b - x * a;
        let scale = self.zoom * (r.height() * 1.14).min(r.width() * 0.99) / self.span;
        (
            r.center() + self.shift + vec2(vx, d * y - c * vz) * scale,
            (d * vz + c * y) / self.span,
        )
    }
    fn render(&mut self, ui: &mut Ui, m: &Solution, w: f32, h: f32) {
        let (at, res) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let delta = res.drag_delta();
        let pointer = res.hover_pos().filter(|p| at.contains(*p));
        if res.dragged_by(egui::PointerButton::Secondary)
            || res.dragged() && ui.input(|i| i.modifiers.shift)
        {
            self.shift += delta
        } else if res.dragged() {
            self.yaw += delta.x * 0.008;
            self.tilt = (self.tilt - delta.y * 0.008).clamp(-1.57, 1.57)
        }
        if res.double_clicked() {
            self.reset(false)
        }
        if let Some(q) = pointer {
            let z = ui.input(|i| i.smooth_scroll_delta.y);
            let next = (self.zoom * (z * 0.005).exp()).clamp(0.2, 45.);
            self.shift += (q - at.center() - self.shift) * (1. - next / self.zoom);
            self.zoom = next;
        }
        let painter = ui.painter_at(at);
        painter.rect_filled(at, 5., BG);
        let mut spots = vec![];
        let mut pick = None;
        let mut dist = 100.;
        // Die Anzeige dünnt nur große Vorschauen aus. Listen und Bericht behalten sämtliche Punkte.
        let stride = m.points.len().div_ceil(12500).max(1);
        for (i, p) in m.points.iter().enumerate().step_by(stride) {
            let f = &self.flags[i];
            if self.reliable && !f.good() {
                continue;
            }
            let (q, z) = self.project(at, p.xyz);
            if !at.contains(q) {
                continue;
            }
            if let Some(v) = pointer {
                let d = q.distance_sq(v);
                if d < dist {
                    pick = Some(i);
                    dist = d
                }
            }
            spots.push((z, i, q))
        }
        spots.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for (z, i, q) in spots {
            let f = &self.flags[i];
            let (color, size) = if f.good() {
                (CYAN, 2.4)
            } else if f.edge.is_empty() && f.conflict.is_empty() {
                (PALE, 1.55)
            } else {
                (GOLD, 1.85)
            };
            painter.circle_filled(
                q,
                size,
                color.gamma_multiply((0.94 - z * 0.47).clamp(0.49, 1.)),
            );
        }
        if let Some(i) = pick {
            painter.circle_stroke(self.project(at, m.points[i].xyz).0, 5., (1., WHITE));
            if res.clicked() {
                self.p = i;
                self.eye = 0;
            }
        }
        let track = &m.points[self.p];
        let point = self.project(at, track.xyz).0;
        let mut previous = None;
        let mut captions = vec![];
        for (k, camera) in m.poses.iter().enumerate() {
            let q = self.project(at, camera.center).0;
            let f = camera.forward();
            let axis = self
                .project(
                    at,
                    std::array::from_fn(|i| camera.center[i] + f[i] * self.span as f64 * 0.044),
                )
                .0;
            let eye = track.views.iter().position(|o| o.camera == k);
            let col = match eye {
                Some(e) if e == self.eye => GOLD,
                Some(_) => CYAN,
                None => PALE,
            };
            if let Some(prev) = previous {
                painter.line_segment([prev, q], (1.35, PALE));
            }
            previous = Some(q);
            if let Some(idx) = eye {
                if self.marks {
                    painter.line_segment([q, point], (1., col.gamma_multiply(0.6)));
                }
                if pointer.is_some_and(|p| p.distance(q) < 9.) && res.clicked() {
                    self.eye = idx;
                }
            }
            let n = (axis - q).normalized().rot90() * 4.;
            painter.line_segment([q, axis + n], (1.4, col));
            painter.line_segment([q, axis - n], (1.4, col));
            painter.line_segment([axis - n, axis + n], (1., col));
            painter.circle_filled(q, 3., col);
            if k % m.poses.len().div_ceil(12) == 0 || eye == Some(self.eye) {
                captions.push((eye != Some(self.eye), q, camera.frame.number, col));
            }
        }
        // Die gewählte Kamera hat Vorrang. Bei kurzen Abständen weitere
        // Nummern nur dort zeichnen, wo sie sich nicht überdecken.
        captions.sort_by_key(|r| r.0);
        let mut used = Vec::<Rect>::new();
        for (_, q, index, col) in captions {
            for d in [vec2(0., 14.), vec2(0., 32.), vec2(-10., -18.)] {
                let target = q + d;
                let b = Rect::from_center_size(target, vec2(18., 16.));
                if !at.shrink(5.).contains_rect(b) || used.iter().any(|r| r.intersects(b)) {
                    continue;
                }
                if d.y > 26. {
                    painter.line_segment(
                        [q + vec2(0., 4.), target - vec2(0., 7.)],
                        (1., col.gamma_multiply(0.52)),
                    );
                }
                painter.rect_filled(b.shrink(1.), 3., BG.gamma_multiply(0.85));
                painter.text(
                    target,
                    Align2::CENTER_CENTER,
                    index.to_string(),
                    FontId::proportional(11.),
                    col,
                );
                used.push(b);
                break;
            }
        }
        painter.circle_stroke(point, 6., Stroke::new(1.7_f32, GOLD));
        painter.circle_filled(point, 2., GOLD);
        painter.text(
            at.left_top() + vec2(12., 9.),
            Align2::LEFT_TOP,
            if self.reliable {
                "Nur ohne Warnung"
            } else if stride == 1 {
                "Relative Lage"
            } else {
                "Relative Lage · Auswahl"
            },
            FontId::proportional(12.),
            PALE,
        );
        if w > 325. && h > 147. {
            let mut end = at.right() - 12.;
            for (color, label) in [(GOLD, "Prüfen"), (PALE, "2 Bilder"), (CYAN, "3+ Bilder")] {
                let rect = painter.text(
                    egui::pos2(end, at.top() + 9.),
                    Align2::RIGHT_TOP,
                    label,
                    FontId::proportional(11.),
                    PALE,
                );
                painter.circle_filled(rect.left_center() - vec2(7., 0.), 2.6, color);
                end = rect.left() - 22.;
            }
        }
        if h > 210. {
            painter.text(
                at.left_bottom() + vec2(12., -8.),
                Align2::LEFT_BOTTOM,
                "Ziehen dreht   ·   Mausrad zoomt   ·   Umschalt + Ziehen verschiebt",
                FontId::proportional(11.),
                PALE,
            );
        }
        if let Some(ix) = pick {
            res.on_hover_text(format!("Punkt {} · {}", ix + 1, self.flags[ix].label()));
        }
    }
}
impl Editor {
    pub(super) fn space_view(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let Some(b) = self.batch.as_ref() else { return };
        let s = &b.choice;
        if self.needs_check() {
            ui.label(txt(
                "Die Bildauswahl hat sich geändert. Zuerst neu abgleichen oder zurücksetzen.",
            ));
            return;
        }
        let Some(r) = &s.depth else {
            let mut action = None;
            egui::ScrollArea::vertical().max_height(h).show(ui,|ui|{
            ui.add_space(8.);
            ui.label(bold("Kameraweg und Raumpunkte",19.));
            ui.label(txt(format!("{} verbundene Ansichten   ·   {} Bildpaare   ·   {} Punkte zugeordnet",s.indices().len(),s.links.len(),s.active())));
            ui.add_space(6.);
            ui.label(txt("Aus dem Blickwinkel verschiedener Aufnahmen berechnet CAD die räumliche Lage der gemeinsamen Punkte und der Kameras. Ein Standortwechsel ist dafür erforderlich.").color(SUB));
            if s.lens.is_none(){
                ui.label(txt("Für die Berechnung fehlt ein Kameraprofil.").color(RED));
                if ui.button("Optik wählen").clicked(){self.page=Page::Setup}
            }else{
                ui.label(txt(format!("Optik   {}",s.profile.as_deref().unwrap_or("Manuell"))));
                ui.add_space(10.);
                ui.label(txt("Die Strecke von der ersten zur zweiten Kamera bildet die Einheit. Ohne gemessene Referenz bleiben Längen relativ.").color(SUB));
                ui.add_space(10.);
                if ui.add_enabled_ui(!s.links.is_empty(),|ui|button(ui,198.,"Geometrie berechnen",true)).inner.clicked(){
                    action=Some(Work::Geometry(b.clone()));
                }
            }});
            if let Some(job) = action {
                self.launch(ui.ctx(), job);
            }
            return;
        };
        let m = &r.model;
        let v = &mut self.space;
        let good = v.flags.iter().filter(|f| f.good()).count();
        let body = (h - 99.).max(105.);
        let side = (w * 0.28).clamp(173., 310.);
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                format!(
                    "{} Kameras   ·   {} Raumpunkte",
                    m.poses.len(),
                    m.points.len()
                ),
                15.,
            ));
            ui.label(
                txt(format!("   RMS {} px", decimal(m.rms(), 2)))
                    .size(13.)
                    .color(SUB),
            );
            if w > 740. {
                ui.label(
                    txt(format!("   {} ohne Warnung", good))
                        .size(13.)
                        .color(TEAL),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Von oben").clicked() {
                    v.reset(true)
                }
                if ui.button("Schräg").clicked() {
                    v.reset(false)
                }
            });
        });
        let mut compare = None;
        ui.horizontal_top(|ui| {
            v.render(ui, m, w - side - ui.spacing().item_spacing.x, body);
            ui.allocate_ui_with_layout(vec2(side, body), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                ui.set_max_height(body);
                let track = &m.points[v.p];
                v.eye = v.eye.min(track.views.len() - 1);
                let n = track.views.len();
                ui.horizontal(|ui| {
                    if ui.button("‹").on_hover_text("Vorherige Sicht").clicked() {
                        v.eye = (v.eye + n - 1) % n
                    }
                    if ui.button("›").on_hover_text("Nächste Sicht").clicked() {
                        v.eye = (v.eye + 1) % n
                    }
                    let no = m.poses[track.views[v.eye].camera].frame.number;
                    ui.label(bold(format!("Bild {no} · {}/{n}", v.eye + 1), 13.));
                });
                let view = &track.views[v.eye];
                let idx = m.poses[view.camera].frame.number as usize - 1;
                let t = texture(ui.ctx(), &mut self.texture, b, idx);
                let ph = (body - 62.).min(side * 0.71).max(38.);
                let (box_, photo) = ui.allocate_exact_size(vec2(side, ph), Sense::click());
                let at = fit(box_, &t);
                image_rect(ui, at, &t);
                let q = uv(at, view.image.pixel, s.frames[idx].quality);
                for (radius, stroke, color) in
                    [(6., 3.2_f32, BG), (6., 1.65, GOLD), (1., 1., WHITE)]
                {
                    ui.painter()
                        .circle_stroke(q, radius, Stroke::new(stroke, color));
                }
                let k = v.eye.min(n.saturating_sub(2));
                let a = &track.views[k];
                let next = &track.views[k + 1];
                let pair = s.links.get(a.camera).and_then(|l| {
                    l.pair
                        .inliers
                        .iter()
                        .position(|t| t.ia == a.image.feature && t.ib == next.image.feature)
                });
                let go = ui.add_enabled(pair.is_some(), Button::new("Zum Bildpaar"));
                if photo.clicked() || go.clicked() {
                    compare = pair.map(|j| (a.camera, j))
                }
                if body - ph > 100. {
                    ui.label(
                        txt(format!("Abweichung {} px", decimal(view.error, 2)))
                            .size(13.)
                            .color(SUB),
                    );
                    ui.add(
                        Label::new(
                            txt(v.flags[v.p].label())
                                .size(12.)
                                .color(if v.flags[v.p].good() { TEAL } else { RED }),
                        )
                        .truncate(),
                    );
                }
            });
        });
        let t = &m.points[v.p];
        ui.horizontal_wrapped(|ui|{
            ui.label(bold(format!("Punkt {}  ·  {}",v.p+1,v.flags[v.p].label()),13.));
            ui.label(txt(format!("{}°   ·   max. {} px",decimal(t.angle,1),decimal(t.peak,2))).size(13.).color(SUB));
            if w>738.{ui.checkbox(&mut v.marks,"Sichtlinien");}
            if ui.add_enabled(good>0,egui::Checkbox::new(&mut v.reliable,format!("Ohne Warnung ({good})"))).on_hover_text("Ab drei Ansichten, ausreichendem Winkel und ohne erkannten Sichtkonflikt oder Tiefensprung. Noch keine metrische Prüfung.").changed()&&v.reliable&&!v.flags[v.p].good(){
                v.p=v.flags.iter().position(|f|f.good()).unwrap_or(0);v.eye=0;
            }
        });
        let mut clear = false;
        ui.horizontal(|ui|{
            if ui.button("Flächen").clicked(){self.page=Page::Dense}
            let open=ui.button("Ausgleich & Maße").clicked();if self.station.mark(ui,v)||open{self.page=Page::Measures}
            if w>860.{
                let prefix=self.station.results.scale.map(|x|format!("Basis {} mm",decimal(1000.*x,1))).unwrap_or_else(||"Ohne Maßstab · Basis = 1".into());
                ui.label(txt(prefix).size(12.).color(SUB));
            }
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                if ui.button("Raumtiefe entfernen").on_hover_text("Nur die berechnete Raumtiefe aus der Arbeitskopie entfernen. Bilder und Bildpaare bleiben erhalten.").clicked(){
                    clear=true
                }
            });
        });
        if clear {
            let b = self.batch.as_mut().unwrap();
            b.choice.depth = None;
            self.space = Space::default();
            self.station = massstab::Station::default();
            self.heat = Default::default();
            self.dirty = true;
            self.notify(false,"Raumtiefe und zugehörige Maßbelege aus dem Entwurf entfernt. Gespeicherte Daten bleiben bis zur Übernahme bestehen.");
        }
        if let Some((l, k)) = compare {
            self.left = l;
            self.point = Some(k);
            self.page = Page::Compare;
        }
    }
}
