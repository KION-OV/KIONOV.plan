//! Dichte Tiefen an den Mittelpunkten eines regelmäßigen Bildrasters.
//! Zulässig sind nur Treffer, die mindestens zwei weitere Kameras tragen.
//! Die Rückprojektion bleibt bis zur Lochmaske in relativen Kameraeinheiten.
use crate::{
    bildfolge::Gray,
    optik::Lens,
    raumlage::{Pose, Solution},
    Result,
};
use nalgebra::{Matrix3, Vector3};
use serde::Serialize;

#[path = "dichte/gegenprobe.rs"]
mod gegenprobe;
#[path = "dichte/sicht.rs"]
mod sicht;
pub use gegenprobe::{verify, Check, Match};
#[cfg(test)]
#[path = "dichte/tests.rs"]
mod tests;
#[path = "dichte/vergleich.rs"]
mod vergleich;

type V = Vector3<f64>;
type M = Matrix3<f64>;
type P = [f64; 2];
const MAX_VIEWS: usize = 5;
const MISSING: &str = "Drei oder mehr verbundene Kameras mit gemeinsamer Sicht werden benötigt.";
const BAD: &str = "Bilder, Kameraprofil und berechnete Raumtiefe passen nicht zusammen.";

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Settings {
    /// Index in der rekonstruierten Kameraabfolge, ab null.
    pub pivot: usize,
    /// Abstand der berechneten Messorte in Arbeitspixeln.
    pub step: usize,
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum Gap {
    Border,
    Contrast,
    Parallax,
    Match,
    Ambiguous,
    Views,
    Hidden,
    Edge,
    Isolated,
}
impl Gap {
    pub const ALL: [Self; 9] = [
        Self::Border,
        Self::Contrast,
        Self::Parallax,
        Self::Match,
        Self::Ambiguous,
        Self::Views,
        Self::Hidden,
        Self::Edge,
        Self::Isolated,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Border => "Am Bildrand",
            Self::Contrast => "Zu wenig Struktur",
            Self::Parallax => "Schnittwinkel zu klein",
            Self::Match => "Kein sicherer Treffer",
            Self::Ambiguous => "Mehrdeutige Tiefe",
            Self::Views => "Sichten widersprechen sich",
            Self::Hidden => "Mögliche Verdeckung",
            Self::Edge => "Am Tiefensprung",
            Self::Isolated => "Ohne Nachbarpunkte",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Hit {
    /// Positive Z-Tiefe bezogen auf die gewählte Kamera, kein Strahlabstand.
    pub z: f64,
    /// Die Bits beziehen sich auf die Indizes in der Rekonstruktion.
    pub views: u64,
    pub ncc: f32,
    /// Größter Versatz des lokalen Optimums einer Stützkamera, in Pixeln.
    pub offset_px: f32,
    pub span_px: f32,
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(untagged)]
pub enum Cell {
    Point(Hit),
    Missing(Gap),
}
impl Cell {
    pub fn hit(self) -> Option<Hit> {
        if let Self::Point(v) = self {
            Some(v)
        } else {
            None
        }
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Map {
    pub version: u8,
    pub settings: Settings,
    pub lens: Lens,
    pub frame: Pose,
    pub sources: Vec<usize>,
    pub grid: [usize; 2],
    pub range: [f64; 2],
    pub cells: Vec<Cell>,
}
impl Map {
    pub fn count(&self) -> usize {
        self.cells
            .iter()
            .filter(|c| matches!(c, Cell::Point(_)))
            .count()
    }
    pub fn gaps(&self) -> [usize; 9] {
        let mut n = [0; 9];
        for &cell in &self.cells {
            if let Cell::Missing(g) = cell {
                n[g as usize] += 1
            }
        }
        n
    }
    pub fn pixel(&self, index: usize) -> P {
        let s = self.settings.step;
        [index % self.grid[0], index / self.grid[0]].map(|v| (v * s + s / 2) as f64 + 0.5)
    }
    pub fn index(&self, uv: P) -> Option<usize> {
        let [x, y] = uv;
        let s = self.settings.step;
        if x < 0. || y < 0. || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let (x, y) = (x as usize / s, y as usize / s);
        (x < self.grid[0] && y < self.grid[1]).then(|| x + y * self.grid[0])
    }
    pub fn xyz(&self, index: usize) -> Option<[f64; 3]> {
        let z = self.cells.get(index)?.hit()?.z;
        let [a, b] = self.lens.ray(self.pixel(index))?;
        let p =
            matrix(self.frame).transpose() * V::new(z * a, z * b, z) + V::from(self.frame.center);
        Some(p.into())
    }
    pub fn project(&self, index: usize, pose: Pose) -> Option<P> {
        self.lens.project(pose.camera(self.xyz(index)?))
    }
}
fn matrix(p: Pose) -> M {
    M::from_fn(|r, c| p.rotation[r][c])
}
#[derive(Clone, Copy)]
struct Pair<'a> {
    id: usize,
    r: M,
    t: V,
    other: &'a Gray,
}
impl Pair<'_> {
    #[inline]
    fn projection(&self, l: Lens, v: V, u: f64) -> Option<P> {
        l.project((v + self.t * u).into())
    }
}
fn quantile(v: &[f64], q: f64) -> f64 {
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// Sichtpaare werden nur aus den tatsächlichen Kameraposen gebildet.
/// Mehrere Blickrichtungen und lange Basen haben Vorrang vor Dopplungen.
fn prepare<'a>(
    s: &Solution,
    images: &'a [Gray],
    lens: Lens,
    settings: Settings,
) -> Result<(Map, Vec<Pair<'a>>)> {
    lens.validate()?;
    let Settings { pivot, step } = settings;
    let n = images.len();
    if n < 3 || n > 60 || pivot >= n || s.poses.len() != n || s.points.len() > 75000 {
        return Err(MISSING.into());
    }
    let grid = lens.size.map(|v| v as usize / step.max(1));
    if !(1..=16).contains(&step) || grid[0] * grid[1] > 150000 {
        return Err("Größeren Rasterabstand wählen. Höchstens 150.000 Messorte je Bild.".into());
    }
    if images.iter().any(|g| g.size() != lens.size) {
        return Err(BAD.into());
    }
    for &pose in &s.poses {
        let r = matrix(pose);
        if !r
            .iter()
            .chain(&pose.center)
            .chain(&pose.frame.focal)
            .all(|x| x.is_finite())
            || pose.center.iter().any(|x| x.abs() > 1.0e8)
            || (r.determinant() - 1.).abs() > 1.0e-6
            || (r.transpose() * r - M::identity()).norm() > 1.0e-6
            || (pose.frame.focal[0] - lens.fx).abs() > 1.0e-5
            || (pose.frame.focal[1] - lens.fy).abs() > 1.0e-5
        {
            return Err(BAD.into());
        }
    }
    let frame = s.poses[pivot];
    let mut depths = Vec::new();
    let mut shared = vec![0usize; n];
    for t in &s.points {
        if !t.xyz.iter().all(|q| q.is_finite())
            || t.views.len() > n
            || t.views.iter().any(|v| v.camera >= n)
        {
            return Err(BAD.into());
        }
        let p = frame.camera(t.xyz);
        if p[2] <= 1.0e-4 || p[2] > 1.0e7 || !t.views.iter().any(|v| v.camera == pivot) {
            continue;
        }
        depths.push(p[2]);
        for v in &t.views {
            shared[v.camera] += 1;
        }
    }
    if depths.len() < 12 {
        return Err("Zu wenige Tiefenwerte im gewählten Bild. Eine andere Kamera wählen.".into());
    }
    depths.sort_by(f64::total_cmp);
    let z = quantile(&depths, 0.5);
    let range = [
        (quantile(&depths, 0.025) * 0.78).max(z * 0.08),
        (quantile(&depths, 0.975) * 1.32).min(z * 20.),
    ];
    let mut options = Vec::new();
    let a = matrix(frame);
    for (id, &b) in s.poses.iter().enumerate() {
        if id == pivot {
            continue;
        }
        let r = matrix(b) * a.transpose();
        let t = matrix(b) * (V::from(frame.center) - V::from(b.center));
        let axis = r.column(2);
        let sep = t.cross(&axis).norm() / z;
        if axis.z < 0.65 || sep < 0.008 || sep > 1.3 {
            continue;
        }
        let q = 1. - ((sep / 0.14).ln()).abs() * 0.22 + ((1 + shared[id]) as f64).ln() * 0.085;
        options.push((
            q,
            Pair {
                id,
                r,
                t,
                other: &images[id],
            },
        ));
    }
    if options.len() < 2 {
        return Err(MISSING.into());
    }
    options.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut pairs = Vec::<Pair<'_>>::new();
    while !options.is_empty() && pairs.len() < MAX_VIEWS {
        let diversity = |p: &Pair| {
            let x = p.r.transpose() * p.t;
            pairs
                .iter()
                .map(|b| ((x - b.r.transpose() * b.t).norm() / z / 0.1).min(1.))
                .fold(1_f64, f64::min)
        };
        let idx = options
            .iter()
            .enumerate()
            .map(|(i, (q, p))| (i, q + 0.5 * diversity(p)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0;
        pairs.push(options.remove(idx).1);
    }
    let sources = pairs.iter().map(|p| p.id).collect();
    let result = Map {
        version: 1,
        settings,
        lens,
        frame,
        sources,
        grid,
        range,
        cells: vec![Cell::Missing(Gap::Border); grid[0] * grid[1]],
    };
    Ok((result, pairs))
}
pub fn compute(
    s: &Solution,
    images: &[Gray],
    lens: Lens,
    settings: Settings,
    mut progress: impl FnMut(usize, usize) -> Result<()>,
) -> Result<Map> {
    let (mut map, pairs) = prepare(s, images, lens, settings)?;
    let [w, h] = map.grid;
    let total = h + 3;
    let source = &images[settings.pivot];
    let warp = vergleich::Sweep::new(map.range, lens, source, &pairs);
    for j in 0..h {
        progress(j, total)?;
        for i in 0..w {
            let k = i + j * w;
            map.cells[k] = match warp.pixel(map.pixel(k)) {
                Ok(hit) => Cell::Point(hit),
                Err(gap) => Cell::Missing(gap),
            };
        }
    }
    progress(h, total)?;
    sicht::filter(&mut map, &pairs, || progress(h + 1, total))?;
    progress(total, total)?;
    Ok(map)
}

/// Eine geschlossene Stützung grenzt eine zusammenhängende Fläche von
/// einseitigen Treffern an Rändern ab. Fehlende Punktdaten nie ergänzen.
impl Map {
    pub fn interior(&self, index: usize, rgb: &[u8]) -> bool {
        let Some(p) = self.cells.get(index).and_then(|v| v.hit()) else {
            return false;
        };
        let [w, h] = self.grid;
        let [a, b] = self.lens.size.map(|v| v as usize);
        if w < 3
            || h < 3
            || index % w == 0
            || index % w + 1 >= w
            || index / w == 0
            || index / w + 1 >= h
            || a.checked_mul(b).and_then(|k| k.checked_mul(3)) != Some(rgb.len())
        {
            return false;
        }
        // Das grobe Korrelationsfenster reicht vier Pixel über die Mitte hinaus.
        // Ein feineres Raster darf den Prüfbereich nicht verkleinern.
        for d in 1..=4usize.div_ceil(self.settings.step.max(1)) {
            if index % w < d || index / w < d || index % w + d >= w || index / w + d >= h {
                return false;
            }
            let mut ring = [false; 8];
            let dy = w * d;
            for (c, j) in ring.iter_mut().zip([
                index - dy - d,
                index - dy,
                index - dy + d,
                index + d,
                index + dy + d,
                index + dy,
                index + dy - d,
                index - d,
            ]) {
                let limit = if d == 1 { 0.01 } else { 0.015 };
                *c = self
                    .cells
                    .get(j)
                    .and_then(|v| v.hit())
                    .is_some_and(|v| (v.z / p.z - 1.).abs() <= limit);
            }
            // Eine freie Halbebene heißt, dass die Mitte am Außenrand liegt.
            if (0..8).any(|i| !(0..3).any(|t| ring[(i + t) % 8])) {
                return false;
            }
        }
        let [x, y] = self.pixel(index).map(|p| p as usize);
        if x == 0 || y == 0 || x + 1 >= a || y + 1 >= b {
            return false;
        }
        let origin = (y * a + x) * 3;
        for v in y - 1..=y + 1 {
            for u in x - 1..=x + 1 {
                let base = (v * a + u) * 3;
                let contrast: i32 = (0..3)
                    .map(|q| (rgb[base + q] as i32 - rgb[origin + q] as i32).pow(2))
                    .sum();
                if contrast >= 48 * 48 {
                    return false;
                }
            }
        }
        true
    }
}
#[cfg(test)]
mod interior_tests {
    use super::*;
    #[test]
    fn offene_seite_und_farbkante_sperren_die_flaeche() {
        let (s, g, l) = super::tests::setup(0.3);
        let mut map = compute(&s, &g, l, Settings { pivot: 1, step: 4 }, |_, _| Ok(())).unwrap();
        let k = map.index([80., 56.]).unwrap();
        let mut rgb = vec![80; 160 * 112 * 3];
        let cell = map.cells[k];
        assert!(cell.hit().is_some());
        map.cells.fill(cell);
        assert!(map.interior(k, &rgb));
        assert!(!map.interior(k, &rgb[3..]));
        assert!(!map.interior(0, &rgb));
        let [x, y] = map.pixel(k).map(|p| p as usize);
        let j = (160 * y + x) * 3;
        rgb[j + 3] += 48;
        assert!(!map.interior(k, &rgb));
        rgb[j + 3] = rgb[j];
        let w = map.grid[0];
        map.cells[k - w - 1..=k - w + 1].fill(Cell::Missing(Gap::Edge));
        assert!(!map.interior(k, &rgb));
        map.cells[k - w] = cell;
        assert!(map.interior(k, &rgb));
    }
}
