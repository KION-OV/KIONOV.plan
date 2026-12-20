//! Orientierte Ebenen, beobachtete Ausdehnung und Schnittkanten.
//! Alle Längen in Metern. Eine Oberfläche gibt weder die Dicke noch
//! die Tragrichtung eines Bauteils vor.
use crate::{
    wolke::{valid, Point, Xyz},
    Result,
};
use nalgebra::{Matrix3, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub mod beispiel;
mod eckpunkt;
mod stuetzung;
pub use eckpunkt::{junctions, Junction};
#[cfg(test)]
mod tests;
type V = Vector3<f64>;
const MAX_POINTS: usize = 131_072;
const MIN: usize = 24;
const BAD: &str =
    "Die Fläche ist nicht eindeutig. Mehr verteilte Messpunkte auf derselben Seite wählen.";
const SEED: &str = "Drei verschiedene Messpunkte abseits einer Geraden wählen.";
const LIMIT: &str = "Die Messpunkte oder der Suchabstand passen nicht zur Flächenprüfung.";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Support {
    /// Raster in der lokalen Ebene, Zeilen ab dem kleinsten lokalen V-Wert.
    pub columns: usize,
    pub rows: usize,
    /// Pro Zelle nur tatsächlich vorhandene Inlier. Leer bedeutet unbekannt.
    pub counts: Vec<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Face {
    pub origin: Xyz,
    pub normal: Xyz,
    pub u: Xyz,
    pub v: Xyz,
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub rms: f64,
    pub p95: f64,
    pub peak: f64,
    pub support: Support,
    pub rows: Vec<u64>,
    pub seeds: Option<[u64; 3]>,
    pub tolerance: f64,
}
impl Face {
    pub fn size(&self) -> [f64; 2] {
        [self.max[0] - self.min[0], self.max[1] - self.min[1]]
    }
    pub fn at(&self, [u, v]: [f64; 2]) -> Xyz {
        (V::from(self.origin) + V::from(self.u) * u + V::from(self.v) * v).into()
    }
    pub fn corners(&self) -> [Xyz; 4] {
        [
            self.min,
            [self.max[0], self.min[1]],
            self.max,
            [self.min[0], self.max[1]],
        ]
        .map(|p| self.at(p))
    }
    pub fn local(&self, p: Xyz) -> [f64; 3] {
        let d = V::from(p) - V::from(self.origin);
        [self.u, self.v, self.normal].map(|a| d.dot(&V::from(a)))
    }
    /// Winkel der Ebene gegen die Horizontale.
    pub fn slope(&self) -> f64 {
        self.normal[2].abs().min(1.).acos().to_degrees()
    }
    pub fn occupied(&self) -> f64 {
        self.support.counts.iter().filter(|n| **n > 0).count() as f64
            / self.support.counts.len().max(1) as f64
    }
    pub fn cell(&self, uv: [f64; 2]) -> Option<usize> {
        if (0..2).any(|i| !uv[i].is_finite() || uv[i] < self.min[i] || uv[i] > self.max[i]) {
            return None;
        }
        let a = self.size();
        let k = |i: usize, n: usize| {
            ((((uv[i] - self.min[i]) / a[i]) * n as f64).floor() as usize).min(n - 1)
        };
        Some(k(1, self.support.rows) * self.support.columns + k(0, self.support.columns))
    }
    pub fn validate(&self) -> Result<()> {
        let [x, y, z] = [self.u, self.v, self.normal].map(V::from);
        let sup = &self.support;
        if !valid(self.origin)
            || ![self.normal, self.u, self.v].into_iter().all(valid)
            || [x, y, z].iter().any(|a| (a.norm() - 1.).abs() > 1e-8)
            || (x.cross(&y) - z).norm() > 1e-8
            || self
                .min
                .iter()
                .chain(self.max.iter())
                .any(|x| !x.is_finite())
            || self.size().iter().any(|&v| !(0.02..=3.5e8).contains(&v))
            || !self.corners().into_iter().all(valid)
            || !tolerance_ok(self.tolerance)
            || [self.rms, self.p95, self.peak]
                .iter()
                .any(|a| !(0.0..=self.tolerance + 1e-7).contains(a))
            || self.peak + 1e-9 < self.rms.max(self.p95)
            || self.rows.len() < MIN
            || self.rows.len() > MAX_POINTS
            || self.rows[0] == 0
            || self.rows.windows(2).any(|r| r[0] >= r[1])
            || !(2..=96).contains(&sup.columns)
            || !(2..=96).contains(&sup.rows)
            || sup.counts.len() != sup.columns * sup.rows
            || sup.counts.iter().map(|n| u64::from(*n)).sum::<u64>() != self.rows.len() as u64
            || self.seeds.is_some_and(|s| {
                s[0] == s[1]
                    || s[0] == s[2]
                    || s[1] == s[2]
                    || s.iter().any(|p| self.rows.binary_search(p).is_err())
            })
        {
            return Err("Der Flächennachweis ist unvollständig oder widersprüchlich.".into());
        }
        Ok(())
    }
}
fn tolerance_ok(t: f64) -> bool {
    (0.0001..=0.25).contains(&t)
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub start: Xyz,
    pub end: Xyz,
    pub angle: f64,
    pub acute: f64,
}
impl Edge {
    pub fn length(&self) -> f64 {
        (V::from(self.start) - V::from(self.end)).norm()
    }
}
/// Rechnerische Schnittkante, begrenzt auf den gemeinsamen Messbereich.
/// Quer zur Messkante den Rasterabstand berücksichtigen. Keine unendlichen Schnittgeraden.
pub fn edge(a: &Face, b: &Face) -> Option<Edge> {
    a.validate().ok()?;
    b.validate().ok()?;
    let (n, m) = (V::from(a.normal), V::from(b.normal));
    let axis = n.cross(&m);
    if axis.norm() < 0.035 {
        return None;
    }
    let line = axis.normalize();
    let ca = V::from(a.origin);
    let cb = V::from(b.origin);
    let at = ca + axis.cross(&n) * ((cb - ca).dot(&m) / axis.norm_squared());
    let mut lo = f64::NEG_INFINITY;
    let mut hi = f64::INFINITY;
    for face in [a, b] {
        let d = at - V::from(face.origin);
        for (i, u) in [face.u, face.v].map(V::from).into_iter().enumerate() {
            let c = d.dot(&u);
            let k = line.dot(&u);
            // Am Stoß kann eine der beiden Punktreihen zur Nachbarfläche zählen.
            let span = face.size()[i];
            let cells = [face.support.columns, face.support.rows][i];
            let slack = (span / cells as f64 * 0.65).min(0.09).max(face.tolerance);
            // In Richtung der Kante soll der sichtbare Anfang maßgeblich bleiben.
            // Eine kleine Querneigung hätte ohne diesen Puffer eine große Hebelwirkung.
            let slack = slack * (1. - k.abs()).clamp(0., 1.);
            if k.abs() < 1e-8 {
                if c < face.min[i] - slack || c > face.max[i] + slack {
                    return None;
                }
            } else {
                let [left, right] = [face.min[i] - slack, face.max[i] + slack].map(|x| (x - c) / k);
                if left.min(right) > hi + slack || left.max(right) < lo - slack {
                    return None;
                }
                lo = lo.max(left.min(right));
                hi = hi.min(left.max(right));
            }
        }
    }
    if !lo.is_finite() || !hi.is_finite() || hi - lo < 0.02 {
        return None;
    }
    let inward = |p: V| {
        let v = p - at;
        (v - line * v.dot(&line)).try_normalize(1e-6)
    };
    let angle = inward(ca)?
        .dot(&inward(cb)?)
        .clamp(-1., 1.)
        .acos()
        .to_degrees();
    Some(Edge {
        start: (at + line * lo).into(),
        end: (at + line * hi).into(),
        angle,
        acute: n.dot(&m).abs().min(1.).acos().to_degrees(),
    })
}

#[derive(Clone, Copy)]
struct Plane {
    base: V,
    n: V,
}
impl Plane {
    fn through(a: V, b: V, c: V) -> Option<Self> {
        let x = b - a;
        let y = c - a;
        let area = x.cross(&y);
        if x.norm() < 0.005 || y.norm() < 0.005 || area.norm() < 0.02 * x.norm() * y.norm() {
            return None;
        }
        Some(Self {
            base: a,
            n: area.try_normalize(1e-7)?,
        })
    }
    fn error(self, p: &Point) -> f64 {
        let [x, y, z] = p.xyz;
        ((x - self.base[0]) * self.n[0]
            + (y - self.base[1]) * self.n[1]
            + (z - self.base[2]) * self.n[2])
            .abs()
    }
    fn fit(samples: &[Point], ids: &[usize]) -> Option<Self> {
        if ids.len() < MIN {
            return None;
        }
        let zero = V::from(samples[ids[0]].xyz);
        let mut sum = V::zeros();
        for &i in ids {
            sum += V::from(samples[i].xyz) - zero
        }
        let mean = zero + sum / ids.len() as f64;
        let mut cov = Matrix3::<f64>::zeros();
        for &i in ids {
            let d = V::from(samples[i].xyz) - mean;
            cov += d * d.transpose()
        }
        let sv = (cov / ids.len() as f64).symmetric_eigen();
        let mut order = [0, 1, 2];
        order.sort_by(|&i, &j| sv.eigenvalues[i].total_cmp(&sv.eigenvalues[j]));
        let [m, s, _] = order;
        if sv.eigenvalues[s] < 0.000025 || sv.eigenvalues[s] < sv.eigenvalues[m].abs() * 4.0 {
            return None;
        }
        let mut n = sv.eigenvectors.column(m).into_owned().try_normalize(1e-7)?;
        let sign = (0..3).max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))?;
        if n[sign] < 0. {
            n = -n
        }
        Some(Self { base: mean, n })
    }
}

fn clean(points: &[Point], tolerance: f64) -> Result<Vec<Point>> {
    if !tolerance_ok(tolerance) || points.len() > MAX_POINTS {
        return Err(LIMIT.into());
    }
    let mut unique = BTreeMap::new();
    let mut xyz = BTreeSet::new();
    for &p in points {
        if p.row == 0 || !valid(p.xyz) {
            return Err(LIMIT.into());
        }
        if let Some(first) = unique.get(&p.row) {
            if *first != p {
                return Err("Widersprüchliche Punktkennung.".into());
            }
            continue;
        }
        let key = p.xyz.map(|x| if x == 0. { 0 } else { x.to_bits() });
        if xyz.insert(key) {
            unique.insert(p.row, p);
        }
    }
    if unique.len() < MIN {
        return Err(BAD.into());
    }
    Ok(unique.into_values().collect())
}
fn from_seed(points: &[Point], seed: [u64; 3]) -> Result<Plane> {
    let [a, b, c] = seed.map(|q| {
        points
            .binary_search_by_key(&q, |p| p.row)
            .ok()
            .map(|j| V::from(points[j].xyz))
    });
    Plane::through(a.ok_or(SEED)?, b.ok_or(SEED)?, c.ok_or(SEED)?).ok_or_else(|| SEED.into())
}
pub fn from_three(points: &[Point], seed: [u64; 3], tolerance: f64) -> Result<Face> {
    let samples = clean(points, tolerance)?;
    let plane = from_seed(&samples, seed)?;
    refine(&samples, plane, tolerance, Some(seed)).ok_or_else(|| BAD.into())
}
fn refine(points: &[Point], mut plane: Plane, t: f64, seed: Option<[u64; 3]>) -> Option<Face> {
    let mut ids = Vec::new();
    for j in 0..6 {
        let range = if j == 0 { 1.15 * t } else { t };
        let set = points
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (plane.error(p) <= range).then_some(i))
            .collect::<Vec<_>>();
        if set.len() < MIN {
            return None;
        }
        let active = if j == 0 || j >= 3 {
            stuetzung::connected(points, &set, plane, t, seed)?
        } else {
            set
        };
        if active == ids && j >= 3 {
            break;
        }
        plane = Plane::fit(points, &active)?;
        ids = active;
    }
    ids.retain(|&i| plane.error(&points[i]) <= t);
    if ids.len() < MIN {
        return None;
    }
    stuetzung::describe(points, ids, plane, t, seed)
}
fn next(r: &mut u64) -> u64 {
    *r ^= *r << 13;
    *r ^= *r >> 7;
    *r ^= *r << 17;
    *r
}
fn candidates(
    points: &[Point],
    t: f64,
    check: &mut impl FnMut() -> Result<()>,
) -> Result<Vec<Plane>> {
    let mut r = 0x94d049bb133111ebu64;
    let n = points.len();
    let mut sample = (0..n).collect::<Vec<_>>();
    for j in 0..n.min(3000) {
        let i = j + next(&mut r) as usize % (n - j);
        sample.swap(i, j)
    }
    sample.truncate(3000);
    let mut choices = Vec::<(usize, f64, Plane)>::new();
    let mut trials = 1050;
    for j in 0..trials {
        if j >= trials {
            break;
        }
        if j % 32 == 0 {
            check()?
        }
        let mut one = || V::from(points[next(&mut r) as usize % n].xyz);
        let Some(p) = Plane::through(one(), one(), one()) else {
            continue;
        };
        let mut count = 0;
        let mut err = 0.;
        for &i in &sample {
            let d = p.error(&points[i]);
            if d <= t {
                count += 1;
                err += d
            }
        }
        if count < 12 {
            continue;
        }
        if choices.len() >= 8 && choices.last().is_some_and(|v| count < v.0) {
            continue;
        }
        if let Some(index) = choices.iter().position(|x| {
            x.2.n.dot(&p.n).abs() > 0.9997 && (p.base - x.2.base).dot(&p.n).abs() < 2. * t
        }) {
            let prev = choices[index];
            if count < prev.0 || (count == prev.0 && err >= prev.1) {
                continue;
            }
            choices.remove(index);
        }
        choices.push((count, err, p));
        choices.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        choices.truncate(8);
        let ratio = choices[0].0 as f64 / sample.len() as f64;
        if ratio > 0.22 {
            trials = trials.min(
                ((0.0001_f64.ln() / (1. - ratio.powi(3)).ln()).ceil() as usize).clamp(170, 1050),
            );
        }
    }
    Ok(choices.into_iter().map(|q| q.2).collect())
}
pub fn detect(
    points: &[Point],
    tolerance: f64,
    max: usize,
    mut check: impl FnMut() -> Result<()>,
) -> Result<Vec<Face>> {
    if !(1..=24).contains(&max) {
        return Err(LIMIT.into());
    }
    check()?;
    let mut remaining = clean(points, tolerance)?;
    let mut out = vec![];
    while remaining.len() >= MIN && out.len() < max {
        check()?;
        let mut best = None::<Face>;
        for p in candidates(&remaining, tolerance, &mut check)? {
            if let Some(f) = refine(&remaining, p, tolerance, None) {
                if f.rows.len() >= MIN.max(remaining.len() / 20)
                    && f.occupied() > 0.10
                    && f.rms <= 0.60 * tolerance
                {
                    let n = f.rows.len();
                    if best.as_ref().is_none_or(|b| n > b.rows.len()) {
                        best = Some(f)
                    }
                    if n >= remaining.len() / 6 {
                        break;
                    }
                }
            }
        }
        let Some(face) = best else { break };
        remaining.retain(|p| face.rows.binary_search(&p.row).is_err());
        out.push(face)
    }
    if out.is_empty() {
        return Err(BAD.into());
    }
    Ok(out)
}
