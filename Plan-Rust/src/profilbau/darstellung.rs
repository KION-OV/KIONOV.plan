use super::ausgabe::Section;
use super::*;
use crate::{
    app::{bold, sem, txt, INK, NAVY, PAPER, SUB, TEAL},
    raum::werkstueck::Piece,
};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Layout, Painter, Pos2, Rect, Sense, Shape, Stroke,
    Ui, Vec2,
};
use geometriekern::{koerper::Position, Bounds};
const RUST: Color32 = Color32::from_rgb(157, 72, 17);
const GRID: Color32 = Color32::from_rgb(227, 235, 240);
struct Bake {
    piece: Piece,
    q: Quantities,
    shape: Profile,
    bounds: Bounds,
    section: R<Section>,
    section3: Vec<Vec<Position>>,
    fraction: f64,
    faces: usize,
    mesh_volume: f64,
}
impl Bake {
    fn new(ui: &Ui, v: &Body, book: &crate::profil::Registry, eps: f64, part: f64) -> R<Self> {
        let g = v.geometry(book)?;
        let skin = g.skin(eps, 120000).map_err(explain)?;
        let mut out = Self {
            piece: Piece::new(ui.ctx(), &skin),
            q: g.quantities,
            shape: g.profile().clone(),
            bounds: g.properties().bounds,
            section: Err(String::new()),
            section3: vec![],
            fraction: part,
            faces: skin.faces.len(),
            mesh_volume: skin.signed_volume(),
        };
        out.update(&g, part);
        Ok(out)
    }
    fn update(&mut self, model: &Solid<'_>, fraction: f64) {
        self.fraction = fraction;
        self.section3.clear();
        self.section = Section::from(model, fraction);
        if let Ok(section) = &self.section {
            for ring in section.profile.iter().flat_map(|q| q.rings()) {
                if let Ok(poly) = ring.polyline(0.0007, 8192) {
                    self.section3
                        .push(poly.iter().map(|p| [p.x, p.y, section.z]).collect())
                }
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Space,
    Profile,
    Slice,
}
pub(super) struct View {
    pub mode: Mode,
    pub fraction: f64,
    pub resolution: usize,
    pub plane: bool,
    cache: Option<(Body, usize, R<Bake>)>,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: Vec2,
}
impl Default for View {
    fn default() -> Self {
        Self {
            mode: Mode::Space,
            fraction: 0.5,
            resolution: 1,
            plane: false,
            cache: None,
            yaw: -0.57,
            pitch: 0.73,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }
}
impl View {
    pub fn eps(&self) -> f64 {
        [0.01, modell::DISPLAY, 0.0002][self.resolution]
    }
    pub fn fit(&mut self) {
        self.yaw = -0.57;
        self.pitch = 0.73;
        self.zoom = 1.;
        self.pan = Vec2::ZERO
    }
    fn current(&self) -> Option<&Bake> {
        self.cache.as_ref()?.2.as_ref().ok()
    }
    pub fn update(&mut self, ui: &Ui, model: &R<Body>, profiles: &crate::profil::Registry) {
        let Ok(v) = model else {
            self.cache = None;
            return;
        };
        if self
            .cache
            .as_ref()
            .is_none_or(|(q, k, _)| q != v || self.resolution != *k)
        {
            let view = Bake::new(ui, v, profiles, self.eps(), self.fraction);
            self.cache = Some((v.clone(), self.resolution, view))
        } else if let Some((_, _, Ok(m))) = self.cache.as_mut() {
            if self.fraction != m.fraction {
                if let Ok(g) = v.geometry(profiles) {
                    m.update(&g, self.fraction)
                }
            }
        }
    }
    pub fn status(&self) -> R<Quantities> {
        let value = &self.cache.as_ref().ok_or("Erst die Zeichnung wählen.")?.2;
        value.as_ref().map(|q| q.q).map_err(Clone::clone)
    }
    pub fn mesh(&self) -> Option<(usize, f64)> {
        self.current().map(|g| (g.faces, g.mesh_volume))
    }
    pub fn section(&self) -> Option<&R<Section>> {
        self.current().map(|q| &q.section)
    }
    pub fn toolbar(&mut self, ui: &mut Ui, w: f32) {
        let last = self.mode;
        ui.horizontal(|ui| {
            ui.set_height(30.);
            ui.selectable_value(&mut self.mode, Mode::Space, "3D");
            ui.selectable_value(&mut self.mode, Mode::Profile, "Querschnitt");
            ui.selectable_value(&mut self.mode, Mode::Slice, "Schnitt");
            if self.mode == Mode::Space {
                ui.checkbox(&mut self.plane, "Schnitthöhe");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Einpassen").clicked() {
                    self.fit()
                }
                if w > 580. {
                    ui.label(
                        txt(
                            if self.mode == Mode::Space
                                && self.current().is_some_and(|q| q.piece.hardware())
                            {
                                "GPU"
                            } else if self.mode == Mode::Space {
                                "3D"
                            } else {
                                "Kontur"
                            },
                        )
                        .size(12.5)
                        .color(SUB),
                    );
                }
            });
        });
        if self.mode != last {
            self.fit()
        }
    }
    fn measure(&self, ui: &mut Ui, w: f32, h: f32) {
        if h < 220. {
            return;
        }
        if let Some(q) = self.current() {
            ui.horizontal(|ui| {
                ui.set_height(28.);
                ui.label(bold(mass(q.q.volume), 15.).color(TEAL))
                    .on_hover_text("Nettovolumen aus den Profilmaßen");
                if w > 415. {
                    ui.label(
                        txt(format!("Profil  {}", area(q.q.section_area)))
                            .size(13.5)
                            .color(INK),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Ok(s) = &q.section {
                        ui.label(bold(format!("Schnitt  {}", area(s.area)), 13.5).color(
                            if self.mode == Mode::Slice || self.plane {
                                RUST
                            } else {
                                SUB
                            },
                        ));
                    }
                });
            });
        }
    }
    pub fn canvas(&mut self, ui: &mut Ui, w: f32, h: f32, item: &R<Body>) {
        ui.set_width(w);
        ui.set_min_height(h);
        let start = ui.cursor().min.y;
        self.toolbar(ui, w);
        self.measure(ui, w, h);
        if (self.mode == Mode::Slice || self.plane && self.mode == Mode::Space)
            && self.current().is_some()
        {
            let q = self.status().unwrap();
            let mut z = (q.z0 + self.fraction * q.height) * 1000.;
            ui.horizontal(|ui| {
                ui.label(txt("Schnitthöhe").size(13.).color(SUB));
                ui.spacing_mut().slider_width = (w - 279.).clamp(70., 420.);
                if ui
                    .add(
                        egui::Slider::new(&mut z, (q.z0 * 1000.)..=(q.z1 * 1000.))
                            .max_decimals(4)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    self.fraction = ((z * 0.001 - q.z0) / q.height).clamp(0., 1.);
                    ui.ctx().request_repaint();
                }
                if w >= 493. && ui.button("Mitte").clicked() {
                    self.fraction = 0.5
                }
            });
        }
        let left = h - (ui.cursor().min.y - start);
        let (rect, res) =
            ui.allocate_exact_size(vec2(w - 2., left.max(46.)), Sense::click_and_drag());
        let pen = ui.painter_at(rect);
        pen.rect_filled(rect, 3., PAPER);
        let fault = match item {
            Err(e) => Some(e.as_str()),
            Ok(_) => match &self.cache {
                Some((_, _, Err(e))) => Some(e.as_str()),
                _ => None,
            },
        };
        if let Some(e) = fault {
            if item.as_ref().is_err() && e.starts_with("Zuerst") {
                empty(&pen, rect)
            } else {
                message(&pen, rect, e)
            }
            return;
        }
        if res.double_clicked() {
            self.fit()
        }
        if res.dragged() {
            let delta = ui.input(|e| e.pointer.delta());
            if self.mode != Mode::Space || ui.input(|e| e.modifiers.shift) {
                self.pan += delta
            } else {
                self.yaw += delta.x * 0.009;
                self.pitch = (self.pitch + delta.y * 0.009).clamp(0.06, 1.57)
            }
        }
        if let Some(cursor) = ui
            .input(|e| e.pointer.hover_pos())
            .filter(|q| rect.contains(*q) && res.hovered())
        {
            let dy = ui.input(|e| e.smooth_scroll_delta.y);
            if dy.abs() > 0.01 {
                let z = (self.zoom * (dy / 235.).exp()).clamp(0.35, 100.);
                self.pan =
                    cursor - rect.center() - (cursor - rect.center() - self.pan) * (z / self.zoom);
                self.zoom = z;
            }
        }
        let Some((v, _, Ok(b))) = self.cache.as_mut() else {
            return;
        };
        let r = rect.shrink2(vec2(9., (rect.height() * 0.06).min(21.)));
        grid(&pen, rect);
        let mut rate = 0.;
        if self.mode == Mode::Space {
            let state = [
                self.yaw,
                self.pitch,
                self.zoom,
                self.pan.x / r.width(),
                self.pan.y / r.height(),
            ];
            rate = b.piece.paint(
                &pen.with_clip_rect(r),
                r,
                state,
                if self.plane { &b.section3 } else { &[] },
            );
            if rect.height() > 156. {
                axes(&pen, rect, self.yaw, self.pitch)
            }
        } else if self.mode == Mode::Profile {
            let mut bounds = b.bounds;
            let axis = if let Motion::Revolve { inner, .. } = v.form.motion {
                let x = b.bounds.lo.x - inner;
                bounds.add(p(x, b.bounds.lo.y));
                Some(x)
            } else {
                None
            };
            rate = flat(
                &pen,
                rect,
                bounds,
                std::slice::from_ref(&b.shape),
                axis,
                self.pan,
                self.zoom,
                false,
            )
        } else {
            match &b.section {
                Err(s) => message(&pen, rect, s),
                Ok(q) => {
                    let mut bounds = None::<Bounds>;
                    for g in &q.profile {
                        if let Ok(m) = g.measure() {
                            if let Some(b) = bounds.as_mut() {
                                b.add(m.bounds.lo);
                                b.add(m.bounds.hi)
                            } else {
                                bounds = Some(m.bounds)
                            }
                        }
                    }
                    if let Some(b) = bounds {
                        rate = flat(&pen, rect, b, &q.profile, None, self.pan, self.zoom, true)
                    } else {
                        message(&pen, rect, "In dieser Ebene entsteht keine Schnittfläche.")
                    }
                }
            }
        }
        if rect.height() > 124. && rate > 0. {
            ruler(&pen, rect, rate)
        }
    }
}
pub(crate) fn message(pen: &Painter, r: Rect, s: &str) {
    let label = pen.layout(s.to_owned(), sem(14.), INK, (r.width() - 110.).max(40.));
    pen.galley(r.center() - label.size() * 0.5, label, INK);
}
fn empty(pen: &Painter, r: Rect) {
    grid(pen, r);
    if r.height() < 165. {
        message(pen, r, "Ein Profil zeichnen oder ein Beispiel wählen.");
        return;
    }
    let ctr = r.center() - vec2(0., 25.);
    let points = [
        vec2(-68., -7.),
        vec2(9., -43.),
        vec2(67., -14.),
        vec2(-10., 22.),
    ];
    let top = points.map(|d| ctr + d);
    let bottom = top.map(|q| q + vec2(0., 29.));
    for (a, b, tone) in [(0, 3, TEAL), (3, 2, Color32::from_rgb(52, 151, 164))] {
        pen.add(Shape::convex_polygon(
            vec![top[a], top[b], bottom[b], bottom[a]],
            tone,
            Stroke::new(1.3_f32, NAVY),
        ));
    }
    pen.add(Shape::convex_polygon(
        top.to_vec(),
        Color32::from_rgb(177, 227, 232),
        Stroke::new(1.3_f32, NAVY),
    ));
    pen.text(
        ctr + vec2(0., 72.),
        Align2::CENTER_CENTER,
        "Ein Profil zeichnen oder ein Beispiel wählen.",
        sem(14.),
        INK,
    );
}
pub(crate) fn grid(pen: &Painter, r: Rect) {
    for i in 0..=(r.width() / 52.) as i32 {
        let x = r.left() + 52. * i as f32;
        pen.vline(x, r.y_range(), Stroke::new(0.55_f32, GRID));
    }
    for i in 0..=(r.height() / 52.) as i32 {
        let y = r.top() + 52. * i as f32;
        pen.hline(r.x_range(), y, Stroke::new(0.55_f32, GRID));
    }
}
pub(crate) fn axes(pen: &Painter, r: Rect, yaw: f32, pitch: f32) {
    let origin = r.left_top() + vec2(48., 46.);
    let (s, c) = yaw.sin_cos();
    let (h, k) = pitch.sin_cos();
    for (d, t, color) in [
        (vec2(c, h * s), "X", RUST),
        (vec2(-s, h * c), "Y", TEAL),
        (vec2(0., -k), "Z", NAVY),
    ] {
        let q = origin + d * 28.;
        pen.line_segment([origin, q], Stroke::new(1.3_f32, color));
        pen.text(
            q + d.normalized() * 9.,
            Align2::CENTER_CENTER,
            t,
            sem(11.5),
            color,
        );
    }
    pen.circle_filled(origin, 2., INK);
}
pub(crate) fn ruler(pen: &Painter, r: Rect, k: f32) {
    let step = 10f32.powf((87. / k).log10().floor());
    let bar = if 5. * step * k <= 96. {
        5. * step
    } else if 2. * step * k <= 96. {
        2. * step
    } else {
        step
    };
    let q = r.left_bottom() + vec2(16., -15.);
    let end = q + vec2(bar * k, 0.);
    pen.rect_filled(
        Rect::from_min_max(q - vec2(8., 26.), q + vec2((bar * k + 7.).max(72.), 7.)),
        3.,
        Color32::from_white_alpha(231),
    );
    pen.line_segment([q, end], Stroke::new(1.35_f32, INK));
    for a in [q, end] {
        pen.line_segment([a - vec2(0., 5.), a], Stroke::new(1.35_f32, INK));
    }
    let name = if bar < 1. {
        format!("{} mm", f(bar as f64 * 1000., 3))
    } else {
        meter(bar as f64)
    };
    pen.text(q + vec2(0., -7.), Align2::LEFT_BOTTOM, name, sem(11.5), INK);
}
fn flat(
    pen: &Painter,
    r: Rect,
    b: Bounds,
    paths: &[Profile],
    axis: Option<f64>,
    pan: Vec2,
    zoom: f32,
    slice: bool,
) -> f32 {
    let mid = b.middle();
    let side = b.size();
    let scale = (((r.width() - 114.).max(56.) as f64 / side.x)
        .min((r.height() - 106.).max(32.) as f64 / side.y)
        * zoom as f64)
        .max(0.00001);
    let at = |q: Point| {
        r.center()
            + pan
            + vec2(
                ((q.x - mid.x) * scale) as f32,
                ((q.y - mid.y) * scale) as f32,
            )
    };
    let tone = if slice { RUST } else { TEAL };
    if let Some(x) = axis {
        let x = at(p(x, 0.)).x;
        pen.vline(x, r.y_range(), Stroke::new(1.4_f32, RUST));
        pen.text(
            pos2(x + 9., r.top() + 18.),
            Align2::LEFT_CENTER,
            "Achse",
            sem(12.),
            RUST,
        );
    }
    for g in paths {
        let v = g
            .rings()
            .filter_map(|s| s.polyline((0.2 / scale).max(1e-8), 65536).ok())
            .map(|pts| pts.into_iter().map(at).collect::<Vec<Pos2>>())
            .collect::<Vec<_>>();
        let mut mesh = egui::epaint::Mesh::default();
        crate::planbild::fill_segments(&mut mesh, v.iter().flat_map(|r| r.windows(2)), r);
        for a in &mut mesh.vertices {
            a.color = if slice {
                Color32::from_rgb(248, 217, 193)
            } else {
                Color32::from_rgb(185, 230, 233)
            }
        }
        if !mesh.indices.is_empty() {
            pen.add(Shape::mesh(mesh));
        }
        for line in v {
            pen.add(Shape::line(line, Stroke::new(1.9_f32, tone)));
        }
    }
    let min = at(b.lo);
    let max = at(b.hi);
    if axis.is_none() && max.x - min.x >= 52. && r.height() > 146. {
        let y = min.y - 22.;
        pen.hline(min.x..=max.x, y, Stroke::new(1_f32, SUB));
        for x in [min.x, max.x] {
            pen.vline(x, (y - 5.)..=(min.y - 4.), Stroke::new(1_f32, SUB));
            pen.circle_filled(pos2(x, y), 2.1, INK);
        }
        let center = pos2((min.x + max.x) * 0.5, y);
        let t = format!("{} mm", f(side.x * 1000., 2));
        pen.rect_filled(
            Rect::from_center_size(center, vec2((t.len() * 8 + 10) as f32, 19.)),
            3.,
            Color32::WHITE,
        );
        pen.text(center, Align2::CENTER_CENTER, t, sem(12.), INK);
    }
    scale as f32
}
