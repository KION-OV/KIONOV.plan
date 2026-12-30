//! Feste Blickmitte in Modellkoordinaten. Die Kamera kann weiter um das
//! Bauteil kreisen und die Maus behält die gewohnte Verschiebung in Bildanteilen.
use super::{drawing_origin, Camera, Scene, V};
use crate::{
    app::{find, ModelView, Plan},
    detail::Book,
    kern::{Doc, Kind, Pt},
};

#[derive(serde::Serialize,serde::Deserialize,Clone, Copy, Debug, PartialEq)]
pub(crate) struct Target {
    pub point: Pt,
    pub height: f32,
    pub span: f32,
    /// 0 ist die Übersicht, 1 der Zielausschnitt.
    pub part: f32,
}
pub(super) fn origin(doc: &Doc, book: &Book) -> Pt {
    book.house
        .as_ref()
        .and_then(|h| {
            h.levels
                .iter()
                .find_map(|f| f.plate.outline.first().copied())
        })
        .map(|p| Pt::new(p.x.round(), p.y.round()))
        .unwrap_or_else(|| drawing_origin(doc))
}
impl Target {
    pub(super) fn position(self, p: &Plan) -> V {
        let z = p.book.house.as_ref().map_or(0., |h| {
            h.z(h.active) as f32 + p.bau.gap.max(0.) * h.active as f32
        });
        V::from(self.point - origin(p.current(), &p.book)).z(z + self.height)
    }
    pub(super) fn frame(self, p: &Plan, projection: &Scene, [w, h]: [usize; 2]) -> (f32, [f32; 2]) {
        let v = &p.view;
        let cam = Camera::new(projection, v.yaw, v.pitch, w, h);
        let at = cam.project(self.position(p));
        let part = self.part.clamp(0., 1.);
        let width = (w.min(h) as f32 / (cam.scale * self.span.max(0.01))).clamp(1., 1024.);
        let zoom = (width.powf(part) * v.zoom).clamp(0.1, 2048.);
        let pan = [
            v.pan[0] + (0.5 - at.0 / w as f32) * part * zoom,
            v.pan[1] + (0.5 - at.1 / h as f32) * part * zoom,
        ];
        (zoom, pan)
    }
}
impl ModelView {
    pub(crate) fn overview(&mut self) {
        self.target = None;
        self.zoom = 1.;
        self.pan = [0.; 2];
    }
    pub(crate) fn home(&mut self) {
        self.overview();
        self.yaw = -0.65;
        self.pitch = 0.69;
        self.single = false;
    }
}
impl Plan {
    pub(crate) fn detail_target(&self) -> Option<Target> {
        let i = find(self.current(), self.sel?)?;
        let (height, span) = match i.kind {
            Kind::Window | Kind::Door => (
                i.sill + i.height * 0.5,
                (i.height.max(i.a.dist(i.b)) * 1.75).max(3.2),
            ),
            Kind::Light | Kind::Air => (
                self.current()
                    .items
                    .iter()
                    .filter(|o| o.kind == Kind::Wall)
                    .map(|w| w.height)
                    .fold(0., f64::max)
                    .max(0.14)
                    - 0.08,
                4.,
            ),
            Kind::Wall => (
                i.height * 0.5,
                (i.height.max(i.a.dist(i.b)) * 1.35).max(3.5),
            ),
            _ => return None,
        };
        let point = (i.a + i.b) * 0.5;
        Some(Target {
            point,
            height: height as f32,
            span: span as f32,
            part: 1.,
        })
    }
    pub(crate) fn aim_selection(&mut self) {
        let Some(t) = self.detail_target() else {
            self.note(
                "Zuerst eine Wand, Öffnung, Leuchte oder einen Luftauslass wählen.",
                false,
            );
            return;
        };
        self.view.overview();
        self.view.target = Some(t);
        if self.book.house.is_some() {
            self.view.single = true;
        }
        if let Some(i) = self.sel.and_then(|id| find(self.current(), id)) {
            if matches!(i.kind, Kind::Window | Kind::Door | Kind::Wall) {
                // Die nähere der beiden Wandseiten beibehalten, auch bei
                // einer bisher fast parallel zur Wand laufenden Blickachse.
                let d = i.b - i.a;
                let angle = (-(d.y as f32)).atan2(d.x as f32);
                let dir = Pt::new(angle.sin() as f64, angle.cos() as f64);
                let mut yaw = angle;
                let visible = |sign: f64| {
                    let ray = dir * sign;
                    let cross = |a: Pt, b: Pt| a.x * b.y - a.y * b.x;
                    self.current()
                        .items
                        .iter()
                        .filter(|w| w.kind == Kind::Wall && w.id != i.id && w.id != i.host)
                        .filter_map(|w| {
                            let line = w.b - w.a;
                            let det = cross(ray, line);
                            if det.abs() < 1e-10 {
                                return None;
                            }
                            let rel = w.a - t.point;
                            let gap = cross(rel, line) / det;
                            let u = cross(rel, ray) / det;
                            (gap > 0.001
                                && (0.0..=1.0).contains(&u)
                                && t.height as f64 + gap * 0.21_f64.tan() < w.height)
                                .then_some(gap)
                        })
                        .fold(f64::INFINITY, f64::min)
                };
                let (a, b) = (visible(1.), visible(-1.));
                if b > a || (a == b && (yaw - self.view.yaw).cos() < 0.) {
                    yaw += std::f32::consts::PI
                }
                self.view.yaw = yaw;
                self.view.pitch = 0.21;
            } else {
                self.view.pitch = 1.36
            }
        }
    }
}
