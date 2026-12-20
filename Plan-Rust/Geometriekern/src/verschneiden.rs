//! Boolesche Operationen an geradkantigen, auch schräg extrudierten Profilen.
//!
//! Die Schnittlinien entstehen aus Ebenen in einem lokalen Bezugssystem.
//! Trianguliert wird erst zum Schließen der Randflächen. Der Darstellungs-
//! maßstab und die für Kurven gewählte Sehnentoleranz spielen keine Rolle.
use crate::{
    koerper::{self, Form, Motion, Position},
    Edge, GeometryKernel, Point, Profile, GAP,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Add, Mul, Neg, Sub};
mod prisma;
mod rand;
mod schnitt;
pub use schnitt::{Outline, Section};
#[cfg(test)]
mod tests;
type R<T> = std::result::Result<T, Error>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Input(koerper::Error),
    Curved,
    Motion,
    Complexity,
    Coincidence,
    Open,
    Inverted,
    Section,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Difference,
    Union,
    Intersection,
}
impl Operation {
    fn contains(self, a: bool, b: bool) -> bool {
        match self {
            Self::Difference => a && !b,
            Self::Union => a || b,
            Self::Intersection => a && b,
        }
    }
}
/// Die Kennung bezieht sich auf den ursprünglichen Profilrand, auch wenn
/// das Ergebnis in mehrere räumlich getrennte Teilflächen zerfällt.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Surface {
    Bottom,
    Top,
    Edge { ring: usize, edge: usize },
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct Source {
    pub tool: bool,
    pub surface: Surface,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Facet {
    pub source: Source,
    pub nodes: [u32; 3],
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct EdgeKey {
    pub pair: [Source; 2],
    /// In kanonischer Richtung sortierte Teilstrecken desselben Flächenpaars.
    pub piece: u32,
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Segment {
    pub key: EdgeKey,
    pub start: Position,
    pub end: Position,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Boundary {
    pub points: Vec<Position>,
    pub faces: Vec<Facet>,
    pub edges: Vec<Segment>,
    pub volume: f64,
    pub area: f64,
    /// Anzahl zusammenhängender Randhüllen, einschließlich Hohlräume.
    pub shells: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct Operand<'a> {
    pub drawing: &'a Profile,
    pub form: Form,
}
impl Boundary {
    pub fn empty(&self) -> bool {
        self.faces.is_empty()
    }
    pub fn triangle(&self, f: &Facet) -> [Position; 3] {
        f.nodes.map(|i| self.points[i as usize])
    }
    pub fn closed(&self) -> bool {
        let mut directed = BTreeSet::new();
        for f in &self.faces {
            for i in 0..3 {
                let (a, b) = (f.nodes[i], f.nodes[(i + 1) % 3]);
                if a == b || a as usize >= self.points.len() || !directed.insert((a, b)) {
                    return false;
                }
            }
        }
        directed.iter().all(|&(i, j)| directed.contains(&(j, i)))
    }
    pub fn bounds(&self) -> Option<(Position, Position)> {
        let mut lo = *self.points.first()?;
        let mut hi = lo;
        for q in &self.points {
            for k in 0..3 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
        Some((lo, hi))
    }
}
const MAX_PLANES: usize = 256;
const MAX_FRAGMENTS: usize = 16_384;
const MAX_CORNERS: usize = 80_000;
const MAX_WORK: usize = 6_000_000;
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct V(f64, f64, f64);
impl V {
    fn xy(self) -> Point {
        Point::new(self.0, self.1)
    }
    fn from(q: Point, z: f64) -> Self {
        Self(q.x, q.y, z)
    }
    fn array(self) -> Position {
        [self.0, self.1, self.2]
    }
    fn dot(self, b: Self) -> f64 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    fn cross(self, b: Self) -> Self {
        Self(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }
    fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }
    fn unit(self) -> R<Self> {
        let len = self.norm();
        if len > 1e-22 && len.is_finite() {
            Ok(self * (1. / len))
        } else {
            Err(Error::Coincidence)
        }
    }
    fn axis(self) -> usize {
        let a = self.array();
        let k = if a[0].abs() >= a[1].abs() { 0 } else { 1 };
        if a[k].abs() >= a[2].abs() {
            k
        } else {
            2
        }
    }
}
impl Add for V {
    type Output = Self;
    fn add(self, q: Self) -> Self {
        Self(self.0 + q.0, self.1 + q.1, self.2 + q.2)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, q: Self) -> Self {
        Self(self.0 - q.0, self.1 - q.1, self.2 - q.2)
    }
}
impl Neg for V {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0, -self.1, -self.2)
    }
}
impl Mul<f64> for V {
    type Output = Self;
    fn mul(self, f: f64) -> Self {
        Self(self.0 * f, self.1 * f, self.2 * f)
    }
}
fn midpoint(v: &[V]) -> V {
    let anchor = v[0];
    anchor + v.iter().fold(V::default(), |s, &p| s + (p - anchor)) * (1. / v.len() as f64)
}
#[derive(Clone, Copy, Debug)]
struct Plane {
    source: Source,
    point: V,
    n: V,
}
impl Plane {
    fn side(self, v: V) -> f64 {
        (v - self.point).dot(self.n)
    }
}
struct Patch {
    plane: Plane,
    corners: Vec<V>,
}
struct Budget {
    left: usize,
}
impl Budget {
    fn spend(&mut self, n: usize) -> R<()> {
        self.left = self.left.checked_sub(n).ok_or(Error::Complexity)?;
        Ok(())
    }
}
impl GeometryKernel {
    /// Unbeschnittene Ausgangsform für den kontrollierten Vergleich mit
    /// demselben Kanten- und Ebenenschema wie beim Ergebnis.
    pub fn prism_boundary(a: Operand<'_>) -> R<Boundary> {
        if a.drawing.rings().map(|p| p.edges.len()).sum::<usize>() > MAX_PLANES - 2 {
            return Err(Error::Complexity);
        }
        if !matches!(a.form.motion, Motion::Extrude { .. }) {
            return Err(Error::Motion);
        }
        if a.drawing
            .rings()
            .flat_map(|p| p.edges.iter())
            .any(|q| !matches!(q, Edge::Line { .. }))
        {
            return Err(Error::Curved);
        }
        let origin = V::from(a.drawing.outside.start, a.form.base);
        let source = prisma::Prism::make(a, false, origin)?;
        let eps = 1e-10_f64.max(f64::EPSILON * 128. * origin.norm());
        let mut budget = Budget { left: MAX_WORK };
        let shape = rand::stitch(&source.patches, origin, eps, &mut budget)?;
        if (source.volume - shape.volume).abs() > 1e-9 * source.volume.max(1.) {
            return Err(Error::Inverted);
        }
        Ok(shape)
    }
    /// Verknüpft zwei gezeichnete Körper. Beide Basishöhen im selben
    /// Bezugssystem angeben. Ein leerer Schnitt ist ein reguläres Ergebnis.
    pub fn combine(a: Operand<'_>, b: Operand<'_>, op: Operation) -> R<Boundary> {
        let origin = V::from(a.drawing.outside.start, a.form.base);
        let mut scale = 1.;
        let mut max_coord = 1.;
        for operand in [a, b] {
            let d = operand.drawing;
            if d.rings().map(|p| p.edges.len()).sum::<usize>() > MAX_PLANES - 2 {
                return Err(Error::Complexity);
            }
            let Motion::Extrude { height, offset } = operand.form.motion else {
                return Err(Error::Motion);
            };
            for p in d.rings().flat_map(|path| &path.edges) {
                let Edge::Line { end } = *p else {
                    return Err(Error::Curved);
                };
                for v in [
                    V::from(end, operand.form.base),
                    V::from(end + offset, operand.form.base + height),
                ] {
                    scale = f64::max(scale, (v - origin).norm());
                    max_coord = f64::max(max_coord, v.norm())
                }
            }
        }
        // Im üblichen Gebäudemaßstab 0,1 Nanometer. Bei großen Koordinaten
        // nur so viel Reserve zulassen, wie die f64-Darstellung erfordert.
        let eps = 1e-10_f64.max(f64::EPSILON * (128. * scale + 16. * max_coord));
        let input = [
            prisma::Prism::make(a, false, origin)?,
            prisma::Prism::make(b, true, origin)?,
        ];
        let mut budget = Budget { left: MAX_WORK };
        let mut out = vec![];
        for j in 0..2 {
            input[j].emit(&input[1 - j], op, eps, &mut budget, &mut out)?;
        }
        let result = rand::stitch(&out, origin, eps, &mut budget)?;
        let (av, bv) = (input[0].volume, input[1].volume);
        let (lo, hi) = match op {
            Operation::Union => (av.max(bv), av + bv),
            Operation::Difference => ((av - bv).max(0.), av),
            Operation::Intersection => (0., av.min(bv)),
        };
        let limit = (32. * eps * (result.area + 1.)).max((av + bv) * 1e-10);
        if !result.volume.is_finite() || result.volume < lo - limit || result.volume > hi + limit {
            return Err(Error::Inverted);
        }
        Ok(result)
    }
}
