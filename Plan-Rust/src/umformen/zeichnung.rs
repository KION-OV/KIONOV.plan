use super::*;
use crate::app::{sem, EDGE, INK, NAVY, SUB, TEAL, WHITE};
use eframe::egui::{
    vec2, Align2, Color32, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
const RUST: Color32 = Color32::from_rgb(170, 78, 26);
#[derive(Default)]
pub(super) struct View {
    cam: Option<Cam>,
    drag: Option<(u8, Pt, Inputs)>,
    pub previous: bool,
    pub hit: String,
}
#[derive(Clone, Copy)]
struct Cam {
    center: Pt,
    k: f64,
}
impl Cam {
    fn fit(r: Rect, b: &Basis, v: Option<&Preview>, a: Option<Request>) -> Self {
        let mut lo = b.first().a;
        let mut hi = lo;
        let mut include = |p: Pt| {
            lo.x = lo.x.min(p.x);
            lo.y = lo.y.min(p.y);
            hi.x = hi.x.max(p.x);
            hi.y = hi.y.max(p.y);
        };
        for i in b
            .sources
            .values()
            .chain(v.into_iter().flat_map(|x| x.next.values()))
        {
            include(i.a);
            include(i.b);
            if i.kind == Kind::Circle {
                let d = Pt::new(len(i), len(i));
                include(i.a + d);
                include(i.a - d)
            } else if i.kind == Kind::Door {
                include(i.leaf())
            }
        }
        if let Some(Request {
            act: Act::Map { op, .. },
            ..
        }) = a
        {
            match op {
                Change::Rotate { center, .. }
                | Change::Reflect {
                    through: center, ..
                } => include(pos(center)),
                Change::Stretch { a, b, .. } => {
                    include(pos(a));
                    include(pos(b))
                }
            }
        }
        let k = ((r.width() - 110.) as f64 / (hi.x - lo.x).max(0.1))
            .min((r.height() - 112.) as f64 / (hi.y - lo.y).max(0.1))
            .clamp(0.00001, 8000.);
        Self {
            center: (lo + hi) * 0.5,
            k,
        }
    }
    fn pixel(self, r: Rect, p: Pt) -> Pos2 {
        let d = (p - self.center) * self.k;
        r.center() + vec2(d.x as f32, d.y as f32)
    }
    fn world(self, r: Rect, p: Pos2) -> Pt {
        let d = p - r.center();
        self.center + Pt::new(d.x as f64 / self.k, d.y as f64 / self.k)
    }
    fn snap(self, r: Rect, doc: &Doc, cursor: Pos2, snap: bool) -> (Pt, String) {
        let q = self.world(r, cursor);
        if !snap {
            return (q, String::new());
        }
        let mut min = 10. / self.k;
        let mut found = (q, 0, "");
        for i in &doc.items {
            for (pt, label) in [(i.a, "A"), (i.b, "B"), ((i.a + i.b) * 0.5, "Mitte")] {
                if (q.x - pt.x).abs() > min || (q.y - pt.y).abs() > min {
                    continue;
                }
                if label == "Mitte" && (i.kind == Kind::Circle || atom(i)) {
                    continue;
                }
                let d = q.dist(pt);
                if d < min {
                    min = d;
                    found = (pt, i.id, label)
                }
            }
        }
        if found.1 == 0 {
            (q, String::new())
        } else {
            (found.0, format!("#{} · {}", found.1, found.2))
        }
    }
    fn grid(self, p: &Painter, r: Rect) {
        let lo = self.world(r, r.left_top());
        let hi = self.world(r, r.right_bottom());
        let target = 56. / self.k;
        let power = 10f64.powf(target.log10().floor());
        let step = [1., 2., 5., 10.]
            .into_iter()
            .map(|n| power * n)
            .find(|u| *u >= target)
            .unwrap_or(10. * power);
        let shade = Color32::from_rgb(225, 232, 237);
        for col in 0..64 {
            let x = (lo.x / step).ceil() * step + col as f64 * step;
            if x > hi.x {
                break;
            }
            for row in 0..50 {
                let y = (lo.y / step).ceil() * step + row as f64 * step;
                if y > hi.y {
                    break;
                }
                p.circle_filled(self.pixel(r, Pt::new(x, y)), 1.1, shade);
            }
        }
        let a = r.left_bottom() + vec2(18., -18.);
        let b = a + vec2((step * self.k) as f32, 0.);
        for u in [a, b] {
            p.line_segment(
                [u - vec2(0., 3.), u + vec2(0., 3.)],
                Stroke::new(1.2_f32, SUB),
            );
        }
        p.line_segment([a, b], Stroke::new(1.2_f32, SUB));
        p.text(
            b + vec2(7., 0.),
            Align2::LEFT_CENTER,
            if step < 1. {
                mm(step)
            } else {
                format!("{} m", num(step))
            },
            sem(11.5),
            SUB,
        );
    }
    fn render(self, p: &Painter, r: Rect, doc: &Doc, change: &[u32]) {
        // In der Umgebung des sichtbaren Ausschnitts bleiben auch bei großen
        // Projektkoordinaten genügend Stellen für die Darstellung erhalten.
        let local = Doc {
            items: doc
                .items
                .iter()
                .map(|i| Item {
                    a: i.a - self.center,
                    b: i.b - self.center,
                    ..i.clone()
                })
                .collect(),
        };
        crate::planbild::draw(p, &local, r.center(), self.k as f32, None, change, None);
    }
}
fn badge(p: &Painter, at: Pos2, text: &str, color: Color32) {
    let s = p.layout_no_wrap(text.into(), sem(12.), WHITE);
    let r = Rect::from_center_size(at, s.size() + vec2(14., 8.));
    if !p.clip_rect().expand(15.).contains(at) {
        return;
    }
    let clip = p.clip_rect().shrink2(r.size() * 0.5 + vec2(4., 4.));
    let rect = if clip.is_positive() {
        r.translate(clip.clamp(r.center()) - r.center())
    } else {
        r
    };
    p.rect_filled(rect, 6., color);
    p.galley(rect.center() - s.size() * 0.5, s, WHITE);
}
fn dashed(p: &Painter, a: Pos2, b: Pos2, tone: Color32) {
    let d = b - a;
    let n = d.length();
    if n < 0.5 {
        return;
    }
    let u = d / n;
    let clip = p.clip_rect().expand(20.);
    let c = ((clip.center() - a).dot(u)).clamp(0., n);
    let w = clip.width() + clip.height();
    let mut x = (c - w).max(0.);
    for _ in 0..850 {
        if x >= n || x > c + w {
            break;
        }
        p.line_segment(
            [a + u * x, a + u * (x + 6.).min(n)],
            Stroke::new(1.45_f32, tone),
        );
        x += 10.;
    }
}
fn pin(p: &Painter, q: Pos2, tone: Color32) {
    p.circle(q, 5.3, WHITE, Stroke::new(2_f32, tone));
    p.circle_filled(q, 1.65, tone);
}
fn project(i: &Item, f: &mut Inputs, q: Pt) {
    let t = dot(q - i.a, unit(i));
    let value = if f.mode == 3 {
        t
    } else if f.start {
        -t
    } else {
        t - len(i)
    };
    f.set(7, (value * 1000.).round() / 1000.)
}
impl View {
    pub fn fit(&mut self) {
        self.cam = None;
        self.drag = None
    }
    fn gesture(
        &mut self,
        ui: &Ui,
        r: Rect,
        response: &eframe::egui::Response,
        b: &Basis,
        p: &Plan,
        f: &mut Inputs,
        editable: bool,
    ) {
        let cam = self.cam.unwrap();
        self.hit.clear();
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        if !editable && response.double_clicked() {
            self.fit();
            return;
        }
        let Some(at) = pointer else { return };
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.01 {
                let world = cam.world(r, at);
                let mut next = Cam {
                    k: (cam.k * (scroll as f64 / 230.).exp()).clamp(0.00001, 90000.),
                    ..cam
                };
                next.center = next.center + (world - next.world(r, at));
                self.cam = Some(next);
                return;
            }
        }
        let pan = !editable || ui.input(|i| i.modifiers.shift || i.pointer.middle_down());
        if pan && response.dragged() {
            let delta = response.drag_delta();
            self.cam = Some(Cam {
                center: cam.center - Pt::new(delta.x as f64 / cam.k, delta.y as f64 / cam.k),
                ..cam
            });
            self.drag = None;
            return;
        }
        if !editable {
            return;
        }
        let snap = p.snap && !ui.input(|i| i.modifiers.alt);
        let (q, hit) = cam.snap(r, &p.doc, at, snap);
        self.hit = hit;
        let q = if self.hit.is_empty() {
            Pt::new((q.x * 1000.).round() / 1000., (q.y * 1000.).round() / 1000.)
        } else {
            q
        };
        if response.clicked() {
            match f.mode {
                0 | 1 => f.point(1, q),
                2 => {
                    let k = if f.pair(1).unwrap_or(q).dist(q) < f.pair(3).unwrap_or(q).dist(q) {
                        1
                    } else {
                        3
                    };
                    f.point(k, q)
                }
                _ => project(b.first(), f, q),
            }
        }
        if response.drag_started() {
            let at = ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
            let start = cam.snap(r, &p.doc, at, snap).0;
            let near = |k| {
                f.pair(k)
                    .is_ok_and(|pt| cam.pixel(r, pt).distance(at) < 14.)
            };
            let id = match f.mode {
                0 | 1 => {
                    if near(1) {
                        1
                    } else {
                        0
                    }
                }
                2 => {
                    if near(1) {
                        1
                    } else if near(3) {
                        3
                    } else if let (Ok(a), Ok(b)) = (f.pair(1), f.pair(3)) {
                        if Rect::from_two_pos(cam.pixel(r, a), cam.pixel(r, b)).contains(at) {
                            5
                        } else {
                            2
                        }
                    } else {
                        2
                    }
                }
                _ => 7,
            };
            self.drag = Some((id, start, f.clone()));
        }
        if response.dragged() || response.drag_stopped() {
            if let Some((id, start, fields)) = &self.drag {
                match id {
                    0 => {
                        if let Ok(c) = fields.pair(1) {
                            let a = *start - c;
                            let v = q - c;
                            if v.dist(Pt::default()) > EPS {
                                let mut t = v.y.atan2(v.x);
                                if f.mode == 0 {
                                    t -= a.y.atan2(a.x);
                                    t = (t + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                                        - std::f64::consts::PI
                                }
                                f.set(0, (t.to_degrees() * 1000.).round() / 1000.);
                            }
                        }
                    }
                    1 | 3 => f.point(*id as usize, q),
                    2 => {
                        f.point(1, *start);
                        f.point(3, q)
                    }
                    5 => f.point(5, q - *start),
                    _ => project(b.first(), f, q),
                }
            }
        }
        if response.drag_stopped() {
            self.drag = None
        }
        if response.hovered() {
            ui.ctx()
                .set_cursor_icon(eframe::egui::CursorIcon::Crosshair)
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        w: f32,
        h: f32,
        p: &Plan,
        b: &Basis,
        f: &mut Inputs,
        v: Option<&Preview>,
        editable: bool,
    ) {
        let (r, response) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let action = f.request().ok();
        let cam = *self.cam.get_or_insert_with(|| Cam::fit(r, b, v, action));
        self.gesture(ui, r, &response, b, p, f, editable);
        let pen = ui.painter_at(r);
        pen.rect_filled(r, 10., Color32::from_rgb(248, 251, 253));
        let prev = self.previous || v.is_none();
        let focused = b.ids.iter().copied().collect::<Vec<_>>();
        let mut scene = p.doc.clone();
        let a = |pt| cam.pixel(r, pt);
        let i = b.first();
        let u = a(i.a);
        let z = a(i.b);
        let n = (z - u).normalized().rot90();
        if let Some(v) = v.filter(|_| !prev) {
            // Vergleich bleibt im identischen Koordinatensystem, auch beim Zoom.
            cam.render(&pen, r, &scene, &[]);
            pen.rect_filled(r, 8., Color32::from_white_alpha(112));
            cam.grid(&pen, r);
            // Die unberührten Maßketten bleiben ausdrücklich Bestandsmaße.
            let dims = Doc {
                items: scene
                    .items
                    .iter()
                    .filter(|x| x.kind == Kind::Dim && !v.next.contains_key(&x.id))
                    .cloned()
                    .collect(),
            };
            cam.render(&pen, r, &dims, &[]);
            let involved = |x: &Item| v.next.contains_key(&x.id) || b.ids.contains(&x.id);
            let walls = v
                .next
                .values()
                .chain(b.sources.values())
                .filter(|x| x.kind == Kind::Wall || x.kind.is_opening())
                .map(|x| if x.host == 0 { x.id } else { x.host })
                .collect::<Set<_>>();
            scene.items.retain(|i| {
                !v.next.contains_key(&i.id)
                    && (involved(i) || walls.contains(&i.id) || walls.contains(&i.host))
            });
            scene.items.extend(v.next.values().cloned());
            cam.render(&pen, r, &scene, &v.next.keys().copied().collect::<Vec<_>>());
            for (&id, old) in &b.sources {
                let Some(next) = v.next.get(v.copies.get(&id).unwrap_or(&id)) else {
                    continue;
                };
                if old.kind == Kind::Door {
                    pin(&pen, a(next.a), TEAL);
                    let pt = a(next.leaf());
                    if (pt - a(next.a)).length() > 60. && b.roots.len() < 5 {
                        badge(
                            &pen,
                            pt + vec2(0., -18.),
                            &format!("Tür #{}", next.id),
                            TEAL,
                        );
                    }
                }
            }
        } else {
            cam.grid(&pen, r);
            cam.render(&pen, r, &scene, &focused)
        }
        if !prev || editable {
            if let Some(request) = action {
                match request.act {
                    Act::Map {
                        op: Change::Rotate { center, angle },
                        ..
                    } => {
                        let at = a(pos(center));
                        let arm = if u.distance(at) > z.distance(at) {
                            u - at
                        } else {
                            z - at
                        };
                        let rot = eframe::egui::emath::Rot2::from_angle(angle as f32) * arm;
                        dashed(&pen, at, at + arm, RUST);
                        dashed(&pen, at, at + rot, RUST);
                        pin(&pen, at, RUST);
                        badge(
                            &pen,
                            at + vec2(0., -25.),
                            &format!("{}°", num(angle.to_degrees())),
                            RUST,
                        )
                    }
                    Act::Map {
                        op: Change::Reflect { through, bearing },
                        ..
                    } => {
                        let at = a(pos(through));
                        let d = Vec2::angled(bearing as f32);
                        let q = at + d * (r.center() - at).dot(d);
                        let ray = d * (r.width() + r.height());
                        dashed(&pen, q - ray, q + ray, RUST);
                        pin(&pen, at, RUST);
                        badge(
                            &pen,
                            at + vec2(0., -25.),
                            &format!("Achse {}°", num(bearing.to_degrees())),
                            RUST,
                        );
                    }
                    Act::Map {
                        op: Change::Stretch { a: m, b: t, delta },
                        ..
                    } => {
                        let (x, y) = (a(pos(m)), a(pos(t)));
                        let frame = Rect::from_two_pos(x, y);
                        let corners = [
                            frame.left_top(),
                            frame.right_top(),
                            frame.right_bottom(),
                            frame.left_bottom(),
                        ];
                        for j in 0..4 {
                            dashed(&pen, corners[j], corners[(j + 1) % 4], RUST)
                        }
                        pin(&pen, x, RUST);
                        pin(&pen, y, RUST);
                        let tail = frame.center();
                        let d = a(pos(m + delta)) - x;
                        if d.length() > 8. {
                            pen.arrow(tail, d, Stroke::new(1.7_f32, RUST));
                        }
                    }
                    Act::Split { at } => {
                        if len(i) > EPS {
                            let mid = a(i.a + unit(i) * at);
                            dashed(&pen, mid - n * 28., mid + n * 28., RUST);
                            pin(&pen, mid, RUST);
                            if let Some(k) = v.and_then(|v| v.copies.get(&i.id)) {
                                badge(
                                    &pen,
                                    u + (mid - u) * 0.5 + n * (33. + 54. * n.x.abs()),
                                    &format!("#{} · {}", i.id, mm(at)),
                                    NAVY,
                                );
                                badge(
                                    &pen,
                                    mid + (z - mid) * 0.5 - n * (33. + 54. * n.x.abs()),
                                    &format!("#{k} · {}", mm(len(i) - at)),
                                    TEAL,
                                );
                            }
                        }
                    }
                    Act::Extend { delta, start } => {
                        if len(i) > EPS {
                            let new = if start {
                                i.a - unit(i) * delta
                            } else {
                                i.b + unit(i) * delta
                            };
                            pin(&pen, a(new), RUST);
                            badge(
                                &pen,
                                a(new) + n * (29. + 44. * n.x.abs()),
                                &mm(len(i) + delta),
                                RUST,
                            )
                        }
                    }
                }
            }
            if f.mode >= 3 && u.distance(z) > 90. {
                let off = (z - u).normalized() * 22.;
                badge(&pen, u - off, "A", INK);
                badge(&pen, z + off, "B", INK)
            }
        }
        let hint = if prev { "Bisher" } else { "Änderung" };
        badge(
            &pen,
            r.left_top() + vec2(52., 24.),
            hint,
            if prev { NAVY } else { TEAL },
        );
        if !self.hit.is_empty() && editable {
            badge(&pen, r.right_bottom() - vec2(70., 24.), &self.hit, RUST)
        }
        pen.rect_stroke(r, 10., Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    }
}
