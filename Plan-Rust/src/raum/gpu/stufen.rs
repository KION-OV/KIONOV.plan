//! Auflösung aus der echten Fensterprojektion. Im Parallelriss ist die
//! projizierte Größe für jeden Punkt derselben Tiefe und darüber hinaus
//! identisch. Der Blickabstand wirkt über den Zoom der Kamera. Eine zweite
//! Verkürzung mit dem Z-Puffer würde weiter hinten liegende Fenster verlieren.
use super::*;
const GROUPS: usize = 256;
const IN: f32 = 0.56; // Beim Annähern in physikalischen Bildpunkten.
const OUT: f32 = 0.38;
const MAX_SHAPES: usize = 8192;

#[derive(Clone, Copy)]
struct Screen {
    right: V,
    up: V,
    rate: f32,
}
impl Screen {
    fn new(u: &Uniform, size: [f32; 2]) -> Self {
        let row = |r: [f32; 4], d: f32| V(r[0], r[1], r[2]) * (d * 0.5);
        let right = row(u.right, size[0]);
        let up = row(u.up, size[1]);
        Self {
            right,
            up,
            rate: right.len().max(up.len()),
        }
    }
    fn project(self, p: V) -> [f32; 2] {
        [p.dot(self.right), p.dot(self.up)]
    }
}
// Parallelepiped der acht Eckpunkte. Bei einer Abweichung vom Parallelepiped
// vergrößert die doppelte Restlänge die Bildschirmhülle konservativ.
struct Shape {
    tier: usize,
    rays: [V; 3],
    extra: f32,
}
impl Shape {
    fn from(tier: usize, xy: [f32; 2], pts: &[mesh::Point]) -> Self {
        let rotated = |r: &mesh::Point| {
            let [x, y, z] = r.p;
            V(x * xy[0] - y * xy[1], x * xy[1] + y * xy[0], z)
        };
        let origin = rotated(&pts[0]);
        let q = |i: usize| rotated(&pts[i]) - origin;
        let a = q(1);
        let b = q(3);
        let c = q(4);
        let extra = [
            q(2) - (a + b),
            q(5) - (a + c),
            q(6) - (a + b + c),
            q(7) - (b + c),
        ]
        .into_iter()
        .map(|x| x.len())
        .fold(0., f32::max);
        Self {
            tier,
            rays: [a, b, c],
            extra: 2. * extra + 0.0005,
        }
    }
    fn pixels(&self, screen: Screen) -> f32 {
        let edges = self.rays.map(|v| screen.project(v));
        let mut width = f32::INFINITY;
        for [x, y] in edges {
            let len = (x * x + y * y).sqrt();
            if len <= 1e-10 {
                continue;
            }
            let d = edges
                .iter()
                .map(|&[a, b]| (x * b - y * a).abs())
                .sum::<f32>()
                / len;
            width = width.min(d);
        }
        width + self.extra * screen.rate
    }
}
struct Detail {
    shapes: Vec<Shape>,
    complete: bool,
}
#[derive(Clone)]
pub(super) struct Choice {
    pub solo: usize,
    pub lines: usize,
    pub member: [u8; GROUPS],
    pub rate: f32,
}
impl Default for Choice {
    fn default() -> Self {
        Self {
            solo: 0,
            lines: 0,
            member: [0; GROUPS],
            rate: 0.,
        }
    }
}
fn detail(previous: usize, sizes: [f32; 3]) -> usize {
    let mut value = 0;
    for (i, pixels) in sizes.into_iter().enumerate() {
        if !pixels.is_finite() || pixels >= if i < previous { OUT } else { IN } {
            value = i + 1
        }
    }
    value
}
fn steps(previous: usize, thresholds: &[f32], amount: f32) -> usize {
    thresholds
        .iter()
        .enumerate()
        .filter(|(i, x)| amount >= **x * if *i < previous { 0.80 } else { 1. })
        .count()
}
pub(super) struct Levels {
    items: Vec<Detail>,
    previous: [Mutex<Choice>; 2],
}
impl Levels {
    pub fn from(m: &Mesh) -> Self {
        let mut items = Vec::with_capacity(m.shared.groups.len());
        let mut remaining = MAX_SHAPES;
        for h in &m.shared.groups {
            let mut shapes = Vec::new();
            let mut axes = Vec::with_capacity(2);
            let mut complete = true;
            for p in &m.shared.placed[h.first as usize..(h.first + h.instances) as usize] {
                if !axes
                    .iter()
                    .any(|a: &[f32; 2]| a[0] == p.axis[0] && a[1] == p.axis[1])
                {
                    if axes.len() == 8 {
                        complete = false;
                        break;
                    }
                    axes.push(p.axis)
                }
            }
            let count = (h.counts[3] - h.counts[0]) as usize * axes.len();
            if complete && count <= remaining {
                remaining -= count;
                for xy in axes {
                    for k in h.counts[0]..h.counts[3] {
                        let tier = h.counts.partition_point(|&c| c <= k);
                        let a = h.vertex as usize + k as usize * 8;
                        shapes.push(Shape::from(tier, xy, &m.shared.points[a..a + 8]))
                    }
                }
            } else {
                complete = false
            }
            items.push(Detail { shapes, complete })
        }
        Self {
            items,
            previous: Default::default(),
        }
    }
    pub fn choose(&self, u: &Uniform, size: [f32; 2], slot: usize, full: bool) -> Choice {
        let s = Screen::new(u, size);
        if full || s.rate >= 38. || !s.rate.is_finite() || s.rate <= 0. {
            let q = Choice {
                solo: 3,
                lines: 2,
                member: [3; GROUPS],
                rate: s.rate,
            };
            if !full {
                *self.previous[slot].lock().unwrap() = q.clone()
            }
            return q;
        }
        let mut last = self.previous[slot].lock().unwrap();
        // Für einzelne Quader sind die maximalen Abmessungen je Größenklasse
        // maßgeblich. Auswahl, Streben, Decken, Glas und Wanddurchbrüche bleiben.
        last.solo = detail(last.solo, [0.15, 0.063, 0.032].map(|w| s.rate * w * 1.415));
        last.lines = steps(last.lines, &[2.6, 9.], s.rate);
        for (i, g) in self.items.iter().enumerate() {
            if !g.complete {
                last.member[i] = 3;
                continue;
            }
            let mut widths = [0f32; 3];
            for q in &g.shapes {
                let d = q.pixels(s);
                let old = &mut widths[q.tier - 1];
                *old = if d.is_finite() {
                    (*old).max(d)
                } else {
                    f32::INFINITY
                }
            }
            last.member[i] = detail(last.member[i] as usize, widths) as u8
        }
        last.rate = s.rate;
        last.clone()
    }
}
#[cfg(test)]
mod tests;
