//! Lokale Punkte in Metern. X nach rechts, Y nach unten und Z nach oben.
//! Die Dreiecke enthalten jede Bruchlinie und jede Grundstückskante.
//! Das Verfahren ergänzt die kürzesten kreuzungsfreien Verbindungen zuerst.
use super::*;
use std::collections::{BTreeSet, HashMap};
const EPS: f64 = 1e-8;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Node {
    pub code: String,
    pub p: Pt,
    pub z: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Terrain {
    pub points: Vec<Node>,
    pub limits: Vec<usize>,
    pub breaks: Vec<[usize; 2]>,
    pub source: String,
    /// LAND-02 · Aussparungen als Punktringe. Innerhalb liegt kein Gelände.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<usize>>,
}
/// LAND-02 · Schnittpunkt zweier Strecken im Inneren beider Strecken.
pub(super) fn crossing_point(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<Pt> {
    intersects(a, b, c, d).then(|| {
        let (r, s) = (b - a, d - c);
        a + r * (cross(c - a, s) / cross(r, s))
    })
}
/// Streng innerhalb, ohne den Rand.
pub(super) fn within(p: Pt, poly: &[Pt]) -> bool {
    inside(p, poly) && !on_ring(p, poly)
}
pub(super) fn on_ring(p: Pt, poly: &[Pt]) -> bool {
    poly.iter()
        .zip(poly.iter().cycle().skip(1))
        .any(|(&a, &b)| on(p, a, b))
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn side(a: Pt, b: Pt, p: Pt) -> f64 {
    cross(b - a, p - a)
}
pub(super) fn on(p: Pt, a: Pt, b: Pt) -> bool {
    side(a, b, p).abs() <= EPS
        && p.x >= a.x.min(b.x) - EPS
        && p.y >= a.y.min(b.y) - EPS
        && p.x <= a.x.max(b.x) + EPS
        && p.y <= a.y.max(b.y) + EPS
}
fn intersects(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0.
}
pub(super) fn inside(p: Pt, poly: &[Pt]) -> bool {
    let mut inside = false;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if on(p, a, b) {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) && a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) > p.x {
            inside = !inside;
        }
    }
    inside
}
pub(super) fn enclosed(poly: &[Pt], boundary: &[Pt]) -> bool {
    poly.iter()
        .zip(poly.iter().cycle().skip(1))
        .all(|(&a, &b)| {
            if !inside(a, boundary) {
                return false;
            }
            let mut points = vec![a, b];
            for (&c, &d) in boundary.iter().zip(boundary.iter().cycle().skip(1)) {
                // Ein T-Anschluss am Rand kann durch Rundung um wenige
                // ULP hinter der Kante liegen. Dieselbe Toleranz wie inside.
                if intersects(a, b, c, d) && !on(a,c,d) && !on(b,c,d) {
                    return false;
                }
                if on(c, a, b) {
                    points.push(c);
                }
            }
            points.sort_by(|p, q| a.dist(*p).total_cmp(&a.dist(*q)));
            points
                .windows(2)
                .all(|p| inside((p[0] + p[1]) * 0.5, boundary))
        })
}
fn parse_float(v: &str) -> Result<f64, String> {
    v.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 100000.)
        .ok_or_else(|| format!("Ungültige Koordinate {v}. Lokale Meter bis ±100 km verwenden."))
}
impl Terrain {
    pub fn parse(text: &str, source: String) -> Result<Self, String> {
        let mut t = Self {
            source,
            ..Default::default()
        };
        let mut ids = HashMap::new();
        let mut breaks = Vec::new();
        let mut limits = Vec::new();
        let mut holes: Vec<Vec<&str>> = Vec::new();
        let mut contours: Vec<(f64, Vec<Pt>)> = Vec::new();
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let values = line.split(';').map(str::trim).collect::<Vec<_>>();
            match values.as_slice() {
                ["P", id, x, y, z] => {
                    if ids.insert(*id, t.points.len()).is_some() {
                        return Err(format!("Doppelte Punktkennung {id}."));
                    }
                    t.points.push(Node {
                        code: (*id).to_owned(),
                        p: Pt::new(parse_float(x)?, parse_float(y)?),
                        z: parse_float(z)?,
                    });
                }
                ["B", a, b] => breaks.push((*a, *b)),
                ["L", rest @ ..] if rest.len() >= 3 => holes.push(rest.to_vec()),
                ["H", z, rest @ ..] if rest.len() >= 4 && rest.len() % 2 == 0 => {
                    let line = rest
                        .chunks(2)
                        .map(|q| Ok(Pt::new(parse_float(q[0])?, parse_float(q[1])?)))
                        .collect::<Result<Vec<_>, String>>()?;
                    contours.push((parse_float(z)?, line));
                }
                ["G", rest @ ..] if limits.is_empty() && rest.len() >= 3 => {
                    limits.extend_from_slice(rest)
                }
                _ => {
                    return Err(format!(
                        "Zeile {} prüfen. Erlaubt sind P;ID;X;Y;Z, B;ID;ID, H;Z;X;Y;X;Y;…, L;ID;ID;ID;… oder G;ID;ID;ID;…",
                        i + 1
                    ))
                }
            }
            if t.points.len() > 128 || breaks.len() > 384 || limits.len() > 128 {
                return Err("Maximal 128 Punkte und 384 Bruchlinien je Gelände.".into());
            }
        }
        let ix = |k: &str| {
            ids.get(k)
                .copied()
                .ok_or_else(|| format!("Unbekannter Punkt {k}."))
        };
        for (a, b) in breaks {
            t.breaks.push([ix(a)?, ix(b)?]);
        }
        for q in limits {
            t.limits.push(ix(q)?);
        }
        for ring in holes {
            t.holes
                .push(ring.into_iter().map(ix).collect::<Result<_, _>>()?);
        }
        for (k, (z, line)) in contours.into_iter().enumerate() {
            t.contour(k + 1, z, &line)?;
        }
        t.triangulate()?;
        Ok(t)
    }
    /// LAND-02 · Höhenlinie als Punkte gleicher Höhe mit erzwungenen Kanten.
    /// Trifft sie einen vorhandenen Punkt, müssen die Höhen übereinstimmen.
    fn contour(&mut self, number: usize, z: f64, line: &[Pt]) -> Result<(), String> {
        let mut prior: Option<usize> = None;
        for (i, &p) in line.iter().enumerate() {
            let k = match self.points.iter().position(|n| n.p.dist(p) < 1e-5) {
                Some(k) if (self.points[k].z - z).abs() > 1e-6 => {
                    return Err(format!(
                        "Höhenlinie {z} m trifft Punkt {} mit {} m Höhe.",
                        self.points[k].code, self.points[k].z
                    ))
                }
                Some(k) => k,
                None => {
                    if self.points.len() >= 128 {
                        return Err("Maximal 128 Punkte je Gelände. Höhenlinien ausdünnen.".into());
                    }
                    self.points.push(Node {
                        code: format!("H{number}.{}", i + 1),
                        p,
                        z,
                    });
                    self.points.len() - 1
                }
            };
            if let Some(a) = prior.filter(|&a| a != k) {
                if !self.breaks.iter().any(|e| *e == [a, k] || *e == [k, a]) {
                    self.breaks.push([a, k]);
                }
            }
            prior = Some(k);
        }
        Ok(())
    }
    pub fn csv(&self) -> String {
        let mut s = String::from(
            "# KIONOV Gelände 1 · lokale Meter · X rechts · Y abwärts · Z aufwärts\r\n",
        );
        for n in &self.points {
            s.push_str(&format!("P;{};{};{};{}\r\n", n.code, n.p.x, n.p.y, n.z));
        }
        for &[a, b] in &self.breaks {
            s.push_str(&format!(
                "B;{};{}\r\n",
                self.points[a].code, self.points[b].code
            ));
        }
        for ring in &self.holes {
            s.push('L');
            for &id in ring {
                s.push(';');
                s.push_str(&self.points[id].code);
            }
            s.push_str("\r\n");
        }
        s.push('G');
        for &id in &self.limits {
            s.push(';');
            s.push_str(&self.points[id].code);
        }
        s.push_str("\r\n");
        s
    }
    pub fn plot(&self) -> Vec<Pt> {
        self.limits.iter().map(|&i| self.points[i].p).collect()
    }
    pub fn hole(&self, k: usize) -> Vec<Pt> {
        self.holes[k].iter().map(|&i| self.points[i].p).collect()
    }
    pub fn hole_rings(&self) -> Vec<Vec<Pt>> {
        (0..self.holes.len()).map(|k| self.hole(k)).collect()
    }
    /// Grundstücksfläche ohne die Aussparungen.
    pub fn net_area(&self) -> f64 {
        let holes = self.hole_rings();
        platte::flaeche(&self.plot()) - holes.iter().map(|h| platte::flaeche(h)).sum::<f64>()
    }
    /// Kein Teil des Vielecks oder der Strecke liegt in einer Aussparung.
    pub fn clear_of_holes(&self, poly: &[Pt]) -> bool {
        self.hole_rings().iter().all(|ring| {
            let edges = |p: &[Pt]| {
                (0..p.len())
                    .map(|i| (p[i], p[(i + 1) % p.len()]))
                    .collect::<Vec<_>>()
            };
            !ring.iter().any(|&q| poly.len() > 2 && within(q, poly))
                && edges(poly).into_iter().all(|(a, b)| {
                    // Die Strecke an jedem Berührpunkt teilen und die Mitten prüfen.
                    let mut cuts = vec![a, b];
                    for (c, d) in edges(ring) {
                        cuts.extend(crossing_point(a, b, c, d));
                        cuts.extend([c, d].into_iter().filter(|&q| on(q, a, b)));
                    }
                    cuts.sort_by(|p, q| a.dist(*p).total_cmp(&a.dist(*q)));
                    !within(a, ring)
                        && !within(b, ring)
                        && !cuts
                            .windows(2)
                            .any(|w| w[0].dist(w[1]) > 1e-7 && within((w[0] + w[1]) * 0.5, ring))
                })
        })
    }
    /// Aussparungen liegen vollständig im Grundstück und berühren weder den
    /// Rand noch einander.
    fn check_holes(&self, plot: &[Pt]) -> Result<Vec<Vec<Pt>>, String> {
        if self.holes.len() > 16 || self.holes.iter().any(|h| h.len() > 64) {
            return Err("Höchstens 16 Aussparungen mit je 64 Eckpunkten.".into());
        }
        let mut rings: Vec<Vec<Pt>> = Vec::new();
        for (k, ids) in self.holes.iter().enumerate() {
            let name = format!("Aussparung {}", k + 1);
            if ids.iter().any(|&i| i >= self.points.len()) {
                return Err(format!("{name} verweist auf einen fehlenden Punkt."));
            }
            let ring = self.hole(k);
            platte::pruefe(&ring).map_err(|e| format!("{name} · {e}"))?;
            if ring.iter().any(|&p| on_ring(p, plot)) || plot.iter().any(|&p| on_ring(p, &ring)) {
                return Err(format!(
                    "{name} berührt den Rand des Grundstücks. Abstand halten oder die Grenze selbst einrücken."
                ));
            }
            if !enclosed(&ring, plot) {
                return Err(format!("{name} liegt nicht vollständig im Grundstück."));
            }
            for (j, other) in rings.iter().enumerate() {
                let meet = ring.iter().zip(ring.iter().cycle().skip(1)).any(|(&a, &b)| {
                    other
                        .iter()
                        .zip(other.iter().cycle().skip(1))
                        .any(|(&c, &d)| intersects(a, b, c, d))
                });
                if meet
                    || ring.iter().any(|&p| inside(p, other))
                    || other.iter().any(|&p| inside(p, &ring))
                {
                    return Err(format!(
                        "{name} überschneidet oder berührt Aussparung {}.",
                        j + 1
                    ));
                }
            }
            rings.push(ring);
        }
        Ok(rings)
    }
    pub fn xyz(&self, t: [usize; 3]) -> [V; 3] {
        t.map(|i| {
            let v = &self.points[i];
            [v.p.x, v.p.y, v.z]
        })
    }
    pub fn terrain_area(&self, tin: &[[usize; 3]]) -> f64 {
        tin.iter()
            .map(|&t| {
                let [a, b, c] = self.xyz(t);
                norm(normal(a, b, c)) * 0.5
            })
            .sum()
    }
    pub fn height(&self, tin: &[[usize; 3]], q: Pt) -> Option<f64> {
        for &[a, b, c] in tin {
            let [a, b, c] = [a, b, c].map(|i| &self.points[i]);
            let twice = side(a.p, b.p, c.p);
            let u = side(b.p, c.p, q) / twice;
            let v = side(c.p, a.p, q) / twice;
            let w = 1. - u - v;
            if u >= -EPS && v >= -EPS && w >= -EPS {
                return Some(u * a.z + v * b.z + w * c.z);
            }
        }
        None
    }
    pub fn triangulate(&self) -> Result<Vec<[usize; 3]>, String> {
        let n = self.points.len();
        if !(3..=128).contains(&n)
            || self.breaks.len() > 384
            || self.limits.len() > 128
            || self.source.chars().count() > 256
            || self.source.chars().any(char::is_control)
        {
            return Err(
                "Für das Gelände sind 3 bis 128 Punkte und bis zu 384 Bruchlinien möglich.".into(),
            );
        }
        let mut ids = HashSet::new();
        for (i, v) in self.points.iter().enumerate() {
            if v.code.is_empty()
                || v.code.len() > 28
                || !v
                    .code
                    .chars()
                    .all(|c| c.is_alphanumeric() || "_.-".contains(c))
                || !ids.insert(&v.code)
                || ![v.p.x, v.p.y, v.z]
                    .iter()
                    .all(|n| n.is_finite() && n.abs() <= 1e5)
            {
                return Err(format!(
                    "Punkt {} ist ungültig oder mehrfach belegt.",
                    i + 1
                ));
            }
            if let Some(q) = self.points[..i].iter().find(|q| q.p.dist(v.p) < 1e-5) {
                return Err(format!(
                    "Punkt {} liegt an derselben Stelle wie {}. Jede Lage nur einmal vergeben.",
                    v.code, q.code
                ));
            }
        }
        if self.limits.iter().any(|&i| i >= n) {
            return Err("Ungültige Grundstücksgrenze.".into());
        }
        let plot = self.plot();
        platte::pruefe(&plot).map_err(|e| format!("Grundstück · {e}"))?;
        let holes = self.check_holes(&plot)?;
        let p = |i: usize| self.points[i].p;
        let mut edges = BTreeSet::<(usize, usize)>::new();
        let crossing = |a: usize, b: usize, edges: &BTreeSet<(usize, usize)>| {
            edges.iter().any(|&(c, d)| {
                a != c && a != d && b != c && b != d && intersects(p(a), p(b), p(c), p(d))
            })
        };
        let boundary = self
            .limits
            .iter()
            .zip(self.limits.iter().cycle().skip(1))
            .map(|(&a, &b)| [a, b]);
        let rims = self.holes.iter().flat_map(|h| {
            h.iter()
                .zip(h.iter().cycle().skip(1))
                .map(|(&a, &b)| [a, b])
        });
        for [a, b] in boundary.chain(rims).chain(self.breaks.iter().copied()) {
            if a >= n || b >= n || a == b {
                return Err("Ungültige Linienenden im Gelände.".into());
            }
            let mut list = (0..n).filter(|&j| on(p(j), p(a), p(b))).collect::<Vec<_>>();
            list.sort_by(|&u, &v| p(a).dist(p(u)).total_cmp(&p(a).dist(p(v))));
            for q in list.windows(2) {
                let (u, v) = (q[0], q[1]);
                if crossing(u, v, &edges) {
                    return Err(format!(
                        "Bruchlinie {}–{} kreuzt eine Kante ohne gemeinsamen Höhenpunkt.",
                        self.points[a].code, self.points[b].code
                    ));
                }
                edges.insert((u.min(v), u.max(v)));
            }
        }
        let mut candidates = Vec::new();
        for a in 0..n {
            for b in a + 1..n {
                if !edges.contains(&(a, b)) {
                    candidates.push((p(a).dist(p(b)), a, b));
                }
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, a, b) in candidates {
            if crossing(a, b, &edges) || (0..n).any(|c| c != a && c != b && on(p(c), p(a), p(b))) {
                continue;
            }
            edges.insert((a, b));
        }
        let mut adjacent = vec![Vec::<usize>::new(); n];
        for &(a, b) in &edges {
            adjacent[a].push(b);
            adjacent[b].push(a);
        }
        for (i, list) in adjacent.iter_mut().enumerate() {
            let angle = |j| {
                let v = p(j) - p(i);
                v.y.atan2(v.x)
            };
            list.sort_by(|&a, &b| angle(a).total_cmp(&angle(b)));
        }
        let mut tin = Vec::new();
        for (a, list) in adjacent.iter().enumerate() {
            for &b in list {
                if a >= b {
                    continue;
                }
                let prev = |q: usize, x: usize| {
                    let v = &adjacent[q];
                    let k = v.iter().position(|&i| i == x).unwrap();
                    v[(k + v.len() - 1) % v.len()]
                };
                let c = prev(b, a);
                if c <= a || side(p(a), p(b), p(c)) <= EPS || prev(c, b) != a || prev(a, c) != b {
                    continue;
                }
                let mid = (p(a) + p(b) + p(c)) * (1. / 3.);
                if inside(mid, &plot) && !holes.iter().any(|h| inside(mid, h)) {
                    tin.push([a, b, c]);
                }
            }
        }
        let area: f64 = tin
            .iter()
            .map(|&[a, b, c]| side(p(a), p(b), p(c)) * 0.5)
            .sum();
        let target = self.net_area();
        if tin.is_empty() || (area - target).abs() > 1e-7 * target.max(1.) {
            return Err("Das Grundstück konnte nicht lückenlos trianguliert werden.".into());
        }
        Ok(tin)
    }
}
