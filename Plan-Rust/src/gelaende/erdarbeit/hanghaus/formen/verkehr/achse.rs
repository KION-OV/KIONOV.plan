//! LAND-08 · Achse einer Strecke: Geraden und Kreisbögen im Grundriss, Höhe,
//! Breite und Quergefälle entlang der Station.
use super::*;

/// Größter Winkel zwischen zwei Querschnitten einer Kurve.
const TEILUNG: f64 = std::f64::consts::PI / 12.;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Zug {
    Linie { a: Pt, d: Pt },
    /// `sinn` ist +1 für eine Rechtskurve.
    Bogen { m: Pt, r: f64, w: f64, sinn: f64 },
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Teil {
    s: f64,
    laenge: f64,
    zug: Zug,
}
impl Teil {
    fn ort(&self, s: f64) -> (Pt, Pt) {
        let u = (s - self.s).clamp(0., self.laenge);
        match self.zug {
            Zug::Linie { a, d } => (a + d * u, d),
            Zug::Bogen { m, r, w, sinn } => {
                let w = w + sinn * u / r;
                (
                    m + Pt::new(w.cos(), w.sin()) * r,
                    Pt::new(-w.sin(), w.cos()) * sinn,
                )
            }
        }
    }
}
/// LAND-12 · Stück der Achse mit Anfang und Ende für die Ausgabe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum Zugteil {
    Gerade { a: Pt, b: Pt },
    Bogen { a: Pt, m: Pt, b: Pt, rechts: bool },
}
/// Was zwischen zwei Stationen liegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum Stueck {
    Belag,
    Lauf,
    Podest,
    Treppe(u32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Abschnitt {
    pub von: f64,
    pub bis: f64,
    pub stueck: Stueck,
    /// Höhen am Anfang und am Ende.
    pub z: [f64; 2],
}
impl Abschnitt {
    pub fn laenge(&self) -> f64 {
        self.bis - self.von
    }
    /// Prozent, negativ bergab.
    pub fn prozent(&self) -> f64 {
        100. * (self.z[1] - self.z[0]) / self.laenge().max(1e-9)
    }
}
/// Querschnitt an einer Station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Station {
    pub s: f64,
    pub p: Pt,
    pub z: f64,
    pub breite: f64,
    pub links: V,
    pub rechts: V,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Achse {
    teile: Vec<Teil>,
    /// Station der Knoten, in einer Kurve deren Mitte.
    pub knoten: Vec<f64>,
    pub laenge: f64,
    pub abschnitte: Vec<Abschnitt>,
    breite: Vec<[f64; 2]>,
    quer: Vec<[f64; 2]>,
    /// Querschnitte an allen Knicken, daraus entsteht die Fläche.
    pub stationen: Vec<Station>,
    /// Knicke ohne Radius mit ihrem Winkel in Grad.
    pub knicke: Vec<[f64; 2]>,
    /// Kurven mit Station der Mitte und Radius.
    pub kurven: Vec<[f64; 2]>,
}

fn linear(v: &[[f64; 2]], s: f64) -> f64 {
    let k = v.partition_point(|q| q[0] < s).clamp(1, v.len() - 1);
    let ([a, x], [b, y]) = (v[k - 1], v[k]);
    if b - a < 1e-12 {
        return y;
    }
    x + (y - x) * ((s - a) / (b - a)).clamp(0., 1.)
}
fn richtung(a: Pt, b: Pt) -> Pt {
    (b - a) * a.dist(b).recip()
}

impl Achse {
    /// `boden` liefert die Geländehöhe an einem Ort.
    pub fn neu(s: &Strecke, boden: impl Fn(Pt) -> Option<f64>) -> R<Self> {
        let fehler = |t: String| format!("{} · {t}", s.name);
        let k = &s.knoten;
        let n = k.len();
        if k.windows(2).any(|w| w[0].ort().dist(w[1].ort()) < 0.05) {
            return Err(fehler("Zwei Knoten liegen fast aufeinander.".into()));
        }
        let d = k
            .windows(2)
            .map(|w| richtung(w[0].ort(), w[1].ort()))
            .collect::<Vec<_>>();
        // Winkel und Tangentenlänge je Knoten.
        let mut winkel = vec![0.; n];
        let mut tangente = vec![0.; n];
        for i in 1..n - 1 {
            let (a, b) = (d[i - 1], d[i]);
            winkel[i] = (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y);
            if winkel[i].abs() > 2.7 {
                return Err(fehler(format!(
                    "Am Knoten {} kehrt die Achse um. Eine Kehre mit weiteren Knoten zeichnen.",
                    i + 1
                )));
            }
            if winkel[i].abs() > 1e-6 && k[i].radius > 0. {
                if k[i].radius <= k[i].breite / 2. + 0.05 {
                    return Err(fehler(format!(
                        "Der Radius am Knoten {} ist kleiner als die halbe Breite.",
                        i + 1
                    )));
                }
                tangente[i] = k[i].radius * (winkel[i].abs() / 2.).tan();
            } else if winkel[i].abs() > 2.1 {
                return Err(fehler(format!(
                    "Der Knick am Knoten {} ist zu spitz. Einen Radius angeben.",
                    i + 1
                )));
            }
        }
        let mut out = Self::default();
        let mut stellen = vec![0.];
        // Querrichtungen an Knicken, mit der Verlängerung auf Gehrung.
        let mut gehrung: Vec<(f64, Pt)> = vec![];
        out.knoten.push(0.);
        let mut l = 0.;
        for i in 0..n - 1 {
            let (a, b) = (k[i].ort(), k[i + 1].ort());
            let gerade = a.dist(b) - tangente[i] - tangente[i + 1];
            if gerade < -1e-9 {
                return Err(fehler(format!(
                    "Die Kurven zwischen Knoten {} und {} brauchen mehr Platz. Radius verkleinern oder Knoten weiter setzen.",
                    i + 1,
                    i + 2
                )));
            }
            if k[i].weiter != Bauart::Belag && tangente[i] + tangente[i + 1] > 0. {
                return Err(fehler(format!(
                    "Rampe und Treppe ab Knoten {} sind gerade. An beiden Enden den Radius auf 0 setzen.",
                    i + 1
                )));
            }
            if gerade > 1e-9 {
                out.teile.push(Teil {
                    s: l,
                    laenge: gerade,
                    zug: Zug::Linie {
                        a: a + d[i] * tangente[i],
                        d: d[i],
                    },
                });
                l += gerade;
                stellen.push(l);
            }
            if i + 2 > n - 1 {
                break;
            }
            let w = winkel[i + 1];
            if tangente[i + 1] > 0. {
                let (r, sinn) = (k[i + 1].radius, w.signum());
                let start = b - d[i] * tangente[i + 1];
                let m = start + rechts(d[i]) * (r * sinn);
                let von = start - m;
                let laenge = r * w.abs();
                out.teile.push(Teil {
                    s: l,
                    laenge,
                    zug: Zug::Bogen {
                        m,
                        r,
                        w: von.y.atan2(von.x),
                        sinn,
                    },
                });
                let felder = ((w.abs() / TEILUNG).ceil() as usize).max(2);
                stellen.extend((1..=felder).map(|j| l + laenge * j as f64 / felder as f64));
                out.knoten.push(l + laenge / 2.);
                out.kurven.push([l + laenge / 2., r]);
                l += laenge;
            } else {
                if w.abs() > 1e-6 {
                    let halb = (d[i] + d[i + 1]) * 0.5;
                    let l2 = halb.x * halb.x + halb.y * halb.y;
                    gehrung.push((l, rechts(halb) * l2.recip()));
                    out.knicke.push([l, w.to_degrees().abs()]);
                }
                out.knoten.push(l);
            }
        }
        out.knoten.push(l);
        out.laenge = l;
        out.breite = (0..n).map(|i| [out.knoten[i], k[i].breite]).collect();

        // Enden ohne eigene Höhe liegen auf dem Gelände.
        let mut hoehe = k.iter().map(|q| q.hoehe).collect::<Vec<_>>();
        let mut quer = k.iter().map(|q| q.quer).collect::<Vec<_>>();
        for i in [0, n - 1] {
            if hoehe[i].is_some() {
                continue;
            }
            let p = k[i].ort();
            let q = rechts(d[i.min(n - 2)]) * (k[i].breite / 2.);
            let [zl, zr] = [p - q, p + q].map(|p| boden(p));
            let (Some(zl), Some(zr)) = (zl, zr) else {
                return Err(fehler(format!(
                    "Am {} liegt die Strecke nicht ganz auf dem Gelände.",
                    if i == 0 { "Anfang" } else { "Ende" }
                )));
            };
            hoehe[i] = Some((zl + zr) / 2.);
            quer[i] = 100. * (zl - zr) / k[i].breite;
        }
        out.quer = (0..n).map(|i| [out.knoten[i], quer[i]]).collect();

        // Rampen teilt BIM-16 in Läufe und Podeste. Nur Läufe sind geneigt.
        let mut laeufe = vec![];
        for i in 0..n - 1 {
            let l = out.knoten[i + 1] - out.knoten[i];
            laeufe.push(match k[i].weiter {
                Bauart::Rampe { lauf, podest } => {
                    let v = crate::erschliessung::Verlauf::neu(
                        &[Pt::default(), Pt::new(l, 0.)],
                        k[i].breite,
                        lauf,
                        podest,
                        1.,
                    )
                    .map_err(fehler)?;
                    let teile = v
                        .stuecke
                        .iter()
                        .map(|q| (q.lauf, q.a.x, q.b.x, q.z))
                        .collect::<Vec<_>>();
                    (v.lauflaenge, teile)
                }
                _ => (l, vec![]),
            });
        }
        let fest = (0..n).filter(|&i| hoehe[i].is_some()).collect::<Vec<_>>();
        for w in fest.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b > a + 1 && (a..b).any(|i| matches!(k[i].weiter, Bauart::Treppe { .. })) {
                return Err(fehler(
                    "Am Anfang und am Ende einer Treppe die Höhe angeben.".into(),
                ));
            }
            let (za, zb) = (hoehe[a].unwrap(), hoehe[b].unwrap());
            let ganz: f64 = laeufe[a..b].iter().map(|q| q.0).sum();
            let mut weit = 0.;
            for i in a + 1..b {
                weit += laeufe[i - 1].0;
                hoehe[i] = Some(za + (zb - za) * weit / ganz);
            }
        }
        for i in 0..n - 1 {
            let (von, bis) = (out.knoten[i], out.knoten[i + 1]);
            let (za, zb) = (hoehe[i].unwrap(), hoehe[i + 1].unwrap());
            let stueck = match k[i].weiter {
                Bauart::Treppe { stufen } => Stueck::Treppe(stufen),
                _ => Stueck::Belag,
            };
            if laeufe[i].1.is_empty() {
                out.abschnitte.push(Abschnitt {
                    von,
                    bis,
                    stueck,
                    z: [za, zb],
                });
            }
            for &(lauf, a, b, z) in &laeufe[i].1 {
                out.abschnitte.push(Abschnitt {
                    von: von + a,
                    bis: (von + b).min(bis),
                    stueck: if lauf { Stueck::Lauf } else { Stueck::Podest },
                    z: z.map(|f| za + (zb - za) * f),
                });
                stellen.push((von + b).min(bis));
            }
            stellen.push(bis);
        }
        stellen.sort_by(f64::total_cmp);
        stellen.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        out.stationen = stellen
            .into_iter()
            .map(|s| {
                let q = gehrung.iter().find(|(g, _)| (g - s).abs() < 1e-6);
                out.schnitt(s, q.map(|q| q.1))
            })
            .collect();
        Ok(out)
    }
    /// LAND-12 · Geraden und Bögen in Laufrichtung.
    pub fn zugteile(&self) -> Vec<Zugteil> {
        self.teile
            .iter()
            .map(|t| {
                let (a, b) = (t.ort(t.s).0, t.ort(t.s + t.laenge).0);
                match t.zug {
                    Zug::Linie { .. } => Zugteil::Gerade { a, b },
                    Zug::Bogen { m, sinn, .. } => Zugteil::Bogen { a, m, b, rechts: sinn > 0. },
                }
            })
            .collect()
    }
    /// Ort und Laufrichtung.
    pub fn ort(&self, s: f64) -> (Pt, Pt) {
        let k = self.teile.partition_point(|t| t.s <= s).max(1) - 1;
        self.teile[k].ort(s)
    }
    pub fn hoehe(&self, s: f64) -> f64 {
        let k = self
            .abschnitte
            .partition_point(|a| a.bis < s)
            .min(self.abschnitte.len() - 1);
        let a = &self.abschnitte[k];
        a.z[0] + (a.z[1] - a.z[0]) * ((s - a.von) / a.laenge().max(1e-12)).clamp(0., 1.)
    }
    pub fn breite(&self, s: f64) -> f64 {
        linear(&self.breite, s)
    }
    pub fn quer(&self, s: f64) -> f64 {
        linear(&self.quer, s)
    }
    fn schnitt(&self, s: f64, seite: Option<Pt>) -> Station {
        let (p, d) = self.ort(s);
        let (z, breite) = (self.hoehe(s), self.breite(s));
        let q = seite.unwrap_or(rechts(d)) * (breite / 2.);
        let dz = self.quer(s) / 100. * breite / 2.;
        Station {
            s,
            p,
            z,
            breite,
            links: v(p - q, z + dz),
            rechts: v(p + q, z - dz),
        }
    }
    pub fn bei(&self, s: f64) -> Station {
        self.schnitt(s, None)
    }
    /// Umriss der Strecke.
    pub fn ring(&self) -> Vec<Pt> {
        let p = |q: V| Pt::new(q[0], q[1]);
        let links = self.stationen.iter().map(|s| p(s.links));
        links
            .chain(self.stationen.iter().rev().map(|s| p(s.rechts)))
            .collect()
    }
    /// Station und Abstand nach rechts. `None` vor dem Anfang und nach dem
    /// Ende der Achse.
    pub fn lage(&self, p: Pt) -> Option<[f64; 2]> {
        let mut beste: Option<(f64, f64)> = None;
        for t in &self.teile {
            let u = match t.zug {
                Zug::Linie { a, d } => (p.x - a.x) * d.x + (p.y - a.y) * d.y,
                Zug::Bogen { m, r, w, sinn } => {
                    let q = p - m;
                    let mut dw = (q.y.atan2(q.x) - w) * sinn;
                    let voll = std::f64::consts::TAU;
                    dw = dw.rem_euclid(voll);
                    // Kurz vor dem Anfang statt fast einmal herum.
                    if dw > t.laenge / r + (voll - t.laenge / r) / 2. {
                        dw -= voll;
                    }
                    dw * r
                }
            };
            let s = t.s + u;
            let (erster, letzter) = (t.s < 1e-9, t.s + t.laenge > self.laenge - 1e-9);
            // Außerhalb der Enden zählt der Punkt nicht zur Strecke.
            let fest = if (s < 0. && erster) || (s > self.laenge && letzter) {
                s
            } else {
                s.clamp(t.s, t.s + t.laenge)
            };
            let a = match t.zug {
                Zug::Linie { a, d } if fest == s => (a + d * u).dist(p),
                _ => t.ort(fest).0.dist(p),
            };
            if beste.is_none_or(|b| a < b.0) {
                beste = Some((a, fest));
            }
        }
        let (a, s) = beste?;
        if !(0. ..=self.laenge).contains(&s) {
            return None;
        }
        let (o, d) = self.ort(s);
        let n = rechts(d);
        let seite = (p.x - o.x) * n.x + (p.y - o.y) * n.y;
        Some([s, a.copysign(seite)])
    }
}
