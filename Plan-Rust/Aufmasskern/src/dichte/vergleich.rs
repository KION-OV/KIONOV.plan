//! Inverse Tiefe mit robustem Mehrbildvergleich. Beim Feinschritt wird
//! das Referenzfenster für jede Kamera lokal affin in ihr Bild übertragen.
use super::*;
const TAPS: usize = 25;
const SAMPLE: [i32; 5] = [-4, -2, 0, 2, 4];
const MAX_STEPS: usize = 192;
struct Patch {
    value: [f32; TAPS],
    energy: f32,
}
impl Patch {
    fn take(g: &Gray, p: P) -> std::result::Result<Self, Gap> {
        let [w, h] = g.size().map(|n| n as usize);
        let [x, y] = p.map(|n| n as usize);
        if x < 6 || y < 6 || x + 7 >= w || y + 7 >= h {
            return Err(Gap::Border);
        }
        let mut a = [0_f32; TAPS];
        for (i, &j) in SAMPLE.iter().enumerate() {
            let row = (y as i32 + j) as usize * w;
            for (k, &dx) in SAMPLE.iter().enumerate() {
                a[k + 5 * i] = g.pixels()[row + (x as i32 + dx) as usize] as f32;
            }
        }
        let mean = a.iter().sum::<f32>() / (TAPS as f32);
        let mut energy = 0.;
        for s in &mut a {
            *s -= mean;
            energy += *s * *s;
        }
        if energy < (TAPS as f32) * 12. {
            return Err(Gap::Contrast);
        }
        Ok(Self { value: a, energy })
    }
    #[inline]
    fn score(&self, cross: f32, sum: f32, squares: f32) -> f32 {
        let d = squares - sum * sum / (TAPS as f32);
        if d < (TAPS as f32) * 4. {
            return -1.;
        }
        (cross / (self.energy * d).sqrt()).clamp(-1., 1.)
    }
    #[inline(always)]
    fn quick(&self, image: &Gray, pos: P) -> f32 {
        let [w, h] = image.size().map(|i| i as usize);
        let [x, y] = pos.map(|n| n.max(0.) as usize);
        if x < 5 || y < 5 || x >= w - 5 || y >= h - 5 {
            return -1.;
        }
        let mut cross = 0.;
        let mut sum = 0.;
        let mut squares = 0.;
        let a = image.pixels();
        for r in 0..5 {
            let k = (y - 4 + r * 2) * w + x - 4;
            let row = &a[k..k + 9];
            for j in 0..5 {
                let b = row[j * 2] as f32;
                cross += self.value[r * 5 + j] * b;
                sum += b;
                squares += b * b;
            }
        }
        self.score(cross, sum, squares)
    }
    fn exact(&self, g: &Gray, at: P, x: P, y: P) -> f32 {
        let mut cross = 0.;
        let mut sum = 0.;
        let mut squares = 0.;
        for (row, &j) in SAMPLE.iter().enumerate() {
            let u = at[0] + y[0] * j as f64;
            let v = at[1] + y[1] * j as f64;
            for (col, &i) in SAMPLE.iter().enumerate() {
                let Some(b) = g.at([u + x[0] * i as f64, v + x[1] * i as f64]) else {
                    return -1.;
                };
                let b = b as f32;
                cross += self.value[row * 5 + col] * b;
                sum += b;
                squares += b * b;
            }
        }
        self.score(cross, sum, squares)
    }
}
pub(super) struct Sweep<'a> {
    min: f64,
    max: f64,
    lens: Lens,
    image: &'a Gray,
    pairs: &'a [Pair<'a>],
}
#[derive(Clone, Copy, Default)]
struct Prediction {
    v: V,
    x: V,
    y: V,
    /// Pixelverschiebung pro Einheit inverser Tiefe.
    speed: f64,
}
fn offset(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn distance(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
// Das große Fenster kann an einer Kante das Muster des Nachbarbauteils
// treffen. Die innere Fläche muss den Treffer separat tragen. Die diffuse
// Belichtung darf dabei begrenzt wechseln. Ein strukturfreier Mittelpunkt
// erhält keine eigene Tiefe aus dem Umfeld.
fn core(
    image: &Gray,
    g: &Gray,
    p: P,
    d: &Prediction,
    pair: &Pair,
    lens: Lens,
    u: f64,
) -> Option<bool> {
    let origin = pair.projection(lens, d.v, u)?;
    let du = offset(pair.projection(lens, d.x, u)?, origin);
    let dv = offset(pair.projection(lens, d.y, u)?, origin);
    let mut sample = [0.; 25];
    let mut absolute = [0.; 25];
    let (mut aa, mut bb, mut ab, mut a0, mut b0) = (0., 0., 0., 0., 0.);
    for j in -2..=2 {
        for i in -2..=2 {
            let (x, y) = (i as f64, j as f64);
            let a = image.at([p[0] + x, p[1] + y])?;
            let b = g.at([
                origin[0] + x * du[0] + y * dv[0],
                origin[1] + x * du[1] + y * dv[1],
            ])?;
            let k = ((j + 2) * 5 + (i + 2)) as usize;
            sample[k] = a - b;
            absolute[k] = (a - b).abs();
            aa += a * a;
            bb += b * b;
            ab += a * b;
            a0 += a;
            b0 += b;
        }
    }
    aa -= a0 * a0 / 25.;
    bb -= b0 * b0 / 25.;
    ab -= a0 * b0 / 25.;
    if aa < 25. * 4. || bb < 25. * 4. {
        return None;
    }
    let centered = sample[12];
    sample.sort_unstable_by(f64::total_cmp);
    absolute.sort_unstable_by(f64::total_cmp);
    Some(ab > 0.905 * (aa * bb).sqrt() && (centered - sample[12]).abs() < 5.5 && absolute[12] < 5.)
}
fn subpeak(l: f32, c: f32, r: f32) -> f64 {
    let h = 2. * c - l - r;
    if h > 0.00005 {
        (0.5 * ((r - l) / h) as f64).clamp(-0.9, 0.9)
    } else {
        0.
    }
}
fn score(v: &[f32; MAX_VIEWS]) -> f32 {
    // Zwei unabhängige Sichten müssen das Motiv stützen. Weitere
    // Übereinstimmungen erhöhen den Rang, ohne Verdeckungen zu erzwingen.
    let mut a = -1.;
    let mut b = -1.;
    let mut c = -1.;
    let mut sum = 0.;
    for &s in v {
        if s > b {
            c = b;
            b = s;
            if b > a {
                std::mem::swap(&mut a, &mut b)
            }
        } else if s > c {
            c = s
        }
        sum += (s - 0.60).max(0.);
    }
    (a + b) * 0.45 + 0.10 * c.max(0.) + sum * 0.06
}
impl<'a> Sweep<'a> {
    pub(super) fn new([near, far]: P, lens: Lens, image: &'a Gray, pairs: &'a [Pair<'a>]) -> Self {
        Self {
            min: 1. / far,
            max: 1. / near,
            lens,
            image,
            pairs,
        }
    }
    fn ray(&self, p: P) -> std::result::Result<V, Gap> {
        let [a, b] = self.lens.ray(p).ok_or(Gap::Border)?;
        Ok(V::new(a, b, 1.))
    }
    pub(super) fn pixel(&self, p: P) -> std::result::Result<Hit, Gap> {
        let patch = Patch::take(self.image, p)?;
        let ray = self.ray(p)?;
        let dx = self.ray([p[0] + 1., p[1]])?;
        let dy = self.ray([p[0], p[1] + 1.])?;
        let mut directions = [Prediction::default(); MAX_VIEWS];
        let width = self.max - self.min;
        let mut speed = 0_f64;
        for (q, pair) in self.pairs.iter().enumerate() {
            let v = pair.r * ray;
            if let (Some(a), Some(b)) = (
                pair.projection(self.lens, v, self.min),
                pair.projection(self.lens, v, self.max),
            ) {
                let rate = distance(a, b) / width;
                if !rate.is_finite() || rate * self.max < 3. {
                    continue;
                }
                speed = speed.max(rate);
                directions[q] = Prediction {
                    v,
                    x: pair.r * dx,
                    y: pair.r * dy,
                    speed: rate,
                };
            }
        }
        if speed * self.max < 7. {
            return Err(Gap::Parallax);
        }
        let n = ((width * speed * 1.25).ceil() as usize).clamp(16, MAX_STEPS);
        let stride = width / n as f64;
        let mut votes = [-1_f32; MAX_STEPS + 1];
        let mut peak = 0;
        for i in 0..=n {
            let u = self.min + stride * i as f64;
            let mut list = [-1.; MAX_VIEWS];
            for (idx, pair) in self.pairs.iter().enumerate() {
                let d = &directions[idx];
                if d.speed * u < 3. {
                    continue;
                }
                if let Some(x) = pair.projection(self.lens, d.v, u) {
                    list[idx] = patch.quick(pair.other, x)
                }
            }
            votes[i] = score(&list);
            if votes[i] > votes[peak] {
                peak = i
            }
        }
        if peak == 0 || peak == n || votes[peak] < 0.51 {
            return Err(Gap::Match);
        }
        let mut alternative = -1_f32;
        let distinct = (3.5 / (speed * stride)).ceil() as usize;
        for (k, &v) in votes[..=n].iter().enumerate() {
            if peak.abs_diff(k) > distinct.max(2) {
                alternative = alternative.max(v)
            }
        }
        let one = |idx: usize, u: f64| {
            let pair = &self.pairs[idx];
            let d = directions[idx];
            if !(self.min..=self.max).contains(&u) || d.speed * u < 3. {
                return -1.;
            }
            let map = |v: V| pair.projection(self.lens, v, u);
            match (map(d.v), map(d.x), map(d.y)) {
                (Some(center), Some(a), Some(b)) => {
                    patch.exact(pair.other, center, offset(a, center), offset(b, center))
                }
                _ => -1.,
            }
        };
        let fine = |u: f64| {
            let mut a = [-1.; MAX_VIEWS];
            for (idx, v) in a.iter_mut().enumerate().take(self.pairs.len()) {
                *v = one(idx, u);
            }
            score(&a)
        };
        let mut u = self.min + stride * peak as f64;
        let mut best = fine(u);
        let du = stride * 0.5;
        let base = u;
        for i in [-3, -2, -1, 1, 2, 3] {
            let at = base + du * i as f64;
            let v = fine(at);
            if v > best {
                u = at;
                best = v
            }
        }
        for step in [0.35 / speed, 0.11 / speed] {
            let x = fine(u - step);
            let y = fine(u + step);
            let d = if x > best && x > y {
                -1.
            } else if y > best {
                1.
            } else {
                subpeak(x, best, y)
            };
            let at = u + d * step;
            let v = fine(at);
            if v > best {
                u = at;
                best = v
            }
        }
        if best < 0.73 {
            return Err(Gap::Match);
        }
        if best - alternative < 0.046 {
            return Err(Gap::Ambiguous);
        }
        let mut mask = 0u64;
        let mut border = 0;
        let mut total = 0.;
        let mut n_ok = 0;
        let mut max_shift = 0f64;
        let mut span = 0f64;
        for (idx, pair) in self.pairs.iter().enumerate() {
            let rate = directions[idx].speed;
            if rate * u < 4. {
                continue;
            }
            let c = one(idx, u);
            if c < 0.85 {
                continue;
            }
            let h = 0.70 / rate;
            let l = one(idx, u - h);
            let r = one(idx, u + h);
            if l >= c || r >= c || 2. * c - l - r < 0.014 {
                continue;
            }
            if l < -0.8 || r < -0.8 {
                continue;
            }
            let error = subpeak(l, c, r).abs() * 0.70;
            let low = one(idx, u - 2.5 / rate).max(one(idx, u + 2.5 / rate));
            if low >= c - 0.024 {
                continue;
            }
            match core(
                self.image,
                pair.other,
                p,
                &directions[idx],
                pair,
                self.lens,
                u,
            ) {
                Some(true) => {}
                _ => {
                    border += 1;
                    continue;
                }
            }
            max_shift = max_shift.max(error);
            span = span.max(rate * u);
            mask |= 1u64 << pair.id;
            total += c;
            n_ok += 1;
        }
        if n_ok < 2 {
            return Err(if border + n_ok >= 2 {
                Gap::Edge
            } else {
                Gap::Views
            });
        }
        if span < 9. {
            return Err(Gap::Parallax);
        }
        Ok(Hit {
            z: 1. / u,
            views: mask,
            ncc: total / n_ok as f32,
            offset_px: max_shift as f32,
            span_px: span as f32,
        })
    }
}
