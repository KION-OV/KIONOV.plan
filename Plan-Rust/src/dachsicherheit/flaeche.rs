//! Geometrie der Dachhaut: Wege in wahrer Länge über mehrere Dachflächen,
//! freie Dachränder und das Achsenkreuz an der Traufe.
//!
//! Ein Weg läuft im Grundriss gerade und folgt der Dachhaut. Er ist damit nie
//! kürzer als ein gespanntes Seil. An Gauben, Höhenversätzen und am Dachrand
//! endet er. Reichweiten fallen so eher zu klein als zu groß aus.
use super::*;
use crate::baukoerper::dach::{innen, linien, Dach, Flaeche, Linienart};
use crate::platte::strecken;

/// So weit darf eine eingegebene Stelle neben der Fläche liegen.
pub(super) const TOLERANZ: f64 = 0.01;

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(super) fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
pub(super) fn richtung(a: Pt, b: Pt) -> Pt {
    (b - a) * (1. / a.dist(b).max(1e-12))
}
/// Kleinster Abstand zur Strecke im Raum.
pub(super) fn abstand(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let sk = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let (r, u) = (d(p, a), d(b, a));
    let t = (sk(r, u) / sk(u, u).max(1e-18)).clamp(0., 1.);
    let q = [r[0] - u[0] * t, r[1] - u[1] * t, r[2] - u[2] * t];
    sk(q, q).sqrt()
}
/// Kleinster Abstand zur Strecke im Grundriss.
pub(super) fn abstand_plan(p: Pt, a: Pt, b: Pt) -> f64 {
    abstand([p.x, p.y, 0.], [a.x, a.y, 0.], [b.x, b.y, 0.])
}

/// Fasst überlappende Bereiche zusammen.
pub(super) fn vereinen(mut v: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in v {
        match out.last_mut() {
            Some(l) if a <= l.1 + 1e-6 => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}
/// Was von `a` bis `b` nicht abgedeckt ist. Reste unter 1 mm entfallen.
pub(super) fn luecken(a: f64, b: f64, belegt: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut x = a;
    for (u, v) in vereinen(belegt) {
        if u.min(b) - x > 1e-3 {
            out.push((x, u.min(b)));
        }
        x = x.max(v);
    }
    if b - x > 1e-3 {
        out.push((x, b));
    }
    out
}

/// Freie Dachkante, hinter der es abwärts geht.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rand {
    pub a: Pt,
    pub b: Pt,
    pub za: f64,
    pub zb: f64,
    pub name: &'static str,
}
impl Rand {
    pub fn plan(&self) -> f64 {
        self.a.dist(self.b)
    }
    /// Wahre Länge.
    pub fn laenge(&self) -> f64 {
        self.plan().hypot(self.zb - self.za)
    }
    /// Stelle im Abstand `t` vom Anfang, im Grundriss gemessen.
    pub fn punkt(&self, t: f64) -> Pt {
        self.a + richtung(self.a, self.b) * t
    }
    pub fn hoehe(&self, t: f64) -> f64 {
        self.za + (self.zb - self.za) * t / self.plan()
    }
    /// Anteil der Strecke, der auf diesem Rand liegt.
    pub fn anteil(&self, von: Pt, bis: Pt) -> Option<(f64, f64)> {
        let u = richtung(self.a, self.b);
        if [von, bis].iter().any(|p| cross(u, *p - self.a).abs() > TOLERANZ) {
            return None;
        }
        let (x, y) = (dot(von - self.a, u), dot(bis - self.a, u));
        let (x, y) = (x.min(y).max(0.), x.max(y).min(self.plan()));
        (y - x > 1e-3).then_some((x, y))
    }
}

fn am_ring(ring: &[Pt], p: Pt) -> bool {
    let n = ring.len();
    (0..n).any(|i| abstand_plan(p, ring[i], ring[(i + 1) % n]) <= TOLERANZ)
}

/// Sichtbare Dachflächen mit Gauben und freien Rändern.
pub(super) struct Haut {
    pub f: Vec<Flaeche>,
    pub gauben: Vec<([Pt; 4], &'static str)>,
    /// BIM-24: Dachfenster, Kamine und andere Einbauten mit Namen. Ein
    /// Dachausstieg fehlt, er ist der Zugang zum Weg.
    pub einbauten: Vec<(Vec<Pt>, String)>,
    pub rand: Vec<Rand>,
    /// Länge der Höhenversätze zwischen Dachteilen.
    pub versatz: f64,
}
impl Haut {
    pub fn neu(d: &Dach) -> R<Self> {
        let f = d.flaechen()?;
        let mut rand: Vec<Rand> = Vec::new();
        let mut versatz = 0.;
        for l in linien(&f) {
            if l.art == Linienart::Versatz {
                versatz += l.laenge();
                continue;
            }
            // `linien` fasst im Grundriss gerade Kanten zusammen, auch den Ortgang
            // über den First hinweg. Hier zählt jeder Knick in der Höhe.
            let (u, lang) = (richtung(l.a, l.b), l.a.dist(l.b));
            let n = Pt::new(u.y, -u.x) * 1e-3;
            let seite = |q: Pt| f.iter().find(|x| innen(&x.ring, q));
            let mut ts = vec![0., lang];
            for p in f.iter().flat_map(|x| &x.ring) {
                let t = dot(*p - l.a, u);
                if t > 1e-6 && t < lang - 1e-6 && cross(u, *p - l.a).abs() < 1e-6 {
                    ts.push(t);
                }
            }
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            let anfang = rand.len();
            for w in ts.windows(2) {
                let (p, q) = (l.a + u * w[0], l.a + u * w[1]);
                let m = (p + q) * 0.5;
                let flaeche = match (seite(m + n), seite(m - n)) {
                    (Some(_), Some(_)) | (None, None) => continue,
                    (Some(x), None) | (None, Some(x)) => x,
                };
                let (za, zb) = (flaeche.ebene.at(p), flaeche.ebene.at(q));
                let gerade = |r: &Rand| {
                    let g = (r.zb - r.za) / r.plan() - (zb - za) / (w[1] - w[0]);
                    r.b.dist(p) < 1e-6 && (r.zb - za).abs() < 1e-6 && g.abs() < 1e-6
                };
                if let Some(r) = rand[anfang..].last_mut().filter(|r| gerade(r)) {
                    (r.b, r.zb) = (q, zb);
                    continue;
                }
                // Am Tonnendach bleibt der Giebel auch am flachen Scheitel Ortgang.
                let gebogen = d.teile[flaeche.teil].gebogen();
                let name = match l.art {
                    _ if flaeche.neigung <= FLACH_BIS && !gebogen => "Dachrand",
                    Linienart::First => "Hohe Dachkante",
                    a => a.titel(),
                };
                rand.push(Rand { a: p, b: q, za, zb, name });
            }
        }
        let gauben = d.gauben.iter().filter_map(|g| Some((g.rahmen(d).ok()?.ecken(), g.art.titel()))).collect();
        Ok(Self { f, gauben, einbauten: Vec::new(), rand, versatz })
    }
    /// Wie [`Self::neu`], dazu die Einbauten aus dem Projekt.
    pub fn mit_einbauten(b: &crate::detail::Book, d: &Dach) -> R<Self> {
        let stoert = |x: &crate::dacheinbau::Umriss| x.art != crate::dacheinbau::Art::Dachausstieg;
        let einbauten = crate::dacheinbau::umrisse(b, &d.id).into_iter().filter(stoert);
        Ok(Self { einbauten: einbauten.map(|x| (x.ring, x.name)).collect(), ..Self::neu(d)? })
    }
    /// BIM-36: Freie Ränder als gerade Strecken im Grundriss, ohne Teilung an
    /// Knicken in der Höhe. Ein Giebel am Tonnendach ist damit ein Rand.
    pub fn gerade_raender(&self) -> Vec<(&'static str, Pt, Pt)> {
        let mut out: Vec<_> = self.rand.iter().map(|r| (r.name, r.a, r.b)).collect();
        'neu: loop {
            for i in 0..out.len() {
                for j in 0..out.len() {
                    let ((name, a, b), (weiter, c, e)) = (out[i], out[j]);
                    let u = richtung(a, b);
                    let gerade = cross(u, e - a).abs() < 1e-6 && dot(u, e - c) > 0.;
                    if i != j && name == weiter && b.dist(c) < 1e-6 && gerade {
                        out[i].2 = e;
                        out.remove(j);
                        continue 'neu;
                    }
                }
            }
            return out;
        }
    }
    /// Oberste Dachfläche an dieser Stelle, am Rand mit 1 cm Toleranz.
    pub fn flaeche_an(&self, p: Pt) -> Option<&Flaeche> {
        let hoch = |a: &&Flaeche, b: &&Flaeche| a.ebene.at(p).total_cmp(&b.ebene.at(p));
        let drin = self.f.iter().filter(|f| innen(&f.ring, p)).max_by(hoch);
        drin.or_else(|| self.f.iter().filter(|f| am_ring(&f.ring, p)).max_by(hoch))
    }
    /// Die Stelle gehört noch zu dieser Dachfläche.
    pub fn liegt_auf(&self, (teil, kante): (usize, usize), p: Pt) -> bool {
        let mut f = self.f.iter().filter(|f| (f.teil, f.kante) == (teil, kante));
        f.any(|f| innen(&f.ring, p) || am_ring(&f.ring, p))
    }
    pub fn gaube_an(&self, p: Pt) -> Option<&'static str> {
        self.gauben.iter().find(|g| innen(&g.0, p)).map(|g| g.1)
    }
    /// Stelle auf der Dachhaut im Raum.
    pub fn raum(&self, p: Pt) -> Option<[f64; 3]> {
        self.flaeche_an(p).map(|f| [p.x, p.y, f.ebene.at(p)])
    }
    /// Kleinster Abstand zum freien Dachrand.
    pub fn randabstand(&self, p: Pt) -> Option<f64> {
        let q = self.raum(p)?;
        self.rand.iter().map(|r| abstand(q, [r.a.x, r.a.y, r.za], [r.b.x, r.b.y, r.zb])).reduce(f64::min)
    }
    /// Stücke des Wegs von `p` nach `q` als (Anfang, Ende, wahre Länge je
    /// Meter im Grundriss), bis zum ersten Hindernis.
    fn lauf(&self, p: Pt, q: Pt) -> Vec<(f64, f64, f64)> {
        let d = richtung(p, q);
        let mut teile: Vec<(f64, f64, usize)> = Vec::new();
        for (i, f) in self.f.iter().enumerate() {
            teile.extend(strecken(&f.ring, p, q).into_iter().map(|(u, v)| (u, v, i)));
        }
        teile.sort_by(|a, b| a.0.total_cmp(&b.0));
        let halt = self
            .gauben
            .iter()
            .flat_map(|g| strecken(&g.0, p, q))
            .filter(|s| s.1 - s.0 > 1e-6)
            .fold(f64::MAX, |m, s| m.min(s.0));
        let mut out = Vec::new();
        let mut x = 0.;
        let mut vorher: Option<usize> = None;
        for (u, v, i) in teile {
            if v <= x + 1e-9 {
                continue;
            }
            if u > x + 1e-6 || x >= halt {
                break;
            }
            let hoehe = |k: usize| self.f[k].ebene.at(p + d * x);
            if vorher.is_some_and(|j| (hoehe(j) - hoehe(i)).abs() > TOLERANZ) {
                continue;
            }
            let g = dot(self.f[i].ebene.steigung(), d);
            out.push((x, v.min(halt), 1f64.hypot(g)));
            x = v;
            vorher = Some(i);
        }
        out
    }
    /// Wahre Länge des geraden Wegs. Ohne Ergebnis führt er nicht ganz über
    /// die Dachhaut.
    pub fn weg(&self, p: Pt, q: Pt) -> Option<f64> {
        let l = p.dist(q);
        if l < 1e-6 {
            return self.flaeche_an(p).map(|_| 0.);
        }
        let s = self.lauf(p, q);
        (s.last()?.1 >= l - 1e-6).then(|| s.iter().map(|s| (s.1 - s.0) * s.2).sum())
    }
    /// Wie weit `laenge` in dieser Richtung reicht, im Grundriss gemessen.
    pub fn reichweite(&self, p: Pt, d: Pt, laenge: f64) -> f64 {
        let mut rest = laenge;
        let mut x = 0.;
        for (u, v, k) in self.lauf(p, p + d * laenge) {
            if rest < (v - u) * k {
                return u + rest / k;
            }
            rest -= (v - u) * k;
            x = v;
        }
        x
    }
}

/// Achsenkreuz einer Dachfläche: `s` entlang der Traufe, `v` in der Dachfläche
/// bergauf, beide ab dem Rand der Fläche. `s` läuft im Plan nach rechts, an
/// senkrechten Traufen nach unten.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rahmen {
    a: Pt,
    u: Pt,
    m: Pt,
    cos: f64,
    s0: f64,
    t0: f64,
    pub breite: f64,
    /// Wahre Tiefe von der Traufe bis zur höchsten Stelle.
    pub tiefe: f64,
}
impl Rahmen {
    pub fn neu(d: &Dach, f: &[Flaeche], teil: usize, kante: usize) -> R<Self> {
        let punkte = || f.iter().filter(|x| (x.teil, x.kante) == (teil, kante)).flat_map(|x| x.ring.iter().copied());
        if punkte().next().is_none() {
            return Err("Dort ist keine Dachfläche.".into());
        }
        let (a, mut u, m) = d.teile[teil].innen_normale(kante);
        if u.x < -1e-9 || (u.x.abs() <= 1e-9 && u.y < 0.) {
            u = u * -1.;
        }
        let spanne = |r: Pt| {
            punkte().map(|p| dot(p - a, r)).fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
        };
        let ((s0, s1), (t0, t1)) = (spanne(u), spanne(m));
        let cos = d.teile[teil].neigung_von(kante).to_radians().cos();
        Ok(Self { a, u, m, cos, s0, t0, breite: s1 - s0, tiefe: (t1 - t0) / cos })
    }
    pub fn punkt(&self, s: f64, v: f64) -> Pt {
        self.a + self.u * (self.s0 + s) + self.m * (self.t0 + v * self.cos)
    }
    pub fn lokal(&self, p: Pt) -> (f64, f64) {
        let r = p - self.a;
        (dot(r, self.u) - self.s0, (dot(r, self.m) - self.t0) / self.cos)
    }
}
