//! Fang auf der Modellkurve. Die Darstellungssegmente gehen nicht in die
//! Koordinatenberechnung ein. Für kubische Segmente sind die Extremstellen
//! des quadratischen Abstands Nullstellen eines Polynoms fünften Grades.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    pub point: Point,
    pub parameter: f64,
    pub distance: f64,
}
fn value(poly: &[f64], t: f64) -> f64 {
    poly.iter().rev().fold(0., |a, b| a * t + b)
}
pub(crate) fn roots(poly: &[f64]) -> Vec<f64> {
    let s = poly.iter().map(|n| n.abs()).fold(0., f64::max);
    if s == 0. {
        return vec![];
    }
    let mut n = poly.len();
    while n > 1 && poly[n - 1].abs() <= s * 1e-16 {
        n -= 1
    }
    let p = &poly[..n];
    if n <= 1 {
        return vec![];
    }
    if n == 2 {
        let r = -p[0] / p[1];
        return if (0.0..=1.0).contains(&r) {
            vec![r]
        } else {
            vec![]
        };
    }
    let derivative: Vec<_> = p
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, &a)| a * i as f64)
        .collect();
    let mut knots = roots(&derivative);
    knots.push(0.);
    knots.push(1.);
    knots.sort_by(f64::total_cmp);
    knots.dedup_by(|a, b| (*a - *b).abs() < 2e-15);
    let mut out: Vec<f64> = knots
        .iter()
        .copied()
        .filter(|&t| value(p, t).abs() <= s * 2e-13)
        .collect();
    for span in knots.windows(2) {
        let (mut a, mut b) = (span[0], span[1]);
        let fa = value(p, a);
        let fb = value(p, b);
        if fa == 0. || fb == 0. || fa.is_sign_positive() == fb.is_sign_positive() {
            continue;
        }
        for _ in 0..55 {
            let m = (a + b) * 0.5;
            let f = value(p, m);
            if f == 0. {
                a = m;
                b = m;
                break;
            }
            if fa.is_sign_positive() == f.is_sign_positive() {
                a = m
            } else {
                b = m
            }
        }
        out.push((a + b) * 0.5);
    }
    out
}
impl Curve {
    pub fn nearest(self, target: Point) -> Hit {
        let a = self.start();
        let mut h = Hit {
            point: a,
            parameter: 0.,
            distance: a.dist(target),
        };
        let mut test = |parameter: f64| {
            if (0.0..=1.0).contains(&parameter) {
                let point = self.at(parameter);
                let distance = point.dist(target);
                if distance < h.distance || (distance == h.distance && parameter < h.parameter) {
                    h = Hit {
                        point,
                        parameter,
                        distance,
                    }
                }
            }
        };
        test(1.);
        match self.edge() {
            Edge::Line { end } => {
                let d = end - a;
                test(((target - a).dot(d) / d.len2()).clamp(0., 1.))
            }
            Edge::Arc { .. } => {
                let arc = self.circle.unwrap();
                let t = target - arc.center;
                if t.len2() > 0. {
                    test(
                        ((t.angle() - arc.start_angle) * arc.sweep.signum()).rem_euclid(TAU)
                            / arc.sweep.abs(),
                    )
                }
            }
            Edge::Cubic {
                first: b,
                last: c,
                end: d,
            } => {
                let ab = b - a;
                let bc = c - b;
                let cd = d - c;
                let coef = [a - target, ab * 3., (bc - ab) * 3., ab - bc * 2. + cd];
                let mut equation = [0.; 6];
                for (i, u) in coef.iter().enumerate() {
                    for (j, &v) in coef.iter().enumerate().skip(1) {
                        equation[i + j - 1] += u.dot(v) * j as f64
                    }
                }
                for t in roots(&equation) {
                    test(t)
                }
            }
        }
        h
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub length: f64,
    pub bounds: Bounds,
}
impl Path {
    /// Offene Linien dürfen sich in einer Skizze kreuzen. Solange sie nicht
    /// als vollständiges Profil geprüft sind, gibt es keine Nettofläche.
    pub fn trace(&self) -> Result<Trace> {
        if self.edges.is_empty() {
            return Err(Issue::new(Problem::Empty));
        }
        if self.edges.len() > MAX_EDGES {
            return Err(Issue::new(Problem::Budget));
        }
        let mut bounds = Bounds::new(self.start);
        let mut length = integral::Sum::default();
        for i in 0..self.edges.len() {
            let c = self.curve(i).map_err(|e| e.place(Index::new(0, i)))?;
            let a = c.bounds();
            bounds.add(a.lo);
            bounds.add(a.hi);
            length.put(c.length())
        }
        Ok(Trace {
            length: length.value(),
            bounds,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }
    #[test]
    fn abstand_auf_nicht_abgetasteter_geometrie() {
        let a = p(0., 0.);
        for edge in [
            Edge::line(p(-0.2, 3.8)),
            Edge::arc(p(2., 0.), p(0., 2.)),
            Edge::arc(p(-2., 0.), p(0., 2.)),
            Edge::cubic(p(1., -2.), p(4., 4.), p(5., 2.)),
        ] {
            let c = Curve::new(a, edge).unwrap();
            for i in 0..81 {
                let t = i as f64 / 80.;
                let target = c.at(t);
                let found = c.nearest(target);
                assert!(found.point.dist(target) < 1e-10, "{i} {found:?}");
                assert!((found.parameter - t).abs() < 1e-9);
                let n = c.derivative(t).unit().unwrap().normal();
                let on = c.nearest(target + n * 0.00015);
                assert!(on.point.dist(target) < 1e-10)
            }
        }
    }
    #[test]
    fn mehrere_lokale_minima_und_randpunkte() {
        let c = Curve::new(p(0., 0.), Edge::cubic(p(7., -4.), p(-3., -4.), p(4., 0.))).unwrap();
        for i in 0..147 {
            let t = p((i % 21) as f64 * 0.25 - 0.5, (i / 21) as f64 * 0.62 - 3.);
            let hit = c.nearest(t);
            for j in 0..=700 {
                assert!(hit.distance <= c.at(j as f64 / 700.).dist(t) + 1e-10)
            }
        }
        let c = Curve::new(p(0., 0.), Edge::arc(p(1., 1.), p(2., 0.))).unwrap();
        assert_eq!(c.nearest(p(-20., -2.)).parameter, 0.);
        assert_eq!(c.nearest(p(24., -10.)).parameter, 1.);
    }
    #[test]
    fn offener_kurvenzug_hat_nur_eine_laenge() {
        let mut a = Path::new(p(0., 0.));
        a.edges
            .extend([Edge::line(p(4., 0.)), Edge::arc(p(5., 1.), p(4., 2.))]);
        let t = a.trace().unwrap();
        assert!((t.length - 4. - PI).abs() < 1e-12);
        assert!(Profile::new(a).measure().is_err());
    }
}
