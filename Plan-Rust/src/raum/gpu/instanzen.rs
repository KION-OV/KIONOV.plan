//! Gemeinsame Indexnetze für wiederkehrende Bauteile. Der Schlüssel grenzt
//! Kandidaten ein. Die wirklichen Ecken, Farben und Darstellungsstufen
//! entscheiden über die Verwendung. Andernfalls bleiben die Körper einzeln.
use super::{
    mesh::{Placement, Point},
    *,
};
use crate::kern::Item;
use crate::raum::{Brick, Part};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
pub(super) const MAX_PARTS: u32 = 64;
const MIN_COPIES: usize = 8;
const MAX_GROUPS: usize = 256;
// Nur die Ansicht benutzt diese Fehlerschranke, in Metern pro Koordinate.
// Ein nicht passendes Teil bleibt bei der bisherigen Einzelgeometrie.
const EPS: f32 = 0.000125;
#[cfg(test)]
mod tests;

pub(in crate::raum) fn aperture(o: &Item, half: f32, pos: Option<crate::schichten::Rahmen>) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    let quant = |v: f64| (v * 10000.).round() as i64;
    let dims = [quant(o.a.dist(o.b)), quant(o.height), quant(half as f64)];
    (
        o.kind == Kind::Window,
        o.sill > 0.04,
        dims,
        pos.map(|p| [p.mitte, p.halb, p.fuge, p.oben, p.unten, p.vorsprung, p.abschluss].map(quant)),
        pos.and_then(|p| p.division)
            .map(|d| [d.rim, d.post, d.from_frame, d.left, d.right, d.height].map(quant)),
    )
        .hash(&mut h);
    h.finish()
}

#[derive(Default)]
pub(super) struct Family {
    // Quader bis zur jeweiligen Detailgrenze, aufsteigend sortiert.
    pub counts: [u32; 4],
    pub vertex: u32,
    pub first: u32,
    pub instances: u32,
    pub index: sicht::Index,
}
#[derive(Default)]
pub(super) struct Shared {
    pub placed: Vec<Placement>,
    pub points: Vec<Point>,
    pub groups: Vec<Family>,
}
struct Prototype {
    order: Vec<(usize, usize)>,
    points: Vec<Point>,
    counts: [u32; 4],
}
fn origin(f: &[Brick]) -> V {
    f[0].floor[0]
}
fn place(part: &Part, f: &[Brick]) -> Placement {
    let p = origin(f);
    Placement {
        xyz: [p.0, p.1, p.2],
        axis: part.axis,
        id: part.id,
    }
}
pub(super) fn refit(
    q: &Part,
    f: &[Brick],
    heavy: bool,
    g: &Family,
    points: &[Point],
) -> Option<Placement> {
    if f.is_empty() || f.len() > MAX_PARTS as usize || g.counts[3] as usize != f.len() {
        return None;
    }
    let mut test = Prototype::new(q, f, heavy);
    if test.counts != g.counts {
        return None;
    }
    let from = g.vertex as usize;
    let data = points.get(from..from + test.points.len())?;
    test.points.copy_from_slice(data);
    test.fits(q, f, heavy).then(|| place(q, f))
}
fn axes(part: &Part) -> (V, V) {
    let u = V(part.axis[0], part.axis[1], 0.);
    (u, u.side())
}
impl Prototype {
    fn new(part: &Part, f: &[Brick], heavy: bool) -> Self {
        let mut order: Vec<_> = f
            .iter()
            .enumerate()
            .map(|(i, b)| (if heavy { mesh::bucket(b) } else { 0 }, i))
            .collect();
        order.sort_unstable();
        let counts =
            std::array::from_fn(|level| order.partition_point(|(k, _)| *k <= level) as u32);
        let mut points = Vec::with_capacity(f.len() * 8);
        let (u, v) = axes(part);
        let origin = origin(f);
        for &(_, i) in &order {
            let b = f[i];
            for q in b.floor.into_iter().chain(b.upper()) {
                let z = q - origin;
                points.push(Point {
                    p: [z.dot(u), z.dot(v), z.2],
                    rgb: [b.color[0], b.color[1], b.color[2], 255],
                });
            }
        }
        Self {
            order,
            points,
            counts,
        }
    }
    fn fits(&self, part: &Part, f: &[Brick], heavy: bool) -> bool {
        if f.len() != self.order.len() {
            return false;
        }
        let (u, v) = axes(part);
        let a = origin(f);
        for (k, &(tier, i)) in self.order.iter().enumerate() {
            let b = f[i];
            if self.points[k * 8].rgb[..3] != b.color || heavy && mesh::bucket(&b) != tier {
                return false;
            }
            for (j, w) in b.floor.into_iter().chain(b.upper()).enumerate() {
                let [x, y, z] = self.points[k * 8 + j].p;
                let diff = (a + (u * x + v * y)).z(a.2 + z) - w;
                if !(diff.0.abs() <= EPS && diff.1.abs() <= EPS && diff.2.abs() <= EPS) {
                    return false;
                }
            }
        }
        true
    }
}
impl Shared {
    pub fn classify(sc: &Scene, heavy: bool, enabled: bool) -> (Self, Vec<bool>) {
        let none = || (Self::default(), vec![]);
        if !enabled || sc.parts.len() < MIN_COPIES {
            return none();
        }
        let mut candidates: BTreeMap<u64, Vec<&Part>> = BTreeMap::new();
        let mut last = 0;
        for q in &sc.parts {
            if q.from < last || q.to < q.from || q.to as usize > sc.bricks.len() {
                return none();
            }
            last = q.to;
            if q.id == 0 || !(1..=MAX_PARTS).contains(&(q.to - q.from)) || !q.valid() {
                continue;
            }
            candidates.entry(q.key).or_default().push(q)
        }
        let mut valid = candidates
            .into_values()
            .filter(|v| v.len() >= MIN_COPIES)
            .collect::<Vec<_>>();
        valid.sort_by_key(|s| std::cmp::Reverse(s.len()));
        if valid.is_empty() {
            return none();
        }
        let mut skip = vec![false; sc.bricks.len()];
        let mut out = Self::default();
        for list in valid.into_iter().take(MAX_GROUPS) {
            let mut active = list;
            // Pro Schlüssel nur wenige Alternativen versuchen. Für ungewöhnliche
            // lokale Ausführungen gibt es einen vollständigen Rückweg.
            for _ in 0..4 {
                if active.len() < MIN_COPIES || out.groups.len() >= MAX_GROUPS {
                    break;
                }
                let f = active[0];
                let sample = Prototype::new(f, f.solid(sc), heavy);
                let mut same = vec![];
                active.retain(|q| {
                    if sample.fits(q, q.solid(sc), heavy) {
                        same.push(*q);
                        false
                    } else {
                        true
                    }
                });
                if same.len() < MIN_COPIES {
                    if same.is_empty() {
                        break;
                    }
                    continue;
                }
                let mut group = Family {
                    counts: sample.counts,
                    vertex: out.points.len() as u32,
                    first: out.placed.len() as u32,
                    instances: same.len() as u32,
                    index: sicht::Index::with_decks(sc),
                };
                let mut blocks = same
                    .into_iter()
                    .map(|q| (group.index.around(sicht::Index::key(&q.solid(sc)[0])), q))
                    .collect::<Vec<_>>();
                blocks.sort_unstable_by_key(|(cell, q)| (*cell, q.id));
                for block in blocks.chunk_by(|a, b| a.0 == b.0) {
                    for &(_, q) in block {
                        skip[q.from as usize..q.to as usize].fill(true);
                        out.placed.push(place(q, q.solid(sc)));
                    }
                    group.index.block(
                        block.iter().flat_map(|(_, q)| q.solid(sc).iter().copied()),
                        out.placed.len() as u32 - group.first,
                    );
                }
                out.points.extend(sample.points);
                out.groups.push(group);
            }
        }
        (out, skip)
    }
    pub fn original_count(&self) -> usize {
        self.groups
            .iter()
            .map(|g| g.instances as usize * g.counts[3] as usize)
            .sum()
    }
    pub fn bytes(&self) -> usize {
        std::mem::size_of_val(self.placed.as_slice())
            + std::mem::size_of_val(self.points.as_slice())
    }
    pub fn safe(&self, limit: u64) -> bool {
        if self.groups.len() > MAX_GROUPS
            || self.placed.len() > 1_000_000
            || std::mem::size_of_val(self.placed.as_slice()) as u64 > limit
            || std::mem::size_of_val(self.points.as_slice()) as u64 > limit
        {
            return false;
        }
        let mut cursor = 0usize;
        let mut points = 0usize;
        for g in &self.groups {
            if g.instances < MIN_COPIES as u32
                || g.first as usize != cursor
                || g.vertex as usize != points
                || !(1..=MAX_PARTS).contains(&g.counts[3])
                || !g.counts.is_sorted()
            {
                return false;
            }
            cursor += g.instances as usize;
            points += g.counts[3] as usize * 8;
            if cursor > self.placed.len() || points > self.points.len() {
                return false;
            }
        }
        let finite = |v: &[f32]| v.iter().all(|n| n.is_finite() && n.abs() < 2e7);
        cursor == self.placed.len()
            && points == self.points.len()
            && self.original_count() <= 6_000_000
            && self.placed.iter().all(|p| {
                p.id != 0 && finite(&p.xyz) && (p.axis[0].hypot(p.axis[1]) - 1.).abs() < 1e-4
            })
            && self.points.iter().all(|p| finite(&p.p))
    }
    pub fn encode(&self, d: &mut Vec<u8>) -> Option<()> {
        use cache::push;
        push(d, &self.points)?;
        push(d, &self.placed)?;
        let heads: Vec<[u32; 7]> = self
            .groups
            .iter()
            .map(|g| {
                let [a, b, c, e] = g.counts;
                [a, b, c, e, g.vertex, g.first, g.instances]
            })
            .collect();
        push(d, &heads)?;
        for g in &self.groups {
            let (c, b) = g.index.packed();
            push(d, &c)?;
            push(d, &b)?;
        }
        Some(())
    }
    pub fn decode(d: &mut &[u8]) -> Option<Self> {
        use cache::pop;
        let points = pop(d, MAX_GROUPS * 8 * MAX_PARTS as usize)?;
        let placed = pop(d, 1_000_000)?;
        let headers: Vec<[u32; 7]> = pop(d, MAX_GROUPS)?;
        let mut groups = Vec::with_capacity(headers.len());
        let mut used = 0usize;
        for [a, b, c, e, vertex, first, instances] in headers {
            used = used.checked_add(instances as usize)?;
            if used > placed.len() {
                return None;
            }
            let cov = pop(d, 1024)?;
            let blocks = pop(d, instances as usize)?;
            let index = sicht::Index::unpack(cov, blocks, instances as usize)?;
            groups.push(Family {
                counts: [a, b, c, e],
                vertex,
                first,
                instances,
                index,
            });
        }
        let s = Self {
            placed,
            points,
            groups,
        };
        s.safe(96 * 1024 * 1024).then_some(s)
    }
}
pub(super) fn indices() -> Vec<u16> {
    (0..MAX_PARTS as u16)
        .flat_map(|i| mesh::INDICES.map(|ix| ix + 8 * i))
        .collect()
}
pub(in crate::raum) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::args_os().any(|a| a == "--gpu-einzelteile"))
}
