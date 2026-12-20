//! Aufmaß aus lokalen Bildreihen. Optische Übereinstimmung und metrische
//! Verwendbarkeit sind getrennte Aussagen.
use crate::{
    app::Plan,
    aufnahme::{
        depot::{self, Progress},
        lokal::{self, Input, Original, Prepared},
        Library,
    },
    kamera::Lens,
};
use aufmasskern::{
    bildfolge::{self as vision, Frame, Gray, Pair, Quality},
    Result,
};
use image::RgbImage;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;
pub(crate) mod anschluss;
pub(crate) mod dialog;
mod massstab;
pub(crate) mod messprobe;
pub(crate) mod oberflaeche;
pub(crate) mod probe;
pub(crate) mod raum;
mod spur;
#[cfg(test)]
mod tests;
mod video;

const MAX_IMAGES: usize = 60;
const EXTS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "mp4", "mov"];
fn movie(x: &str) -> bool {
    matches!(x, "mp4" | "mov")
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Clip {
    start: u32,
    fps: u32,
}
impl Default for Clip {
    fn default() -> Self {
        Self { start: 0, fps: 5 }
    }
}
impl Clip {
    fn validate(self) -> Result<()> {
        if self.start > 86400 || !matches!(self.fps, 1 | 2 | 5 | 10) {
            Err("Startzeit oder Bildrate des Ausschnitts prüfen.".into())
        } else {
            Ok(())
        }
    }
    fn time(self, index: usize) -> u64 {
        self.start as u64 * 1000 + 1000 * index as u64 / u64::from(self.fps)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
enum Rejected {
    Manual,
    Blur,
    Contrast,
    Few,
    Same,
    Overlap,
}
impl Rejected {
    fn label(self) -> &'static str {
        match self {
            Self::Manual => "Abgewählt",
            Self::Blur => "Unscharf",
            Self::Contrast => "Kontrast fehlt",
            Self::Few => "Zu wenig Merkmale",
            Self::Same => "Doppelbild",
            Self::Overlap => "Zu wenig Überlappung",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Observation {
    file: String,
    rgb_sha: String,
    original: [u32; 2],
    time_ms: Option<u64>,
    quality: Quality,
    reason: Option<Rejected>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Link {
    left: usize,
    right: usize,
    pair: Pair,
    removed: BTreeSet<usize>,
}
impl Link {
    fn active(&self) -> usize {
        self.pair.inliers.len().saturating_sub(self.removed.len())
    }
    fn check(&self, frames: &[Observation]) -> Result<()> {
        if self.left >= self.right
            || self.right >= frames.len()
            || self.pair.issue().is_some()
            || self.active() < 12
            || self.removed.iter().any(|&i| i >= self.pair.inliers.len())
            || !self
                .pair
                .validate(frames[self.left].quality, frames[self.right].quality)
        {
            return Err("Bildpaar unvollständig. Mindestens zwölf verteilte Zuordnungen je Übergang behalten.".into());
        }
        let mut cover = [0u64; 2];
        for (i, m) in self.pair.inliers.iter().enumerate() {
            if self.removed.contains(&i) {
                continue;
            }
            for (k, (xy, q)) in [
                (m.a, frames[self.left].quality),
                (m.b, frames[self.right].quality),
            ]
            .into_iter()
            .enumerate()
            {
                let x = (xy[0] * 8. / q.size[0] as f64).floor() as u32;
                let y = (xy[1] * 6. / q.size[1] as f64).floor() as u32;
                cover[k] |= 1u64 << (y.min(5) * 8 + x.min(7));
            }
        }
        if cover.iter().any(|bits| bits.count_ones() < 4) {
            return Err("Die verbliebenen Zuordnungen sind räumlich zu eng beieinander.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Selection {
    version: u8,
    frames: Vec<Observation>,
    links: Vec<Link>,
    clip: Option<Clip>,
    more: bool,
    lens: Option<Lens>,
    profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    depth: Option<raum::Reconstruction>,
    example: bool,
}
impl Selection {
    fn indices(&self) -> Vec<usize> {
        self.frames
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.reason.is_none().then_some(i))
            .collect()
    }
    fn active(&self) -> usize {
        self.links.iter().map(|l| l.active()).sum()
    }
    fn validate(&self, media: Option<&Library>) -> Result<()> {
        let bad = "Ungültiger Stand der Bildfolge.";
        if self.version != 1
            || self.frames.len() > MAX_IMAGES
            || self.frames.len() < 2
            || self.more && self.clip.is_none()
        {
            return Err(bad.into());
        }
        if let Some(clip) = self.clip {
            clip.validate()?
        }
        let used = self.indices();
        if self.links.is_empty() || used.len() != self.links.len() + 1 {
            return Err("Mindestens zwei verbundene Ansichten werden benötigt. Scharfe, überlappende Aufnahmen mit etwas Abstand wählen.".into());
        }
        for (pair, ij) in self.links.iter().zip(used.windows(2)) {
            if pair.left != ij[0] || pair.right != ij[1] {
                return Err(bad.into());
            }
            pair.check(&self.frames)?;
        }
        let mut seen = BTreeSet::new();
        for (i, o) in self.frames.iter().enumerate() {
            if !crate::aufnahme::valid_hex(&o.file, 64)
                || !crate::aufnahme::valid_hex(&o.rgb_sha, 64)
                || !o.quality.valid()
                || o.original.iter().copied().min().unwrap_or(0) < 72
                || o.original[0] as u64 * o.original[1] as u64 > 48_000_000
                || o.time_ms != self.clip.map(|c| c.time(i))
                || self.clip.is_some() && o.file != self.frames[0].file
            {
                return Err(bad.into());
            }
            if o.reason.is_none() && (!seen.insert(&o.rgb_sha) || o.quality.issue().is_some()) {
                return Err("Doppelte oder ungeeignete Aufnahme in der Auswahl.".into());
            }
            if let Some(m) = media {
                let Some(f) = lokal::find(m, &o.file) else {
                    return Err("Beleg einer Bildfolge fehlt.".into());
                };
                if !EXTS.contains(&f.ext.as_str()) || movie(&f.ext) != self.clip.is_some() {
                    return Err(bad.into());
                }
            }
        }
        match (&self.lens, &self.profile) {
            (Some(l), Some(name))
                if !name.trim().is_empty()
                    && name.len() <= 360
                    && name.chars().all(|c| !c.is_control())
                    && used.iter().all(|&k| self.frames[k].original == l.size) =>
            {
                l.validate()?
            }
            (None, None) => (),
            _ => return Err("Kameraprofil und Bildfolge prüfen.".into()),
        }
        Ok(())
    }
    fn digest(&self) -> Result<String> {
        Ok(depot::digest(
            &serde_json::to_vec(self).map_err(|e| e.to_string())?,
        ))
    }
    fn documents(&self) -> Result<Vec<(String, Vec<u8>)>> {
        self.validate(None)?;
        let mut rows =
            "Nr;Quelle_SHA256;Zeit_ms;Breite;Hoehe;Merkmale;Schaerfe;Entscheidung\r\n".to_string();
        for (i, o) in self.frames.iter().enumerate() {
            rows += &format!(
                "{};{};{};{};{};{};{:.4};{}\r\n",
                i + 1,
                o.file,
                o.time_ms.map(|n| n.to_string()).unwrap_or_default(),
                o.quality.size[0],
                o.quality.size[1],
                o.quality.features,
                o.quality.focus,
                o.reason.map(|r| r.label()).unwrap_or("Verwendet")
            )
        }
        let mut pairs =
            "Bild_A;Bild_B;Punkt;Ax_px;Ay_px;Bx_px;By_px;Abweichung_px;Verwendet\r\n".to_string();
        for l in &self.links {
            for (i, m) in l.pair.inliers.iter().enumerate() {
                pairs += &format!(
                    "{};{};{};{:.5};{:.5};{:.5};{:.5};{:.6};{}\r\n",
                    l.left + 1,
                    l.right + 1,
                    i + 1,
                    m.a[0],
                    m.a[1],
                    m.b[0],
                    m.b[1],
                    m.error,
                    if l.removed.contains(&i) { "nein" } else { "ja" }
                )
            }
        }
        self.validate_geometry()?;
        let mut files = vec![
            (
                "Bildfolge.json".into(),
                serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
            ),
            ("Auswahl.csv".into(), rows.into_bytes()),
            ("Punktpaare.csv".into(), pairs.into_bytes()),
        ];
        if let Some(r) = &self.depth {
            files.extend(r.files(self, &r.model.visibility())?)
        }
        Ok(files)
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct History(Vec<Arc<Selection>>);
impl Serialize for History {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        self.0
            .iter()
            .map(|v| v.as_ref())
            .collect::<Vec<_>>()
            .serialize(s)
    }
}
impl<'de> Deserialize<'de> for History {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let q = Vec::<Selection>::deserialize(d)?;
        Ok(Self(q.into_iter().map(Arc::new).collect()))
    }
}
impl History {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn validate(&self, m: &Library) -> Result<()> {
        if self.0.len() > 128 {
            return Err("Zu viele Bildserien.".into());
        }
        let mut total = 0;
        for v in &self.0 {
            v.validate(Some(m))?;
            v.validate_geometry()?;
            total += v.links.iter().map(|p| p.pair.inliers.len()).sum::<usize>();
        }
        if total > 250000 {
            return Err("Punktlisten zu umfangreich für diesen Projektstand.".into());
        }
        Ok(())
    }
    fn next(&self, s: Selection) -> Self {
        let mut next = self.clone();
        next.0.retain(|v| {
            !(v.clip == s.clip
                && v.frames
                    .iter()
                    .map(|o| &o.file)
                    .eq(s.frames.iter().map(|o| &o.file)))
        });
        next.0.push(Arc::new(s));
        next
    }
}
#[derive(Clone)]
struct Photo {
    image: Arc<RgbImage>,
    feature: Arc<Frame>,
}
#[derive(Clone)]
struct Batch {
    originals: Vec<Original>,
    photos: Vec<Photo>,
    choice: Selection,
}
fn luma(image: &RgbImage) -> Result<Gray> {
    let luma = image
        .as_raw()
        .chunks_exact(3)
        .map(|p| ((77 * p[0] as u16 + 150 * p[1] as u16 + 29 * p[2] as u16 + 128) >> 8) as u8)
        .collect();
    Gray::new(image.width() as usize, image.height() as usize, luma)
}
impl Batch {
    fn make(inputs: Vec<Input>, clip: Clip, example: bool, pr: &Progress) -> Result<Self> {
        if inputs.is_empty() || inputs.len() > MAX_IMAGES {
            return Err("Bis zu 60 Fotos oder ein Video wählen.".into());
        }
        let is_movie = movie(&inputs[0].ext);
        if is_movie && inputs.len() != 1
            || !is_movie && (inputs.len() < 2 || inputs.iter().any(|i| movie(&i.ext)))
        {
            return Err("Eine Folge aus mindestens zwei Fotos oder genau ein Video wählen.".into());
        }
        let mut originals = Vec::new();
        let mut frames = Vec::new();
        let mut photos = Vec::new();
        let mut more = false;
        for input in inputs {
            pr.check()?;
            if !EXTS.contains(&input.ext.as_str()) {
                return Err("Format der Aufnahme prüfen.".into());
            }
            let (mut original, images, full) = if is_movie {
                let original = input.clone().inspect(pr, crate::aufnahme::MAX_MEDIA)?;
                let (v, full, m) = video::read(&input, clip, pr)?;
                more = m;
                (original, v, full)
            } else {
                let (original, raw) = input.bytes(pr, 64 * 1024 * 1024)?;
                let img = crate::kamera::bilder::decode(raw, pr.flag())?;
                let full = [img.width(), img.height()];
                let img = if full[0].max(full[1]) > 960 {
                    img.resize(960, 960, image::imageops::FilterType::Triangle)
                } else {
                    img
                };
                (original, vec![img.into_rgb8()], full)
            };
            original.capture.width = full[0];
            original.capture.height = full[1];
            for (ix, image) in images.into_iter().enumerate() {
                pr.check()?;
                let gray = luma(&image)?;
                let stamp = depot::digest(image.as_raw());
                let feature = if let Some(old) = frames
                    .iter()
                    .position(|o: &Observation| o.rgb_sha == stamp && o.quality.size == gray.size())
                {
                    let same: &Photo = &photos[old];
                    same.feature.clone()
                } else {
                    Arc::new(Frame::analyze(&gray, || pr.check())?)
                };
                frames.push(Observation {
                    file: original.hash.clone(),
                    rgb_sha: stamp,
                    original: full,
                    time_ms: is_movie.then(|| clip.time(ix)),
                    quality: feature.quality,
                    reason: None,
                });
                photos.push(Photo {
                    image: Arc::new(image),
                    feature,
                })
            }
            originals.push(original);
        }
        let (lens, profile) = if example {
            let mut l = Lens::pinhole([800, 540]);
            l.fx = 700.;
            l.fy = 700.;
            (Some(l), Some("Fassade · synthetische Kamera".into()))
        } else {
            (None, None)
        };
        let mut batch = Self {
            originals,
            photos,
            choice: Selection {
                version: 1,
                frames,
                links: vec![],
                depth: None,
                clip: is_movie.then_some(clip),
                more,
                lens,
                profile,
                example,
            },
        };
        batch.connect(&BTreeSet::new(), pr)?;
        Ok(batch)
    }
    fn connect(&mut self, disabled: &BTreeSet<usize>, pr: &Progress) -> Result<()> {
        let mut used = None::<usize>;
        let mut seen = BTreeSet::new();
        let sel = &mut self.choice;
        sel.links.clear();
        sel.depth = None;
        pr.start(sel.frames.len() as u64);
        for (i, f) in sel.frames.iter_mut().enumerate() {
            pr.check()?;
            pr.add(1);
            f.reason = if disabled.contains(&i) {
                Some(Rejected::Manual)
            } else if f.quality.contrast < 8. {
                Some(Rejected::Contrast)
            } else if f.quality.focus < 2.1 {
                Some(Rejected::Blur)
            } else if f.quality.issue().is_some() {
                Some(Rejected::Few)
            } else if !seen.insert(f.rgb_sha.clone()) {
                Some(Rejected::Same)
            } else {
                None
            };
            if f.reason.is_some() {
                continue;
            }
            if let Some(k) = used {
                let p = vision::compare(&self.photos[k].feature, &self.photos[i].feature, || {
                    pr.check()
                })?;
                if p.issue().is_some() {
                    f.reason = Some(if p.inliers.len() >= 12 && p.motion < 1.6 {
                        Rejected::Same
                    } else {
                        Rejected::Overlap
                    });
                    continue;
                }
                sel.links.push(Link {
                    left: k,
                    right: i,
                    pair: p,
                    removed: BTreeSet::new(),
                });
            }
            used = Some(i)
        }
        if let Some(l) = sel.lens {
            if sel
                .indices()
                .iter()
                .any(|&i| sel.frames[i].original != l.size)
            {
                sel.lens = None;
                sel.profile = None;
            }
        }
        Ok(())
    }
    fn demo(pr: &Progress) -> Result<Self> {
        let frames: [&[u8]; 7] = [1, 2, 3, 4, 5, 6, 7].map(|i| match i {
            1 => include_bytes!("../Test/AUF-06/Eingang/Fassade-01.png").as_slice(),
            2 => include_bytes!("../Test/AUF-06/Eingang/Fassade-02.png").as_slice(),
            3 => include_bytes!("../Test/AUF-06/Eingang/Fassade-03.png").as_slice(),
            4 => include_bytes!("../Test/AUF-06/Eingang/Fassade-04.png").as_slice(),
            5 => include_bytes!("../Test/AUF-06/Eingang/Fassade-05.png").as_slice(),
            6 => include_bytes!("../Test/AUF-06/Eingang/Fassade-06.png").as_slice(),
            _ => include_bytes!("../Test/AUF-06/Eingang/Unscharf.png").as_slice(),
        });
        let inputs = [1, 1, 2, 7, 3, 4, 4, 5, 6]
            .into_iter()
            .map(|k| {
                Input::example(
                    &if k == 7 {
                        "Unscharf.png".to_string()
                    } else {
                        format!("Fassade-{k:02}.png")
                    },
                    frames[k - 1].to_vec(),
                )
            })
            .collect();
        Self::make(inputs, Clip::default(), true, pr)
    }
    fn reopen(path: &std::path::Path, m: &Library, v: &Selection, pr: &Progress) -> Result<Self> {
        v.validate(Some(m))?;
        v.validate_geometry()?;
        let inputs = v
            .frames
            .iter()
            .take(if v.clip.is_some() { 1 } else { v.frames.len() })
            .map(|o| {
                let f = lokal::find(m, &o.file).ok_or("Datei der Bildfolge fehlt.")?;
                Ok(Input::existing(path, f, &o.file))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut batch = Self::make(inputs, v.clip.unwrap_or_default(), v.example, pr)?;
        if batch.photos.len() != v.frames.len()
            || batch.choice.frames.iter().zip(&v.frames).any(|(a, b)| {
                a.rgb_sha != b.rgb_sha
                    || a.original != b.original
                    || a.quality.size != b.quality.size
            })
        {
            return Err(
                "Bildfolge weicht vom gespeicherten Stand ab. Decoder und Auflösung prüfen.".into(),
            );
        }
        batch.choice = v.clone();
        Ok(batch)
    }
}
impl Plan {
    fn commit_images(&mut self, saved: &History, s: Selection, stage: Prepared) -> Result<()> {
        stage.check(self)?;
        if saved != &self.book.images {
            return Err("Bildserien haben sich geändert. Erneut öffnen.".into());
        }
        let mut next = self.book.clone();
        next.images = saved.next(s);
        next.images.update_measures(&mut next.survey)?;
        next.media = stage.library;
        next.images.validate(&next.media)?;
        if next == self.book {
            return Err("Die Bildfolge ist bereits gespeichert.".into());
        }
        stage.stage.publish()?;
        self.try_commit_all(self.doc.clone(), next, false)
    }
}
