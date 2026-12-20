//! Lokaler Bildvergleich für das Aufmaß. Koordinaten beziehen sich auf Pixelmitten.
//! Die Bildfolge ist auch ohne bekannte Brennweite prüfbar. Sie erzeugt noch keinen Maßstab.
use crate::Result;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
mod ecken;
pub mod epipolar;
#[cfg(test)]
mod tests;
mod zuordnung;

pub type P = [f64; 2];
pub const LIMIT: usize = 1200;
#[derive(Clone, Debug)]
pub struct Gray {
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) data: Arc<[u8]>,
}
impl Gray {
    pub fn new(w: usize, h: usize, data: Vec<u8>) -> Result<Self> {
        if !(72..=4096).contains(&w)
            || !(72..=4096).contains(&h)
            || w * h > 4_194_304
            || data.len() != w * h
        {
            return Err("Ungültige Bildgröße für den lokalen Abgleich.".into());
        }
        Ok(Self {
            w,
            h,
            data: data.into(),
        })
    }
    pub fn size(&self) -> [u32; 2] {
        [self.w as u32, self.h as u32]
    }
    pub fn pixels(&self) -> &[u8] {
        &self.data
    }
    fn val(&self, x: usize, y: usize) -> f64 {
        self.data[y * self.w + x] as f64
    }
    pub fn at(&self, p: P) -> Option<f64> {
        let [x, y] = p.map(|n| n - 0.5);
        if !(0. ..(self.w - 1) as f64).contains(&x) || !(0. ..(self.h - 1) as f64).contains(&y) {
            return None;
        }
        let (ix, iy) = (x as usize, y as usize);
        let (a, b) = (x - ix as f64, y - iy as f64);
        Some(
            (1. - b) * ((1. - a) * self.val(ix, iy) + a * self.val(ix + 1, iy))
                + b * ((1. - a) * self.val(ix, iy + 1) + a * self.val(ix + 1, iy + 1)),
        )
    }
    fn blur(&self) -> Self {
        let mut t = vec![0u16; self.data.len()];
        let mut out = self.data.to_vec();
        let d = &self.data;
        let w = self.w;
        for i in 1..self.data.len() - 1 {
            t[i] = d[i - 1] as u16 + 2 * d[i] as u16 + d[i + 1] as u16
        }
        for i in w + 1..self.data.len() - w - 1 {
            out[i] = ((t[i - w] + 2 * t[i] + t[i + w] + 8) / 16) as u8
        }
        Self {
            w,
            h: self.h,
            data: out.into(),
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Quality {
    pub size: [u32; 2],
    pub focus: f64,
    pub contrast: f64,
    pub features: u32,
    pub coverage: f64,
}
impl Quality {
    pub fn issue(&self) -> Option<&'static str> {
        if self.contrast < 8. {
            Some("Zu wenig Kontrast")
        } else if self.focus < 2.1 {
            Some("Unscharf")
        } else if self.features < 16 || self.coverage < 0.08 {
            Some("Zu wenige verteilte Merkmale")
        } else {
            None
        }
    }
    pub fn valid(&self) -> bool {
        self.size.iter().all(|n| (72..=4096).contains(n))
            && (0. ..=1200.).contains(&self.focus)
            && (0. ..=255.).contains(&self.contrast)
            && self.features as usize <= LIMIT
            && (0. ..=1.).contains(&self.coverage)
    }
}
#[derive(Clone, Debug)]
struct Feature {
    xy: P,
    desc: [u64; 4],
    rot: [u64; 4],
    strength: f64,
    angle: f64,
}
#[derive(Clone, Debug)]
pub struct Frame {
    pub quality: Quality,
    pixels: Gray,
    features: Vec<Feature>,
}

impl Frame {
    /// Robuste Bildverschiebung zwischen dem ersten und einem späteren
    /// Bild derselben Spur. Gradienten beider Bilder, Helligkeitsausgleich
    /// und unabhängige Rückprüfung.
    pub(crate) fn follow(&self, b: &Frame, x: P, y: P) -> Option<P> {
        fn align(a: &Gray, b: &Gray, x: P, y: P) -> Option<P> {
            use nalgebra::{Matrix3, Vector3};
            let mut u = Vector3::<f64>::zeros();
            for _ in 0..10 {
                let mut h = Matrix3::<f64>::zeros();
                let mut rhs = Vector3::<f64>::zeros();
                for dy in -7..=7 {
                    for dx in -7..=7 {
                        let (i, j) = (dx as f64, dy as f64);
                        let (p, q) = (x[0] + i, x[1] + j);
                        let (r, s) = (y[0] + i + u[0], y[1] + j + u[1]);
                        let e = a.at([p, q])? - b.at([r, s])? - u[2];
                        let gx = (a.at([p + 1., q])? - a.at([p - 1., q])? + b.at([r + 1., s])?
                            - b.at([r - 1., s])?)
                            * 0.25;
                        let gy = (a.at([p, q + 1.])? - a.at([p, q - 1.])? + b.at([r, s + 1.])?
                            - b.at([r, s - 1.])?)
                            * 0.25;
                        let w = 1. / (1. + (e / 14.).powi(2));
                        let g = Vector3::new(gx, gy, 1.);
                        h += g * g.transpose() * w;
                        rhs += g * (w * e);
                    }
                }
                if h.determinant() < 1e5 {
                    return None;
                }
                let d = h.cholesky()?.solve(&rhs);
                u += d;
                if !u.iter().all(|n| n.is_finite()) || u[0].hypot(u[1]) > 3.1 {
                    return None;
                }
                if d[0].hypot(d[1]) < 0.003 {
                    break;
                }
            }
            Some([y[0] + u[0], y[1] + u[1]])
        }
        let at = align(&self.pixels, &b.pixels, x, y)?;
        let r = zuordnung::correlation(&self.pixels, &b.pixels, x, at, 0.)?;
        if r < 0.86 {
            return None;
        }
        let back = align(&b.pixels, &self.pixels, at, x)?;
        if (back[0] - x[0]).hypot(back[1] - x[1]) > 0.38 {
            return None;
        }
        Some(at)
    }
}

impl Frame {
    pub fn analyze(g: &Gray, poll: impl FnMut() -> Result<()>) -> Result<Self> {
        ecken::analyze(g, poll)
    }
    pub fn locations(&self) -> impl Iterator<Item = P> + '_ {
        self.features.iter().map(|f| f.xy)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Match {
    pub a: P,
    pub b: P,
    pub ia: u32,
    pub ib: u32,
    pub distance: u16,
    pub error: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub candidates: u32,
    pub inliers: Vec<Match>,
    pub coverage: f64,
    pub motion: f64,
    pub fundamental: Option<[[f64; 3]; 3]>,
    pub planar: bool,
}
impl Pair {
    pub fn issue(&self) -> Option<&'static str> {
        if self.inliers.len() < 12
            || (self.inliers.len() as f64) < self.candidates as f64 * 0.18
            || self.coverage < 0.08
        {
            Some("Überschneidung zu klein")
        } else if self.motion < 1.6 {
            Some("Fast identisches Bild")
        } else {
            None
        }
    }
    pub fn validate(&self, a: Quality, b: Quality) -> bool {
        use std::collections::BTreeSet;
        let fits = |xy: P, q: Quality| {
            xy.iter()
                .zip(q.size)
                .all(|(&x, w)| (0. ..w as f64).contains(&x))
        };
        let (mut sa, mut sb) = (BTreeSet::new(), BTreeSet::new());
        self.candidates <= a.features.min(b.features)
            && self.inliers.len() <= self.candidates as usize
            && (0. ..=1.).contains(&self.coverage)
            && (0. ..=6000.).contains(&self.motion)
            && !self
                .fundamental
                .is_some_and(|m| m.iter().flatten().any(|x| !x.is_finite()))
            && self.inliers.iter().all(|v| {
                sa.insert(v.ia)
                    && sb.insert(v.ib)
                    && v.ia < a.features
                    && v.ib < b.features
                    && fits(v.a, a)
                    && fits(v.b, b)
                    && v.distance <= 256
                    && (0. ..=20.).contains(&v.error)
            })
    }
}
fn coverage(size: [u32; 2], points: impl Iterator<Item = P>) -> f64 {
    let mut bits = 0_u64;
    for [x, y] in points {
        let u = ((x * 8. / size[0] as f64) as u32).min(7);
        let v = ((y * 6. / size[1] as f64) as u32).min(5);
        bits |= 1 << (8 * v + u);
    }
    bits.count_ones() as f64 / 48.
}
pub fn compare(a: &Frame, b: &Frame, mut poll: impl FnMut() -> Result<()>) -> Result<Pair> {
    let points = zuordnung::pair(a, b, &mut poll)?;
    let candidates = points.len() as u32;
    let coherent = zuordnung::consistent(a.quality.size, b.quality.size, &points, &mut poll)?;
    let (inliers, fundamental, planar) = epipolar::filter(&coherent, &mut poll)?;
    let cover = coverage(a.quality.size, inliers.iter().map(|v| v.a))
        .min(coverage(b.quality.size, inliers.iter().map(|v| v.b)));
    let mut delta: Vec<_> = inliers
        .iter()
        .map(|v| {
            let p = std::array::from_fn::<_, 2, _>(|i| {
                v.b[i] * a.quality.size[i] as f64 / b.quality.size[i] as f64 - v.a[i]
            });
            p[0].hypot(p[1])
        })
        .collect();
    delta.sort_unstable_by(f64::total_cmp);
    let motion = delta.get(delta.len() / 2).copied().unwrap_or_default();
    Ok(Pair {
        candidates,
        inliers,
        coverage: cover,
        motion,
        fundamental,
        planar,
    })
}
