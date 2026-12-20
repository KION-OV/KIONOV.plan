//! Vertikaler Schnitt quer zur Wandachse und Grundrissumriss der Wandform.
//! Beide verwenden dieselben Funktionen `offset` und `top` wie Netz und Aufmaß.
use super::*;

/// Schnitt an einer Station. Die Punkte liegen in (u, z): u quer zur Achse
/// in Richtung der linken Seite von A → B, z ab Wandfuß.
#[derive(Clone, Debug, Default)]
pub(crate) struct Section {
    pub station: f64,
    pub parts: Vec<Vec<[f64; 2]>>,
    pub opening: Option<u32>,
}
impl Section {
    pub fn area(&self) -> f64 {
        self.parts
            .iter()
            .map(|p| {
                p.iter()
                    .zip(p.iter().cycle().skip(1))
                    .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
                    .sum::<f64>()
                    .abs()
                    * 0.5
            })
            .sum()
    }
}
/// Teil von [0, 1], auf dem die affine Funktion f0 + (f1 - f0) q positiv ist.
fn positive(f0: f64, f1: f64) -> Option<[f64; 2]> {
    let d = f1 - f0;
    if d.abs() < EPS {
        return (f0 > EPS).then_some([0., 1.]);
    }
    let root = -f0 / d;
    let [a, b] = if d > 0. { [root, 1.] } else { [0., root] };
    let [a, b] = [a.max(0.), b.min(1.)];
    (b - a > EPS).then_some([a, b])
}
fn convex_overlap(a: &[Pt], b: &[Pt]) -> bool {
    // Trennachsen beider konvexer Umrisse. Berührung zählt nicht als Belegung.
    for poly in [a, b] {
        for (p, q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            let e = *q - *p;
            if e.x.hypot(e.y) < EPS {
                continue;
            }
            let n = flip(e) * e.x.hypot(e.y).recip();
            let span = |s: &[Pt]| {
                s.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], x| {
                    let d = dot(*x, n);
                    [lo.min(d), hi.max(d)]
                })
            };
            let ([a0, a1], [b0, b1]) = (span(a), span(b));
            if a1.min(b1) - a0.max(b0) < 0.001 {
                return false;
            }
        }
    }
    true
}
impl Wall {
    /// Bereich der Wandtiefe q, in dem die Station s innerhalb der Laibungen liegt.
    fn hole_at(&self, s: f64) -> Option<(Opening, [f64; 2])> {
        self.holes.iter().find_map(|h| {
            let [a0, a1] = positive(s - h.left[0], s - h.left[1])?;
            let [b0, b1] = positive(h.right[0] - s, h.right[1] - s)?;
            let (lo, hi) = (a0.max(b0), a1.min(b1));
            (hi - lo > EPS).then_some((*h, [lo, hi]))
        })
    }
    pub fn section(&self, s: f64) -> Section {
        let s = s.clamp(0., self.length());
        let point = |q: f64, z: f64| [self.offset(s, q, z), z];
        let column = |q0: f64, q1: f64, lo: f64, hi: Option<f64>| {
            let h = |q: f64| hi.unwrap_or_else(|| self.top(s, q));
            vec![point(q0, lo), point(q1, lo), point(q1, h(q1)), point(q0, h(q0))]
        };
        let mut out = Section {
            station: s,
            ..Section::default()
        };
        match self.hole_at(s) {
            None => out.parts.push(column(0., 1., 0., None)),
            Some((h, [a, b])) => {
                out.opening = Some(h.id);
                if a > EPS {
                    out.parts.push(column(0., a, 0., None))
                }
                if h.sill > EPS {
                    out.parts.push(column(a, b, 0., Some(h.sill)))
                }
                out.parts.push(column(a, b, h.top, None));
                if b < 1. - EPS {
                    out.parts.push(column(b, 1., 0., None))
                }
            }
        }
        out
    }
    /// Belegte Grundfläche bis zur Höhe `upto` über dem Wandfuß als Streifen.
    pub fn footprint(&self, upto: f64) -> Vec<[Pt; 4]> {
        let l = self.length();
        let n = self.count(l, 0.002).max(16);
        let band = |s: f64| {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for q in [0., 1.] {
                for z in [0., upto.min(self.top(s, q)).max(0.)] {
                    let u = self.offset(s, q, z);
                    lo = lo.min(u);
                    hi = hi.max(u);
                }
            }
            let (p, v) = self.axis.station(s);
            (p + v * lo, p + v * hi)
        };
        (0..n)
            .map(|i| {
                let (a, b) = band(l * i as f64 / n as f64);
                let (c, d) = band(l * (i + 1) as f64 / n as f64);
                [a, c, d, b]
            })
            .collect()
    }
    /// Überdeckt die Wand bis zur Höhe `upto` den Umriss eines Stellplatzes?
    pub fn occupies(&self, ring: &[Pt; 4], upto: f64) -> bool {
        self.footprint(upto)
            .iter()
            .any(|strip| convex_overlap(strip, ring))
    }
}
