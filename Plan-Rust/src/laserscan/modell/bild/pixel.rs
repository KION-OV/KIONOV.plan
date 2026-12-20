//! Ausschnitte werden in ausgerichteten Bildpixeln definiert. Außerhalb
//! gewählte Bildteile sind vor jeder Skalierung und Kodierung entfernt.
use super::*;
use image::{ImageEncoder, RgbImage};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
pub(super) fn hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
pub(super) struct Original {
    pub sha: String,
    pub rgb: RgbImage,
    pub example: bool,
    pub preview: RgbImage,
}
fn fit(source: &RgbImage, max: u32) -> RgbImage {
    let (w, h) = source.dimensions();
    let longest = w.max(h);
    if longest <= max {
        return source.clone();
    }
    let side = |n: u32| ((n * max + longest / 2) / longest).max(1);
    image::imageops::resize(
        source,
        side(w),
        side(h),
        image::imageops::FilterType::Triangle,
    )
}
pub(super) fn encode(rgb: &RgbImage) -> Result<Vec<u8>> {
    let mut b = vec![];
    image::codecs::png::PngEncoder::new_with_quality(
        &mut b,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Adaptive,
    )
    .write_image(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    )
    .map_err(|_| "Der Ausschnitt ließ sich nicht als PNG speichern.")?;
    Ok(b)
}
impl Original {
    pub(super) fn read(path: &Path, stop: &AtomicBool) -> Result<Self> {
        let file = std::fs::File::open(path).map_err(|_| "Bild nicht lesbar.")?;
        let mut v = vec![];
        file.take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut v)
            .map_err(|_| "Aufnahme konnte nicht gelesen werden.")?;
        if stop.load(Ordering::Acquire) {
            return Err("Gestoppt.".into());
        }
        Self::decode(v, stop)
    }
    pub(super) fn decode(b: Vec<u8>, stop: &AtomicBool) -> Result<Self> {
        let sha = sha(&b);
        let source = crate::kamera::bilder::decode(b, stop)?;
        if stop.load(Ordering::Acquire) {
            return Err("Gestoppt.".into());
        }
        let rgb = if source.color().has_alpha() {
            // Unsichtbare Farbkanäle dürfen niemals im Ausschnitt auftauchen.
            let mut out = RgbImage::new(source.width(), source.height());
            use image::GenericImageView;
            for (x, y, p) in source.pixels() {
                let a = p[3] as u32;
                let ch = |v: u8| ((v as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
                out.put_pixel(x, y, image::Rgb([ch(p[0]), ch(p[1]), ch(p[2])]))
            }
            out
        } else {
            source.into_rgb8()
        };
        let preview = fit(&rgb, 1344);
        Ok(Self {
            sha,
            rgb,
            preview,
            example: false,
        })
    }
    pub(super) fn crop(&self, area: Bounds) -> Result<Clip> {
        let size = [self.rgb.width(), self.rgb.height()];
        let [x, y, w, h] = area.0;
        area.validate(size)?;
        let raw = image::imageops::crop_imm(&self.rgb, x, y, w, h).to_image();
        let data = fit(&raw, 1024);
        if data.width().min(data.height()) < 32 {
            return Err("Der Ausschnitt ist zu schmal.".into());
        }
        let png = encode(&data)?;
        let info = ImageProof {
            source: self.sha.clone(),
            bounds: area,
            original: size,
            transmitted: [data.width(), data.height()],
            clip: sha(&png),
            rgb: sha(data.as_raw()),
            sample: self.example,
        };
        Ok(Clip {
            trace: info,
            hints: Edges::measure(&data),
            data,
            png: Arc::from(png),
        })
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Bounds(pub [u32; 4]);
impl Bounds {
    pub(super) fn from_uv(start: [f32; 2], end: [f32; 2], size: [u32; 2]) -> Self {
        let side = |i: usize| {
            let a = (start[i].min(end[i]).clamp(0., 1.) * size[i] as f32).round() as u32;
            let b = (start[i].max(end[i]).clamp(0., 1.) * size[i] as f32).round() as u32;
            (a, b.saturating_sub(a))
        };
        let (x, w) = side(0);
        let (y, h) = side(1);
        Self([x, y, w, h])
    }
    fn validate(self, size: [u32; 2]) -> Result<()> {
        let [x, y, w, h] = self.0;
        if w.min(h) < 32
            || x.checked_add(w).is_none_or(|v| v > size[0])
            || y.checked_add(h).is_none_or(|v| v > size[1])
        {
            return Err("Mindestens 32 × 32 Pixel innerhalb des Fotos wählen.".into());
        }
        if w == size[0] && h == size[1] {
            return Err(
                "Nur den Bereich am Bauteil einrahmen. Das vollständige Bild bleibt lokal.".into(),
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct ImageProof {
    pub source: String,
    pub bounds: Bounds,
    pub original: [u32; 2],
    pub transmitted: [u32; 2],
    pub clip: String,
    pub rgb: String,
    pub sample: bool,
}
impl ImageProof {
    pub(super) fn check(&self) -> bool {
        let [w, h] = self.original;
        let [_, _, a, b] = self.bounds.0;
        let side = |v: u32| {
            if a.max(b) <= 1024 {
                v
            } else {
                (v * 1024 + a.max(b) / 2) / a.max(b)
            }
        };
        w.max(h) <= 16384
            && w * h <= 48_000_000
            && self.bounds.validate(self.original).is_ok()
            && [side(a), side(b)] == self.transmitted
            && side(a).min(side(b)) >= 32
            && hash(&self.source)
            && hash(&self.rgb)
            && hash(&self.clip)
    }
    pub(super) fn verify(&self, o: &Original) -> Result<()> {
        self.verified_crop(o).map(|_| ())
    }
    pub(super) fn verified_crop(&self, o: &Original) -> Result<Clip> {
        if self.source != o.sha {
            return Err("Andere Aufnahme. Die Prüfsumme des Originals weicht ab.".into());
        }
        let probe = o.crop(self.bounds)?;
        if probe.trace.rgb != self.rgb || probe.trace.transmitted != self.transmitted {
            return Err("Die Bildpixel im Ausschnitt weichen ab.".into());
        }
        Ok(probe)
    }
}
pub(super) struct Clip {
    pub trace: ImageProof,
    pub hints: Edges,
    pub data: RgbImage,
    pub png: Arc<[u8]>,
}
