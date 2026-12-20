//! Gemeinsamer räumlicher Index für CPU und GPU. Ein Knoten nennt seinen
//! Nachfolger nach dem gesamten Unterbaum. Die Strahlen brauchen keinen Stack.
use super::*;
use bytemuck::{Pod, Zeroable};
use std::sync::atomic::AtomicBool;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Node {
    pub lo: V,
    pub after: u32,
    pub hi: V,
    pub first: u32,
    pub count: u32,
    pub pad: [u32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Facet {
    pub origin: V,
    pub role: u32,
    pub u: V,
    /// Putzfeld im Bild. Die Bauteilkennung steht im Model unter id.
    pub field: u32,
    pub v: V,
    pub id: u32,
}
impl Facet {
    fn from(f: &Face, id: u32) -> Self {
        let [a, b, c] = f.p;
        Self {
            origin: a,
            role: f.material as u32,
            u: b - a,
            field: 0,
            v: c - a,
            id,
        }
    }
    pub fn normal(self) -> V {
        self.u.cross(self.v).unit()
    }
    pub fn intersection(&self, start: V, ray: V, limit: f32) -> Option<f32> {
        let h = ray.cross(self.v);
        let det = self.u.dot(h);
        if det.abs() < 1e-12 {
            return None;
        }
        let s = start - self.origin;
        let f = det.recip();
        let a = s.dot(h) * f;
        if !(-1e-6..=1.000001).contains(&a) {
            return None;
        }
        let q = s.cross(self.u);
        let b = ray.dot(q) * f;
        if b < -1e-6 || a + b > 1.000001 {
            return None;
        }
        let d = self.v.dot(q) * f;
        (d > 0.00005 && d < limit).then_some(d)
    }
}
#[derive(Clone, Copy)]
struct Bounds {
    lo: V,
    hi: V,
}
impl Bounds {
    const EMPTY: Self = Self {
        lo: V(f32::MAX, f32::MAX, f32::MAX),
        hi: V(f32::MIN, f32::MIN, f32::MIN),
    };
    fn include(&mut self, c: V) {
        self.lo = self.lo.min(c);
        self.hi = self.hi.max(c)
    }
    fn join(&mut self, b: Self) {
        self.lo = self.lo.min(b.lo);
        self.hi = self.hi.max(b.hi)
    }
    fn cost(self, n: usize) -> f32 {
        if n == 0 {
            return 0.;
        }
        let V(x, y, z) = self.hi - self.lo;
        (x * y + x * z + y * z) * n as f32
    }
    fn of(f: &Face) -> Self {
        let [a, b, c] = f.p;
        Self {
            lo: a.min(b).min(c),
            hi: a.max(b).max(c),
        }
    }
}
#[derive(Clone, Copy)]
struct Ref {
    center: V,
    b: Bounds,
    id: u32,
}
const BINS: usize = 12;
fn choose(items: &[Ref], c: Bounds) -> (usize, f32, f32) {
    let mut best = (0, 0., f32::MAX);
    for ax in 0..3 {
        let min = c.lo.component(ax);
        let d = c.hi.component(ax) - min;
        if d < 1e-6 {
            continue;
        }
        let mut bins = [(Bounds::EMPTY, 0usize); BINS];
        let k = BINS as f32 / d;
        for i in items {
            let j = (((i.center.component(ax) - min) * k) as usize).min(BINS - 1);
            bins[j].0.join(i.b);
            bins[j].1 += 1;
        }
        let mut prefix = [0.; BINS];
        let mut count = 0;
        let mut bb = Bounds::EMPTY;
        for i in 0..BINS - 1 {
            count += bins[i].1;
            bb.join(bins[i].0);
            prefix[i] = bb.cost(count);
        }
        count = 0;
        bb = Bounds::EMPTY;
        for i in (1..BINS).rev() {
            count += bins[i].1;
            bb.join(bins[i].0);
            let sum = prefix[i - 1] + bb.cost(count);
            if count != 0 && count != items.len() && sum < best.2 {
                best = (ax, min + d * (i as f32 / BINS as f32), sum)
            }
        }
    }
    best
}
pub struct Tree {
    pub nodes: Vec<Node>,
    pub triangles: Vec<Facet>,
}
const SAFE: f32 = 0.00002;
impl Tree {
    pub fn build(model: &Model, stop: &AtomicBool) -> R<Self> {
        active(stop)?;
        model.validate()?;
        let n = model.faces.len();
        let mut refs = Vec::with_capacity(n);
        for (i, f) in model.faces.iter().enumerate() {
            if i % 4096 == 0 {
                active(stop)?
            }
            let b = Bounds::of(f);
            if !b.lo.valid() || !b.hi.valid() {
                return Err("Ungültige Koordinaten im Bildausschnitt.".into());
            }
            refs.push(Ref {
                id: i as u32,
                center: (b.lo + b.hi) * 0.5,
                b,
            });
        }
        let mut tree = Self {
            nodes: Vec::with_capacity(n * 2 / 3 + 1),
            triangles: Vec::with_capacity(n),
        };
        tree.grow(&mut refs, model, 0, stop)?;
        drop(refs);
        tree.index_fields(model, stop)?;
        Ok(tree)
    }
    fn grow(&mut self, items: &mut [Ref], m: &Model, depth: u32, stop: &AtomicBool) -> R<()> {
        active(stop)?;
        let mut bounds = Bounds::EMPTY;
        let mut center = Bounds::EMPTY;
        for i in items.iter() {
            bounds.join(i.b);
            center.include(i.center)
        }
        let node = self.nodes.len();
        self.nodes.push(Node {
            lo: bounds.lo - V::ONE * SAFE,
            hi: bounds.hi + V::ONE * SAFE,
            first: self.triangles.len() as u32,
            count: 0,
            after: 0,
            pad: [0; 3],
        });
        let n = items.len();
        let mut pivot = 0;
        if n > 4 {
            let (ax, cut, cost) = choose(items, center);
            if cost < bounds.cost(n) * 0.96 || n > 8 {
                if depth < 36 && cost < f32::MAX {
                    for i in 0..n {
                        if items[i].center.component(ax) < cut {
                            items.swap(i, pivot);
                            pivot += 1
                        }
                    }
                }
                if pivot == 0
                    || pivot == n
                    || depth >= 36
                    || n > 64 && pivot.min(n - pivot) < n / 24
                {
                    pivot = n / 2;
                    items.select_nth_unstable_by(pivot, |a, b| {
                        a.center
                            .component(ax)
                            .total_cmp(&b.center.component(ax))
                            .then_with(|| a.id.cmp(&b.id))
                    });
                }
            }
        }
        if pivot == 0 {
            self.nodes[node].count = n as u32;
            for x in items.iter() {
                self.triangles
                    .push(Facet::from(&m.faces[x.id as usize], x.id))
            }
        } else {
            let (l, r) = items.split_at_mut(pivot);
            self.grow(l, m, depth + 1, stop)?;
            self.grow(r, m, depth + 1, stop)?;
        }
        self.nodes[node].after = self.nodes.len() as u32;
        Ok(())
    }
    pub fn hit(
        &self,
        start: V,
        ray: V,
        limit: f32,
        opaque_only: bool,
        first: bool,
    ) -> Option<(f32, &Facet)> {
        let inv = ray.map(|x| {
            if x.abs() < 1e-12 {
                1.0e12f32.copysign(x)
            } else {
                x.recip()
            }
        });
        let mut which = None;
        let mut distance = limit;
        let mut i = 0;
        while i < self.nodes.len() {
            let node = &self.nodes[i];
            let u = (node.lo - start).mulv(inv);
            let v = (node.hi - start).mulv(inv);
            let a = u.min(v);
            let b = u.max(v);
            if a.0.max(a.1).max(a.2).max(0.) > b.0.min(b.1).min(b.2).min(distance) {
                i = node.after as usize;
                continue;
            }
            if node.count != 0 {
                for t in &self.triangles[node.first as usize..(node.first + node.count) as usize] {
                    if opaque_only && t.role == Role::Glass as u32 {
                        continue;
                    }
                    if let Some(d) = t.intersection(start, ray, distance) {
                        if first {
                            return Some((d, t));
                        }
                        distance = d;
                        which = Some(t)
                    }
                }
            }
            i += 1;
        }
        which.map(|t| (distance, t))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intervall_entspricht_vollsuche() {
        let mut m = Model::default();
        let stop = AtomicBool::new(false);
        let mut s = 43u32;
        let mut rnd = || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            ((s >> 8) as f32) * 5.9604645e-8
        };
        for id in 0..1620 {
            let p = V(rnd() * 12. - 6., rnd() * 8. - 4., rnd() * 6.);
            m.push(
                [p, p + V(0., 0.4, 0.5), p + V(0.65, 0., 0.2)],
                if id % 5 == 1 { Role::Glass } else { Role::Wall },
                id,
            )
            .unwrap()
        }
        let tree = Tree::build(&m, &stop).unwrap();
        assert_eq!(tree.triangles.len(), m.faces.len());
        assert_eq!(tree.nodes[0].after as usize, tree.nodes.len());
        for i in 0..2460 {
            let a = V(rnd() * 14. - 7., rnd() * 9. - 4.5, 8.);
            let d = if i % 3 == 0 {
                -V::Z
            } else {
                V(rnd() - 0.5, rnd() - 0.5, -1.).unit()
            };
            let opaque = i % 7 == 3;
            let fast = tree.hit(a, d, 9., opaque, false);
            let brute = tree
                .triangles
                .iter()
                .filter(|t| !opaque || t.role != Role::Glass as u32)
                .filter_map(|t| t.intersection(a, d, 9.).map(|z| (z, t.id)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(fast.map(|(z, t)| (z, t.id)), brute);
            assert_eq!(tree.hit(a, d, 9., opaque, true).is_some(), brute.is_some());
        }
        stop.store(true, Ordering::Relaxed);
        assert!(Tree::build(&m, &stop).is_err());
    }
    #[test]
    fn byte_fuer_byte_gleiche_layouts() {
        assert_eq!(std::mem::size_of::<Node>(), 48);
        assert_eq!(std::mem::size_of::<Facet>(), 48)
    }
}
