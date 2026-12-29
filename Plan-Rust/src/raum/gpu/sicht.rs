//! Konservative Sichtbarkeit für die orthografische Kamera.
//! Die Kamera blickt von oben. Nur wenn *die ganze Zelle* hinter einer
//! geschlossenen, rechteckigen Platte liegt, entfällt ihr Zeichenaufruf.
//! Ungültige, konkave oder gelochte Decken sind niemals Verdeckungsflächen.
use super::{Deck, Scene, Uniform, V};
use crate::raum::Brick;
use std::ops::Range;
#[derive(Clone, Copy)]
struct Bounds {
    lo: V,
    hi: V,
}
impl Bounds {
    fn new(v: V) -> Self {
        Self { lo: v, hi: v }
    }
    fn include(&mut self, v: V) {
        self.lo = V(self.lo.0.min(v.0), self.lo.1.min(v.1), self.lo.2.min(v.2));
        self.hi = V(self.hi.0.max(v.0), self.hi.1.max(v.1), self.hi.2.max(v.2));
    }
    fn add(&mut self, b: &Brick) {
        for p in b.floor {
            self.include(p)
        }
        self.hi.2 = self.hi.2.max(b.top).max(b.top - b.rise);
        self.lo.2 = self.lo.2.min(b.top).min(b.top - b.rise);
    }
    fn outside(&self, row: [f32; 4], guard: f32) -> bool {
        let center = (self.lo + self.hi) * 0.5;
        let extent = (self.hi - self.lo) * 0.5;
        let direction = V(row[0], row[1], row[2]);
        let radius = extent.dot(V(row[0].abs(), row[1].abs(), row[2].abs()));
        (center.dot(direction) + row[3]).abs() > 1. + radius + guard
    }
    fn deck(deck: &Deck) -> Option<Self> {
        if !deck.wells.is_empty() || deck.outline.len() != 4 || deck.triangles.len() != 2 {
            return None;
        }
        let mut b = Self::new(deck.outline[0]);
        for &p in &deck.outline {
            b.include(p);
        }
        let mut seen = 0_u8;
        let mut prev = deck.outline[3];
        for &p in &deck.outline {
            if (p.0 != prev.0) == (p.1 != prev.1)
                || (p.0 != b.lo.0 && p.0 != b.hi.0)
                || (p.1 != b.lo.1 && p.1 != b.hi.1)
            {
                return None;
            }
            let bit = (p.0 == b.lo.0) as u8 + 2 * (p.1 == b.lo.1) as u8;
            seen |= 1 << bit;
            prev = p;
        }
        if seen != 15 {
            return None;
        }
        b.lo.2 = deck.top;
        b.hi.2 = deck.top;
        Some(b)
    }
    fn behind(&self, cover: Self, sx: f32, sy: f32, margin: f32) -> bool {
        let near = cover.hi.2 - self.hi.2;
        let far = cover.hi.2 - self.lo.2;
        if near <= 0.002 {
            return false;
        }
        let along = |lo: f32, hi: f32, min: f32, max: f32, slope: f32| {
            let a = near * slope;
            let b = far * slope;
            lo + a.min(b) > min + margin && hi + a.max(b) < max - margin
        };
        along(self.lo.0, self.hi.0, cover.lo.0, cover.hi.0, sx)
            && along(self.lo.1, self.hi.1, cover.lo.1, cover.hi.1, sy)
    }
}
struct Block {
    extent: Bounds,
    end: u32,
}
#[derive(Default)]
pub(super) struct Index {
    covers: Vec<Bounds>,
    blocks: Vec<Block>,
    moved: std::sync::Mutex<std::collections::BTreeMap<u32, Bounds>>,
}
impl Index {
    pub(super) fn with_decks(sc: &Scene) -> Self {
        let mut covers = sc.decks.iter().filter_map(Bounds::deck).collect::<Vec<_>>();
        covers.sort_by(|a, b| a.hi.2.total_cmp(&b.hi.2));
        Self {
            covers,
            blocks: vec![],
            moved: Default::default(),
        }
    }
    /// Objektgrenzen bleiben exakt. Der Schlüssel dient allein der Sortierung
    /// benachbarter Körper in zusammenhängende Bereiche des Instanzpuffers.
    pub(super) fn key(b: &Brick) -> (i32, i32, i32) {
        let middle = (b.floor[0] + b.floor[2]) * 0.5;
        (
            (middle.2 / 3.).floor() as i32,
            (middle.1 / 14.).floor() as i32,
            (middle.0 / 14.).floor() as i32,
        )
    }
    // Gleiche Zellen bleiben zusammen. An einem gedeckten Gebäude liegen
    // sichtbare Körper häufig in den äußeren Reihen. Der Abstand zum Rand
    // dient nur der Reihenfolge. Ob eine Zelle verdeckt ist, prüft ranges
    // weiterhin an der vollständigen räumlichen Hülle des Blocks.
    pub(super) fn around(&self, (z, y, x): (i32, i32, i32)) -> (i32, i32, i32) {
        let Some(reference) = self.covers.first() else {
            return (z, y, x);
        };
        let lo = reference.lo;
        let hi = reference.hi;
        let distances = [
            x - (lo.0 / 14.).floor() as i32,
            (hi.0 / 14.).floor() as i32 - x,
            y - (lo.1 / 14.).floor() as i32,
            (hi.1 / 14.).floor() as i32 - y,
        ];
        let (mut side, mut dist) = (0, distances[0]);
        for (i, &d) in distances.iter().enumerate().skip(1) {
            if d < dist {
                dist = d;
                side = i as i32;
            }
        }
        (z, dist * 4 + side, if side <= 1 { y } else { x })
    }
    pub(super) fn block(&mut self, items: impl Iterator<Item = Brick>, end: u32) {
        let mut items = items;
        if let Some(first) = items.next() {
            let mut extent = Bounds::new(first.floor[0]);
            extent.add(&first);
            for b in items {
                extent.add(&b)
            }
            self.blocks.push(Block { extent, end });
        }
    }
    /// Nach einem Teilupload darf ein aus der alten Zelle herausragendes
    /// Element nicht abgeschnitten werden. Grenzen nur konservativ erweitern.
    pub(super) fn include(&self, slot: u32, items: &[Brick]) {
        if self.blocks.is_empty() {
            return;
        }
        let ix = self.blocks.partition_point(|b| b.end <= slot);
        let Some(block) = self.blocks.get(ix) else {
            return;
        };
        let mut map = self.moved.lock().unwrap();
        let bounds = map.entry(block.end).or_insert(block.extent);
        for b in items {
            bounds.add(b)
        }
    }
    /// Die Richtungen in der Tiefenzeile sind proportional zum Vektor zum
    /// Auge. Ein gemeinsamer Maßstab hebt sich in den beiden Quotienten auf.
    pub(super) fn ranges(
        &self,
        u: &Uniform,
        end: u32,
        mut draw: impl FnMut(Range<u32>),
    ) -> (u32, u32) {
        if end == 0 {
            return (0, 0);
        }
        if self.blocks.is_empty() {
            draw(0..end);
            return (end, 1);
        }
        let sx = u.depth[0] / u.depth[2];
        let sy = u.depth[1] / u.depth[2];
        let margin = 0.025 + 1.6 / u.pixels[2].max(0.01);
        let mut from = 0;
        let mut pending = None;
        let mut count = 0;
        let mut draws = 0;
        let moved = self.moved.lock().unwrap();
        for block in &self.blocks {
            if from >= end {
                break;
            }
            let bb = moved.get(&block.end).copied().unwrap_or(block.extent);
            let clipped = bb.outside(u.right, u.pixels[0] * 2.)
                || bb.outside(u.up, u.pixels[1] * 2.)
                || (u.lo[3] > 0.5
                    && (bb.hi.0 < u.lo[0]
                        || bb.hi.1 < u.lo[1]
                        || bb.hi.2 < u.lo[2]
                        || bb.lo.0 > u.hi[0]
                        || bb.lo.1 > u.hi[1]
                        || bb.lo.2 > u.hi[2]));
            let hidden = if clipped || u.lo[3] > 0.5 || u.depth[2] >= -1e-10 {
                false
            } else {
                let ix = self.covers.partition_point(|d| d.hi.2 <= bb.hi.2 + 0.002);
                self.covers.get(ix..).is_some_and(|covers| {
                    covers
                        .iter()
                        .take(2)
                        .any(|&cover| bb.behind(cover, sx, sy, margin))
                })
            };
            if clipped || hidden {
                if let Some(start) = pending.take() {
                    draw(start..from);
                    draws += 1;
                    count += from - start;
                }
            } else if pending.is_none() {
                pending = Some(from)
            }
            from = block.end.min(end);
        }
        if let Some(start) = pending {
            draw(start..end);
            draws += 1;
            count += end - start;
        }
        (count, draws)
    }
}
// Die abgeleitete Sichtstruktur gehört ausschließlich zur Anzeige.
// Blockenden und Orientierungen vor dem Zeichnen vollständig validieren.
impl Bounds {
    fn data(self) -> [f32; 6] {
        [
            self.lo.0, self.lo.1, self.lo.2, self.hi.0, self.hi.1, self.hi.2,
        ]
    }
    fn checked([a, b, c, x, y, z]: [f32; 6]) -> Option<Self> {
        if a > x
            || b > y
            || c > z
            || [a, b, c, x, y, z]
                .iter()
                .any(|n| !n.is_finite() || n.abs() > 2e7)
        {
            return None;
        }
        Some(Self {
            lo: V(a, b, c),
            hi: V(x, y, z),
        })
    }
}
impl Index {
    pub(super) fn packed(&self) -> (Vec<[f32; 6]>, Vec<[u32; 7]>) {
        let covers = self.covers.iter().map(|b| b.data()).collect();
        let blocks = self
            .blocks
            .iter()
            .map(|b| {
                let [x, y, z, a, c, d] = b.extent.data().map(f32::to_bits);
                [x, y, z, a, c, d, b.end]
            })
            .collect();
        (covers, blocks)
    }
    pub(super) fn unpack(c: Vec<[f32; 6]>, b: Vec<[u32; 7]>, total: usize) -> Option<Self> {
        let mut covers = vec![];
        let mut blocks = vec![];
        let mut last = f32::NEG_INFINITY;
        for q in c {
            let v = Bounds::checked(q)?;
            if v.hi.2 < last {
                return None;
            }
            last = v.hi.2;
            covers.push(v)
        }
        let mut prev = 0;
        for [x, y, z, a, c, d, end] in b {
            if end <= prev || end as usize > total {
                return None;
            }
            prev = end;
            let extent = Bounds::checked([x, y, z, a, c, d].map(f32::from_bits))?;
            blocks.push(Block { extent, end });
        }
        if !blocks.is_empty() && prev as usize != total {
            return None;
        }
        Some(Self {
            covers,
            blocks,
            moved: Default::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: f32, y: f32, z: f32, w: f32, h: f32) -> Bounds {
        Bounds {
            lo: V(x, y, z),
            hi: V(x + w, y + h, z + 1.),
        }
    }
    fn view() -> Uniform {
        Uniform {
            right: [0.02, 0., 0., 0.],
            up: [0., 0.02, 0., 0.],
            depth: [0., 0., -0.01, 0.5],
            pixels: [0.001, 0.001, 10., 0.],
            lo: [0.; 4],
            hi: [0.; 4],
            keys: [0, 0, 0, 3],
        }
    }
    #[test]
    fn entfernte_decke_gibt_den_block_in_der_schnittbox_wieder_frei() {
        let mut index = Index::default();
        for (i, b) in [
            rect(-10., -5., 0., 1., 1.),
            rect(0., 2., 0., 4., 5.),
            rect(0., 2., 2., 4., 5.),
        ]
        .into_iter()
        .enumerate()
        {
            index.blocks.push(Block {
                extent: b,
                end: 20 * (i + 1) as u32,
            });
        }
        let mut v = view();
        let mut shown = vec![];
        index.covers.push(rect(-16., -16., 5., 32., 32.));
        assert_eq!(index.ranges(&v, 60, |r| shown.push(r)), (0, 0));
        v.lo = [-0.1, 2.4, -1., 1.];
        v.hi = [2., 4., 1.99, 0.];
        assert_eq!(index.ranges(&v, 60, |r| shown.push(r)), (20, 1));
        assert_eq!(shown, vec![20..40]);
        v.hi[2] = 2.;
        assert_eq!(index.ranges(&v, 60, |_| {}), (40, 1))
    }
    #[test]
    fn block_culling_respects_edge_and_detail_limit() {
        let mut index = Index::default();
        for (i, b) in [
            rect(-2., -3., 0., 2., 3.),
            rect(52., 0., 0., 2., 2.),
            rect(0., 2., 0., 4., 5.),
            rect(48., 0., 0., 12., 1.),
            rect(0., 2., 1., 3., 1.),
        ]
        .into_iter()
        .enumerate()
        {
            index.blocks.push(Block {
                extent: b,
                end: ((i + 1) * 20) as u32,
            });
        }
        let mut seen = vec![];
        assert_eq!(index.ranges(&view(), 80, |r| seen.push(r)), (60, 2));
        assert_eq!(seen, vec![0..20, 40..80]);
        index.covers.push(rect(-11., -11., 3., 22., 22.));
        seen.clear();
        assert_eq!(index.ranges(&view(), 100, |r| seen.push(r)), (20, 1));
        assert_eq!(seen, vec![60..80]);
        let mut v = view();
        v.depth[0] = -0.08;
        assert_eq!(index.ranges(&v, 80, |_| {}), (60, 2));
    }
    #[test]
    fn hole_or_skew_is_never_an_occluder() {
        let v = [V(0., 0., 0.), V(4., 0., 0.), V(4., 6., 0.), V(0., 6., 0.)];
        let mut d = Deck {
            outline: v.to_vec(),
            wells: Vec::new(),
            triangles: vec![[v[0], v[1], v[2]], [v[2], v[3], v[0]]],
            low: 3.,
            joint: 3.1,
            top: 3.3,
            active: false,
            roof: true,
            footprints: vec![],
            finish: None,
            luft: Vec::new(), // BIM-11
            holz: None, // BIM-04
            aufbau: [(3.1, 3.3, [217, 190, 144]); 3],
        };
        assert!(Bounds::deck(&d).is_some());
        d.wells = vec![v];
        assert!(Bounds::deck(&d).is_none());
        d.wells.clear();
        d.outline[2].0 += 0.01;
        assert!(Bounds::deck(&d).is_none());
    }
    #[test]
    fn conservative_occlusion_covers_all_eight_corners() {
        let deck = rect(-20., -15., 11., 40., 30.);
        for a in -12..=12 {
            for b in -12..=12 {
                for x in [-24., -16., -8., 0., 8., 16.] {
                    let bounds = rect(x, -3., 1., 6., 7.);
                    let (sx, sy) = (a as f32 / 4., b as f32 / 4.);
                    if bounds.behind(deck, sx, sy, 0.2) {
                        for px in [bounds.lo.0, bounds.hi.0] {
                            for py in [bounds.lo.1, bounds.hi.1] {
                                for z in [bounds.lo.2, bounds.hi.2] {
                                    let t = deck.hi.2 - z;
                                    assert!((deck.lo.0..deck.hi.0).contains(&(px + t * sx)));
                                    assert!((deck.lo.1..deck.hi.1).contains(&(py + t * sy)));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
