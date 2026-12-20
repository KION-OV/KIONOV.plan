//! Gemeinsames Kameramodell für Fotoaufmaß und spätere Sichtstrahlen.
//! Bildkoordinaten beginnen an der linken oberen Bildkante, die Mitte
//! des ersten Pixels liegt bei (0,5 | 0,5). Kameratiefe ist vor der Linse positiv.
use crate::Result;
type Point = [f64; 2];
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Lens {
    pub size: [u32; 2],
    pub fx: f64,
    pub fy: f64,
    pub cx: f64,
    pub cy: f64,
    pub k1: f64,
    pub k2: f64,
    pub p1: f64,
    pub p2: f64,
}
impl Default for Lens {
    fn default() -> Self {
        Self::pinhole([1280, 960])
    }
}
impl Lens {
    pub fn pinhole(size: [u32; 2]) -> Self {
        let f = size[0].max(size[1]) as f64;
        Self {
            size,
            fx: f,
            fy: f,
            cx: size[0] as f64 * 0.5,
            cy: size[1] as f64 * 0.5,
            k1: 0.,
            k2: 0.,
            p1: 0.,
            p2: 0.,
        }
    }
    pub fn parameters(self) -> [f64; 8] {
        let s = self.size[0].max(self.size[1]) as f64;
        [
            self.fx / s,
            self.fy / s,
            self.cx / s,
            self.cy / s,
            self.k1,
            self.k2,
            self.p1,
            self.p2,
        ]
    }
    pub fn unpack(size: [u32; 2], a: &[f64]) -> Self {
        let s = size[0].max(size[1]) as f64;
        Self {
            size,
            fx: a[0] * s,
            fy: a[1] * s,
            cx: a[2] * s,
            cy: a[3] * s,
            k1: a[4],
            k2: a[5],
            p1: a[6],
            p2: a[7],
        }
    }
    /// Radiale Verzeichnung k1, k2 und dezentrische Terme p1, p2.
    fn distort(&self, [x, y]: Point) -> (Point, [f64; 3]) {
        let s = x * x + y * y;
        let g = 1. + s * (self.k1 + s * self.k2);
        let dg = 2. * (self.k1 + 2. * s * self.k2);
        let u = x * g + 2. * self.p1 * x * y + self.p2 * (s + 2. * x * x);
        let v = y * g + self.p1 * (s + 2. * y * y) + 2. * self.p2 * x * y;
        let a = g + x * x * dg + 2. * self.p1 * y + 6. * self.p2 * x;
        let b = x * y * dg + 2. * self.p1 * x + 2. * self.p2 * y;
        let c = g + y * y * dg + 6. * self.p1 * y + 2. * self.p2 * x;
        ([u, v], [a, b, c])
    }
    pub fn pixel(self, ray: Point) -> Point {
        let ([x, y], _) = self.distort(ray);
        [x * self.fx + self.cx, y * self.fy + self.cy]
    }
    pub fn project(self, [x, y, z]: [f64; 3]) -> Option<Point> {
        if !z.is_finite() || z <= 1e-8 {
            return None;
        }
        let p = self.pixel([x / z, y / z]);
        p.iter().all(|n| n.is_finite()).then_some(p)
    }
    pub fn ray(self, [u, v]: Point) -> Option<Point> {
        let target = [(u - self.cx) / self.fx, (v - self.cy) / self.fy];
        let mut at = target;
        for _ in 0..24 {
            let ([x, y], [a, b, c]) = self.distort(at);
            let det = a * c - b * b;
            if !det.is_finite() || det <= 1e-10 || a <= 0. || c <= 0. {
                return None;
            }
            let (rx, ry) = (x - target[0], y - target[1]);
            if rx.hypot(ry) < 1e-12 {
                return Some(at);
            }
            at[0] -= (c * rx - b * ry) / det;
            at[1] -= (a * ry - b * rx) / det;
        }
        None
    }
    pub fn validate(&self) -> Result<()> {
        let [w, h] = self.size;
        let max = w.max(h) as f64;
        if w.min(h) < 64 || w.max(h) > 16384 || w as u64 * h as u64 > 48_000_000 {
            return Err(
                "Bildgröße außerhalb des unterstützten Bereichs von 64 Pixeln bis 48 Megapixeln."
                    .into(),
            );
        }
        if !self.parameters().iter().all(|v| v.is_finite())
            || ![self.fx, self.fy]
                .iter()
                .all(|f| (0.18..=12.0).contains(&(f / max)))
            || !(0.65..=1.5).contains(&(self.fx / self.fy))
            || ![self.cx / w as f64, self.cy / h as f64]
                .iter()
                .all(|c| (0.1..=0.9).contains(c))
            || self.k1.abs() > 2.
            || self.k2.abs() > 4.
            || self.p1.abs() > 0.15
            || self.p2.abs() > 0.15
        {
            return Err(
                "Brennweite, Hauptpunkt und Verzeichnung für diese Bildgröße prüfen.".into(),
            );
        }
        for y in 0..=8 {
            for x in 0..=8 {
                let p = [x as f64 * w as f64 / 8., y as f64 * h as f64 / 8.];
                let Some(ray) = self.ray(p) else {
                    return Err(
                        "Die Verzeichnung am Bildrand lässt sich nicht eindeutig zurückrechnen."
                            .into(),
                    );
                };
                let q = self.pixel(ray);
                if (q[0] - p[0]).hypot(q[1] - p[1]) > 1e-6 {
                    return Err("Rückprojektion der Kamera instabil.".into());
                }
            }
        }
        Ok(())
    }
}

impl Lens {
    /// Maßstäbliche Bildverkleinerung einschließlich der Lage des Hauptpunkts.
    pub fn resized(mut self, size: [u32; 2]) -> Result<Self> {
        self.validate()?;
        let [x, y] = std::array::from_fn(|i| size[i] as f64 / self.size[i] as f64);
        self.fx *= x;
        self.fy *= y;
        self.cx *= x;
        self.cy *= y;
        self.size = size;
        self.validate()?;
        Ok(self)
    }
}
