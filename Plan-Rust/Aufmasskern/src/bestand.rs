//! Aus beobachteten Flächen ein editierbares Raumprofil ableiten.
//! Im Messraum ist Z oben. Der Innenraum liegt rechts der Laufrichtung.
//! Wandstärken und Materialien sind aus einer gemessenen Seite unbekannt.
use crate::{
    flaechen::Face,
    wolke::{Point, Xyz},
    Result,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub mod beispiel;
mod kontur;
mod luecken;
#[cfg(test)]
mod tests;
pub type Xy = [f64; 2];
fn xy(a: Xyz) -> Xy {
    [a[0], a[1]]
}
fn plus(a: Xy, b: Xy) -> Xy {
    [a[0] + b[0], a[1] + b[1]]
}
fn minus(a: Xy, b: Xy) -> Xy {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: Xy, f: f64) -> Xy {
    [a[0] * f, a[1] * f]
}
fn dot(a: Xy, b: Xy) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn det(a: Xy, b: Xy) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn len(a: Xy) -> f64 {
    a[0].hypot(a[1])
}
fn left([x, y]: Xy) -> Xy {
    [-y, x]
}
fn unit(v: Xy) -> Xy {
    mul(v, 1. / len(v).max(1e-14))
}
fn intersection(a: Xy, u: Xy, b: Xy, v: Xy) -> Option<Xy> {
    let d = det(u, v);
    (d.abs() > 0.05).then(|| plus(a, mul(u, det(minus(b, a), v) / d)))
}
pub fn area(ring: &[Xy]) -> f64 {
    if ring.len() < 3 {
        return 0.;
    }
    let o = ring[0];
    (1..ring.len() - 1)
        .map(|i| det(minus(ring[i], o), minus(ring[i + 1], o)))
        .sum::<f64>()
        * 0.5
}
pub fn inside(ring: &[Xy], p: Xy) -> bool {
    let mut m = false;
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            m = !m;
        }
    }
    m
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Witness {
    pub row: u64,
    pub scan: u16,
    pub xyz: Xyz,
}
impl From<&Point> for Witness {
    fn from(p: &Point) -> Self {
        Self {
            row: p.row,
            scan: p.scan,
            xyz: p.xyz,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub start: f64,
    pub end: f64,
    pub sill: f64,
    pub head: f64,
    pub step: f64,
    // Mindestens linke und rechte Flanke sowie Sturz. Bei bodengleichen
    // Lücken ist die Unterkante nur aus der Bezugsebene abgeleitet.
    pub evidence: [Option<Witness>; 4],
    pub support: [u32; 4],
}
impl Opening {
    pub fn width(&self) -> f64 {
        self.end - self.start
    }
    pub fn height(&self) -> f64 {
        self.head - self.sill
    }
    pub fn door(&self) -> bool {
        self.evidence[2].is_none()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub face: usize,
    pub normal: Xyz,
    pub origin: Xyz,
    pub support: usize,
    pub p95: f64,
    pub reference: Witness,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    pub plane: Surface,
    pub a: Xy,
    pub b: Xy,
    pub height: f64,
    pub ends: [Witness; 2],
    pub top: Witness,
    pub spacing: f64,
    pub gaps: Vec<Opening>,
    pub low: f64,
    pub high: f64,
}
impl Wall {
    pub fn length(&self) -> f64 {
        len(minus(self.b, self.a))
    }
    pub fn unit(&self) -> Xy {
        unit(minus(self.b, self.a))
    }
    pub fn outer(&self) -> Xy {
        left(self.unit())
    }
    pub fn at(&self, t: f64) -> Xy {
        plus(self.a, mul(self.unit(), t))
    }
    pub fn tilt(&self) -> f64 {
        let n = self.plane.normal;
        let a = dot(xy(n), self.outer());
        if a.abs() < 1e-10 {
            0.
        } else {
            -n[2] / a
        }
    }
    pub fn local(&self, p: Xyz, floor: f64) -> [f64; 3] {
        let delta = minus(xy(p), self.a);
        [
            dot(delta, self.unit()),
            p[2] - floor,
            dot(delta, self.outer()),
        ]
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub walls: Vec<Wall>,
    pub closed: bool,
    pub floor: f64,
    pub base: Option<Surface>,
    pub ceiling: Option<Surface>,
    pub height: f64,
}
impl Room {
    pub fn ring(&self) -> Vec<Xy> {
        self.walls.iter().map(|w| w.a).collect()
    }
    pub fn area(&self) -> Option<f64> {
        self.closed.then(|| area(&self.ring()).abs())
    }
    /// Versatz der sichtbaren Seite zur Modellachse. Sogar bei
    /// unterschiedlichen Wanddicken wird die echte Ecke gemeinsam gelöst.
    pub fn axes(&self, thickness: &[f64]) -> Result<Vec<[Xy; 2]>> {
        let n = self.walls.len();
        if thickness.len() != n || thickness.iter().any(|d| !(0.02..=2.).contains(d)) {
            return Err("Für jede Wand eine zulässige Dicke angeben.".into());
        }
        let mut edges = self
            .walls
            .iter()
            .zip(thickness)
            .map(|(w, t)| {
                let offset = mul(w.outer(), t * 0.5);
                [plus(w.a, offset), plus(w.b, offset)]
            })
            .collect::<Vec<_>>();
        let count = if self.closed { n } else { n.saturating_sub(1) };
        for i in 0..count {
            let j = (i + 1) % n;
            let w = &self.walls[i];
            let v = &self.walls[j];
            if len(minus(w.b, v.a)) > 0.00001 {
                return Err("Offene Ecke in der Wandfolge.".into());
            }
            let cross = intersection(edges[i][0], w.unit(), edges[j][0], v.unit())
                .ok_or("Fast parallele Nachbarflächen. Den Anschluss von Hand prüfen.")?;
            if len(minus(cross, w.b)) > 2. * (thickness[i] + thickness[j]) {
                return Err("Die Achsen laufen an der Ecke zu weit auseinander.".into());
            }
            edges[i][1] = cross;
            edges[j][0] = cross;
        }
        for (i, pair) in edges.iter().enumerate() {
            if dot(minus(pair[1], pair[0]), self.walls[i].unit()) <= 0.04 {
                return Err("Die Wanddicke schließt die Nische. Dicke oder Ecke prüfen.".into());
            }
        }
        if self.closed
            && (!kontur::simple(&edges.iter().map(|p| p[0]).collect::<Vec<_>>())
                || area(&edges.iter().map(|p| p[0]).collect::<Vec<_>>()) >= 0.)
        {
            return Err("Die versetzte Wandkontur überschneidet sich.".into());
        }
        Ok(edges)
    }
}
#[derive(Debug, Clone)]
pub struct Floorplan {
    pub rooms: Vec<Room>,
    pub left_out: Vec<usize>,
}
pub fn derive(sample: &[Point], faces: &[Face], ignored: &BTreeSet<usize>) -> Result<Floorplan> {
    if sample.len() > 131_072 || faces.len() > 24 || faces.is_empty() {
        return Err("Messflächen oder Punkte prüfen.".into());
    }
    let by_id = sample
        .iter()
        .map(|p| (p.row, p))
        .collect::<BTreeMap<_, _>>();
    if by_id.len() != sample.len()
        || sample
            .iter()
            .any(|p| p.row == 0 || !crate::wolke::valid(p.xyz))
    {
        return Err("Unklare oder doppelte Quellnummer.".into());
    }
    let mut used = BTreeSet::new();
    let mut vertical = Vec::new();
    let mut flat = Vec::new();
    for (index, f) in faces.iter().enumerate() {
        if ignored.contains(&index) {
            continue;
        }
        f.validate()?;
        let mut pts = Vec::new();
        for row in &f.rows {
            let p = *by_id.get(row).ok_or("Messpunkt fehlt im Ausgangsscan.")?;
            if !used.insert(*row) || f.local(p.xyz)[2].abs() > f.tolerance + 0.000001 {
                return Err("Die Fläche passt nicht zu den zugeordneten Originalpunkten.".into());
            }
            pts.push(p);
        }
        let Some(reference) = pts.iter().min_by(|p, q| {
            let dist = |p: &&&Point| {
                (0..3)
                    .map(|i| (p.xyz[i] - f.origin[i]).powi(2))
                    .sum::<f64>()
            };
            dist(p).total_cmp(&dist(q))
        }) else {
            continue;
        };
        let surface = Surface {
            face: index + 1,
            normal: f.normal,
            origin: f.origin,
            support: pts.len(),
            p95: f.p95,
            reference: Witness::from(*reference),
        };
        if f.slope() >= 80. {
            vertical.push((surface, pts));
        } else if f.slope() <= 5. {
            flat.push((surface, pts));
        }
    }
    kontur::assemble(vertical, flat, faces.len(), ignored)
}
