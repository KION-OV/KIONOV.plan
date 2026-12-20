//! Exakte Bearbeitung von Konturen und frei gewählten Punktgruppen.
//! Ein Kreis bleibt ein Kreis. Bei einer Teilstreckung werden die drei
//! definierenden Punkte eines Bogens behandelt, keine Bildschirmsegmente.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Rotate { center: Point, angle: f64 },
    Reflect { through: Point, bearing: f64 },
    Stretch { a: Point, b: Point, delta: Point },
}
impl Change {
    pub fn validate(self) -> Result<()> {
        match self {
            Self::Rotate { center, angle } => {
                if !center.valid() || !angle.is_finite() || angle.abs() > TAU * 1e4 {
                    return Err(Issue::new(Problem::Coordinate));
                }
            }
            Self::Reflect { through, bearing } => {
                if !through.valid() || !bearing.is_finite() || bearing.abs() > TAU * 1e4 {
                    return Err(Issue::new(Problem::Coordinate));
                }
            }
            Self::Stretch { a, b, delta } => {
                if !a.valid() || !b.valid() || !delta.valid() {
                    return Err(Issue::new(Problem::Coordinate));
                }
                if (b.x - a.x).abs() < GAP || (b.y - a.y).abs() < GAP || delta.length() < GAP {
                    return Err(Issue::new(Problem::TooShort));
                }
            }
        }
        Ok(())
    }
    pub fn includes(self, p: Point) -> bool {
        if let Self::Stretch { a, b, .. } = self {
            let e = 1e-10;
            p.x >= a.x.min(b.x) - e
                && p.x <= a.x.max(b.x) + e
                && p.y >= a.y.min(b.y) - e
                && p.y <= a.y.max(b.y) + e
        } else {
            true
        }
    }
    pub fn apply(self, p: Point) -> Point {
        match self {
            Self::Rotate { center, angle } => center + (p - center).rotate(angle),
            Self::Reflect { through, bearing } => {
                let n = Point::polar(bearing).normal();
                p - n * (2. * n.dot(p - through))
            }
            Self::Stretch { delta, .. } => {
                if self.includes(p) {
                    p + delta
                } else {
                    p
                }
            }
        }
    }
    pub fn profile(self, data: &Profile) -> Result<Profile> {
        self.validate()?;
        if data.rings().map(|p| p.edges.len()).sum::<usize>() > MAX_EDGES {
            return Err(Issue::new(Problem::Budget));
        }
        let result = data.transform(|v| self.apply(v));
        if data.outside.closed() || !data.holes.is_empty() {
            result.measure()?;
        } else {
            for i in 0..result.outside.edges.len() {
                result.outside.curve(i)?;
            }
        }
        Ok(result)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fillet {
    pub first: Point,
    pub last: Point,
    pub center: Point,
    pub radius: f64,
    pub turn: f64,
    pub setback: f64,
    pub edge: Edge,
}
impl Fillet {
    /// Anfang und Ende sind die äußeren Punkte der Schenkel, nicht der
    /// Schnittpunkt der Tangenten. Die Vorzeichen bestimmen die Bogenseite.
    pub fn new(a: Point, joint: Point, b: Point, radius: f64) -> Result<Self> {
        if !a.valid() || !joint.valid() || !b.valid() || !radius.is_finite() {
            return Err(Issue::new(Problem::Coordinate));
        }
        if !(GAP..=LIMIT).contains(&radius) {
            return Err(Issue::new(Problem::Arc));
        }
        let prev = joint - a;
        let next = b - joint;
        let u = prev.unit().ok_or(Issue::new(Problem::TooShort))?;
        let v = next.unit().ok_or(Issue::new(Problem::TooShort))?;
        let turn = u.cross(v).atan2(u.dot(v));
        if turn.abs() < 1e-9 || PI - turn.abs() < 1e-9 {
            return Err(Issue::new(Problem::Degenerate));
        }
        let setback = radius * (turn.abs() * 0.5).tan();
        if setback < GAP || setback + GAP >= prev.length().min(next.length()) {
            return Err(Issue::new(Problem::TooShort));
        }
        let first = joint - u * setback;
        let last = joint + v * setback;
        let center = first + u.normal() * (radius * turn.signum());
        let through = center + (first - center).rotate(turn * 0.5);
        let edge = Edge::Arc { through, end: last };
        let curve = Curve::new(first, edge)?;
        let arc = curve.circle().ok_or(Issue::new(Problem::Arc))?;
        if arc.center.dist(center) > 1e-7 * radius.max(1.) || (arc.sweep - turn).abs() > 1e-7 {
            return Err(Issue::new(Problem::Unresolved));
        }
        Ok(Self {
            first,
            last,
            center,
            radius,
            turn,
            setback,
            edge,
        })
    }
}
impl Path {
    /// Rundet vom Ende der angegebenen Kante zum Nachfolger. Beim letzten
    /// Eckpunkt einer geschlossenen Kontur wandert der Anfang exakt mit.
    pub fn fillet(&mut self, at: usize, radius: f64) -> Result<Fillet> {
        let n = self.edges.len();
        if n >= MAX_EDGES {
            return Err(Issue::new(Problem::Budget));
        }
        if n < 2 || at >= n || at + 1 == n && !self.closed() {
            return Err(Issue::new(Problem::Open));
        }
        let after = (at + 1) % n;
        let (Edge::Line { end: joint }, Edge::Line { end: b }) =
            (self.edges[at], self.edges[after])
        else {
            return Err(Issue::new(Problem::Arc));
        };
        let fillet = Fillet::new(self.begin(at), joint, b, radius)?;
        self.edges[at] = Edge::line(fillet.first);
        self.edges.insert(at + 1, fillet.edge);
        if after == 0 {
            self.start = fillet.last
        }
        Ok(fillet)
    }
}
impl Profile {
    pub fn rounded(&self, at: Index, radius: f64) -> Result<(Self, Fillet)> {
        let mut copy = self.clone();
        let fillet = copy
            .get_mut(at.ring)
            .ok_or_else(|| at.problem(Problem::Empty))?
            .fillet(at.edge, radius)
            .map_err(|e| e.place(at))?;
        if self.outside.closed() || !self.holes.is_empty() {
            copy.measure()?;
        }
        Ok((copy, fillet))
    }
}
#[cfg(test)]
mod tests;
