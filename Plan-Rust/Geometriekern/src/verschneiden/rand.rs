//! Gemeinsame Punktindizes an echten Anschlüssen. Bei einer Tangential-
//! berührung an nur einer Ecke oder Kante bleiben die beiden Materialseiten
//! getrennt. Das verhindert offene Nähte und doppelt belegte Randkanten.
use super::*;
#[derive(Default)]
struct Index {
    buckets: BTreeMap<[i64; 3], Vec<usize>>,
    points: Vec<V>,
}
impl Index {
    fn get(&mut self, p: V, tol: f64) -> usize {
        let cell = p.array().map(|x| (x / tol).floor() as i64);
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    let key = [cell[0] + x, cell[1] + y, cell[2] + z];
                    if let Some(ids) = self.buckets.get(&key) {
                        for &i in ids {
                            if (self.points[i] - p).norm() <= tol {
                                return i;
                            }
                        }
                    }
                }
            }
        }
        let n = self.points.len();
        self.points.push(p);
        self.buckets.entry(cell).or_default().push(n);
        n
    }
}
#[derive(Default)]
struct Sets(Vec<usize>);
impl Sets {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn root(&mut self, mut a: usize) -> usize {
        while a != self.0[a] {
            self.0[a] = self.0[self.0[a]];
            a = self.0[a]
        }
        a
    }
    fn join(&mut self, a: usize, b: usize) {
        let (p, q) = (self.root(a), self.root(b));
        self.0[p.max(q)] = p.min(q)
    }
}
#[derive(Clone, Copy)]
struct Half {
    face: usize,
    a: usize,
    b: usize,
}
/// Eine Kante auf der Werkzeugseite kann durch zusätzliche Ecken der
/// anderen Seite laufen. Vor dem Schließen werden alle Teilstrecken geteilt.
fn chain(
    a: usize,
    b: usize,
    pts: &[V],
    by: &[Vec<usize>; 3],
    tol: f64,
    budget: &mut Budget,
    out: &mut Vec<usize>,
) -> R<()> {
    let p = pts[a];
    let d = pts[b] - p;
    let length2 = d.dot(d);
    if length2 <= tol * tol {
        return Err(Error::Coincidence);
    }
    let axis = d.axis();
    let (a0, b0) = (p.array()[axis], pts[b].array()[axis]);
    let keys = &by[axis];
    let x = |i: &usize| pts[*i].array()[axis];
    let lo = keys.partition_point(|i| x(i) < a0.min(b0) - tol);
    let hi = keys.partition_point(|i| x(i) <= a0.max(b0) + tol);
    budget.spend(hi - lo)?;
    let mut mid = vec![];
    for &i in &keys[lo..hi] {
        if i == a || i == b {
            continue;
        }
        let v = pts[i] - p;
        let t = v.dot(d) / length2;
        if t > 0. && t < 1. && (v - d * t).norm() <= tol {
            mid.push((t, i));
        }
    }
    mid.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.push(a);
    out.extend(mid.into_iter().map(|a| a.1));
    Ok(())
}
#[derive(Default)]
struct Stitch {
    points: Vec<V>, // ein Eintrag pro Ecke der zerlegten Randflächen
    same: Sets,
    shells: Sets,
    refs: BTreeMap<[Source; 2], Vec<(usize, usize)>>,
}
impl Stitch {
    fn pair(&mut self, a: Half, b: Half, patches: &[Patch]) -> R<()> {
        if self.points[a.a] != self.points[b.b] || self.points[a.b] != self.points[b.a] {
            return Err(Error::Open);
        }
        self.same.join(a.a, b.b);
        self.same.join(a.b, b.a);
        self.shells.join(a.face, b.face);
        let (u, v) = (patches[a.face].plane, patches[b.face].plane);
        if u.source != v.source && u.n.cross(v.n).norm() > 1e-12 {
            let mut ids = [u.source, v.source];
            ids.sort();
            let d = if ids[0] == u.source {
                u.n.cross(v.n)
            } else {
                v.n.cross(u.n)
            };
            let (i, j) = if d.dot(self.points[a.b] - self.points[a.a]) > 0. {
                (a.a, a.b)
            } else {
                (a.b, a.a)
            };
            self.refs.entry(ids).or_default().push((i, j));
        }
        Ok(())
    }
    /// Künstliche Trennpunkte zwischen konvexen Zellen werden nicht als
    /// Bezugskanten exportiert. Echte getrennte Stücke bleiben identifizierbar.
    fn features(&mut self, origin: V) -> R<Vec<Segment>> {
        let mut edges = Vec::new();
        for (&pair, parts) in &self.refs {
            let mut next = BTreeMap::new();
            let mut ends = BTreeSet::new();
            for &(a, b) in parts {
                let (x, y) = (self.same.root(a), self.same.root(b));
                if next.insert(x, y).is_some() || !ends.insert(y) {
                    return Err(Error::Open);
                }
            }
            let mut ranges = vec![];
            let mut count = 0;
            for &a in next.keys() {
                if ends.contains(&a) {
                    continue;
                }
                let mut b = a;
                while let Some(&j) = next.get(&b) {
                    b = j;
                    count += 1;
                    if count > parts.len() {
                        return Err(Error::Open);
                    }
                }
                ranges.push((self.points[a], self.points[b]));
            }
            if count != parts.len() {
                return Err(Error::Open);
            }
            let direction = (ranges[0].1 - ranges[0].0).unit()?;
            ranges.sort_by(|x, y| x.0.dot(direction).total_cmp(&y.0.dot(direction)));
            for (piece, (a, b)) in ranges.into_iter().enumerate() {
                edges.push(Segment {
                    key: EdgeKey {
                        pair,
                        piece: piece as u32,
                    },
                    start: (a + origin).array(),
                    end: (b + origin).array(),
                })
            }
        }
        Ok(edges)
    }
}
pub(super) fn stitch(patches: &[Patch], origin: V, eps: f64, budget: &mut Budget) -> R<Boundary> {
    if patches.is_empty() {
        return Ok(Boundary::default());
    }
    if patches.iter().map(|p| p.corners.len()).sum::<usize>() > MAX_CORNERS {
        return Err(Error::Complexity);
    }
    let tol = eps * 4.;
    let mut geo = Index::default();
    let mut rings = vec![];
    for patch in patches {
        let mut ids = Vec::new();
        for &p in &patch.corners {
            let i = geo.get(p, tol);
            if ids.last() != Some(&i) {
                ids.push(i)
            }
        }
        if ids.len() > 1 && ids.first() == ids.last() {
            ids.pop();
        }
        if ids.len() < 3 {
            return Err(Error::Coincidence);
        }
        rings.push(ids)
    }
    let pts = geo.points;
    let by: [Vec<usize>; 3] = std::array::from_fn(|k| {
        let mut entries: Vec<_> = (0..pts.len()).collect();
        entries.sort_by(|&i, &j| pts[i].array()[k].total_cmp(&pts[j].array()[k]));
        entries
    });
    let mut stack = Stitch {
        shells: Sets::new(patches.len()),
        ..Default::default()
    };
    let mut boundaries: Vec<std::ops::Range<usize>> = vec![];
    let mut candidates: BTreeMap<(usize, usize), Vec<Half>> = BTreeMap::new();
    for (face, r) in rings.iter().enumerate() {
        let mut corners = vec![];
        for j in 0..r.len() {
            chain(
                r[j],
                r[(j + 1) % r.len()],
                &pts,
                &by,
                tol,
                budget,
                &mut corners,
            )?;
        }
        let start = stack.points.len();
        let m = corners.len();
        if start + m > MAX_CORNERS {
            return Err(Error::Complexity);
        }
        for &j in &corners {
            stack.points.push(pts[j]);
        }
        boundaries.push(start..start + m);
        for t in 0..m {
            let u = (t + 1) % m;
            let (i, j) = (corners[t], corners[u]);
            if i == j {
                return Err(Error::Coincidence);
            }
            candidates
                .entry((i.min(j), i.max(j)))
                .or_default()
                .push(Half {
                    face,
                    a: start + t,
                    b: start + u,
                })
        }
    }
    stack.same = Sets::new(stack.points.len());
    for adjacent in candidates.values() {
        match adjacent.len() {
            2 => stack.pair(adjacent[0], adjacent[1], patches)?,
            4 => {
                for tool in [false, true] {
                    let same: Vec<_> = adjacent
                        .iter()
                        .copied()
                        .filter(|h| patches[h.face].plane.source.tool == tool)
                        .collect();
                    if same.len() != 2 {
                        return Err(Error::Open);
                    }
                    stack.pair(same[0], same[1], patches)?
                }
            }
            _ => return Err(Error::Open),
        }
    }
    let mut boundary = Boundary {
        edges: stack.features(origin)?,
        ..Default::default()
    };
    let mut vertices = BTreeMap::new();
    let mut anchors = BTreeMap::new();
    let mut surface = 0.;
    let mut volume = 0.;
    for (i, ids) in boundaries.into_iter().enumerate() {
        let plane = patches[i].plane;
        let v = &stack.points[ids.clone()];
        let root = stack.shells.root(i);
        let reference = *anchors.entry(root).or_insert(v[0]);
        let indices: Vec<_> = ids
            .map(|i| {
                *vertices.entry(stack.same.root(i)).or_insert_with(|| {
                    let n = boundary.points.len() as u32;
                    boundary.points.push((stack.points[i] + origin).array());
                    n
                })
            })
            .collect();
        let (center, mid) = if v.len() == 3 {
            (v[0], indices[0])
        } else {
            let center = midpoint(v);
            let j = boundary.points.len() as u32;
            boundary.points.push((center + origin).array());
            (center, j)
        };
        let interval = if v.len() == 3 { 1..2 } else { 0..v.len() };
        for k in interval {
            let j = (k + 1) % v.len();
            let normal = (v[k] - center).cross(v[j] - center);
            if normal.dot(plane.n) <= 0. {
                return Err(Error::Coincidence);
            }
            surface += normal.norm() * 0.5;
            volume += (center - reference).dot(normal) / 6.;
            boundary.faces.push(Facet {
                source: plane.source,
                nodes: [mid, indices[k], indices[j]],
            })
        }
    }
    if !boundary.closed() {
        return Err(Error::Open);
    }
    if volume <= 0. || !volume.is_finite() || !surface.is_finite() {
        return Err(Error::Inverted);
    }
    boundary.volume = volume;
    boundary.area = surface;
    boundary.shells = anchors.len();
    Ok(boundary)
}
