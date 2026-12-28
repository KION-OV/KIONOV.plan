use super::*;
const EPS: f64 = 1e-8;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
    pub depth: f64,
    pub base: Option<f64>,
    pub kind: Kind,
    pub wall: bool,
}
impl Span {
    pub fn underside(&self, top: f64) -> f64 {
        self.base.unwrap_or(top - self.depth)
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    pub points: [(Pt, f64); 3],
    pub color: [u8; 3],
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn edges(p: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
fn positive(ring: &[Pt]) -> bool {
    let o = ring[0];
    edges(ring).map(|(a, b)| cross(a - o, b - o)).sum::<f64>() > 0.
}
/// Teilt ein konvexes Polygon an einer Geraden. Das negative und positive
/// Teilstück enthalten auf der Naht exakt dieselben interpolierten Punkte.
pub(super) fn divide(ring: &[Pt], distance: impl Fn(Pt) -> f64) -> [Vec<Pt>; 2] {
    let mut out = [Vec::new(), Vec::new()];
    for (a, b) in edges(ring) {
        let (da, db) = (distance(a), distance(b));
        if da <= 0. {
            out[0].push(a);
        }
        if da >= 0. {
            out[1].push(a);
        }
        if da * db < 0. {
            let (a, b, da, db) = if da < 0. {
                (a, b, da, db)
            } else {
                (b, a, db, da)
            };
            let at = a + (b - a) * (da / (da - db));
            for p in &mut out {
                p.push(at);
            }
        }
    }
    out
}
/// BIM-24: Überschneiden oder berühren sich zwei konvexe Umrisse?
pub(crate) fn ueberlappt(a: &[Pt], b: &[Pt]) -> bool {
    let trennt = |p: &[Pt], q: &[Pt]| {
        let s = if positive(p) { 1. } else { -1. };
        edges(p).any(|(u, v)| q.iter().all(|&x| cross(v - u, x - u) * s < 0.))
    };
    !trennt(a, b) && !trennt(b, a)
}
fn subtract(parts: Vec<Vec<Pt>>, hole: &Cut) -> Vec<Vec<Pt>> {
    let mut next = Vec::new();
    // BIM-24: Eine Öffnung mit eigenem Umriss hat eine Halbebene je Kante.
    let form = &hole.form;
    let seite = if form.is_empty() || positive(form) { 1. } else { -1. };
    let kanten = if form.is_empty() { 4 } else { form.len() };
    for mut poly in parts {
        if poly.iter().all(|p| p.x <= hole.lo.x)
            || poly.iter().all(|p| p.x >= hole.hi.x)
            || poly.iter().all(|p| p.y <= hole.lo.y)
            || poly.iter().all(|p| p.y >= hole.hi.y)
        {
            next.push(poly);
            continue;
        }
        for i in 0..kanten {
            let [outer, inner] = divide(&poly, |p| match i {
                _ if !form.is_empty() => {
                    let (a, b) = (form[i], form[(i + 1) % kanten]);
                    cross(b - a, p - a) * seite
                }
                0 => p.x - hole.lo.x,
                1 => hole.hi.x - p.x,
                2 => p.y - hole.lo.y,
                _ => hole.hi.y - p.y,
            });
            if outer.len() >= 3 {
                next.push(outer)
            }
            if inner.len() < 3 {
                break;
            }
            poly = inner;
        }
    }
    next
}
pub(super) fn intervals(spans: Vec<(f64, f64)>, voids: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut spans = spans;
    for (u, v) in voids {
        let mut next = Vec::new();
        for (l, r) in spans {
            if u >= r || v <= l {
                next.push((l, r));
                continue;
            }
            if l + EPS < u {
                next.push((l, u));
            }
            if v + EPS < r {
                next.push((v, r));
            }
        }
        spans = next;
    }
    spans
}
#[derive(Clone, Copy)]
pub(super) struct Ridge {
    normal: Pt,
    centre: f64,
    rise: f64,
    slope: f64,
}
impl Ridge {
    pub(super) fn new(v: &Body) -> Self {
        if v.kind != Kind::Roof || v.ring.is_empty() {
            return Self {
                normal: Pt::default(),
                centre: 0.,
                rise: 0.,
                slope: 0.,
            };
        }
        let (s, c) = v.angle.to_radians().sin_cos();
        let normal = Pt::new(-s, c);
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for &p in &v.ring {
            let h = dot(p, normal);
            lo = lo.min(h);
            hi = hi.max(h);
        }
        let centre = lo + (hi - lo) * v.ridge;
        let slope = v.pitch.to_radians().tan();
        Self {
            normal,
            centre,
            rise: slope * (centre - lo).max(hi - centre),
            slope,
        }
    }
    pub(super) fn distance(self, p: Pt) -> f64 {
        dot(p, self.normal) - self.centre
    }
    pub(super) fn height(self, p: Pt) -> f64 {
        self.rise - self.slope * self.distance(p).abs()
    }
    pub(super) fn split(self, a: Pt, b: Pt) -> Option<f64> {
        let (u, v) = (self.distance(a), self.distance(b));
        if u * v < 0. {
            Some(u / (u - v))
        } else {
            None
        }
    }
}

/// Abschnitte der Kante p → q, die auf keiner Kante der anderen Umrisse liegen.
fn freie_seiten(p: Pt, q: Pt, andere: &[Vec<Pt>]) -> Vec<(Pt, Pt)> {
    let len = p.dist(q);
    let u = (q - p) * (1. / len.max(EPS));
    let belegt: Vec<(f64, f64)> = andere
        .iter()
        .flat_map(|r| edges(r))
        .filter(|(a, b)| cross(u, *a - p).abs() < 1e-7 && cross(u, *b - p).abs() < 1e-7)
        .map(|(a, b)| (dot(a - p, u), dot(b - p, u)))
        .map(|(x, y)| (x.min(y), x.max(y)))
        .filter(|(x, y)| *y > 1e-7 && *x < len - 1e-7)
        .collect();
    if belegt.is_empty() {
        return vec![(p, q)];
    }
    let frei = intervals(vec![(0., len)], belegt);
    frei.into_iter().filter(|(x, y)| y - x > 1e-7).map(|(x, y)| (p + u * x, p + u * y)).collect()
}

impl Body {
    /// Innere Kellerwandkante als echter Parallelversatz, auch an Innenecken.
    pub fn inner(&self) -> Result<Vec<Pt>, String> {
        let sign = if positive(&self.ring) { 1. } else { -1. };
        let perp = |a: Pt, b: Pt| Pt::new(a.y - b.y, b.x - a.x) * (sign / a.dist(b));
        let n = self.ring.len();
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let p = self.ring[i];
            let u = perp(self.ring[(n + i - 1) % n], p);
            let v = perp(p, self.ring[(i + 1) % n]);
            let factor = 1. + dot(u, v);
            if factor < 0.001 {
                return Err("Die Kellerecke ist zu spitz.".into());
            }
            out.push(p + (u + v) * (self.wall / factor));
        }
        if edges(&self.ring)
            .zip(edges(&out))
            .any(|((a, b), (c, d))| dot(b - a, d - c) <= EPS)
            || platte::pruefe(&out).is_err()
            || platte::flaeche(&out) >= platte::flaeche(&self.ring)
        {
            return Err("Für diese Wandstärke ist die Kellerkontur zu eng.".into());
        }
        Ok(out)
    }
    pub fn wall_volume(&self) -> f64 {
        if self.kind == Kind::Basement {
            self.inner().map_or(0., |p| {
                (platte::flaeche(&self.ring) - platte::flaeche(&p)) * self.clear
            })
        } else {
            0.
        }
    }
    pub fn summit(&self) -> f64 {
        Ridge::new(self).rise
    }
    /// LAND-14: Ebene Stücke der Dachhaut mit z = e\[0\]·x + e\[1\]·y + e\[2\],
    /// gemessen ab dem Höhenbezug des Körpers. Öffnungen bleiben unberücksichtigt.
    pub(crate) fn dachebenen(&self) -> Vec<(Vec<Pt>, [f64; 3])> {
        if self.kind != Kind::Roof || self.ring.len() < 3 {
            return Vec::new();
        }
        let g = Ridge::new(self);
        let teile = if dach::konvex(&self.ring) {
            vec![self.ring.clone()]
        } else {
            platte::dreiecke(&self.ring).into_iter().map(|t| t.to_vec()).collect()
        };
        let mut out = Vec::new();
        for t in teile {
            // Vor dem First steigt die Fläche in Richtung der Normalen.
            for (ring, s) in divide(&t, |p| g.distance(p)).into_iter().zip([g.slope, -g.slope]) {
                if ring.len() >= 3 && platte::flaeche(&ring) > 1e-6 {
                    out.push((ring, [g.normal.x * s, g.normal.y * s, g.rise - g.centre * s]));
                }
            }
        }
        out
    }
    pub fn ridge_lines(&self) -> Vec<(Pt, Pt)> {
        if self.kind != Kind::Roof || self.ring.len() < 3 {
            return Vec::new();
        }
        let g = Ridge::new(self);
        let p = g.normal * g.centre;
        let direction = Pt::new(g.normal.y, -g.normal.x);
        let extent = self.ring.iter().map(|&q| q.dist(p)).fold(0., f64::max) + 1.;
        let a = p - direction * extent;
        let b = p + direction * extent;
        let mut spans = platte::strecken(&self.ring, a, b);
        for c in &self.cuts {
            spans = intervals(spans, platte::strecken(&c.rand(), a, b))
        }
        spans
            .into_iter()
            .map(|(x, y)| (a + direction * x, a + direction * y))
            .collect()
    }
    pub fn triangles(&self) -> Vec<[Pt; 3]> {
        let mut parts: Vec<_> = platte::dreiecke(&self.ring)
            .into_iter()
            .map(|t| t.to_vec())
            .collect();
        for cut in &self.cuts {
            parts = subtract(parts, cut);
        }
        if self.kind == Kind::Roof {
            let g = Ridge::new(self);
            parts = parts
                .into_iter()
                .flat_map(|p| divide(&p, |q| g.distance(q)))
                .collect();
        }
        let mut result = Vec::new();
        for p in parts {
            for j in 2..p.len() {
                let [a, b, c] = [p[0], p[j - 1], p[j]];
                let k = cross(b - a, c - a);
                if k.abs() > 1e-12 {
                    result.push(if k > 0. { [a, b, c] } else { [a, c, b] });
                }
            }
        }
        result
    }
    pub fn sections(&self, z: f64, a: Pt, b: Pt) -> Vec<Span> {
        let len = a.dist(b);
        if len < EPS {
            return Vec::new();
        }
        let d = (b - a) * len.recip();
        let ridge = Ridge::new(self);
        let cut = platte::strecken(&self.ring, a, b);
        let mut spans = cut.clone();
        let mut out = Vec::new();
        for hole in &self.cuts {
            spans = intervals(spans, platte::strecken(&hole.rand(), a, b));
        }
        for (x, y) in spans {
            let mut add = |u: f64, v: f64| {
                if v - u > EPS {
                    out.push(Span {
                        x0: u,
                        x1: v,
                        z0: z + ridge.height(a + d * u),
                        z1: z + ridge.height(a + d * v),
                        depth: self.depth * self.area_factor(),
                        base: None,
                        kind: self.kind,
                        wall: false,
                    });
                }
            };
            if let Some(t) = ridge.split(a + d * x, a + d * y) {
                let mid = x + (y - x) * t;
                add(x, mid);
                add(mid, y);
            } else {
                add(x, y)
            }
        }
        if self.kind == Kind::Basement {
            if let Ok(inner) = self.inner() {
                for (u, v) in intervals(cut, platte::strecken(&inner, a, b)) {
                    out.push(Span {
                        x0: u,
                        x1: v,
                        z0: z + self.clear,
                        z1: z + self.clear,
                        depth: self.clear,
                        base: None,
                        kind: self.kind,
                        wall: true,
                    });
                }
            }
        }
        out
    }
    pub fn mesh(&self, z: f64) -> Vec<Face> {
        let roof = self.kind == Kind::Roof;
        let ridge = Ridge::new(self);
        let height = |p| z + ridge.height(p);
        let dz = self.depth * self.area_factor();
        let mut out = Vec::new();
        for tri in self.triangles() {
            let [a, b, c] = tri;
            let color = if roof {
                if ridge.distance(a) + ridge.distance(b) + ridge.distance(c) > 0. {
                    [112, 147, 162]
                } else {
                    [139, 174, 184]
                }
            } else {
                [223, 221, 207]
            };
            out.push(Face {
                points: tri.map(|p| (p, height(p))),
                color,
            });
            out.push(Face {
                points: [c, b, a].map(|p| (p, height(p) - dz)),
                color: [106, 122, 135],
            });
        }
        let mut quad = |a, b, c, d, color| {
            out.push(Face {
                points: [a, b, c],
                color,
            });
            out.push(Face {
                points: [c, d, a],
                color,
            });
        };
        // BIM-36: Reicht eine Öffnung bis an den Rand ihrer Fläche, entfallen
        // dort beide Seitenflächen. Die Öffnung geht im Nachbarstreifen weiter.
        let raender: Vec<Vec<Pt>> = self.cuts.iter().filter(|c| !c.form.is_empty()).map(|c| c.rand()).collect();
        let mut border = |ring: &[Pt], hole: bool| {
            let flip = positive(ring) == hole;
            let gegen = if hole { std::slice::from_ref(&self.ring) } else { &raender[..] };
            for (p, q) in edges(ring).flat_map(|(p, q)| freie_seiten(p, q, gegen)) {
                let (p, q) = if flip { (q, p) } else { (p, q) };
                let mut side = |u, v| {
                    let (zu, zv) = (height(u), height(v));
                    quad(
                        (u, zu),
                        (u, zu - dz),
                        (v, zv - dz),
                        (v, zv),
                        if roof { [54, 91, 111] } else { [125, 151, 167] },
                    );
                };
                if let Some(t) = ridge.split(p, q) {
                    let m = p + (q - p) * t;
                    side(p, m);
                    side(m, q);
                } else {
                    side(p, q)
                }
            }
        };
        border(&self.ring, false);
        for c in &self.cuts {
            border(&c.rand(), true);
        }
        if self.kind == Kind::Basement {
            if let Ok(inner) = self.inner() {
                let high = z + self.clear;
                let flip = !positive(&self.ring);
                for ((a, b), (c, d)) in edges(&self.ring).zip(edges(&inner)) {
                    let (a, b, c, d) = if flip { (b, a, d, c) } else { (a, b, c, d) };
                    quad((a, z), (b, z), (b, high), (a, high), [128, 150, 159]);
                    quad((c, z), (c, high), (d, high), (d, z), [185, 194, 191]);
                    quad((a, high), (b, high), (d, high), (c, high), [215, 219, 210]);
                }
            }
        }
        out
    }
}
impl Volumes {
    pub fn sections(&self, b: &Book, a: Pt, end: Pt) -> Vec<Span> {
        let mut spans: Vec<_> = self
            .bodies
            .iter()
            .flat_map(|v| dach::tonne::spannen(b, v, a, end).unwrap_or_else(|| v.sections(v.z(b), a, end))) // BIM-36
            .chain(self.footings.spans(b, a, end))
            .collect();
        if let Some(f) = &self.fit {
            f.spans(b, a, end, &mut spans);
        }
        for v in &self.bodies {
            if let Ok(Some(w)) = v.gable(b) {
                w.spans(v, b, a, end, &mut spans);
            }
        }
        for t in &self.turns {
            if let Ok(layout) = t.layout(self, b) {
                for s in &layout.steps {
                    let ring = [s.lo, Pt::new(s.hi.x, s.lo.y), s.hi, Pt::new(s.lo.x, s.hi.y)];
                    for (x0, x1) in platte::strecken(&ring, a, end) {
                        spans.push(Span {
                            x0,
                            x1,
                            z0: s.z,
                            z1: s.z,
                            depth: if s.land { 0.16 } else { layout.height + 0.035 },
                            base: None,
                            kind: Kind::Slab,
                            wall: false,
                        });
                    }
                }
            }
        }
        spans
    }
    pub fn mesh(&self, b: &Book, explode: f64, cap: bool) -> Vec<Face> {
        self.mesh_with_cabinets(b,explode,cap,|_,_|{})
    }
    pub(crate) fn mesh_with_cabinets(&self, b:&Book, explode:f64, cap:bool,
        mut register:impl FnMut(usize,std::ops::Range<usize>))->Vec<Face>{
        let keile = crate::flachdach::ersetzte(b); // BIM-25
        let mut faces: Vec<_> = self
            .bodies
            .iter()
            .filter(|v| cap || v.kind != Kind::Roof)
            .filter(|v| !keile.contains(&v.id.as_str()))
            .flat_map(|v| {
                let i = if v.kind == Kind::Basement {
                    -1.
                } else {
                    v.ix(b).unwrap_or(0) as f64 + if v.kind == Kind::Roof { 1. } else { 0. }
                };
                dach::tonne::netz_im(b, v, explode * i).unwrap_or_else(|| v.mesh(v.z(b) + explode * i)) // BIM-36
            })
            .collect();
        faces.extend(self.footings.mesh(b, explode));
        for (index,piece) in self.furniture.iter().enumerate() {
            if let Some(ix) = piece.ix(b) {
                let z = b.house.as_ref().map_or(0., |h| h.z(ix));
                let first=faces.len();
                faces.extend(piece.mesh(z + ix as f64 * explode));
                if piece.library_item(){ register(index,first..faces.len()); }
            }
        }
        if let Some(f) = &self.fit {
            faces.extend(f.mesh(b, explode, cap));
        }
        if cap {
            for v in &self.bodies {
                if let Ok(Some(mut g)) = v.gable(b) {
                    let dz = explode * (v.ix(b).unwrap_or(0) + 1) as f64;
                    for x in &mut g.faces {
                        for (_, z) in &mut x.points {
                            *z += dz;
                        }
                    }
                    faces.extend(g.faces);
                }
            }
        }
        for t in &self.turns {
            if let Ok(layout) = t.layout(self, b) {
                let offset = t
                    .base
                    .as_ref()
                    .and_then(|id| self.bodies.iter().find(|p| &p.id == id))
                    .map_or(0., |p| {
                        if p.kind == Kind::Basement {
                            -explode
                        } else {
                            p.ix(b).unwrap_or(0) as f64 * explode
                        }
                    });
                faces.extend(layout.mesh(false, offset));
                faces.extend(layout.mesh(true, offset));
            }
        }
        faces
    }
}
