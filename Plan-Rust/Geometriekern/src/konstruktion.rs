//! Maßkonstruktion im lokalen Koordinatensystem und Fangbedingungen.
//! Die Ansicht kennt Pixel, der Geometriekern ausschließlich Meter und Radiant.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    origin: Point,
    u: Point,
}
impl Frame {
    pub fn new(origin: Point, axis: Point) -> Result<Self> {
        let u = axis
            .unit()
            .filter(|v| v.valid())
            .ok_or(Issue::new(Problem::TooShort))?;
        if !origin.valid() {
            return Err(Issue::new(Problem::Coordinate));
        }
        Ok(Self { origin, u })
    }
    pub fn origin(self) -> Point {
        self.origin
    }
    pub fn axis(self) -> Point {
        self.u
    }
    pub fn parameters(self, p: Point) -> Point {
        let d = p - self.origin;
        Point::new(d.dot(self.u), d.dot(self.u.normal()))
    }
    pub fn place(self, v: Point) -> Result<Point> {
        let q = self.origin + self.u * v.x + self.u.normal() * v.y;
        q.valid()
            .then_some(q)
            .ok_or(Issue::new(Problem::Coordinate))
    }
    pub fn polar(self, r: f64, angle: f64) -> Result<Point> {
        if !r.is_finite() || r < GAP {
            return Err(Issue::new(Problem::TooShort));
        }
        if !angle.is_finite() || angle.abs() > TAU * 1e4 {
            return Err(Issue::new(Problem::Coordinate));
        }
        self.place(Point::polar(angle) * r)
    }
    pub fn project(self, p: Point) -> Point {
        self.origin + self.u * (p - self.origin).dot(self.u)
    }
    pub fn orthogonal(self) -> Self {
        Self {
            origin: self.origin,
            u: self.u.normal(),
        }
    }
    pub fn through(self, p: Point) -> Result<Self> {
        Self::new(p, self.u)
    }
}
fn near(a: Point, b: Point) -> bool {
    a.dist(b) <= 1e-8
}
fn unique(list: &mut Vec<Point>, p: Point) {
    if p.valid() && !list.iter().any(|q| near(*q, p)) {
        list.push(p)
    }
}
fn polynomial(c: Curve, base: Point) -> Option<[Point; 4]> {
    let a = c.start();
    Some(match c.edge() {
        Edge::Line { end } => [a - base, end - a, Point::default(), Point::default()],
        Edge::Cubic {
            first: b,
            last: d,
            end: e,
        } => {
            let ab = b - a;
            let bc = d - b;
            let cd = e - d;
            [a - base, ab * 3., (bc - ab) * 3., ab - bc * 2. + cd]
        }
        Edge::Arc { .. } => return None,
    })
}
impl Curve {
    /// Schnitt mit einer unbegrenzten Bezugsgerade. Bei zusammenfallenden
    /// Geraden gibt es keinen bevorzugten Punkt.
    pub fn on_axis(self, line: Frame) -> Vec<Point> {
        let mut out = vec![];
        let mut add = |q: Point| {
            let r = self.nearest(q);
            if r.distance <= 1e-8 && line.project(r.point).dist(r.point) < 1e-8 {
                unique(&mut out, r.point)
            }
        };
        if let Some(circle) = self.circle() {
            let foot = line.project(circle.center);
            let d = foot.dist(circle.center);
            if d <= circle.radius + 1e-10 {
                let t = ((circle.radius - d).max(0.) * (circle.radius + d)).sqrt();
                add(foot - line.u * t);
                add(foot + line.u * t)
            }
        } else if let Some(c) = polynomial(self, line.origin) {
            let coeff = c.map(|p| p.cross(line.u));
            for t in fang::roots(&coeff) {
                add(self.at(t))
            }
            for point in [self.start(), self.end()] {
                if coeff.iter().any(|v| v.abs() > 1e-11) {
                    add(point)
                }
            }
        }
        out
    }
    /// Schnittpunkte zweier begrenzter Segmente. Uneindeutige Überschneidungen
    /// werden über die gemeinsamen Endpunkte behandelt.
    pub fn intersections(self, other: Self) -> Result<Vec<Point>> {
        let mut list = vec![];
        if !self.bounds().pad(1e-8).overlaps(other.bounds()) {
            return Ok(list);
        }
        for point in [self.start(), self.end(), other.start(), other.end()] {
            if self.nearest(point).distance <= 1e-9 && other.nearest(point).distance <= 1e-9 {
                unique(&mut list, point)
            }
        }
        let mut add = |point: Point| {
            if self.nearest(point).distance <= 1e-8 && other.nearest(point).distance <= 1e-8 {
                unique(&mut list, point)
            }
        };
        if matches!(self.edge(), Edge::Line { .. }) || matches!(other.edge(), Edge::Line { .. }) {
            let (a, b) = if matches!(self.edge(), Edge::Line { .. }) {
                (self, other)
            } else {
                (other, self)
            };
            let l = Frame::new(a.start(), a.end() - a.start())?;
            for q in b.on_axis(l) {
                add(q)
            }
        } else if let (Some(a), Some(b)) = (self.circle(), other.circle()) {
            let direction = b.center - a.center;
            let dist = direction.length();
            if dist > 1e-10
                && dist <= a.radius + b.radius + 1e-10
                && dist + 1e-10 >= (a.radius - b.radius).abs()
            {
                let u = direction / dist;
                let x = (dist + (a.radius - b.radius) * (a.radius + b.radius) / dist) * 0.5;
                let foot = a.center + u * x;
                let h = ((a.radius - x.abs()).max(0.) * (a.radius + x.abs())).sqrt();
                add(foot + u.normal() * h);
                add(foot - u.normal() * h);
            }
        } else if let Some(arc) = self.circle().or_else(|| other.circle()) {
            let c = if self.circle().is_some() { other } else { self };
            let poly = polynomial(c, arc.center).unwrap();
            let mut coeff = [0.; 7];
            coeff[0] = -arc.radius * arc.radius;
            for (i, u) in poly.iter().enumerate() {
                for (j, v) in poly.iter().enumerate() {
                    coeff[i + j] += u.dot(*v)
                }
            }
            for t in fang::roots(&coeff) {
                add(c.at(t))
            }
        } else {
            cubic_pair(self, other, &mut list)?
        }
        list.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        Ok(list)
    }
}
fn cubic_pair(a: Curve, b: Curve, out: &mut Vec<Point>) -> Result<()> {
    if a == b || (b.start() == a.end() && b.edge() == a.edge().reverse(a.start())) {
        return Ok(());
    }
    // Enge konvexe Hüllen der Bézier-Abschnitte begrenzen den Aufwand.
    fn hull(c: Curve, l: f64, r: f64) -> Bounds {
        let [a, b, d, e] = c.controls(l, r);
        let mut q = Bounds::new(a);
        q.add(b);
        q.add(d);
        q.add(e);
        q
    }
    let mut stack = vec![(0., 1., 0., 1.)];
    let mut budget = 8192usize;
    while let Some((u0, u1, v0, v1)) = stack.pop() {
        budget = budget
            .checked_sub(1)
            .ok_or_else(|| Issue::new(Problem::Budget))?;
        let p = hull(a, u0, u1);
        let q = hull(b, v0, v1);
        if !p.pad(1e-11).overlaps(q) {
            continue;
        }
        let x = p.size().length();
        let y = q.size().length();
        let mu = (u0 + u1) * 0.5;
        let mv = (v0 + v1) * 0.5;
        if x.max(y) < 1e-6 {
            let mut u = mu;
            let mut v = mv;
            for _ in 0..15 {
                let gap = a.at(u) - b.at(v);
                let m = a.derivative(u);
                let n = b.derivative(v);
                let det = m.cross(n);
                if det.abs() < 1e-14 * m.length() * n.length() {
                    break;
                }
                u = (u - gap.cross(n) / det).clamp(u0, u1);
                v = (v - gap.cross(m) / det).clamp(v0, v1)
            }
            let s = a.at(u);
            let t = b.at(v);
            if s.dist(t) < 1e-9 {
                unique(out, (s + t) * 0.5)
            }
        } else if x >= y {
            stack.push((u0, mu, v0, v1));
            stack.push((mu, u1, v0, v1))
        } else {
            stack.push((u0, u1, v0, mv));
            stack.push((u0, u1, mv, v1))
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    const fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }
    fn near(a: Point, b: Point) {
        assert!(a.dist(b) < 1e-8, "{a:?} {b:?}")
    }
    fn line(a: Point, b: Point) -> Curve {
        Curve::new(a, Edge::line(b)).unwrap()
    }
    fn bow(center: Point, r: f64) -> Curve {
        Path::circle(center, r).unwrap().curve(0).unwrap()
    }
    fn cubic() -> Curve {
        Curve::new(
            p(-2., -1.),
            Edge::cubic(p(-0.5, 2.), p(0.5, -2.), p(2., 1.)),
        )
        .unwrap()
    }
    #[test]
    fn masse_mit_rotiertem_bezug_ueber_360_winkel() {
        for i in -360..=360 {
            let t = (i as f64).to_radians();
            let f = Frame::new(p(34215., -831550.), Point::polar(t) * 8.).unwrap();
            let b = f.polar(4.25, 17.5f64.to_radians()).unwrap();
            let c = p(34215., -831550.) + Point::polar(t + 17.5f64.to_radians()) * 4.25;
            near(b, c);
            near(f.place(f.parameters(c)).unwrap(), c);
            near(f.project(c), f.place(p(f.parameters(c).x, 0.)).unwrap());
            near(
                f.orthogonal().project(c),
                f.place(p(0., f.parameters(c).y)).unwrap(),
            );
        }
        assert!(Frame::new(p(0., 0.), p(0., 0.)).is_err());
        let f = Frame::new(p(0., 0.), p(1., 0.)).unwrap();
        assert!(f.polar(0., 0.).is_err() && f.polar(4., f64::NAN).is_err());
    }
    #[test]
    fn achse_schneidet_begrenzte_bogen_und_spline() {
        let center = p(8., 3.);
        let arch = bow(center, 5.);
        let axis = Frame::new(p(88., 6.), p(-3., 0.)).unwrap();
        let mut cuts = arch.on_axis(axis);
        cuts.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert_eq!(cuts.len(), 2);
        near(cuts[0], p(4., 6.));
        near(cuts[1], p(12., 6.));
        let touch = arch.on_axis(axis.through(p(2., 8.)).unwrap());
        assert_eq!(touch.len(), 1);
        near(touch[0], p(8., 8.));
        assert!(arch.on_axis(axis.through(p(1., 2.)).unwrap()).is_empty());
        let cuts = cubic().on_axis(axis.through(p(0., 0.)).unwrap());
        assert_eq!(cuts.len(), 3);
        assert!(cuts.iter().any(|q| q.dist(p(0., 0.)) < 1e-9));
    }
    #[test]
    fn kreis_gerade_spline_tangente_und_endpunkte() {
        let a = bow(p(0., 0.), 5.);
        let b = bow(p(6., 0.), 5.);
        let c = line(p(-3., 4.), p(4., 4.));
        for v in [
            a.intersections(b).unwrap(),
            b.intersections(a).unwrap(),
            a.intersections(c).unwrap(),
        ] {
            near(*v.last().unwrap(), p(3., 4.))
        }
        assert_eq!(a.intersections(c).unwrap().len(), 2);
        let t = a.intersections(bow(p(10., 0.), 5.)).unwrap();
        assert_eq!(t.len(), 1);
        near(t[0], p(5., 0.));
        let far = line(p(12., 1.), p(15., 1.));
        assert!(a.intersections(far).unwrap().is_empty());
        let one = line(p(0., 0.), p(9., 0.));
        let two = line(p(5., 0.), p(12., 0.));
        assert_eq!(one.intersections(two).unwrap(), vec![p(5., 0.), p(9., 0.)]);
        let c = cubic();
        let circle = bow(p(0., -0.8), 0.8);
        let pts = c.intersections(circle).unwrap();
        assert!(pts.iter().any(|q| q.dist(p(0., 0.)) < 1e-9));
    }
    #[test]
    fn kreuzende_splines_ohne_darstellungsabstand() {
        let c = cubic();
        let d = Curve::new(p(0., -3.), Edge::cubic(p(-0.3, -1.), p(0.3, 1.), p(0., 3.))).unwrap();
        let cuts = c.intersections(d).unwrap();
        assert_eq!(cuts.len(), 1);
        near(cuts[0], p(0., 0.));
        assert_eq!(c.intersections(c).unwrap().len(), 2);
        let h = Curve::new(p(-3., 0.), Edge::cubic(p(-1., 0.), p(1., 0.), p(3., 0.))).unwrap();
        let q = c.intersections(h).unwrap();
        assert_eq!(q.len(), 3);
        for v in q {
            assert!(c.nearest(v).distance < 1e-8 && h.nearest(v).distance < 1e-8)
        }
    }
}
