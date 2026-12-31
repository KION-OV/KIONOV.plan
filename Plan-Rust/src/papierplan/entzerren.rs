//! ENT-04 · Vom schrägen Foto zum geraden Blatt. Vier Ecken legen die
//! Abbildung fest, danach gleicht eine kleine Drehung die Schräglage der
//! Zeichnung aus. Den Maßstab setzt genau ein Kontrollmaß.
use super::bild::{flecken, Grau, Maske};
use super::{erkennung, R};
use crate::kern::Pt;

/// Seitenverhältnis Breite zu Höhe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Format {
    /// Aus den vier Ecken geschätzt. Richtig nur, wenn gerade fotografiert wurde.
    WieImBild,
    DinQuer,
    DinHoch,
    Eigen(f64),
}
impl Format {
    fn verhaeltnis(self) -> Option<f64> {
        match self {
            Self::WieImBild => None,
            Self::DinQuer => Some(std::f64::consts::SQRT_2),
            Self::DinHoch => Some(std::f64::consts::FRAC_1_SQRT_2),
            Self::Eigen(v) => Some(v),
        }
    }
}

/// Lage eines Blatts in seinem Bild. Blattpunkte zählen in Bildpunkten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Entzerrung {
    /// Oben links, oben rechts, unten rechts, unten links im Bild.
    pub ecken: [Pt; 4],
    pub b: f64,
    pub h: f64,
    /// Schräglage der Zeichnung im Blatt, im Bogenmaß.
    pub drehung: f64,
}

type M3 = [f64; 9];

/// Projektive Abbildung, die `von` auf `nach` legt.
pub(super) fn homographie(von: &[Pt; 4], nach: &[Pt; 4]) -> R<M3> {
    let mut m = [[0f64; 9]; 8];
    for (i, (p, q)) in von.iter().zip(nach).enumerate() {
        m[2 * i] = [p.x, p.y, 1., 0., 0., 0., -q.x * p.x, -q.x * p.y, q.x];
        m[2 * i + 1] = [0., 0., 0., p.x, p.y, 1., -q.y * p.x, -q.y * p.y, q.y];
    }
    for i in 0..8 {
        let groesste = (i..8)
            .max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))
            .unwrap_or(i);
        m.swap(i, groesste);
        if m[i][i].abs() < 1e-12 {
            return Err("Die vier Ecken bilden kein Viereck.".into());
        }
        let zeile = m[i];
        for (j, z) in m.iter_mut().enumerate() {
            if j != i {
                let f = z[i] / zeile[i];
                for (a, b) in z.iter_mut().zip(zeile) {
                    *a -= f * b;
                }
            }
        }
    }
    let mut h = [1f64; 9];
    for i in 0..8 {
        h[i] = m[i][8] / m[i][i];
    }
    Ok(h)
}
fn mal(a: &M3, b: &M3) -> M3 {
    let mut c = [0f64; 9];
    for z in 0..3 {
        for s in 0..3 {
            c[z * 3 + s] = (0..3).map(|k| a[z * 3 + k] * b[k * 3 + s]).sum();
        }
    }
    c
}
fn abbilden(m: &M3, x: f64, y: f64) -> (f64, f64) {
    let d = m[6] * x + m[7] * y + m[8];
    (
        (m[0] * x + m[1] * y + m[2]) / d,
        (m[3] * x + m[4] * y + m[5]) / d,
    )
}

/// Füllt ein Bild aus `g`. `m` führt vom neuen in das alte Bild. Außerhalb
/// liegt weißes Papier.
pub(super) fn abtasten(g: &Grau, m: &M3, b: usize, h: usize) -> Grau {
    let mut aus = Grau::neu(b, h, 255);
    let wert = |x: i64, y: i64| {
        if x < 0 || y < 0 || x >= g.b as i64 || y >= g.h as i64 {
            255.
        } else {
            g.an(x as usize, y as usize) as f64
        }
    };
    for y in 0..h {
        for x in 0..b {
            let (u, v) = abbilden(m, x as f64 + 0.5, y as f64 + 0.5);
            let (u, v) = (u - 0.5, v - 0.5);
            if !(u > -1. && v > -1. && u < g.b as f64 && v < g.h as f64) {
                continue;
            }
            let (x0, y0) = (u.floor(), v.floor());
            let (fx, fy) = (u - x0, v - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let oben = wert(x0, y0) * (1. - fx) + wert(x0 + 1, y0) * fx;
            let unten = wert(x0, y0 + 1) * (1. - fx) + wert(x0 + 1, y0 + 1) * fx;
            aus.px[y * b + x] = (oben * (1. - fy) + unten * fy).round().clamp(0., 255.) as u8;
        }
    }
    aus
}

/// Größte Zahl der Bildpunkte im geraden Blatt.
const PUNKTE: f64 = 24e6;

impl Entzerrung {
    /// Vier gezeichnete Ecken auf eine neue Kontur übertragen. Die
    /// projektive Abbildung erhält gerade Wandzüge und T-Anschlüsse.
    /// Der erste Eckpunkt ist lokaler Ursprung, damit auch weit vom
    /// Projektursprung entfernte Konturen stabil bleiben.
    pub(crate) fn punktabbildung(von: [Pt; 4], nach: [Pt; 4]) -> R<impl Fn(Pt) -> R<Pt>> {
        let start = von[0];
        let ziel = nach[0];
        let m = homographie(&von.map(|p| p - start), &nach.map(|p| p - ziel))?;
        let bild = move |p: Pt| -> R<Pt> {
            let a = p - start;
            let nenner = m[6] * a.x + m[7] * a.y + m[8];
            if !(nenner.is_finite() && nenner > 1e-8) {
                return Err("Punkte und Reihenfolge der vier Ecken prüfen.".into());
            }
            let (x, y) = abbilden(&m, a.x, a.y);
            if !x.is_finite() || !y.is_finite() {
                return Err("Ecken liegen zu dicht zusammen.".into());
            }
            Ok(ziel + Pt::new(x, y))
        };
        for (p, q) in von.into_iter().zip(nach) {
            if bild(p)?.dist(q) > 1e-6 {
                return Err("Die Ecken sind nicht eindeutig zuordenbar.".into());
            }
        }
        Ok(bild)
    }

    pub fn neu(ecken: [Pt; 4], format: Format) -> R<Self> {
        let quer = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        let vorzeichen =
            (0..4).all(|i| quer(ecken[i], ecken[(i + 1) % 4], ecken[(i + 2) % 4]) > 1.);
        if !vorzeichen || ecken.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            return Err("Die vier Ecken im Uhrzeigersinn setzen: oben links, oben rechts, unten rechts, unten links.".into());
        }
        let b = (ecken[0].dist(ecken[1]) + ecken[3].dist(ecken[2])) / 2.;
        let h = (ecken[0].dist(ecken[3]) + ecken[1].dist(ecken[2])) / 2.;
        let (b, h) = match format.verhaeltnis() {
            None => (b, h),
            Some(v) if (0.2..=5.).contains(&v) => {
                let hoch = (b * h / v).sqrt();
                (hoch * v, hoch)
            }
            Some(_) => return Err("Das Seitenverhältnis liegt außerhalb von 1:5 bis 5:1.".into()),
        };
        if b.min(h) < 150. {
            return Err(
                "Das Blatt ist im Bild zu klein. Näher fotografieren oder enger zuschneiden."
                    .into(),
            );
        }
        Ok(Self {
            ecken,
            b: b.round(),
            h: h.round(),
            drehung: 0.,
        })
    }
    /// Vom geraden Blatt in das Bild.
    fn matrix(&self) -> R<M3> {
        let (b, h) = (self.b, self.h);
        let ecken = [
            Pt::new(0., 0.),
            Pt::new(b, 0.),
            Pt::new(b, h),
            Pt::new(0., h),
        ];
        let hm = homographie(&ecken, &self.ecken)?;
        let (s, c) = self.drehung.sin_cos();
        let (x, y) = (b / 2., h / 2.);
        Ok(mal(
            &hm,
            &[
                c,
                -s,
                x - c * x + s * y,
                s,
                c,
                y - s * x - c * y,
                0.,
                0.,
                1.,
            ],
        ))
    }
    /// Gerades Blatt. Ein Bildpunkt des Ergebnisses steht für `schritt`
    /// Bildpunkte des Blatts.
    pub fn raster(&self, g: &Grau, schritt: f64) -> R<Grau> {
        let (b, h) = (self.b / schritt, self.h / schritt);
        if !schritt.is_finite() || schritt <= 0. || b * h > PUNKTE * 1.01 || b < 50. || h < 50. {
            return Err("Der Maßstab passt nicht zum Blatt. Kontrollmaß prüfen.".into());
        }
        // Beim Verkleinern zuerst mitteln, sonst fallen dünne Linien aus.
        let n = (schritt * 0.75).round().max(1.) as usize;
        let klein;
        let quelle = if n > 1 {
            klein = g.verkleinern(n);
            &klein
        } else {
            g
        };
        let k = 1. / n as f64;
        let m = mal(
            &mal(&[k, 0., 0., 0., k, 0., 0., 0., 1.], &self.matrix()?),
            &[schritt, 0., 0., 0., schritt, 0., 0., 0., 1.],
        );
        Ok(abtasten(quelle, &m, b.round() as usize, h.round() as usize))
    }
    /// Kleinster Schritt, bei dem das Blatt noch in den Speicher passt.
    pub fn feinster(&self) -> f64 {
        (self.b * self.h / PUNKTE).sqrt()
    }
    /// Schräglage der Zeichnung bestimmen und ausgleichen.
    pub fn ausrichten(mut self, g: &Grau) -> R<Self> {
        let schritt = (self.b.max(self.h) / 1800.).max(1.);
        self.drehung = 0.;
        let blatt = self.raster(g, schritt)?;
        self.drehung = erkennung::schraeglage(&erkennung::tinte(&blatt, erkennung::SCHWELLE));
        Ok(self)
    }
}

/// Ecken des ganzen Bildes, wenn kein Blattrand zu sehen ist.
pub(super) fn bildecken(g: &Grau) -> [Pt; 4] {
    let (b, h) = (g.b as f64, g.h as f64);
    [
        Pt::new(0., 0.),
        Pt::new(b, 0.),
        Pt::new(b, h),
        Pt::new(0., h),
    ]
}

/// Vorschlag für die Blattecken: die größte helle Fläche auf dunklerem Grund.
/// `None` heißt, dass kein Blattrand zu erkennen ist.
pub(super) fn blattecken(g: &Grau) -> Option<[Pt; 4]> {
    let n = (g.b.max(g.h) / 1200).max(1);
    let k = g.verkleinern(n);
    // Schwelle nach Otsu: größte Trennung zwischen hell und dunkel.
    let mut zahl = [0f64; 256];
    k.px.iter().for_each(|v| zahl[*v as usize] += 1.);
    let alle: f64 = zahl.iter().sum();
    let summe: f64 = zahl.iter().enumerate().map(|(i, n)| i as f64 * n).sum();
    let (mut dunkel, mut teil, mut beste) = (0., 0., (0., 128usize));
    for (i, z) in zahl.iter().enumerate() {
        dunkel += z;
        teil += i as f64 * z;
        if dunkel == 0. || dunkel == alle {
            continue;
        }
        let abstand = teil / dunkel - (summe - teil) / (alle - dunkel);
        let guete = dunkel * (alle - dunkel) * abstand * abstand;
        if guete > beste.0 {
            beste = (guete, i);
        }
    }
    let mut hell = Maske::neu(k.b, k.h);
    hell.v
        .iter_mut()
        .zip(&k.px)
        .for_each(|(m, v)| *m = *v as usize > beste.1);
    let f = flecken(&hell).into_iter().max_by_key(|f| f.flaeche)?;
    let bild = (k.b * k.h) as f64;
    let kasten = ((f.x.1 - f.x.0) * (f.y.1 - f.y.0)) as f64;
    // Füllt die helle Fläche das Bild, ist es ein Scan ohne Rand.
    if (f.flaeche as f64) < bild * 0.15 || kasten > bild * 0.97 {
        return None;
    }
    // Linke obere Ecke jedes Laufs und rechte untere reichen für die Extreme.
    let mut e = [(f64::INFINITY, Pt::default()); 4];
    for &(y, a, b) in &f.zeilen {
        for (x, y) in [(a, y), (b, y), (a, y + 1), (b, y + 1)] {
            let (x, y) = (x as f64, y as f64);
            for (ziel, wert) in e.iter_mut().zip([x + y, y - x, -x - y, x - y]) {
                if wert < ziel.0 {
                    *ziel = (wert, Pt::new(x * n as f64, y * n as f64));
                }
            }
        }
    }
    Some(e.map(|v| v.1))
}
