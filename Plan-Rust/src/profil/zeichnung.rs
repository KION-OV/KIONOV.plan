use super::{
    dialog::Pad,
    skizze::{Handle, Sketch, Tool},
    *,
};
use crate::{
    app::{sem, EDGE, INK, PAPER, RED, SUB, TEAL, WHITE},
    kern::{Doc, Kind, Pt},
};
use eframe::egui::epaint::Mesh;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, Painter, PointerButton, Pos2, Rect, Sense,
    Shape, Stroke, StrokeKind, Ui,
};
mod kontur;
pub(super) mod praezision;
pub(super) mod zeiger;
#[derive(Clone, Copy)]
pub(super) struct View {
    pub fit: bool,
    pub center: Point,
    pub scale: f64,
    pub area: Rect,
    pub grid: f64,
    pub snap: bool,
    pub background: bool,
}
impl Default for View {
    fn default() -> Self {
        Self {
            fit: true,
            center: p(4., 3.),
            scale: 60.,
            area: Rect::NOTHING,
            grid: 0.1,
            snap: true,
            background: true,
        }
    }
}
impl View {
    pub fn pos(self, pt: Point) -> Pos2 {
        let d = (pt - self.center) * self.scale;
        self.area.center() + vec2(d.x as f32, d.y as f32)
    }
    pub fn model(self, pt: Pos2) -> Point {
        let d = pt - self.area.center();
        self.center + p(d.x as f64, d.y as f64) / self.scale
    }
    fn zoom(&mut self, pt: Pos2, f: f64) {
        let keep = self.model(pt);
        self.scale = (self.scale * f).clamp(0.00001, 2_000_000.);
        self.center = self.center + (keep - self.model(pt))
    }
    fn home(&mut self, doc: &Doc, shape: Option<&Profile>) {
        let mut b = None;
        let mut add = |q: Point| {
            if q.valid() {
                b.get_or_insert_with(|| Bounds::new(q)).add(q)
            }
        };
        if let Some(g) = shape {
            for r in g.rings() {
                add(r.start);
                for i in 0..r.edges.len() {
                    add(r.edges[i].end());
                    if let Ok(c) = r.curve(i) {
                        let bounds = c.bounds();
                        add(bounds.lo);
                        add(bounds.hi)
                    }
                }
            }
        } else if self.background {
            for a in &doc.items {
                add(from_pt(a.a));
                add(from_pt(a.b))
            }
        }
        let b = b.unwrap_or(Bounds {
            lo: p(-1., -1.),
            hi: p(9., 6.),
        });
        let s = b.size();
        self.scale = (self.area.width() as f64 * 0.78 / s.x.max(0.05))
            .min(self.area.height() as f64 * 0.73 / s.y.max(0.05))
            .clamp(0.00001, 2_000_000.);
        if s.length() < 0.05 {
            self.scale = 60.
        }
        self.center = b.middle();
        self.fit = false
    }
    fn grid(self, painter: &Painter) {
        let area = self.area;
        let unit = if self.grid > 0. { self.grid } else { 0.1 };
        let gap = unit * 10f64.powf((12. / (self.scale * unit)).log10().ceil());
        let a = self.model(area.min);
        let b = self.model(area.max);
        for vert in [false, true] {
            let bounds = if vert { (a.x, b.x) } else { (a.y, b.y) };
            let i0 = (bounds.0 / gap).ceil() as i64;
            let i1 = (bounds.1 / gap).floor() as i64;
            for k in (i0..=i1).take(450) {
                let v = k as f64 * gap;
                let [start, end] = if vert {
                    [p(v, a.y), p(v, b.y)]
                } else {
                    [p(a.x, v), p(b.x, v)]
                };
                let c = if k == 0 {
                    Color32::from_rgb(179, 197, 209)
                } else if k % 5 == 0 {
                    Color32::from_rgb(219, 229, 234)
                } else {
                    Color32::from_rgb(236, 241, 245)
                };
                painter.line_segment([self.pos(start), self.pos(end)], Stroke::new(0.8_f32, c));
            }
        }
        let l = 10f64.powf((115. / self.scale).log10().floor());
        let l = if self.scale * l < 26. {
            5. * l
        } else if self.scale * l < 58. {
            2. * l
        } else {
            l
        };
        let start = area.left_bottom() + vec2(16., -15.);
        let end = start + vec2((l * self.scale) as f32, 0.);
        painter.rect_filled(
            Rect::from_min_max(start + vec2(-7., -24.), end + vec2(8., 7.)),
            3,
            WHITE.gamma_multiply(0.96),
        );
        painter.line_segment([start, end], Stroke::new(1.6_f32, SUB));
        for pt in [start, end] {
            painter.line_segment(
                [pt - vec2(0., 3.), pt + vec2(0., 3.)],
                Stroke::new(1.2_f32, SUB),
            );
        }
        let length = if l < 1. {
            format!("{} mm", mm(l))
        } else {
            format!("{} m", decimal(l, 2))
        };
        painter.text(
            start.lerp(end, 0.5) - vec2(0., 5.),
            Align2::CENTER_BOTTOM,
            length,
            sem(11.5),
            SUB,
        );
    }
    fn plan(self, painter: &Painter, plan: &Plan, except: Option<&str>) {
        if !self.background {
            return;
        }
        let clip = self.area.expand(10.);
        for i in &plan.doc.items {
            let a = self.pos(from_pt(i.a));
            let b = self.pos(from_pt(i.b));
            let bounds = if i.kind == Kind::Circle {
                let r = a.distance(b);
                Rect::from_center_size(a, vec2(2. * r, 2. * r))
            } else {
                Rect::from_two_pos(a, b)
            };
            if !clip.intersects(bounds.expand(32.)) {
                continue;
            }
            let width = if i.kind == Kind::Wall {
                (i.thick * self.scale).clamp(1.4, 240.) as f32
            } else {
                1.35
            };
            let c = if i.kind.is_opening() {
                Color32::from_rgb(157, 180, 193)
            } else {
                Color32::from_rgb(218, 227, 233)
            };
            if i.kind == Kind::Circle {
                painter.circle_stroke(a, a.distance(b), Stroke::new(1.2_f32, c));
            } else {
                painter.line_segment([a, b], Stroke::new(width, c));
            }
        }
        let floor = plan.book.identity.part("storey", plan.book.index());
        for (k, v) in &plan.book.sketches.0 {
            if Some(k.as_str()) != except && v.floor == floor {
                contour(
                    painter,
                    self,
                    &v.shape,
                    Color32::from_rgb(117, 147, 164),
                    None,
                    None,
                    false,
                )
            }
        }
    }
}
fn from_pt(m: Pt) -> Point {
    p(m.x, m.y)
}
fn mesh(painter: &Painter, paths: &[Vec<Pos2>], color: Color32) {
    let mut m = Mesh::default();
    crate::planbild::fill_segments(
        &mut m,
        paths.iter().flat_map(|q| q.windows(2)),
        painter.clip_rect(),
    );
    for v in &mut m.vertices {
        v.color = color
    }
    if !m.indices.is_empty() {
        painter.add(Shape::mesh(m));
    }
}
fn poly(path: &Path, v: View) -> Vec<Pos2> {
    let d = (0.24 / v.scale).max(1e-8);
    let mut points = vec![v.pos(path.start)];
    for i in 0..path.edges.len() {
        if let Ok(q) = path.curve(i).and_then(|c| c.polyline(d, 8_192)) {
            points.extend(q.into_iter().skip(1).map(|p| v.pos(p)))
        } else {
            points.push(v.pos(path.edges[i].end()))
        }
        if points.len() > 131_072 {
            return vec![];
        }
    }
    points
}
fn contour(
    painter: &Painter,
    v: View,
    g: &Profile,
    color: Color32,
    fill: Option<Color32>,
    accent: Option<Index>,
    nodes: bool,
) {
    let mut paths = Vec::new();
    for q in g.rings() {
        let mut b = Bounds::new(q.start);
        for (i, e) in q.edges.iter().enumerate() {
            if let Ok(c) = q.curve(i) {
                b.add(c.bounds().lo);
                b.add(c.bounds().hi)
            }
            b.add(e.end())
        }
        if !Rect::from_two_pos(v.pos(b.lo), v.pos(b.hi))
            .expand(6.)
            .intersects(v.area)
        {
            paths.push(vec![]);
            continue;
        }
        paths.push(poly(q, v))
    }
    if let Some(c) = fill {
        if g.outside.closed() && g.holes.iter().all(Path::closed) {
            mesh(painter, &paths, c)
        }
    }
    for (k, pts) in paths.into_iter().enumerate() {
        if pts.len() < 2 {
            continue;
        }
        painter.add(Shape::line(
            pts,
            Stroke::new(if k == 0 { 2.1_f32 } else { 1.85_f32 }, color),
        ));
    }
    if let Some(ix) = accent {
        if let Some(path) = g.get(ix.ring) {
            if let Ok(c) = path.curve(ix.edge) {
                if let Ok(q) = c.polyline((0.2 / v.scale).max(1e-8), 8192) {
                    painter.add(Shape::line(
                        q.into_iter().map(|q| v.pos(q)).collect(),
                        Stroke::new(3.35_f32, TEAL),
                    ));
                }
            }
        }
    }
    if nodes {
        for ring in g.rings() {
            for point in std::iter::once(ring.start).chain(ring.edges.iter().map(|s| s.end())) {
                let a = v.pos(point);
                if v.area.contains(a) {
                    painter.circle(a, 3., WHITE, Stroke::new(1.5_f32, color));
                }
            }
        }
    }
}
pub(crate) fn overlay(painter: &Painter, b: &Book, origin: Pos2, scale: f32) {
    if b.sketches.is_empty() || scale <= 0. {
        return;
    }
    let area = painter.clip_rect();
    let center = area.center() - origin;
    let v = View {
        scale: scale as f64,
        center: p(center.x as f64, center.y as f64) / scale as f64,
        area,
        ..Default::default()
    };
    let floor = b.identity.part("storey", b.index());
    for c in b.sketches.0.values().filter(|q| q.floor == floor) {
        contour(
            painter,
            v,
            &c.shape,
            TEAL,
            Some(TEAL.gamma_multiply(0.08)),
            None,
            false,
        )
    }
}
