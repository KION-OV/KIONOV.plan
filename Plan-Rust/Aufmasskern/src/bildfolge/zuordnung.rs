use super::*;
// Epipolarlinien allein reichen bei Reihenfenstern und regelmäßigem Mauerwerk nicht.
// Die Bewegung muss zu mehreren unabhängigen Nachbarn passen. Bei deutlicher
// Rotation wird eine stetige örtliche Änderung des Bewegungsfelds zugelassen.
pub(super) fn consistent(
    a: [u32; 2],
    b: [u32; 2],
    points: &[Match],
    poll: &mut impl FnMut() -> Result<()>,
) -> Result<Vec<Match>> {
    if points.len() < 15 {
        return Ok(points.to_vec());
    }
    let shape = |p: P| {
        [
            p[0] * a[0] as f64 / b[0] as f64,
            p[1] * a[1] as f64 / b[1] as f64,
        ]
    };
    let length = |p: P| p[0].hypot(p[1]);
    let dist = |p: P, q: P| (p[0] - q[0]).hypot(p[1] - q[1]);
    let field: Vec<_> = points
        .iter()
        .map(|m| {
            let p = shape(m.b);
            [p[0] - m.a[0], p[1] - m.a[1]]
        })
        .collect();
    let mut shift = field.iter().copied().map(length).collect::<Vec<_>>();
    shift.sort_by(f64::total_cmp);
    let median = shift[shift.len() / 2];
    let span = (a[0] as f64).hypot(a[1] as f64);
    let mut out = Vec::new();
    let mut candidates = Vec::new();
    for (i, p) in points.iter().enumerate() {
        if i % 64 == 0 {
            poll()?
        }
        if length(field[i]) > median * 3. + span * 0.025 {
            continue;
        }
        candidates.clear();
        for (j, m) in points.iter().enumerate() {
            if i == j {
                continue;
            }
            let d = dist(p.a, m.a);
            if d < span * 0.185 && d > 4. {
                let drift = dist(field[i], field[j]);
                candidates.push((d, drift))
            }
        }
        let k = candidates.len().min(18);
        if k < 2 {
            continue;
        }
        if k < candidates.len() {
            candidates.select_nth_unstable_by(k, |a, b| a.0.total_cmp(&b.0));
        }
        let mut votes = 0;
        for &(d, e) in &candidates[..k] {
            if e < 1.7 + d * 0.044 + median * 0.015 {
                votes += 1
            }
        }
        if votes >= k.div_ceil(4).max(2) {
            out.push(p.clone())
        }
    }
    Ok(out)
}
fn diff(a: [u64; 4], b: [u64; 4]) -> u16 {
    ((a[0] ^ b[0]).count_ones()
        + (a[1] ^ b[1]).count_ones()
        + (a[2] ^ b[2]).count_ones()
        + (a[3] ^ b[3]).count_ones()) as u16
}
#[derive(Clone, Copy)]
struct Closest {
    first: u16,
    next: u16,
    id: usize,
}
impl Closest {
    const EMPTY: Self = Self {
        first: 257,
        next: 257,
        id: usize::MAX,
    };
    fn offer(&mut self, d: u16, n: usize) {
        if d < self.first {
            self.next = self.first;
            self.first = d;
            self.id = n
        } else if d < self.next {
            self.next = d
        }
    }
    fn unique(self) -> bool {
        self.first <= 77 && self.next < 257 && self.first * 100 + 100 < 80 * self.next
    }
}
fn rotated(anchor: P, [x, y]: P, s: f64, c: f64) -> P {
    [anchor[0] + x * c - y * s, anchor[1] + x * s + y * c]
}
fn flow(a: &Gray, b: &Gray, x: P, y: P, angle: f64) -> Option<P> {
    let (s, c) = angle.sin_cos();
    let mut at = y;
    for _ in 0..7 {
        let (mut u, mut v, mut err) = (0., 0., 0.);
        let (mut xx, mut xy, mut yy, mut xh, mut yh) = (0., 0., 0., 0., 0.);
        for j in -4..=4 {
            for i in -4..=4 {
                let d = [i as f64, j as f64];
                let [p, q] = rotated(at, d, s, c);
                let e = a.at([x[0] + d[0], x[1] + d[1]])? - b.at([p, q])?;
                let gx = (b.at([p + 1., q])? - b.at([p - 1., q])?) * 0.5;
                let gy = (b.at([p, q + 1.])? - b.at([p, q - 1.])?) * 0.5;
                u += gx;
                v += gy;
                err += e;
                xx += gx * gx;
                xy += gx * gy;
                yy += gy * gy;
                xh += gx * e;
                yh += gy * e;
            }
        }
        xx -= u * u / 81.;
        xy -= u * v / 81.;
        yy -= v * v / 81.;
        xh -= u * err / 81.;
        yh -= v * err / 81.;
        let det = xx * yy - xy * xy;
        if det < 1e3 {
            return None;
        }
        let delta = [(yy * xh - xy * yh) / det, (xx * yh - xy * xh) / det];
        at[0] += delta[0];
        at[1] += delta[1];
        if (at[0] - y[0]).hypot(at[1] - y[1]) > 3.1 {
            return None;
        }
        if delta[0].hypot(delta[1]) < 0.015 {
            break;
        }
    }
    Some(at)
}
pub(super) fn correlation(a: &Gray, b: &Gray, x: P, y: P, angle: f64) -> Option<f64> {
    let (s, c) = angle.sin_cos();
    let (mut u, mut v, mut xx, mut yy, mut xy) = (0., 0., 0., 0., 0.);
    for j in -5..=5 {
        for i in -5..=5 {
            let p = a.at([x[0] + i as f64, x[1] + j as f64])?;
            let q = b.at(rotated(y, [i as f64, j as f64], s, c))?;
            u += p;
            v += q;
            xx += p * p;
            yy += q * q;
            xy += p * q;
        }
    }
    let (sx, sy) = (xx - u * u / 121., yy - v * v / 121.);
    if sx < 1000. || sy < 1000. {
        return None;
    }
    Some((xy - u * v / 121.) / (sx * sy).sqrt())
}
pub(super) fn pair(
    a: &Frame,
    b: &Frame,
    poll: &mut impl FnMut() -> Result<()>,
) -> Result<Vec<Match>> {
    let mut ab = vec![Closest::EMPTY; a.features.len()];
    let mut ba = vec![Closest::EMPTY; b.features.len()];
    for (i, x) in a.features.iter().enumerate() {
        if i % 64 == 0 {
            poll()?
        }
        for (j, y) in b.features.iter().enumerate() {
            if x.strength > 20. * y.strength || y.strength > 20. * x.strength {
                continue;
            }
            let d = diff(x.desc, y.desc).min(diff(x.rot, y.rot) + 4);
            ab[i].offer(d, j);
            ba[j].offer(d, i)
        }
    }
    let mut out = Vec::new();
    for (i, p) in ab.iter().enumerate() {
        if !p.unique() {
            continue;
        }
        let j = p.id;
        let q = &ba[j];
        if !q.unique() || q.id != i {
            continue;
        }
        if i % 16 == 0 {
            poll()?
        }
        let (x, y) = (&a.features[i], &b.features[j]);
        let angle = if diff(x.desc, y.desc) <= diff(x.rot, y.rot) + 4 {
            0.
        } else {
            y.angle - x.angle
        };
        let Some(at) = flow(&a.pixels, &b.pixels, x.xy, y.xy, angle) else {
            continue;
        };
        if !correlation(&a.pixels, &b.pixels, x.xy, at, angle).is_some_and(|r| r > 0.83) {
            continue;
        }
        let Some(back) = flow(&b.pixels, &a.pixels, at, x.xy, -angle) else {
            continue;
        };
        if (back[0] - x.xy[0]).hypot(back[1] - x.xy[1]) > 0.65 {
            continue;
        }
        out.push(Match {
            a: x.xy,
            b: at,
            ia: i as u32,
            ib: j as u32,
            distance: p.first,
            error: 0.,
        });
    }
    Ok(out)
}
