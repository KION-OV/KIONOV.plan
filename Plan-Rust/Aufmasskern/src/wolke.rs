//! Streaming-Leser. Alle Ausgaben sind kartesisch in Metern mit Z nach oben.
//! Die E57-Pose und die LAS-Quantisierung gehen genau einmal ein.
use crate::Result;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::fs::File;
use std::io::{BufReader, Read, Seek};
pub mod example;
mod standard;
#[cfg(test)]
mod tests;
mod text;

pub type Xyz = [f64; 3];
const LIMIT: u64 = 2_000_000_000;
pub const MAX_M: f64 = 1.0e8;
const BAD: &str = "Unbekannte oder nicht lesbare Punktdatei.";
fn io(e: impl std::fmt::Display) -> String {
    format!("Punktdatei · {e}")
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Xyz,
    Ply,
    E57,
    Las,
    Laz,
}
impl Format {
    pub fn from_ext(s: &str) -> Result<Self> {
        match s.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "xyz" => Ok(Self::Xyz),
            "ply" => Ok(Self::Ply),
            "e57" => Ok(Self::E57),
            "las" => Ok(Self::Las),
            "laz" => Ok(Self::Laz),
            _ => Err("Bitte eine E57-, LAS-, LAZ-, PLY- oder XYZ-Datei auswählen.".into()),
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            Self::Xyz => "xyz",
            Self::Ply => "ply",
            Self::E57 => "e57",
            Self::Las => "las",
            Self::Laz => "laz",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Unit {
    #[default]
    Metre,
    Centimetre,
    Millimetre,
    Foot,
}
impl Unit {
    pub fn scale(self) -> f64 {
        match self {
            Self::Metre => 1.,
            Self::Centimetre => 0.01,
            Self::Millimetre => 0.001,
            Self::Foot => 0.3048,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Metre => "m",
            Self::Centimetre => "cm",
            Self::Millimetre => "mm",
            Self::Foot => "ft",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub count: u64,
    pub t: Xyz,
    /// Reihenfolge w, x, y, z
    pub q: [f64; 4],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Info {
    pub format: Format,
    pub unit: Unit,
    pub bytes: u64,
    pub records: u64,
    pub points: u64,
    pub min: Xyz,
    pub max: Xyz,
    pub colors: u64,
    /// LAS-Zahlencodierung vor der Umrechnung in Meter.
    pub las: Option<[Xyz; 2]>,
    /// Im E57 enthaltene Stationslagen in Metern, in Eingabereihenfolge.
    pub poses: Vec<Pose>,
}
impl Info {
    pub fn validate(&self) -> Result<()> {
        if self.points == 0
            || self.points > self.records
            || self.records > LIMIT
            || self.bytes == 0
            || self.bytes > 128 * 1024 * 1024 * 1024
            || self.colors > self.points
            || !valid(self.min)
            || !valid(self.max)
            || (0..3).any(|i| self.min[i] > self.max[i])
        {
            return Err("Die Punktanzahl oder der Messbereich stimmt nicht.".into());
        }
        if self.las.is_some() != matches!(self.format, Format::Las | Format::Laz)
            || self
                .las
                .is_some_and(|[k, d]| !valid(k) || !valid(d) || k.iter().any(|s| *s <= 0.))
        {
            return Err("Ungültige LAS-Skalierung.".into());
        }
        if self.format == Format::E57 {
            if self.unit != Unit::Metre
                || self.poses.is_empty()
                || self.poses.len() > 4096
                || self
                    .poses
                    .iter()
                    .any(|p| p.count > LIMIT || !valid(p.t) || !unit_quaternion(p.q))
                || self.poses.iter().map(|p| p.count).sum::<u64>() != self.records
            {
                return Err("Die E57-Stationslagen sind unvollständig oder ungültig.".into());
            }
        } else if !self.poses.is_empty() {
            return Err("Unerwartete Stationslagen.".into());
        }
        Ok(())
    }
}
pub fn valid(p: Xyz) -> bool {
    p.iter().all(|v| v.abs() <= MAX_M)
}
fn unit_quaternion(q: [f64; 4]) -> bool {
    (q.iter().map(|a| a * a).sum::<f64>() - 1.).abs() < 1e-6
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub xyz: Xyz,
    pub rgb: Option<[u8; 3]>,
    pub row: u64,
    pub scan: u16,
}

struct Collector<'a> {
    info: Info,
    scan: u16,
    emit: &'a mut dyn FnMut(Point) -> Result<()>,
    progress: &'a mut dyn FnMut(u64, u64) -> Result<()>,
    total: u64,
}
impl Collector<'_> {
    fn tick(&mut self) -> Result<()> {
        if self.info.records >= LIMIT {
            return Err("Dieser Scan überschreitet zwei Milliarden Datensätze.".into());
        }
        self.info.records += 1;
        if self.info.records & 4095 == 0 {
            (self.progress)(self.info.records, self.total)?
        }
        Ok(())
    }
    fn add(&mut self, p: Xyz, rgb: Option<[u8; 3]>) -> Result<()> {
        self.tick()?;
        let xyz = p.map(|n| n * self.info.unit.scale());
        if !valid(xyz) {
            return Err(format!(
                "Punkt {} liegt außerhalb des Koordinatenbereichs. Bitte die Einheit prüfen.",
                self.info.records
            ));
        }
        for (i, &n) in xyz.iter().enumerate() {
            self.info.min[i] = self.info.min[i].min(n);
            self.info.max[i] = self.info.max[i].max(n);
        }
        self.info.points += 1;
        self.info.colors += rgb.is_some() as u64;
        (self.emit)(Point {
            xyz,
            rgb,
            row: self.info.records,
            scan: self.scan,
        })
    }
}
/// Der Aufrufer kann Daten beim Lesen direkt räumlich aufteilen und den Vorgang abbrechen.
pub fn read(
    mut file: impl Read + Seek + Send + Sync + 'static,
    format: Format,
    unit: Unit,
    mut progress: impl FnMut(u64, u64) -> Result<()>,
    mut emit: impl FnMut(Point) -> Result<()>,
) -> Result<Info> {
    let bytes = file.seek(std::io::SeekFrom::End(0)).map_err(io)?;
    if bytes == 0 || bytes > 128 * 1024 * 1024 * 1024 {
        return Err(BAD.into());
    }
    let mut f = BufReader::with_capacity(256 * 1024, file);
    f.rewind().map_err(io)?;
    let mut c = Collector {
        info: Info {
            format,
            unit,
            bytes,
            points: 0,
            colors: 0,
            records: 0,
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
            las: None,
            poses: Vec::new(),
        },
        scan: 0,
        emit: &mut emit,
        progress: &mut progress,
        total: 0,
    };
    (c.progress)(0, 0)?;
    match format {
        Format::Xyz => text::xyz(f, &mut c)?,
        Format::Ply => text::ply(f, &mut c)?,
        Format::Las | Format::Laz => standard::las(f, &mut c)?,
        Format::E57 => standard::e57(f, &mut c)?,
    }
    if c.total > 0 && c.total != c.info.records {
        return Err("Die Anzahl der Punkte weicht von der Dateiangabe ab.".into());
    }
    c.info.validate()?;
    (c.progress)(c.info.records, c.info.records)?;
    Ok(c.info)
}
/// Reservoir mit reproduzierbarer Auswahl. Die Spitzenbelegung hängt vom Budget ab.
pub struct Sample {
    pub points: Vec<Point>,
    n: u64,
    max: usize,
}
impl Sample {
    pub fn new(max: usize) -> Self {
        Self {
            points: Vec::with_capacity(max.min(262144)),
            n: 0,
            max,
        }
    }
    pub fn offer(&mut self, p: Point) {
        self.n += 1;
        if self.points.len() < self.max {
            self.points.push(p)
        } else {
            let mut k = self.n.wrapping_mul(0x9E3779B97F4A7C15);
            k = (k ^ (k >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            k = (k ^ (k >> 27)).wrapping_mul(0x94D049BB133111EB);
            let j = ((k ^ (k >> 31)) % self.n) as usize;
            if j < self.max {
                self.points[j] = p
            }
        }
    }
    pub fn finish(mut self) -> Vec<Point> {
        self.points.sort_unstable_by_key(|p| p.row);
        self.points
    }
}
