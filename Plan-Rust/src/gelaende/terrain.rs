//! Lokale Punkte in Metern. X nach rechts, Y nach unten und Z nach oben.
//! Die Dreiecke enthalten jede Bruchlinie und jede Grundstückskante.
//! Das Verfahren ergänzt die kürzesten kreuzungsfreien Verbindungen zuerst.
use super::*;
use std::collections::HashMap;
mod kanten;
use kanten::Kanten;
const EPS: f64 = 1e-8;
/// LAND-02 · Umfang einer Aufnahme. Die Mengenrechnung prüft jedes Dreieck des
/// Bestands gegen die Planung und gibt damit die Größe vor.
pub(super) const PUNKTE: usize = 4000;
pub(super) const BRUCHKANTEN: usize = 12_000;
/// Eckpunkte der Grundstücksgrenze. Weitere Punkte können auf ihr liegen.
pub(super) const GRENZPUNKTE: usize = 256;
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
fn umfang() -> String {
    format!("Maximal {PUNKTE} Punkte, {BRUCHKANTEN} Bruchlinien und {GRENZPUNKTE} Grenzpunkte je Gelände.")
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
            if t.points.len() > PUNKTE
                || breaks.len() > BRUCHKANTEN
                || limits.len() > GRENZPUNKTE
            {
                return Err(umfang());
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
                    if self.points.len() >= PUNKTE {
                        return Err(format!("{} Höhenlinien ausdünnen.", umfang()));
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
    /// Kanten an den ersten `bis` Punkten teilen, die auf ihnen liegen.
    pub fn elementar(&self, kanten: &[[usize; 2]], bis: usize) -> Vec<[usize; 2]> {
        let orte = self.points[..bis.min(self.points.len())]
            .iter()
            .map(|n| n.p)
            .collect::<Vec<_>>();
        if orte.is_empty() {
            return vec![];
        }
        let netz = Kanten::neu(&orte);
        kanten
            .iter()
            .filter(|e| e.iter().all(|&k| k < orte.len()))
            .flat_map(|&[a, b]| {
                let v = netz.auf(a, b);
                v.windows(2).map(|w| [w[0], w[1]]).collect::<Vec<_>>()
            })
            .collect()
    }
    /// Alle erzwungenen Netzkanten: Rand, Aussparungen und Bruchlinien.
    pub fn zwangskanten(&self) -> HashSet<(usize, usize)> {
        let ringe = std::iter::once(&self.limits).chain(&self.holes);
        let mut kanten = ringe
            .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
            .map(|(&a, &b)| [a, b])
            .collect::<Vec<_>>();
        kanten.extend(&self.breaks);
        self.elementar(&kanten, self.points.len())
            .into_iter()
            .map(|[a, b]| (a.min(b), a.max(b)))
            .collect()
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
    /// Dasselbe Netz wird beim Prüfen eines Schritts mehrfach gebraucht. Die
    /// letzten Ergebnisse bleiben deshalb je Rechenfaden erhalten.
    pub fn triangulate(&self) -> Result<Vec<[usize; 3]>, String> {
        thread_local! {
            static ZULETZT: std::cell::RefCell<Vec<(Terrain, Vec<[usize; 3]>)>> =
                const { std::cell::RefCell::new(Vec::new()) };
        }
        if let Some(tin) = ZULETZT.with_borrow(|v| {
            v.iter()
                .find(|(t, _)| t.gleiches_netz(self))
                .map(|(_, tin)| tin.clone())
        }) {
            return Ok(tin);
        }
        let tin = self.dreiecke()?;
        ZULETZT.with_borrow_mut(|v| {
            v.truncate(5);
            v.insert(0, (self.clone(), tin.clone()));
        });
        Ok(tin)
    }
    fn gleiches_netz(&self, t: &Self) -> bool {
        let bits = |n: &Node| [n.p.x, n.p.y, n.z].map(f64::to_bits);
        self.points.len() == t.points.len()
            && self.limits == t.limits
            && self.breaks == t.breaks
            && self.holes == t.holes
            && self.source == t.source
            && self
                .points
                .iter()
                .zip(&t.points)
                .all(|(a, b)| bits(a) == bits(b) && a.code == b.code)
    }
    fn dreiecke(&self) -> Result<Vec<[usize; 3]>, String> {
        let n = self.points.len();
        if n < 3
            || n > PUNKTE
            || self.breaks.len() > BRUCHKANTEN
            || self.limits.len() > GRENZPUNKTE
            || self.source.chars().count() > 256
            || self.source.chars().any(char::is_control)
        {
            return Err(format!(
                "Für das Gelände sind 3 bis {PUNKTE} Punkte und bis zu {BRUCHKANTEN} Bruchlinien möglich."
            ));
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
        }
        let orte = self.points.iter().map(|q| q.p).collect::<Vec<_>>();
        let mut netz = Kanten::neu(&orte);
        if let Some((i, k)) = (0..n).find_map(|i| netz.doppelt(i).map(|k| (i, k))) {
            return Err(format!(
                "Punkt {} liegt an derselben Stelle wie {}. Jede Lage nur einmal vergeben.",
                self.points[i].code, self.points[k].code
            ));
        }
        if self.limits.iter().any(|&i| i >= n) {
            return Err("Ungültige Grundstücksgrenze.".into());
        }
        let plot = self.plot();
        platte::pruefe(&plot).map_err(|e| format!("Grundstück · {e}"))?;
        let holes = self.check_holes(&plot)?;
        let p = |i: usize| self.points[i].p;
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
            for q in netz.auf(a, b).windows(2) {
                if netz.kreuzt(q[0], q[1]) {
                    return Err(format!(
                        "Bruchlinie {}–{} kreuzt eine Kante ohne gemeinsamen Höhenpunkt.",
                        self.points[a].code, self.points[b].code
                    ));
                }
                netz.dazu(q[0], q[1]);
            }
        }
        netz.fuellen();
        let adjacent = netz.umlauf();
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
