//! LIVE-05 · Schnittgrößen einzelner Stäbe für den Überschlag.
//!
//! Jeder Stab ist statisch bestimmt: Über inneren Auflagern liegt ein Gelenk,
//! Überstände hängen am Endfeld. Das überschätzt die Feldmomente
//! durchlaufender Stäbe und liegt damit bei der Durchbiegung auf der sicheren
//! Seite. Die Bemessung selbst liegt in den Fachmodulen.
use super::P2;

/// Näher liegende Stellen in m gelten als eine.
const GLEICH: f64 = 1e-6;

/// Gerader Stab mit lotrechten Lasten, G und Q getrennt.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stab {
    pub laenge: f64,
    /// Auflager entlang der Achse in m, aufsteigend.
    pub lager: Vec<f64>,
    /// Streckenlasten von, bis und kN/m.
    pub strecken: Vec<([f64; 2], P2)>,
    /// Einzellasten in kN.
    pub einzeln: Vec<(f64, P2)>,
    /// STR-05 · Momentensprung am ersten und am letzten Auflager in kNm, Zug
    /// unten positiv. Bei gelenkiger Lagerung null.
    pub rand: [P2; 2],
}
/// Abschnitt mit gleichmäßiger Last. V verläuft linear, M als Parabel.
/// Zug unten ist positiv, V ist die Ableitung von M.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Abschnitt {
    pub a: f64,
    pub b: f64,
    pub v: P2,
    pub m: P2,
}
impl Abschnitt {
    /// Querkraft und Moment an der Stelle t von 0 bis 1.
    pub fn wert(&self, t: f64) -> P2 {
        let l = self.b - self.a;
        let v = self.v[0] + t * (self.v[1] - self.v[0]);
        [v, self.m[0] + t * l * (self.v[0] + v) / 2.]
    }
}

impl Stab {
    pub fn last(&self) -> P2 {
        let mut s = [0.; 2];
        for ([a, b], w) in &self.strecken {
            (0..2).for_each(|i| s[i] += w[i] * (b - a));
        }
        for (_, p) in &self.einzeln {
            (0..2).for_each(|i| s[i] += p[i]);
        }
        s
    }
    /// Größter Abstand zweier Auflager.
    pub fn spannweite(&self) -> f64 {
        self.lager.windows(2).map(|w| w[1] - w[0]).fold(0., f64::max)
    }
    /// Teilt an inneren Auflagern. Jeder Teil hat genau zwei Auflager und
    /// zählt ab seinem eigenen Anfang.
    pub fn felder(&self) -> Vec<Stab> {
        let n = self.lager.len();
        (1..n)
            .map(|i| {
                let von = if i == 1 { 0. } else { self.lager[i - 1] };
                let bis = if i + 1 == n { self.laenge } else { self.lager[i] };
                self.ausschnitt(von, bis, [self.lager[i - 1], self.lager[i]], i + 1 == n)
            })
            .collect()
    }
    /// Dasselbe Feld ohne die entlastende Wirkung der Überstände.
    pub fn ohne_ueberstand(&self) -> Stab {
        match self.lager[..] {
            [a, .., b] => Stab { rand: self.rand, ..self.ausschnitt(a, b, [a, b], true) },
            _ => self.clone(),
        }
    }
    fn ausschnitt(&self, von: f64, bis: f64, lager: P2, mit_ende: bool) -> Stab {
        Stab {
            laenge: bis - von,
            lager: lager.map(|x| x - von).to_vec(),
            strecken: self
                .strecken
                .iter()
                .map(|([a, b], w)| ([a.max(von) - von, b.min(bis) - von], *w))
                .filter(|([a, b], _)| b - a > GLEICH)
                .collect(),
            // Eine Last genau über dem Gelenk zählt nur in einem Feld.
            einzeln: self
                .einzeln
                .iter()
                .filter(|(x, _)| *x >= von && (*x < bis || mit_ende && *x <= bis))
                .map(|(x, p)| (x - von, *p))
                .collect(),
            rand: [[0.; 2]; 2],
        }
    }
    /// Auflagerkräfte je Auflager. `None`, wenn der Stab nicht sicher liegt.
    pub fn reaktionen(&self) -> Option<Vec<P2>> {
        if self.lager.len() < 2 || self.spannweite() < 0.05 {
            return None;
        }
        let mut out = vec![[0.; 2]; self.lager.len()];
        for (i, f) in self.felder().iter().enumerate() {
            let [a, b] = f.paar();
            for (nr, r) in [(i, a), (i + 1, b)] {
                (0..2).for_each(|k| out[nr][k] += r[k]);
            }
        }
        Some(out)
    }
    /// Auflagerkräfte eines Teils mit zwei Auflagern.
    fn paar(&self) -> [P2; 2] {
        let (x0, l) = (self.lager[0], self.lager[1] - self.lager[0]);
        let summe = self.last();
        let mut moment: P2 = std::array::from_fn(|i| self.rand[0][i] - self.rand[1][i]);
        for ([a, b], w) in &self.strecken {
            (0..2).for_each(|i| moment[i] += w[i] * (b - a) * ((a + b) / 2. - x0));
        }
        for (x, p) in &self.einzeln {
            (0..2).for_each(|i| moment[i] += p[i] * (x - x0));
        }
        let rechts = moment.map(|m| m / l);
        [[summe[0] - rechts[0], summe[1] - rechts[1]], rechts]
    }
    /// Verlauf für `f[0] · G + f[1] · Q`. Nur für Teile mit zwei Auflagern.
    pub fn verlauf(&self, f: P2) -> Vec<Abschnitt> {
        let mal = |p: P2| f[0] * p[0] + f[1] * p[1];
        let mut x = vec![0., self.laenge];
        x.extend(&self.lager);
        x.extend(self.strecken.iter().flat_map(|s| s.0));
        x.extend(self.einzeln.iter().map(|e| e.0));
        x.sort_by(f64::total_cmp);
        // Auflager bleiben auf ihrer genauen Stelle, die Bemessung sucht sie dort.
        let mut stellen: Vec<f64> = vec![];
        for x in x {
            match stellen.last_mut() {
                Some(l) if x - *l < GLEICH => {
                    if self.lager.contains(&x) {
                        *l = x;
                    }
                }
                _ => stellen.push(x),
            }
        }
        let r = self.paar();
        let (mut v, mut m) = (0., 0.);
        stellen
            .windows(2)
            .map(|w| {
                let hier = |x: f64| (x - w[0]).abs() < GLEICH;
                v += (0..2).filter(|&i| hier(self.lager[i])).map(|i| mal(r[i])).sum::<f64>();
                v -= self.einzeln.iter().filter(|e| hier(e.0)).map(|e| mal(e.1)).sum::<f64>();
                m += if hier(self.lager[0]) { mal(self.rand[0]) } else { 0. };
                m -= if hier(self.lager[1]) { mal(self.rand[1]) } else { 0. };
                let mitte = (w[0] + w[1]) / 2.;
                let last: f64 = self
                    .strecken
                    .iter()
                    .filter(|([a, b], _)| *a < mitte && mitte < *b)
                    .map(|s| mal(s.1))
                    .sum();
                let (v0, m0, l) = (v, m, w[1] - w[0]);
                v -= last * l;
                m += (v0 + v) / 2. * l;
                Abschnitt { a: w[0], b: w[1], v: [v0, v], m: [m0, m] }
            })
            .collect()
    }
    /// Größte Durchbiegung zwischen den beiden Auflagern in m aus der
    /// Biegelinie w'' = −M/EI. `ei` in kNm².
    pub fn durchbiegung(&self, f: P2, ei: f64) -> f64 {
        const N: usize = 200;
        let verlauf = self.verlauf(f);
        let (x0, l) = (self.lager[0], self.lager[1] - self.lager[0]);
        let dx = l / N as f64;
        let moment = |x: f64| {
            verlauf
                .iter()
                .find(|s| s.a <= x && x <= s.b)
                .map_or(0., |s| s.wert((x - s.a) / (s.b - s.a))[1])
        };
        let (mut neigung, mut w, mut linie) = (0., 0., vec![0.]);
        for i in 0..N {
            let k = -moment(x0 + (i as f64 + 0.5) * dx) / ei;
            w += dx * (neigung + k * dx / 2.);
            neigung += k * dx;
            linie.push(w);
        }
        linie
            .iter()
            .enumerate()
            .map(|(i, y)| (y - w * i as f64 / N as f64).abs())
            .fold(0., f64::max)
    }
    /// Aus dem Grundriss in die geneigte Achse. Lotrechte Lasten wirken nur
    /// mit ihrem Anteil quer zum Stab, die Momente bleiben gleich.
    pub fn geneigt(&self, cos: f64) -> Stab {
        Stab {
            laenge: self.laenge / cos,
            lager: self.lager.iter().map(|x| x / cos).collect(),
            strecken: self
                .strecken
                .iter()
                .map(|([a, b], w)| ([a / cos, b / cos], w.map(|w| w * cos * cos)))
                .collect(),
            einzeln: self.einzeln.iter().map(|(x, p)| (x / cos, p.map(|p| p * cos))).collect(),
            rand: self.rand,
        }
    }
}

/// Worauf ein Stab liegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ziel {
    /// Wand, Stütze oder ein angenommenes Auflager, Nummer beim Aufrufer.
    Fest(usize),
    /// Anderer Stab und Stelle auf seiner Achse in m.
    Stab(usize, f64),
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Glied {
    pub stab: Stab,
    /// Ziel je Auflager in derselben Reihenfolge.
    pub ziele: Vec<Ziel>,
}
impl Glied {
    /// Sortiert die gefundenen Auflager. Dicht beieinander liegende zählen
    /// einmal, das zuerst gefundene gilt.
    pub fn neu(laenge: f64, gefunden: Vec<(f64, Ziel)>) -> Self {
        /// Kleinster Abstand zweier Auflager in m.
        const NAH: f64 = 0.3;
        let mut auflager: Vec<(f64, Ziel)> = vec![];
        for (x, z) in gefunden {
            if auflager.iter().all(|(y, _)| (x - y).abs() >= NAH) {
                auflager.push((x, z));
            }
        }
        auflager.sort_by(|a, b| a.0.total_cmp(&b.0));
        Glied {
            stab: Stab {
                laenge,
                lager: auflager.iter().map(|a| a.0).collect(),
                ..Default::default()
            },
            ziele: auflager.into_iter().map(|a| a.1).collect(),
        }
    }
}
/// Trägt alle Lasten von Stab zu Stab ab. Wer auf einem anderen Stab liegt,
/// kommt zuerst. `None` heißt nicht sicher gelagert oder im Kreis gelagert.
pub(crate) fn abtragen(glieder: &mut [Glied]) -> Vec<Option<Vec<P2>>> {
    let n = glieder.len();
    let mut offen: Vec<usize> = vec![0; n];
    for g in glieder.iter() {
        for z in &g.ziele {
            if let Ziel::Stab(k, _) = z {
                offen[*k] += 1;
            }
        }
    }
    let mut bereit: Vec<usize> = (0..n).filter(|&i| offen[i] == 0).collect();
    let mut out = vec![None; n];
    while let Some(i) = bereit.pop() {
        let r = glieder[i].stab.reaktionen();
        for (nr, z) in glieder[i].ziele.clone().into_iter().enumerate() {
            if let Ziel::Stab(k, x) = z {
                if let Some(r) = &r {
                    glieder[k].stab.einzeln.push((x, r[nr]));
                }
                offen[k] -= 1;
                if offen[k] == 0 {
                    bereit.push(k);
                }
            }
        }
        out[i] = r;
    }
    out
}

/// Schnittpunkt zweier Strecken im Grundriss. Beide dürfen um `ueber` in m
/// fehlen. Zurück kommt die Stelle auf der ersten Strecke, auf sie begrenzt.
pub(crate) fn kreuzung(s: &[P2; 2], w: &[P2; 2], ueber: P2) -> Option<f64> {
    let d = |s: &[P2; 2]| [s[1][0] - s[0][0], s[1][1] - s[0][1]];
    let (u, v) = (d(s), d(w));
    let (l, k) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
    let det = u[0] * v[1] - u[1] * v[0];
    // Fast parallele Achsen kreuzen sich nicht.
    if l < 1e-6 || k < 1e-6 || det.abs() < 0.17 * l * k {
        return None;
    }
    let r = [w[0][0] - s[0][0], w[0][1] - s[0][1]];
    let t = (r[0] * v[1] - r[1] * v[0]) / det * l;
    let q = (r[0] * u[1] - r[1] * u[0]) / det * k;
    ((-ueber[0]..=l + ueber[0]).contains(&t) && (-ueber[1]..=k + ueber[1]).contains(&q))
        .then(|| t.clamp(0., l))
}
/// Stelle auf der Strecke, die dem Punkt am nächsten liegt, und der Abstand.
pub(crate) fn lot(s: &[P2; 2], p: P2) -> (f64, f64) {
    let u = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
    let l = u[0].hypot(u[1]);
    if l < 1e-9 {
        return (0., (p[0] - s[0][0]).hypot(p[1] - s[0][1]));
    }
    let t = (((p[0] - s[0][0]) * u[0] + (p[1] - s[0][1]) * u[1]) / l).clamp(0., l);
    let q = [s[0][0] + u[0] * t / l, s[0][1] + u[1] * t / l];
    (t, (p[0] - q[0]).hypot(p[1] - q[1]))
}
