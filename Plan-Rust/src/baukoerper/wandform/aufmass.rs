//! Parametrisches Aufmaß. Gauß-Integration über Station und Wandtiefe.
//! Keine Rückrechnung aus einer Projektionsfläche oder einem GPU-Dreiecksnetz.
use super::*;
pub(crate) fn integral(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    if lo >= hi {
        return 0.;
    }
    let mid = (lo + hi) * 0.5;
    let half = (hi - lo) * 0.5;
    let mut total = 0.;
    for (x, w) in [
        (0.1252334085114689, 0.2491470458134028),
        (0.3678314989981802, 0.2334925365383548),
        (0.5873179542866175, 0.2031674267230659),
        (0.7699026741943047, 0.1600783285433462),
        (0.9041172563704749, 0.1069393259953184),
        (0.9815606342467192, 0.04717533638651183),
    ] {
        total += w * (f(mid - half * x) + f(mid + half * x));
    }
    total * half
}
pub(super) fn sections(a: f64, b: f64, k: f64, f: impl Fn(f64) -> f64) -> f64 {
    if b <= a {
        return 0.;
    }
    let n = (((b - a) * k.abs() / 0.39).ceil() as usize).max(1);
    (0..n)
        .map(|i| {
            integral(
                mix(a, b, i as f64 / n as f64),
                mix(a, b, (i + 1) as f64 / n as f64),
                &f,
            )
        })
        .sum()
}
#[derive(Clone, Copy, Debug, Serialize, Default)]
pub(crate) struct Measure {
    pub gross: [f64; 2],
    pub net: [f64; 2],
    pub gross_volume: f64,
    pub volume: f64,
    pub jambs: f64,
    pub sills: f64,
    pub soffits: f64,
    pub finishes: [f64; 2],
}
impl Measure {
    /// Alle Laibungsflächen: seitliche Leibungen, Brüstung und Sturzunterseite.
    pub fn laibung(&self) -> f64 {
        self.jambs + self.sills + self.soffits
    }
    /// Öffnungsabzug je Wandseite.
    pub fn abzug(&self) -> [f64; 2] {
        [self.gross[0] - self.net[0], self.gross[1] - self.net[1]]
    }
    /// Seite 0 liegt rechts, Seite 1 links der Planrichtung A → B.
    pub fn bericht(&self) -> String {
        let n = |x: f64| format!("{x:.3}").replace('.', ",");
        format!(
            "Seite rechts von A → B netto {} m² (brutto {}, Öffnungen {}). Seite links netto {} m² (brutto {}, Öffnungen {}). Laibungen {} m², davon Leibungen {}, Brüstungen {}, Stürze {}. Volumen {} m³.",
            n(self.net[0]),
            n(self.gross[0]),
            n(self.abzug()[0]),
            n(self.net[1]),
            n(self.gross[1]),
            n(self.abzug()[1]),
            n(self.laibung()),
            n(self.jambs),
            n(self.sills),
            n(self.soffits),
            n(self.volume),
        )
    }
}
impl Wall {
    pub(super) fn jac(&self, s: f64, q: f64, z: f64) -> f64 {
        1. + self.axis.curvature * self.offset(s, q, z)
    }
    /// Querschnitt der Wand zwischen zwei Laibungsebenen. Die Fläche
    /// liegt in einem horizontalen Schnitt, die Längen entlang der Wand.
    pub fn path_length(&self, a: f64, b: f64, q: f64, z: f64) -> f64 {
        let d = (q - 0.5) * self.taper();
        sections(a, b, self.axis.curvature, |s| self.jac(s, q, z).hypot(d))
    }
    pub fn opening_span(&self, h: Opening, q: f64, z: f64) -> f64 {
        let [a, b] = h.interval(q);
        self.path_length(a, b, q, z)
    }
    fn side(&self, a: f64, b: f64, q: f64, lo: f64, top: Option<f64>) -> f64 {
        let slope = 1f64.hypot(self.profile.lean);
        let taper = (q - 0.5) * self.taper();
        sections(a, b, self.axis.curvature, |s| {
            integral(lo, top.unwrap_or_else(|| self.top(s, q)), |z| {
                (slope * self.jac(s, q, z)).hypot(taper)
            })
        })
    }
    fn horizontal(&self, opening: Opening, z: f64) -> f64 {
        integral(0., 1., |q| {
            let [a, b] = opening.interval(q);
            integral(a, b, |s| self.thickness(s) * self.jac(s, q, z))
        })
    }
    pub fn opening_volume(&self, h: Opening) -> f64 {
        // J ist affin in z. Die Mittelpunktauswertung ist hier exakt.
        self.horizontal(h, (h.sill + h.top) * 0.5) * (h.top - h.sill)
    }
    fn jamb(&self, h: Opening, edge: [f64; 2]) -> f64 {
        let k = edge[1] - edge[0];
        let slope = 1f64.hypot(self.profile.lean);
        integral(0., 1., |q| {
            let s = mix(edge[0], edge[1], q);
            let d = self.thickness(s) + (q - 0.5) * k * self.taper();
            integral(h.sill, h.top, |z| (slope * self.jac(s, q, z) * k).hypot(d))
        })
    }
    pub fn quantify(&self) -> Measure {
        let l = self.length();
        let k = self.axis.curvature;
        let mut m = Measure::default();
        for j in 0..2 {
            m.gross[j] = self.side(0., l, j as f64, 0., None);
        }
        m.net = m.gross;
        m.gross_volume = integral(0., 1., |q| {
            sections(0., l, k, |s| {
                let h = self.top(s, q);
                self.thickness(s) * h * self.jac(s, q, 0.5 * h)
            })
        });
        m.volume = m.gross_volume;
        let split = self.profile.change.map_or(l, |c| c.at);
        m.finishes[0] = if split == l {
            m.gross[0]
        } else {
            self.side(0., split, 0., 0., None)
        };
        for &h in &self.holes {
            for j in 0..2 {
                m.net[j] -= self.side(h.left[j], h.right[j], j as f64, h.sill, Some(h.top))
            }
            m.volume -= self.opening_volume(h);
            m.finishes[0] -= self.side(h.left[0], h.right[0].min(split), 0., h.sill, Some(h.top));
            m.jambs += self.jamb(h, h.left) + self.jamb(h, h.right);
            if h.sill > EPS {
                m.sills += self.horizontal(h, h.sill)
            }
            m.soffits += self.horizontal(h, h.top);
        }
        m.finishes[1] = if split == l {
            0.
        } else {
            m.net[0] - m.finishes[0]
        };
        m
    }
}
