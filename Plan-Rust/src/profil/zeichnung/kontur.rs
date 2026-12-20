use super::*;
fn badge(p: &Painter, v: View, at: Pos2, text: &str, ink: Color32, bg: Color32, size: f32) {
    let galley = p.layout_no_wrap(text.into(), sem(size), ink);
    let extent = galley.size() + vec2(16., 8.);
    if extent.x > v.area.width() - 8. || extent.y > v.area.height() - 8. {
        return;
    }
    let mut loc = at - extent * 0.5;
    loc.x = loc
        .x
        .clamp(v.area.left() + 4., v.area.right() - 4. - extent.x);
    loc.y = loc
        .y
        .clamp(v.area.top() + 4., v.area.bottom() - 4. - extent.y);
    p.rect_filled(Rect::from_min_size(loc, extent), 4., bg);
    p.galley(loc + vec2(8., 4.), galley, ink)
}
// Bei Rechtecken sind die wahren Kantenlängen aussagekräftiger als
// die Breite und Höhe der achsparallelen Umgrenzung.
fn sides(g: &Profile) -> Option<[(Point, Point); 2]> {
    let q = &g.outside;
    if !q.closed() || q.edges.len() != 4 || q.edges.iter().any(|e| !matches!(e, Edge::Line { .. }))
    {
        return None;
    }
    let [a, b, c, d] = [
        q.start,
        q.edges[0].end(),
        q.edges[1].end(),
        q.edges[2].end(),
    ];
    let ab = (b - a).unit()?;
    let bc = (c - b).unit()?;
    if ab.dot(bc).abs() > 1e-10 || (b - a).dist(c - d) > 1e-8 || (c - b).dist(d - a) > 1e-8 {
        return None;
    }
    if ab.cross(bc) < 0. {
        Some([(b, a), (c, b)])
    } else {
        Some([(a, b), (b, c)])
    }
}
fn true_lengths(painter: &Painter, v: View, b: Bounds, g: Option<&Profile>) {
    let Some(pairs) = g.and_then(sides) else {
        return dimensions(painter, v, b);
    };
    let stroke = Stroke::new(1.05_f32, Color32::from_rgb(86, 116, 139));
    for (a, b) in pairs {
        let (x, y) = (v.pos(a), v.pos(b));
        let u = (y - x).normalized();
        let normal = vec2(u.y, -u.x);
        let off = normal * 25.;
        if x.distance(y) < 60. || !v.area.contains(x) || !v.area.contains(y) {
            continue;
        }
        for c in [x, y] {
            painter.line_segment([c + off * 0.20, c + off * 1.25], stroke);
            let diag = (u + normal) * 3.3;
            painter.line_segment(
                [c + off - diag, c + off + diag],
                Stroke::new(1.5_f32, stroke.color),
            );
        }
        painter.line_segment([x + off, y + off], stroke);
        badge(
            painter,
            v,
            x.lerp(y, 0.5) + off,
            &format!("{} mm", mm(a.dist(b))),
            INK,
            PAPER,
            12.,
        );
    }
}
fn dimensions(painter: &Painter, v: View, b: Bounds) {
    let hi = v.pos(b.hi);
    let lo = v.pos(b.lo);
    let w = hi.x - lo.x;
    let h = hi.y - lo.y;
    if w < 86. || h < 69. || !v.area.expand(5.).contains(lo) || !v.area.expand(5.).contains(hi) {
        return;
    }
    for (a, b, delta, val) in [
        (lo, pos2(hi.x, lo.y), vec2(0., -23.), b.size().x),
        (pos2(hi.x, lo.y), hi, vec2(24., 0.), b.size().y),
    ] {
        let col = Color32::from_rgb(112, 141, 161);
        for z in [a, b] {
            painter.line_segment(
                [z + delta * 0.26, z + delta * 1.25],
                Stroke::new(0.9_f32, col),
            );
            painter.line_segment(
                [z + delta - vec2(3.2, -3.2), z + delta + vec2(3.2, -3.2)],
                Stroke::new(1.3_f32, col),
            );
        }
        painter.line_segment([a + delta, b + delta], Stroke::new(1.0_f32, col));
        badge(
            painter,
            v,
            a.lerp(b, 0.5) + delta,
            &mm(val),
            INK,
            PAPER,
            12.,
        );
    }
}
fn handles(painter: &Painter, v: View, sk: &Sketch) {
    let Some(ix) = sk.selected else { return };
    let controls = sk.handles(ix);
    if controls.len() == 4 {
        for (i, j) in [(0, 1), (3, 2)] {
            painter.line_segment(
                [v.pos(controls[i].1), v.pos(controls[j].1)],
                Stroke::new(1.3_f32, TEAL),
            );
        }
    }
    for (h, q) in controls {
        let u = v.pos(q);
        if matches!(h, Handle::Start | Handle::End) {
            painter.circle(u, 4.2, WHITE, Stroke::new(2.0_f32, TEAL));
        } else {
            painter.rect(
                Rect::from_center_size(u, vec2(9., 9.)),
                1.,
                TEAL,
                Stroke::new(1.25_f32, WHITE),
                StrokeKind::Middle,
            );
        }
    }
}
fn guide(painter: &Painter, v: View, sk: &Sketch, q: Point, pad: &Pad) {
    let here = v.pos(q);
    let begin = sk.current().map(Path::end);
    let a = sk.pending.last().copied().or(begin);
    if sk.tool == Tool::Circle {
        if let Some(&c) = sk.pending.first() {
            let r = v.pos(c).distance(here);
            painter.circle_stroke(v.pos(c), r, Stroke::new(1.7_f32, TEAL));
            painter.line_segment([v.pos(c), here], Stroke::new(1.0_f32, TEAL));
        }
    } else if matches!(sk.tool, Tool::Cubic | Tool::Arc | Tool::Line) {
        let mut current = begin;
        for &u in sk.pending.iter().chain(std::iter::once(&q)) {
            if let Some(t) = current {
                painter.line_segment([v.pos(t), v.pos(u)], Stroke::new(1.0_f32, SUB));
            }
            painter.circle_filled(v.pos(u), 3.7, TEAL);
            current = Some(u)
        }
        let edge = match (sk.tool, sk.pending.as_slice()) {
            (Tool::Arc, [a]) => Some(Edge::arc(*a, q)),
            (Tool::Cubic, [a, b]) => Some(Edge::cubic(*a, *b, q)),
            (Tool::Line, _) => Some(Edge::line(q)),
            _ => None,
        };
        if let (Some(a), Some(e)) = (begin, edge) {
            if let Ok(pts) =
                Curve::new(a, e).and_then(|c| c.polyline((0.2 / v.scale).max(1e-8), 8192))
            {
                painter.add(Shape::line(
                    pts.into_iter().map(|t| v.pos(t)).collect(),
                    Stroke::new(1.8_f32, TEAL),
                ));
            }
        }
    }
    painter.circle(here, 5., WHITE, Stroke::new(1.6_f32, TEAL));
    for d in [vec2(10., 0.), vec2(0., 10.)] {
        painter.line_segment([here - d, here + d], Stroke::new(1.05_f32, TEAL));
    }
    if let Some(a) = a {
        let key = if sk.tool == Tool::Circle { "R" } else { "L" };
        let angle = (q - a).angle().to_degrees();
        let angle = decimal(angle, 4);
        let label = format!("{key} {} mm   ·   {angle}°", mm(a.dist(q)));
        let delta = if here.y > v.area.top() + 68. { -1. } else { 1. };
        badge(
            painter,
            v,
            here + vec2(82., 24. * delta),
            &label,
            WHITE,
            TEAL,
            12.,
        );
    }
    let snap = if pad.sheet.is_some() {
        "Vorschau"
    } else {
        pad.aim.badge.as_str()
    };
    if !snap.is_empty() {
        let dir = if here.y > v.area.top() + 68. { -1. } else { 1. };
        badge(
            painter,
            v,
            here + vec2(82., (if a.is_some() { 50. } else { 24. }) * dir),
            snap,
            WHITE,
            INK,
            12.,
        );
    }
}
pub(super) fn work(p: &Painter, v: View, pad: &Pad) {
    use crate::profil::dialog::ausformung::Operation;
    if !pad.trim.active
        || pad.sheet.is_some()
        || pad.check.is_some()
        || pad.prompt
        || pad.drag.is_some()
        || pad.fields_dirty()
    {
        return;
    }
    let Ok((_, next)) = pad.preview_trim() else {
        return;
    };
    let mark = Color32::from_rgb(170, 78, 26);
    let pin = |q: Point| {
        p.circle(v.pos(q), 4.5, WHITE, Stroke::new(1.7_f32, mark));
    };
    match next {
        Operation::Round(f) => {
            let Ok(c) = Curve::new(f.first, f.edge) else {
                return;
            };
            let Ok(line) = c.polyline((0.2 / v.scale).max(1e-8), 8192) else {
                return;
            };
            p.add(Shape::line(
                line.into_iter().map(|q| v.pos(q)).collect(),
                Stroke::new(3.2_f32, mark),
            ));
            for q in [f.first, f.last] {
                p.line_segment([v.pos(f.center), v.pos(q)], Stroke::new(1.1_f32, mark));
                pin(q)
            }
            pin(f.center);
            badge(
                p,
                v,
                v.pos(f.center) + vec2(0., 20.),
                &format!("R {} mm", mm(f.radius)),
                WHITE,
                mark,
                12.5,
            );
        }
        Operation::Divide(_, q) => {
            pin(q);
            badge(
                p,
                v,
                v.pos(q) + vec2(0., 22.),
                &format!(
                    "Teilpunkt · {} mm",
                    mm(number(&pad.trim.value).unwrap_or_default())
                ),
                WHITE,
                mark,
                12.5,
            )
        }
        Operation::Rigid(op, base) => {
            if let Some(g) = &pad.state.sketch.geom {
                let sketch = g.transform(|q| op.apply(q));
                contour(p, v, &sketch, mark, None, None, false);
                pin(base)
            }
        }
        Operation::Stretch(a, b) => {
            let delta = v.pos(b) - v.pos(a);
            if delta.length() > 4. {
                p.arrow(v.pos(a), delta, Stroke::new(1.7_f32, mark));
            }
            pin(b)
        }
    }
}
pub(super) fn scene(painter: &Painter, v: View, pad: &Pad, indicator: Option<Point>) {
    let sk = &pad.state.sketch;
    if let Some(r) = &pad.check {
        if let Some(q) = &r.before {
            contour(
                painter,
                v,
                &q.shape,
                if r.after.is_some() { SUB } else { RED },
                Some(RED.gamma_multiply(0.04)),
                None,
                false,
            )
        }
        if let Some(q) = &r.after {
            contour(
                painter,
                v,
                &q.shape,
                TEAL,
                Some(TEAL.gamma_multiply(0.11)),
                None,
                false,
            )
        }
        if let Some(m) = &r.result {
            true_lengths(painter, v, m.bounds(), r.after.as_ref().map(|d| &d.shape))
        }
        return;
    }
    if let Some(vorschlag) = pad.offer.as_ref() {
        if let Some(g) = sk.geom.as_ref() {
            contour(painter, v, g, SUB, None, None, false)
        }
        if let Ok(r) = vorschlag.recipe.profile() {
            contour(
                painter,
                v,
                &r,
                TEAL,
                Some(TEAL.gamma_multiply(0.14)),
                None,
                false,
            );
            if let Ok(m) = r.measure() {
                true_lengths(painter, v, m.bounds, Some(&r))
            }
        }
        return;
    }
    if let Some(g) = sk.geom.as_ref() {
        let valid = pad.result.as_ref().ok();
        let fill = valid
            .and_then(|m| m.area())
            .map(|_| TEAL.gamma_multiply(0.095));
        contour(painter, v, g, INK, fill, sk.selected, true);
        if let Some(m) = valid {
            if sk.tool == Tool::Select && pad.drag.is_none() {
                true_lengths(painter, v, m.bounds(), Some(g))
            }
        } else if let Err(e) = &pad.result {
            if !matches!(e.why, Problem::Empty | Problem::Open) {
                for ix in [e.at, e.other].into_iter().flatten() {
                    if let Some(r) = g.get(ix.ring).filter(|r| ix.edge < r.edges.len()) {
                        let pts = match r
                            .curve(ix.edge)
                            .and_then(|c| c.polyline((0.2 / v.scale).max(1e-8), 8192))
                        {
                            Ok(points) => points,
                            Err(_) => vec![r.begin(ix.edge), r.edges[ix.edge].end()],
                        };
                        painter.add(Shape::line(
                            pts.into_iter().map(|q| v.pos(q)).collect(),
                            Stroke::new(3.5_f32, RED),
                        ));
                    }
                }
            }
        }
        if sk.tool == Tool::Select {
            handles(painter, v, sk)
        }
    }
    if let Some(q) = indicator {
        guide(painter, v, sk, q, pad)
    }
    if sk.geom.is_none() && indicator.is_none() && sk.pending.is_empty() {
        badge(
            painter,
            v,
            v.area.center(),
            "Ersten Punkt setzen oder Maße eingeben",
            INK,
            WHITE,
            15.,
        )
    }
}
