//! Ein lokales, verwerfbares Darstellungsformat. Ab Schema 3 enthält es
//! lokale Einbaunummern zum Zeichnen, keine dauerhaften Kennungen,
//! Messwerte, Texte oder Bilder. Die SQLite-Prüfung bleibt unabhängig.
//! Ab Schema 5 teilen sich die Dreiecke der Flächen gemeinsame Ecken. Ältere
//! Dateien bleiben lesbar und werden beim Laden umgestellt. Ab Schema 6 sind
//! Laibungen an Lufträumen und die Stirnbänder der Holzbalkendecke enthalten.
//! Ab Schema 7 kommen Schnittflächen der Platten und Baustoffe hinzu.
//! Älteren Dateien fehlen sie. Ab Schema 8 folgen Wände in 3D der schrägen
//! Oberkante aus BIM-10, ab Schema 9 auch Bogen, Neigung, Enddicke und schräger
//! Laibung (BIM-46), ab Schema 10 auch die Stöße an geneigten Wänden und die
//! Plattenkante am Bogen (BIM-48). Ältere Dateien gelten als veraltet: Sie dienen noch
//! einmal als Vorschau und werden nach dem Öffnen neu geschrieben.
use super::{
    flaechen::{Faces, Patch},
    mesh::{Body, Glass, Point, Symbol},
    *,
};
use crate::modellkern::Revision;
use crate::raum::einstieg::View;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
const MAGIC: &[u8; 8] = b"KPLVIEWA";
const SCHEMA: u32 = 10;
const RAW: usize = 96 * 1024 * 1024;
pub(in crate::raum) const PACKED: usize = 64 * 1024 * 1024;
const MAX_HEADER: usize = 16 * 1024;
#[cfg(test)]
mod tests;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    schema: u32,
    revision: Revision,
    view: View,
    ranges: Vec<(f32, u32)>,
    strokes: [u32; 2],
    raw: usize,
}
pub(in crate::raum) struct Ready {
    pub(in crate::raum) view: View,
    pub(in crate::raum) frame: Scene,
    mesh: Mesh,
    /// Aus einer Datei mit älterem Schema gelesen.
    pub(in crate::raum) outdated: bool,
}
pub(super) fn push<T: Pod>(out: &mut Vec<u8>, data: &[T]) -> Option<()> {
    let b = bytemuck::cast_slice(data);
    let len = u32::try_from(data.len()).ok()?;
    if out.len() + 4 + b.len() > RAW {
        return None;
    }
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(b);
    Some(())
}
pub(super) fn pop<T: Pod>(src: &mut &[u8], limit: usize) -> Option<Vec<T>> {
    let (a, t) = src.split_at_checked(4)?;
    let len = u32::from_le_bytes(a.try_into().ok()?) as usize;
    if len > limit {
        return None;
    }
    let (b, next) = t.split_at_checked(len.checked_mul(std::mem::size_of::<T>())?)?;
    let mut result = Vec::new();
    result.try_reserve_exact(len).ok()?;
    result.resize(len, T::zeroed());
    bytemuck::cast_slice_mut(&mut result).copy_from_slice(b);
    *src = next;
    Some(result)
}
// Alte Ansichten enthalten keine grafische Objektkennung. Solange die
// Datei noch überprüft wird, ist die Auswahl ohnehin gesperrt.
fn owners<T: Pod, const N: usize>(src: &mut &[u8], limit: usize, schema: u32) -> Option<Vec<T>> {
    if schema >= 4 {
        return pop::<T>(src, limit);
    }
    let (prefix, body) = src.split_at_checked(4)?;
    let count = usize::try_from(u32::from_le_bytes(prefix.try_into().ok()?)).ok()?;
    if count > limit || std::mem::size_of::<T>() != 4 * (N + 1) {
        return None;
    }
    let (old, tail) = body.split_at_checked(count.checked_mul(4 * N)?)?;
    let mut result = Vec::new();
    result.try_reserve_exact(count).ok()?;
    for bytes in old.chunks_exact(4 * N) {
        let mut t = T::zeroed();
        bytemuck::bytes_of_mut(&mut t)[..4 * N].copy_from_slice(bytes);
        result.push(t)
    }
    *src = tail;
    Some(result)
}
impl Ready {
    pub(in crate::raum) fn make(sc: &Scene, view: View) -> Option<Self> {
        let p = Preview::projection(sc);
        if p.camera_points.markers.is_empty() {
            return None;
        }
        // Größere Szenen passen ohnehin nicht in die Datei.
        let mesh = Mesh::within(sc, &p, RAW as u64, RAW as u64)?;
        Some(Self {
            view,
            frame: p.camera_points,
            mesh,
            outdated: false,
        })
    }
    pub(in crate::raum) fn encode(&self, revision: &Revision) -> Option<Vec<u8>> {
        if !cfg!(target_endian = "little") || !self.view.valid() || !self.mesh.safe(RAW as u64) {
            return None;
        }
        let mut data = vec![];
        let points = self
            .frame
            .markers
            .iter()
            .map(|(p, _, _)| [p.0, p.1, p.2])
            .collect::<Vec<_>>();
        let (covers, blocks) = self.mesh.index.packed();
        push(&mut data, &points)?;
        push(&mut data, &self.mesh.bodies)?;
        push(&mut data, &self.mesh.faces.points)?;
        push(&mut data, &self.mesh.faces.indices)?;
        push(&mut data, &self.mesh.faces.patches)?;
        push(&mut data, &self.mesh.glass)?;
        push(&mut data, &self.mesh.overlays)?;
        push(&mut data, &covers)?;
        push(&mut data, &blocks)?;
        self.mesh.shared.encode(&mut data)?;
        push(&mut data, &self.mesh.kappen)?;
        let header = Header {
            schema: SCHEMA,
            revision: revision.clone(),
            view: self.view,
            ranges: self.mesh.ranges.clone(),
            strokes: self.mesh.strokes_at,
            raw: data.len(),
        };
        let meta = serde_json::to_vec(&header).ok()?;
        if meta.len() > MAX_HEADER {
            return None;
        }
        let mut out = Vec::from(&MAGIC[..]);
        out.extend_from_slice(&(meta.len() as u32).to_le_bytes());
        out.extend_from_slice(&meta);
        let mut enc = ZlibEncoder::new(out, Compression::fast());
        enc.write_all(&data).ok()?;
        let mut out = enc.finish().ok()?;
        if out.len() + 32 > PACKED {
            return None;
        }
        let digest = Sha256::digest(&out);
        out.extend_from_slice(&digest);
        Some(out)
    }
    pub(in crate::raum) fn decode(bytes: &[u8], revision: &Revision) -> Option<Self> {
        if !cfg!(target_endian = "little")
            || bytes.len() < 50
            || bytes.len() > PACKED
            || (!bytes.starts_with(MAGIC)
                && !bytes.starts_with(b"KPLVIEW9")
                && !bytes.starts_with(b"KPLVIEW8")
                && !bytes.starts_with(b"KPLVIEW7")
                && !bytes.starts_with(b"KPLVIEW6")
                && !bytes.starts_with(b"KPLVIEW5")
                && !bytes.starts_with(b"KPLVIEW4")
                && !bytes.starts_with(b"KPLVIEW3")
                && !bytes.starts_with(b"KPLVIEW2"))
        {
            return None;
        }
        let (body, hash) = bytes.split_at(bytes.len() - 32);
        if Sha256::digest(body)[..] != *hash {
            return None;
        }
        let n = u32::from_le_bytes(body[8..12].try_into().ok()?) as usize;
        if n > MAX_HEADER {
            return None;
        }
        let (head, stream) = body[12..].split_at_checked(n)?;
        let h: Header = serde_json::from_slice(head).ok()?;
        if h.schema
            != if bytes.starts_with(MAGIC) {
                SCHEMA
            } else if bytes.starts_with(b"KPLVIEW9") {
                9
            } else if bytes.starts_with(b"KPLVIEW8") {
                8
            } else if bytes.starts_with(b"KPLVIEW7") {
                7
            } else if bytes.starts_with(b"KPLVIEW6") {
                6
            } else if bytes.starts_with(b"KPLVIEW5") {
                5
            } else if bytes.starts_with(b"KPLVIEW4") {
                4
            } else if bytes.starts_with(b"KPLVIEW3") {
                3
            } else {
                2
            }
            || &h.revision != revision
            || !h.view.valid()
            || h.raw > RAW
            || h.ranges.len() > 16
        {
            return None;
        }
        let mut data = Vec::new();
        data.try_reserve_exact(h.raw + 1).ok()?;
        let mut decoder = ZlibDecoder::new(stream);
        decoder
            .by_ref()
            .take(h.raw as u64 + 1)
            .read_to_end(&mut data)
            .ok()?;
        if data.len() != h.raw || decoder.total_in() != stream.len() as u64 {
            return None;
        }
        let mut d = &data[..];
        let points = pop::<[f32; 3]>(&mut d, 64_000)?;
        if points.is_empty()
            || points
                .iter()
                .flatten()
                .any(|f| !f.is_finite() || f.abs() > 2e7)
        {
            return None;
        }
        let mut bodies = owners::<Body, 13>(&mut d, 1_900_000, h.schema)?;
        if h.schema < 7 {
            for b in &mut bodies {
                b.restore_skin(h.view.gap > 0.)
            }
        }
        let faces = if h.schema >= 5 {
            // Der Umfang ist bereits durch RAW begrenzt.
            let points = pop::<Point>(&mut d, RAW)?;
            let indices = pop::<u16>(&mut d, RAW)?;
            Faces::unpack(points, indices, pop::<Patch>(&mut d, RAW)?)
        } else {
            Faces::from_corners(&pop::<Point>(&mut d, 3_000_000)?)?
        };
        let glass = owners::<Glass, 8>(&mut d, 1_000_000, h.schema)?;
        let overlays = owners::<Symbol, 8>(&mut d, 1_000_000, h.schema)?;
        let covers = pop(&mut d, 1024)?;
        let blocks = pop(&mut d, bodies.len())?;
        let shared = if h.schema >= 3 {
            super::instanzen::Shared::decode(&mut d)?
        } else {
            Default::default()
        };
        let kappen = if h.schema >= 7 {
            pop::<Body>(&mut d, RAW)?
        } else {
            Vec::new()
        };
        if !d.is_empty() {
            return None;
        }
        let index = sicht::Index::unpack(covers, blocks, bodies.len())?;
        let mesh = Mesh {
            links: Default::default(),
            shared,
            index,
            bodies,
            kappen,
            faces,
            glass,
            overlays,
            strokes_at: h.strokes,
            ranges: h.ranges,
        };
        if !mesh.safe(RAW as u64) {
            return None;
        }
        let mut frame = Scene::default();
        frame.markers = points
            .into_iter()
            .map(|[a, b, c]| (V(a, b, c), Kind::Wall, false))
            .collect();
        Some(Self {
            view: h.view,
            frame,
            mesh,
            outdated: h.schema < SCHEMA,
        })
    }
    pub(in crate::raum) fn into_gpu(self, config: Config) -> Option<(Scene, Arc<Model>)> {
        if !self.mesh.safe(config.max_bytes) {
            return None;
        }
        let radius = self
            .frame
            .markers
            .iter()
            .map(|(p, _, _)| p.dot(*p))
            .fold(1_f32, f32::max)
            .sqrt();
        let model = Model {
            config,
            radius,
            pending: Mutex::new(Some(self.mesh)),
            buffers: OnceLock::new(),
        };
        Some((self.frame, Arc::new(model)))
    }
}
