//! LAND-02 · Höhe, Gefälle und Profile aus dem Dreiecksnetz ablesen. Es wird
//! nichts geglättet, die Werte gelten für die ebenen Dreiecke des Netzes.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gefaelle {
    pub prozent: f64,
    /// Richtung bergab in Grad, 0 ist Norden (−Y), 90 Osten (+X).
    pub richtung: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stelle {
    pub hoehe: f64,
    /// An einer Kante oder einem Punkt stoßen mehrere Flächen zusammen.
    pub gefaelle: Vec<Gefaelle>,
}
fn seite(a: Pt, b: Pt, p: Pt) -> f64 {
    let (u, v) = (b - a, p - a);
    u.x * v.y - u.y * v.x
}
/// Abstand vom Rand des Dreiecks, innen positiv.
fn tiefe(v: [V; 3], p: Pt) -> f64 {
    let q = v.map(|a| Pt::new(a[0], a[1]));
    let sinn = seite(q[0], q[1], q[2]).signum();
    (0..3)
        .map(|i| {
            let (a, b) = (q[i], q[(i + 1) % 3]);
            sinn * seite(a, b, p) / a.dist(b)
        })
        .fold(f64::INFINITY, f64::min)
}
fn ebene(v: [V; 3], p: Pt) -> f64 {
    let n = normal(v[0], v[1], v[2]);
    v[0][2] - (n[0] * (p.x - v[0][0]) + n[1] * (p.y - v[0][1])) / n[2]
}
fn gefaelle(v: [V; 3]) -> Gefaelle {
    let n = normal(v[0], v[1], v[2]);
    // Bergab zeigt der Grundriss der nach oben gerichteten Normalen.
    let (x, y) = (n[0] / n[2], n[1] / n[2]);
    let prozent = 100. * x.hypot(y);
    Gefaelle {
        prozent,
        richtung: (prozent > 1e-6).then(|| x.atan2(-y).to_degrees().rem_euclid(360.)),
    }
}
impl Gefaelle {
    pub(super) fn text(&self) -> String {
        let Some(r) = self.richtung else {
            return "waagrecht".into();
        };
        let namen = ["N", "NO", "O", "SO", "S", "SW", "W", "NW"];
        format!(
            "{} % · {}° · bergab nach {}",
            netz::meter(self.prozent),
            netz::meter((self.prozent / 100.).atan().to_degrees()),
            namen[((r + 22.5) / 45.) as usize % 8]
        )
    }
}
pub(super) fn stelle(t: &Terrain, tin: &[[usize; 3]], p: Pt) -> Option<Stelle> {
    let mut out: Option<Stelle> = None;
    for &tri in tin {
        let v = t.xyz(tri);
        if tiefe(v, p) < -1e-7 {
            continue;
        }
        let g = gefaelle(v);
        let s = out.get_or_insert(Stelle {
            hoehe: ebene(v, p),
            gefaelle: vec![],
        });
        let gleich = |q: &Gefaelle| {
            (q.prozent - g.prozent).abs() < 0.005
                && match (q.richtung, g.richtung) {
                    (Some(a), Some(b)) => {
                        let d = (a - b).abs();
                        d.min(360. - d) < 0.05
                    }
                    (a, b) => a == b,
                }
        };
        if !s.gefaelle.iter().any(gleich) {
            s.gefaelle.push(g);
        }
    }
    out
}

/// Schnitt entlang eines Linienzugs. Jeder Zug läuft ohne Unterbrechung,
/// dazwischen liegt eine Aussparung oder die Grundstücksgrenze.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Profil {
    pub laenge: f64,
    /// Station und Höhe in Metern.
    pub zuege: Vec<Vec<[f64; 2]>>,
}
pub(super) fn profil(t: &Terrain, tin: &[[usize; 3]], linie: &[Pt]) -> R<Profil> {
    if !(2..=32).contains(&linie.len())
        || linie.iter().any(|p| !p.x.is_finite() || !p.y.is_finite())
        || linie.windows(2).any(|w| w[0].dist(w[1]) < 0.001)
    {
        return Err("Für ein Profil 2 bis 32 verschiedene Punkte angeben.".into());
    }
    let mut out = Profil::default();
    for w in linie.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = b - a;
        let len = a.dist(b);
        let mut u = vec![0., 1.];
        for tri in tin {
            for i in 0..3 {
                let p = t.points[tri[i]].p;
                let q = t.points[tri[(i + 1) % 3]].p;
                let (sp, sq) = (seite(a, b, p) / len, seite(a, b, q) / len);
                // Station auf der Achse, auch wenn die Kante nur berührt wird.
                let mut an = |r: Pt| {
                    let r = r - a;
                    u.push((r.x * d.x + r.y * d.y) / (len * len));
                };
                if sp.abs() < 1e-9 {
                    an(p)
                }
                if sp * sq < 0. {
                    an(p + (q - p) * (sp / (sp - sq)))
                }
            }
        }
        u.retain(|x| (0. ..=1.).contains(x));
        u.sort_by(f64::total_cmp);
        u.dedup_by(|x, y| (*x - *y).abs() * len < 1e-7);
        for k in u.windows(2) {
            let mitte = a + d * ((k[0] + k[1]) * 0.5);
            let Some(v) = tin
                .iter()
                .map(|&tri| t.xyz(tri))
                .find(|&v| tiefe(v, mitte) >= -1e-9)
            else {
                continue;
            };
            let [x, y] = [k[0], k[1]].map(|s| [out.laenge + s * len, ebene(v, a + d * s)]);
            match out.zuege.last_mut() {
                Some(z) if (z.last().unwrap()[0] - x[0]).abs() < 1e-6 => z.push(y),
                _ => out.zuege.push(vec![x, y]),
            }
        }
        out.laenge += len;
    }
    Ok(out)
}
impl Profil {
    pub(super) fn hoehe(&self, s: f64) -> Option<f64> {
        self.zuege.iter().flat_map(|z| z.windows(2)).find_map(|w| {
            let ([a, za], [b, zb]) = (w[0], w[1]);
            (a - 1e-9..=b + 1e-9)
                .contains(&s)
                .then(|| za + (zb - za) * ((s - a) / (b - a)).clamp(0., 1.))
        })
    }
    /// Abschnitte ohne Gelände als Anfang und Ende.
    pub(super) fn luecken(&self) -> Vec<[f64; 2]> {
        let mut out = Vec::new();
        let mut ende = 0.;
        for z in &self.zuege {
            if z[0][0] - ende > 1e-6 {
                out.push([ende, z[0][0]]);
            }
            ende = z.last().unwrap()[0];
        }
        if self.laenge - ende > 1e-6 {
            out.push([ende, self.laenge]);
        }
        out
    }
    pub(super) fn grenzen(&self) -> Option<[f64; 2]> {
        let mut z = self.zuege.iter().flatten().map(|p| p[1]);
        let erste = z.next()?;
        Some(z.fold([erste; 2], |[lo, hi], z| [lo.min(z), hi.max(z)]))
    }
    /// Größte Neigung entlang des Profils in Prozent.
    pub(super) fn steilste(&self) -> f64 {
        self.zuege
            .iter()
            .flat_map(|z| z.windows(2))
            .filter(|w| w[1][0] - w[0][0] > 1e-4)
            .map(|w| 100. * ((w[1][1] - w[0][1]) / (w[1][0] - w[0][0])).abs())
            .fold(0., f64::max)
    }
}
