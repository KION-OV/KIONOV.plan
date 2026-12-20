//! Räumlicher Zwischenspeicher. Ein Block enthält unveränderte Messpunkte
//! mit der ursprünglichen Quellnummer. Auch die Übersicht ist eine Stichprobe
//! echter Punkte. Die GPU bekommt davon nur eine relative f32-Darstellung.
use crate::{
    wolke::{valid, Point, Sample, Unit, Xyz},
    Result,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
mod codec;
pub mod haus;
#[cfg(test)]
mod tests;

const HEADER: &[u8; 8] = b"KPLTILE1";
const FOOTER: usize = 8 + 32;
const MAX_INDEX: usize = 64 * 1024 * 1024;
const MAX_PAGES: usize = 250_000;
pub const OVERVIEW: usize = 98_304;
const TILE: usize = 8_192;
const STAGE: usize = 1_048_576;
const BAD: &str =
    "Die Punktkacheln sind unvollständig oder passen nicht zum Scan. Bitte neu aufbauen.";
fn io(e: impl std::fmt::Display) -> String {
    format!("Punktkacheln · {e}")
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bounds {
    pub min: Xyz,
    pub max: Xyz,
}
impl Bounds {
    fn point(p: Xyz) -> Self {
        Self { min: p, max: p }
    }
    fn add(&mut self, p: Xyz) {
        for k in 0..3 {
            self.min[k] = self.min[k].min(p[k]);
            self.max[k] = self.max[k].max(p[k])
        }
    }
    fn check(&self) -> bool {
        valid(self.min) && valid(self.max) && (0..3).all(|k| self.max[k] >= self.min[k])
    }
    pub fn contains(&self, p: Xyz) -> bool {
        (0..3).all(|k| self.min[k] <= p[k] && p[k] <= self.max[k])
    }
    pub fn center(&self) -> Xyz {
        std::array::from_fn(|i| (self.min[i] + self.max[i]) * 0.5)
    }
    pub fn size(&self) -> Xyz {
        std::array::from_fn(|i| self.max[i] - self.min[i])
    }
    pub fn span(&self) -> f64 {
        self.size().into_iter().fold(0., f64::max)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub hash: String,
    pub unit: Unit,
    pub bounds: Bounds,
    pub points: u64,
    pub records: u64,
}
impl Source {
    pub fn from_scan(hash: &str, info: &crate::wolke::Info) -> Self {
        Self {
            hash: hash.to_owned(),
            unit: info.unit,
            bounds: Bounds {
                min: info.min,
                max: info.max,
            },
            points: info.points,
            records: info.records,
        }
    }
    fn valid(&self) -> bool {
        self.hash.len() == 64
            && self.hash.bytes().all(|b| b.is_ascii_hexdigit())
            && self.bounds.check()
            && self.points > 0
            && self.points <= self.records
            && self.records <= 2_000_000_000
    }
    pub fn name(&self) -> Result<String> {
        if !self.valid() {
            return Err(BAD.into());
        }
        Ok(format!(
            "{}-{}-01.kpc",
            self.hash,
            self.unit.scale().to_bits()
        ))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub bounds: Bounds,
    pub count: u32,
    start: u64,
    bytes: u32,
    sha: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    source: Source,
    pages: Vec<Page>,
    first: Page,
}
impl Index {
    fn validate(&self, source: &Source, tail: u64) -> Result<()> {
        if &self.source != source
            || !source.valid()
            || self.pages.is_empty()
            || self.pages.len() > MAX_PAGES
            || self.first.count != source.points.min(OVERVIEW as u64) as u32
        {
            return Err(BAD.into());
        }
        let mut start = HEADER.len() as u64;
        let mut total = 0u64;
        let mut bounds = Bounds::point(self.pages[0].bounds.min);
        for (i, p) in self.pages.iter().chain([&self.first]).enumerate() {
            let tile = i < self.pages.len();
            if p.start != start
                || p.count == 0
                || (tile && p.count as usize > TILE)
                || p.bytes == 0
                || p.bytes as usize > p.count as usize * 42 + 4096
                || !p.bounds.check()
                || !source.bounds.contains(p.bounds.min)
                || !source.bounds.contains(p.bounds.max)
                || p.sha.len() != 64
                || !p.sha.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(BAD.into());
            }
            if tile {
                total += u64::from(p.count);
                bounds.add(p.bounds.min);
                bounds.add(p.bounds.max);
            }
            start += u64::from(p.bytes)
        }
        if start != tail || total != source.points || bounds != source.bounds {
            return Err(BAD.into());
        }
        Ok(())
    }
}
/// Die Anzahl gleichzeitig offener räumlicher Gruppen hängt nur von den
/// Ausdehnungen und der geplanten Größe ab. Keine Reservierung je Messpunkt.
struct Grid {
    origin: Xyz,
    mul: Xyz,
    bins: [usize; 3],
}
impl Grid {
    fn new(s: &Source) -> Self {
        let d = s.bounds.size();
        let mut bins = [1usize; 3];
        let goal = (s.points.div_ceil(TILE as u64) as usize).clamp(1, 768);
        loop {
            let a = (0..3)
                .max_by(|&i, &j| (d[i] / bins[i] as f64).total_cmp(&(d[j] / bins[j] as f64)))
                .unwrap();
            let n = bins.iter().product::<usize>();
            if d[a] < 1e-8 || n >= goal || n + n / bins[a] > 850 || bins[a] == 128 {
                break;
            }
            bins[a] += 1;
        }
        let mul = std::array::from_fn(|k| {
            if bins[k] == 1 {
                0.
            } else {
                bins[k] as f64 / d[k]
            }
        });
        Self {
            origin: s.bounds.min,
            mul,
            bins,
        }
    }
    fn key(&self, q: Xyz) -> usize {
        let mut idx = 0;
        for k in 0..3 {
            idx = idx * self.bins[k]
                + (((q[k] - self.origin[k]) * self.mul[k]) as usize).min(self.bins[k] - 1)
        }
        idx
    }
}

pub struct Writer<W: Write> {
    out: BufWriter<W>,
    offset: u64,
    source: Source,
    grid: Grid,
    buckets: Vec<Vec<Point>>,
    pending: usize,
    count: u64,
    last: u64,
    overview: Sample,
    pages: Vec<Page>,
}
impl<W: Write> Writer<W> {
    pub fn new(out: W, source: Source) -> Result<Self> {
        if !source.valid() {
            return Err(BAD.into());
        }
        let grid = Grid::new(&source);
        let mut out = BufWriter::with_capacity(256 * 1024, out);
        out.write_all(HEADER).map_err(io)?;
        let buckets = vec![Vec::new(); grid.bins.iter().product()];
        Ok(Self {
            out,
            offset: HEADER.len() as u64,
            source,
            grid,
            buckets,
            pending: 0,
            count: 0,
            last: 0,
            overview: Sample::new(OVERVIEW),
            pages: Vec::new(),
        })
    }
    pub fn push(&mut self, p: Point) -> Result<()> {
        if self.count >= self.source.points
            || p.row <= self.last
            || p.row > self.source.records
            || p.scan > 4096
            || !self.source.bounds.contains(p.xyz)
        {
            return Err(
                "Messgebiet, Reihenfolge oder Punktzahl hat sich während des Aufbaus geändert."
                    .into(),
            );
        }
        self.overview.offer(p);
        self.count += 1;
        self.last = p.row;
        let key = self.grid.key(p.xyz);
        self.buckets[key].push(p);
        self.pending += 1;
        if self.buckets[key].len() >= TILE {
            self.flush(key)?
        }
        if self.pending >= STAGE {
            // Größte Belegungen zuerst, damit auch zufällig sortierte Dateien begrenzt bleiben.
            let mut active = (0..self.buckets.len()).collect::<Vec<_>>();
            active.sort_unstable_by_key(|&i| std::cmp::Reverse(self.buckets[i].len()));
            for idx in active {
                self.flush(idx)?;
                if self.pending <= STAGE * 3 / 4 {
                    break;
                }
            }
        }
        Ok(())
    }
    fn flush(&mut self, k: usize) -> Result<()> {
        if self.buckets[k].is_empty() {
            return Ok(());
        }
        if self.pages.len() == MAX_PAGES {
            return Err(
                "Die Anzahl der Kacheln ist zu groß. Bitte den Scan räumlich aufteilen.".into(),
            );
        }
        let data = std::mem::take(&mut self.buckets[k]);
        self.pending -= data.len();
        let page = self.write_page(&data)?;
        self.pages.push(page);
        Ok(())
    }
    fn write_page(&mut self, data: &[Point]) -> Result<Page> {
        let mut bounds = Bounds::point(data[0].xyz);
        for p in data.iter().skip(1) {
            bounds.add(p.xyz)
        }
        let compressed = codec::pack(data)?;
        let page = Page {
            bounds,
            count: data.len() as u32,
            start: self.offset,
            bytes: compressed.len() as u32,
            sha: format!("{:x}", Sha256::digest(&compressed)),
        };
        self.out.write_all(&compressed).map_err(io)?;
        self.offset += compressed.len() as u64;
        Ok(page)
    }
    pub fn finish(mut self) -> Result<W> {
        if self.count != self.source.points {
            return Err("Nicht alle Punkte wurden gelesen.".into());
        }
        for k in 0..self.buckets.len() {
            self.flush(k)?
        }
        let data = std::mem::replace(&mut self.overview, Sample::new(0)).finish();
        let first = self.write_page(&data)?;
        let index = Index {
            source: self.source,
            pages: self.pages,
            first,
        };
        index.validate(&index.source, self.offset)?;
        let raw = serde_json::to_vec(&index).map_err(io)?;
        if raw.len() > MAX_INDEX {
            return Err("Das räumliche Verzeichnis ist zu groß.".into());
        }
        let digest = Sha256::digest(&raw);
        self.out
            .write_all(&raw)
            .and_then(|_| self.out.write_all(&(raw.len() as u64).to_le_bytes()))
            .and_then(|_| self.out.write_all(&digest))
            .map_err(io)?;
        self.out.flush().map_err(io)?;
        self.out.into_inner().map_err(io)
    }
}
pub struct Reader<R = File> {
    file: R,
    index: Index,
}
impl Reader<File> {
    pub fn open(path: &Path, source: &Source) -> Result<Self> {
        Self::new(File::open(path).map_err(io)?, source)
    }
}
impl<R: Read + Seek> Reader<R> {
    pub fn new(mut file: R, source: &Source) -> Result<Self> {
        let mut head = [0; 8];
        file.seek(SeekFrom::Start(0))
            .and_then(|_| file.read_exact(&mut head))
            .map_err(io)?;
        if &head != HEADER {
            return Err(BAD.into());
        }
        let mut tail = [0; FOOTER];
        let pos = file.seek(SeekFrom::End(-(FOOTER as i64))).map_err(io)?;
        file.read_exact(&mut tail).map_err(io)?;
        let size = u64::from_le_bytes(tail[0..8].try_into().unwrap());
        if size > MAX_INDEX as u64 || size + 8 > pos {
            return Err(BAD.into());
        }
        let mut raw = vec![0; size as usize];
        file.seek(SeekFrom::Start(pos - size))
            .and_then(|_| file.read_exact(&mut raw))
            .map_err(io)?;
        if Sha256::digest(&raw)[..] != tail[8..] {
            return Err(BAD.into());
        }
        let index: Index = serde_json::from_slice(&raw).map_err(|_| BAD.to_string())?;
        index.validate(source, pos - size)?;
        Ok(Self { file, index })
    }
    pub fn pages(&self) -> &[Page] {
        &self.index.pages
    }
    pub fn overview(&mut self) -> Result<Vec<Point>> {
        let p = &self.index.first;
        codec::read(&mut self.file, p, self.index.source.records)
    }
    pub fn load(&mut self, id: usize) -> Result<Vec<Point>> {
        let p = self.index.pages.get(id).ok_or(BAD)?;
        codec::read(&mut self.file, p, self.index.source.records)
    }
}
