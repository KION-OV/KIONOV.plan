//! Stufenweiser Aushub über einer stückweise linearen Oberfläche.
//! Die Sohle besteht aus Dreiecken. Jede Kante liefert einen geneigten
//! Streifen. Bei einspringenden Ecken zählt jeweils die tiefere Fläche.
use super::*;

pub(super) struct Step {
    pub phase: u8,
    pub mesh: Vec<Facet>,
    pub volume: f64,
    // Die beiden Höhen liegen paarweise auf denselben XY-Koordinaten.
    pub pieces: Vec<([V; 3], [V; 3])>,
}

pub(super) struct Cut {
    pub mesh: Vec<Facet>,
    pub volume: f64,
    pub floor: f64,
    pub extent: f64,
    pub volumes: Vec<f64>,
    pub steps: Vec<Step>,
}

const LIMIT: usize = 100_000;
const BUSY: &str = "Grubenschnitt zu aufwendig. Konturen oder Bauphasen vereinfachen.";
type Tri = [V; 3];

fn area([a, b, c]: Tri) -> f64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn xy(p: V) -> Pt {
    Pt::new(p[0], p[1])
}

#[derive(Clone, Copy, PartialEq)]
enum SurfaceType {
    Ground,
    Floor,
    Slope(usize),
}
#[derive(Clone, Copy)]
struct Tile {
    v: Tri,
    face: SurfaceType,
}
impl Tile {
    fn facet(self) -> Facet {
        let rgb = match self.face {
            SurfaceType::Ground => [161, 193, 157],
            SurfaceType::Floor => [226, 192, 145],
            SurfaceType::Slope(i) => [
                [187, 131, 84],
                [190, 140, 100],
                [168, 117, 78],
                [211, 161, 110],
            ][i % 4],
        };
        Facet { v: self.v, rgb }
    }
}
fn triangles(poly: &[V]) -> impl Iterator<Item = Tri> + '_ {
    poly.windows(3)
        .map(|w| [poly[0], w[1], w[2]])
        .filter(|&t| area(t) > 1e-10)
}

// Jede Teilfläche wird durch drei vertikale Schnitte und ihre Ebene
// beschrieben. Alle Prüfungen nutzen lokale Differenzen in Metern.
enum Patch {
    Floor([Pt; 3]),
    Slope {
        a: Pt,
        b: Pt,
        dir: Pt,
        left: f64,
        right: f64,
        index: usize,
    },
}
impl Patch {
    fn margins(&self, p: V, low: f64, run: f64) -> [f64; 4] {
        match *self {
            Self::Floor([a, b, c]) => {
                let q = xy(p);
                [
                    cross(b - a, q - a),
                    cross(c - b, q - b),
                    cross(a - c, q - c),
                    p[2] - low,
                ]
            }
            Self::Slope {
                a,
                b,
                dir,
                left,
                right,
                ..
            } => {
                let s = xy(p) - a;
                let end = b - xy(p);
                let d = cross(s, dir);
                [
                    d,
                    s.x * dir.x + s.y * dir.y + left * d,
                    end.x * dir.x + end.y * dir.y + right * d,
                    p[2] - low - d / run,
                ]
            }
        }
    }
    fn face(&self) -> SurfaceType {
        match *self {
            Self::Floor(_) => SurfaceType::Floor,
            Self::Slope { index, .. } => SurfaceType::Slope(index),
        }
    }
}

// Die beiden Hälften teilen sich ihre Schnittpunkte exakt.
fn split(poly: &[V], distance: impl Fn(V) -> f64) -> (Vec<V>, Vec<V>) {
    let mut positive = Vec::new();
    let mut negative = Vec::new();
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (s, t) = (distance(a), distance(b));
        if s >= 0. {
            positive.push(a)
        }
        if s <= 0. {
            negative.push(a)
        }
        if s * t < 0. {
            let p = std::array::from_fn(|i| a[i] + s / (s - t) * (b[i] - a[i]));
            positive.push(p);
            negative.push(p);
        }
    }
    (positive, negative)
}

struct Cutter {
    patches: Vec<Patch>,
    low: f64,
    run: f64,
    floor: f64,
}
impl Pit {
    #[cfg(test)]
    pub(super) fn build(&self, t: &Terrain, tin: &[[usize; 3]], datum: f64) -> R<Cut> {
        group(std::slice::from_ref(self), t, tin, datum)?.ok_or_else(|| "Keine Baugrube.".into())
    }
    fn cutter(&self, t: &Terrain, datum: f64) -> R<Cutter> {
        let low = self.floor(datum);
        if !(-1e5..=1e5).contains(&low)
            || !(0.1..=10.).contains(&self.depth)
            || !(0.1..=4.).contains(&self.run)
            || !(1..=16).contains(&self.phase)
            || (self.outline.is_empty()
                && (!(0.25..=24.).contains(&self.width) || !(0.25..=24.).contains(&self.length)))
        {
            return Err("Phase, Tiefe, Größe und Flanken der Baugrube prüfen.".into());
        }
        let mut ring = self.ring();
        let n = ring.len();
        if !(3..=64).contains(&n) {
            return Err("Für die Sohle 3 bis 64 Eckpunkte setzen.".into());
        }
        platte::pruefe(&ring).map_err(|e| format!("Sohlkontur · {e}"))?;
        let floor = platte::flaeche(&ring);
        if floor < 1e-5 || !terrain::enclosed(&ring, &t.plot()) {
            return Err("Die Sohle ist zu klein oder liegt außerhalb des Grundstücks.".into());
        }
        let signed = ring
            .windows(2)
            .map(|e| cross(e[0] - ring[0], e[1] - ring[0]))
            .sum::<f64>();
        if signed < 0. {
            ring.reverse()
        }
        let mut patches = platte::dreiecke(&ring)
            .into_iter()
            .map(Patch::Floor)
            .collect::<Vec<_>>();
        if patches.len() != n - 2 {
            return Err("Die Sohle lässt sich nicht zerlegen.".into());
        }
        // Gehrung am konvexen Eck. Am einspringenden Eck schneiden sich
        // die Streifen von selbst und werden nacheinander abgetragen.
        let mut dirs = Vec::with_capacity(n);
        for i in 0..n {
            let a = ring[i];
            let b = ring[(i + 1) % n];
            let len = a.dist(b);
            if len < 0.001 {
                return Err("Sohlkante kürzer als 1 mm.".into());
            }
            dirs.push((b - a) * (1. / len));
        }
        let miter = |i: usize| {
            let (u, v) = (dirs[(i + n - 1) % n], dirs[i]);
            let (s, c) = (cross(u, v), u.x * v.x + u.y * v.y);
            if s <= 0. {
                0.
            } else if c >= 0. {
                s / (1. + c)
            } else {
                (1. - c) / s
            }
        };
        for i in 0..n {
            let j = (i + 1) % n;
            let (left, right) = (miter(i), miter(j));
            if left > 1e5 || right > 1e5 {
                return Err("Die Ecke der Baugrube ist zu spitz.".into());
            }
            patches.push(Patch::Slope {
                a: ring[i],
                b: ring[j],
                dir: dirs[i],
                left,
                right,
                index: i,
            });
        }
        Ok(Cutter {
            patches,
            low,
            run: self.run,
            floor,
        })
    }
}

struct ResultMesh {
    tiles: Vec<Tile>,
    pieces: Vec<(Tri, Tri)>,
    volume: f64,
}

impl Cutter {
    fn carve(&self, t: &Terrain, mesh: &[Tile], budget: &mut usize) -> R<ResultMesh> {
        let mut tiles = mesh.to_vec();
        let mut pieces = Vec::new();
        let mut volume = 0.;
        let expected = t.net_area();
        let holes = t.hole_rings();
        for patch in &self.patches {
            *budget = budget.checked_sub(tiles.len()).ok_or(BUSY)?;
            let mut next = Vec::with_capacity(tiles.len());
            let margins = |p| patch.margins(p, self.low, self.run);
            for tile in tiles {
                if next.len() > LIMIT || pieces.len() > LIMIT {
                    return Err(BUSY.into());
                }
                let at = tile.v.map(margins);
                if (0..4).any(|k| at.iter().all(|d| d[k] <= 1e-10)) {
                    next.push(tile);
                    continue;
                }
                let mark = next.len();
                let mut inside = tile.v.to_vec();
                for k in 0..4 {
                    if at.iter().all(|d| d[k] >= 0.) {
                        continue;
                    }
                    let (kept, rest) = split(&inside, |p| margins(p)[k]);
                    next.extend(triangles(&rest).map(|v| Tile { v, face: tile.face }));
                    inside = kept;
                    if inside.len() < 3 {
                        break;
                    }
                }
                // Ein reiner Kontakt zerteilt das Netz nicht.
                if triangles(&inside).next().is_none() {
                    next.truncate(mark);
                    next.push(tile);
                    continue;
                }
                if inside.iter().any(|&p| boundary(t, xy(p))) {
                    return Err("Baugrube schneidet die Grundstücksgrenze. Sohle verschieben oder Flanken ändern.".into());
                }
                if inside
                    .iter()
                    .any(|&p| holes.iter().any(|h| terrain::on_ring(xy(p), h)))
                {
                    return Err("Baugrube schneidet eine Aussparung im Gelände. Abstand halten oder die Aussparung entfernen.".into());
                }
                for top in triangles(&inside) {
                    let depth = top.map(|p| margins(p)[3].max(0.));
                    let bottom =
                        std::array::from_fn(|i| [top[i][0], top[i][1], top[i][2] - depth[i]]);
                    volume += area(top) * depth.iter().sum::<f64>() / 3.;
                    pieces.push((top, bottom));
                    next.push(Tile {
                        v: bottom,
                        face: patch.face(),
                    });
                }
            }
            tiles = next;
        }
        let total = tiles.iter().map(|x| area(x.v)).sum::<f64>();
        if (total - expected).abs() > 1e-5 || !volume.is_finite() {
            return Err("Grubenschnitt nicht geschlossen. Eingaben prüfen.".into());
        }
        Ok(ResultMesh {
            tiles,
            pieces,
            volume,
        })
    }
}
fn measure(tiles: &[Tile], test: impl Fn(SurfaceType) -> bool) -> f64 {
    tiles
        .iter()
        .filter(|x| test(x.face))
        .map(|x| area(x.v))
        .sum()
}

pub(super) fn group(pits: &[Pit], t: &Terrain, tin: &[[usize; 3]], datum: f64) -> R<Option<Cut>> {
    if pits.is_empty() {
        return Ok(None);
    }
    if pits.len() > 16 {
        return Err("Höchstens 16 Baugruben je Studie.".into());
    }
    let mut order = std::collections::BTreeMap::<u8, Vec<usize>>::new();
    for (i, pit) in pits.iter().enumerate() {
        order.entry(pit.phase).or_default().push(i)
    }
    let original = tin
        .iter()
        .map(|&tri| Tile {
            v: t.xyz(tri),
            face: SurfaceType::Ground,
        })
        .collect::<Vec<_>>();
    let mut tiles = original.clone();
    let mut steps = Vec::new();
    let mut volumes = vec![0.; pits.len()];
    let mut budget = 2_000_000;
    let mut retained = 0;
    for (phase, indices) in order {
        let start = tiles.clone();
        let mut step = Step {
            phase,
            mesh: vec![],
            volume: 0.,
            pieces: vec![],
        };
        for (j, i) in indices.into_iter().enumerate() {
            let label = |e: String| format!("Grube {} · Phase {phase} · {e}", i + 1);
            let cutter = pits[i].cutter(t, datum).map_err(label)?;
            // Gegen das Ausgangsgelände muss die Sohle vollständig im
            // Boden liegen. Eine Vorphase darf Teile schon entfernt haben.
            let check = cutter.carve(t, &original, &mut budget).map_err(label)?;
            if (measure(&check.tiles, |k| k == SurfaceType::Floor) - cutter.floor).abs() > 1e-5 {
                return Err(label(
                    "Die Sohle liegt teilweise über dem Gelände. Tiefe oder Lage korrigieren."
                        .into(),
                ));
            }
            let change = if j == 0 && steps.is_empty() {
                check
            } else {
                let next = cutter.carve(t, &tiles, &mut budget).map_err(label)?;
                if j > 0 {
                    let alone = if steps.is_empty() {
                        check.volume
                    } else {
                        cutter.carve(t, &start, &mut budget).map_err(label)?.volume
                    };
                    if (alone - next.volume).abs() > 1e-6 {
                        return Err(label("Überlappung in derselben Phase. Gruben trennen oder zeitlich staffeln.".into()));
                    }
                }
                next
            };
            volumes[i] = change.volume;
            step.volume += change.volume;
            retained += change.pieces.len();
            if retained > 2 * LIMIT {
                return Err(BUSY.into());
            }
            step.pieces.extend(change.pieces);
            tiles = change.tiles;
        }
        retained += tiles.len();
        if retained > 2 * LIMIT {
            return Err(BUSY.into());
        }
        step.mesh = tiles.iter().map(|x| x.facet()).collect();
        steps.push(step);
    }
    Ok(Some(Cut {
        mesh: tiles.iter().map(|x| x.facet()).collect(),
        volume: volumes.iter().sum(),
        floor: measure(&tiles, |k| k == SurfaceType::Floor),
        extent: measure(&tiles, |k| k != SurfaceType::Ground),
        volumes,
        steps,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field() -> Terrain {
        Terrain::parse(
            "P;A;-10;-10;640\nP;B;20;-10;640\nP;C;20;20;640\nP;D;-10;20;640\nG;A;B;C;D",
            "Flaches Gelände".into(),
        )
        .unwrap()
    }
    fn pit() -> Pit {
        Pit {
            center: Pt::new(0., 2.),
            width: 8.,
            length: 6.,
            depth: 2.,
            run: 0.5,
            ..Pit::default()
        }
    }
    fn cut(pits: &[Pit]) -> R<Cut> {
        let t = field();
        group(pits, &t, &t.triangulate()?, 640.)?.ok_or_else(|| "Keine Grube".into())
    }
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} statt {b}")
    }
    #[test]
    fn hanghaus_konkave_sohle_beide_umlaufrichtungen() {
        let mut p = pit();
        p.outline = [(0., 0.), (4., 0.), (4., 2.), (2., 2.), (2., 4.), (0., 4.)]
            .map(|(x, y)| Pt::new(x, y))
            .to_vec();
        // L-Grundriss. In Höhe z über Sohle gilt A(z) = (4 + z)² − 4.
        for _ in 0..2 {
            let c = cut(std::slice::from_ref(&p)).unwrap();
            close(c.floor, 12.);
            close(c.extent, 32.);
            close(c.volume, 24. + 16. + 8. / 3.);
            p.outline.reverse();
        }
        p.outline.swap(0, 3);
        assert!(cut(&[p]).is_err());
    }
    #[test]
    fn hanghaus_schiefe_grubenkante() {
        // 3-4-5-Dreieck mit Inkreisradius 1. Parallele Schnitte haben
        // Fläche 6 · (1 + z/2)² bis zur Höhe 2.
        let p = Pit {
            outline: vec![Pt::new(1., 1.), Pt::new(4., 1.), Pt::new(1., 5.)],
            ..pit()
        };
        let c = cut(&[p]).unwrap();
        close(c.floor, 6.);
        close(c.extent, 24.);
        close(c.volume, 28.);
    }
    #[test]
    fn hanghaus_phasen_ueberlappender_aushub() {
        let first = pit();
        let mut later = Pit {
            center: Pt::new(9., 2.),
            ..pit()
        };
        assert!(cut(&[first.clone(), later.clone()]).is_err());
        later.phase = 3;
        let c = cut(&[later, first]).unwrap();
        // Überlappung für 1 ≤ z ≤ 2. Integral (z−1)(6+z) dz = 23/6.
        let full = 124. + 8. / 3.;
        close(c.volumes[1], full);
        close(c.volumes[0], full - 23. / 6.);
        close(c.volume, 249.5);
        close(c.floor, 96.);
        close(c.extent, 152.);
        assert_eq!(c.steps.len(), 2);
        assert_eq!(c.steps[0].phase, 1);
        assert_eq!(c.steps[1].phase, 3);
        let mut sum = 0.;
        for phase in &c.steps {
            let mut inc = 0.;
            for (top, bottom) in &phase.pieces {
                for i in 0..3 {
                    assert_eq!(xy(top[i]), xy(bottom[i]));
                    assert!(top[i][2] >= bottom[i][2]);
                }
                inc += area(*top) * (0..3).map(|i| top[i][2] - bottom[i][2]).sum::<f64>() / 3.;
            }
            close(inc, phase.volume);
            sum += inc;
            let total = phase
                .mesh
                .iter()
                .map(|f| area(f.v) * f.v.iter().map(|p| 640. - p[2]).sum::<f64>() / 3.)
                .sum::<f64>();
            close(sum, total);
        }
        close(sum, c.volume);
    }
    #[test]
    fn hanghaus_tieferaushub_und_leere_folgephase() {
        let a = Pit { depth: 1., ..pit() };
        let b = Pit { phase: 2, ..pit() };
        let c = Pit { phase: 3, ..pit() };
        let q = cut(&[a, b, c]).unwrap();
        close(q.volumes[0], 48. + 7. + 1. / 3.);
        close(q.volume, 124. + 8. / 3.);
        close(q.volumes[2], 0.);
        assert!(q.steps[2].pieces.is_empty());
    }
}
