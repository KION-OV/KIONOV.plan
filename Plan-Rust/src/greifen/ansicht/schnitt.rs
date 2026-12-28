use super::*;
use crate::schichten::{Lage, Stueck, Wand};
const DARK: Color32 = Color32::from_rgb(39, 60, 78);
const GLASS: Color32 = Color32::from_rgb(212, 240, 247);
const LIME: Color32 = Color32::from_rgb(239, 234, 216);
fn shade(q: Lage) -> Color32 {
    match q {
        Lage::Sturz | Lage::Randholz => Color32::from_rgb(198, 137, 69),
        Lage::Kern | Lage::Massiv | Lage::Randbeton | Lage::Randfuss => Color32::from_rgb(163, 183, 191),
        Lage::Daemmung | Lage::Randdaemmung => Color32::from_rgb(249, 218, 162),
        Lage::Innen => Color32::from_rgb(228, 232, 235),
        Lage::Glas => GLASS, // BIM-39
        Lage::Profil => DARK,
        _ => LIME,
    }
}
fn panel(p: &Painter, v: [Pos2; 4], fill: Color32, edge: Color32) {
    let mut pts = Vec::with_capacity(4);
    for q in v {
        if pts.last().is_none_or(|a: &Pos2| q.distance(*a) > 0.001) {
            pts.push(q)
        }
    }
    if pts.len() > 2 && pts[0].distance(pts[pts.len() - 1]) < 0.001 {
        pts.pop();
    }
    if pts.len() >= 3 {
        p.add(Shape::convex_polygon(pts, fill, Stroke::new(0.9_f32, edge)));
    }
}
fn layer(
    r: &Painter,
    view: Projection,
    a: [f64; 2],
    b: [f64; 2],
    fill: Color32,
    edge: Color32,
    cut: bool,
) {
    let [x, z] = a;
    let [y, h] = b;
    let project = |x, z| {
        if cut {
            view.at(0., x, z)
        } else {
            view.at(x, 0., z)
        }
    };
    panel(
        r,
        [project(x, z), project(x, h), project(y, h), project(y, z)],
        fill,
        edge,
    )
}
fn local(t: &Stueck, b: &Basis) -> [[f64; 2]; 4] {
    t.polygon
        .map(|p| [dot(b.axis, p - b.wall.a), dot(b.normal, p - b.wall.a)])
}
fn slice(poly: [[f64; 2]; 4], x: f64) -> Option<(f64, f64)> {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for i in 0..4 {
        let [a, b] = poly[i];
        let [c, d] = poly[(i + 1) % 4];
        if (a <= x) != (c <= x) {
            let t = (x - a) / (c - a);
            let u = b + t * (d - b);
            lo = lo.min(u);
            hi = hi.max(u)
        }
    }
    (hi - lo > 1e-8).then_some((lo, hi))
}
pub(super) fn section(p: &Painter, v: Projection, b: &Basis, q: Size, layers: &Wand) {
    let x = q.x(Station::Center);
    let at = |y, z| v.at(0., y, z);
    for t in &layers.teile {
        let Some((lo, hi)) = slice(local(t, b), x) else {
            continue;
        };
        layer(p, v, [lo, t.unten], [hi, t.oben], shade(t.lage), INK, true);
        let a = at(lo, t.oben);
        let d = at(hi, t.unten);
        if d.x - a.x > 9. && d.y - a.y > 9. {
            let poly = Rect::from_two_pos(a, d).shrink(1.);
            let pen = p.with_clip_rect(poly);
            let mut u = poly.left() - poly.height();
            let color = Color32::from_rgba_unmultiplied(44, 58, 65, 112);
            let mut n = 0;
            while u < poly.right() && n < 520 {
                pen.line_segment(
                    [pos2(u, poly.bottom()), pos2(u + poly.height(), poly.top())],
                    Stroke::new(0.79_f32, color),
                );
                u += 9.;
                n += 1
            }
        }
    }
    let gap = b.gap;
    let offset = b.recess;
    let half = b.frame;
    let [unten, oben] = b.gaps; // DET-05
    let lo = q.sill + unten;
    let top = q.head() - oben;
    let division = layers.rahmen.get(&b.original.id).and_then(|r| r.division);
    let frame = division.map_or(
        0.065_f64
            .min(0.2 * (q.width - 2. * gap))
            .min(0.19 * (q.height - unten - oben)),
        |v| v.rim,
    );
    if b.original.kind == Kind::Window {
        for y in [lo, top - frame] {
            layer(
                p,
                v,
                [offset - half, y],
                [offset + half, y + frame],
                TEAL,
                INK,
                true,
            )
        }
        if division.is_some_and(|d| (d.from_frame - d.frame_width() * 0.5).abs() < d.post * 0.5) {
            layer(
                p,
                v,
                [offset - half, lo + frame],
                [offset + half, top - frame],
                TEAL,
                INK,
                true,
            )
        } else {
            let edge = at(offset, lo + frame);
            let end = at(offset, top - frame);
            p.line_segment([edge, end], Stroke::new(4.5_f32, GLASS));
            for dx in [-0.008, 0.008] {
                let t = offset + dx;
                p.line_segment(
                    [at(t, lo + frame), at(t, top - frame)],
                    Stroke::new(1.0_f32, TEAL),
                );
            }
        }
        if let Some(known) = layers.rahmen.get(&b.original.id) {
            layer(
                p,
                v,
                [-b.wall.thick * 0.5 - known.vorsprung, q.sill],
                [b.wall.thick * 0.5 + 0.036, lo],
                LIME,
                INK,
                true,
            )
        }
    } else {
        layer(
            p,
            v,
            [offset - half, top - frame],
            [offset + half, top],
            DARK,
            INK,
            true,
        );
        layer(
            p,
            v,
            [offset - 0.024, lo],
            [offset + 0.024, top - frame],
            Color32::from_rgb(214, 170, 113),
            INK,
            true,
        );
    }
    let floor = at(0., 0.);
    p.hline(
        (floor.x - 137.)..=(floor.x + 137.),
        floor.y,
        Stroke::new(1.4_f32, INK),
    );
    p.text(
        floor + vec2(-20., 12.),
        Align2::RIGHT_TOP,
        format!("{} · {}", b.label, m(b.z)),
        sem(12.),
        INK,
    );
}
pub(super) fn plan(p: &Painter, v: Projection, b: &Basis, q: Size, layers: &Wand) {
    let z = q.sill + q.height * 0.5;
    for t in &layers.teile {
        if z >= t.unten && z < t.oben {
            panel(
                p,
                local(t, b).map(|[x, y]| v.at(x, y, 0.)),
                shade(t.lage),
                INK,
            )
        }
    }
    for i in b.neighbours.iter().chain(std::iter::once(&b.original)) {
        let selected = i.id == b.original.id;
        let [l, r] = if selected {
            [q.left, q.right()]
        } else {
            if !(i.sill <= z && z < i.sill + i.height) {
                continue;
            }
            b.range(i)
        };
        let face = layers.rahmen.get(&i.id);
        let half = face.map_or((b.wall.thick * 0.5).min(0.055), |s| s.halb);
        let mid = face.map_or(0., |s| s.mitte);
        let gap = face.map_or(0., |s| s.fuge);
        let hoch = face.map_or(0., |s| s.oben + s.unten);
        let color = if selected { TEAL } else { DARK };
        let at = |x, y| v.at(x, mid + y, 0.);
        let width = (r - l - 2. * gap).max(0.);
        let h = if selected { q.height } else { i.height };
        let division = face.and_then(|r| r.division);
        let f = division.map_or(0.065f64.min(width * 0.2).min((h - hoch) * 0.19), |v| {
            v.rim
        });
        for x in [l + gap, r - gap - f] {
            panel(
                p,
                [at(x, -half), at(x + f, -half), at(x + f, half), at(x, half)],
                color,
                INK,
            );
        }
        let a = l + gap + f;
        let c = r - gap - f;
        if i.kind == Kind::Window {
            for y in [-0.012, 0.012] {
                p.line_segment([at(a, y), at(c, y)], Stroke::new(1.2_f32, color));
            }
            if let Some(d) = division {
                let x = l + gap + d.from_frame - d.post * 0.5;
                panel(
                    p,
                    [
                        at(x, -half),
                        at(x + d.post, -half),
                        at(x + d.post, half),
                        at(x, half),
                    ],
                    color,
                    INK,
                );
            }
        } else {
            let reversed = dot(i.b - i.a, b.axis) < 0.;
            let pivot = if reversed { c } else { a };
            let end = if reversed { a } else { c };
            let d = end - pivot;
            p.line_segment(
                [at(pivot, 0.), at(pivot, d * i.swing())],
                Stroke::new(2.0_f32, color),
            );
            let arc = (0..=48)
                .map(|j| {
                    let alpha = j as f64 / 48. * std::f64::consts::FRAC_PI_2;
                    at(pivot + d * alpha.cos(), d * alpha.sin() * i.swing())
                })
                .collect::<Vec<_>>();
            p.add(Shape::line(arc, Stroke::new(1.1_f32, color)));
        }
    }
    let u = v.run.normalized();
    for (x, k, shift) in [(0., "A", -u), (b.length, "B", u)] {
        let pos = v.at(x, 0., 0.) + shift * 16.;
        p.circle_filled(pos, 10., DARK);
        p.text(pos, Align2::CENTER_CENTER, k, sem(12.), Color32::WHITE);
    }
}
pub(super) fn front(p: &Painter, v: Projection, b: &Basis, q: Size, layers: &Wand) {
    layer(
        p,
        v,
        [0., 0.],
        [b.length, b.wall.height],
        Color32::from_rgb(233, 238, 240),
        INK,
        false,
    );
    for i in b.neighbours.iter().chain(std::iter::once(&b.original)) {
        let frame = layers.rahmen.get(&i.id);
        let chosen = i.id == b.original.id;
        let gap = frame.map_or(0., |s| s.fuge);
        let (unten, oben) = frame.map_or((0., 0.), |s| (s.unten, s.oben));
        let [l, r] = if chosen {
            [q.left, q.right()]
        } else {
            b.range(i)
        };
        let lo = if chosen { q.sill } else { i.sill };
        let hi = if chosen { q.head() } else { i.sill + i.height };
        let color = if chosen { TEAL } else { FAINT };
        let win = i.kind == Kind::Window;
        let w = r - l - 2. * gap;
        let h = hi - lo - unten - oben;
        let division = frame.and_then(|r| r.division);
        let border = division.map_or(0.065f64.min(w * 0.2).min(h * 0.19), |v| v.rim);
        layer(p, v, [l, lo], [r, hi], Color32::WHITE, INK, false);
        layer(
            p,
            v,
            [l + gap, lo + unten],
            [r - gap, hi - oben],
            color,
            color,
            false,
        );
        let a = l + gap + border;
        let c = r - gap - border;
        let bottom = lo + unten + if win { border } else { 0. };
        let top = hi - oben - border;
        layer(
            p,
            v,
            [a, bottom],
            [c, top],
            if win { GLASS } else { LIME },
            color,
            false,
        );
        if win {
            if let Some(d) = division {
                let x = l + gap + d.from_frame;
                layer(
                    p,
                    v,
                    [x - d.post * 0.5, bottom],
                    [x + d.post * 0.5, top],
                    color,
                    color,
                    false,
                );
            } else {
                let panes = ((w / 1.30).ceil() as usize).clamp(1, 20);
                for j in 1..panes {
                    let pos = a + (c - a) * j as f64 / panes as f64;
                    layer(
                        p,
                        v,
                        [pos - border * 0.43, bottom],
                        [pos + border * 0.43, top],
                        color,
                        color,
                        false,
                    );
                }
            }
        } else {
            let button = if dot(i.b - i.a, b.axis) < 0. {
                a + (c - a) * 0.1
            } else {
                c - (c - a) * 0.1
            };
            let z = bottom + (top - bottom).min(2.) * 0.49;
            p.circle_filled(v.at(button, 0., z), 2.8, color);
        }
    }
    for (x, k) in [(0., "A"), (b.length, "B")] {
        let point = v.at(x, 0., 0.) + vec2(if x == 0. { -16. } else { 16. }, 0.);
        p.circle_filled(point, 10., DARK);
        p.text(point, Align2::CENTER_CENTER, k, sem(12.), Color32::WHITE);
    }
}
pub(super) fn previous(p: &Painter, v: Projection, s: Size, b: &Basis, mode: Mode, face: f64) {
    let frozen = match mode {
        Mode::Plan => {
            let h = b.wall.thick * 0.5;
            [
                [s.left, -h, 0.],
                [s.right(), -h, 0.],
                [s.right(), h, 0.],
                [s.left, h, 0.],
            ]
        }
        Mode::Cut => {
            let h = b.wall.thick * 0.5;
            [
                [0., -h, s.sill],
                [0., h, s.sill],
                [0., h, s.head()],
                [0., -h, s.head()],
            ]
        }
        _ => {
            let y = face * b.wall.thick * 0.5;
            [
                [s.left, y, s.sill],
                [s.right(), y, s.sill],
                [s.right(), y, s.head()],
                [s.left, y, s.head()],
            ]
        }
    };
    let pts = frozen
        .into_iter()
        .chain(std::iter::once(frozen[0]))
        .map(|[x, y, z]| v.at(x, y, z))
        .collect::<Vec<_>>();
    p.extend(Shape::dashed_line(&pts, Stroke::new(1.6_f32, WARM), 5., 4.));
}
