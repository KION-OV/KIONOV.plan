//! Zweipunktperspektive mit senkrechten Gebäudekanten und unabhängig
//! verschiebbarem Horizont. Eine Kameraberechnung für Bild, Vorschau und Export.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lens {
    #[default]
    Straight,
    Aerial,
    Parallel,
}
impl Lens {
    pub const ALL: [Self; 3] = [Self::Straight, Self::Aerial, Self::Parallel];
    pub fn label(self) -> &'static str {
        match self {
            Self::Straight => "Augenhöhe",
            Self::Aerial => "Vogelblick",
            Self::Parallel => "Parallel",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub lens: Lens,
    /// Azimut des Auges, von der Südansicht aus gegen den Uhrzeigersinn.
    pub yaw: f32,
    pub pitch: f32,
    pub eye: f32,
    pub mm: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    /// Frei gesetzte Kamera. Bezugspunkt am Fußboden in derselben
    /// rechtshändigen metrischen Szene wie die Dreiecke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foot: Option<V>,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            lens: Lens::Straight,
            yaw: 31.,
            pitch: 23.,
            eye: 1.6,
            mm: 42.,
            zoom: 1.,
            pan: [0.; 2],
            foot: None,
        }
    }
}
impl Camera {
    pub fn validate(&self) -> R<()> {
        if !(-360.0..=360.0).contains(&self.yaw)
            || self
                .foot
                .is_some_and(|p| !p.valid() || self.lens != Lens::Straight)
            || !(0.0..=89.99).contains(&self.pitch)
            || !(0.15..=80.).contains(&self.eye)
            || !(18.0..=140.).contains(&self.mm)
            || !(0.3..=12.0).contains(&self.zoom)
            || !self.pan.iter().all(|v| (-4.0..=4.0).contains(v))
        {
            return Err("Blickrichtung, Höhe oder Bildfeld unzulässig.".into());
        }
        Ok(())
    }
    pub fn reset(&mut self) {
        self.zoom = 1.;
        self.pan = [0.; 2];
    }
    pub fn spin(&mut self, yaw: f32, pitch: f32) {
        self.yaw = (self.yaw + yaw + 180.).rem_euclid(360.) - 180.;
        if self.lens != Lens::Straight {
            self.pitch = (self.pitch + pitch).clamp(0., 89.99)
        }
    }
    pub fn zoom_at(&mut self, factor: f32, x: f32, y: f32) {
        let initial = self.zoom;
        self.zoom = (initial * factor).clamp(0.3, 12.);
        let factor = self.zoom / initial;
        for (u, s) in self.pan.iter_mut().zip([x - 0.5, 0.5 - y]) {
            *u = ((*u + s) * factor - s).clamp(-4., 4.)
        }
    }
    pub fn frame(&self, lo: V, hi: V, ground: f32, aspect: f32) -> R<Frame> {
        self.validate()?;
        if !lo.valid()
            || !hi.valid()
            || lo.min(hi) != lo
            || !ground.is_finite()
            || ground.abs() > 2e6
            || !(0.25..=4.).contains(&aspect)
            || (hi - lo).length() < 0.005
        {
            return Err("Die Szene hat keine verwertbare Ausdehnung.".into());
        }
        let (s, c) = self.yaw.to_radians().sin_cos();
        let pitch = if self.lens == Lens::Straight {
            0.
        } else {
            self.pitch.to_radians()
        };
        let (sin, cos) = pitch.sin_cos();
        let forward = V(-s * cos, c * cos, -sin);
        let right = V(c, s, 0.);
        let up = right.cross(forward);
        if let Some(p) = self.foot {
            if (p - (lo + hi) * 0.5).length() > ((hi - lo).length() * 2.).max(20.) {
                return Err("Der Standpunkt liegt außerhalb des Bildbereichs.".into());
            }
            let frame = Frame {
                eye: p + V::Z * self.eye,
                forward,
                right,
                up,
                width: 36. / self.mm / self.zoom,
                aspect,
                orthographic: false,
                shift: [self.pan[0], self.pan[1] / aspect],
            };
            frame.validate()?;
            return Ok(frame);
        }
        let mut center = (lo + hi) * 0.5;
        if self.lens == Lens::Straight {
            center.2 = ground + self.eye
        }
        let points: [V; 8] = std::array::from_fn(|i| {
            let p = V(
                if i & 1 == 1 { lo.0 } else { hi.0 },
                if i & 2 == 2 { lo.1 } else { hi.1 },
                if i & 4 == 4 { lo.2 } else { hi.2 },
            ) - center;
            V(p.dot(right), p.dot(up), p.dot(forward))
        });
        let ortho = self.lens == Lens::Parallel;
        let width = if ortho { 1. } else { 36. / self.mm };
        let size = (hi - lo).length();
        let front = points.iter().map(|p| -p.2).fold(0., f32::max);
        let range = |d: f32| {
            let mut l = f32::MAX;
            let mut r = f32::MIN;
            let mut t = f32::MIN;
            let mut b = f32::MAX;
            for p in points {
                let div = if ortho { d } else { d + p.2 };
                let x = p.0 / div / width;
                let y = p.1 / div / width;
                l = l.min(x);
                r = r.max(x);
                b = b.min(y);
                t = t.max(y)
            }
            ([r - l, (t - b) * aspect], [(r + l) * 0.5, (t + b) * 0.5])
        };
        let mut near = if ortho { 0.0001 } else { front + 0.01 };
        let mut far = near + (size + 1.) * 48.;
        for _ in 0..31 {
            let d = (near + far) * 0.5;
            let [w, h] = range(d).0;
            if w <= 0.88 && h <= 0.806 {
                far = d
            } else {
                near = d
            }
        }
        let [sx, sy] = range(far).1;
        let eye = center - forward * if ortho { size * 1.1 + 1. } else { far };
        let w = if ortho { far } else { width };
        let f = Frame {
            eye,
            forward,
            right,
            up,
            width: w / self.zoom,
            aspect,
            orthographic: ortho,
            shift: [
                sx * self.zoom + self.pan[0],
                sy * self.zoom + self.pan[1] / aspect,
            ],
        };
        f.validate()?;
        Ok(f)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub eye: V,
    pub forward: V,
    pub right: V,
    pub up: V,
    pub width: f32,
    pub aspect: f32,
    pub shift: [f32; 2],
    pub orthographic: bool,
}
impl Frame {
    pub fn validate(&self) -> R<()> {
        if !self.eye.valid()
            || !(0.00001..=2.0e6).contains(&self.width)
            || !(0.25..=4.).contains(&self.aspect)
            || !self.shift.iter().all(|s| s.is_finite() && s.abs() <= 100.)
            || ![self.forward, self.right, self.up]
                .iter()
                .all(|p| (p.length() - 1.).abs() < 1e-4)
            || (self.right.cross(self.forward) - self.up).length() > 1e-4
        {
            return Err("Ungültige Projektion.".into());
        }
        Ok(())
    }
    pub fn ray(self, x: f32, y: f32) -> (V, V) {
        let v = self.right * ((x - 0.5 + self.shift[0]) * self.width)
            + self.up * (((0.5 - y) / self.aspect + self.shift[1]) * self.width);
        if self.orthographic {
            (self.eye + v, self.forward)
        } else {
            (self.eye, (self.forward + v).unit())
        }
    }
    pub fn project(self, p: V) -> Option<[f32; 3]> {
        let d = p - self.eye;
        let z = d.dot(self.forward);
        if z <= 0. {
            return None;
        }
        let w = if self.orthographic {
            self.width
        } else {
            self.width * z
        };
        Some([
            d.dot(self.right) / w - self.shift[0] + 0.5,
            0.5 - (d.dot(self.up) / w - self.shift[1]) * self.aspect,
            z,
        ])
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standort_und_blickrichtung_bleiben_beim_formatwechsel() {
        let c = Camera {
            foot: Some(V(2., -3., -2.88)),
            eye: 1.55,
            mm: 22.,
            yaw: 90.,
            ..Default::default()
        };
        let lo = V(-2., -6., -3.1);
        let hi = V(9., 3., 5.);
        for a in [0.6, 1., 1.6] {
            let frame = c.frame(lo, hi, -0.18, a).unwrap();
            let (o, v) = frame.ray(0.5, 0.5);
            assert!((o - V(2., -3., -1.33)).length() < 1e-5 && (v + V::X).length() < 1e-5);
            let back = frame.project(o + V::X * 0.1);
            assert!(back.is_none());
            let mut z = c;
            z.zoom_at(1.7, 0.45, 0.30);
            let (_, lead) = frame.ray(0.45, 0.30);
            let focus = z
                .frame(lo, hi, -0.18, a)
                .unwrap()
                .project(o + lead * 3.)
                .unwrap();
            assert!((focus[0] - 0.45).abs() < 1e-5 && (focus[1] - 0.3).abs() < 1e-5);
        }
        let mut invalid = c;
        invalid.lens = Lens::Aerial;
        assert!(invalid.validate().is_err());
        let lost = Camera {
            foot: Some(V(f32::NAN, 0., 0.)),
            ..c
        };
        assert!(lost.validate().is_err());
        let far = Camera {
            foot: Some(V(100., 55., 1.)),
            ..c
        };
        assert!(far.frame(lo, hi, 0., 1.6).is_err());
        let old = serde_json::to_value(Camera::default()).unwrap();
        assert!(old.get("foot").is_none());
        assert_eq!(
            serde_json::from_value::<Camera>(old).unwrap(),
            Camera::default()
        );
    }
    #[test]
    fn objekt_passt_im_quadrat_und_im_hochformat_auf_die_platte() {
        let lo = V(-5., -12., -1.);
        let hi = V(9., 3., 15.);
        for lens in Lens::ALL {
            for aspect in [0.5, 1., 1.5, 2.1] {
                for yaw in [-170., -35., 0., 12., 69., 178.] {
                    let c = Camera {
                        lens,
                        yaw,
                        ..Default::default()
                    };
                    let f = c.frame(lo, hi, -1., aspect).unwrap();
                    for x in [lo.0, hi.0] {
                        for y in [lo.1, hi.1] {
                            let mut prev = None;
                            for z in [lo.2, hi.2] {
                                let p = V(x, y, z);
                                let [u, v, _] = f.project(p).unwrap();
                                assert!(u >= 0.059 && u <= 0.941 && v >= 0.095 && v <= 0.905);
                                let (o, d) = f.ray(u, v);
                                assert!((p - o).cross(d).length() < 2e-5);
                                if let Some(old) = prev {
                                    if lens == Lens::Straight {
                                        assert_eq!(u, old)
                                    }
                                }
                                prev = Some(u)
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn zoom_unterm_zeiger_erhaelt_bildpunkt() {
        for lens in Lens::ALL {
            let mut c = Camera {
                lens,
                ..Default::default()
            };
            let view = |c: Camera| c.frame(V::ZERO, V(16., 8., 9.2), 0., 1.6).unwrap();
            let x = 0.443;
            let y = 0.653;
            let (o, d) = view(c).ray(x, y);
            let p = o + d * 20.;
            c.zoom_at(2.4, x, y);
            let [u, v, _] = view(c).project(p).unwrap();
            assert!((u - x).abs() + (v - y).abs() < 2e-5)
        }
    }
}
