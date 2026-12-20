use super::*;
use egui::{vec2, Align2, Color32, FontId, Mesh, Pos2, Rect, Sense, Stroke, Vec2};
const AMBER: Color32 = Color32::from_rgb(204, 96, 26);
const NAVY: Color32 = Color32::from_rgb(24, 43, 65);
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Visible {
    Base,
    Other,
    #[default]
    Both,
}
impl Visible {
    fn show(self, second: bool) -> bool {
        self == Self::Both || (self == Self::Other) == second
    }
}
#[derive(Clone, Copy)]
pub(super) struct View {
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    pub(super) zoom: f32,
    pub(super) pan: Vec2,
    pub visible: Visible,
    pub raw: bool,
    pub mark: Option<(bool, Point)>,
    pub pick: Option<bool>,
}
impl Default for View {
    fn default() -> Self {
        Self {
            yaw: -0.49,
            pitch: 0.59,
            zoom: 1.,
            pan: Vec2::ZERO,
            visible: Visible::Both,
            raw: false,
            mark: None,
            pick: None,
        }
    }
}
struct Camera {
    right: Xyz,
    up: Xyz,
    center: Xyz,
    origin: Pos2,
    factor: f32,
}
impl Camera {
    fn new(scene: &Scene, v: &View, r: Rect, pose: Rigid) -> Self {
        let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for (i, s) in [scene.base.as_ref(), scene.other.as_ref()]
            .into_iter()
            .enumerate()
        {
            let Some(s) = s else { continue };
            if !v.visible.show(i == 1) {
                continue;
            }
            for sample in s.points.iter() {
                let p = sample.xyz;
                let q = if i == 1 { pose.map(p) } else { p };
                for j in 0..3 {
                    min[j] = min[j].min(q[j]);
                    max[j] = max[j].max(q[j]);
                }
            }
        }
        let center: Xyz = std::array::from_fn(|j| (min[j] + max[j]) * 0.5);
        let (s, c) = (v.yaw as f64).sin_cos();
        let (h, d) = (v.pitch as f64).sin_cos();
        let right = [c, -s, 0.];
        let up = [s * h, c * h, d];
        let extent = |a: Xyz| {
            (0..3)
                .map(|k| a[k].abs() * (max[k] - min[k]))
                .sum::<f64>()
                .max(0.01) as f32
        };
        let factor = (r.width() / extent(right)).min(r.height() / extent(up)) * 0.88 * v.zoom;
        Self {
            right,
            up,
            center,
            origin: r.center() + v.pan,
            factor,
        }
    }
    fn map(&self, p: Xyz) -> Pos2 {
        let v = |a: Xyz| {
            ((p[0] - self.center[0]) * a[0]
                + (p[1] - self.center[1]) * a[1]
                + (p[2] - self.center[2]) * a[2]) as f32
        };
        self.origin + vec2(v(self.right), -v(self.up)) * self.factor
    }
}
impl Editor {
    fn pick_done(&mut self, second: bool, p: Point) {
        self.view.mark = Some((second, p));
        if self.view.pick != Some(second) {
            return;
        }
        self.view.pick = None;
        if let Some(t) = self.scene.ties.get_mut(self.selected) {
            if second {
                t.source = p.xyz
            } else {
                t.target = p.xyz
            }
            self.revise();
            self.page = Page::Points;
            self.notify(
                false,
                format!(
                    "Punkt {} aus Scan {} gesetzt. Nach dem Ergänzen erneut einpassen.",
                    p.row,
                    if second { "B" } else { "A" }
                ),
            );
        }
    }
    pub(super) fn plot(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let Some(_) = self.scene.base.as_ref() else {
            return;
        };
        let both = self.scene.other.is_some();
        let mut v = self.view;
        if !both {
            v.visible = Visible::Base
        }
        ui.horizontal(|ui| {
            if both {
                for (k, label) in [
                    (Visible::Base, "A"),
                    (Visible::Other, "B"),
                    (Visible::Both, "Beide"),
                ] {
                    if ui.selectable_label(k == v.visible, label).clicked() {
                        v.visible = k;
                        v.pick = None;
                        v.mark = None;
                        v.pan = Vec2::ZERO;
                        v.zoom = 1.;
                    }
                }
            }
            if ui.button("Von oben").clicked() {
                v.yaw = 0.;
                v.pitch = std::f32::consts::FRAC_PI_2;
                v.pan = Vec2::ZERO;
                v.zoom = 1.
            }
            if ui.button("Übersicht").clicked() {
                v = View::default()
            }
            if both && self.scene.fit.is_some() {
                ui.checkbox(&mut v.raw, "Vorher");
            }
        });
        let (r, response) =
            ui.allocate_exact_size(vec2(w, (h - 66.).max(105.)), Sense::click_and_drag());
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 5., Color32::from_rgb(242, 247, 249));
        let shift = ui.input(|s| s.modifiers.shift);
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
            || response.dragged() && shift
        {
            v.pan += response.drag_delta()
        } else if response.dragged() {
            let d = response.drag_delta();
            v.yaw += d.x * 0.008;
            v.pitch = (v.pitch + d.y * 0.009).clamp(-1.57, 1.571)
        }
        if response.double_clicked() {
            v.zoom = 1.;
            v.pan = Vec2::ZERO
        }
        if response.hovered() {
            let (scroll, z) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let zoom = (v.zoom * z * (scroll / 250.).exp()).clamp(0.15, 500.);
            let cursor = response.hover_pos().unwrap_or(r.center()) - r.center();
            v.pan = cursor - (cursor - v.pan) * (zoom / v.zoom);
            v.zoom = zoom;
        }
        let pose = if v.raw {
            Rigid::default()
        } else {
            self.scene.pose()
        };
        let cam = Camera::new(&self.scene, &v, r.shrink(8.), pose);
        let cursor = response
            .clicked()
            .then(|| response.interact_pointer_pos())
            .flatten();
        let mut best = None;
        let mut error = 13.;
        let mut mesh = Mesh::default();
        for (other, s, col) in [
            (false, &self.scene.base, TEAL),
            (true, &self.scene.other, AMBER),
        ] {
            let Some(s) = s else { continue };
            if !v.visible.show(other) {
                continue;
            }
            let stride = if response.dragged() {
                s.points.len().div_ceil(12500)
            } else {
                1
            };
            let dot = (cam.factor * 0.019).clamp(1.4, 3.);
            for (idx, p) in s.points.iter().enumerate() {
                if idx % stride.max(1) != 0 {
                    continue;
                }
                let at = cam.map(if other { pose.map(p.xyz) } else { p.xyz });
                if !r.contains(at) {
                    continue;
                }
                if let Some(x) = cursor {
                    let d = at.distance(x);
                    if d < error {
                        error = d;
                        best = Some((other, *p))
                    }
                }
                let s = if other && v.visible == Visible::Both {
                    0.47
                } else {
                    0.88
                };
                mesh.add_colored_rect(
                    Rect::from_center_size(at, Vec2::splat(dot)),
                    col.gamma_multiply(s),
                );
            }
        }
        painter.add(egui::Shape::mesh(mesh));
        for (i, t) in self.scene.ties.iter().enumerate() {
            let a = cam.map(t.target);
            let b = cam.map(pose.map(t.source));
            if v.visible == Visible::Both && a.distance(b) > 5. {
                painter.line_segment([a, b], Stroke::new(1.3_f32, RED));
            }
            let at = if v.visible == Visible::Other { b } else { a };
            if !r.contains(at) {
                continue;
            }
            if i == self.selected {
                painter.circle_stroke(at, 9., Stroke::new(2.0_f32, NAVY));
            }
            let col = if t.role == Role::Check { AMBER } else { NAVY };
            painter.circle_filled(at, 5., Color32::WHITE);
            painter.circle_stroke(at, 4., Stroke::new(2.0_f32, col));
            let pos = at + vec2(8., -10.);
            let text = painter.layout_no_wrap(t.id.clone(), FontId::proportional(12.), col);
            painter.rect_filled(
                Rect::from_min_size(pos - vec2(3., 1.), text.size() + vec2(6., 2.)),
                3.,
                Color32::WHITE,
            );
            painter.galley(pos, text, col);
        }
        if let Some((other, p)) = best.or(v.mark) {
            if v.visible.show(other) {
                let at = cam.map(if other { pose.map(p.xyz) } else { p.xyz });
                painter.circle_stroke(at, 7., Stroke::new(2.0_f32, RED));
                painter.circle_filled(at, 2., RED);
            }
        }
        let raw = 100. / cam.factor;
        let n = 10f32.powf(raw.log10().floor());
        let step = n * if raw / n >= 5. {
            5.
        } else if raw / n >= 2. {
            2.
        } else {
            1.
        };
        let z = r.left_bottom() + vec2(14., -12.);
        painter.rect_filled(
            Rect::from_min_size(
                z - vec2(6., 23.),
                vec2((step * cam.factor).max(64.) + 12., 30.),
            ),
            3.,
            Color32::WHITE,
        );
        painter.line_segment(
            [z, z + vec2(step * cam.factor, 0.)],
            Stroke::new(2.0_f32, INK),
        );
        let label = if step >= 1. {
            format!("{step:.0} m")
        } else {
            format!("{:.1} mm", 1000. * step)
        };
        painter.text(
            z - vec2(0., 2.),
            Align2::LEFT_BOTTOM,
            label,
            FontId::proportional(12.),
            NAVY,
        );
        self.view = v;
        if let Some((b, p)) = best {
            self.pick_done(b, p)
        }
        let message = if let Some(b) = self.view.pick {
            format!(
                "In Scan {} den Punkt im Bild anklicken.",
                if b { "B" } else { "A" }
            )
        } else if let Some((b, p)) = self.view.mark {
            let [x, y, z] = p.xyz;
            format!(
                "{} · Nr. {}   X {x:.4}   Y {y:.4}   Z {z:.4} m",
                if b { "B" } else { "A" },
                p.row
            )
        } else {
            "Ziehen dreht · Umschalt + Ziehen verschiebt · Mausrad zoomt".to_string()
        };
        ui.add(egui::Label::new(egui::RichText::new(message).size(12.).color(SUB)).truncate());
    }
}
