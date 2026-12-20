//! Gemeinsame, indizierte Hülle für 3D und Austausch.
//! Der Weg und der Querschnitt haben getrennte Sehnentoleranzen.
//! Keine Rückkopplung der Triangulierung auf Maß oder Geometrie.
use super::*;
use std::ops::Range;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Begin,
    End,
    Outer,
    Inner(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub nodes: [u32; 3],
    pub side: Side,
}
#[derive(Clone, Debug)]
pub struct Skin {
    pub points: Vec<Position>,
    pub faces: Vec<Face>,
}
fn sub(a: Position, b: Position) -> Position {
    std::array::from_fn(|i| a[i] - b[i])
}
fn cross(a: Position, b: Position) -> Position {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: Position, b: Position) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
impl Skin {
    pub fn triangle(&self, f: &Face) -> [Position; 3] {
        f.nodes.map(|i| self.points[i as usize])
    }
    pub fn area(&self) -> f64 {
        self.faces
            .iter()
            .map(|f| {
                let [a, b, c] = self.triangle(f);
                let n = cross(sub(b, a), sub(c, a));
                dot(n, n).sqrt() * 0.5
            })
            .sum()
    }
    pub fn signed_volume(&self) -> f64 {
        let Some(&o) = self.points.first() else {
            return 0.;
        };
        let mut sum = crate::integral::Sum::default();
        for f in &self.faces {
            let [a, b, c] = self.triangle(f);
            sum.put(dot(sub(a, o), cross(sub(b, o), sub(c, o))))
        }
        sum.value() / 6.
    }
    /// Jede ungerichtete Kante kommt genau zweimal mit Gegenrichtung vor.
    pub fn closed(&self) -> bool {
        if self.faces.is_empty() || self.points.iter().flatten().any(|&v| !bounded(v)) {
            return false;
        }
        let mut edges = Vec::with_capacity(self.faces.len() * 3);
        for f in &self.faces {
            let [a, b, c] = f.nodes;
            if a.max(b).max(c) as usize >= self.points.len() {
                return false;
            }
            let [p, q, r] = self.triangle(f);
            let n = cross(sub(q, p), sub(r, p));
            if dot(n, n) <= 0. {
                return false;
            }
            for (i, j) in [(a, b), (b, c), (c, a)] {
                edges.push((i.min(j), i.max(j), i < j))
            }
        }
        edges.sort_unstable();
        edges.len() % 2 == 0
            && edges.chunks_exact(2).enumerate().all(|(i, k)| {
                let (a, b, d) = k[0];
                !d && k[1] == (a, b, true) && (i == 0 || edges[2 * i - 2] != k[0])
            })
    }
}
struct CrossSection {
    pts: Vec<Point>,
    chains: Vec<Range<usize>>,
}
impl CrossSection {
    fn build(s: &Solid<'_>, eps: f64) -> R<Self> {
        let mut pts = vec![];
        let mut chains = vec![];
        let mut polygons = vec![];
        for (i, r) in s.drawing.rings().enumerate() {
            let mut poly = r
                .polyline(eps, crate::MAX_EDGES + 1 - pts.len())
                .map_err(|_| Error::Limit)?;
            if poly.last() != poly.first() {
                return Err(Error::Tessellation);
            }
            poly.pop();
            if poly.len() < 3 {
                return Err(Error::Tessellation);
            }
            if (s.stats.rings[i].signed_area > 0.) != (i == 0) {
                poly.reverse()
            }
            polygons.push(Path::polygon(&poly)?);
            chains.push(pts.len()..pts.len() + poly.len());
            pts.extend(poly)
        }
        // Eine großzügige Bildschirmtoleranz darf enge Öffnungen nicht schneiden.
        let polygon = Profile {
            outside: polygons.remove(0),
            holes: polygons,
        };
        let stats = polygon.measure().map_err(|_| Error::Tessellation)?;
        if stats
            .rings
            .iter()
            .enumerate()
            .any(|(i, j)| (j.signed_area > 0.) != (i == 0))
        {
            return Err(Error::Tessellation);
        }
        Ok(Self { pts, chains })
    }
    fn ends(&self) -> R<Vec<[usize; 3]>> {
        let holes = self
            .chains
            .iter()
            .skip(1)
            .map(|p| p.start)
            .collect::<Vec<_>>();
        let origin = self.pts[0];
        let coords = self
            .pts
            .iter()
            .flat_map(|p| {
                let q = *p - origin;
                [q.x, q.y]
            })
            .collect::<Vec<_>>();
        let flat = earcutr::earcut(&coords, &holes, 2).map_err(|_| Error::Tessellation)?;
        let expected = self.pts.len() - 2 + holes.len() * 2;
        let mut wait = vec![];
        for tri in flat.chunks_exact(3) {
            let mut t = [tri[0], tri[1], tri[2]];
            let [a, b, c] = t.map(|i| self.pts[i]);
            let area = (b - a).cross(c - a);
            if area < 0. {
                t.swap(1, 2)
            }
            if area != 0. {
                wait.push(t)
            }
        }
        if wait.len() == expected {
            return Ok(wait);
        }
        // Ausgelassene kollineare Randknoten einschließlich ausgerichteter
        // Lochkanten wieder einfügen, damit kein T-Stoß in der Hülle entsteht.
        let mut faces = Vec::with_capacity(expected);
        let mut budget = 30_000_000usize;
        'next: while let Some(t) = wait.pop() {
            for k in 0..3 {
                let [a, b, c] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
                let u = self.pts[b] - self.pts[a];
                let m = u.len2();
                for (i, &p) in self.pts.iter().enumerate() {
                    budget = budget.checked_sub(1).ok_or(Error::Limit)?;
                    if i == a || i == b || i == c {
                        continue;
                    }
                    let v = p - self.pts[a];
                    let r = v.dot(u);
                    if r > 0. && r < m && u.cross(v).abs() <= m * 1e-14 {
                        if wait.len() + faces.len() + 2 > expected {
                            return Err(Error::Tessellation);
                        }
                        wait.push([a, i, c]);
                        wait.push([i, b, c]);
                        continue 'next;
                    }
                }
            }
            faces.push(t)
        }
        if faces.len() != expected {
            return Err(Error::Tessellation);
        }
        Ok(faces)
    }
}
fn count(radius: f64, angle: f64, eps: f64) -> R<usize> {
    let half = 2. * (0.5 * (eps / radius).clamp(0., 0.25)).sqrt().asin();
    let steps = (angle.abs() / (2. * half).min(PI / 4.)).ceil();
    if !steps.is_finite() || steps > 65536. {
        return Err(Error::Limit);
    }
    Ok((steps as usize).max(1))
}
impl Solid<'_> {
    fn stations(&self, eps: f64) -> R<Vec<f64>> {
        let mut v = vec![0.];
        let width = self.stats.bounds.size().x;
        match self.form.motion {
            Motion::Extrude { .. } => v.push(1.),
            Motion::Revolve { angle, inner, .. } => {
                let n = count(inner + width, angle, eps)?;
                for i in 1..=n {
                    v.push(i as f64 / n as f64)
                }
            }
            Motion::Sweep { offset } => {
                let rail = self.rail.as_ref().ok_or(Error::MissingRail)?;
                for seg in &rail.segments {
                    let n = if let Some(a) = seg.curve.circle() {
                        count(a.radius + width * 0.5 + offset.abs(), a.sweep, eps)?
                    } else {
                        1
                    };
                    if v.len() + n > 65537 {
                        return Err(Error::Limit);
                    }
                    for i in 1..=n {
                        let at = if i == n {
                            seg.to
                        } else {
                            seg.from + (seg.to - seg.from) * (i as f64 / n as f64)
                        };
                        v.push(at / rail.length)
                    }
                }
            }
        }
        if self.periodic() {
            v.pop();
        }
        Ok(v)
    }
    pub fn skin(&self, chord_error: f64, max_faces: usize) -> R<Skin> {
        if !chord_error.is_finite() || chord_error < 1e-9 {
            return Err(Error::Parameters);
        }
        let budget = max_faces.min(1_000_000);
        let parallel = matches!(self.form.motion, Motion::Extrude { .. });
        let eps = if parallel {
            chord_error
        } else {
            chord_error * 0.5
        };
        let mut flat = eps;
        let mut attempts = 0;
        let cap = loop {
            match CrossSection::build(self, flat) {
                Ok(p) => break p,
                Err(Error::Tessellation) if attempts < 6 => {
                    flat *= 0.25;
                    attempts += 1
                }
                Err(e) => return Err(e),
            }
        };
        let path = self.stations(eps)?;
        let steps = path.len() - usize::from(!self.periodic());
        let n = cap.pts.len();
        let wall_count = steps.checked_mul(2 * n).ok_or(Error::Limit)?;
        let end_count = if self.periodic() {
            0
        } else {
            (n - 2 + (cap.chains.len() - 1) * 2) * 2
        };
        let total = wall_count + end_count;
        if total > budget {
            return Err(Error::Limit);
        }
        let mut points = Vec::with_capacity(n * path.len());
        let mut faces = Vec::with_capacity(total);
        for &s in &path {
            let frame = self.frame(s)?;
            points.extend(cap.pts.iter().map(|p| frame.place(*p)))
        }
        let flip = matches!(self.form.motion,Motion::Revolve{angle,..}if angle<0.);
        let mut push = |mut nodes: [usize; 3], side: Side| {
            if flip {
                nodes.swap(0, 1)
            }
            faces.push(Face {
                nodes: nodes.map(|i| i as u32),
                side,
            });
        };
        if !self.periodic() {
            for [a, b, c] in cap.ends()? {
                let e = steps * n;
                push([a, c, b], Side::Begin);
                push([e + a, e + b, e + c], Side::End);
            }
        }
        for k in 0..steps {
            let a = k * n;
            let b = ((k + 1) % path.len()) * n;
            for (i, chain) in cap.chains.iter().enumerate() {
                let side = if i == 0 {
                    Side::Outer
                } else {
                    Side::Inner(i - 1)
                };
                for p in chain.clone() {
                    let q = if p + 1 == chain.end {
                        chain.start
                    } else {
                        p + 1
                    };
                    push([a + p, a + q, b + q], side);
                    push([a + p, b + q, b + p], side);
                }
            }
        }
        let result = Skin { points, faces };
        if !result.closed() || result.signed_volume() <= 0. {
            return Err(Error::Tessellation);
        }
        Ok(result)
    }
}
