use super::*;
use crate::profilbau::darstellung::{axes, grid, message, ruler};
use crate::{
    app::{sem, txt, INK, PAPER, RED, SUB, TEAL},
    raum::werkstueck::Piece,
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2,
};
mod griffe;
mod schnitt;
const WARM: Color32 = Color32::from_rgb(157, 72, 17);
const FAINT: Color32 = Color32::from_rgb(135, 154, 166);
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Space,
    Front,
    Cut,
    Plan,
}
impl Mode {
    pub const ALL: [Self; 4] = [Self::Space, Self::Cut, Self::Front, Self::Plan];
    pub fn label(self) -> &'static str {
        match self {
            Self::Space => "3D",
            Self::Front => "Ansicht",
            Self::Cut => "Schnitt",
            Self::Plan => "Grundriss",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Projection {
    origin: Pos2,
    run: Vec2,
    across: Vec2,
    rise: Vec2,
}
impl Projection {
    fn at(self, x: f64, y: f64, z: f64) -> Pos2 {
        self.origin + self.run * x as f32 + self.across * y as f32 + self.rise * z as f32
    }
    fn rates(&self) -> f32 {
        self.run
            .length()
            .max(self.across.length())
            .max(self.rise.length())
    }
    fn fit(r: Rect, b: &Basis, mode: Mode, pan: Vec2, zoom: f32) -> Self {
        let full = b.length;
        let side = b.wall.thick;
        // Das Einpassen muss auch den Öffnungsbogen der Türen einschließen.
        // Der Umriss bezieht sich auf den Ausgangsstand. So ändert sich der
        // Maßstab nicht während einer Griffbewegung.
        let mut lower = -side * 0.5;
        let mut upper = side * 0.5;
        if mode == Mode::Plan {
            for door in b
                .neighbours
                .iter()
                .chain(std::iter::once(&b.original))
                .filter(|q| q.kind == Kind::Door)
            {
                let extent = dot(door.b - door.a, b.axis) * door.swing();
                lower = lower.min(extent);
                upper = upper.max(extent)
            }
        }
        let offset = (upper + lower) * 0.5;
        let side = upper - lower;
        let tall = b.wall.height;
        let (w, h) = match mode {
            Mode::Cut => ((side * 2.2).max(0.7), tall),
            Mode::Plan => (
                full * b.axis.x.abs() + side * b.axis.y.abs(),
                full * b.axis.y.abs() + side * b.axis.x.abs(),
            ),
            _ => (full, tall),
        };
        let k = ((r.width() - 192.).max(40.) as f64 / w)
            .min((r.height() - 144.).max(40.) as f64 / h)
            * zoom as f64;
        let x = vec2(k as f32, 0.);
        let y = vec2(0., k as f32);
        let (run, across, rise) = match mode {
            Mode::Cut => (Vec2::ZERO, x, -y),
            Mode::Plan => (
                x * b.axis.x as f32 + y * b.axis.y as f32,
                x * b.normal.x as f32 + y * b.normal.y as f32,
                Vec2::ZERO,
            ),
            _ => (x, Vec2::ZERO, -y),
        };
        let origin = r.center() + pan
            - run * (full as f32 * 0.5)
            - rise * (tall as f32 * 0.5)
            - across * offset as f32;
        Self {
            origin,
            run,
            across,
            rise,
        }
    }
    fn space(piece: &Piece, r: Rect, view: [f32; 5], b: &Basis) -> Self {
        let p = |v: Pt, z: f64| [v.x, v.y, z];
        let a = b.wall.a;
        let [origin, run, across, rise] = piece.screen(
            r,
            view,
            [p(a, 0.), p(a + b.axis, 0.), p(a + b.normal, 0.), p(a, 1.)],
        );
        Self {
            origin,
            run: run - origin,
            across: across - origin,
            rise: rise - origin,
        }
    }
    fn delta(&self, axis: Axis) -> Vec2 {
        if axis.vertical() {
            self.rise
        } else {
            self.run
        }
    }
    fn motion(&self, axis: Axis, delta: Vec2) -> Option<f64> {
        let v = self.delta(axis);
        let size = v.length_sq();
        if size < 4.0 {
            return None;
        }
        Some((delta.dot(v) / size) as f64)
    }
}
#[derive(Clone, Copy)]
struct Drag {
    at: Pos2,
    axis: Axis,
    base: Size,
    first: Projection,
    ratio: f64,
    step: f64,
}
impl Drag {
    fn proposed(&self, pos: Pos2, s: Station, h: Hold) -> Option<Size> {
        let d = self.first.motion(self.axis, pos - self.at)?;
        let value = self.base.get(self.axis, s) + d * self.ratio;
        let k = self.step;
        if d.abs() < 1e-10 {
            return Some(self.base);
        }
        let next = if k > 0. {
            (value / k).round() * k
        } else {
            (value * 1e6).round() * 1e-6
        };
        Some(self.base.with(self.axis, next, s, h))
    }
}
#[derive(Default)]
pub(super) struct Input {
    pub size: Option<Size>,
    pub edit: Option<Axis>,
}
struct Body {
    size: Size,
    piece: Piece,
    layers: crate::schichten::Wand,
}
impl Body {
    fn bake(c: &egui::Context, p: &Plan, b: &Basis, s: Size) -> R<Self> {
        let item = b.item(s)?;
        let piece = Piece::opening(c, &p.doc, &p.book, &b.wall, &item, &b.neighbours)?;
        let mut cuts = b.neighbours.iter().collect::<Vec<_>>();
        cuts.push(&item);
        let layers = crate::schichten::einzelwand(&p.doc, &p.book, &b.wall, &cuts)
            .ok_or("Das Wandprofil fehlt.")?;
        Ok(Self {
            size: s,
            piece,
            layers,
        })
    }
}
pub(super) struct View {
    pub mode: Mode,
    pub step: f64,
    pub ghost: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pan: Vec2,
    drag: Option<Drag>,
    model: Option<Body>,
    pub hot: Option<Axis>,
    pub fault: String,
    #[cfg(test)]
    pub marks: Vec<(Axis, Pos2, Pos2, Vec2, f64)>,
}
impl Default for View {
    fn default() -> Self {
        Self {
            mode: Mode::Space,
            step: 0.005,
            ghost: true,
            yaw: -0.37,
            pitch: 0.32,
            zoom: 1.,
            pan: Vec2::ZERO,
            drag: None,
            model: None,
            hot: None,
            fault: String::new(),
            #[cfg(test)]
            marks: vec![],
        }
    }
}
impl View {
    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.yaw = -0.37;
        self.pitch = 0.32;
        self.drag = None
    }
    pub fn choose(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.fit()
        }
    }
    pub fn toolbar(&mut self, ui: &mut Ui, w: f32) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for k in Mode::ALL {
                if ui.selectable_label(k == self.mode, k.label()).clicked() {
                    self.choose(k)
                }
            }
            if ui.button("Einpassen").clicked() {
                self.fit()
            }
            if w > 593. {
                ui.checkbox(&mut self.ghost, "Ausgangslage");
            }
            if w > 732. {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("Griffraster")
                        .width(79.)
                        .selected_text(if self.step == 0. {
                            "Frei".to_string()
                        } else {
                            mm(self.step)
                        })
                        .show_ui(ui, |ui| {
                            for n in [0., 1., 5., 10., 25., 50., 100.] {
                                ui.selectable_value(
                                    &mut self.step,
                                    n * 0.001,
                                    if n == 0. {
                                        "Frei".to_string()
                                    } else {
                                        mm(n * 0.001)
                                    },
                                );
                            }
                        });
                    ui.label(txt("Raster").size(13.).color(SUB));
                });
            }
        });
    }
}

impl View {
    pub fn hardware(&self) -> Option<bool> {
        self.model.as_ref().map(|m| m.piece.hardware())
    }
    pub fn canvas(
        &mut self,
        ui: &mut Ui,
        w: f32,
        h: f32,
        p: &Plan,
        b: &Basis,
        v: Size,
        s: Station,
        hold: Hold,
        focus: Axis,
        editable: bool,
    ) -> Input {
        let mut out = Input::default();
        ui.set_width(w);
        ui.set_min_height(h);
        let y = ui.cursor().min.y;
        self.toolbar(ui, w);
        let left = h - (ui.cursor().min.y - y);
        let (r, response) = ui.allocate_exact_size(
            vec2((w - 2.).max(40.), left.max(46.)),
            Sense::click_and_drag(),
        );
        let pen = ui.painter_at(r);
        pen.rect_filled(r, 3., PAPER);
        grid(&pen, r);
        self.fault = b.valid(v).err().unwrap_or_default();
        let wanted = if self.fault.is_empty() {
            Some(v)
        } else if self.model.is_none() {
            Some(b.prior)
        } else {
            None
        };
        if let Some(size) = wanted.filter(|q| self.model.as_ref().is_none_or(|u| !u.size.same(q))) {
            match Body::bake(ui.ctx(), p, b, size) {
                Ok(obj) => self.model = Some(obj),
                Err(err) => self.fault = err,
            }
        }
        let Some(body) = self.model.as_mut() else {
            message(&pen, r, &self.fault);
            return out;
        };
        let shown = body.size;
        let mode = self.mode;
        let space = mode == Mode::Space;
        let pointer = ui.input(|e| e.pointer.hover_pos());
        let over = pointer.filter(|&pt| response.hovered() && r.contains(pt));
        if let Some(cursor) = over.filter(|_| self.drag.is_none()) {
            let dy = ui.input(|e| e.smooth_scroll_delta.y);
            if dy.abs() > 0.01 {
                let z = (self.zoom * (dy / 235.).exp()).clamp(0.35, 80.);
                self.pan = cursor - r.center() - (cursor - r.center() - self.pan) * (z / self.zoom);
                self.zoom = z;
            }
        }
        let face = if self.yaw.cos() >= 0. { 1. } else { -1. };
        let cam = if space {
            let yaw = self.yaw - b.axis.y.atan2(b.axis.x) as f32;
            let state = [
                yaw,
                self.pitch,
                self.zoom * 0.83,
                self.pan.x / r.width(),
                self.pan.y / r.height(),
            ];
            body.piece.paint(&pen, r, state, &[]);
            if r.height() > 170. {
                axes(&pen, r, yaw, self.pitch)
            }
            Projection::space(&body.piece, r, state, b)
        } else {
            let cam = Projection::fit(r, b, mode, self.pan, self.zoom);
            match mode {
                Mode::Cut => schnitt::section(&pen, cam, b, shown, &body.layers),
                Mode::Plan => schnitt::plan(&pen, cam, b, shown, &body.layers),
                _ => schnitt::front(&pen, cam, b, shown, &body.layers),
            }
            cam
        };
        if r.width() > 340. && r.height() > 190. {
            ruler(&pen, r, cam.rates())
        }
        if self.ghost && !b.prior.same(&shown) {
            schnitt::previous(&pen, cam, b.prior, b, mode, face)
        }
        let handles = griffe::handles(r, cam, b, shown, s, mode, face);
        #[cfg(test)]
        {
            self.marks = handles
                .iter()
                .map(|m| {
                    (
                        m.axis,
                        m.handle,
                        m.label.center(),
                        cam.delta(m.axis),
                        m.ratio,
                    )
                })
                .collect();
        }
        let hit = |pos: Pos2| {
            handles
                .iter()
                .filter(|m| m.hit(pos))
                .min_by(|a, b| a.handle.distance(pos).total_cmp(&b.handle.distance(pos)))
        };
        if !editable {
            self.drag = None
        }
        let can = editable && self.fault.is_empty();
        self.hot = self
            .drag
            .map(|d| d.axis)
            .or_else(|| over.and_then(hit).map(|m| m.axis));
        if can {
            if let Some(q) = over.and_then(hit) {
                ui.ctx().set_cursor_icon(
                    if q.label.contains(over.unwrap()) || cam.delta(q.axis).length() < 2. {
                        egui::CursorIcon::PointingHand
                    } else {
                        egui::CursorIcon::Grab
                    },
                );
            }
            if response.clicked() {
                out.edit = response
                    .interact_pointer_pos()
                    .and_then(hit)
                    .map(|m| m.axis)
            }
            if response.drag_started() {
                if let Some(pt) = ui
                    .input(|e| e.pointer.press_origin())
                    .filter(|&pt| r.contains(pt))
                {
                    if let Some(mark) = hit(pt) {
                        if cam.delta(mark.axis).length() >= 2. {
                            self.drag = Some(Drag {
                                at: pt,
                                first: cam,
                                axis: mark.axis,
                                base: v,
                                ratio: mark.ratio,
                                step: self.step,
                            })
                        }
                    }
                }
            }
        }
        if let Some(d) = self.drag {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(pt) = response.interact_pointer_pos().or(pointer) {
                if let Some(candidate) = d.proposed(pt, s, hold) {
                    if !candidate.same(&v) {
                        out.size = Some(candidate);
                        out.edit = Some(d.axis);
                        ui.ctx().request_repaint();
                    }
                }
            }
            if response.drag_stopped() || !ui.input(|e| e.pointer.any_down()) {
                self.drag = None
            }
        } else if response.dragged() {
            let delta = ui.input(|e| e.pointer.delta());
            if !space || ui.input(|e| e.modifiers.shift) {
                self.pan += delta
            } else {
                self.yaw += delta.x * 0.009;
                self.pitch = (self.pitch + delta.y * 0.009).clamp(0.06, 1.53)
            }
            ui.ctx().request_repaint()
        }
        let selected = self.drag.map(|d| d.axis).unwrap_or(focus);
        for m in &handles {
            griffe::witness(&pen, m, m.axis == selected, Some(m.axis) == self.hot)
        }
        for m in &handles {
            griffe::paint(
                &pen,
                m,
                m.axis == selected,
                Some(m.axis) == self.hot,
                can && cam.delta(m.axis).length() >= 2.,
            )
        }
        if !self.fault.is_empty() {
            pen.rect_filled(r, 3., Color32::from_rgba_unmultiplied(246, 249, 250, 124));
            let title = pen.layout(
                "Letzte gültige Lage".into(),
                sem(14.),
                RED,
                (r.width() - 26.).max(40.),
            );
            let rect = Rect::from_center_size(
                pos2(r.center().x, r.top() + 21.),
                title.size() + vec2(16., 10.),
            );
            pen.rect_filled(rect, 4., Color32::WHITE);
            pen.galley(rect.center() - title.size() * 0.5, title, RED);
        }
        if response.double_clicked() && self.hot.is_none() {
            self.fit()
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projektion_unter_gedrehter_kamera_und_feste_breite() {
        let v = Size {
            left: 1.,
            width: 1.6,
            sill: 0.75,
            height: 1.4,
        };
        for r in [vec2(110., 37.), vec2(-98., -70.), vec2(0., -50.)] {
            let cam = Projection {
                origin: pos2(735., 618.),
                run: r,
                rise: vec2(0., -54.),
                across: Vec2::ZERO,
            };
            let t = cam.origin + r * 1.25;
            for (s, k) in [
                (Station::Start, 1.),
                (Station::Center, 2.),
                (Station::End, -1.),
            ] {
                let moving = Drag {
                    at: t,
                    axis: Axis::Width,
                    base: v,
                    first: cam,
                    ratio: k,
                    step: 0.005,
                };
                let after = moving.proposed(t + r * 0.135, s, Hold::Height).unwrap();
                assert!((after.width - v.width - 0.135 * k).abs() < 1e-8);
                assert!((after.x(s) - v.x(s)).abs() < 1e-8);
            }
            let side = Projection {
                run: vec2(0.1, 0.),
                ..cam
            };
            assert!(side.motion(Axis::Along, vec2(5., 25.)).is_none());
        }
    }
}
