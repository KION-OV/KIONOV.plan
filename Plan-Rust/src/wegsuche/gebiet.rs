//! Freie Fläche eines Geschosses als Verbund aus Raum- und Türzellen ohne
//! Hindernisse. Der Rand entsteht aus den Kanten aller Zellen und
//! Hindernisse: Eine Teilkante gehört dazu, wenn genau eine Seite frei ist.
//! Gerechnet wird auf den Eckpunkten des Modells, ohne Raster.
use crate::kern::Pt;

/// Lagegleichheit in m.
pub(super) const EPS: f64 = 1e-7;
/// Prüfabstand neben einer Kante in m.
const SEITE: f64 = 1e-5;
/// Kürzere Randstücke sind Rechenrauschen.
const KURZ: f64 = 1e-6;

pub(crate) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(crate) fn kreuz(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
pub(crate) fn einheit(v: Pt) -> Option<Pt> {
    let l = v.x.hypot(v.y);
    (l > 1e-9).then(|| v * (1. / l))
}
/// Lotpunkt von `p` auf der Strecke a → b.
pub(crate) fn lotpunkt(p: Pt, a: Pt, b: Pt) -> Pt {
    let v = b - a;
    let l2 = dot(v, v);
    if l2 < 1e-18 {
        return a;
    }
    a + v * (dot(p - a, v) / l2).clamp(0., 1.)
}
fn winkel(v: Pt) -> f64 {
    v.y.atan2(v.x)
}

/// Einfaches Vieleck mit umgebendem Rechteck.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vieleck {
    pub punkte: Vec<Pt>,
    lo: Pt,
    hi: Pt,
}
impl Vieleck {
    pub fn neu(punkte: Vec<Pt>) -> Option<Self> {
        if punkte.len() < 3 || crate::platte::flaeche(&punkte) < 1e-8 {
            return None;
        }
        let (mut lo, mut hi) = (punkte[0], punkte[0]);
        for p in &punkte {
            lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        Some(Self { punkte, lo, hi })
    }
    pub fn rahmen(&self) -> (Pt, Pt) {
        (self.lo, self.hi)
    }
    /// Abstand eines Punkts zur Fläche, innen null.
    pub fn abstand(&self, p: Pt) -> f64 {
        if self.enthaelt(p) {
            return 0.;
        }
        let rand = self.kanten().map(|(a, b)| p.dist(lotpunkt(p, a, b)));
        rand.fold(f64::INFINITY, f64::min)
    }
    fn kanten(&self) -> impl Iterator<Item = (Pt, Pt)> + '_ {
        let n = self.punkte.len();
        (0..n).map(move |i| (self.punkte[i], self.punkte[(i + 1) % n]))
    }
    fn im_rahmen(&self, p: Pt) -> bool {
        p.x >= self.lo.x - EPS
            && p.x <= self.hi.x + EPS
            && p.y >= self.lo.y - EPS
            && p.y <= self.hi.y + EPS
    }
    fn auf_rand(&self, p: Pt) -> bool {
        self.kanten().any(|(a, b)| lotpunkt(p, a, b).dist(p) <= EPS)
    }
    fn innen(&self, p: Pt) -> bool {
        crate::platte::decke::werkzeug::innen(&self.punkte, p)
    }
    /// Innen oder auf dem Rand.
    pub fn enthaelt(&self, p: Pt) -> bool {
        self.im_rahmen(p) && (self.innen(p) || self.auf_rand(p))
    }
    /// Innen und nicht auf dem Rand.
    fn verdeckt(&self, p: Pt) -> bool {
        self.im_rahmen(p) && self.innen(p) && !self.auf_rand(p)
    }
}

/// Randstück mit Einheitsnormale zur freien Seite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stueck {
    pub a: Pt,
    pub b: Pt,
    pub frei: Pt,
}

/// Eckpunkt des Rands.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ecke {
    pub ort: Pt,
    /// Um diese Ecke kann ein kürzester Weg abknicken.
    pub knick: bool,
    /// Je eine Richtung in jeden verbauten Sektor, als Winkel.
    pub verbaut: Vec<f64>,
}

/// Kürzeste freie Strecke zwischen zwei Randstellen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spalt {
    /// Nummer der Ecke, an der er beginnt.
    pub ecke: usize,
    pub von: Pt,
    pub bis: Pt,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Gebiet {
    pub zellen: Vec<Vieleck>,
    pub hindernisse: Vec<Vieleck>,
    pub rand: Vec<Stueck>,
    pub ecken: Vec<Ecke>,
    /// Nummern der Ecken an Anfang und Ende jedes Randstücks.
    enden: Vec<[usize; 2]>,
    /// Punkte, an denen sich zwei Hindernisse nur berühren. Kein Durchgang.
    klemmen: Vec<Pt>,
}

impl Gebiet {
    pub fn neu(zellen: Vec<Vieleck>, hindernisse: Vec<Vieleck>) -> Self {
        let mut g = Self {
            zellen,
            hindernisse,
            ..Default::default()
        };
        g.rand = g.raender();
        g.ecken_finden();
        g
    }

    /// Punkt in der freien Fläche. Ihr Rand zählt dazu.
    pub fn frei(&self, p: Pt) -> bool {
        self.zellen.iter().any(|z| z.enthaelt(p)) && !self.hindernisse.iter().any(|h| h.verdeckt(p))
    }

    fn raender(&self) -> Vec<Stueck> {
        let kanten: Vec<(Pt, Pt)> = self
            .zellen
            .iter()
            .chain(&self.hindernisse)
            .flat_map(Vieleck::kanten)
            .filter(|(a, b)| a.dist(*b) > KURZ)
            .collect();
        let mut out: Vec<Stueck> = Vec::new();
        for (i, &(a, b)) in kanten.iter().enumerate() {
            let l = a.dist(b);
            let u = (b - a) * (1. / l);
            let mut t = vec![0., l];
            for (j, &(c, d)) in kanten.iter().enumerate() {
                if i != j {
                    teilen(a, u, l, c, d, &mut t);
                }
            }
            t.sort_by(f64::total_cmp);
            let n = Pt::new(-u.y, u.x);
            for w in t.windows(2).filter(|w| w[1] - w[0] > KURZ) {
                let m = a + u * ((w[0] + w[1]) * 0.5);
                let (links, rechts) = (self.frei(m + n * SEITE), self.frei(m - n * SEITE));
                if links == rechts {
                    continue;
                }
                let s = Stueck {
                    a: a + u * w[0],
                    b: a + u * w[1],
                    frei: if links { n } else { n * -1. },
                };
                // Wandkante und Raumkante liegen oft aufeinander.
                let gleich = |p: Pt, q: Pt| p.dist(q) <= KURZ;
                let doppelt = out.iter().any(|o| {
                    gleich(o.a, s.a) && gleich(o.b, s.b) || gleich(o.a, s.b) && gleich(o.b, s.a)
                });
                if !doppelt {
                    out.push(s);
                }
            }
        }
        out
    }

    fn ecken_finden(&mut self) {
        let mut orte: Vec<(Pt, Vec<f64>)> = Vec::new();
        for s in &self.rand {
            let nummern = [(s.a, s.b), (s.b, s.a)].map(|(p, q)| {
                let w = winkel(q - p);
                match orte.iter().position(|o| o.0.dist(p) <= KURZ) {
                    Some(i) => {
                        orte[i].1.push(w);
                        i
                    }
                    None => {
                        orte.push((p, vec![w]));
                        orte.len() - 1
                    }
                }
            });
            self.enden.push(nummern);
        }
        let voll = std::f64::consts::TAU;
        for (ort, mut w) in orte {
            w.sort_by(f64::total_cmp);
            w.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            let (mut offen, mut verbaut) = (Vec::new(), Vec::new());
            for i in 0..w.len() {
                let bis = if i + 1 < w.len() {
                    w[i + 1]
                } else {
                    w[0] + voll
                };
                let m = (w[i] + bis) * 0.5;
                // Neben der Mitte prüfen: Genau dort kann die gemeinsame Kante
                // zweier Hindernisse liegen, die selbst als Rand gilt.
                let neben = (bis - w[i]) * 0.1;
                let offen_bei = |m: f64| self.frei(ort + Pt::new(m.cos(), m.sin()) * SEITE);
                if offen_bei(m - neben) && offen_bei(m + neben) {
                    offen.push(bis - w[i]);
                } else {
                    verbaut.push(winkel(Pt::new(m.cos(), m.sin())));
                }
            }
            if offen.len() > 1 {
                self.klemmen.push(ort);
            }
            self.ecken.push(Ecke {
                ort,
                knick: offen.len() == 1 && offen[0] > std::f64::consts::PI + 1e-7,
                verbaut,
            });
        }
    }

    /// Verläuft die Strecke ganz in der freien Fläche? Berühren ist erlaubt,
    /// ein Klemmpunkt nicht.
    pub fn sichtbar(&self, a: Pt, b: Pt) -> bool {
        let l = a.dist(b);
        if l < EPS {
            return self.frei(a);
        }
        let u = (b - a) * (1. / l);
        let (lo, hi) = (
            Pt::new(a.x.min(b.x) - EPS, a.y.min(b.y) - EPS),
            Pt::new(a.x.max(b.x) + EPS, a.y.max(b.y) + EPS),
        );
        let mut t = vec![0., l];
        for s in &self.rand {
            if s.a.x.max(s.b.x) < lo.x
                || s.a.x.min(s.b.x) > hi.x
                || s.a.y.max(s.b.y) < lo.y
                || s.a.y.min(s.b.y) > hi.y
            {
                continue;
            }
            let (d1, d2) = (kreuz(u, s.a - a), kreuz(u, s.b - a));
            if d1 > EPS && d2 > EPS || d1 < -EPS && d2 < -EPS {
                continue;
            }
            if d1.abs() > EPS && d2.abs() > EPS {
                let p = s.a + (s.b - s.a) * (d1 / (d1 - d2));
                let x = dot(p - a, u);
                if x > EPS && x < l - EPS {
                    return false;
                }
                continue;
            }
            for (d, p) in [(d1, s.a), (d2, s.b)] {
                let x = dot(p - a, u);
                if d.abs() <= EPS && x > EPS && x < l - EPS {
                    t.push(x);
                }
            }
        }
        for k in &self.klemmen {
            let x = dot(*k - a, u);
            if x > EPS && x < l - EPS && kreuz(u, *k - a).abs() <= EPS {
                return false;
            }
        }
        t.sort_by(f64::total_cmp);
        // Zwischen zwei Hindernissen, die sich nur berühren, ist kein Platz.
        // Deshalb muss auch eine Seite neben der Strecke frei sein.
        let n = Pt::new(-u.y, u.x) * SEITE;
        t.windows(2).filter(|w| w[1] - w[0] > KURZ).all(|w| {
            let m = a + u * ((w[0] + w[1]) * 0.5);
            self.frei(m) && (self.frei(m + n) || self.frei(m - n))
        })
    }

    /// Gleichlaufende Wände, zwischen denen die Strecke a → b entlangführt:
    /// ihr Abstand und die Stelle auf der Strecke.
    pub fn streifen(&self, a: Pt, b: Pt) -> Vec<(Pt, Pt)> {
        let mut out = Vec::new();
        for (i, s) in self.rand.iter().enumerate() {
            let Some(u) = einheit(s.b - s.a) else {
                continue;
            };
            for t in &self.rand[i + 1..] {
                if dot(s.frei, t.frei) > -1. + 1e-9 || dot(t.a - s.a, s.frei) <= KURZ {
                    continue;
                }
                let station = |p: Pt| dot(p - s.a, u);
                let bereich =
                    |p: Pt, q: Pt| (station(p).min(station(q)), station(p).max(station(q)));
                let (l0, r0) = bereich(s.a, s.b);
                let (l1, r1) = bereich(t.a, t.b);
                let (l2, r2) = bereich(a, b);
                let (l, r) = (l0.max(l1).max(l2), r0.min(r1).min(r2));
                if r - l < 1e-3 {
                    continue;
                }
                let m = (l + r) * 0.5;
                let auf = a + (b - a) * ((m - station(a)) / (station(b) - station(a)));
                let hoehe = dot(auf - s.a, s.frei);
                let weite = dot(t.a - s.a, s.frei);
                if hoehe < -EPS || hoehe > weite + EPS {
                    continue;
                }
                let fuss = s.a + u * m;
                let kopf = fuss + s.frei * weite;
                if self.sichtbar(fuss, kopf) {
                    out.push((fuss, kopf));
                }
            }
        }
        out
    }

    /// Alle freien Spalte unter `grenze`. In einen engen Bereich führt immer
    /// eine Ecke, die in den Raum ragt. Raumecken und Nischenböden begrenzen
    /// keinen Durchgang und zählen deshalb nicht.
    pub fn spalte(&self, grenze: f64, zaehlt: impl Fn(&Spalt) -> bool) -> Vec<Spalt> {
        let mut out = Vec::new();
        for (i, e) in self.ecken.iter().enumerate().filter(|(_, e)| e.knick) {
            for (s, enden) in self.rand.iter().zip(&self.enden) {
                if enden.contains(&i) {
                    continue;
                }
                let bis = lotpunkt(e.ort, s.a, s.b);
                let d = e.ort.dist(bis);
                let raumecke = |n: usize| {
                    let o = &self.ecken[n];
                    o.ort.dist(bis) <= KURZ && !o.knick
                };
                if enden.iter().any(|n| raumecke(*n)) {
                    continue;
                }
                // Ein Spalt liegt auf der freien Seite des Randstücks.
                if d <= KURZ || d >= grenze || dot(e.ort - bis, s.frei) < -EPS {
                    continue;
                }
                let spalt = Spalt {
                    ecke: i,
                    von: e.ort,
                    bis,
                };
                if zaehlt(&spalt) && self.sichtbar(spalt.von, spalt.bis) {
                    out.push(spalt);
                }
            }
        }
        out
    }
}

/// Stationen, an denen c → d die Kante a + u·[0, l] schneidet oder berührt.
fn teilen(a: Pt, u: Pt, l: f64, c: Pt, d: Pt, t: &mut Vec<f64>) {
    let (q1, q2) = (kreuz(u, c - a), kreuz(u, d - a));
    if q1 > EPS && q2 > EPS || q1 < -EPS && q2 < -EPS {
        return;
    }
    let mut nimm = |x: f64| {
        if x > EPS && x < l - EPS {
            t.push(x);
        }
    };
    if q1.abs() <= EPS && q2.abs() <= EPS {
        nimm(dot(c - a, u));
        nimm(dot(d - a, u));
        return;
    }
    let p = c + (d - c) * (q1 / (q1 - q2));
    nimm(dot(p - a, u));
}

/// Schnitt der Strecken a → b und c → d als Station auf a → b. Berühren
/// zählt. `None` auch bei parallelen Strecken.
pub(super) fn schnittstation(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<f64> {
    let l = a.dist(b);
    let m = c.dist(d);
    if l < EPS || m < EPS {
        return None;
    }
    let (u, v) = ((b - a) * (1. / l), (d - c) * (1. / m));
    let det = kreuz(u, v);
    if det.abs() < 1e-10 {
        return None;
    }
    let x = kreuz(c - a, v) / det;
    let y = kreuz(c - a, u) / det;
    (x >= -EPS && x <= l + EPS && y >= -EPS && y <= m + EPS).then_some(x)
}

/// Liegen beide Strecken auf einer Geraden und überdecken sie sich?
pub(super) fn aufeinander(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let Some(u) = einheit(b - a) else {
        return false;
    };
    if kreuz(u, c - a).abs() > EPS || kreuz(u, d - a).abs() > EPS {
        return false;
    }
    let (x, y) = (dot(c - a, u), dot(d - a, u));
    x.max(y).min(a.dist(b)) - x.min(y).max(0.) > EPS
}

/// Sektor einer Richtung zwischen sortierten Trennwinkeln. Ohne Trennung 0.
pub(super) fn sektor(trennung: &[f64], richtung: Pt) -> usize {
    if trennung.is_empty() {
        return 0;
    }
    let w = winkel(richtung);
    trennung.iter().filter(|t| **t <= w).count() % trennung.len()
}
pub(super) fn richtungswinkel(v: Pt) -> f64 {
    winkel(v)
}
