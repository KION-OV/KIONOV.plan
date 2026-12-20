use super::*;
use crate::app::{sem, AQUA, NAVY, WHITE};
use egui::{Align2, Painter, Sense, StrokeKind};
const GOLD: Color32 = Color32::from_rgb(255, 199, 111);
const DIM: Color32 = Color32::from_rgb(120, 153, 177);
const MUTE: Color32 = Color32::from_rgb(51, 73, 94);
const ISSUE: Color32 = Color32::from_rgb(255, 132, 107);
struct Map {
    rect: Rect,
    mid: Pt,
    scale: f64,
    paint: Painter,
    hit: egui::Response,
}
impl Map {
    fn new(ui: &mut Ui, w: f32, h: f32, pts: impl Iterator<Item = Pt>, pad: f32) -> Self {
        let (rect, hit) = ui.allocate_exact_size(vec2(w, h.max(84.)), Sense::click_and_drag());
        let paint = ui.painter_at(rect);
        paint.rect_filled(rect, 6., NAVY);
        let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in pts {
            lo.x = lo.x.min(p.x);
            lo.y = lo.y.min(p.y);
            hi.x = hi.x.max(p.x);
            hi.y = hi.y.max(p.y);
        }
        let mid = (hi + lo) * 0.5;
        let scale = (((w - pad * 2.).max(60.) as f64 / (hi.x - lo.x).max(0.1))
            .min((rect.height() - pad * 2.).max(32.) as f64 / (hi.y - lo.y).max(0.1)))
        .min(1800.);
        let m = Self {
            rect,
            mid,
            scale,
            paint,
            hit,
        };
        m.grid();
        m
    }
    fn map(&self, p: Pt) -> Pos2 {
        self.rect.center()
            + vec2(
                ((p.x - self.mid.x) * self.scale) as f32,
                ((p.y - self.mid.y) * self.scale) as f32,
            )
    }
    fn world(&self, a: Pos2) -> Pt {
        let v = (a - self.rect.center()) / (self.scale as f32);
        self.mid + Pt::new(v.x as f64, v.y as f64)
    }
    fn grid(&self) {
        let s = [
            0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 25.0, 100., 1000., 10000.,
        ]
        .into_iter()
        .find(|q| q * self.scale > 32.)
        .unwrap_or(10000.);
        let col = Color32::from_rgb(26, 42, 62);
        let start = self.world(self.rect.left_top());
        let end = self.world(self.rect.right_bottom());
        if !self.scale.is_finite() || self.scale < 1e-8 {
            return;
        }
        for i in 0..96 {
            let x = ((start.x / s).ceil() + i as f64) * s;
            if x > end.x {
                break;
            }
            self.paint.vline(
                self.map(Pt::new(x, 0.)).x,
                self.rect.y_range(),
                Stroke::new(1f32, col),
            );
        }
        for i in 0..96 {
            let y = ((start.y / s).ceil() + i as f64) * s;
            if y > end.y {
                break;
            }
            self.paint.hline(
                self.rect.x_range(),
                self.map(Pt::new(0., y)).y,
                Stroke::new(1f32, col),
            );
        }
    }
    fn caption(&self, first: &str, second: &str) {
        self.paint.text(
            self.rect.left_top() + vec2(12., 9.),
            Align2::LEFT_TOP,
            first,
            sem(12.),
            WHITE,
        );
        self.paint.text(
            self.rect.right_bottom() - vec2(12., 9.),
            Align2::RIGHT_BOTTOM,
            second,
            sem(12.),
            AQUA,
        );
    }
    fn label(&self, p: Pos2, text: impl ToString, active: bool) {
        let paint = &self.paint;
        let c = if active { GOLD } else { WHITE };
        paint.circle_filled(p, 10., NAVY);
        paint.circle_stroke(
            p,
            10.,
            Stroke::new(1.0f32, if active { GOLD } else { MUTE }),
        );
        paint.text(p, Align2::CENTER_CENTER, text.to_string(), sem(11.), c);
    }
    fn segment(&self, a: Pt, b: Pt, d: f32, color: Color32) {
        self.paint
            .line_segment([self.map(a), self.map(b)], Stroke::new(d, color));
    }
}
fn near(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let v = b - a;
    p.distance(a + v * ((p - a).dot(v) / v.length_sq().max(0.0001)).clamp(0., 1.))
}
pub(super) fn floor(
    ui: &mut Ui,
    w: f32,
    h: f32,
    e: &Edit,
    i: usize,
    focus: usize,
) -> Option<usize> {
    let t = &e.recipe.transform;
    let r = &e.data.rooms[i];
    let q = &e.recipe.rooms[i];
    let axes = q.axes(r, t).ok();
    let raw = r.walls.iter().flat_map(|x| [t.map(x.a), t.map(x.b)]);
    let m = Map::new(
        ui,
        w,
        h,
        raw.chain(axes.iter().flat_map(|q| q.1.iter().flat_map(|p| *p))),
        39.,
    );
    let at = m.hit.interact_pointer_pos().filter(|_| m.hit.clicked());
    let mut choice = None;
    let mut gap = 19.;
    if let Some(s) = &r.base {
        for v in e
            .proof
            .face(s.face)
            .iter()
            .step_by((s.support / 2700).max(1))
        {
            m.paint.circle_filled(
                m.map(t.map([v.xyz[0], v.xyz[1]])),
                0.85,
                Color32::from_rgb(41, 68, 88),
            );
        }
    }
    let mut tags = Vec::new();
    for (j, f) in r.walls.iter().enumerate() {
        let a = t.map(f.a);
        let b = t.map(f.b);
        let use_it = &q.walls[j];
        if let Some((new, axis)) = &axes {
            let [u, v] = axis[j];
            let thick = (m.scale * use_it.thick).max(1.) as f32;
            m.segment(
                u,
                v,
                thick,
                if !use_it.create {
                    Color32::from_rgb(43, 54, 70)
                } else if j == focus {
                    Color32::from_rgb(150, 103, 46)
                } else {
                    MUTE
                },
            );
            m.segment(u, v, 1f32, if j == focus { GOLD } else { DIM });
            for c in &use_it.cuts {
                let [x, y] = c.points(&new.walls[j], t, use_it.thick);
                let col = match c.label {
                    Class::Door => WHITE,
                    Class::Window => AQUA,
                    Class::Open => GOLD,
                    Class::Blocked => DIM,
                };
                m.segment(x, y, thick.max(2.), NAVY);
                m.segment(x, y, 2.3, col);
                let cross = dy(u, v) * (use_it.thick * 0.55);
                for at in [x, y] {
                    m.segment(at - cross, at + cross, 1.5, col)
                }
            }
        }
        m.segment(a, b, 1.35, if j == focus { GOLD } else { AQUA });
        m.paint.circle_filled(m.map(a), 2.65, AQUA);
        if let Some(p) = at {
            let d = near(p, m.map(a), m.map(b));
            if d < gap {
                choice = Some(j);
                gap = d
            }
        }
        let normal = dy(a, b);
        let pos = m.map((a + b) * 0.5) - vec2(normal.x as f32, normal.y as f32) * 15.;
        tags.push((pos, j));
    }
    for (pos, j) in tags {
        if at.is_some_and(|p| pos.distance(p) <= 11.) {
            choice = Some(j)
        }
        m.label(pos, j + 1, j == focus)
    }
    let text = if let Some(a) = r.area() {
        format!("{:.2} m²   ·   innen", a * t.scale * t.scale).replace('.', ",")
    } else {
        "Wandzug offen".into()
    };
    m.caption("Innenkante  /  Achse", &text);
    choice
}
pub(super) fn site(ui: &mut Ui, w: f32, h: f32, e: &Edit, p: &Plan, i: usize) -> Option<usize> {
    let t = &e.recipe.transform;
    let plan = p.doc.items.iter().filter(|v| v.kind == Kind::Wall);
    let list = e
        .data
        .rooms
        .iter()
        .flat_map(|r| r.walls.iter().flat_map(|v| [t.map(v.a), t.map(v.b)]));
    let m = Map::new(
        ui,
        w,
        h,
        list.chain(plan.clone().flat_map(|v| [v.a, v.b])),
        38.,
    );
    let pos = m.hit.interact_pointer_pos().filter(|_| m.hit.clicked());
    let mut value = None;
    for v in plan {
        m.segment(v.a, v.b, (m.scale * v.thick).clamp(1.5, 15.) as f32, MUTE);
    }
    for (k, r) in e.data.rooms.iter().enumerate() {
        let q = &e.recipe.rooms[k];
        let adj = q.adjusted(r, t).unwrap_or_else(|_| r.clone());
        let col = if k == i {
            GOLD
        } else if q.keep {
            AQUA
        } else {
            DIM
        };
        let pts = adj.ring().iter().map(|&v| t.map(v)).collect::<Vec<_>>();
        let mut mid = Pt::default();
        for v in &adj.walls {
            let a = t.map(v.a);
            let b = t.map(v.b);
            m.segment(a, b, 2.8, col);
            mid = mid + a * (1. / adj.walls.len() as f64);
            if pos.is_some_and(|q| near(q, m.map(a), m.map(b)) < 9.) {
                value = Some(k)
            }
        }
        m.label(m.map(mid), k + 1, i == k);
        if pos.is_some_and(|p| {
            p.distance(m.map(mid)) <= 12.
                || r.closed
                    && bestand::inside(
                        &pts.iter().copied().map(xy).collect::<Vec<_>>(),
                        xy(m.world(p)),
                    )
        }) {
            value = Some(k)
        }
    }
    m.paint
        .circle_stroke(m.map(t.at), 4., Stroke::new(1.8f32, WHITE));
    m.caption("Lage im Grundriss", &p.book.level_name(p.book.index()));
    value
}
#[derive(Clone, Copy)]
pub(super) struct Box2 {
    pub bounds: [f64; 4],
    pub class: Class,
    pub active: bool,
}
fn box_rect(m: &Map, b: [f64; 4]) -> Rect {
    Rect::from_two_pos(m.map(Pt::new(b[0], -b[2])), m.map(Pt::new(b[1], -b[3])))
}
pub(super) fn side(
    ui: &mut Ui,
    w: f32,
    h: f32,
    room: &Room,
    j: usize,
    pts: &[Point],
    t: &Transform,
    cuts: &[Box2],
    wall_height: f64,
    mark: Option<[f64; 2]>,
    selecting: bool,
) -> Option<[f64; 2]> {
    let f = &room.walls[j];
    let length = f.length() * t.scale;
    let height = room.height.max(f.height).max(wall_height);
    let m = Map::new(
        ui,
        w,
        h,
        [Pt::default(), Pt::new(length, -height)].into_iter(),
        39.,
    );
    let to_local = |v: &Point| {
        let [x, z, _] = f.local(v.xyz, room.floor);
        [x * t.scale, z]
    };
    let mut nearest = None;
    let mut near = 8.;
    let cursor = m.hit.hover_pos();
    let mut mesh = egui::Mesh::default();
    let radius = (m.scale * f.spacing * 0.19).clamp(0.8, 2.2) as f32;
    for p in pts {
        let [x, z] = to_local(p);
        let pos = m.map(Pt::new(x, -z));
        if let Some(v) = cursor {
            let d = v.distance(pos);
            if d < near {
                nearest = Some((pos, p, x, z));
                near = d
            }
        }
        let covered = cuts.iter().any(|q| {
            q.class.kind().is_some()
                && x > q.bounds[0]
                && x < q.bounds[1]
                && z > q.bounds[2]
                && z < q.bounds[3]
        });
        mesh.add_colored_rect(
            Rect::from_center_size(pos, vec2(2. * radius, 2. * radius)),
            if covered || z > wall_height {
                ISSUE
            } else {
                DIM
            },
        );
    }
    m.paint.add(egui::Shape::mesh(mesh));
    let frame = box_rect(&m, [0., length, 0., wall_height]);
    m.paint
        .rect_stroke(frame, 0., Stroke::new(1.3f32, WHITE), StrokeKind::Inside);
    for o in &f.gaps {
        let b = box_rect(&m, [o.start * t.scale, o.end * t.scale, o.sill, o.head]);
        m.paint
            .rect_stroke(b, 0., Stroke::new(1.2f32, DIM), StrokeKind::Outside);
    }
    for (i, c) in cuts.iter().enumerate() {
        let b = box_rect(&m, c.bounds);
        let paint = &m.paint;
        let col = match c.class {
            Class::Open => GOLD,
            Class::Blocked => DIM,
            _ => AQUA,
        };
        paint.rect_stroke(
            b,
            0.,
            Stroke::new(if c.active { 2.6f32 } else { 1.5 }, col),
            StrokeKind::Inside,
        );
        if c.class == Class::Blocked {
            paint.line_segment([b.left_bottom(), b.right_top()], Stroke::new(1.2f32, DIM));
        }
        if b.width() > 62. && b.height() > 24. {
            paint.text(
                b.center(),
                Align2::CENTER_CENTER,
                format!("{:.0} mm", mm(c.bounds[1] - c.bounds[0])),
                sem(12.),
                col,
            );
        } else if b.width() > 22. && b.height() > 24. {
            m.label(b.center(), i + 1, c.active)
        }
    }
    if let Some([x, z]) = mark {
        let a = m.map(Pt::new(x, -z));
        m.paint.circle_filled(a, 4., GOLD);
        if let Some(b) = cursor {
            m.paint.rect_stroke(
                Rect::from_two_pos(a, b),
                0.,
                Stroke::new(1.2f32, GOLD),
                StrokeKind::Inside,
            );
        }
    }
    let mut text = format!("Wand {}   ·   {} Messpunkte", j + 1, pts.len());
    if let Some((pos, v, x, z)) = nearest {
        m.paint.circle_stroke(pos, 4., Stroke::new(1.6f32, WHITE));
        text = format!("Punkt {}    ·    {:.0} / {:.0} mm", v.row, mm(x), mm(z));
    }
    m.caption(
        &text,
        &format!("{:.0} × {:.0} mm", mm(length), mm(wall_height)),
    );
    if selecting {
        m.hit.clone().on_hover_cursor(egui::CursorIcon::Crosshair);
    }
    let pt = m.hit.interact_pointer_pos().filter(|_| m.hit.clicked())?;
    if !frame.expand(10.).contains(pt) {
        return None;
    }
    let v = m.world(pt);
    Some([v.x.clamp(0., length), (-v.y).clamp(0., wall_height)])
}
