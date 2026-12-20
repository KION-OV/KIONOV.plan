//! Zweidimensionale Konstruktionsgeometrie und parametrische Profilkörper.
//! Alle Längen in Metern, Winkel in Radiant. Y zeigt nach oben.
//! Die Parameter beschreiben das Modell. Abtastungen dienen nur der Darstellung.
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
use std::ops::{Add, Div, Mul, Neg, Sub};
pub mod erdarbeit;
mod fang;
mod integral;
pub mod koerper;
pub mod konstruktion;
mod kurve;
mod profil;
mod schnitt;
#[cfg(test)]
mod tests;
pub mod umformen;
pub mod verschneiden;
pub use fang::{Hit, Trace};
pub use kurve::{Arc, Curve};
pub use profil::{GeometryKernel, Path, Profile, Properties, RingStats};

/// kleinster zulässiger Abstand zwischen getrennten Rändern (1 µm).
pub const GAP: f64 = 1e-6;
/// obere Grenze der lokalen Koordinaten, vor einer Georeferenzierung.
pub const LIMIT: f64 = 1e6;
pub const MAX_EDGES: usize = 4096;
pub const MAX_RINGS: usize = 128;
pub type Result<T> = std::result::Result<T, Issue>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    Coordinate,
    Empty,
    Open,
    TooShort,
    Arc,
    Cusp,
    Crossing,
    Touch,
    Unresolved,
    Degenerate,
    Outside,
    Nested,
    Budget,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    pub ring: usize,
    pub edge: usize,
}
impl Index {
    pub fn new(ring: usize, edge: usize) -> Self {
        Self { ring, edge }
    }
    fn problem(self, why: Problem) -> Issue {
        Issue {
            why,
            at: Some(self),
            other: None,
        }
    }
    fn pair(self, why: Problem, b: Index) -> Issue {
        Issue {
            why,
            at: Some(self),
            other: Some(b),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub why: Problem,
    pub at: Option<Index>,
    pub other: Option<Index>,
}
impl Issue {
    pub fn new(why: Problem) -> Self {
        Self {
            why,
            at: None,
            other: None,
        }
    }
    fn place(mut self, at: Index) -> Self {
        if self.at.is_none() {
            self.at = Some(at)
        }
        self
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn valid(self) -> bool {
        self.x.abs() <= LIMIT && self.y.abs() <= LIMIT
    }
    pub fn cross(self, b: Self) -> f64 {
        self.x * b.y - self.y * b.x
    }
    pub fn dot(self, b: Self) -> f64 {
        self.x * b.x + self.y * b.y
    }
    pub fn len2(self) -> f64 {
        self.dot(self)
    }
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn dist(self, b: Self) -> f64 {
        (self - b).length()
    }
    pub fn lerp(self, b: Self, t: f64) -> Self {
        self + (b - self) * t
    }
    pub fn unit(self) -> Option<Self> {
        let d = self.length();
        (d > 1e-14 && d.is_finite()).then(|| self / d)
    }
    pub fn normal(self) -> Self {
        Self::new(-self.y, self.x)
    }
    pub fn polar(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Self::new(c, s)
    }
    pub fn angle(self) -> f64 {
        self.y.atan2(self.x)
    }
    pub fn rotate(self, a: f64) -> Self {
        let (s, c) = a.sin_cos();
        self * c + self.normal() * s
    }
}
impl Add for Point {
    type Output = Point;
    fn add(self, q: Self) -> Point {
        Point::new(self.x + q.x, self.y + q.y)
    }
}
impl Sub for Point {
    type Output = Point;
    fn sub(self, q: Self) -> Point {
        Point::new(self.x - q.x, self.y - q.y)
    }
}
impl Div<f64> for Point {
    type Output = Point;
    fn div(self, t: f64) -> Point {
        Point::new(self.x / t, self.y / t)
    }
}
impl Mul<f64> for Point {
    type Output = Point;
    fn mul(self, t: f64) -> Point {
        Point::new(self.x * t, self.y * t)
    }
}
impl Neg for Point {
    type Output = Point;
    fn neg(self) -> Point {
        Point::new(-self.x, -self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub lo: Point,
    pub hi: Point,
}
impl Bounds {
    pub fn new(p: Point) -> Self {
        Self { lo: p, hi: p }
    }
    pub fn add(&mut self, p: Point) {
        self.lo.x = self.lo.x.min(p.x);
        self.lo.y = self.lo.y.min(p.y);
        self.hi.x = self.hi.x.max(p.x);
        self.hi.y = self.hi.y.max(p.y);
    }
    pub fn size(self) -> Point {
        self.hi - self.lo
    }
    pub fn middle(self) -> Point {
        self.lo.lerp(self.hi, 0.5)
    }
    pub fn pad(self, t: f64) -> Self {
        let d = Point::new(t, t);
        Self {
            lo: self.lo - d,
            hi: self.hi + d,
        }
    }
    pub fn overlaps(self, b: Self) -> bool {
        self.lo.x <= b.hi.x && self.lo.y <= b.hi.y && self.hi.x >= b.lo.x && self.hi.y >= b.lo.y
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.lo.x && p.x <= self.hi.x && p.y >= self.lo.y && p.y <= self.hi.y
    }
}

/// Ein gemeinsamer Knoten ist genau einmal gespeichert.
/// Eine geschlossene Kontur verweist am Schluss auf denselben Zahlenwert wie am Anfang.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edge {
    Line {
        end: Point,
    },
    Arc {
        through: Point,
        end: Point,
    },
    Cubic {
        first: Point,
        last: Point,
        end: Point,
    },
}
impl Edge {
    pub fn end(self) -> Point {
        match self {
            Self::Line { end } | Self::Arc { end, .. } | Self::Cubic { end, .. } => end,
        }
    }
    pub fn end_mut(&mut self) -> &mut Point {
        match self {
            Self::Line { end } | Self::Arc { end, .. } | Self::Cubic { end, .. } => end,
        }
    }
    pub fn reverse(self, start: Point) -> Self {
        match self {
            Self::Line { .. } => Self::Line { end: start },
            Self::Arc { through, .. } => Self::Arc {
                through,
                end: start,
            },
            Self::Cubic { first, last, .. } => Self::Cubic {
                first: last,
                last: first,
                end: start,
            },
        }
    }
    pub fn transform(self, f: impl Fn(Point) -> Point) -> Self {
        match self {
            Self::Line { end } => Self::Line { end: f(end) },
            Self::Arc { through, end } => Self::Arc {
                through: f(through),
                end: f(end),
            },
            Self::Cubic { first, last, end } => Self::Cubic {
                first: f(first),
                last: f(last),
                end: f(end),
            },
        }
    }
    pub fn line(end: Point) -> Self {
        Self::Line { end }
    }
    pub fn arc(through: Point, end: Point) -> Self {
        Self::Arc { through, end }
    }
    pub fn cubic(first: Point, last: Point, end: Point) -> Self {
        Self::Cubic { first, last, end }
    }
}
