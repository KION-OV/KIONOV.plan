use super::*;
use image::{DynamicImage, GrayImage};
use serde_json::Value;
use std::io::{Cursor, Read};
pub(super) struct Plot {
    pub ring: Vec<Pt>,
    pub source: String,
    pub survey: Option<crate::gelaende::erdarbeit::entwurfsort::Survey>,
}
impl Plot {
    pub fn measured(data: &str, checks: &str, source: String) -> R<Self> {
        let survey =
            crate::gelaende::erdarbeit::entwurfsort::Survey::read(data, checks, source.clone())?;
        let ring = survey.boundary();
        Ok(Self {
            ring,
            source,
            survey: Some(survey),
        })
    }
    pub fn origin(&self) -> Pt {
        self.ring
            .iter()
            .fold(self.ring[0], |a, p| Pt::new(a.x.min(p.x), a.y.min(p.y)))
    }
    pub fn size(&self) -> XY {
        let o = self.origin();
        self.ring
            .iter()
            .fold([0., 0.], |[x, y], p| [x.max(p.x - o.x), y.max(p.y - o.y)])
    }
    pub fn parse(bytes: &[u8], metric: bool) -> R<Self> {
        let v: Value =
            serde_json::from_slice(bytes).map_err(|_| "GeoJSON oder Overpass JSON wählen.")?;
        let geo = if let Some(fs) = v["features"].as_array() {
            if fs.len() != 1 {
                return Err("Eine einzelne Parzelle als Polygon exportieren.".into());
            }
            &fs[0]
        } else {
            &v
        };
        let shape = geo.get("geometry").unwrap_or(geo);
        let osm = v.get("elements").is_some();
        let coords: Vec<XY> = if osm {
            if metric {
                return Err("Für OSM den geografischen Import wählen.".into());
            }
            let ways: Vec<_> = v["elements"]
                .as_array()
                .ok_or("OSM-Elemente fehlen.")?
                .iter()
                .filter(|w| w["type"] == "way")
                .collect();
            if ways.len() != 1 {
                return Err("Einen geschlossenen OSM-Weg mit Geometrie auswählen.".into());
            }
            ways[0]["geometry"]
                .as_array()
                .ok_or("OSM-Geometrie fehlt.")?
                .iter()
                .map(|q| {
                    Ok([
                        q["lon"].as_f64().ok_or("Längengrad fehlt.")?,
                        q["lat"].as_f64().ok_or("Breitengrad fehlt.")?,
                    ])
                })
                .collect::<R<_>>()?
        } else {
            if shape["type"] != "Polygon"
                || shape["coordinates"].as_array().map(Vec::len) != Some(1)
            {
                return Err("Genau ein Polygon ohne Innenringe wählen.".into());
            }
            serde_json::from_value(shape["coordinates"][0].clone())
                .map_err(|_| "Koordinaten als Zahlenpaare angeben.")?
        };
        if !(4..=65).contains(&coords.len()) || coords.first() != coords.last() {
            return Err("Kontur schließen und auf 3–64 Eckpunkte begrenzen.".into());
        }
        let [x0, y0] = coords[0];
        let mut ring = Vec::new();
        for &[x, y] in &coords[..coords.len() - 1] {
            let p = if metric {
                Pt::new(x - x0, y0 - y)
            } else {
                if x.abs() > 180. || y.abs() > 85. || v.get("crs").is_some() {
                    return Err("WGS84 ohne abweichendes Koordinatensystem erforderlich.".into());
                }
                let scale = 6371008.8_f64.to_radians();
                Pt::new((x - x0) * scale * y0.to_radians().cos(), (y0 - y) * scale)
            };
            if p.x.abs() > 1000. || p.y.abs() > 1000. {
                return Err("Einheiten prüfen. Maximal 1 km um den Bezugspunkt.".into());
            }
            ring.push(p)
        }
        let min = ring
            .iter()
            .fold(ring[0], |a, p| Pt::new(a.x.min(p.x), a.y.min(p.y)));
        for p in &mut ring {
            *p = *p - min
        }
        crate::platte::pruefe(&ring)?;
        let source = if metric {
            "Kataster · lokale Meter"
        } else if osm {
            "© OpenStreetMap contributors · ODbL"
        } else {
            "GeoJSON · WGS84 lokal angenähert"
        }
        .to_owned();
        crate::gelaende::Site::from_outline(&ring, &source)?;
        Ok(Self {
            ring,
            source,
            survey: None,
        })
    }
}
pub(super) fn distance(p: Pt, a: Pt, b: Pt) -> f64 {
    let v = b - a;
    let u = p - a;
    p.dist(a + v * ((v.x * u.x + v.y * u.y) / (v.x * v.x + v.y * v.y)).clamp(0., 1.))
}
pub(super) fn clearance(ring: &[Pt], a: Pt, b: Pt, r: f64) -> bool {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .all(|(&c, &d)| distance(a, c, d) >= r && distance(b, c, d) >= r && distance(c, a, b) >= r)
}
pub(super) fn intersects_opening(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let side = |u: Pt, v: Pt, p: Pt| (v.x - u.x) * (p.y - u.y) - (v.y - u.y) * (p.x - u.x);
    (side(a, b, c) * side(a, b, d) <= 0.
        && side(c, d, a) * side(c, d, b) <= 0.
        && (a.x.min(b.x) <= c.x.max(d.x)
            && a.x.max(b.x) >= c.x.min(d.x)
            && a.y.min(b.y) <= c.y.max(d.y)
            && a.y.max(b.y) >= c.y.min(d.y)))
        || distance(c, a, b) < 0.06
        || distance(d, a, b) < 0.06
}

pub(super) fn read(path: &std::path::Path, limit: usize) -> R<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "Datei lässt sich nicht öffnen.")?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Lesefehler.")?;
    if bytes.len() > limit {
        return Err("Datei zu groß. Bild bis 20 MiB, Grundstück bis 1 MiB.".into());
    }
    Ok(bytes)
}
pub(super) struct Photo {
    pub png: Arc<[u8]>,
    pub gray: GrayImage,
}
impl Photo {
    pub fn load(data: &[u8]) -> R<Self> {
        Ok(Self::lesen(data, false)?.0)
    }
    /// Voll aufgelöste Grauwerte nur für den örtlichen Zuschnitt des
    /// aktuellen Blatts vorhalten. Kameraangaben gelangen weder in das
    /// Projekt noch in die Bildvorschau oder den Textauftrag.
    pub(in crate::entwurf) fn lesen(
        data: &[u8],
        fein: bool,
    ) -> R<(Self, Option<Arc<crate::papierplan::Grau>>)> {
        use image::ImageDecoder;
        let mut reader = image::ImageReader::new(Cursor::new(data))
            .with_guessed_format()
            .map_err(|_| "Bildformat prüfen.")?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(9000);
        limits.max_image_height = Some(9000);
        limits.max_alloc = Some(160 * 1024 * 1024);
        reader.limits(limits.clone());
        let mut decoder = reader
            .into_decoder()
            .map_err(|_| "Lesbares JPEG oder PNG bis 9000 px wählen.")?;
        limits
            .reserve(decoder.total_bytes())
            .map_err(|_| "Bilddaten zu groß. Ausschnitt wählen.")?;
        decoder
            .set_limits(limits)
            .map_err(|_| "Bildgröße prüfen.")?;
        let drehung = decoder
            .orientation()
            .map_err(|_| "Bildausrichtung nicht lesbar.")?;
        let mut bild = DynamicImage::from_decoder(decoder)
            .map_err(|_| "Lesbares JPEG oder PNG bis 9000 px wählen.")?;
        bild.apply_orientation(drehung);
        if bild.width().max(bild.height()) <= 1440 {
            return Ok((Self::aus_bild(bild)?, None));
        }
        let klein = Self::aus_bild(bild.thumbnail(1440, 1440))?;
        let original = if fein {
            let g = Self::grau(bild);
            Some(Arc::new(crate::papierplan::Grau::aus(
                g.width() as usize,
                g.height() as usize,
                g.into_raw(),
            )?))
        } else {
            None
        };
        Ok((klein, original))
    }

    fn grau(bild: DynamicImage) -> GrayImage {
        if !bild.color().has_alpha() {
            return bild.into_luma8();
        }
        let mut gray = bild.into_luma_alpha8();
        for p in gray.pixels_mut() {
            p.0[0] = 255 - (((255 - p.0[0] as u16) * p.0[1] as u16) / 255) as u8;
        }
        DynamicImage::ImageLumaA8(gray).into_luma8()
    }

    pub(in crate::entwurf) fn ausschnitt(g: crate::papierplan::Grau) -> R<Self> {
        let bild = GrayImage::from_raw(g.b as u32, g.h as u32, g.px).ok_or("Zuschnitt prüfen.")?;
        let bild = DynamicImage::ImageLuma8(bild);
        if bild.width().max(bild.height()) > 1440 {
            Self::aus_bild(bild.thumbnail(1440, 1440))
        } else {
            Self::aus_bild(bild)
        }
    }
    fn aus_bild(bild: DynamicImage) -> R<Self> {
        let gray = Self::grau(bild);
        if gray.width().min(gray.height()) < 64 {
            return Err("Bild ist zu klein.".into());
        }
        let mut bytes = Cursor::new(Vec::new());
        gray.write_to(&mut bytes, image::ImageFormat::Png)
            .map_err(|_| "Vorschau nicht möglich.")?;
        Ok(Self {
            png: bytes.into_inner().into(),
            gray,
        })
    }
    /// Bündelt dunkle Zeilen und Spalten zu Achsen und behält die tatsächliche
    /// Ausdehnung jeder Linie. Das Ergebnis ist nur für orthogonale Pläne gedacht.
    pub fn trace(&self, width: f64, outline_only: bool) -> R<Floor> {
        let (w, h) = self.gray.dimensions();
        let axes = |vertical: bool| {
            let (n, len) = if vertical { (w, h) } else { (h, w) };
            let mut out: Vec<(u32, u32, u32, u32)> = vec![];
            for i in 0..n {
                let (mut count, mut lo, mut hi) = (0, len, 0);
                for j in 0..len {
                    let (x, y) = if vertical { (i, j) } else { (j, i) };
                    if self.gray.get_pixel(x, y)[0] < 128 {
                        count += 1;
                        lo = lo.min(j);
                        hi = j;
                    }
                }
                if count * 5 < len || count * 2 < hi - lo {
                    continue;
                }
                if let Some(last) = out.last_mut() {
                    if i <= last.1 + 2 {
                        last.1 = i;
                        last.2 = last.2.min(lo);
                        last.3 = last.3.max(hi);
                        continue;
                    }
                }
                out.push((i, i, lo, hi))
            }
            out.into_iter()
                .filter(|&(a, b, _, _)| b - a < n / 12)
                .map(|(a, b, l, h)| ((a + b) as f64 / 2., l as f64, h as f64))
                .collect::<Vec<_>>()
        };
        let xs = axes(true);
        let ys = axes(false);
        if !(2..=32).contains(&xs.len()) || !(2..=32).contains(&ys.len()) {
            return Err(
                "Keine klare Hülle erkannt. Plan gerade ausrichten und enger zuschneiden.".into(),
            );
        }
        let (x0, x1, y0, y1) = (xs[0].0, xs.last().unwrap().0, ys[0].0, ys.last().unwrap().0);
        if x1 - x0 < 0.25 * w as f64 || y1 - y0 < 0.25 * h as f64 {
            return Err("Außenachsen liegen zu dicht. Bildausschnitt prüfen.".into());
        }
        for (i, &(_, lo, hi)) in [xs[0], *xs.last().unwrap(), ys[0], *ys.last().unwrap()]
            .iter()
            .enumerate()
        {
            let (a, b) = if i < 2 { (y0, y1) } else { (x0, x1) };
            if lo > a + (b - a) * 0.12 || hi < b - (b - a) * 0.12 {
                return Err(
                    "Rechteckige Außenkanten nicht eindeutig. Bild prüfen oder den KI-Agenten verwenden."
                        .into(),
                );
            }
        }
        let scale = width / (x1 - x0);
        let mut f = Floor::rectangular(width, (y1 - y0) * scale);
        if !outline_only {
            for (vertical, lines, cross) in [(true, &xs, &ys), (false, &ys, &xs)] {
                for &(u, l, h) in &lines[1..lines.len() - 1] {
                    let snap = |v: f64| {
                        cross
                            .iter()
                            .map(|c| c.0)
                            .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
                            .unwrap()
                    };
                    let p = |v| {
                        if vertical {
                            [(u - x0) * scale, (v - y0) * scale]
                        } else {
                            [(v - x0) * scale, (u - y0) * scale]
                        }
                    };
                    let (a, b) = (snap(l), snap(h));
                    if a != b && (a - l).abs() * scale < 0.5 && (b - h).abs() * scale < 0.5 {
                        f.walls.push([p(a), p(b)])
                    }
                }
            }
        }
        f.note="Orthogonale Achsen aus Bildkontrast. Kalibrierung über die Breite. Öffnungen, Höhen und Wandstärken vor Ort prüfen.".into();
        f.validate()?;
        Ok(f)
    }
}
