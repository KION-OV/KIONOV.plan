//! Kreis und Rechteck in der Ebene, Zylinder im Raum. Zuerst eine direkte
//! Lösung, danach Ausgleich der senkrechten Abstände.
use super::V;
use nalgebra::{Matrix3, SMatrix, SVector};
pub(super) type P2 = [f64; 2];

pub(super) fn quantil(werte: &[f64], q: f64) -> f64 {
    let mut w = werte.to_vec();
    if w.is_empty() {
        return 0.;
    }
    let k = ((w.len() - 1) as f64 * q) as usize;
    *w.select_nth_unstable_by(k, f64::total_cmp).1
}
pub(super) fn median(werte: &[f64]) -> f64 {
    quantil(werte, 0.5)
}
/// Quadratisches Mittel mit begrenztem Einfluss einzelner Ausreißer.
pub(super) fn gekappt(abstand: impl Iterator<Item = f64>, kappe: f64) -> f64 {
    let mut n = 0.;
    let mut sum = 0.;
    for d in abstand {
        n += 1.;
        sum += d.abs().min(kappe).powi(2);
    }
    if n > 0. {
        (sum / n).sqrt()
    } else {
        f64::INFINITY
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Kreis {
    pub m: P2,
    pub r: f64,
}
impl Kreis {
    pub fn abstand(&self, p: P2) -> f64 {
        (p[0] - self.m[0]).hypot(p[1] - self.m[1]) - self.r
    }
    pub fn kosten(&self, q: &[P2], kappe: f64) -> f64 {
        gekappt(q.iter().map(|p| self.abstand(*p)), kappe)
    }
    pub fn neu(q: &[P2], schritte: usize) -> Option<Self> {
        if q.len() < 6 {
            return None;
        }
        let n = q.len() as f64;
        let c = [0, 1].map(|k| q.iter().map(|p| p[k]).sum::<f64>() / n);
        let mut a = Matrix3::<f64>::zeros();
        let mut b = V::zeros();
        for p in q {
            let [x, y] = [p[0] - c[0], p[1] - c[1]];
            let zeile = V::new(2. * x, 2. * y, 1.);
            a += zeile * zeile.transpose();
            b += zeile * (x * x + y * y);
        }
        let l = a.lu().solve(&b)?;
        let rr = l[2] + l[0] * l[0] + l[1] * l[1];
        if !rr.is_finite() || rr <= 0. {
            return None;
        }
        let (mut x, mut y, mut r) = (l[0], l[1], rr.sqrt());
        for _ in 0..schritte {
            let mut a = Matrix3::<f64>::zeros();
            let mut b = V::zeros();
            for p in q {
                let [dx, dy] = [p[0] - c[0] - x, p[1] - c[1] - y];
                let d = dx.hypot(dy) + 1e-12;
                let zeile = V::new(-dx / d, -dy / d, -1.);
                a += zeile * zeile.transpose();
                b -= zeile * (d - r);
            }
            let l = a.lu().solve(&b)?;
            x += l[0];
            y += l[1];
            r += l[2];
            if !(r.is_finite() && x.is_finite() && y.is_finite()) || !(1e-4..=50.).contains(&r) {
                return None;
            }
        }
        Some(Self {
            m: [x + c[0], y + c[1]],
            r,
        })
    }
}

/// Punkte im gedrehten Achsenkreuz mit den Grenzen links, rechts, unten, oben.
pub(super) struct Kasten {
    pub a: Vec<f64>,
    pub b: Vec<f64>,
    pub grenze: [f64; 4],
}
impl Kasten {
    pub fn neu(q: &[P2], winkel: f64) -> Self {
        let (s, c) = winkel.sin_cos();
        let a = q.iter().map(|p| p[0] * c + p[1] * s).collect::<Vec<_>>();
        let b = q.iter().map(|p| p[1] * c - p[0] * s).collect::<Vec<_>>();
        let grenze = [
            quantil(&a, 0.005),
            quantil(&a, 0.995),
            quantil(&b, 0.005),
            quantil(&b, 0.995),
        ];
        Self { a, b, grenze }
    }
    pub fn laenge(&self) -> f64 {
        self.grenze[1] - self.grenze[0]
    }
    pub fn breite(&self) -> f64 {
        self.grenze[3] - self.grenze[2]
    }
    fn kosten(&self, kappe: f64) -> f64 {
        let g = &self.grenze;
        gekappt(
            self.a.iter().zip(&self.b).map(|(a, b)| {
                (a - g[0])
                    .abs()
                    .min((a - g[1]).abs())
                    .min((b - g[2]).abs())
                    .min((b - g[3]).abs())
            }),
            kappe,
        )
    }
}
/// Für die Drehung genügt eine gleichmäßige Auswahl der Punkte.
fn auswahl(q: &[P2]) -> Vec<P2> {
    q.iter().copied().step_by(q.len() / 4000 + 1).collect()
}
/// Drehung mit dem kleinsten Wert, erst in Grad, dann in Zehntelgrad.
fn drehung(bis: i32, wert: impl Fn(f64) -> f64) -> f64 {
    let beste = |liste: &mut dyn Iterator<Item = f64>| {
        let mut best = (f64::INFINITY, 0.);
        for w in liste {
            let k = wert(w);
            if k < best.0 {
                best = (k, w);
            }
        }
        best.1
    };
    let grob = beste(&mut (0..bis).map(|g| f64::from(g).to_radians()));
    beste(&mut (-10..=10).map(|g| grob + (f64::from(g) / 10.).to_radians()))
}
/// Rechteckkontur: Drehung und mittlerer Abstand der Punkte zum Umriss.
pub(super) fn rechteck(q: &[P2], kappe: f64) -> (f64, f64) {
    let teil = auswahl(q);
    let w = drehung(90, |w| Kasten::neu(&teil, w).kosten(kappe));
    (w, Kasten::neu(q, w).kosten(kappe))
}
/// Drehung des kleinsten umschließenden Rechtecks, Länge vor Breite.
pub(super) fn streifen(q: &[P2]) -> f64 {
    let teil = auswahl(q);
    let w = drehung(180, |w| {
        let k = Kasten::neu(&teil, w);
        k.laenge() * k.breite()
    });
    let k = Kasten::neu(q, w);
    if k.laenge() < k.breite() {
        w + std::f64::consts::FRAC_PI_2
    } else {
        w
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Zylinder {
    pub o: V,
    pub d: V,
    pub r: f64,
    pub rms: f64,
    /// Standardabweichung des Radius aus dem Ausgleich.
    pub sr: f64,
}
/// Zwei Richtungen quer zur Achse.
pub(super) fn quer(d: &V) -> (V, V) {
    let hilfe = if d.x.abs() < 0.9 { V::x() } else { V::y() };
    let x = d.cross(&hilfe).normalize();
    (x, d.cross(&x))
}
impl Zylinder {
    /// Station entlang der Achse und Abstand von ihr.
    pub fn lage(&self, p: &V) -> (f64, f64) {
        let u = p - self.o;
        let s = u.dot(&self.d);
        (s, (u - self.d * s).norm())
    }
    pub fn winkel(&self, p: &V) -> f64 {
        let (x, y) = quer(&self.d);
        let u = p - self.o;
        u.dot(&y).atan2(u.dot(&x))
    }
    pub fn neu(
        p: &[V],
        ids: &[usize],
        mut o: V,
        mut d: V,
        mut r: f64,
        schritte: usize,
    ) -> Option<Self> {
        if ids.len() < 8 {
            return None;
        }
        let mut normal = SMatrix::<f64, 5, 5>::zeros();
        for _ in 0..schritte {
            let (x, y) = quer(&d);
            let l = ids
                .iter()
                .map(|&i| (p[i] - o).dot(&d).abs())
                .fold(1e-6, f64::max);
            normal = SMatrix::zeros();
            let mut rechts = SVector::<f64, 5>::zeros();
            for &i in ids {
                let u = p[i] - o;
                let (s, a, b) = (u.dot(&d) / l, u.dot(&x), u.dot(&y));
                let q = a.hypot(b) + 1e-12;
                let zeile = SVector::<f64, 5>::from([-a / q, -b / q, -s * a / q, -s * b / q, -1.]);
                normal += zeile * zeile.transpose();
                rechts -= zeile * (q - r);
            }
            let g = normal.lu().solve(&rechts)?;
            o += x * g[0] + y * g[1];
            d = (d + (x * g[2] + y * g[3]) / l).try_normalize(1e-9)?;
            r += g[4];
            if !(0.003..=0.2).contains(&r) {
                return None;
            }
        }
        let mut z = Self {
            o,
            d,
            r,
            rms: 0.,
            sr: 0.,
        };
        let sum = ids
            .iter()
            .map(|&i| (z.lage(&p[i]).1 - r).powi(2))
            .sum::<f64>();
        z.rms = (sum / ids.len() as f64).sqrt();
        z.sr = z.rms * normal.try_inverse()?[(4, 4)].max(0.).sqrt();
        (z.rms.is_finite() && z.sr.is_finite()).then_some(z)
    }
}
