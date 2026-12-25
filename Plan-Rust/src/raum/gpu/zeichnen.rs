//! Gemeinsamer Geometriepfad für Anzeigebild und tatsächlichen Objektpuffer.
use super::*;
#[derive(Default)]
struct Cached {
    id: u32,
    pieces: Vec<std::ops::Range<u32>>,
    instances: Vec<(usize, u32)>,
}
pub(super) struct Owners {
    blocks: Vec<u32>,
    placed: Vec<u32>,
    last: Mutex<Cached>,
}
impl Owners {
    pub fn collect(m: &Mesh) -> Self {
        Self {
            blocks: m.bodies.iter().map(|b| b.owner).collect(),
            placed: m.shared.placed.iter().map(|b| b.id).collect(),
            last: Mutex::default(),
        }
    }
    fn translucent(
        &self,
        id: u32,
        p: &Pipelines,
        g: &Buffers,
        pass: &mut w::RenderPass<'_>,
        q: &stufen::Choice,
        limit: u32,
    ) {
        if id == 0 {
            return;
        }
        let Ok(mut c) = self.last.lock() else { return };
        if c.id != id {
            c.pieces.clear();
            c.instances.clear();
            for (i, &item) in self.blocks.iter().enumerate() {
                if item != id {
                    continue;
                }
                let k = i as u32;
                if let Some(last) = c.pieces.last_mut().filter(|v| v.end == k) {
                    last.end = k + 1
                } else {
                    c.pieces.push(k..k + 1)
                }
            }
            for (i, &item) in self.placed.iter().enumerate() {
                if item != id {
                    continue;
                }
                let k = i as u32;
                let group = g.groups.partition_point(|h| h.first + h.instances <= k);
                if group < g.groups.len() {
                    c.instances.push((group, k))
                }
            }
            c.id = id;
        }
        if let Some(b) = g.bodies.as_ref().filter(|_| !c.pieces.is_empty()) {
            pass.set_pipeline(&p.faded);
            pass.set_vertex_buffer(0, b.buffer.slice(..));
            pass.set_index_buffer(p.cube.slice(..), w::IndexFormat::Uint16);
            for r in &c.pieces {
                if r.start < limit {
                    pass.draw_indexed(0..mesh::INDICES.len() as u32, 0, r.start..r.end.min(limit))
                }
            }
        }
        if let (Some(v), Some(b)) = (&g.prototype, &g.placed) {
            if c.instances.is_empty() {
                return;
            }
            pass.set_pipeline(&p.faded_family);
            pass.set_vertex_buffer(0, v.buffer.slice(..));
            pass.set_vertex_buffer(1, b.buffer.slice(..));
            pass.set_index_buffer(p.cube.slice(..), w::IndexFormat::Uint16);
            for &(family, k) in &c.instances {
                let h = &g.groups[family];
                let n = h.counts[q.member[family] as usize];
                if n > 0 {
                    pass.draw_indexed(0..n * mesh::INDICES.len() as u32, h.vertex as i32, k..k + 1);
                }
            }
        }
    }
}
#[derive(Default)]
pub(super) struct Counts {
    pub original: u64,
    pub instances: [u64; 4],
    pub total: u64,
    pub visible: u64,
    pub batches: u64,
}
pub(super) fn issue(
    pass: &mut w::RenderPass<'_>,
    p: &Pipelines,
    g: &Buffers,
    slot: usize,
    u: &Uniform,
    q: &stufen::Choice,
    ids: bool,
) -> Counts {
    let pipes = if ids { &p.ids } else { &p.picture };
    let cut = u.lo[3] > 0.5;
    let filter = u.keys[1] != 0;
    let mut max_slot = 0;
    let mut original = g.bodies.as_ref().map_or(0, |v| v.count) as u64;
    let mut instances = [0u64; 4];
    pass.set_bind_group(0, &g.camera[slot].group, &[]);
    if let (Some(f), Some(corners)) = (&g.mesh, &g.corners) {
        pass.set_pipeline(&pipes.mesh);
        pass.set_vertex_buffer(0, f.buffer.slice(..));
        pass.set_index_buffer(corners.slice(..), w::IndexFormat::Uint16);
        for q in &g.patches {
            pass.draw_indexed(q.first..q.first + q.count, q.vertex as i32, 0..1);
        }
    }
    let (mut total, mut visible, mut batches) = (0u64, 0u64, 0u64);
    if let Some(b) = &g.bodies {
        let count = if g.ranges.len() <= 4 {
            (q.solo + 1).min(g.ranges.len())
        } else {
            g.ranges.len()
        };
        if count != 0 {
            pass.set_pipeline(if cut {
                &pipes.prism
            } else if filter && !ids {
                &p.masked
            } else {
                &pipes.body
            });
            pass.set_vertex_buffer(0, b.buffer.slice(..));
            pass.set_index_buffer(p.cube.slice(..), w::IndexFormat::Uint16);
            let limit = g.ranges[count - 1].1;
            max_slot = limit;
            let (submitted, draws) = g.index.ranges(u, limit, |range| {
                pass.draw_indexed(0..mesh::INDICES.len() as u32, 0, range);
            });
            total += limit as u64;
            visible += submitted as u64;
            batches += draws as u64;
        }
    }
    // Nach den Wänden, denn an gemeinsamen Flächen geht die Wand vor.
    if let Some(b) = g.kappen.as_ref().filter(|_| cut) {
        pass.set_pipeline(&pipes.kappe);
        pass.set_vertex_buffer(0, b.buffer.slice(..));
        pass.set_index_buffer(p.cube.slice(..), w::IndexFormat::Uint16);
        pass.draw_indexed(0..mesh::INDICES.len() as u32, 0, 0..b.count);
    }
    if let (Some(shape), Some(placements)) = (&g.prototype, &g.placed) {
        pass.set_pipeline(if (cut || filter) && !ids {
            &p.crop_family
        } else {
            &pipes.family
        });
        pass.set_vertex_buffer(0, shape.buffer.slice(..));
        pass.set_vertex_buffer(1, placements.buffer.slice(..));
        pass.set_index_buffer(p.cube.slice(..), w::IndexFormat::Uint16);
        for (ix, group) in g.groups.iter().enumerate() {
            let tier = q.member[ix] as usize;
            instances[tier] += group.instances as u64;
            original += group.counts[3] as u64 * group.instances as u64;
            let count = group.counts[tier];
            if count == 0 {
                continue;
            }
            let (submitted, draws) = group.index.ranges(u, group.instances, |range| {
                pass.draw_indexed(
                    0..count * mesh::INDICES.len() as u32,
                    group.vertex as i32,
                    group.first + range.start..group.first + range.end,
                );
            });
            total += group.instances as u64 * count as u64;
            visible += submitted as u64 * count as u64;
            batches += draws as u64;
        }
    }
    if let Some(b) = &g.glass {
        pass.set_pipeline(&pipes.glass);
        pass.set_vertex_buffer(0, b.buffer.slice(..));
        pass.draw(0..6, 0..b.count);
    }
    if let Some(b) = &g.overlays {
        pass.set_pipeline(&pipes.overlay);
        pass.set_vertex_buffer(0, b.buffer.slice(..));
        let count = match q.lines {
            0 => g.strokes_at[0],
            1 => g.strokes_at[1],
            _ => b.count,
        };
        if count != 0 {
            pass.draw(0..6, 0..count);
        }
    }
    if !ids && filter && u.keys[2] == 2 {
        g.owners.translucent(u.keys[1], p, g, pass, q, max_slot)
    }
    Counts {
        original,
        instances,
        total,
        visible,
        batches,
    }
}
