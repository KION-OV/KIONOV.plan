use super::*;
pub(super) struct Segment {
    pub curve: Curve,
    pub from: f64,
    pub to: f64,
}
impl Segment {
    fn side(&self, t: f64) -> Point {
        -self
            .curve
            .derivative(t)
            .unit()
            .expect("geprüfter Tangentenvektor")
            .normal()
    }
    fn at(&self, t: f64, s: f64) -> Point {
        self.curve.at(t) + self.side(t) * s
    }
    fn as_edge(&self, dx: f64) -> Edge {
        let end = self.at(1., dx);
        if self.curve.circle().is_some() {
            Edge::arc(self.at(0.5, dx), end)
        } else {
            Edge::line(end)
        }
    }
}
pub(super) struct Guide {
    pub segments: Vec<Segment>,
    pub length: f64,
    pub turn: f64,
}
impl Guide {
    pub fn new(path: &Path, inner: f64, outer: f64) -> R<Self> {
        if path.closed() {
            return Err(Error::ClosedRail);
        }
        if path.edges.len() > 384 {
            return Err(Error::Limit);
        }
        let _ = path.trace()?;
        let mut list = Vec::<Segment>::with_capacity(path.edges.len());
        let mut length = 0.;
        let mut turn = 0.;
        for k in 0..path.edges.len() {
            let c = path.curve(k)?;
            if matches!(c.edge(), Edge::Cubic { .. }) {
                return Err(Error::CurvedRail(k));
            }
            let seg = Segment {
                curve: c,
                from: length,
                to: length + c.length(),
            };
            if let Some(prev) = list.last() {
                if prev.side(1.).dist(seg.side(0.)) > 1e-9 {
                    return Err(Error::Corner(k));
                }
            }
            if let Some(arc) = c.circle() {
                let sign = arc.sweep.signum();
                if arc.radius + (inner * sign).min(outer * sign) <= GAP {
                    return Err(Error::InsideBend(k));
                }
                turn += arc.sweep
            }
            length = seg.to;
            list.push(seg);
        }
        if list.is_empty() || length < GAP {
            return Err(Error::Empty);
        }
        let this = Self {
            segments: list,
            length,
            turn,
        };
        // Positiver lokaler Maßstab und ein einfacher, geschlossener Rand der
        // Hüllfläche schließen Überschläge der parallelen Führung aus.
        let region = this.strip(inner, outer);
        let got = region.measure().map_err(Error::Crossing)?;
        let expected = (outer - inner) * (length + (inner + outer) * 0.5 * turn);
        if (expected - got.area).abs() > 1e-8 * expected.max(1.) {
            return Err(Error::Section);
        }
        Ok(this)
    }
    fn parallel(&self, d: f64) -> Path {
        let mut result = Path::new(self.segments[0].at(0., d));
        result
            .edges
            .extend(self.segments.iter().map(|s| s.as_edge(d)));
        result
    }
    pub fn strip(&self, a: f64, b: f64) -> Profile {
        let mut p = self.parallel(a);
        let mut q = self.parallel(b).reversed();
        p.edges.push(Edge::line(q.start));
        p.edges.append(&mut q.edges);
        p.edges.push(Edge::line(p.start));
        Profile::new(p)
    }
    pub fn position(&self, s: f64) -> (Point, Point) {
        let v = self.length * s;
        let i = self
            .segments
            .partition_point(|p| p.to < v)
            .min(self.segments.len() - 1);
        let curve = &self.segments[i];
        let t = ((v - curve.from) / (curve.to - curve.from)).clamp(0., 1.);
        (curve.curve.at(t), curve.side(t))
    }
}
