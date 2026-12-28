//! LAND-06 · Zwischen vergleichbaren Bohrprofilen werden die Tiefen unter
//! Bestand linear interpoliert. Die Zellen liegen im Schnitt von Bohrnetz
//! und Bestandsnetz. Damit bleiben Geländewechsel und Schichtfolge erhalten.
use super::*;

const UNKNOWN: &str = "Unbekannt";
pub(super) const PALETTE: [[u8; 3]; 8] = [
    [143, 102, 66],
    [220, 179, 105],
    [138, 165, 176],
    [191, 120, 87],
    [149, 142, 175],
    [103, 140, 123],
    [207, 149, 125],
    [115, 116, 128],
];

pub(super) struct Model {
    pub mesh: Vec<Facet>,
    pub info: String,
    pub colors: Vec<(String, [u8; 3])>,
    /// Bohrdreiecke. Nur bei gleicher Schichtfolge entstehen Zellen.
    pub netz: Vec<([usize; 3], bool)>,
    /// Abgeleitete Fläche in m²
    pub flaeche: f64,
    cells: Vec<Cell>,
}

// Sämtliche Ebenen verwenden lokale Anker, damit kleine Höhendifferenzen
// auch bei weit vom Ursprung entfernten Grundstücken erhalten bleiben.
#[derive(Clone, Copy)]
struct Plane {
    anchor: Pt,
    z: f64,
    dx: f64,
    dy: f64,
}

impl Plane {
    fn new([a, b, c]: [Pt; 3], [z, u, v]: [f64; 3]) -> Self {
        let det = side(a, b, c);
        Self {
            anchor: a,
            z,
            dx: ((u - z) * (c.y - a.y) - (v - z) * (b.y - a.y)) / det,
            dy: ((v - z) * (b.x - a.x) - (u - z) * (c.x - a.x)) / det,
        }
    }

    fn at(self, p: Pt) -> f64 {
        self.z + self.dx * (p.x - self.anchor.x) + self.dy * (p.y - self.anchor.y)
    }

    fn below(self, depth: Self) -> Self {
        Self {
            anchor: self.anchor,
            z: self.z - depth.at(self.anchor),
            dx: self.dx - depth.dx,
            dy: self.dy - depth.dy,
        }
    }
}

struct Cell {
    ring: Vec<Pt>,
    min: Pt,
    max: Pt,
    ground: Plane,
    // Kennung des Materials, Ebene seiner Unterkante
    layers: Vec<(usize, Plane)>,
}

fn side(a: Pt, b: Pt, p: Pt) -> f64 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn edges(p: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}

fn clip(poly: &[Pt], dist: impl Fn(Pt) -> f64) -> Vec<Pt> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (a, b) in edges(poly) {
        let (u, w) = (dist(a), dist(b));
        if u >= 0. {
            out.push(a);
        }
        if (u > 0. && w < 0.) || (u < 0. && w > 0.) {
            out.push(a + (b - a) * (u / (u - w)));
        }
    }
    out
}

fn hull(bores: &[Bore]) -> Vec<usize> {
    let p = |i: usize| bores[i].at;
    let mut order = (0..bores.len()).collect::<Vec<_>>();
    order.sort_by(|&a, &b| {
        p(a).x
            .total_cmp(&p(b).x)
            .then_with(|| p(a).y.total_cmp(&p(b).y))
    });
    let chain = |ids: &[usize]| {
        let mut line = Vec::new();
        for &i in ids {
            while line.len() > 1 {
                let n = line.len();
                if side(p(line[n - 2]), p(line[n - 1]), p(i)) > 1e-8 {
                    break;
                }
                line.pop();
            }
            line.push(i);
        }
        line.pop();
        line
    };
    let mut result = chain(&order);
    order.reverse();
    result.extend(chain(&order));
    result
}

fn extent(poly: &[Pt]) -> (Pt, Pt) {
    let (mut lo, mut hi) = (poly[0], poly[0]);
    for &p in poly {
        lo.x = lo.x.min(p.x);
        hi.x = hi.x.max(p.x);
        lo.y = lo.y.min(p.y);
        hi.y = hi.y.max(p.y);
    }
    (lo, hi)
}

fn cap(mesh: &mut Vec<Facet>, ring: &[Pt], plane: Plane, rgb: [u8; 3], reverse: bool) {
    for w in ring[1..].windows(2) {
        let mut f = [ring[0], w[0], w[1]].map(|p| v(p, plane.at(p)));
        if reverse {
            f.swap(1, 2);
        }
        mesh.push(Facet { v: f, rgb });
    }
}

fn wall(mesh: &mut Vec<Facet>, a: Pt, b: Pt, top: Plane, base: Plane, rgb: [u8; 3]) {
    let [u, w] = [a, b].map(|p| v(p, top.at(p)));
    let [r, s] = [a, b].map(|p| v(p, base.at(p)));
    mesh.push(Facet { v: [u, r, s], rgb });
    mesh.push(Facet { v: [u, s, w], rgb });
}

// Nur Außenflächen zeichnen. Gleichartige benachbarte Zellen berühren
// einander an einer Kante mit entgegengesetzter Orientierung.
fn shell(cells: &[Cell], colors: &[(String, [u8; 3])]) -> Vec<Facet> {
    let key = |p: Pt| ((p.x * 1e7).round() as i64, (p.y * 1e7).round() as i64);
    let mut sides = BTreeMap::new();
    let mut mesh = Vec::new();
    for cell in cells {
        cap(
            &mut mesh,
            &cell.ring,
            cell.ground,
            colors[cell.layers[0].0].1,
            false,
        );
        let &(id, last) = cell.layers.last().unwrap();
        cap(&mut mesh, &cell.ring, last, colors[id].1, true);
        for (a, b) in edges(&cell.ring) {
            if key(a) != key(b) && sides.remove(&(key(b), key(a))).is_none() {
                sides.insert((key(a), key(b)), (a, b, cell));
            }
        }
    }
    for (a, b, cell) in sides.into_values() {
        let mut top = cell.ground;
        for &(id, base) in &cell.layers {
            wall(&mut mesh, a, b, top, base, colors[id].1);
            top = base;
        }
    }
    mesh
}

// Dreieck gleicher Schichtfolge mit jedem Bestandsdreieck schneiden.
fn zellen(
    xy: [Pt; 3],
    bands: &[(usize, Plane)],
    stock: &Terrain,
    stock_tin: &[[usize; 3]],
    cells: &mut Vec<Cell>,
) -> f64 {
    let mut area = 0.;
    for &tri in stock_tin {
        let pts = tri.map(|i| stock.points[i].p);
        let mut ring = xy.to_vec();
        for (a, b) in edges(&pts) {
            ring = clip(&ring, |p| side(a, b, p));
            if ring.len() < 3 {
                break;
            }
        }
        let size = platte::flaeche(&ring);
        if size <= 1e-10 {
            continue;
        }
        let ground = Plane::new(pts, tri.map(|i| stock.points[i].z));
        let (min, max) = extent(&ring);
        let layers = bands.iter().map(|&(id, d)| (id, ground.below(d))).collect();
        cells.push(Cell {
            ring,
            min,
            max,
            ground,
            layers,
        });
        area += size;
    }
    area
}

const BELASTET: &str = "Belastet";

impl Model {
    /// Körper unter einer Fläche zwischen zwei Tiefen unter Bestand.
    pub(super) fn zone(stock: &Terrain, ring: &[Pt], von: f64, bis: f64) -> R<Self> {
        let tin = stock.triangulate()?;
        let mut cells = vec![];
        let mut flaeche = 0.;
        for xy in platte::dreiecke(ring) {
            let eben = |d: f64| Plane::new(xy, [d; 3]);
            let mut bands = vec![(1, eben(bis))];
            if von > 0. {
                bands.insert(0, (0, eben(von)));
            }
            flaeche += zellen(xy, &bands, stock, &tin, &mut cells);
        }
        Ok(Self {
            mesh: vec![],
            info: String::new(),
            colors: vec![
                ("Darüber".into(), PALETTE[1]),
                (BELASTET.into(), PALETTE[3]),
            ],
            netz: vec![],
            flaeche,
            cells,
        })
    }
    pub(super) fn belastet(&self, pieces: &[([V; 3], [V; 3])]) -> R<f64> {
        let q = self.quantities(pieces)?;
        Ok(q.iter()
            .filter(|(s, _)| s == BELASTET)
            .map(|(_, m)| m)
            .sum())
    }
    pub(super) fn build(stock: &Terrain, bores: &[Bore]) -> R<Self> {
        let unknown = |reason: &str| {
            Ok(Self {
                mesh: vec![],
                cells: vec![],
                colors: vec![],
                netz: vec![],
                flaeche: 0.,
                info: format!("{reason} · Materialmengen unbekannt"),
            })
        };
        if bores.len() < 3 {
            return unknown("Mindestens drei Bohrungen erforderlich");
        }
        let limits = hull(bores);
        if limits.len() < 3 {
            return unknown("Bohrungen liegen auf einer Linie");
        }
        if bores
            .iter()
            .enumerate()
            .any(|(i, b)| bores[..i].iter().any(|prior| prior.at.dist(b.at) < 1e-5))
        {
            return unknown("Mehrere Profile am gleichen Ort");
        }
        let stock_tin = stock.triangulate()?;
        let net = Terrain {
            points: bores
                .iter()
                .enumerate()
                .map(|(i, b)| terrain::Node {
                    p: b.at,
                    code: format!("B{}", i + 1),
                    z: 0.,
                })
                .collect(),
            limits,
            ..Default::default()
        };
        let Ok(tin) = net.triangulate() else {
            return unknown("Bohrnetz nicht eindeutig");
        };
        let mut cells = Vec::new();
        let mut colors: Vec<(String, [u8; 3])> = Vec::new();
        let mut gaps = 0;
        let mut netz = Vec::new();
        let mut area = 0.;
        let plot = stock.plot();
        for ids in tin {
            let profiles = ids.map(|i| &bores[i]);
            let first = &profiles[0].layers;
            let same = profiles.iter().all(|b| {
                b.layers.len() == first.len()
                    && terrain::inside(b.at, &plot)
                    && first
                        .iter()
                        .zip(&b.layers)
                        .all(|((s, _), (name, _))| s.trim() == name.trim())
            });
            netz.push((ids, !first.is_empty() && same));
            if first.is_empty() || !same {
                gaps += 1;
                continue;
            }
            let xy = profiles.map(|b| b.at);
            let mut bands = Vec::new();
            for (j, (name, _)) in first.iter().enumerate() {
                let name = name.trim();
                let id = colors
                    .iter()
                    .position(|(s, _)| s == name)
                    .unwrap_or_else(|| {
                        let id = colors.len();
                        colors.push((name.to_owned(), PALETTE[id % PALETTE.len()]));
                        id
                    });
                let depth = profiles.map(|b| b.layers[j].1);
                if profiles.iter().any(|b| {
                    let z = b.layers[j].1;
                    !z.is_finite() || z <= if j == 0 { 0. } else { b.layers[j - 1].1 }
                }) {
                    return Err("Schichttiefen müssen im Bohrprofil zunehmen.".into());
                }
                bands.push((id, Plane::new(xy, depth)));
            }
            area += zellen(xy, &bands, stock, &stock_tin, &mut cells);
        }
        if cells.is_empty() {
            return Ok(Self {
                netz,
                ..unknown("Keine Fläche mit gleicher Schichtenfolge")?
            });
        }
        let mut info = format!("{area:.2} m² · Schichttiefen zwischen Bohrungen interpoliert");
        if gaps > 0 {
            info.push_str(&format!(" · {gaps} Profildreiecke ohne Zuordnung"));
        }
        let mesh = shell(&cells, &colors);
        Ok(Self {
            mesh,
            info,
            colors,
            netz,
            flaeche: area,
            cells,
        })
    }

    // Der Schnitt folgt X = konstant. Bei einem Schnitt entlang gemeinsamer
    // Kanten wird jedes Profil nur einmal gezeichnet.
    pub(super) fn section(&self, x: f64) -> Vec<Facet> {
        let mut mesh = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for cell in &self.cells {
            if x < cell.min.x || x > cell.max.x {
                continue;
            }
            let mut ys = Vec::new();
            for (a, b) in edges(&cell.ring) {
                if a.x == x {
                    ys.push(a.y);
                }
                if (a.x < x && b.x > x) || (a.x > x && b.x < x) {
                    ys.push(a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)));
                }
            }
            ys.sort_by(f64::total_cmp);
            if ys.len() < 2 {
                continue;
            }
            let [l, r] = [ys[0], ys[ys.len() - 1]];
            if r - l <= 1e-8 || !seen.insert(((l * 1e7).round() as i64, (r * 1e7).round() as i64)) {
                continue;
            }
            let mut top = cell.ground;
            for &(id, base) in &cell.layers {
                wall(
                    &mut mesh,
                    Pt::new(x, l),
                    Pt::new(x, r),
                    top,
                    base,
                    self.colors[id].1,
                );
                top = base;
            }
        }
        mesh
    }

    pub(super) fn quantities(&self, pieces: &[([V; 3], [V; 3])]) -> R<Vec<(String, f64)>> {
        let mut known = vec![0.; self.colors.len()];
        let mut total = 0.;
        let mut unknown = 0.;
        for &(upper, lower) in pieces {
            if (0..3).any(|i| {
                upper[i].iter().chain(&lower[i]).any(|x| !x.is_finite())
                    || (upper[i][0] - lower[i][0]).abs() > 1e-7
                    || (upper[i][1] - lower[i][1]).abs() > 1e-7
                    || lower[i][2] > upper[i][2] + 1e-7
            }) {
                return Err("Aushubprisma mit unplausibler Lage oder Höhe.".into());
            }
            let xy = upper.map(|p| Pt::new(p[0], p[1]));
            let area = side(xy[0], xy[1], xy[2]).abs() / 2.;
            if area <= 1e-12 {
                continue;
            }
            let volume = area
                * (0..3)
                    .map(|i| (upper[i][2] - lower[i][2]).max(0.))
                    .sum::<f64>()
                / 3.;
            total += volume;
            let (lo, hi) = extent(&xy);
            let top = Plane::new(xy, upper.map(|p| p[2]));
            let base = Plane::new(xy, lower.map(|p| p[2]));
            let mut classified = 0.;
            for cell in &self.cells {
                if hi.x <= cell.min.x
                    || lo.x >= cell.max.x
                    || hi.y <= cell.min.y
                    || lo.y >= cell.max.y
                {
                    continue;
                }
                let mut ring = xy.to_vec();
                for (a, b) in edges(&cell.ring) {
                    if a.dist(b) < 1e-12 {
                        continue;
                    }
                    ring = clip(&ring, |p| side(a, b, p));
                    if ring.len() < 3 {
                        break;
                    }
                }
                if ring.len() < 3 || platte::flaeche(&ring) < 1e-12 {
                    continue;
                }
                // Vertikale Länge oberhalb eines Horizonts H ist
                // max(OK - H, 0) - max(UK - H, 0). Differenz zweier
                // solcher Integrale liefert das Material zwischen ihnen.
                let above = |plane: Plane| {
                    positive(&ring, top.below(plane)) - positive(&ring, base.below(plane))
                };
                let mut prev = above(cell.ground);
                for &(id, horizon) in &cell.layers {
                    let next = above(horizon);
                    let amount = (next - prev).max(0.);
                    if !self.colors[id].0.eq_ignore_ascii_case(UNKNOWN) {
                        known[id] += amount;
                        classified += amount;
                    }
                    prev = next;
                }
            }
            if classified > volume + 1e-7 * volume.max(1.) {
                return Err("Schichtvolumen übersteigen die Teilmenge des Aushubs.".into());
            }
            unknown += (volume - classified).max(0.);
        }
        if !total.is_finite()
            || (known.iter().sum::<f64>() + unknown - total).abs() > 1e-7 * total.max(1.)
        {
            return Err("Schichtbilanz und Aushubvolumen stimmen nicht überein.".into());
        }
        let mut result = known
            .into_iter()
            .enumerate()
            .filter(|(_, q)| *q > 0.)
            .map(|(i, q)| (self.colors[i].0.clone(), q))
            .collect::<Vec<_>>();
        if unknown > 1e-9 || result.is_empty() {
            result.push((UNKNOWN.into(), unknown));
        }
        Ok(result)
    }
}

// Integral der positiven Hälfte einer affinen Funktion über einem konvexen
// Polygon. Nach Schnitt an der Nullgeraden ist die Dreiecksregel exakt.
fn positive(ring: &[Pt], plane: Plane) -> f64 {
    let part = clip(ring, |p| plane.at(p));
    if part.len() < 3 {
        return 0.;
    }
    let a = part[0];
    part[1..]
        .windows(2)
        .map(|w| {
            let [b, c] = [w[0], w[1]];
            side(a, b, c).abs() * (plane.at(a) + plane.at(b) + plane.at(c)).max(0.) / 6.
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stock() -> Terrain {
        Terrain::parse(
            "P;A;0;0;100\nP;B;10;0;100\nP;C;10;10;100\nP;D;0;10;100\nG;A;B;C;D",
            "Test".into(),
        )
        .unwrap()
    }
    fn bore(x: f64, y: f64) -> Bore {
        Bore {
            at: Pt::new(x, y),
            source: "Prüffall".into(),
            date: "2026-12-14".into(),
            layers: vec![("Kies".into(), 1.), ("Ton".into(), 3.)],
            water: None,
            mehr: Default::default(),
        }
    }
    fn prism(z: f64, base: f64) -> ([V; 3], [V; 3]) {
        let face = |h| [[0., 0., h], [10., 0., h], [0., 10., h]];
        (face(z), face(base))
    }
    fn amount(q: &[(String, f64)], name: &str) -> f64 {
        q.iter().filter(|(s, _)| s == name).map(|(_, v)| v).sum()
    }
    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-7,
            "{actual} statt {expected}"
        );
    }
    #[test]
    fn hanghaus_boden_huelle_und_erkundungstiefe() {
        let b = [bore(0., 0.), bore(5., 0.), bore(0., 5.)];
        let m = Model::build(&stock(), &b).unwrap();
        assert!(!m.mesh.is_empty());
        assert!(!m.section(2.).is_empty());
        assert!(m.section(7.).is_empty());
        let q = m.quantities(&[prism(101., 96.)]).unwrap();
        close(amount(&q, "Kies"), 12.5);
        close(amount(&q, "Ton"), 25.);
        close(amount(&q, UNKNOWN), 212.5);
    }
    #[test]
    fn hanghaus_boden_geneigter_horizont_und_bauphasen() {
        let mut b = [bore(0., 0.), bore(10., 0.), bore(0., 10.)];
        b[1].layers[0].1 = 2.;
        let m = Model::build(&stock(), &b).unwrap();
        // Tiefe 1+x/10. Im Bereich x>5 liegt die Horizonttiefe unter
        // der ersten Sohle. Rest-Kies bildet einen Keil von 12,5 * 0,5/3 m³.
        let first = m.quantities(&[prism(100., 98.5)]).unwrap();
        let second = m.quantities(&[prism(98.5, 97.)]).unwrap();
        close(amount(&second, "Kies"), 12.5 * 0.5 / 3.);
        close(
            amount(&first, "Kies") + amount(&second, "Kies"),
            50. * 4. / 3.,
        );
        close(
            amount(&first, "Ton") + amount(&second, "Ton"),
            50. * 5. / 3.,
        );
        close(amount(&second, UNKNOWN), 0.);
    }
    #[test]
    fn hanghaus_boden_nur_kompatible_profile() {
        let mut b = [bore(0., 0.), bore(5., 0.), bore(10., 0.)];
        for count in 0..=3 {
            let m = Model::build(&stock(), &b[..count]).unwrap();
            assert!(m.mesh.is_empty());
            close(
                amount(&m.quantities(&[prism(100., 99.)]).unwrap(), UNKNOWN),
                50.,
            );
        }
        b[2] = bore(0., 10.);
        b[2].layers[1].0 = "Sand".into();
        let m = Model::build(&stock(), &b).unwrap();
        assert!(m.mesh.is_empty());
        assert!(m.quantities(&[prism(97., 100.)]).is_err());
    }
    #[test]
    fn hanghaus_boden_folgt_dem_bestand() {
        let mut t = stock();
        t.points.push(terrain::Node {
            p: Pt::new(5., 5.),
            z: 103.,
            code: "Gipfel".into(),
        });
        let b = [bore(0., 0.), bore(10., 0.), bore(0., 10.), bore(10., 10.)];
        let m = Model::build(&t, &b).unwrap();
        let q = m.quantities(&[prism(103., 100.)]).unwrap();
        // Pyramide, halbe Grundfläche 50 m² und Höhe 3 m.
        close(amount(&q, "Kies") + amount(&q, "Ton"), 50.);
        close(amount(&q, UNKNOWN), 100.);
    }
}
