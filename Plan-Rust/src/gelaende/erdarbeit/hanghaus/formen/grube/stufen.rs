//! LAND-07 · Senkrechte Flächen an Verbau und Bauwerk. Sie entstehen dort, wo
//! die Oberfläche links und rechts einer Geraden verschieden hoch liegt.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Linie {
    a: Pt,
    dir: Pt,
    pub(super) verbau: bool,
}
struct Rand {
    von: [f64; 2],
    bis: [f64; 2],
    links: bool,
}
impl Rand {
    fn hoehe(&self, s: f64) -> f64 {
        let u = (s - self.von[0]) / (self.bis[0] - self.von[0]);
        self.von[1] + u * (self.bis[1] - self.von[1])
    }
}
/// Dieselbe Gerade zählt nur einmal.
pub(super) fn merken(linien: &mut Vec<Linie>, l: Linie) {
    let gleich =
        |m: &Linie| cross(m.dir, l.dir).abs() < 1e-9 && cross(m.dir, l.a - m.a).abs() < 1e-6;
    if let Some(i) = linien.iter().position(gleich) {
        linien[i].verbau |= l.verbau;
    } else {
        linien.push(l);
    }
}
impl Linie {
    pub(super) fn neu(a: Pt, dir: Pt, art: Art) -> Self {
        Self {
            a,
            dir,
            verbau: art == Art::Verbau,
        }
    }
    /// Fläche und Dreiecke aller Höhensprünge entlang der Geraden.
    pub(super) fn stufen(&self, tiles: &[Tile]) -> (f64, Vec<Facet>) {
        let mut rand = Vec::new();
        for t in tiles {
            let lage = t.v.map(|p| {
                let r = xy(p) - self.a;
                (r.x * self.dir.x + r.y * self.dir.y, cross(self.dir, r))
            });
            for i in 0..3 {
                let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                if lage[i].1.abs() > 1e-6 || lage[j].1.abs() > 1e-6 || lage[k].1.abs() <= 1e-6 {
                    continue;
                }
                let mut e = [[lage[i].0, t.v[i][2]], [lage[j].0, t.v[j][2]]];
                if e[0][0] > e[1][0] {
                    e.swap(0, 1);
                }
                if e[1][0] - e[0][0] > 1e-7 {
                    rand.push(Rand {
                        von: e[0],
                        bis: e[1],
                        links: lage[k].1 > 0.,
                    });
                }
            }
        }
        let mut orte = rand
            .iter()
            .flat_map(|r| [r.von[0], r.bis[0]])
            .collect::<Vec<_>>();
        orte.sort_by(f64::total_cmp);
        orte.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
        let rgb = if self.verbau {
            [96, 110, 122]
        } else {
            [176, 172, 162]
        };
        let mut flaeche = 0.;
        let mut mesh = Vec::new();
        for w in orte.windows(2) {
            let mitte = (w[0] + w[1]) / 2.;
            let seite = |links: bool| {
                rand.iter()
                    .find(|r| r.links == links && r.von[0] <= mitte && mitte <= r.bis[0])
                    .map(|r| [r.hoehe(w[0]), r.hoehe(w[1])])
            };
            let (Some(l), Some(r)) = (seite(true), seite(false)) else {
                continue;
            };
            let d = [l[0] - r[0], l[1] - r[1]];
            let summe = d[0].abs() + d[1].abs();
            if summe < 1e-6 {
                continue;
            }
            // Wechselt das Vorzeichen, bleiben zwei Dreiecke.
            let hoehe = if d[0] * d[1] >= 0. {
                summe
            } else {
                (d[0] * d[0] + d[1] * d[1]) / summe
            };
            flaeche += (w[1] - w[0]) * hoehe / 2.;
            let ecke = |s: f64, z: f64| v(self.a + self.dir * s, z);
            let q = [
                ecke(w[0], l[0]),
                ecke(w[1], l[1]),
                ecke(w[1], r[1]),
                ecke(w[0], r[0]),
            ];
            for v in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                mesh.push(Facet { v, rgb });
            }
        }
        (flaeche, mesh)
    }
}
