use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub center: Point,
    pub radius: f64,
    pub start_angle: f64,
    pub sweep: f64,
}
impl Arc {
    fn new(a: Point, m: Point, b: Point) -> Result<Self> {
        let problem = Issue::new(Problem::Arc);
        if a.dist(m) < GAP || b.dist(m) < GAP {
            return Err(problem);
        }
        let u = m - a;
        let v = b - a;
        let cross = u.cross(v);
        if cross.abs() < 1e-13 * u.length() * v.length() {
            return Err(problem);
        }
        let offset = (u.normal() * v.len2() - v.normal() * u.len2()) / (2. * cross);
        let radius = offset.length();
        if !(GAP..=1e7).contains(&radius) {
            return Err(problem);
        }
        let start = -offset;
        let end = v - offset;
        let minor = start.cross(v).atan2(start.dot(end));
        let sweep = if cross > 0. {
            minor.rem_euclid(TAU)
        } else {
            -(-minor).rem_euclid(TAU)
        };
        if !sweep.is_finite() || sweep.abs() < 1e-11 || sweep.abs() >= TAU {
            return Err(problem);
        }
        let center = a + offset;
        if (center.dist(m) - radius).abs() > 1e-7 || (center.dist(b) - radius).abs() > 1e-7 {
            return Err(problem);
        }
        Ok(Self {
            center,
            radius,
            start_angle: start.angle(),
            sweep,
        })
    }
    fn parameter(self, angle: f64) -> f64 {
        ((angle - self.start_angle) * self.sweep.signum()).rem_euclid(TAU) / self.sweep.abs()
    }
    pub fn bulge(self) -> f64 {
        (self.sweep * 0.25).tan()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub(crate) start: Point,
    pub(crate) edge: Edge,
    pub(crate) circle: Option<Arc>,
}
impl Curve {
    pub fn new(start: Point, edge: Edge) -> Result<Self> {
        let end = edge.end();
        if !start.valid() || !end.valid() {
            return Err(Issue::new(Problem::Coordinate));
        }
        if start.dist(end) < GAP {
            return Err(Issue::new(Problem::TooShort));
        }
        let circle = match edge {
            Edge::Line { .. } => None,
            Edge::Arc { through, .. } => {
                if !through.valid() {
                    return Err(Issue::new(Problem::Coordinate));
                }
                Some(Arc::new(start, through, end)?)
            }
            Edge::Cubic { first, last, .. } => {
                if !first.valid() || !last.valid() {
                    return Err(Issue::new(Problem::Coordinate));
                }
                if first.dist(start) < 1e-9 || last.dist(end) < 1e-9 {
                    return Err(Issue::new(Problem::Cusp));
                }
                None
            }
        };
        let res = Self {
            start,
            edge,
            circle,
        };
        let limits = res.bounds();
        if !limits.lo.valid() || !limits.hi.valid() {
            return Err(Issue::new(Problem::Coordinate));
        }
        Ok(res)
    }
    pub fn circle(self) -> Option<Arc> {
        self.circle
    }
    pub fn start(self) -> Point {
        self.start
    }
    pub fn end(self) -> Point {
        self.edge.end()
    }
    pub fn edge(self) -> Edge {
        self.edge
    }
    pub fn at(self, t: f64) -> Point {
        if t <= 0. {
            return self.start;
        }
        if t >= 1. {
            return self.end();
        }
        let a = self.start;
        match self.edge {
            Edge::Line { end } => a.lerp(end, t),
            Edge::Arc { .. } => {
                let arc = self.circle.unwrap();
                let phi = t * arc.sweep;
                let v = a - arc.center;
                // Stabile Differenz cos(phi) - 1 auch bei flachen Bögen.
                a + v * (-2. * (phi * 0.5).sin().powi(2)) + v.normal() * phi.sin()
            }
            Edge::Cubic {
                first: b,
                last: c,
                end: d,
            } => {
                let bc = b.lerp(c, t);
                a.lerp(b, t).lerp(bc, t).lerp(bc.lerp(c.lerp(d, t), t), t)
            }
        }
    }
    pub fn derivative(self, t: f64) -> Point {
        let a = self.start;
        let t = t.clamp(0., 1.);
        let u = 1. - t;
        match self.edge {
            Edge::Line { end } => end - a,
            Edge::Arc { .. } => {
                let arc = self.circle.unwrap();
                (a - arc.center).rotate(t * arc.sweep).normal() * arc.sweep
            }
            Edge::Cubic {
                first: b,
                last: c,
                end: d,
            } => (b - a) * (3. * u * u) + (c - b) * (6. * u * t) + (d - c) * (3. * t * t),
        }
    }
    pub(crate) fn extrema(self, mut record: impl FnMut(f64)) {
        match self.edge {
            Edge::Line { .. } => (),
            Edge::Arc { .. } => {
                let arc = self.circle.unwrap();
                for k in 0..4 {
                    record(arc.parameter(k as f64 * PI * 0.5))
                }
            }
            Edge::Cubic {
                first: b,
                last: c,
                end: d,
            } => {
                let p = b - self.start;
                let q = c - b;
                let r = d - c;
                let a = p - q * 2. + r;
                let b = (q - p) * 2.;
                for (u, v, w) in [(a.x, b.x, p.x), (a.y, b.y, p.y)] {
                    if u == 0. {
                        if v != 0. {
                            record(-w / v)
                        }
                        continue;
                    }
                    let disc = v * v - 4. * u * w;
                    if disc < 0. {
                        continue;
                    }
                    let k = -0.5 * (v + disc.sqrt().copysign(v));
                    if k == 0. {
                        record(-v / (2. * u))
                    } else {
                        record(k / u);
                        record(w / k)
                    }
                }
            }
        }
    }
    pub fn bounds(self) -> Bounds {
        let mut b = Bounds::new(self.start);
        b.add(self.end());
        self.extrema(|t| {
            if t > 0. && t < 1. {
                b.add(self.at(t))
            }
        });
        b
    }
    /// Exakte Unterteilung. Der Endpunkt beider Halbkurven ist bitgleich.
    pub fn split(self, t: f64) -> Result<(Edge, Edge)> {
        if !(0. < t && t < 1.) {
            return Err(Issue::new(Problem::TooShort));
        }
        let ab = self.edge_for(0., t);
        let bc = self.edge_for(t, 1.);
        Self::new(self.start, ab)?;
        Self::new(ab.end(), bc)?;
        Ok((ab, bc))
    }
    pub(crate) fn controls(self, lo: f64, hi: f64) -> [Point; 4] {
        let a = self.at(lo);
        let b = self.at(hi);
        let d = (hi - lo) / 3.;
        [
            a,
            a + self.derivative(lo) * d,
            b - self.derivative(hi) * d,
            b,
        ]
    }
    fn edge_for(self, lo: f64, hi: f64) -> Edge {
        match self.edge {
            Edge::Line { .. } => Edge::line(self.at(hi)),
            Edge::Arc { .. } => Edge::arc(self.at((lo + hi) * 0.5), self.at(hi)),
            Edge::Cubic { .. } => {
                let [_, b, c, d] = self.controls(lo, hi);
                Edge::cubic(b, c, d)
            }
        }
    }
    pub(crate) fn flatness(self, lo: f64, hi: f64) -> f64 {
        match self.edge {
            Edge::Line { .. } => 0.,
            Edge::Arc { .. } => {
                let arc = self.circle.unwrap();
                2. * arc.radius * (arc.sweep * (hi - lo) * 0.25).sin().powi(2)
            }
            Edge::Cubic { .. } => {
                let [a, b, c, d] = self.controls(lo, hi);
                let seg = |p: Point| schnitt::point_segment(p, a, d);
                seg(b).max(seg(c))
            }
        }
    }
    /// Freie Darstellungsgenauigkeit. Die Kontrollpunkte werden nicht geändert.
    pub fn polyline(self, chord_error: f64, limit: usize) -> Result<Vec<Point>> {
        let mut points = vec![self.start];
        self.append(&mut points, chord_error, limit)?;
        Ok(points)
    }
    pub(crate) fn append(self, out: &mut Vec<Point>, error: f64, limit: usize) -> Result<()> {
        if !error.is_finite() || error < 1e-10 {
            return Err(Issue::new(Problem::Budget));
        }
        let mut parts = vec![(0., 1., 0)];
        while let Some((lo, hi, depth)) = parts.pop() {
            if out.len() >= limit.min(1_000_000) || depth > 39 {
                return Err(Issue::new(Problem::Budget));
            }
            if self.flatness(lo, hi) <= error {
                out.push(self.at(hi))
            } else {
                let m = (lo + hi) / 2.;
                parts.push((m, hi, depth + 1));
                parts.push((lo, m, depth + 1))
            }
        }
        Ok(())
    }
}
