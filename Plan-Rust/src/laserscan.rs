//! Vom unveränderten Aufnahmebeleg zum gemeinsam überprüfbaren Scanstand.
use crate::{
    app::Plan,
    aufnahme::{
        depot::Progress,
        lokal::{self, Input, Original, Prepared},
        Library,
    },
    vermessung::Placement,
};
use aufmasskern::{
    passung::{self, Mark, Report, Rigid, Role},
    wolke::{self, Format, Info, Point, Sample, Unit, Xyz},
    Result,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
pub(crate) mod anschluss;
pub(crate) mod befund;
pub(crate) mod dialog;
pub(crate) mod kandidaten; // AUF-15
pub(crate) mod modell;
pub(crate) mod probe;
mod punktliste;
#[cfg(test)]
mod tests;
pub(crate) mod wolken;

pub(crate) const BUDGET: usize = 49152;
const EXTS: &[&str] = &["e57", "las", "laz", "ply", "xyz"];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scan {
    pub hash: String,
    pub info: Info,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pair {
    pub source: Scan,
    pub fit: Report,
    pub digest: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Frame {
    #[default]
    Station,
    Local {
        at: Xyz,
        angle: f64,
    },
    Grid {
        code: String,
        height: String,
        placement: Placement,
    },
}
/// KI-09: Messkoordinate im Zeichenmaß. Ein im aktiven Geschoss übernommener
/// Raum desselben Scans geht vor. `None`, solange die Lage offen ist.
pub(crate) fn im_plan(p: &Plan, scan: &str, bezug: &Frame, ort: Xyz) -> Option<Xyz> {
    if !bezug.current(p) {
        return None;
    }
    p.book
        .stock
        .lage(scan, bezug, &p.book, ort)
        .or_else(|| bezug.plan(ort))
}
impl Frame {
    fn validate(&self) -> Result<()> {
        match self {
            Self::Station => Ok(()),
            Self::Local { at, angle } if wolke::valid(*at) && (-360. ..=360.).contains(angle) => {
                Ok(())
            }
            Self::Grid {
                code,
                height,
                placement,
            } if !code.trim().is_empty()
                && !height.trim().is_empty()
                && code.len() < 1024
                && height.len() < 1024 =>
            {
                placement.validate()
            }
            _ => Err("Bezug des Scans prüfen.".into()),
        }
    }
    /// In die CAD-Achsen wechseln. Lokales Zeichnungs-Y zeigt nach unten.
    pub(crate) fn plan(&self, [x, y, z]: Xyz) -> Option<Xyz> {
        match self {
            Self::Station => None,
            Self::Local { at, angle } => {
                let (s, c) = angle.to_radians().sin_cos();
                Some([at[0] + x * c - y * s, at[1] - x * s - y * c, at[2] + z])
            }
            Self::Grid { placement, .. } => Some(placement.inverse([x, y, z])),
        }
    }
    pub fn current(&self, p: &Plan) -> bool {
        match self {
            Self::Grid {
                code,
                height,
                placement,
            } => p.book.coordinates.as_ref().is_some_and(|s| {
                &s.crs == code && &s.height == height && &s.placement == placement
            }),
            _ => true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    pub reference: Scan,
    pub pair: Option<Pair>,
    pub frame: Frame,
}
impl Scan {
    fn validate(&self, m: &Library) -> Result<()> {
        self.info.validate()?;
        let f = lokal::find(m, &self.hash)
            .ok_or("Das Original des Laserscans fehlt im Verzeichnis.")?;
        if f.bytes != self.info.bytes || f.ext != self.info.format.ext() {
            return Err("Datei und Aufnahmeverzeichnis stimmen nicht überein.".into());
        }
        Ok(())
    }
}
impl Record {
    fn validate(&self, m: &Library) -> Result<()> {
        self.reference.validate(m)?;
        self.frame.validate()?;
        if let Some(pair) = &self.pair {
            pair.source.validate(m)?;
            if pair.fit.marks.iter().any(|p| !punktliste::safe(&p.id))
                || self.reference.hash == pair.source.hash
                || pair.fit.source as u64 > pair.source.info.points
                || pair.fit.target as u64 > self.reference.info.points
                || pair.fit.digest()? != pair.digest
            {
                return Err(
                    "Die zwei Stationen oder ihre Einpassung sind nicht eindeutig belegt.".into(),
                );
            }
        }
        Ok(())
    }
    fn matches(&self, other: &Self) -> bool {
        self.reference.hash == other.reference.hash
            && self.pair.as_ref().map(|p| &p.source.hash)
                == other.pair.as_ref().map(|p| &p.source.hash)
    }
    fn sources(&self) -> impl Iterator<Item = &Scan> {
        std::iter::once(&self.reference).chain(self.pair.as_ref().map(|p| &p.source))
    }
    pub fn pose(&self) -> Rigid {
        self.pair.as_ref().map(|p| p.fit.pose()).unwrap_or_default()
    }
    fn issue(&self) -> Option<String> {
        self.pair.as_ref().and_then(|p| p.fit.issue())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Register(Vec<Record>);
impl Register {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn validate(&self, m: &Library) -> Result<()> {
        if self.0.len() > 128 {
            return Err("Zu viele Scanvergleiche in einem Modell.".into());
        }
        for (i, s) in self.0.iter().enumerate() {
            s.validate(m)?;
            if self.0[..i].iter().any(|q| q.matches(s)) {
                return Err("Doppelte Scanverbindung.".into());
            }
        }
        Ok(())
    }
    fn updated(&self, item: Record) -> Self {
        let mut next = self.clone();
        next.0.retain(|q| !q.matches(&item));
        next.0.push(item);
        next
    }
}
#[derive(Clone)]
struct Loaded {
    original: Original,
    scan: Scan,
    points: Arc<Vec<Point>>,
}
impl Loaded {
    fn get(input: Input, unit: Unit, progress: &Progress) -> Result<Self> {
        let format = Format::from_ext(&input.ext)?;
        let original = input.inspect(progress, crate::aufnahme::MAX_MEDIA)?;
        let mut sampler = Sample::new(BUDGET);
        let mut last = 0;
        let info = wolke::read(
            original.input.reader()?,
            format,
            unit,
            |n, all| {
                if n == 0 || last == 0 || progress.counts().1 != all {
                    last = 0;
                    progress.start(all)
                }
                progress.add(n.saturating_sub(last) as usize);
                last = n;
                progress.check()
            },
            |p| {
                sampler.offer(p);
                Ok(())
            },
        )?;
        if info.bytes != original.capture.bytes {
            return Err("Die Punktdatei wurde beim Lesen verändert.".into());
        }
        let hash = original.hash.clone();
        Ok(Self {
            original,
            scan: Scan { hash, info },
            points: Arc::new(sampler.finish()),
        })
    }
    fn points(&self) -> Vec<Xyz> {
        self.points.iter().map(|p| p.xyz).collect()
    }
}
#[derive(Clone, Default)]
struct Scene {
    base: Option<Loaded>,
    other: Option<Loaded>,
    ties: Vec<Mark>,
    fit: Option<Report>,
    refine: bool,
    frame: Frame,
}
impl Scene {
    fn pose(&self) -> Rigid {
        self.fit.as_ref().map(|f| f.pose()).unwrap_or_default()
    }
    fn fit(&mut self, pr: &Progress) -> Result<()> {
        let a = self.other.as_ref().ok_or("Zweiten Scan öffnen.")?;
        let b = self
            .base
            .as_ref()
            .ok_or("Zuerst einen Bezugsscan öffnen.")?;
        if a.scan.hash == b.scan.hash {
            return Err("Zwei unterschiedliche Scanpositionen auswählen.".into());
        }
        if self.ties.iter().any(|p| !punktliste::safe(&p.id)) {
            return Err("Kurzen, eindeutigen Punktnamen eingeben.".into());
        }
        pr.start(25);
        let mut step = 0;
        self.fit = Some(passung::register(
            &a.points(),
            &b.points(),
            self.ties.clone(),
            self.refine,
            |k| {
                if k > step {
                    pr.add(k - step);
                    step = k
                }
                pr.check()
            },
        )?);
        Ok(())
    }
    fn record(&self) -> Result<Record> {
        let base = self.base.as_ref().ok_or("Bezugsscan öffnen.")?;
        let pair = if let Some(other) = &self.other {
            let report = self
                .fit
                .as_ref()
                .ok_or("Zwei Stationen zuerst einpassen.")?;
            if self.ties != report.marks || self.refine != report.refine {
                return Err("Nach der Änderung erneut einpassen.".into());
            }
            Some(Pair {
                source: other.scan.clone(),
                digest: report.digest()?,
                fit: report.clone(),
            })
        } else {
            None
        };
        self.frame.validate()?;
        Ok(Record {
            reference: base.scan.clone(),
            pair,
            frame: self.frame.clone(),
        })
    }
    fn reopen(path: &std::path::Path, m: &Library, record: &Record, pr: &Progress) -> Result<Self> {
        record.validate(m)?;
        let mut scans = Vec::new();
        for src in record.sources() {
            let cap = lokal::find(m, &src.hash).ok_or("Quellbeleg fehlt.")?;
            let scan = Loaded::get(Input::existing(path, cap, &src.hash), src.info.unit, pr)?;
            if scan.scan != *src {
                return Err("Die Rohdaten stimmen nicht mit dem letzten Scanstand überein.".into());
            }
            scans.push(scan);
        }
        let mut s = Self {
            base: Some(scans.remove(0)),
            other: scans.pop(),
            frame: record.frame.clone(),
            ..Self::default()
        };
        if let Some(pair) = &record.pair {
            s.ties = pair.fit.marks.clone();
            s.refine = pair.fit.refine;
            s.fit = Some(pair.fit.clone());
        }
        Ok(s)
    }
    fn originals(&self) -> Vec<Original> {
        self.base
            .iter()
            .chain(self.other.iter())
            .map(|x| x.original.clone())
            .collect()
    }
    fn sample(pr: &Progress) -> Result<Self> {
        let mut s = Self {
            ties: passung::example(),
            refine: true,
            ..Self::default()
        };
        // Wie in der unabhängigen Gegenprobe sind die Passmarken leicht versetzt.
        for m in s.ties.iter_mut().filter(|m| m.role == Role::Anchor) {
            m.target[0] += 0.003;
            m.target[2] -= 0.002;
        }
        for i in 0..2 {
            let second = i == 1;
            let name = if second {
                "Eingang-B.ply"
            } else {
                "Erdgeschoss-A.ply"
            };
            let mut bytes = Vec::new();
            wolke::example::ply(&mut bytes, &wolke::example::room(second), false)?;
            let scan = Loaded::get(Input::example(name, bytes), Unit::Metre, pr)?;
            if second {
                s.other = Some(scan)
            } else {
                s.base = Some(scan)
            }
        }
        Ok(s)
    }
}
impl Plan {
    fn commit_scans(
        &mut self,
        expected: &Register,
        record: Record,
        prepared: Prepared,
    ) -> Result<()> {
        prepared.check(self)?;
        if &self.book.scans != expected || !record.frame.current(self) {
            return Err(
                "Der Scanstand oder Vermessungsbezug hat sich geändert. Erneut prüfen.".into(),
            );
        }
        let mut b = self.book.clone();
        b.scans = expected.updated(record);
        b.media = prepared.library;
        b.scans.validate(&b.media)?;
        if b == self.book {
            return Err("Dieser Scanstand ist bereits vorhanden.".into());
        }
        prepared.stage.publish()?;
        self.try_commit_all(self.doc.clone(), b, false)
    }
}
