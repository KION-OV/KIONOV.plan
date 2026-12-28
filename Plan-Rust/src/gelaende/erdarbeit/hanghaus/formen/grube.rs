//! Stufenweiser Aushub über einer stückweise linearen Oberfläche.
//! Die Sohle besteht aus Dreiecken. Jede Kante liefert einen geneigten
//! Streifen. Bei einspringenden Ecken zählt jeweils die tiefere Fläche.
//!
//! LAND-07 · Verbaute Kanten stehen senkrecht. Nach dem Aushub einer Phase
//! folgt ihre Hinterfüllung. Jede Kachel kennt dafür neben der Oberfläche den
//! gewachsenen Boden darunter und das Endgelände darüber.
use super::*;
use baugrube::Art;
mod stufen;
use stufen::{merken, Linie};

pub(super) struct Step {
    pub phase: u8,
    pub mesh: Vec<Facet>,
    pub volume: f64,
    /// Davon wieder ausgehobene Hinterfüllung.
    pub rueck: f64,
    /// Hinterfüllung in dieser Phase, nach dem Aushub.
    pub fuellung: f64,
    // Gewachsener Boden. Die beiden Höhen liegen paarweise auf denselben
    // XY-Koordinaten.
    pub pieces: Vec<([V; 3], [V; 3])>,
}

pub(super) struct Cut {
    pub mesh: Vec<Facet>,
    pub volume: f64,
    pub floor: f64,
    pub extent: f64,
    pub volumes: Vec<f64>,
    /// Je Grube die Verbaufläche gegen das Endgelände und die Hinterfüllung.
    pub verbau: Vec<f64>,
    pub gefuellt: Vec<f64>,
    pub steps: Vec<Step>,
}

const LIMIT: usize = 100_000;
const BUSY: &str = "Grubenschnitt zu aufwendig. Konturen oder Bauphasen vereinfachen.";
const UNTER: &str = "Der Aushub greift unter ein bereits errichtetes Bauwerk. Sohle oder Bauphase ändern, eine Unterfangung gehört ins Tragwerk.";
type Tri = [V; 3];
/// X, Y, Oberfläche, gewachsener Boden, Endgelände
type W = [f64; 5];

fn area<const N: usize>([a, b, c]: [[f64; N]; 3]) -> f64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn xy<const N: usize>(p: [f64; N]) -> Pt {
    Pt::new(p[0], p[1])
}

#[derive(Clone, Copy, PartialEq)]
enum SurfaceType {
    Ground,
    Floor,
    Slope(usize),
    Fill,
}
#[derive(Clone, Copy)]
struct Tile {
    v: [W; 3],
    face: SurfaceType,
    /// Hier steht seit der Hinterfüllung ein Bauwerk.
    haus: bool,
}
impl Tile {
    fn facet(self) -> Facet {
        let rgb = match self.face {
            _ if self.haus => [214, 211, 203],
            SurfaceType::Fill => [201, 189, 150],
            SurfaceType::Ground => [161, 193, 157],
            SurfaceType::Floor => [226, 192, 145],
            SurfaceType::Slope(i) => [
                [187, 131, 84],
                [190, 140, 100],
                [168, 117, 78],
                [211, 161, 110],
            ][i % 4],
        };
        Facet {
            v: self.v.map(|p| [p[0], p[1], p[2]]),
            rgb,
        }
    }
}
fn triangles(poly: &[W]) -> impl Iterator<Item = [W; 3]> + '_ {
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
    fn margins(&self, p: W, low: f64, run: f64) -> [f64; 4] {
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
fn split(poly: &[W], distance: impl Fn(W) -> f64) -> (Vec<W>, Vec<W>) {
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
// Liegt alles auf einer Seite, bleibt das Polygon ganz. Auch bei Abstand null
// zählt jede Fläche nur einmal.
fn halbieren(poly: Vec<W>, distance: impl Fn(W) -> f64) -> (Vec<W>, Vec<W>) {
    if poly.iter().all(|&p| distance(p) >= -1e-9) {
        (poly, vec![])
    } else if poly.iter().all(|&p| distance(p) <= 1e-9) {
        (vec![], poly)
    } else {
        split(&poly, distance)
    }
}
// Teil der Kachel mit durchweg positiven Abständen. Der Rest geht
// unverändert weiter. Ein reiner Kontakt zerteilt das Netz nicht.
fn innen(tile: &Tile, margins: impl Fn(W) -> [f64; 4], next: &mut Vec<Tile>) -> Option<Vec<W>> {
    let at = tile.v.map(&margins);
    if (0..4).any(|k| at.iter().all(|d| d[k] <= 1e-10)) {
        next.push(*tile);
        return None;
    }
    let mark = next.len();
    let mut inside = tile.v.to_vec();
    for k in 0..4 {
        if at.iter().all(|d| d[k] >= 0.) {
            continue;
        }
        let (kept, rest) = split(&inside, |p| margins(p)[k]);
        next.extend(triangles(&rest).map(|v| Tile { v, ..*tile }));
        inside = kept;
        if inside.len() < 3 {
            break;
        }
    }
    if triangles(&inside).next().is_none() {
        next.truncate(mark);
        next.push(*tile);
        return None;
    }
    Some(inside)
}

struct Cutter {
    patches: Vec<Patch>,
    /// Senkrechte Flanken
    linien: Vec<Linie>,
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
        self.bau_pruefen(&ring, low)?;
        let mut art = (0..n).map(|k| self.senkrecht(k)).collect::<Vec<_>>();
        let signed = ring
            .windows(2)
            .map(|e| cross(e[0] - ring[0], e[1] - ring[0]))
            .sum::<f64>();
        if signed < 0. {
            ring.reverse();
            art = (0..n).map(|k| art[(2 * n - 2 - k) % n]).collect();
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
        // Neben einer senkrechten Kante endet die Böschung rechtwinklig oder
        // in der Verlängerung dieser Kante.
        let ende = |ecke: usize, nachbar: usize| {
            if art[nachbar].is_none() {
                return miter(ecke);
            }
            let (u, v) = (dirs[(ecke + n - 1) % n], dirs[ecke]);
            let (s, c) = (cross(u, v), u.x * v.x + u.y * v.y);
            if s <= 1e-9 {
                0.
            } else {
                (-c / s).max(0.)
            }
        };
        let mut linien = Vec::new();
        for i in 0..n {
            let j = (i + 1) % n;
            let vor = (i + n - 1) % n;
            if let Some(a) = art[i] {
                merken(&mut linien, Linie::neu(ring[i], dirs[i], a));
                continue;
            }
            for (ecke, nachbar) in [(i, vor), (j, j)] {
                if let Some(a) = art[nachbar] {
                    let quer = Pt::new(dirs[i].y, -dirs[i].x);
                    merken(&mut linien, Linie::neu(ring[ecke], quer, a));
                }
            }
            let (left, right) = (ende(i, vor), ende(j, j));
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
            linien,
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
    rueck: f64,
}

impl Cutter {
    fn carve(&self, t: &Terrain, mesh: &[Tile], budget: &mut usize) -> R<ResultMesh> {
        let mut tiles = mesh.to_vec();
        let mut pieces = Vec::new();
        let mut volume = 0.;
        let mut rueck = 0.;
        let expected = t.net_area();
        let holes = t.hole_rings();
        for patch in &self.patches {
            *budget = budget.checked_sub(tiles.len()).ok_or(BUSY)?;
            let mut next = Vec::with_capacity(tiles.len());
            let margins = |p: W| patch.margins(p, self.low, self.run);
            for tile in tiles {
                if next.len() > LIMIT || pieces.len() > LIMIT {
                    return Err(BUSY.into());
                }
                let Some(inside) = innen(&tile, margins, &mut next) else {
                    continue;
                };
                if tile.haus {
                    return Err(UNTER.into());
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
                let unten = |p: W| p[2] - margins(p)[3].max(0.);
                // Über gewachsenem Boden kann Hinterfüllung einer früheren
                // Phase liegen. Sie zählt getrennt.
                let (boden, nur) = if inside.iter().all(|p| p[2] - p[3] <= 1e-9) {
                    (inside, vec![])
                } else {
                    halbieren(inside, |p| p[3] - unten(p))
                };
                for (teil, gewachsen) in [(boden, true), (nur, false)] {
                    for top in triangles(&teil) {
                        let tief = top.map(unten);
                        let oben: [f64; 3] = std::array::from_fn(|i| {
                            if gewachsen {
                                top[i][2].min(top[i][3]).max(tief[i])
                            } else {
                                tief[i]
                            }
                        });
                        let menge = |hoch: [f64; 3]| area(top) * hoch.iter().sum::<f64>() / 3.;
                        let alt = menge(std::array::from_fn(|i| top[i][2] - oben[i]));
                        volume += menge(std::array::from_fn(|i| oben[i] - tief[i])) + alt;
                        rueck += alt;
                        if gewachsen {
                            pieces.push((
                                std::array::from_fn(|i| [top[i][0], top[i][1], oben[i]]),
                                std::array::from_fn(|i| [top[i][0], top[i][1], tief[i]]),
                            ));
                        }
                        next.push(Tile {
                            v: std::array::from_fn(|i| {
                                let [x, y, _, grund, ziel] = top[i];
                                let grund = if gewachsen { tief[i] } else { grund };
                                [x, y, tief[i], grund, ziel]
                            }),
                            face: patch.face(),
                            haus: false,
                        });
                    }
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
            rueck,
        })
    }
    /// Verfüllt den Aushubbereich bis zum Endgelände oder bis zu einer Höhe.
    /// Der Grundriss des Bauwerks bleibt frei.
    fn fuellen(
        &self,
        haus: &[[Pt; 3]],
        hoehe: Option<f64>,
        mesh: &[Tile],
        budget: &mut usize,
    ) -> R<(Vec<Tile>, f64)> {
        let mut tiles = mesh.to_vec();
        for &[a, b, c] in haus {
            *budget = budget.checked_sub(tiles.len()).ok_or(BUSY)?;
            let mut next = Vec::with_capacity(tiles.len());
            let rand = |p: W| {
                let q = xy(p);
                [
                    cross(b - a, q - a),
                    cross(c - b, q - b),
                    cross(a - c, q - c),
                    1.,
                ]
            };
            for tile in tiles {
                if tile.haus {
                    next.push(tile);
                } else if let Some(poly) = innen(&tile, rand, &mut next) {
                    next.extend(triangles(&poly).map(|v| Tile {
                        v,
                        haus: true,
                        ..tile
                    }));
                }
            }
            tiles = next;
        }
        let mut volumen = 0.;
        for patch in &self.patches {
            *budget = budget.checked_sub(tiles.len()).ok_or(BUSY)?;
            let mut next = Vec::with_capacity(tiles.len());
            let bereich = |p: W| {
                let oben = [p[0], p[1], p[4], p[4], p[4]];
                patch.margins(oben, self.low, self.run)
            };
            for tile in tiles {
                if next.len() > LIMIT {
                    return Err(BUSY.into());
                }
                if tile.haus {
                    next.push(tile);
                    continue;
                }
                let Some(poly) = innen(&tile, bereich, &mut next) else {
                    continue;
                };
                let (frei, gekappt) = match hoehe {
                    Some(h) => halbieren(poly, |p| h - p[4]),
                    None => (poly, vec![]),
                };
                for (teil, grenze) in [(frei, None), (gekappt, hoehe)] {
                    let ziel = |p: W| grenze.unwrap_or(p[4]);
                    let (heben, bleibt) = halbieren(teil, |p| ziel(p) - p[2]);
                    next.extend(triangles(&bleibt).map(|v| Tile { v, ..tile }));
                    for v in triangles(&heben) {
                        let hub = v.map(|p| (ziel(p) - p[2]).max(0.));
                        if hub.iter().all(|h| *h <= 1e-9) {
                            next.push(Tile { v, ..tile });
                            continue;
                        }
                        volumen += area(v) * hub.iter().sum::<f64>() / 3.;
                        next.push(Tile {
                            v: v.map(|p| [p[0], p[1], ziel(p).max(p[2]), p[3], p[4]]),
                            face: SurfaceType::Fill,
                            haus: false,
                        });
                    }
                }
            }
            tiles = next;
        }
        Ok((tiles, volumen))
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
    // Je Phase zuerst der Aushub, danach die Hinterfüllung.
    let mut order = BTreeMap::<u8, [Vec<usize>; 2]>::new();
    for (i, pit) in pits.iter().enumerate() {
        order.entry(pit.phase).or_default()[0].push(i);
        if let Some(f) = pit.fuellung() {
            order.entry(f.phase).or_default()[1].push(i);
        }
    }
    let original = tin
        .iter()
        .map(|&tri| Tile {
            v: t.xyz(tri).map(|[x, y, z]| [x, y, z, z, z]),
            face: SurfaceType::Ground,
            haus: false,
        })
        .collect::<Vec<_>>();
    let mut tiles = original.clone();
    let mut steps = Vec::new();
    let mut volumes = vec![0.; pits.len()];
    let mut verbau = vec![0.; pits.len()];
    let mut gefuellt = vec![0.; pits.len()];
    let mut linien = Vec::new();
    let mut budget = 2_000_000;
    let mut retained = 0;
    for (phase, [indices, fuellen]) in order {
        let start = tiles.clone();
        let mut step = Step {
            phase,
            mesh: vec![],
            volume: 0.,
            rueck: 0.,
            fuellung: 0.,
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
            for l in &cutter.linien {
                if l.verbau {
                    verbau[i] += l.stufen(&check.tiles).0;
                }
                merken(&mut linien, *l);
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
            step.rueck += change.rueck;
            retained += change.pieces.len();
            if retained > 2 * LIMIT {
                return Err(BUSY.into());
            }
            step.pieces.extend(change.pieces);
            tiles = change.tiles;
        }
        for i in fuellen {
            let label = |e: String| format!("Grube {} · Hinterfüllung · {e}", i + 1);
            let cutter = pits[i].cutter(t, datum).map_err(label)?;
            let haus = pits[i].bauwerk();
            let dreiecke = if haus.is_empty() {
                vec![]
            } else {
                platte::dreiecke(haus)
            };
            let hoehe = pits[i].fuellung().and_then(|f| f.bis);
            let (neu, menge) = cutter
                .fuellen(&dreiecke, hoehe, &tiles, &mut budget)
                .map_err(label)?;
            for (&a, &b) in haus.iter().zip(haus.iter().cycle().skip(1)) {
                let dir = (b - a) * (1. / a.dist(b));
                merken(&mut linien, Linie::neu(a, dir, Art::Bauwerk));
            }
            gefuellt[i] = menge;
            step.fuellung += menge;
            tiles = neu;
        }
        retained += tiles.len();
        if retained > 2 * LIMIT {
            return Err(BUSY.into());
        }
        step.mesh = tiles.iter().map(|x| x.facet()).collect();
        for l in &linien {
            step.mesh.extend(l.stufen(&tiles).1);
        }
        steps.push(step);
    }
    Ok(Some(Cut {
        mesh: steps.last().map(|s| s.mesh.clone()).unwrap_or_default(),
        volume: volumes.iter().sum(),
        floor: measure(&tiles, |k| k == SurfaceType::Floor),
        extent: measure(&tiles, |k| k != SurfaceType::Ground),
        volumes,
        verbau,
        gefuellt,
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
