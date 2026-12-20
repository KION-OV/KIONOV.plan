//! Das Bildrezept enthält die geometrische Bindung, Kamera, Farben,
//! Belichtung und Projektion. Es enthält keine Dateipfade oder ausführbaren Daten.
use super::{
    strahlen::{Quality, Raster, Shot},
    *,
};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    Cpu,
    Gpu,
    Cycles,
    Neural,
}
impl Route {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "KIONOV · CPU",
            Self::Gpu => "KIONOV · GPU",
            Self::Cycles => "Cycles",
            Self::Neural => "Cycles · KI-Entrauschung",
        }
    }
    pub fn path_tracing(self) -> bool {
        matches!(self, Self::Cycles | Self::Neural)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CyclesRecord {
    pub version: String,
    pub samples: u32,
    pub seed: u32,
    pub denoised: bool,
    pub device: String,
    pub faces: u32,
    pub corners: u32,
    pub max_pixel_error: f32,
    pub engine: String,
}
impl CyclesRecord {
    pub(crate) fn check(&self, count: usize, samples: u32, clean: bool) -> R<()> {
        if self.version.len() > 55
            || self.version.chars().any(|c| c.is_control())
            || self.device != "CPU"
            || self.engine != "CYCLES"
            || self.denoised != clean
            || self.samples != samples
            || self.seed != 31415
            || self.faces as usize != count
            || self.corners < 3
            || !(0.0..=0.75).contains(&self.max_pixel_error)
        {
            return Err("Die unabhängige Kamerakontrolle oder der Cycles-Bericht stimmt nicht mit der Szene überein.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub format: u32,
    pub geometry_sha256: String,
    pub recipe: Recipe,
    pub frame: Frame,
    pub pixels: [u32; 2],
    pub quality: Quality,
    pub engine: Route,
    pub faces: usize,
    pub roles: [usize; 17],
    pub skipped: usize,
    pub image_sha256: String,
    pub cycles: Option<CyclesRecord>,
}
fn hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
impl Card {
    pub fn read(path: &Path) -> R<Self> {
        let mut bytes = Vec::new();
        let f = File::open(path).map_err(|e| format!("Bildrezept öffnen · {e}"))?;
        f.take(32800)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 32768 {
            return Err("Das Bildrezept ist zu groß.".into());
        }
        let card: Self =
            serde_json::from_slice(&bytes).map_err(|e| format!("Bildrezept lesen · {e}"))?;
        card.validate()?;
        Ok(card)
    }
    pub fn validate(&self) -> R<()> {
        let [w, h] = self.pixels;
        self.frame.validate()?;
        self.recipe.validate()?;
        if self.format != 1
            || self.recipe.dimensions(w.max(h))? != self.pixels
            || !hex(&self.geometry_sha256)
            || !hex(&self.image_sha256)
            || self.faces > szene::LIMIT
            || self.faces == 0
            || self
                .recipe
                .paint
                .surfaces
                .iter()
                .any(|q| q.field as usize > self.faces)
            || self.roles.iter().try_fold(0usize, |x, &v| x.checked_add(v)) != Some(self.faces)
            || self.engine.path_tracing() != self.cycles.is_some()
            || (self.frame.aspect - w as f32 / h as f32).abs() > 1e-5
        {
            return Err("Unvollständiges oder unbekanntes Bildrezept.".into());
        }
        if let Some(report) = &self.cycles {
            report.check(self.faces, report.samples, self.engine == Route::Neural)?;
            if !(1..=1024).contains(&report.samples) {
                return Err("Unzulässige Anzahl von Lichtproben.".into());
            }
        }
        Ok(())
    }
    pub fn matches(&self, m: &Model) -> R<bool> {
        self.validate()?;
        if self.geometry_sha256 != m.hash() {
            return Ok(false);
        }
        if !self.recipe.paint.surfaces.is_empty() {
            self.recipe
                .paint
                .surfaces
                .verify(&Tree::build(m, &std::sync::atomic::AtomicBool::new(false))?)?
        }
        let s = Shot::new(
            m,
            self.recipe,
            self.pixels[0].max(self.pixels[1]),
            self.quality,
        )?;
        if self.frame != s.frame || self.roles != m.counts || self.faces != m.faces.len() {
            return Err("Kamerastand und Modell widersprechen dem Bildrezept.".into());
        }
        Ok(true)
    }
    pub fn verify(&self, png: &[u8]) -> R<()> {
        self.validate()?;
        if digest(png) != self.image_sha256 {
            return Err("Die PNG-Prüfsumme stimmt nicht mit dem Bildrezept überein.".into());
        }
        let r = Raster::decode(png)?;
        if self.pixels != [r.w, r.h] {
            return Err("Abweichende Bildgröße.".into());
        }
        Ok(())
    }
}
pub struct Image {
    pub raster: Raster,
    pub card: Card,
    pub png: Vec<u8>,
}
impl Image {
    pub fn from_raster(m: &Model, s: &Shot, engine: Route, q: Quality, raster: Raster) -> R<Self> {
        let png = raster.png()?;
        Self::bind(m, s, engine, q, raster, png, None)
    }
    pub(crate) fn bind(
        m: &Model,
        s: &Shot,
        engine: Route,
        q: Quality,
        raster: Raster,
        png: Vec<u8>,
        cycles: Option<CyclesRecord>,
    ) -> R<Self> {
        raster.validate()?;
        if raster.w != s.params.output[0]
            || raster.h != s.params.output[1]
            || s.params.output[2] != q.passes()
        {
            return Err("Auflösung oder Qualität weichen vom Auftrag ab.".into());
        }
        let card = Card {
            format: 1,
            geometry_sha256: m.hash(),
            recipe: s.recipe,
            frame: s.frame,
            pixels: [raster.w, raster.h],
            quality: q,
            engine,
            faces: m.faces.len(),
            roles: m.counts,
            skipped: m.skipped,
            image_sha256: digest(&png),
            cycles,
        };
        if !card.matches(m)? {
            return Err("Der Auftrag gehört zu einer anderen Szene.".into());
        }
        Ok(Self { raster, card, png })
    }
    pub fn save(&self, parent: &Path, stop: &AtomicBool) -> R<PathBuf> {
        active(stop)?;
        self.card.verify(&self.png)?;
        let card = serde_json::to_vec_pretty(&self.card).map_err(|e| e.to_string())?;
        let dir = new_dir(parent, "Renderbild")?;
        let result = (|| -> R<()> {
            active(stop)?;
            write(&dir.join("Ansicht.png"), &self.png)?;
            active(stop)?;
            write(&dir.join("Ansicht.kbild"), &card)?;
            if Card::read(&dir.join("Ansicht.kbild"))? != self.card {
                return Err("Das Bildrezept wurde beim Schreiben verändert.".into());
            }
            active(stop)?;
            Ok(())
        })();
        if let Err(e) = result {
            for name in ["Ansicht.kbild", "Ansicht.png"] {
                let _ = std::fs::remove_file(dir.join(name));
            }
            let _ = std::fs::remove_dir(&dir);
            return Err(e);
        }
        Ok(dir)
    }
}
pub(crate) fn new_dir(parent: &Path, base: &str) -> R<PathBuf> {
    if !parent.is_dir() {
        return Err("Lokalen Ausgabeordner wählen.".into());
    }
    for n in 1..=99999 {
        let dir = parent.join(format!("{base}-{n:03}"));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Bildordner anlegen · {e}")),
        }
    }
    Err("Kein freier Bildname.".into())
}
pub(crate) fn write(path: &Path, b: &[u8]) -> R<()> {
    let mut out = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Datei anlegen · {e}"))?;
    out.write_all(b)
        .and_then(|_| out.sync_all())
        .map_err(|e| format!("Datei speichern · {e}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ausgabe_laedt_nur_passende_geometrie_und_bilddaten() {
        let mut m = Model::default();
        m.push([V::ZERO, V::X, V::Z], Role::Wall, 17).unwrap();
        let snap = Shot::new(&m, Recipe::default(), 64, Quality::Motion).unwrap();
        let stop = AtomicBool::new(false);
        let trace = Tree::build(&m, &stop).unwrap();
        let raster = snap.render(&trace, 1, &stop, &Default::default()).unwrap();
        let img = Image::from_raster(&m, &snap, Route::Cpu, Quality::Motion, raster).unwrap();
        let parent = new_dir(&std::env::temp_dir(), "kionov-bild-test").unwrap();
        let a = img.save(&parent, &stop).unwrap();
        let b = img.save(&parent, &stop).unwrap();
        assert_ne!(a, b);
        let mut r = Card::read(&a.join("Ansicht.kbild")).unwrap();
        r.verify(&img.png).unwrap();
        assert!(r.verify(&img.png[1..]).is_err());
        assert!(r.matches(&m).unwrap());
        r.frame.eye.1 += 0.12;
        assert!(r.matches(&m).is_err());
        m.faces[0].object = 31;
        assert!(!img.card.matches(&m).unwrap());
        stop.store(true, Ordering::Relaxed);
        assert!(img.save(&parent, &stop).is_err());
        for d in [a, b] {
            for name in ["Ansicht.png", "Ansicht.kbild"] {
                std::fs::remove_file(d.join(name)).unwrap()
            }
            std::fs::remove_dir(d).unwrap()
        }
        std::fs::remove_dir(parent).unwrap();
    }
}
