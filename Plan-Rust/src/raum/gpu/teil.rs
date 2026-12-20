//! Kleine, gemeinsam geprüfte Schreibbereiche. Die Reihenfolge der GPU-Daten
//! richtet sich nach Sichtzellen und Maßstab, nicht nach der Zeichnungsnummer.
use super::*;
use crate::raum::aenderung::Change;
use mesh::{Body, Glass, Point, Symbol};
use std::mem::size_of;

#[cfg(test)]
mod tests;
const MAX_WRITE: usize = 64 * 1024;
#[derive(Default)]
pub(super) struct Links {
    pub body: Vec<u32>,
    pub stroke: Vec<u32>,
}
#[derive(Default)]
pub(super) struct Slots {
    links: Links,
    placed: Vec<(u32, u32)>,
    templates: Vec<Point>,
    queue: Mutex<Vec<Write>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Solid,
    Instance,
    Glass,
    Line,
}
struct Write {
    field: Target,
    offset: u64,
    bytes: Vec<u8>,
}
impl Write {
    fn batch<'a>(&self, g: &'a Buffers) -> Option<&'a Batch> {
        match self.field {
            Target::Solid => g.bodies.as_ref(),
            Target::Instance => g.placed.as_ref(),
            Target::Glass => g.glass.as_ref(),
            Target::Line => g.overlays.as_ref(),
        }
    }
    fn checked(&self, g: &Buffers) -> bool {
        self.batch(g)
            .is_some_and(|b| self.offset + self.bytes.len() as u64 <= b.buffer.size())
    }
}
#[derive(Default)]
struct Packet {
    writes: Vec<Write>,
    size: usize,
    // Zuordnung nach der Validierung nochmals auf die unveränderte Zelle anwenden.
    shifted: Vec<(Option<usize>, u32, std::ops::Range<usize>)>,
}
impl Packet {
    fn push<T: Pod>(&mut self, where_: Target, slot: u32, new: &T) -> Option<()> {
        self.size = self.size.checked_add(size_of::<T>())?;
        if self.size > MAX_WRITE {
            return None;
        }
        self.writes.push(Write {
            field: where_,
            offset: slot as u64 * size_of::<T>() as u64,
            bytes: bytemuck::bytes_of(new).to_vec(),
        });
        Some(())
    }
    fn join(mut self) -> Option<Self> {
        self.writes.sort_unstable_by_key(|s| (s.field, s.offset));
        let mut done: Vec<Write> = Vec::new();
        for row in self.writes {
            if let Some(tail) = done.last_mut().filter(|v| v.field == row.field) {
                let end = tail.offset + tail.bytes.len() as u64;
                if end > row.offset {
                    return None;
                }
                if end == row.offset {
                    tail.bytes.extend_from_slice(&row.bytes);
                    continue;
                }
            }
            done.push(row)
        }
        self.writes = done;
        Some(self)
    }
}
impl Slots {
    pub fn from(m: &mut Mesh) -> Self {
        if m.links.body.is_empty() {
            return Self::default();
        }
        let mut placed = m
            .shared
            .placed
            .iter()
            .enumerate()
            .map(|(i, q)| (q.id, i as u32))
            .collect::<Vec<_>>();
        placed.sort_unstable();
        Self {
            links: std::mem::take(&mut m.links),
            placed,
            templates: m.shared.points.clone(),
            queue: Default::default(),
        }
    }
    fn packet(&self, s: &Scene, c: &Change, groups: &[instanzen::Family]) -> Option<Packet> {
        if self.links.body.is_empty() {
            return None;
        }
        let heavy = s.bricks.len() > 12_000;
        let mut out = Packet::default();
        let mut instances = 0;
        for q in &c.next.parts {
            let Ok(key) = self.placed.binary_search_by_key(&q.id, |v| v.0) else {
                continue;
            };
            let slot = self.placed[key].1;
            let ig = groups.partition_point(|g| g.first + g.instances <= slot);
            let group = groups.get(ig)?;
            let sub = slot.checked_sub(group.first)?;
            let range = q.from as usize..q.to as usize;
            let first = c.span.bricks().start;
            let local = range.start.checked_sub(first)?..range.end.checked_sub(first)?;
            let fresh = c.next.bricks.get(local.clone())?;
            let old = s.bricks.get(range)?;
            let v = instanzen::refit(q, fresh, heavy, group, &self.templates)?;
            if old[0].floor[0].0 != v.xyz[0]
                || old[0].floor[0].1 != v.xyz[1]
                || old[0].floor[0].2 != v.xyz[2]
            {
                out.push(Target::Instance, slot, &v)?;
                out.shifted.push((Some(ig), sub, local))
            }
            instances += fresh.len();
        }
        let mut skipped = 0;
        for (i, key) in c.span.bricks().enumerate() {
            let slot = *self.links.body.get(key)?;
            if slot == u32::MAX {
                skipped += 1;
                continue;
            }
            let (a, b) = (&s.bricks[key], &c.next.bricks[i]);
            if heavy && mesh::bucket(a) != mesh::bucket(b) {
                return None;
            }
            let (src, dst) = (Body::from(a), Body::from(b));
            if bytemuck::bytes_of(&src) != bytemuck::bytes_of(&dst) {
                out.push(Target::Solid, slot, &dst)?;
                out.shifted.push((None, slot, i..i + 1))
            }
        }
        if skipped != instances {
            return None;
        }
        for (i, key) in c.span.panes().enumerate() {
            let (src, dst) = (Glass::from(&s.panes[key]), Glass::from(&c.next.panes[i]));
            if bytemuck::bytes_of(&src) != bytemuck::bytes_of(&dst) {
                out.push(Target::Glass, key as u32, &dst)?
            }
        }
        for (i, key) in c.span.lines().enumerate() {
            let slot = *self.links.stroke.get(key)?;
            let (a, b) = (&s.lines[key], &c.next.lines[i]);
            if slot == u32::MAX || heavy && (a.weight < 1.) != (b.weight < 1.) {
                return None;
            }
            let (src, dst) = (Symbol::from(a), Symbol::from(b));
            if bytemuck::bytes_of(&src) != bytemuck::bytes_of(&dst) {
                out.push(Target::Line, slot, &dst)?
            }
        }
        out.join()
    }
    pub fn flush(&self, b: &Buffers, q: &w::Queue, stats: &Stats) {
        let mut guard = self.queue.lock().unwrap();
        if guard.is_empty() {
            return;
        }
        let mut size = 0;
        for entry in guard.drain(..) {
            let target = entry.batch(b).expect("Geprüfter Zielpuffer");
            q.write_buffer(&target.buffer, entry.offset, &entry.bytes);
            size += entry.bytes.len() as u64;
            stats.slices.fetch_add(1, Ordering::Relaxed);
        }
        stats.updated.fetch_add(1, Ordering::Relaxed);
        stats.bytes.fetch_add(size, Ordering::Relaxed);
    }
}
impl Model {
    pub(in crate::raum) fn revise(&self, s: &Scene, c: &Change) -> Option<()> {
        let gpu = self.buffers.get()?;
        let data = gpu.slots.packet(s, c, &gpu.groups)?;
        let mut q = gpu.slots.queue.lock().ok()?;
        if q.iter().map(|w| w.bytes.len()).sum::<usize>() + data.size > MAX_WRITE
            || !data.writes.iter().all(|w| w.checked(gpu))
        {
            return None;
        }
        for (family, slot, local) in data.shifted {
            let index = family.map_or(&gpu.index, |i| &gpu.groups[i].index);
            index.include(slot, &c.next.bricks[local]);
        }
        q.extend(data.writes);
        Some(())
    }
}
