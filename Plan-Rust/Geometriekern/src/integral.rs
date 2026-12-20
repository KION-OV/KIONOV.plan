//! Flächenintegrale in einem verschobenen Koordinatensystem.
//! Für Polynome werden alle Koeffizienten integriert, für Bögen das
//! Kreissegment zum Sehnendreieck addiert. Die Kontur wird nie facettiert.
use super::*;

#[derive(Default, Debug, Clone, Copy)]
pub(crate) struct Integral {
    pub area: f64,
    pub moment: Point,
}
impl Integral {
    pub fn chord(a: Point, b: Point) -> Self {
        let area = a.cross(b) * 0.5;
        Self {
            area,
            moment: (a + b) * (area / 3.),
        }
    }
    fn cubic(a: Point, b: Point, c: Point, d: Point) -> Self {
        let pq = b - a;
        let qr = c - b;
        let rs = d - c;
        let pol = [a, pq * 3., (qr - pq) * 3., pq - qr * 2. + rs];
        let mut r = Self::default();
        // p × dp liefert zweimal die orientierte Fläche, p (p × dp)
        // dreimal das erste Moment des von p aufgespannten Keils.
        for (i, u) in pol.iter().enumerate() {
            for (j, v) in pol.iter().enumerate().skip(1) {
                let t = u.cross(*v) * j as f64;
                r.area += t / (2. * (i + j) as f64);
                for (k, w) in pol.iter().enumerate() {
                    r.moment = r.moment + *w * (t / (3. * (i + j + k) as f64));
                }
            }
        }
        r
    }
}
fn x_minus_sin(x: f64) -> f64 {
    if x.abs() > 0.125 {
        return x - x.sin();
    }
    let q = x * x;
    x * q
        * (1. / 6.
            - q * (1. / 120.
                - q * (1. / 5040. - q * (1. / 362880. - q * (1. / 39916800. - q / 6227020800.)))))
}
impl Curve {
    pub(crate) fn integral(self, origin: Point) -> Integral {
        let a = self.start - origin;
        let d = self.end() - origin;
        match self.edge {
            Edge::Line { .. } => Integral::chord(a, d),
            Edge::Cubic {
                first: b, last: c, ..
            } => Integral::cubic(a, b - origin, c - origin, d),
            Edge::Arc { .. } => {
                let arc = self.circle.unwrap();
                let t = arc.sweep;
                let h = t * 0.5;
                let z = x_minus_sin(t);
                let mut out = Integral::chord(a, d);
                let segment = arc.radius.powi(2) * z * 0.5;
                let factor = 4. * h.sin().powi(3) / (3. * z);
                let middle = self.at(0.5);
                let center = (middle - origin) + (middle - arc.center) * (factor - 1.);
                out.area += segment;
                out.moment = out.moment + center * segment;
                out
            }
        }
    }
    pub fn length(self) -> f64 {
        self.length_to(1.)
    }
    pub fn length_to(self, t: f64) -> f64 {
        let t = t.clamp(0., 1.);
        if t == 0. {
            return 0.;
        }
        match self.edge {
            Edge::Line { end } => self.start.dist(end) * t,
            Edge::Arc { .. } => {
                let a = self.circle.unwrap();
                a.radius * a.sweep.abs() * t
            }
            Edge::Cubic { .. } => {
                let f = |v| self.derivative(v).length();
                let fa = f(0.);
                let fm = f(t * 0.5);
                let fb = f(t);
                let q = t * (fa + 4. * fm + fb) / 6.;
                self.simpson(0., t, [fa, fm, fb], q, 1e-10 * q.max(1.), 0)
            }
        }
    }
    fn simpson(self, a: f64, b: f64, [fa, fm, fb]: [f64; 3], q: f64, eps: f64, depth: u8) -> f64 {
        let h = (a + b) * 0.5;
        let u = self.derivative((a + h) * 0.5).length();
        let v = self.derivative((b + h) * 0.5).length();
        let l = (h - a) * (fa + 4. * u + fm) / 6.;
        let r = (b - h) * (fm + 4. * v + fb) / 6.;
        let diff = l + r - q;
        if depth >= 23 || diff.abs() <= 15. * eps {
            l + r + diff / 15.
        } else {
            self.simpson(a, h, [fa, u, fm], l, eps * 0.5, depth + 1)
                + self.simpson(h, b, [fm, v, fb], r, eps * 0.5, depth + 1)
        }
    }
    pub fn at_distance(self, distance: f64) -> Option<Point> {
        self.parameter_at_distance(distance).map(|t| self.at(t))
    }
    /// Umkehrung der Bogenlänge für maßhaltige Teilungen. Bei der kubischen
    /// Kurve entspricht der halbe Parameter selten der halben Weglänge.
    pub fn parameter_at_distance(self, distance: f64) -> Option<f64> {
        let full = self.length();
        if !(0.0..=full).contains(&distance) || full == 0. {
            return None;
        }
        if distance == 0. {
            return Some(0.);
        }
        if distance == full {
            return Some(1.);
        }
        if !matches!(self.edge, Edge::Cubic { .. }) {
            return Some(distance / full);
        }
        let (mut a, mut b) = (0., 1.);
        for _ in 0..52 {
            let m = (a + b) * 0.5;
            if self.length_to(m) < distance {
                a = m
            } else {
                b = m
            }
        }
        Some((a + b) * 0.5)
    }
}
#[derive(Default, Debug)]
pub(crate) struct Sum(f64, f64);
impl Sum {
    pub fn put(&mut self, v: f64) {
        let s = self.0 + v;
        self.1 += if self.0.abs() >= v.abs() {
            (self.0 - s) + v
        } else {
            (v - s) + self.0
        };
        self.0 = s;
    }
    pub fn value(&self) -> f64 {
        self.0 + self.1
    }
}
