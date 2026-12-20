//! Geschlossene Außenhülle je gerader Sanitärstrecke. Alle Längen in Metern.
use super::*;

const SIDES: usize = 16;
#[cfg(test)]
mod tests;
type Vertex = (Pt, f64);

impl Network {
    pub(crate) fn has_pipes(&self) -> bool {
        self.links.values().any(|l| {
            self.points
                .get(&l.a)
                .is_some_and(|n| matches!(n.s, Water | Drain))
        })
    }

    pub(crate) fn pipe_faces(
        &self,
        b: &Book,
        single: Option<usize>,
        gap: f64,
        section: Option<(Pt, Pt)>,
        mut emit: impl FnMut([Vertex; 3], [u8; 3]),
    ) {
        for l in self.links.values() {
            let (Some(a), Some(t)) = (self.points.get(&l.a), self.points.get(&l.b)) else {
                continue;
            };
            let color = match a.s {
                Water => [0, 134, 124],
                Drain => [54, 91, 157],
                _ => continue,
            };
            if a.s != t.s
                || !a.level_ok(b)
                || !t.level_ok(b)
                || single.is_some_and(|ix| a.ix != ix || t.ix != ix)
            {
                continue;
            }
            let [rx, ry] = l.size.map(|mm| mm * 0.0005);
            if let Some((origin, u)) = section {
                let side = |p: Pt| {
                    let v = p - origin;
                    u.x * v.y - u.y * v.x
                };
                let (x, y) = (side(a.p), side(t.p));
                if x.min(y) > rx.max(ry) || x.max(y) < -rx.max(ry) {
                    continue;
                }
            }
            let z = |n: &Node| n.height(b) + gap * n.ix as f64;
            let start = (a.p, z(a));
            let end = (t.p, z(t));
            let span = a.p.dist(t.p);
            let dz = end.1 - start.1;
            let len = span.hypot(dz);
            if len < 1e-8 {
                continue;
            }
            // Zwei senkrechte Radien in der Ebene normal zur räumlichen Rohrachse.
            let along = if span < 1e-10 {
                Pt::new(1., 0.)
            } else {
                (t.p - a.p) * (1. / span)
            };
            let across = Pt::new(-along.y, along.x);
            let ring = |i: usize| {
                let (s, c) = (std::f64::consts::TAU * i as f64 / SIDES as f64).sin_cos();
                let xy = across * (rx * c) - along * (ry * s * dz / len);
                let h = ry * s * span / len;
                [(start.0 + xy, start.1 + h), (end.0 + xy, end.1 + h)]
            };
            let mut last = ring(0);
            for i in 1..=SIDES {
                let next = ring(i % SIDES);
                emit([last[0], next[0], next[1]], color);
                emit([last[0], next[1], last[1]], color);
                emit([start, next[0], last[0]], color);
                emit([end, last[1], next[1]], color);
                last = next;
            }
        }
    }
}

// In der Wandebene ist die Projektion eines geraden Rohrs ein Rechteck.
// Trennachsen sind Station, Höhe, Rohrachse und ihre Normale.
pub(super) fn overlaps_opening(
    start: [f64; 2],
    end: [f64; 2],
    rect: [[f64; 2]; 2],
    size: [f64; 2],
) -> bool {
    let [x, y] = start;
    let (dx, dy) = (end[0] - x, end[1] - y);
    let len = dx.hypot(dy);
    if len < 1e-9 {
        return false;
    }
    let (u, v) = (dx / len, dy / len);
    let radius = if dx.abs() < 1e-9 {
        size[0].max(size[1])
    } else {
        size[1]
    } * 0.0005;
    let [[a, b], [c, d]] = rect;
    let (ox, oy) = (x + dx * 0.5 - (a + c) * 0.5, y + dy * 0.5 - (b + d) * 0.5);
    [(1., 0.), (0., 1.), (u, v), (-v, u)]
        .into_iter()
        .all(|(m, n)| {
            let reach = (m * u + n * v).abs() * len * 0.5 + (m * v - n * u).abs() * radius;
            (ox * m + oy * n).abs()
                <= reach + ((a - c).abs() * m.abs() + (b - d).abs() * n.abs()) * 0.5 + 1e-9
        })
}
