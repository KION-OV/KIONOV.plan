//! Platten, Bodenaufbau und freie Körper als Dreiecke mit gemeinsamen Ecken.
//! Zusammengelegt werden nur Ecken, deren Lage und Farbe bitgleich sind. Die
//! Reihenfolge der Dreiecke bleibt erhalten, damit bei gleicher Tiefe weiter
//! dieselbe Fläche oben liegt. Ein Abschnitt umfasst höchstens 65.536 Ecken.
//! So genügen zwei Byte je Index.
use super::{mesh::Point, *};
use rustc_hash::FxHashMap;
#[cfg(test)]
mod tests;

const REACH: usize = 1 << 16;

/// Ein Zeichenaufruf. Die Indizes zählen ab `vertex`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Patch {
    pub vertex: u32,
    pub first: u32,
    pub count: u32,
}
#[derive(Default)]
pub(super) struct Faces {
    pub points: Vec<Point>,
    pub indices: Vec<u16>,
    pub patches: Vec<Patch>,
    // Ecken des laufenden Abschnitts. Nach dem Aufbau leer.
    known: FxHashMap<(u64, u64), u16>,
}
impl Faces {
    /// Platz für weitere Dreiecksecken. Fehlender Arbeitsspeicher führt auf
    /// den CPU-Pfad und beendet nicht das Programm.
    pub fn reserve(&mut self, corners: usize) -> Option<()> {
        self.indices.try_reserve(corners).ok()?;
        self.points.try_reserve(corners).ok()
    }
    pub fn tri(&mut self, corners: [Point; 3]) {
        let used = self
            .patches
            .last()
            .map_or(REACH, |q| self.points.len() - q.vertex as usize);
        if used + 3 > REACH {
            self.known.clear();
            self.patches.push(Patch {
                vertex: self.points.len() as u32,
                first: self.indices.len() as u32,
                count: 0,
            });
        }
        let patch = self.patches.len() - 1;
        let base = self.patches[patch].vertex as usize;
        for v in corners {
            let index = self.corner(v, base);
            self.indices.push(index);
        }
        self.patches[patch].count += 3;
    }
    fn corner(&mut self, v: Point, base: usize) -> u16 {
        let [x, y, z] = v.p.map(|n| u64::from(n.to_bits()));
        let rgb = u64::from(u32::from_ne_bytes(v.rgb));
        let next = self.points.len() - base;
        let index = *self
            .known
            .entry((x | (y << 32), z | (rgb << 32)))
            .or_insert(next as u16);
        if usize::from(index) == next {
            self.points.push(v);
        }
        index
    }
    /// Der Suchspeicher wird nur beim Aufbau gebraucht.
    pub fn seal(&mut self) {
        self.known = FxHashMap::default();
    }
    /// Ansichtsdateien bis Schema 4 enthalten jede Dreiecksecke einzeln.
    pub fn from_corners(list: &[Point]) -> Option<Self> {
        if !list.len().is_multiple_of(3) {
            return None;
        }
        let mut faces = Self::default();
        faces.reserve(list.len())?;
        for t in list.chunks_exact(3) {
            faces.tri([t[0], t[1], t[2]]);
        }
        faces.seal();
        Some(faces)
    }
    pub fn unpack(points: Vec<Point>, indices: Vec<u16>, patches: Vec<Patch>) -> Self {
        Self {
            points,
            indices,
            patches,
            known: FxHashMap::default(),
        }
    }
    /// Eckpunkt- und Indexpuffer. WGPU füllt Puffer auf volle vier Byte auf.
    pub fn bytes(&self) -> [u64; 2] {
        [
            std::mem::size_of_val(self.points.as_slice()) as u64,
            (std::mem::size_of_val(self.indices.as_slice()) as u64).next_multiple_of(4),
        ]
    }
    /// Abschnitte lückenlos, alle Indizes innerhalb ihres Abschnitts.
    pub fn safe(&self, limit: u64) -> bool {
        let (mut first, mut vertex) = (0usize, 0usize);
        for (i, q) in self.patches.iter().enumerate() {
            let next = self.patches.get(i + 1);
            let end = next.map_or(self.points.len(), |n| n.vertex as usize);
            if q.vertex as usize != vertex
                || q.first as usize != first
                || q.count == 0
                || !q.count.is_multiple_of(3)
                || end <= vertex
                || end - vertex > REACH
                || end > self.points.len()
                || (next.is_some() && end - vertex + 3 <= REACH)
            {
                return false;
            }
            let last = first + q.count as usize;
            let Some(part) = self.indices.get(first..last) else {
                return false;
            };
            if part.iter().any(|&n| vertex + usize::from(n) >= end) {
                return false;
            }
            (first, vertex) = (last, end);
        }
        first == self.indices.len()
            && vertex == self.points.len()
            && self.bytes().iter().all(|&n| n <= limit)
            && self
                .points
                .iter()
                .all(|q| q.p.iter().all(|n| n.is_finite() && n.abs() <= 2e7))
    }
    /// Die gezeichneten Dreiecksecken in der Reihenfolge der Aufrufe.
    #[cfg(test)]
    pub fn corners(&self) -> Vec<Point> {
        let mut out = Vec::with_capacity(self.indices.len());
        for q in &self.patches {
            let part = &self.indices[q.first as usize..(q.first + q.count) as usize];
            out.extend(
                part.iter()
                    .map(|&n| self.points[q.vertex as usize + usize::from(n)]),
            );
        }
        out
    }
}
