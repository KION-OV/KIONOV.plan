//! Eine geprüfte Tiefenkarte wird lokal aus dem Bildbestand nachgerechnet.
//! Die Projektdatei hält Zuordnung und Prüfsummen, keine Kopie der Rohdaten.
use super::*;
use aufmasskern::dichte::{self, Check, Map, Settings};
use raum::Reconstruction;
mod bericht;
pub(super) use bericht::gradient;
pub(crate) mod probe;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    version: u8,
    source: String,
    pub pivot: usize,
    pub step: usize,
    pub total: usize,
    pub points: usize,
    pub verified: Option<usize>,
    pub interior: usize,
    digest: String,
}
pub(super) struct Surface {
    pub record: Recipe,
    pub map: Arc<Map>,
    pub check: Option<Check>,
    pub interior: Vec<bool>,
}
fn source(r: &Reconstruction) -> Result<String> {
    // Maßstab und Kontrollwerte ändern keine relative Tiefe.
    Ok(depot::digest(
        &serde_json::to_vec(&(&r.source, &r.model)).map_err(|e| e.to_string())?,
    ))
}
impl Recipe {
    pub fn settings(&self) -> Settings {
        Settings {
            pivot: self.pivot,
            step: self.step,
        }
    }
    pub(super) fn validate(&self, s: &Selection, r: &Reconstruction) -> Result<()> {
        let stale = "Die Tiefenkarte gehört nicht zur aktuellen Kamerabahn.";
        let n = r.model.poses.len();
        if self.version != 1
            || n < 3
            || self.pivot >= n
            || ![2, 4, 8].contains(&self.step)
            || self.total == 0
            || self.total > 150000
            || self.points > self.total
            || self.verified.is_some_and(|x| x > self.points)
            || self.interior > self.verified.unwrap_or(0)
            || self.digest.len() != 64
            || !self.digest.bytes().all(|c| c.is_ascii_hexdigit())
            || self.source != source(r)?
        {
            return Err(stale.into());
        }
        let [w, h] = s
            .frames
            .get(*s.indices().get(self.pivot).ok_or(stale)?)
            .ok_or(stale)?
            .quality
            .size;
        if self.total != (w as usize / self.step) * (h as usize / self.step) {
            return Err(stale.into());
        }
        Ok(())
    }
    pub fn label(&self, s: &Selection) -> String {
        let no = s
            .indices()
            .get(self.pivot)
            .map(|k| k + 1)
            .unwrap_or_default();
        let proved = self
            .verified
            .map(|k| format!(" · {k} mit Gegenprobe · {} innen", self.interior))
            .unwrap_or_default();
        format!(
            "Bild {no} · Raster {} px · {} von {} Stellen belegt{proved}",
            self.step, self.points, self.total
        )
    }
}
impl Surface {
    pub fn supported(&self, i: usize) -> bool {
        self.check.as_ref().and_then(|c| c.other(i)).is_some()
    }
    pub fn rgb<'a>(&self, b: &'a Batch) -> &'a RgbImage {
        &b.photos[self.map.frame.frame.number as usize - 1].image
    }
    pub fn sample(&self, b: &Batch, i: usize) -> [u8; 3] {
        let [x, y] = self.map.pixel(i).map(|v| v as u32);
        self.rgb(b).get_pixel(x, y).0
    }
    pub fn first(&self) -> Option<usize> {
        let [w, h] = self.map.grid;
        // Für die erste Auswahl eine mittige, möglichst beidseitig gestützte Stelle.
        (0..self.map.cells.len())
            .filter(|&i| self.map.cells[i].hit().is_some())
            .min_by_key(|&i| {
                (
                    (!self.interior[i]) as u8,
                    (!self.supported(i)) as u8,
                    (i % w).abs_diff(w / 2).pow(2) + (i / w).abs_diff(h / 2).pow(2),
                )
            })
    }
}
fn progress(
    pr: &Progress,
    offset: usize,
    weight: usize,
    limit: usize,
) -> impl FnMut(usize, usize) -> Result<()> + '_ {
    let mut previous = offset;
    move |done, total| {
        let next = offset + weight * limit * done / total.max(1);
        pr.add(next.saturating_sub(previous));
        previous = previous.max(next);
        pr.check()
    }
}
impl Batch {
    pub(super) fn surface(
        &self,
        settings: Settings,
        verify: bool,
        existing: Option<&Surface>,
        pr: &Progress,
    ) -> Result<Arc<Surface>> {
        pr.check()?;
        let s = &self.choice;
        s.validate(None)?;
        s.validate_geometry()?;
        let r = s.depth.as_ref().ok_or("Erst die Raumtiefe berechnen.")?;
        let ids = s.indices();
        let primary = *ids
            .get(settings.pivot)
            .ok_or("Bild nicht in der Kamerabahn.")?;
        if ![2, 4, 8].contains(&settings.step)
            || self.photos.len() != s.frames.len()
            || ids.len() != r.model.poses.len()
        {
            return Err("Raster und Bildauswahl prüfen.".into());
        }
        let fingerprint = source(r)?;
        let lens = s
            .lens
            .ok_or("Optik fehlt.")?
            .resized(s.frames[primary].quality.size)?;
        let mut images = Vec::with_capacity(ids.len());
        for (k, &i) in ids.iter().enumerate() {
            pr.check()?;
            let photo = &self.photos[i].image;
            if r.model.poses[k].frame.number as usize != i + 1
                || depot::digest(photo.as_raw()) != s.frames[i].rgb_sha
            {
                return Err("Die Bildfolge weicht vom Kamerastand ab.".into());
            }
            images.push(luma(photo)?);
        }
        let prior = existing
            .filter(|x| x.record.source == fingerprint && x.map.settings == settings && verify);
        let work = usize::from(prior.is_none());
        let limit = 10000;
        pr.start(((work + 2 * usize::from(verify)) * limit) as u64);
        let map = if let Some(current) = prior {
            current.map.clone()
        } else {
            Arc::new(dichte::compute(
                &r.model,
                &images,
                lens,
                settings,
                progress(pr, 0, 1, limit),
            )?)
        };
        let check = if verify {
            Some(dichte::verify(
                &map,
                &r.model,
                &images,
                progress(pr, work * limit, 2, limit),
            )?)
        } else {
            None
        };
        let pixels = self.photos[primary].image.as_raw();
        let interior: Vec<_> = (0..map.cells.len())
            .map(|i| {
                check.as_ref().is_some_and(|c| c.other(i).is_some()) && map.interior(i, pixels)
            })
            .collect();
        let digest = depot::digest(
            &serde_json::to_vec(&(map.as_ref(), &check, &interior)).map_err(|e| e.to_string())?,
        );
        pr.check()?;
        let record = Recipe {
            version: 1,
            source: fingerprint,
            pivot: settings.pivot,
            step: settings.step,
            total: map.cells.len(),
            points: map.count(),
            verified: check.as_ref().map(Check::count),
            interior: interior.iter().filter(|v| **v).count(),
            digest,
        };
        record.validate(s, r)?;
        Ok(Arc::new(Surface {
            record,
            map,
            check,
            interior,
        }))
    }
    pub(super) fn attach(&mut self, entry: &Surface) -> Result<bool> {
        let s = &self.choice;
        let r = s.depth.as_ref().ok_or("Keine Kamerabahn.")?;
        entry.record.validate(s, r)?;
        if let Some(old) = &r.surface {
            if old == &entry.record {
                return Ok(false);
            }
            if old.settings() == entry.record.settings()
                && old.verified.is_some() == entry.record.verified.is_some()
            {
                return Err("Die Nachrechnung weicht vom gesicherten Stand ab. Alte Karte prüfen und vor dem Ersetzen ausdrücklich lösen.".into());
            }
        }
        self.choice.depth.as_mut().unwrap().surface = Some(entry.record.clone());
        Ok(true)
    }
    pub(super) fn files_with_map(&self, data: Option<&Surface>) -> Result<Vec<(String, Vec<u8>)>> {
        let mut files = self.choice.documents()?;
        if let Some(saved) = self.choice.depth.as_ref().and_then(|r| r.surface.as_ref()) {
            let data = data
                .filter(|d| &d.record == saved)
                .ok_or("Unter Raumtiefe → Flächen die gespeicherte Karte erst nachrechnen.")?;
            files.extend(data.files(self)?);
        }
        Ok(files)
    }
}
