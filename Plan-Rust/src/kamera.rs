//! Aufmaß / Kamera. Belege und Schätzwerte bleiben unterscheidbar.
//! Die für eine Kontrollprobe zurückgehaltenen Punkte werden weder für
//! Homografie, Posen noch für den Ausgleich der Optik verwendet.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub(crate) mod dialog;
mod linse;

mod ausgleich;
pub(crate) mod bilder;
mod messfeld;
pub(crate) mod probe;
pub(crate) use linse::Lens;
#[cfg(test)]
mod tests;
type Result<T> = std::result::Result<T, String>;
type Point = [f64; 2];
const NX: usize = 8;
const NY: usize = 6;
const COUNT: usize = NX * NY;
fn board(i: usize) -> Point {
    [(i % NX) as f64 - 3.5, (i / NX) as f64 - 2.5]
}
fn control(i: usize) -> bool {
    matches!(i, 1 | 6 | 10 | 13 | 19 | 20 | 25 | 30 | 36 | 41 | 46)
}
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Photo {
    name: String,
    digest: String,
    size: [u32; 2],
    centers: Vec<Point>,
}
fn text_ok(s: &str, n: usize) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.chars().count() <= n
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
impl Photo {
    fn check(&self) -> Result<()> {
        if self.centers.len() != COUNT
            || !text_ok(&self.name, 255)
            || self.name.contains(['/', '\\'])
            || self.digest.len() != 64
            || !self
                .digest
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
        {
            return Err("Angaben zum Foto oder Messfeld fehlen.".into());
        }
        let [w, h] = self.size;
        if w.min(h) < 64 || w.max(h) > 16384 || w as u64 * h as u64 > 48_000_000 {
            return Err("Bildgröße ungültig.".into());
        }
        let mut sign = 0.;
        for (i, &p) in self.centers.iter().enumerate() {
            if !(0.0..w as f64).contains(&p[0])
                || !(0.0..h as f64).contains(&p[1])
                || self.centers[..i].iter().any(|&v| distance(v, p) < 3.0)
            {
                return Err("Messpunkte fehlen, liegen außerhalb des Bildes oder sind zu dicht beieinander.".into());
            }
            if i % NX != NX - 1 && i / NX != NY - 1 {
                let [a, b] = self.centers[i + 1];
                let [c, d] = self.centers[i + NX];
                let cross = (a - p[0]) * (d - p[1]) - (b - p[1]) * (c - p[0]);
                if cross.abs() < 9. || sign * cross < 0. {
                    return Err(
                        "Das Raster ist gespiegelt oder enthält eine falsche Punktreihenfolge."
                            .into(),
                    );
                }
                sign = cross.signum();
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    photo: Photo,
    /// Achse × Winkel und Translation in Einheiten des gedruckten Rasters.
    pose: [f64; 6],
}
#[derive(Debug, Clone, Copy)]
struct Quality {
    rms: f64,
    p95: f64,
    worst: f64,
    train: usize,
    hold: usize,
}
fn quality(lens: Lens, samples: &[Sample]) -> Result<Quality> {
    if !(5..=24).contains(&samples.len()) {
        return Err("Fünf bis 24 Aufnahmen aus unterschiedlichen Perspektiven verwenden.".into());
    }
    let mut ids = BTreeSet::new();
    let mut train = 0;
    let mut sum = 0.;
    let mut hold = Vec::new();
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut normal = vec![];
    for s in samples {
        s.photo.check()?;
        if s.photo.size != lens.size
            || !ids.insert(&s.photo.digest)
            || s.pose.iter().any(|v| !v.is_finite() || v.abs() > 100_000.)
        {
            return Err("Aufnahme, Bildformat oder Kamerapose ist ungültig.".into());
        }
        let r = nalgebra::Rotation3::new(nalgebra::Vector3::new(s.pose[0], s.pose[1], s.pose[2]));
        normal.push(r * nalgebra::Vector3::z());
        for (i, &pixel) in s.photo.centers.iter().enumerate() {
            let q = ausgleich::predict(lens, &s.pose, i)
                .ok_or("Das Messfeld liegt hinter der Kamera.")?;
            let err = distance(pixel, q);
            if !err.is_finite() {
                return Err("Die Projektion enthält ungültige Zahlen.".into());
            }
            if control(i) {
                hold.push(err)
            } else {
                train += 1;
                sum += err * err;
                for k in 0..2 {
                    min[k] = min[k].min(pixel[k]);
                    max[k] = max[k].max(pixel[k]);
                }
            }
        }
    }
    let mean: nalgebra::Vector3<f64> =
        normal.iter().copied().sum::<nalgebra::Vector3<f64>>() / normal.len() as f64;
    let mut xx = 0.;
    let mut xy = 0.;
    let mut yy = 0.;
    for a in &normal {
        let d = a - mean;
        xx += d.x * d.x;
        xy += d.x * d.y;
        yy += d.y * d.y;
    }
    let spread =
        (xx + yy - ((xx - yy) * (xx - yy) + 4. * xy * xy).sqrt()) / (2. * normal.len() as f64);
    if spread < 0.003 {
        return Err(
            "Das Feld in zwei Richtungen kippen. Gleichartige Ansichten reichen nicht aus.".into(),
        );
    }
    if (0..2).any(|i| (max[i] - min[i]) / f64::from(lens.size[i]) < 0.39) {
        return Err("Die Bildränder fehlen. Das Messfeld auch in den Ecken aufnehmen.".into());
    }
    hold.sort_by(f64::total_cmp);
    let p95 = hold[(hold.len() * 95).div_ceil(100) - 1];
    let worst = *hold.last().unwrap();
    let rms = (sum / train as f64).sqrt();
    if rms > 1.5 || p95 > 2. || worst > 4. {
        return Err(format!("Die Bildprüfung weicht zu stark ab. Anpassung {rms:.2} px, Kontrolle p95 {p95:.2} px, Maximum {worst:.2} px. Punktzuordnung prüfen."));
    }
    Ok(Quality {
        rms,
        p95,
        worst,
        train,
        hold: hold.len(),
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Origin {
    Manual,
    Measured,
    Example,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile {
    pub(crate) label: String,
    pub(crate) lens: Lens,
    origin: Origin,
    spacing_mm: Option<f64>,
    samples: Vec<Sample>,
}
impl Profile {
    pub(crate) fn validate(&self) -> Result<()> {
        if !text_ok(&self.label, 80) {
            return Err("Dem Kameraprofil eine Bezeichnung geben.".into());
        }
        self.lens.validate()?;
        match self.origin {
            Origin::Manual if self.spacing_mm.is_none() && self.samples.is_empty() => (),
            Origin::Measured | Origin::Example
                if self.spacing_mm.is_some_and(|s| (1.0..=500.).contains(&s)) =>
            {
                quality(self.lens, &self.samples)?;
            }
            _ => return Err("Kameraprofil und Nachweis passen nicht zusammen.".into()),
        }
        Ok(())
    }
    pub(crate) fn usable(&self, size: [u32; 2]) -> Result<Lens> {
        self.validate()?;
        if self.origin == Origin::Example {
            return Err("Das Übungsprofil gilt nur für die synthetischen Testbilder.".into());
        }
        if self.lens.size != size {
            return Err("Die Aufnahme hat eine andere Bildgröße als das Kameraprofil.".into());
        }
        Ok(self.lens)
    }
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Catalog {
    items: Vec<Profile>,
    active: usize,
}
impl Catalog {
    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty() && self.active == 0
    }
    pub(crate) fn current(&self) -> Option<&Profile> {
        self.items.get(self.active)
    }
    pub(crate) fn validate(&self) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        if self.items.len() > 16 || self.active >= self.items.len() {
            return Err("Höchstens 16 Kameraprofile pro Projekt. Aktives Profil prüfen.".into());
        }
        let mut names = BTreeSet::new();
        for p in &self.items {
            if !names.insert(p.label.to_lowercase()) {
                return Err("Eindeutige Namen für die Kameraprofile wählen.".into());
            }
            p.validate()?;
        }
        Ok(())
    }
    fn named(&self, name: &str) -> Option<usize> {
        self.items
            .iter()
            .position(|v| v.label.to_lowercase() == name.to_lowercase())
    }
    fn insert(&self, p: Profile) -> Result<Self> {
        let mut out = self.clone();
        if let Some(i) = self.named(&p.label) {
            out.active = i;
            out.items[i] = p;
        } else {
            out.active = out.items.len();
            out.items.push(p)
        }
        out.validate()?;
        Ok(out)
    }
}
impl crate::app::Plan {
    fn apply_camera(&mut self, old: &Catalog, profile: Profile) -> Result<()> {
        if &self.book.cameras != old || self.proposal.is_some() || self.job.is_some() {
            return Err(
                "Kamerastand geändert oder Planungsauftrag offen. Vor der Übernahme erneut prüfen."
                    .into(),
            );
        }
        let mut b = self.book.clone();
        b.cameras = old.insert(profile)?;
        self.try_commit_all(self.doc.clone(), b, false)
    }
}
impl Profile {
    fn fit(
        label: &str,
        spacing_mm: f64,
        origin: Origin,
        photos: &[Photo],
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<Self> {
        let (lens, samples) = ausgleich::fit(photos, stop)?;
        let p = Self {
            label: label.trim().into(),
            lens,
            origin,
            spacing_mm: Some(spacing_mm),
            samples,
        };
        p.validate()?;
        Ok(p)
    }
}
