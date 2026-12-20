use super::*;
#[derive(Clone, Copy, Debug)]
pub(super) struct Mark {
    pub axis: Axis,
    pub handle: Pos2,
    pub label: Rect,
    pub line: [Pos2; 2],
    pub ratio: f64,
    pub measured: f64,
    pub d: Vec2,
}
impl Mark {
    pub fn hit(&self, q: Pos2) -> bool {
        self.handle.distance(q) < 12. || self.label.expand(2.).contains(q)
    }
}
fn label_width(x: f64) -> f32 {
    (mm(x).chars().count() as f32 * 8. + 20.).clamp(74., 164.)
}
fn inside(q: Pos2, r: Rect, w: f32) -> Pos2 {
    let sx = (w * 0.5 + 7.).min(r.width() * 0.49);
    let sy = 14f32.min(r.height() * 0.49);
    pos2(
        q.x.clamp(r.left() + sx, r.right() - sx),
        q.y.clamp(r.top() + sy, r.bottom() - sy),
    )
}
fn unit(v: Vec2) -> Vec2 {
    if v.length_sq() > 0.01 {
        v.normalized()
    } else {
        vec2(1., 0.)
    }
}
pub(super) fn handles(
    r: Rect,
    cam: Projection,
    b: &Basis,
    v: Size,
    s: Station,
    mode: Mode,
    face: f64,
) -> Vec<Mark> {
    let mut list = Vec::<Mark>::new();
    let mut push = |axis: Axis, at: Pos2, refpoint: Pos2, mut d: Vec2, sign: f64| {
        let measured = v.get(axis, s);
        let width = label_width(measured);
        let center = at.lerp(refpoint, 0.5);
        let size = vec2(width, 24.);
        let mut label = Rect::from_center_size(inside(center + d, r, width), size);
        let mut tries = 0;
        while list.iter().any(|q| {
            q.label.expand(4.).intersects(label)
                || q.label.expand(5.).contains(at)
                || label.expand(6.).contains(q.handle)
        }) && tries < 5
        {
            let turn = tries % 2 == 0;
            let amount = if turn { 32. } else { -50. };
            let t = unit(d);
            d += t * amount + t.rot90() * (18. + tries as f32 * 12.);
            label = Rect::from_center_size(inside(center + d, r, width), size);
            tries += 1
        }
        let line = [refpoint + d, at + d];
        list.push(Mark {
            axis,
            handle: at,
            label,
            line,
            ratio: sign,
            measured,
            d,
        })
    };
    let mid = v.x(Station::Center);
    let along = v.x(s);
    let up = unit(cam.rise);
    let right = unit(cam.run);
    let half = b.wall.thick * 0.5;
    let wall = face * half;
    if mode != Mode::Plan {
        let cut = mode == Mode::Cut;
        let offset = if cut { b.recess } else { wall };
        let bottom = cam.at(mid, offset, v.sill);
        let top = cam.at(mid, offset, v.head());
        let side = if cut || right.x >= 0. {
            vec2(1., 0.)
        } else {
            vec2(-1., 0.)
        };
        let pad = if cut {
            90.
        } else {
            ((v.width as f32 * cam.run.length()) * 0.5 + 39.)
                .clamp(82., (r.width() * 0.44).max(82.))
        };
        push(
            Axis::Lower,
            bottom,
            cam.at(mid, offset, 0.),
            -side * pad,
            1.,
        );
        push(Axis::Upper, top, cam.at(mid, offset, 0.), side * pad, 1.);
    }
    if mode != Mode::Cut {
        let plan = mode == Mode::Plan;
        let h = if plan { 0. } else { 0.5 * (v.head() + v.sill) };
        let end = if s == Station::End { v.left } else { v.right() };
        let fix = if s == Station::End { v.right() } else { v.left };
        let factor = match s {
            Station::Start => 1.,
            Station::Center => 2.,
            Station::End => -1.,
        };
        let z = if plan { 0. } else { v.sill };
        let vertical = if plan { unit(cam.across) } else { up };
        let off = if plan { half } else { wall };
        let d = if plan {
            46. + half as f32 * cam.across.length()
        } else {
            (v.height as f32 * cam.rise.length() * 0.5 + 35.)
                .clamp(43., 0.43 * r.height().max(110.))
        };
        push(
            Axis::Width,
            cam.at(end, if plan { 0. } else { wall }, h),
            cam.at(fix, if plan { 0. } else { wall }, h),
            vertical * d,
            factor,
        );
        let mut src = cam.at(along, off, z);
        let mut a = cam.at(0., off, z);
        if !plan && s == Station::Center {
            // Getrennte Griffstellen für Brüstung und waagrechte Lage.
            src -= up * 21.;
            a -= up * 21.;
        }
        push(
            Axis::Along,
            src,
            a,
            -vertical
                * if plan {
                    (45. + 2. * half as f32 * cam.across.length()).min(104.)
                } else {
                    30.
                },
            1.,
        );
    }
    list
}
pub(super) fn witness(p: &Painter, v: &Mark, active: bool, hot: bool) {
    let tone = if active {
        WARM
    } else if hot {
        TEAL
    } else {
        INK
    };
    let [a, b] = v.line;
    let stroke = Stroke::new(1.0_f32, if active || hot { tone } else { FAINT });
    for q in [a, b] {
        let d = unit(v.d);
        p.line_segment([q - v.d + d * 5., q + d * 5.], stroke);
        p.line_segment([q - d * 4., q + d * 4.], Stroke::new(1.5_f32, tone));
    }
    p.line_segment(v.line, stroke);
    let scope = v.label;
    if scope.center().distance(a.lerp(b, 0.5)) > 14. {
        p.line_segment([a.lerp(b, 0.5), scope.center()], stroke);
    }
}
pub(super) fn paint(p: &Painter, v: &Mark, active: bool, hot: bool, editable: bool) {
    let tone = if active {
        WARM
    } else if hot {
        TEAL
    } else {
        INK
    };
    let scope = v.label;
    p.rect_filled(scope, 4., if active || hot { tone } else { Color32::WHITE });
    p.rect_stroke(
        scope,
        4.,
        Stroke::new(1.1_f32, tone),
        egui::StrokeKind::Inside,
    );
    p.text(
        scope.center(),
        Align2::CENTER_CENTER,
        mm(v.measured),
        sem(12.5),
        if active || hot { Color32::WHITE } else { tone },
    );
    if editable {
        let q = v.handle;
        let size = if hot || active { 7.8 } else { 6.5 };
        p.circle_filled(q, size + 2., Color32::WHITE);
        p.circle_filled(q, size, if active { WARM } else { TEAL });
        p.circle_filled(q, 2.4, Color32::WHITE);
    }
}
