use super::*;
pub(crate) type Point = (Pt, f64);
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Axis {
    pub a: Pt,
    pub b: Pt,
    pub direction: Pt,
    pub chord: f64,
    pub length: f64,
    pub curvature: f64,
    pub bow: f64,
}
impl Axis {
    pub fn new(a: Pt, b: Pt, bow: f64) -> R<Self> {
        let c = a.dist(b);
        if !(0.04..=1000.).contains(&c) || !(bow.abs() <= 0.49 * c && bow.abs() <= 200.) {
            return Err("Wandachse zu kurz oder Stich höher als 49 % der Sehne.".into());
        }
        let bow = if bow.abs() < 1e-8 { 0. } else { bow };
        let curvature = 8. * bow / (c * c + 4. * bow * bow);
        let length = if bow == 0. {
            c
        } else {
            4. * (2. * bow / c).atan() / curvature
        };
        Ok(Self {
            a,
            b,
            direction: (b - a) * c.recip(),
            chord: c,
            length,
            curvature,
            bow,
        })
    }
    pub fn fraction(self, p: Pt) -> f64 {
        dot(p - self.a, self.direction) / self.chord
    }
    pub fn radius(self) -> Option<f64> {
        (self.curvature != 0.).then(|| self.curvature.abs().recip())
    }
    pub fn station(self, s: f64) -> (Pt, Pt) {
        let t = self.direction;
        let v = flip(t);
        if self.curvature == 0. {
            return (self.a + t * s, v);
        }
        // Darstellung über die Pfeilhöhe vermeidet Auslöschung bei großen Radien.
        let a = (s - self.length * 0.5) * self.curvature;
        let (sin, cos) = a.sin_cos();
        let loc = if s == 0. {
            self.a
        } else if s == self.length {
            self.b
        } else {
            self.a
                + t * (self.chord * 0.5 + sin / self.curvature)
                + v * (self.bow - 2. * (a * 0.5).sin().powi(2) / self.curvature)
        };
        (loc, t * sin + v * cos)
    }
}
fn inside(poly: &[Pt], p: Pt) -> bool {
    let mut yes = false;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let u = b - a;
        let v = p - a;
        if (u.x * v.y - u.y * v.x).abs() < EPS && dot(v, p - b) <= EPS {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) && a.x + u.x * (p.y - a.y) / u.y > p.x {
            yes = !yes
        }
    }
    yes
}
impl Wall {
    /// Ein einzelnes Dachfeld. Ein Wechsel über den First erfordert einen
    /// Wandknoten am First. Die Stirnebenen werden nach dem Anlauf geprüft.
    pub(super) fn tie(&mut self, roof: &Body, base: f64, gap: f64) -> R<()> {
        if roof.ring.len() < 3
            || !(0.0..=2.).contains(&gap)
            || self.profile.end_height.is_some()
        {
            return Err("Für den Anschluss eine einzelne Dachfläche wählen.".into());
        }
        let r = Ridge::new(roof);
        let origin = self.axis.a;
        let at = r.distance(origin);
        let side = r
            .distance(self.axis.station(self.length() * 0.5).0)
            .signum();
        let slope = roof.pitch.to_radians().tan();
        let (sin, cos) = roof.angle.to_radians().sin_cos();
        if slope.abs() * self.profile.lean.abs() >= 0.95 {
            return Err("Wand und Dach verlaufen zu nahe aneinander.".into());
        }
        let offset = base - roof.depth * roof.area_factor() - gap
            + r.height(origin)
            + slope * (at.abs() - side * at);
        self.plane = Some(Plane {
            offset,
            origin,
            gradient: Pt::new(-sin, cos) * (-side * slope),
        });
        let oeffnungen: Vec<_> = roof.cuts.iter().map(|c| c.rand()).collect();
        let n = (self.length() / 0.025).ceil() as usize;
        if n.saturating_mul(roof.ring.len()) > 3_000_000 {
            return Err("Dachumriss für diesen Anschluss vereinfachen.".into());
        }
        for i in 0..=n {
            let s = self.length() * i as f64 / n as f64;
            let endpoints = [0., 1.].map(|q| self.at(s, q, self.top(s, q)).0);
            // BIM-24: Eine Öffnung daneben stört nicht, nur eine über der Wand.
            if oeffnungen.iter().any(|c| !crate::platte::strecken(c, endpoints[0], endpoints[1]).is_empty()) {
                return Err(format!(
                    "Bei {s:.3} m liegt eine Öffnung in der Dachfläche über der Wand. Öffnung verschieben."
                ));
            }
            for p in [
                endpoints[0],
                endpoints[1],
                (endpoints[0] + endpoints[1]) * 0.5,
            ] {
                if r.distance(p) * side < -EPS {
                    return Err(format!(
                        "Bei {s:.3} m verläuft der First durch die Wand. Wand am Wechsel teilen."
                    ));
                }
                if !inside(&roof.ring, p) {
                    return Err(format!(
                        "Bei {s:.3} m liegt der obere Anschluss außerhalb der Dachfläche."
                    ));
                }
            }
        }
        Ok(())
    }
    /// An jeder Station ist die Oberkante affin in q. Deshalb liegt das
    /// Minimum über der Öffnung auf einem ihrer vier Ränder im (s,q)-Raum.
    pub fn clearance(&self, h: Opening) -> f64 {
        let mut min = f64::INFINITY;
        let quad = [
            (h.left[0], 0.),
            (h.right[0], 0.),
            (h.right[1], 1.),
            (h.left[1], 1.),
        ];
        for i in 0..4 {
            let ((a, p), (b, q)) = (quad[i], quad[(i + 1) % 4]);
            let height = |t: f64| self.top(mix(a, b, t), mix(p, q, t));
            let steps = if self.plane.is_some() && self.axis.curvature != 0. {
                48
            } else {
                1
            };
            let mut last = height(0.);
            let mut prev = f64::INFINITY;
            min = min.min(last);
            for j in 1..=steps {
                let end = j as f64 / steps as f64;
                let x = height(end);
                if j >= 2 && last <= prev && last < x {
                    let mut lo = (j - 2) as f64 / steps as f64;
                    let mut hi = end;
                    for _ in 0..38 {
                        let m = lo + (hi - lo) / 3.;
                        let n = hi - (hi - lo) / 3.;
                        if height(m) < height(n) {
                            hi = n
                        } else {
                            lo = m
                        }
                    }
                    min = min.min(height((lo + hi) * 0.5))
                }
                min = min.min(x);
                prev = last;
                last = x;
            }
        }
        min - h.top
    }
    pub(super) fn verify_clearance(&self) -> R<()> {
        let n = if self.plane.is_some() { 256 } else { 1 };
        let mut high = 0f64;
        for i in 0..=n {
            let s = self.length() * i as f64 / n as f64;
            for q in [0., 1.] {
                let h = self.top(s, q);
                if !(0.05..=100.).contains(&h) {
                    return Err(format!("Höhe der Wand bei {s:.3} m prüfen."));
                }
                high = high.max(h);
            }
        }
        let extreme = high * self.profile.lean.abs() + 0.5 * self.depths[0].max(self.depths[1]);
        if extreme * self.axis.curvature.abs() > 0.93 {
            return Err("Die Wand würde sich an der Kurveninnenseite überschlagen.".into());
        }
        for cut in &self.holes {
            let d = self.clearance(*cut);
            if d < 0.001 {
                return Err(format!(
                    "Öffnung #{} bei {:.3} m · Abstand zur Oberkante nur {:+.1} mm.",
                    cut.id,
                    cut.left[1],
                    d * 1000.
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    Outer(Finish),
    Inner,
    Base,
    Top,
    End,
    Reveal(u32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tri {
    pub points: [Point; 3],
    pub layer: Layer,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Geometry {
    pub faces: Vec<Tri>,
}
impl Geometry {
    fn tri(&mut self, layer: Layer, rev: bool, a: Point, b: Point, c: Point) {
        self.faces.push(Tri {
            points: if rev { [a, c, b] } else { [a, b, c] },
            layer,
        })
    }
    fn quad(&mut self, layer: Layer, rev: bool, [a, b, c, d]: [Point; 4]) {
        self.tri(layer, rev, a, b, c);
        self.tri(layer, rev, a, c, d)
    }
    /// Das Vorzeichen ist positiv für nach außen laufende Normalen.
    pub fn signed_volume(&self) -> f64 {
        let reference = self.faces.first().map_or(Pt::default(), |t| t.points[0].0);
        self.faces
            .iter()
            .map(|t| {
                let [(a, z), (b, h), (c, k)] = t.points.map(|(p, z)| (p - reference, z));
                z * (b.x * c.y - b.y * c.x)
                    + h * (c.x * a.y - c.y * a.x)
                    + k * (a.x * b.y - a.y * b.x)
            })
            .sum::<f64>()
            / 6.
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Segment {
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub opening: Option<Opening>,
    before: Option<Opening>,
    after: Option<Opening>,
}
#[derive(Clone, Copy)]
enum Shape {
    Net,
    Gross,
    Void(u32),
}
impl Segment {
    pub fn station(self, t: f64, q: f64) -> f64 {
        mix(
            mix(self.start[0], self.start[1], q),
            mix(self.end[0], self.end[1], q),
            t,
        )
    }
    fn span(self) -> f64 {
        (self.end[0] - self.start[0]).max(self.end[1] - self.start[1])
    }
}
impl Wall {
    /// Die Materialgrenze teilt nur die Außenseite. Die inneren Kanten
    /// gelten als identische Netzknoten und erzeugen keine Stirnfläche.
    pub fn segments(&self) -> Vec<Segment> {
        let mut out = Vec::new();
        let mut add = |c: Segment| {
            if let Some(t) = self.profile.change {
                if c.start[0].max(c.start[1]) + EPS < t.at && c.end[0].min(c.end[1]) > t.at + EPS {
                    out.push(Segment {
                        end: [t.at; 2],
                        after: None,
                        ..c
                    });
                    out.push(Segment {
                        start: [t.at; 2],
                        before: None,
                        ..c
                    });
                    return;
                }
            }
            out.push(c)
        };
        let mut edge = [0.; 2];
        let mut prev = None;
        for &h in &self.holes {
            add(Segment {
                start: edge,
                end: h.left,
                opening: None,
                before: prev,
                after: Some(h),
            });
            add(Segment {
                start: h.left,
                end: h.right,
                opening: Some(h),
                before: None,
                after: None,
            });
            edge = h.right;
            prev = Some(h)
        }
        add(Segment {
            start: edge,
            end: [self.length(); 2],
            opening: None,
            before: prev,
            after: None,
        });
        out
    }
    pub fn count(&self, length: f64, tolerance: f64) -> usize {
        let k = self.axis.curvature.abs();
        if k < 1e-14 {
            return 1;
        }
        // Die Pfeilhöhe des Achssegments bleibt unter der Toleranz.
        // Der Faktor berücksichtigt die weiter außen liegende Wandseite.
        ((length * (k * 2. / (8. * tolerance.clamp(0.000002, 0.01))).sqrt()).ceil() as usize)
            .clamp(1, 8192)
    }
    pub fn mesh(&self, tol: f64) -> R<Geometry> {
        self.surface(Shape::Net, tol)
    }
    pub fn gross_mesh(&self, tol: f64) -> R<Geometry> {
        self.surface(Shape::Gross, tol)
    }
    pub fn void_mesh(&self, id: u32, tol: f64) -> R<Geometry> {
        self.surface(Shape::Void(id), tol)
    }
    fn steps_depth(&self, t: f64) -> usize {
        let shift = self
            .holes
            .iter()
            .flat_map(|x| [x.left, x.right])
            .map(|e| (e[0] - e[1]).abs())
            .fold(0., f64::max);
        let thick = self.depths[0].max(self.depths[1]);
        let k = self.axis.curvature.abs();
        self.count(shift, t).max(
            ((shift * (thick * k + self.taper().abs()) / (4. * t))
                .sqrt()
                .ceil() as usize)
                .clamp(1, 256),
        )
    }
    pub(super) fn estimate(&self, t: f64) -> usize {
        let d = self.steps_depth(t);
        self.segments()
            .iter()
            .map(|q| self.count(q.span(), t) * (12 + 8 * d) + 8 * d)
            .sum()
    }
    fn surface(&self, which: Shape, tol: f64) -> R<Geometry> {
        let mut g = Geometry::default();
        let t = tol.clamp(0.000002, 0.01);
        let empty = matches!(which, Shape::Void(_));
        let qn = self.steps_depth(t);
        let intervals = match which {
            Shape::Gross => vec![Segment {
                start: [0.; 2],
                end: [self.length(); 2],
                before: None,
                after: None,
                opening: None,
            }],
            _ => self.segments(),
        };
        let mut limit = 0usize;
        for piece in intervals {
            if let Shape::Void(n) = which {
                if !piece.opening.is_some_and(|x| x.id == n) {
                    continue;
                }
            }
            let parts = self.count(piece.span(), t);
            limit = limit.saturating_add(parts * (12 + 8 * qn) + 8 * qn);
            if limit > 1_200_000 {
                return Err(
                    "Wandverlauf oder Laibungen für diese Netzgenauigkeit zu umfangreich.".into(),
                );
            }
            let bands = match (piece.opening, empty) {
                (Some(h), true) => vec![(h.sill, Some(h.top))],
                (Some(h), false) if h.sill > EPS => vec![(0., Some(h.sill)), (h.top, None)],
                (Some(h), false) => vec![(h.top, None)],
                _ => vec![(0., None)],
            };
            for i in 0..parts {
                let ta = i as f64 / parts as f64;
                let tb = (i + 1) as f64 / parts as f64;
                for (j, q) in [0., 1.].into_iter().enumerate() {
                    let a = piece.station(ta, q);
                    let b = piece.station(tb, q);
                    let surface = if j == 0 {
                        Layer::Outer(self.finish(0.5 * (a + b)))
                    } else {
                        Layer::Inner
                    };
                    for &(lo, head) in &bands {
                        let hi = |s: f64| head.unwrap_or_else(|| self.top(s, q));
                        let div = |s: f64, h: Option<Opening>| {
                            let mut v = vec![lo];
                            if let Some(cut) = h {
                                for z in [cut.sill, cut.top] {
                                    if z > lo + EPS && z < hi(s) - EPS {
                                        v.push(z)
                                    }
                                }
                            }
                            v.push(hi(s));
                            v
                        };
                        let start = div(a, if i == 0 { piece.before } else { None });
                        let end = div(b, if i + 1 == parts { piece.after } else { None });
                        let p = self.at(a, q, lo);
                        let r = self.at(b, q, hi(b));
                        for w in end.windows(2) {
                            g.tri(surface, j == 1, p, self.at(b, q, w[0]), self.at(b, q, w[1]));
                        }
                        for w in start.windows(2) {
                            g.tri(surface, j == 1, r, self.at(a, q, w[1]), self.at(a, q, w[0]));
                        }
                    }
                }
                for j in 0..qn {
                    let q = j as f64 / qn as f64;
                    let r = (j + 1) as f64 / qn as f64;
                    for &(lo, head) in &bands {
                        let station = [(ta, q), (tb, q), (tb, r), (ta, r)];
                        let layer = piece.opening.map(|x| Layer::Reveal(x.id));
                        let low = if lo > EPS {
                            layer.unwrap_or(Layer::Base)
                        } else {
                            Layer::Base
                        };
                        let high = if head.is_some() {
                            layer.unwrap_or(Layer::Top)
                        } else {
                            Layer::Top
                        };
                        g.quad(
                            low,
                            true,
                            station.map(|(t, q)| self.at(piece.station(t, q), q, lo)),
                        );
                        g.quad(
                            high,
                            false,
                            station.map(|(t, q)| {
                                let s = piece.station(t, q);
                                self.at(s, q, head.unwrap_or_else(|| self.top(s, q)))
                            }),
                        );
                    }
                }
            }
        }
        let mut across = |e: [f64; 2], a: f64, b: Option<f64>, rev: bool, layer: Layer| {
            for j in 0..qn {
                let pt = |i: usize, up: bool| {
                    let q = i as f64 / qn as f64;
                    let s = mix(e[0], e[1], q);
                    self.at(
                        s,
                        q,
                        if up {
                            b.unwrap_or_else(|| self.top(s, q))
                        } else {
                            a
                        },
                    )
                };
                g.quad(
                    layer,
                    rev,
                    [pt(j, false), pt(j + 1, false), pt(j + 1, true), pt(j, true)],
                )
            }
        };
        if !empty {
            across([0.; 2], 0., None, true, Layer::End);
            across([self.length(); 2], 0., None, false, Layer::End)
        }
        if !matches!(which, Shape::Gross) {
            for &h in &self.holes {
                if let Shape::Void(i) = which {
                    if h.id != i {
                        continue;
                    }
                }
                across(h.left, h.sill, Some(h.top), empty, Layer::Reveal(h.id));
                across(h.right, h.sill, Some(h.top), !empty, Layer::Reveal(h.id))
            }
        }
        if g.faces.is_empty() {
            return Err("Öffnungsgeometrie fehlt.".into());
        }
        Ok(g)
    }
}
