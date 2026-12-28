//! Statische Geräteformate. Keine Kamerakoordinaten, keine Bildpuffer.
//! Acht Ecken eines Mauerkörpers entstehen aus zwei XY-Paaren je Kante
//! und vier Höhen. Dadurch passen auch geneigte Treppenwangen hinein.
use super::*;
use crate::raum::{mix, Brick, DARK, METAL, WHITE};

pub(super) const INDICES: [u16; 30] = [
    4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7,
];
macro_rules! layout {
    ($ty:ident,$step:ident,$($n:literal=>$format:ident),+) => {
        impl $ty {
            pub(super) fn layout()->w::VertexBufferLayout<'static>{
                const ATTRIBUTES:&[w::VertexAttribute]=&w::vertex_attr_array![$($n=>$format),+];
                w::VertexBufferLayout{array_stride:std::mem::size_of::<Self>() as _,step_mode:w::VertexStepMode::$step,attributes:ATTRIBUTES}
            }
        }
    };
}
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Body {
    front: [f32; 4],
    back: [f32; 4],
    levels: [f32; 4],
    rgb: [u8; 4],
    pub owner: u32,
}
layout!(Body,Instance,0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Unorm8x4,4=>Uint32);
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Point {
    pub(super) p: [f32; 3],
    pub(super) rgb: [u8; 4],
}
layout!(Point,Vertex,0=>Float32x3,1=>Unorm8x4);
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Placement {
    pub xyz: [f32; 3],
    pub axis: [f32; 2],
    pub id: u32,
}
layout!(Placement,Instance,2=>Float32x3,3=>Float32x2,4=>Uint32);
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Glass {
    a: [f32; 4],
    b: [f32; 4],
    pub owner: u32,
}
layout!(Glass,Instance,0=>Float32x4,1=>Float32x4,2=>Uint32);
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Symbol {
    a: [f32; 4],
    b: [f32; 3],
    rgb: [u8; 4],
    pub owner: u32,
}
layout!(Symbol,Instance,0=>Float32x4,1=>Float32x3,2=>Unorm8x4,3=>Uint32);

#[derive(Default)]
pub(super) struct Mesh {
    pub links: teil::Links,
    pub shared: instanzen::Shared,
    pub index: sicht::Index,
    pub bodies: Vec<Body>,
    /// Nur im Schnitt gezeichnete Lagen der Platten. Ihre Zahl ist in
    /// [`kappen`] begrenzt und zählt nicht zum Bedarf der Szene.
    pub kappen: Vec<Body>,
    pub ranges: Vec<(f32, u32)>,
    pub faces: flaechen::Faces,
    pub glass: Vec<Glass>,
    pub overlays: Vec<Symbol>,
    pub strokes_at: [u32; 2],
}
/// Obergrenze für die ganze Szene auf dem Gerät. Maßgeblich ist der Bedarf
/// nach dem Zusammenfassen gleicher Bauteile und gemeinsamer Ecken.
pub(super) const BUDGET: u64 = 320 * 1024 * 1024;
// Dreiecke zwischen zwei Prüfungen des Bedarfs bei freien Körpern.
const STEP: usize = 1 << 16;

/// Bedarf der Geometriepuffer in Byte. Die Kamerablöcke und der gemeinsame
/// Quaderindex sind zusammen kleiner als fünf Kibibyte und nicht enthalten.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Need {
    pub bodies: u64,
    pub placed: u64,
    pub shapes: u64,
    pub points: u64,
    pub indices: u64,
    pub glass: u64,
    pub overlays: u64,
}
impl Need {
    fn buffers(self) -> [u64; 7] {
        [
            self.bodies,
            self.placed,
            self.shapes,
            self.points,
            self.indices,
            self.glass,
            self.overlays,
        ]
    }
    pub fn total(self) -> u64 {
        self.buffers().into_iter().fold(0, u64::saturating_add)
    }
    /// `limit` gilt für jeden Puffer einzeln, `budget` für die ganze Szene.
    pub fn fits(self, limit: u64, budget: u64) -> bool {
        self.buffers().iter().all(|&n| n <= limit) && self.total() <= budget
    }
}
fn bytes<T>(count: usize) -> u64 {
    (count as u64).saturating_mul(std::mem::size_of::<T>() as u64)
}
fn rgba([r, g, b]: Rgb) -> [u8; 4] {
    [r, g, b, 255]
}
fn pt(v: V) -> [f32; 3] {
    [v.0, v.1, v.2]
}
fn point(v: V, t: f32) -> [f32; 4] {
    [v.0, v.1, v.2, t]
}
impl Mesh {
    pub(super) fn need(&self) -> Need {
        let [points, indices] = self.faces.bytes();
        Need {
            bodies: bytes::<Body>(self.bodies.len()),
            placed: bytes::<Placement>(self.shared.placed.len()),
            shapes: bytes::<Point>(self.shared.points.len()),
            points,
            indices,
            glass: bytes::<Glass>(self.glass.len()),
            overlays: bytes::<Symbol>(self.overlays.len()),
        }
    }
    pub(super) fn safe(&self, limit: u64) -> bool {
        let finite = |v: &[f32]| v.iter().all(|x| x.is_finite() && x.abs() <= 2e7);
        let mut count = 0;
        let mut prev = -1.;
        for &(scale, end) in &self.ranges {
            if !scale.is_finite()
                || scale < 0.
                || scale < prev
                || scale > 1e6
                || end < count
                || end as usize > self.bodies.len()
            {
                return false;
            }
            prev = scale;
            count = end;
        }
        count as usize == self.bodies.len()
            && self.shared.safe(limit)
            && self.faces.safe(limit)
            && self.strokes_at[0] <= self.strokes_at[1]
            && self.strokes_at[1] as usize <= self.overlays.len()
            && [
                std::mem::size_of_val(self.bodies.as_slice()),
                std::mem::size_of_val(self.kappen.as_slice()),
                std::mem::size_of_val(self.overlays.as_slice()),
                std::mem::size_of_val(self.glass.as_slice()),
            ]
            .iter()
            .all(|&n| n as u64 <= limit)
            && self
                .bodies
                .iter()
                .chain(&self.kappen)
                .all(|b| finite(&b.front) && finite(&b.back) && finite(&b.levels))
            && self.glass.iter().all(|b| finite(&b.a) && finite(&b.b))
            && self.overlays.iter().all(|b| finite(&b.a) && finite(&b.b))
    }
}
impl From<&crate::raum::Pane> for Glass {
    fn from(p: &crate::raum::Pane) -> Self {
        let [a, _, b, _] = p.corners;
        Self {
            a: point(a, if p.selected { 1. } else { 0. }),
            b: point(b, 0.),
            owner: p.owner,
        }
    }
}
impl From<&crate::raum::Segment> for Symbol {
    fn from(v: &crate::raum::Segment) -> Self {
        Self {
            a: point(v.a, v.weight),
            b: pt(v.b),
            rgb: rgba(v.color),
            owner: v.owner,
        }
    }
}
impl Body {
    #[cfg(test)]
    pub(super) fn hoehen(&self) -> [f32; 2] {
        [self.levels[0], self.levels[2]]
    }
    // In älteren Ansichtsdateien stand in der freien vierten Komponente
    // immer 255. Die damalige Wandpalette ist von Einbauten getrennt.
    pub(super) fn restore_skin(&mut self, exploded: bool) {
        // Ein Geschossfarbton hilft bei auseinandergezogenen Ebenen.
        // Auf einer geschlossenen Fassade hat er keine Materialbedeutung.
        if self.rgb[..3] == [210, 223, 230] {
            if !exploded {
                self.rgb[..3].copy_from_slice(&WHITE)
            }
            self.rgb[3] = 0;
            return;
        }
        if let [r, g, b, 255] = self.rgb {
            if matches!(
                [r, g, b],
                WHITE
                    | [247, 248, 244]
                    | [164, 180, 189]
                    | [230, 199, 139]
                    | [155, 166, 175]
                    | [212, 184, 139]
                    | [187, 197, 196]
            ) {
                self.rgb[3] = 0;
            }
        }
    }
}
impl From<&Brick> for Body {
    fn from(b: &Brick) -> Self {
        let [a, b1, c, d] = b.floor;
        Self {
            front: [a.0, a.1, b1.0, b1.1],
            back: [c.0, c.1, d.0, d.1],
            levels: [a.2, b1.2, b.top - b.rise, b.top],
            rgb: [
                b.color[0],
                b.color[1],
                b.color[2],
                kappen::prisma(b),
            ],
            owner: b.owner,
        }
    }
}
// Nur Objekte entfernen, deren zweitgrößte Abmessung einen halben
// Bildpunkt unterschreitet. Außenhaut, Schichten, Fensterbänke, Auswahl,
// Türblätter und Treppen bleiben bei jeder Vergrößerung vollständig.
pub(super) fn bucket(b: &Brick) -> usize {
    if b.color != METAL && b.color != DARK && b.color != WHITE {
        return 0;
    }
    let [a, f, c, d] = b.floor;
    let x = (f - a).len().max((c - d).len());
    let y = (d - a).len().max((c - f).len());
    let h = b.top - a.2;
    let side = x.min(y).max(x.max(y).min(h));
    if side >= 0.15 || b.color == WHITE {
        0
    } else if side >= 0.063 {
        1
    } else if side >= 0.032 {
        2
    } else {
        3
    }
}
impl Mesh {
    pub(super) fn new(sc: &Scene, fast: &Preview, limit: u64) -> Option<Self> {
        Self::within(sc, fast, limit, BUDGET)
    }
    /// Baut die Gerätedaten auf, solange der tatsächliche Bedarf passt.
    /// Übergrößen gehen vor dem ersten Upload an den bestehenden CPU-Pfad,
    /// niemals nur als Teilbild.
    pub(super) fn within(sc: &Scene, fast: &Preview, limit: u64, budget: u64) -> Option<Self> {
        let edges = |d: &Deck| {
            let luft: usize = d.luft.iter().map(|(ring, _)| ring.len()).sum();
            d.outline.len() + 4 * d.wells.len() + luft
        };
        let mut strokes = sc.markers.len().checked_add(sc.lines.len())?;
        // Untere Schranke vor der teureren Zuordnung. Mehr als alle Teile
        // der Öffnungen kann das Zusammenfassen nicht einsparen.
        let parts: usize = sc
            .parts
            .iter()
            .map(|q| q.to.saturating_sub(q.from) as usize)
            .sum();
        let mut least = Need {
            bodies: bytes::<Body>(sc.bricks.len().saturating_sub(parts)),
            glass: bytes::<Glass>(sc.panes.len()),
            overlays: bytes::<Symbol>(strokes),
            ..Need::default()
        };
        if !least.fits(limit, budget) || sc.bricks.len() > u32::MAX as usize {
            return None;
        }
        strokes = strokes.checked_add(sc.decks.iter().map(edges).sum::<usize>())?;
        let mut m = Self::default();
        let heavy = sc.bricks.len() > 12_000;
        let (shared, skip) = instanzen::Shared::classify(sc, heavy, instanzen::enabled());
        let link = !sc.walls.is_empty();
        if link {
            m.links.body = vec![u32::MAX; sc.bricks.len()];
            m.links.stroke = vec![u32::MAX; sc.lines.len()];
        }
        let remaining = sc.bricks.len().checked_sub(shared.original_count())?;
        if !shared.safe(limit) {
            return None;
        }
        least.bodies = bytes::<Body>(remaining);
        least.placed = bytes::<Placement>(shared.placed.len());
        least.shapes = bytes::<Point>(shared.points.len());
        if !least.fits(limit, budget) {
            return None;
        }
        m.shared = shared;
        m.bodies.try_reserve_exact(remaining).ok()?;
        let keep = |i: usize| !skip.get(i).copied().unwrap_or(false);
        m.glass.try_reserve_exact(sc.panes.len()).ok()?;
        m.overlays.try_reserve_exact(strokes).ok()?;
        if heavy {
            m.index = sicht::Index::with_decks(sc);
            let mut cells: Vec<_> = sc
                .bricks
                .iter()
                .enumerate()
                .filter(|(i, _)| keep(*i))
                .map(|(i, b)| {
                    let cell = sicht::Index::key(b);
                    let key = if m.shared.groups.is_empty() {
                        cell
                    } else {
                        m.index.around(cell)
                    };
                    ((bucket(b), key), i as u32)
                })
                .collect();
            cells.sort_unstable();
            if link {
                for (slot, (_, i)) in cells.iter().enumerate() {
                    m.links.body[*i as usize] = slot as u32
                }
            }
            let mut start = 0;
            for (ix, s) in [0., 4., 8., 16.].into_iter().enumerate() {
                let end = cells.partition_point(|((tier, _), _)| *tier <= ix);
                for block in cells[start..end].chunk_by(|a, b| a.0 == b.0) {
                    let batch = block.iter().map(|&(_, i)| &sc.bricks[i as usize]);
                    m.bodies.extend(batch.clone().map(Body::from));
                    m.index.block(batch.copied(), m.bodies.len() as u32);
                }
                start = end;
                m.ranges.push((s, m.bodies.len() as u32));
            }
        } else {
            for (i, b) in sc.bricks.iter().enumerate().filter(|(i, _)| keep(*i)) {
                if link {
                    m.links.body[i] = m.bodies.len() as u32
                }
                m.bodies.push(Body::from(b))
            }
            m.ranges.push((0., m.bodies.len() as u32));
        }
        // Rückwärts beginnen, damit das Dach in der geschlossenen Ansicht
        // verdeckte Geschosse gleich bei der Tiefenprüfung abweist.
        // Der Bedarf der Flächen steht erst nach dem Zusammenlegen der Ecken
        // fest. Deshalb nach jeder Platte prüfen und früh abbrechen.
        let fits = |m: &Self| {
            let [points, indices] = m.faces.bytes();
            Need {
                points,
                indices,
                ..least
            }
            .fits(limit, budget)
        };
        for deck in sc.decks.iter().rev() {
            let faces = deck
                .finish
                .as_ref()
                .map_or(deck.triangles.len(), |f| f.len());
            // Zwei Dreiecke je Kante und Band: Rohdecke und Belagsrand, bei
            // einer Holzbalkendecke drei Schichten und der Belagsrand.
            let bands = if deck.holz.is_some() { 4 } else { 2 };
            m.faces.reserve(faces * 3 + edges(deck) * bands * 6)?;
            m.deck(deck);
            kappen::platte(deck, &mut m.kappen);
            if !fits(&m) {
                return None;
            }
        }
        // CPU-Vorschau enthält bereits Licht. Putz im Shader erhält die
        // ursprüngliche Farbe und dieselbe Lichtfunktion wie Wandsegmente.
        // LAND-13 · Die Umgebung bekommt im Schnitt keine Kappen.
        let mut huellen = kappen::huellen(&sc.volumes[..sc.volumes.len() - sc.umfeld]);
        huellen.resize(sc.volumes.len(), kappen::Huelle::Offen);
        for ((lit, plain), huellen) in fast
            .volumes
            .chunks(STEP)
            .zip(sc.volumes.chunks(STEP))
            .zip(huellen.chunks(STEP))
        {
            m.faces.reserve(lit.len() * 3)?;
            for ((&(tri, rgb, _), &(_, source)), &h) in lit.iter().zip(plain).zip(huellen) {
                let [r, g, b] = if matches!(source, WHITE | [247, 248, 244]) {
                    source
                } else {
                    rgb
                };
                let rgb = [r, g, b, kappen::dreieck(source, h)];
                m.faces.tri(tri.map(|v| Point { p: pt(v), rgb }));
            }
            if !fits(&m) {
                return None;
            }
        }
        m.faces.seal();
        m.glass.extend(sc.panes.iter().map(Glass::from));
        for (i, seg) in sc
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| !heavy || l.weight >= 1.)
        {
            if link {
                m.links.stroke[i] = m.overlays.len() as u32
            }
            m.overlays.push(Symbol::from(seg))
        }
        for selected in [true, false] {
            for (marker, &(v, kind, picked)) in sc.markers.iter().enumerate() {
                if picked != selected {
                    continue;
                }
                let light = kind == Kind::Light;
                let rgb = if picked {
                    PETROL
                } else if light {
                    [165, 85, 11]
                } else {
                    [11, 100, 121]
                };
                m.overlays.push(Symbol {
                    owner: sc.marker_ids.get(marker).copied().unwrap_or(0),
                    a: point(v, if light { -1. } else { -2. }),
                    b: [if picked { 1. } else { 0. }, 0., 0.],
                    rgb: rgba(rgb),
                });
            }
            if selected {
                m.strokes_at[0] = m.overlays.len() as u32;
            }
        }
        m.strokes_at[1] = m.overlays.len() as u32;
        if heavy {
            for (i, seg) in sc.lines.iter().enumerate().filter(|(_, l)| l.weight < 1.) {
                if link {
                    m.links.stroke[i] = m.overlays.len() as u32
                }
                m.overlays.push(Symbol::from(seg))
            }
        } else {
            m.strokes_at[0] = m.strokes_at[1];
        }
        if bytes::<Body>(m.kappen.len()) > limit {
            m.kappen.clear();
        }
        m.need().fits(limit, budget).then_some(m)
    }
    fn line(&mut self, a: V, b: V, width: f32, rgb: Rgb) {
        self.overlays.push(Symbol {
            owner: 0,
            a: point(a, width),
            b: pt(b),
            rgb: rgba(rgb),
        });
    }
    fn tri(&mut self, t: [V; 3], rgb: Rgb) {
        let rgb = if matches!(rgb, WHITE | [247, 248, 244]) {
            [rgb[0], rgb[1], rgb[2], 0]
        } else {
            rgba(rgb)
        };
        self.faces.tri(t.map(|v| Point { p: pt(v), rgb }));
    }
    fn deck(&mut self, d: &Deck) {
        if d.triangles.is_empty() || d.outline.len() < 3 {
            return;
        }
        let (surface, concrete, trim) = if d.roof {
            ([164, 184, 194], [104, 128, 144], [71, 97, 114])
        } else if d.active {
            ([241, 232, 212], [88, 155, 167], PETROL)
        } else {
            ([232, 231, 222], [146, 166, 178], [185, 193, 192])
        };
        if let Some(faces) = &d.finish {
            for face in faces.iter() {
                self.tri(face.triangle, face.color(surface));
            }
        } else {
            for t in &d.triangles {
                self.tri(t.map(|p| p.z(d.top)), surface);
            }
        }
        let plain = (d.joint, d.joint, concrete);
        let slab = d.holz.unwrap_or([(d.low, d.joint, concrete), plain, plain]); // BIM-04
        for (ring, inside) in [
            (d.outline.as_slice(), false),
        ]
        .into_iter()
        .chain(d.wells.iter().map(|q| (q.as_slice(), true)))
        // BIM-11: Lufträume und Rücksprünge
        .chain(
            d.luft
                .iter()
                .map(|(ring, inside)| (ring.as_slice(), *inside)),
        ) {
            let edges = || {
                ring.iter()
                    .copied()
                    .zip(ring.iter().copied().cycle().skip(1))
            };
            let sign = edges().map(|(a, b)| a.side().dot(b)).sum::<f32>().signum()
                * if inside { -1. } else { 1. };
            for (a, b) in edges() {
                let e = b - a;
                if e.len() < 0.00001 {
                    continue;
                }
                let light = (e.side() * (-sign / e.len())).dot(V(-0.49, 0.81, 0.));
                for (lo, hi, rgb) in slab.into_iter().chain([(d.joint, d.trim_top(), trim)]) {
                    if hi <= lo {
                        continue;
                    }
                    let color = mix(rgb, DARK, 0.22 - light * 0.16);
                    self.tri([a.z(lo), b.z(lo), b.z(hi)], color);
                    self.tri([a.z(lo), b.z(hi), a.z(hi)], color);
                }
                if d.active {
                    self.line(a.z(d.top), b.z(d.top), 1.55, [0, 125, 144]);
                }
            }
        }
    }
}
