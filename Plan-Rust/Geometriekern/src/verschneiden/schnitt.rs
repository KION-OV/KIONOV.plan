//! Horizontale Schnitte folgen der Nachbarschaft der gerichteten Kanten.
//! Bei reiner Berührung werden die Ränder nicht an der Kontaktstelle verlötet.
use super::*;
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outline {
    pub points: Vec<Point>,
    /// Positive Fläche am Außenrand, negative Fläche am Loch.
    pub signed_area: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Section {
    pub rings: Vec<Outline>,
    pub area: f64,
    pub perimeter: f64,
}
type Crossing = (u32, u32);
fn signed(v: &[Point]) -> f64 {
    let start = v[0];
    v.windows(2)
        .map(|p| (p[0] - start).cross(p[1] - start))
        .sum::<f64>()
        * 0.5
}
fn add_corner(list: &mut Vec<Point>, p: Point, eps: f64) {
    if list.last().is_some_and(|q| q.dist(p) <= eps) {
        return;
    }
    while list.len() >= 2 {
        let n = list.len();
        let a = list[n - 1] - list[n - 2];
        let b = p - list[n - 1];
        if a.dot(b) <= 0. || a.cross(b).abs() > eps * (a + b).length() {
            break;
        }
        list.pop();
    }
    list.push(p);
}
impl Boundary {
    /// Senkrechte Schnittebene durch einen Projektpunkt. Die erste
    /// Koordinate ist der vorzeichenbehaftete Lauf entlang der Blickachse
    /// im Plan, die zweite bleibt die unverschobene absolute Projekthöhe.
    pub fn vertical(&self, origin: Point, axis: Point) -> R<Section> {
        if !origin.valid() || !axis.x.is_finite() || !axis.y.is_finite() {
            return Err(Error::Section);
        }
        let u = axis.unit().ok_or(Error::Section)?;
        let d = -u.normal();
        let points = self
            .points
            .iter()
            .map(|&[x, y, z]| {
                let v = Point::new(x, y) - origin;
                [u.dot(v), z, d.dot(v)]
            })
            .collect();
        Self {
            points,
            faces: self.faces.clone(),
            ..Self::default()
        }
        .horizontal(0.)
    }
    /// Grenzebenen werden von oben ausgewertet. Für die höchste Ebene des
    /// gesamten Körpers gilt die Sicht von unten. Längen in Projektmetern.
    pub fn horizontal(&self, z: f64) -> R<Section> {
        if !z.is_finite() {
            return Err(Error::Section);
        }
        let mut section = Section::default();
        let Some((lo, hi)) = self.bounds() else {
            return Ok(section);
        };
        if z < lo[2] || z > hi[2] {
            return Ok(section);
        }
        let upper = z == hi[2];
        let below = |p: Position| if upper { p[2] < z } else { p[2] <= z };
        let peak = lo.into_iter().chain(hi).map(f64::abs).fold(1., f64::max);
        let eps = 1e-10_f64.max(f64::EPSILON * 128. * peak);
        let mut next: BTreeMap<Crossing, Crossing> = BTreeMap::new();
        for f in &self.faces {
            let mut up = None;
            let mut down = None;
            for k in 0..3 {
                let (i, j) = (f.nodes[k], f.nodes[(k + 1) % 3]);
                let a = below(self.points[i as usize]);
                let b = below(self.points[j as usize]);
                if a == b {
                    continue;
                }
                let c = (i.min(j), i.max(j));
                if a {
                    up = Some(c)
                } else {
                    down = Some(c)
                }
            }
            if let (Some(a), Some(b)) = (down, up) {
                if next.insert(a, b).is_some() {
                    return Err(Error::Section);
                }
            }
        }
        let at = |(i, j): Crossing| {
            let p = self.points[i as usize];
            let q = self.points[j as usize];
            let t = ((z - p[2]) / (q[2] - p[2])).clamp(0., 1.);
            Point::new(p[0], p[1]).lerp(Point::new(q[0], q[1]), t)
        };
        while let Some(&first) = next.keys().next() {
            let mut a = first;
            let mut ring = vec![];
            loop {
                add_corner(&mut ring, at(a), eps);
                a = next.remove(&a).ok_or(Error::Section)?;
                if a == first {
                    break;
                }
            }
            if ring.len() < 3 {
                continue;
            }
            // Zweimal am Anfang vorbeigehen, um auch dort Nahtpunkte zu entfernen.
            for _ in 0..2 {
                if ring.len() < 3 {
                    break;
                }
                let q = ring.remove(0);
                add_corner(&mut ring, q, eps);
            }
            if ring.len() < 3 {
                continue;
            }
            let area = signed(&ring);
            if area.abs() <= eps * eps {
                continue;
            }
            section.area += area;
            section.perimeter += ring
                .iter()
                .enumerate()
                .map(|(i, q)| q.dist(ring[(i + 1) % ring.len()]))
                .sum::<f64>();
            section.rings.push(Outline {
                points: ring,
                signed_area: area,
            })
        }
        if section.area < -eps * eps || !section.area.is_finite() {
            return Err(Error::Section);
        }
        section
            .rings
            .sort_by(|a, b| b.signed_area.abs().total_cmp(&a.signed_area.abs()));
        Ok(section)
    }
}
