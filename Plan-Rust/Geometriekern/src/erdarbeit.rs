//! Auf- und Abtrag zwischen zwei stückweise linearen Geländen.
//! Die Zellen entstehen aus der gemeinsamen Unterteilung beider Dreiecksnetze.
//! Bezug ist jeweils die horizontale Projektionsfläche in Quadratmetern.
use super::{integral::Sum, Bounds, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[cfg(test)]
mod tests;
const XY: f64 = 1e-10;
const Z: f64 = 1e-8;
const VOLUME_BUDGET: usize = 4_000_000;
pub type Station = [f64; 3];
pub type Triangle = [Station; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Empty,
    Value,
    Sliver(usize),
    Overlap(usize, usize),
    Conflict(usize, usize),
    Coverage,
    Level,
    Budget,
}
type R<T> = std::result::Result<T, Fault>;

#[derive(Debug, Clone, Copy)]
struct Face {
    p: [Point; 3],
    z: [f64; 3],
    gradient: Point,
    bounds: Bounds,
    index: usize,
    area: f64,
}
impl Face {
    fn new(index: usize, t: Triangle) -> R<Self> {
        let mut p = t.map(|q| Point::new(q[0], q[1]));
        let mut z = t.map(|q| q[2]);
        if p.iter().any(|q| !q.valid()) || z.iter().any(|m| !m.is_finite() || m.abs() > 100_000.) {
            return Err(Fault::Value);
        }
        let cross = (p[1] - p[0]).cross(p[2] - p[0]);
        if cross < 0. {
            p.swap(1, 2);
            z.swap(1, 2)
        }
        let mut bounds = Bounds::new(p[0]);
        bounds.add(p[1]);
        bounds.add(p[2]);
        let x = p[1] - p[0];
        let y = p[2] - p[0];
        let denom = x.cross(y);
        if denom <= 1e-11 || denom <= bounds.size().length() * 1e-8 {
            return Err(Fault::Sliver(index));
        }
        let gradient = (x.normal() * (z[2] - z[0]) - y.normal() * (z[1] - z[0])) / denom;
        Ok(Self {
            p,
            z,
            gradient,
            bounds,
            index,
            area: denom * 0.5,
        })
    }
    fn height(self, q: Point) -> f64 {
        if let Some(i) = self.p.iter().position(|&p| p == q) {
            self.z[i]
        } else {
            self.z[0] + self.gradient.dot(q - self.p[0])
        }
    }
    fn edges(self) -> impl Iterator<Item = (Point, Point)> {
        (0..3).map(move |k| (self.p[k], self.p[(k + 1) % 3]))
    }
    fn inside(self, q: Point) -> bool {
        self.bounds.pad(XY).contains(q)
            && self
                .edges()
                .all(|(a, b)| (b - a).cross(q - a) >= -XY * b.dist(a))
    }
}
#[derive(Clone, Debug)]
pub struct Surface {
    faces: Vec<Face>,
    pub area: f64,
    pub bounds: Bounds,
    pub low: f64,
    pub high: f64,
}
/// Findet Dreiecke, deren Rahmen sich berühren, in ihrer Reihenfolge.
struct Raster {
    lo: Point,
    zelle: Point,
    n: usize,
    zellen: Vec<Vec<usize>>,
}
impl Raster {
    fn neu(faces: &[Face]) -> Self {
        let mut b = faces[0].bounds;
        for f in faces {
            b.add(f.bounds.lo);
            b.add(f.bounds.hi);
        }
        let n = ((faces.len() as f64 / 2.).sqrt() as usize).clamp(1, 64);
        let mut out = Self {
            lo: b.lo,
            zelle: Point::new(b.size().x / n as f64, b.size().y / n as f64),
            n,
            zellen: vec![vec![]; n * n],
        };
        for (i, f) in faces.iter().enumerate() {
            for z in out.bereich(f.bounds) {
                out.zellen[z].push(i);
            }
        }
        out
    }
    fn bereich(&self, b: Bounds) -> impl Iterator<Item = usize> {
        let (n, lo, zelle) = (self.n, self.lo, self.zelle);
        let k = move |x: f64, lo: f64, w: f64| ((x - lo) / w).clamp(0., n as f64 - 1.) as usize;
        let spalten = k(b.lo.x, lo.x, zelle.x)..=k(b.hi.x, lo.x, zelle.x);
        (k(b.lo.y, lo.y, zelle.y)..=k(b.hi.y, lo.y, zelle.y))
            .flat_map(move |j| spalten.clone().map(move |i| j * n + i))
    }
    fn suche(&self, b: Bounds, out: &mut Vec<usize>) {
        out.clear();
        for z in self.bereich(b) {
            out.extend(&self.zellen[z]);
        }
        out.sort_unstable();
        out.dedup();
    }
}
fn nearer<T: Copy>(
    v: &[T],
    mut inside: impl FnMut(T) -> f64,
    mid: impl Fn(T, T, f64) -> T,
) -> Vec<T> {
    let Some(&first) = v.last() else {
        return vec![];
    };
    let mut out = Vec::with_capacity(v.len() + 2);
    let mut a = first;
    let mut sa = inside(a);
    for &b in v {
        let sb = inside(b);
        if (sa < 0. && sb > 0.) || (sa > 0. && sb < 0.) {
            out.push(mid(a, b, sa / (sa - sb)))
        }
        if sb >= 0. {
            out.push(b)
        }
        a = b;
        sa = sb;
    }
    out
}
fn overlap(a: Face, b: Face) -> Vec<Point> {
    if !a.bounds.overlaps(b.bounds) {
        return vec![];
    }
    let mut region = a.p.to_vec();
    for (p, q) in b.edges() {
        let dir = q - p;
        let err = XY * dir.length();
        region = nearer(
            &region,
            |t| {
                let v = dir.cross(t - p);
                if v.abs() <= err {
                    0.
                } else {
                    v
                }
            },
            Point::lerp,
        );
        if region.len() < 3 {
            return vec![];
        }
    }
    region
}
fn area(poly: &[Point]) -> f64 {
    if poly.len() < 3 {
        return 0.;
    }
    let o = poly[0];
    poly[1..]
        .windows(2)
        .map(|p| (p[0] - o).cross(p[1] - o))
        .sum::<f64>()
        .abs()
        * 0.5
}
fn consume(n: &mut usize) -> R<()> {
    if *n == 0 {
        return Err(Fault::Budget);
    }
    *n -= 1;
    Ok(())
}
impl Surface {
    pub fn from_triangles(input: &[Triangle]) -> R<Self> {
        if input.is_empty() {
            return Err(Fault::Empty);
        }
        if input.len() > 32_768 {
            return Err(Fault::Budget);
        }
        let mut faces = input
            .iter()
            .enumerate()
            .map(|(i, &t)| Face::new(i, t))
            .collect::<R<Vec<_>>>()?;
        faces.sort_by(|a, b| {
            a.bounds
                .lo
                .x
                .total_cmp(&b.bounds.lo.x)
                .then(a.index.cmp(&b.index))
        });
        let mut remaining = VOLUME_BUDGET;
        let mut bounds = faces[0].bounds;
        let mut total = Sum::default();
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        let raster = Raster::neu(&faces);
        let mut nahe = Vec::new();
        for (i, &a) in faces.iter().enumerate() {
            total.put(a.area);
            bounds.add(a.bounds.lo);
            bounds.add(a.bounds.hi);
            for z in a.z {
                low = low.min(z);
                high = high.max(z)
            }
            raster.suche(a.bounds.pad(2. * XY), &mut nahe);
            for b in nahe.iter().filter(|&&j| j > i).map(|&j| faces[j]) {
                if !b.bounds.pad(XY).overlaps(a.bounds) {
                    continue;
                }
                consume(&mut remaining)?;
                let q = overlap(a, b);
                if area(&q) > 1e-10_f64.max(a.area.min(b.area) * 1e-10) {
                    return Err(Fault::Overlap(a.index, b.index));
                }
                for p in a.p.into_iter().chain(b.p) {
                    if a.inside(p) && b.inside(p) && (a.height(p) - b.height(p)).abs() > 1e-7 {
                        return Err(Fault::Conflict(a.index, b.index));
                    }
                }
            }
        }
        Ok(Self {
            faces,
            area: total.value(),
            bounds,
            low,
            high,
        })
    }
    pub fn height(&self, p: Point) -> Option<f64> {
        self.faces.iter().find(|f| f.inside(p)).map(|f| f.height(p))
    }
    pub fn triangles(&self) -> impl Iterator<Item = Triangle> + '_ {
        self.faces
            .iter()
            .map(|a| std::array::from_fn(|i| [a.p[i].x, a.p[i].y, a.z[i]]))
    }
    pub fn grade(&self, point: Point, z: f64, sx: f64, sy: f64) -> R<Surface> {
        let slope = Point::new(sx, sy);
        if !slope.valid() || !point.valid() || !z.is_finite() {
            return Err(Fault::Value);
        }
        let rows: Vec<_> = self
            .triangles()
            .map(|a| a.map(|[x, y, _]| [x, y, z + slope.dot(Point::new(x, y) - point)]))
            .collect();
        Self::from_triangles(&rows)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stake {
    pub at: Point,
    pub before: f64,
    pub after: f64,
}
impl Stake {
    pub fn rise(self) -> f64 {
        self.after - self.before
    }
    fn blend(self, b: Self, t: f64) -> Self {
        let level = self.before + (b.before - self.before) * t;
        Self {
            at: self.at.lerp(b.at, t),
            before: level,
            after: level,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Cut,
    Fill,
    Same,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Piece {
    pub origin: usize,
    pub target: usize,
    pub kind: Kind,
    pub rim: Vec<Stake>,
    pub area: f64,
    pub volume: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Totals {
    pub common: f64,
    pub outside_before: f64,
    pub outside_after: f64,
    pub cut_area: f64,
    pub fill_area: f64,
    pub same_area: f64,
    pub cut: f64,
    pub fill: f64,
    pub surplus: f64,
    pub min_rise: f64,
    pub max_rise: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Earthwork {
    pub pieces: Vec<Piece>,
    pub totals: Totals,
}
fn clean(mut rim: Vec<Stake>) -> Vec<Stake> {
    rim.dedup_by(|a, b| a.at.dist(b.at) < XY);
    if rim.len() >= 2 && rim[0].at.dist(rim.last().unwrap().at) < XY {
        rim.pop();
    }
    rim
}
fn integral(v: &[Stake]) -> (f64, f64) {
    if v.len() < 3 {
        return (0., 0.);
    }
    let a = v[0];
    let mut area = Sum::default();
    let mut volume = Sum::default();
    for k in v[1..].windows(2) {
        let s = (k[0].at - a.at).cross(k[1].at - a.at) * 0.5;
        area.put(s);
        volume.put(s * (a.rise() + k[0].rise() + k[1].rise()) / 3.);
    }
    (area.value().abs(), volume.value().abs())
}
impl Earthwork {
    pub fn compare(stock: &Surface, planned: &Surface) -> R<Self> {
        let mut pieces = vec![];
        let (mut common, mut cut, mut fill, mut a_cut, mut a_fill, mut a_same) = (
            Sum::default(),
            Sum::default(),
            Sum::default(),
            Sum::default(),
            Sum::default(),
            Sum::default(),
        );
        let (mut min_rise, mut max_rise) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut remaining = VOLUME_BUDGET;
        let raster = Raster::neu(&planned.faces);
        let mut nahe = Vec::new();
        for &a in &stock.faces {
            raster.suche(a.bounds, &mut nahe);
            for b in nahe.iter().map(|&j| planned.faces[j]) {
                // Ohne gemeinsamen Bereich gibt es nichts zu rechnen.
                if !a.bounds.overlaps(b.bounds) {
                    continue;
                }
                consume(&mut remaining)?;
                let q = overlap(a, b);
                if q.len() < 3 || area(&q) < 1e-12 {
                    continue;
                }
                let rim = clean(
                    q.into_iter()
                        .map(|p| {
                            let before = a.height(p);
                            let z = b.height(p);
                            let after = if (z - before).abs() < Z { before } else { z };
                            Stake {
                                at: p,
                                before,
                                after,
                            }
                        })
                        .collect(),
                );
                let (s, _) = integral(&rim);
                if s <= 1e-12 {
                    continue;
                }
                common.put(s);
                let mut pos = false;
                let mut neg = false;
                for u in &rim {
                    let delta = u.rise();
                    pos |= delta > 0.;
                    neg |= delta < 0.;
                    min_rise = min_rise.min(delta);
                    max_rise = max_rise.max(delta)
                }
                let mut emit = |kind: Kind, part: Vec<Stake>| {
                    let part = clean(part);
                    let (area, volume) = integral(&part);
                    if area <= 1e-12 {
                        return;
                    }
                    match kind {
                        Kind::Cut => {
                            cut.put(volume);
                            a_cut.put(area)
                        }
                        Kind::Fill => {
                            fill.put(volume);
                            a_fill.put(area)
                        }
                        Kind::Same => a_same.put(area),
                    }
                    pieces.push(Piece {
                        origin: a.index,
                        target: b.index,
                        kind,
                        rim: part,
                        area,
                        volume,
                    })
                };
                match (neg, pos) {
                    (true, true) => {
                        emit(Kind::Cut, nearer(&rim, |q| -q.rise(), Stake::blend));
                        emit(Kind::Fill, nearer(&rim, Stake::rise, Stake::blend));
                    }
                    (true, false) => emit(Kind::Cut, rim),
                    (false, true) => emit(Kind::Fill, rim),
                    _ => emit(Kind::Same, rim),
                }
                if pieces.len() > 262_144 {
                    return Err(Fault::Budget);
                }
            }
        }
        let common = common.value();
        let cut_area = a_cut.value();
        let fill_area = a_fill.value();
        let same_area = a_same.value();
        let limit = 1e-8 * common.max(1.);
        if common < 1e-10
            || common > stock.area.min(planned.area) + limit
            || (cut_area + fill_area + same_area - common).abs() > limit
        {
            return Err(Fault::Coverage);
        }
        let cut = cut.value();
        let fill = fill.value();
        let totals = Totals {
            common,
            outside_before: (stock.area - common).max(0.),
            outside_after: (planned.area - common).max(0.),
            cut_area,
            fill_area,
            same_area,
            cut,
            fill,
            surplus: cut - fill,
            min_rise,
            max_rise,
        };
        Ok(Self { pieces, totals })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Isoline {
    pub height: f64,
    pub a: Point,
    pub b: Point,
}
type Mark = (i64, i64);
fn mark(p: Point) -> Mark {
    ((1e7 * p.x).round() as i64, (1e7 * p.y).round() as i64)
}
impl Surface {
    pub fn contours(&self, step: f64, base: f64) -> R<Vec<Isoline>> {
        if !step.is_finite()
            || !base.is_finite()
            || base.abs() > 100_000.
            || !(0.001..=50_000.).contains(&step)
        {
            return Err(Fault::Level);
        }
        let mut seen = BTreeMap::new();
        let mut remaining = VOLUME_BUDGET;
        for f in &self.faces {
            let lo = f.z.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = f.z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if hi - lo < Z {
                continue;
            }
            let first = ((lo - base - Z) / step).ceil() as i64;
            let last = ((hi - base + Z) / step).floor() as i64;
            for k in first..=last {
                consume(&mut remaining)?;
                let h = base + step * k as f64;
                let mut pair = [Point::default(); 3];
                let mut n = 0;
                for i in 0..3 {
                    let j = (i + 1) % 3;
                    let a = f.z[i] - h;
                    let b = f.z[j] - h;
                    if a.abs() <= Z {
                        pair[n] = f.p[i];
                        n += 1
                    } else if b.abs() > Z && a.is_sign_negative() != b.is_sign_negative() {
                        pair[n] = f.p[i].lerp(f.p[j], a / (a - b));
                        n += 1
                    }
                }
                if n != 2 || pair[0].dist(pair[1]) < 1e-7 {
                    continue;
                }
                let mut a = pair[0];
                let mut b = pair[1];
                if mark(a) > mark(b) {
                    std::mem::swap(&mut a, &mut b)
                }
                seen.entry((k, mark(a), mark(b)))
                    .or_insert(Isoline { height: h, a, b });
                if seen.len() > 262_144 {
                    return Err(Fault::Budget);
                }
            }
        }
        Ok(seen.into_values().collect())
    }
}
