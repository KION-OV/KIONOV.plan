//! Künstlicher Technikraum zum Prüfen der Bauteilsuche. Alle Maße sind frei
//! gewählt. Der Raum ist gedreht und verschoben, einzelne Stellen fehlen
//! absichtlich, und einige Körper sollen gerade kein Bauteil werden.
use crate::wolke::{Point, Xyz};

/// Drehung des Raums in Grad.
pub const DREHUNG: f64 = 17.;
pub const BREITE: f64 = 6.;
pub const TIEFE: f64 = 4.52;
pub const HOEHE: f64 = 2.6;
/// Rechteckstütze: Mitte im Raum, Breite, Tiefe und eigene Drehung in Grad.
pub const STUETZE: [f64; 5] = [2., 2.1, 0.30, 0.24, 12.];
/// Rundstütze: Mitte im Raum und Durchmesser.
pub const RUND: [f64; 3] = [4.3, 2.1, 0.28];
/// Unterzug quer durch den Raum: Seitenflächen in Y und Höhe unter der Decke.
pub const UNTERZUG: [f64; 3] = [3.38, 3.62, 0.35];
/// Waagrechtes Rohr: Abstand zur Wand, Höhe, Durchmesser, Anfang und Ende.
pub const ROHR: [f64; 5] = [0.06, 0.25, 0.028, 0.5, 4.88];
/// Verdeckter Teil des Rohrs. Dort gibt es keinen einzigen Messpunkt.
pub const VERDECKT: [f64; 2] = [2.1, 3.2];
/// Fallrohr: Mitte im Raum und Durchmesser.
pub const FALLROHR: [f64; 3] = [5.85, 4.37, 0.11];
const RASTER: f64 = 0.04;
/// Kanal unter der Decke: von und bis in X, von und bis in Y.
const KANAL: [f64; 4] = [1., 5., 1.2, 1.5];

#[derive(Clone, Copy, Debug)]
pub struct Szene {
    /// Größte Abweichung eines Punkts je Achse in Metern.
    pub rauschen: f64,
    /// Zufällig im Raum verteilte Störpunkte.
    pub ausreisser: usize,
    pub ursprung: Xyz,
    /// Ohne Deckenpunkte ist keine Raumhöhe bekannt.
    pub decke: bool,
    /// Unterbricht den Unterzug auf seinem ganzen Querschnitt, von und bis in X.
    pub balkenluecke: Option<[f64; 2]>,
    /// Rechteckiger Kanal mit 20 cm Abstand unter der Decke.
    pub kanal: bool,
}
impl Default for Szene {
    fn default() -> Self {
        Self {
            rauschen: 0.003,
            ausreisser: 1500,
            ursprung: [12.4, 7.1, 0.13],
            decke: true,
            balkenluecke: None,
            kanal: false,
        }
    }
}
struct Wolke {
    szene: Szene,
    zufall: u64,
    punkte: Vec<Point>,
}
impl Wolke {
    fn zahl(&mut self) -> f64 {
        self.zufall ^= self.zufall << 13;
        self.zufall ^= self.zufall >> 7;
        self.zufall ^= self.zufall << 17;
        (self.zufall >> 11) as f64 / (1u64 << 53) as f64
    }
    fn punkt(&mut self, p: Xyz) {
        let q = self.szene.ort(p);
        let xyz = q.map(|x| x + (self.zahl() + self.zahl() - 1.) * self.szene.rauschen);
        self.punkte.push(Point {
            xyz,
            rgb: None,
            row: self.punkte.len() as u64 + 1,
            scan: 0,
        });
    }
}
/// Mitten gleich großer Felder von 0 bis `laenge`.
fn felder(laenge: f64, schritt: f64) -> impl Iterator<Item = f64> + Clone {
    let n = (laenge / schritt).round() as usize;
    (0..n).map(move |i| (i as f64 + 0.5) * schritt)
}
impl Szene {
    /// Raumkoordinate zur Messkoordinate ohne Rauschen.
    pub fn ort(&self, [x, y, z]: Xyz) -> Xyz {
        let (s, c) = DREHUNG.to_radians().sin_cos();
        [
            self.ursprung[0] + x * c - y * s,
            self.ursprung[1] + x * s + y * c,
            self.ursprung[2] + z,
        ]
    }
    /// Messkoordinate zurück in den Raum.
    pub fn raum(&self, p: Xyz) -> Xyz {
        let (s, c) = DREHUNG.to_radians().sin_cos();
        let [x, y, z] = [0, 1, 2].map(|k| p[k] - self.ursprung[k]);
        [x * c + y * s, y * c - x * s, z]
    }
    pub fn punkte(&self) -> Vec<Point> {
        let mut w = Wolke {
            szene: *self,
            zufall: 0x9e37_79b9_7f4a_7c14,
            punkte: Vec::new(),
        };
        self.huelle(&mut w);
        self.stuetzen(&mut w);
        self.unterzug(&mut w);
        self.rohre(&mut w);
        for _ in 0..self.ausreisser {
            let p = [w.zahl() * BREITE, w.zahl() * TIEFE, w.zahl() * HOEHE];
            w.punkt(p);
        }
        w.punkte
    }
    /// Boden, Decke, Wände, eine Wandnische und ein Schrank vor der Wand.
    fn huelle(&self, w: &mut Wolke) {
        let [sx, sy, b, t, a] = STUETZE;
        let (s, c) = a.to_radians().sin_cos();
        let in_stuetze = |x: f64, y: f64| {
            let [dx, dy] = [x - sx, y - sy];
            ((dx * c + dy * s).abs() < b / 2. && (dy * c - dx * s).abs() < t / 2.)
                || (x - RUND[0]).hypot(y - RUND[1]) < RUND[2] / 2.
        };
        let nische = |x: f64| x > 0.8 && x < 1.6;
        let schrank = |x: f64| x > 4.9 && x < 5.5;
        for x in felder(BREITE, RASTER) {
            for y in felder(TIEFE, RASTER) {
                if in_stuetze(x, y) {
                    continue;
                }
                if !(schrank(x) && y < 0.5) {
                    w.punkt([x, y, 0.]);
                }
                if self.decke && !(y > UNTERZUG[0] && y < UNTERZUG[1]) {
                    w.punkt([x, y, HOEHE]);
                }
            }
        }
        for x in felder(0.8, RASTER) {
            for y in felder(0.32, RASTER) {
                w.punkt([0.8 + x, -y, 0.]);
            }
        }
        for z in felder(HOEHE, RASTER) {
            for x in felder(BREITE, RASTER) {
                if !nische(x) && !(schrank(x) && z < 2.) {
                    w.punkt([x, 0., z]);
                }
                w.punkt([x, TIEFE, z]);
            }
            for y in felder(TIEFE, RASTER) {
                w.punkt([0., y, z]);
                w.punkt([BREITE, y, z]);
            }
            for x in felder(0.8, RASTER) {
                w.punkt([0.8 + x, -0.32, z]);
            }
            for y in felder(0.32, RASTER) {
                w.punkt([0.8, -y, z]);
                w.punkt([1.6, -y, z]);
            }
            if z < 2. {
                for x in felder(0.6, RASTER) {
                    w.punkt([4.9 + x, 0.5, z]);
                }
                for y in felder(0.48, RASTER) {
                    w.punkt([4.9, y, z]);
                }
            }
        }
    }
    /// Die Rückseite der Rechteckstütze bleibt verdeckt, vorn fehlt ein Stück.
    /// Die Rundstütze ist von 1,0 bis 1,5 m vollständig verdeckt.
    fn stuetzen(&self, w: &mut Wolke) {
        let [sx, sy, b, t, a] = STUETZE;
        let (s, c) = a.to_radians().sin_cos();
        let ecke = |u: f64, v: f64, z: f64| [sx + u * c - v * s, sy + u * s + v * c, z];
        for z in felder(HOEHE, 0.02) {
            for u in felder(b, 0.02) {
                if !(0.5..=1.2).contains(&z) {
                    w.punkt(ecke(u - b / 2., -t / 2., z));
                }
            }
            for v in felder(t, 0.02) {
                w.punkt(ecke(-b / 2., v - t / 2., z));
                w.punkt(ecke(b / 2., v - t / 2., z));
            }
            if !(1.0..=1.5).contains(&z) {
                for i in 0..27 {
                    let (s, c) = (150. + f64::from(i) * 8.2).to_radians().sin_cos();
                    let r = RUND[2] / 2.;
                    w.punkt([RUND[0] + r * c, RUND[1] + r * s, z]);
                }
            }
        }
    }
    fn unterzug(&self, w: &mut Wolke) {
        let [y0, y1, h] = UNTERZUG;
        for x in felder(BREITE, 0.02) {
            if self.balkenluecke.is_some_and(|[a, b]| x > a && x < b) {
                continue;
            }
            if !(2.5..=3.3).contains(&x) {
                for y in felder(y1 - y0, 0.02) {
                    w.punkt([x, y0 + y, HOEHE - h]);
                }
            }
            for z in felder(h, 0.02) {
                w.punkt([x, y0, HOEHE - z]);
                if x < 4.6 {
                    w.punkt([x, y1, HOEHE - z]);
                }
            }
        }
        if self.kanal {
            let [x0, x1, y0, y1] = KANAL;
            for x in felder(x1 - x0, 0.02) {
                for y in felder(y1 - y0, 0.02) {
                    w.punkt([x0 + x, y0 + y, HOEHE - 0.45]);
                }
                for z in felder(0.25, 0.02) {
                    w.punkt([x0 + x, y0, HOEHE - 0.2 - z]);
                    w.punkt([x0 + x, y1, HOEHE - 0.2 - z]);
                }
            }
        }
    }
    /// Zwei Rohre übereinander an der Wand, das untere teilweise verdeckt,
    /// und ein Fallrohr in der Raumecke.
    fn rohre(&self, w: &mut Wolke) {
        let [y, z, d, von, bis] = ROHR;
        for (oben, hoehe) in [(false, z), (true, z + 0.06)] {
            for (i, x) in felder(bis - von, 0.01).enumerate() {
                let x = von + x;
                if !oben && x > VERDECKT[0] && x < VERDECKT[1] {
                    continue;
                }
                for j in 0..8 {
                    let grad = -40. + f64::from(j) * 25. + (i % 2) as f64 * 12.;
                    let (s, c) = grad.to_radians().sin_cos();
                    w.punkt([x, y + d / 2. * c, hoehe + d / 2. * s]);
                }
            }
        }
        let [x, y, d] = FALLROHR;
        for z in felder(HOEHE, 0.013) {
            for j in 0..16 {
                let (s, c) = (150. + f64::from(j) * 14.).to_radians().sin_cos();
                w.punkt([x + d / 2. * c, y + d / 2. * s, z]);
            }
        }
    }
}
