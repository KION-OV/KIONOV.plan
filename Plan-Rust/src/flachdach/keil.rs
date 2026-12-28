//! Gefälleflächen der Dämmung.
//!
//! Um jeden Ablauf steigen vier Ebenen mit dem eingegebenen Gefälle an, zwei
//! längs und zwei quer zur längsten Dachkante. Im Bereich eines Ablaufs gilt die
//! höchste dieser Ebenen, zwischen den Abläufen die niedrigste Dicke. So hat jede
//! Fläche genau das eingegebene Gefälle. Kehlen liegen unter 45° und haben den
//! 1/√2-fachen Wert, Hochlinien liegen zwischen den Abläufen.
use super::*;
use crate::baukoerper::dach::wand::konvexe;
use crate::baukoerper::dach::werkzeug::abstand;
use crate::baukoerper::dach::{ccw, clip, innen, linien, signed, Ebene, Flaeche, Form as Dachform, Linie, Linienart};

/// Kleinere Flächenstücke in m² sind Rechenreste.
const REST: f64 = 1e-3;
/// So nah liegen gemeinsame Punkte in Metern beisammen.
const NAH: f64 = 1e-6;

/// Schicht mit Name und Dicke in Metern.
pub(crate) type Lage = (&'static str, f64);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Keil {
    /// `teil` ist der Ablauf, `kante` eine seiner vier Richtungen. Die Ebene
    /// gibt die Dicke der Dämmung in Metern an.
    pub flaechen: Vec<Flaeche>,
    /// Hoch- und Kehllinien im Inneren.
    pub linien: Vec<Linie>,
    /// Dachrand als Strecken mit der Fläche, die daran liegt.
    pub rand: Vec<(usize, Pt, Pt)>,
    /// Randstrecken, an denen Wasser stehen bleibt.
    pub stau: Vec<(Pt, Pt)>,
    pub grund: f64,
    pub volumen: f64,
    pub kleinste: f64,
    pub groesste: f64,
    /// Größte Dicke am Dachrand.
    pub am_rand: f64,
    /// Name der ersetzten Dämmschicht.
    pub daemmung: &'static str,
    /// Schichten unter der Dämmung, von unten nach oben.
    pub unter: Vec<Lage>,
    /// Schichten über der Dämmung, von unten nach oben.
    pub ueber: Vec<Lage>,
    /// Dicke über der Dämmung bis zur Oberkante der Abdichtung.
    pub haut: f64,
    /// Unterseite des Aufbaus über dem Bezugsgeschoss.
    pub sohle: f64,
}

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn minus(a: Ebene, b: Ebene) -> Ebene {
    Ebene { gx: a.gx - b.gx, gy: a.gy - b.gy, c: a.c - b.c }
}
fn gleich(a: Ebene, b: Ebene) -> bool {
    let d = minus(a, b);
    d.gx.abs() < 1e-9 && d.gy.abs() < 1e-9 && d.c.abs() < 1e-7
}
/// Fläche und Inhalt einer linearen Funktion über einem konvexen Ring.
pub(super) fn inhalt(ring: &[Pt], e: Ebene) -> (f64, f64) {
    let (mut flaeche, mut summe) = (0., 0.);
    for i in 2..ring.len() {
        let (a, b, c) = (ring[0], ring[i - 1], ring[i]);
        let f = cross(b - a, c - a).abs() * 0.5;
        flaeche += f;
        summe += f * (e.at(a) + e.at(b) + e.at(c)) / 3.;
    }
    (flaeche, summe)
}
/// Konvexes Stück ohne den Bereich, in dem alle `f ≤ 0` sind.
fn ohne(p: Vec<Pt>, bereich: &[Ebene]) -> Vec<Vec<Pt>> {
    let gemeinsam = bereich.iter().fold(p.clone(), |r, f| clip(&r, *f));
    if signed(&gemeinsam).abs() <= REST {
        return vec![p];
    }
    let (mut out, mut rest) = (Vec::new(), p);
    for f in bereich {
        let aussen = clip(&rest, Ebene { gx: -f.gx, gy: -f.gy, c: -f.c });
        if signed(&aussen).abs() > REST {
            out.push(aussen);
        }
        rest = clip(&rest, *f);
    }
    out
}
/// Ring ohne doppelte und auf einer Geraden liegende Punkte.
fn geglaettet(mut p: Vec<Pt>) -> Vec<Pt> {
    let mut i = 0;
    while i < p.len() && p.len() > 2 {
        let n = p.len();
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        if a.dist(b) < 1e-7 || cross(b - a, c - b).abs() < 1e-8 * a.dist(c).max(1e-8) {
            p.remove(i);
            i = i.saturating_sub(1);
        } else {
            i += 1;
        }
    }
    p
}
/// Lage von `p` auf der Strecke a → b in Metern, wenn er dazwischen liegt.
fn auf_strecke(p: Pt, a: Pt, b: Pt) -> Option<f64> {
    let l = a.dist(b);
    let u = (b - a) * (1. / l);
    let t = dot(p - a, u);
    (t > NAH && t < l - NAH && cross(u, p - a).abs() < NAH).then_some(t)
}
/// Linie, an jedem Gefälleknick geteilt. Durch einen Ablauf laufen oft zwei
/// Kehlen geradlinig weiter, jede fällt aber für sich zu ihm hin.
fn am_knick_geteilt(l: Linie, f: &[Flaeche]) -> Vec<Linie> {
    let ecken = f.iter().flat_map(|y| y.ring.iter().map(|&p| (p, y.ebene.at(p))));
    let mut p: Vec<(f64, Pt, f64)> = ecken.filter_map(|(p, z)| auf_strecke(p, l.a, l.b).map(|t| (t, p, z))).collect();
    p.extend([(0., l.a, l.za), (l.a.dist(l.b), l.b, l.zb)]);
    p.sort_by(|x, y| x.0.total_cmp(&y.0));
    p.dedup_by(|x, y| (x.0 - y.0).abs() < NAH);
    let mut out: Vec<(f64, Linie)> = Vec::new();
    for w in p.windows(2) {
        let steigung = (w[1].2 - w[0].2) / (w[1].0 - w[0].0);
        match out.last_mut() {
            Some((s, l)) if (*s - steigung).abs() < 1e-6 => (l.b, l.zb) = (w[1].1, w[1].2),
            _ => out.push((steigung, Linie { a: w[0].1, b: w[1].1, za: w[0].2, zb: w[1].2, art: l.art })),
        }
    }
    out.into_iter().map(|x| x.1).collect()
}
fn kanten(ring: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()]))
}

/// Außenkanten aller Flächen, an den Ecken der Nachbarn geteilt.
fn aussenrand(f: &[Flaeche]) -> Vec<(usize, Pt, Pt)> {
    let mut out = Vec::new();
    for (i, x) in f.iter().enumerate() {
        for (a, b) in kanten(&x.ring) {
            let l = a.dist(b);
            if l < NAH {
                continue;
            }
            let mut t = vec![0., l];
            t.extend(f.iter().flat_map(|y| &y.ring).filter_map(|&p| auf_strecke(p, a, b)));
            t.sort_by(f64::total_cmp);
            t.dedup_by(|x, y| (*x - *y).abs() < NAH);
            let u = (b - a) * (1. / l);
            let aussen = Pt::new(u.y, -u.x);
            for w in t.windows(2) {
                let mitte = a + u * ((w[0] + w[1]) * 0.5) + aussen * 1e-4;
                if !f.iter().any(|y| innen(&y.ring, mitte)) {
                    out.push((i, a + u * w[0], a + u * w[1]));
                }
            }
        }
    }
    out
}

impl Keil {
    /// Ohne Abzug der Dacheinbauten, siehe [`luecken::Netto`].
    #[cfg(test)]
    pub fn mittlere(&self) -> f64 {
        self.volumen / self.grund
    }
    /// Unterseite der Dämmung über dem Bezugsgeschoss.
    pub fn unten(&self) -> f64 {
        self.sohle + self.unter.iter().map(|l| l.1).sum::<f64>()
    }
    /// Gesamte Dicke der Schichten über der Dämmung.
    pub fn deckung(&self) -> f64 {
        self.ueber.iter().map(|l| l.1).sum()
    }
    /// Oberkante der Abdichtung über dem Bezugsgeschoss bei dieser Dämmdicke.
    pub fn abdichtung(&self, dicke: f64) -> f64 {
        self.unten() + dicke + self.haut
    }
    /// Fläche an einer Stelle und ihr Abstand. Innerhalb des Dachs ist er null.
    pub fn bei(&self, p: Pt) -> (usize, f64) {
        if let Some(i) = self.flaechen.iter().position(|f| innen(&f.ring, p)) {
            return (i, 0.);
        }
        let weit = |f: &Flaeche| kanten(&f.ring).map(|(a, b)| abstand(p, a, b)).fold(f64::INFINITY, f64::min);
        let naechste = self.flaechen.iter().map(weit).enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
        naechste.unwrap_or((0, f64::INFINITY))
    }
    /// Dicke der Dämmung an einer Stelle in Metern.
    #[cfg(test)]
    pub fn dicke(&self, p: Pt) -> Option<f64> {
        let (i, weit) = self.bei(p);
        (weit < 0.01).then(|| self.flaechen[i].ebene.at(p))
    }
    /// Nächster Punkt auf dem Dachrand, die Richtung nach außen und der Abstand.
    pub fn am_dachrand(&self, p: Pt) -> Option<(Pt, Pt, f64)> {
        let fuss = |&(_, a, b): &(usize, Pt, Pt)| {
            let l = a.dist(b);
            let u = (b - a) * (1. / l);
            let q = a + u * dot(p - a, u).clamp(0., l);
            (q, Pt::new(u.y, -u.x), p.dist(q))
        };
        self.rand.iter().map(fuss).min_by(|a, b| a.2.total_cmp(&b.2))
    }
    /// Grundfläche, die zu einem Ablauf fällt.
    pub fn einzug(&self, ablauf: usize) -> f64 {
        self.flaechen.iter().filter(|f| f.teil == ablauf).map(Flaeche::grundflaeche).sum()
    }
    /// Niedrigste Stelle der gemeinsamen Grenze zweier Einzugsflächen.
    pub fn sattel(&self, a: usize, b: usize) -> Option<f64> {
        let von = |k: usize| self.flaechen.iter().filter(move |f| f.teil == k);
        let mut tief: Option<f64> = None;
        for x in von(a) {
            for (p, q) in kanten(&x.ring) {
                let l = p.dist(q);
                if l < NAH {
                    continue;
                }
                let u = (q - p) * (1. / l);
                for (r, s) in von(b).flat_map(|y| kanten(&y.ring)) {
                    if cross(u, r - p).abs() > 1e-5 || cross(u, s - p).abs() > 1e-5 {
                        continue;
                    }
                    let (t0, t1) = (dot(r - p, u), dot(s - p, u));
                    let (lo, hi) = (t0.min(t1).max(0.), t0.max(t1).min(l));
                    if hi - lo > 1e-4 {
                        let z = x.ebene.at(p + u * lo).min(x.ebene.at(p + u * hi));
                        tief = Some(tief.map_or(z, |t| t.min(z)));
                    }
                }
            }
        }
        tief
    }
    /// Kein Weg führt von hier weiter nach unten.
    fn tiefpunkt(&self, q: Pt) -> bool {
        self.flaechen
            .iter()
            .filter(|f| innen(&f.ring, q) || kanten(&f.ring).any(|(a, b)| abstand(q, a, b) < 1e-5))
            .all(|f| f.ring.iter().all(|&p| f.ebene.at(p) > f.ebene.at(q) - 1e-7))
    }
    /// Randstrecken, gegen die das Gefälle läuft und von denen das Wasser
    /// auch am Rand entlang nicht weiterkommt.
    fn staustellen(&self) -> Vec<(Pt, Pt)> {
        let mut out = Vec::new();
        for &(i, a, b) in &self.rand {
            let g = self.flaechen[i].ebene.steigung();
            let u = (b - a) * (1. / a.dist(b));
            let betrag = g.dist(Pt::default());
            if dot(g, Pt::new(u.y, -u.x)) > -1e-3 * betrag {
                continue;
            }
            let laengs = dot(g, u);
            let tief = if laengs > 0. { a } else { b };
            if laengs.abs() < 0.1 * betrag || self.tiefpunkt(tief) {
                out.push((a, b));
            }
        }
        out
    }
}

pub(super) fn rechnen(d: &Dach, g: &Flachdach) -> R<Keil> {
    g.pruefe()?;
    let typ = d.dachtyp();
    if !typ.flach || d.teile.iter().any(|t| t.form() != Dachform::Flach) {
        return Err(format!("{} ist kein Flachdach. Eine Gefälledämmung gibt es bis 5° Dachneigung mit flachem Dachaufbau.", d.name));
    }
    if !d.gauben.is_empty() {
        return Err(format!("{} hat Gauben. Die Gefälledämmung braucht eine freie Dachfläche.", d.name));
    }
    let schichten = typ.schichten;
    let ort = |teil: &str| schichten.iter().position(|s| s.0.to_lowercase().contains(teil));
    let (Some(ix), Some(haut)) = (ort("dämmung"), ort("abdichtung").filter(|h| Some(*h) < ort("dämmung"))) else {
        return Err(format!("Der Dachtyp „{}“ hat keine Dämmung unter einer Abdichtung.", typ.name));
    };
    if d.ablaeufe.is_empty() {
        return Err(format!("{} hat noch keinen Ablauf. Zuerst einen Ablauf setzen, er ist der Tiefpunkt.", d.name));
    }
    let grund: Vec<Vec<Pt>> = d.flaechen()?.iter().flat_map(|f| konvexe(&f.ring)).collect();
    let soll: f64 = grund.iter().map(|p| signed(p).abs()).sum();
    for (i, a) in d.ablaeufe.iter().enumerate() {
        let nah = |p: &Vec<Pt>| innen(p, a.ort) || kanten(p).any(|(x, y)| abstand(a.ort, x, y) < 0.01);
        if !grund.iter().any(nah) {
            return Err(format!("{} liegt außerhalb der Dachfläche. Den Ablauf versetzen.", a.name));
        }
        if let Some(b) = d.ablaeufe[..i].iter().find(|b| b.ort.dist(a.ort) < 0.05) {
            return Err(format!("{} und {} liegen an derselben Stelle.", b.name, a.name));
        }
    }

    // Achsen des Gefälles entlang der längsten Dachkante.
    let mut laengste = (Pt::new(1., 0.), 0.);
    for (a, b) in kanten(&d.umriss) {
        let l = a.dist(b);
        if l > laengste.1 + 1e-6 {
            laengste = ((b - a) * (1. / l), l);
        }
    }
    let u = laengste.0;
    let n = Pt::new(-u.y, u.x);
    let (s, t) = (g.gefaelle / 100., g.mindestdicke / 1000.);
    let ebenen: Vec<[Ebene; 4]> = d
        .ablaeufe
        .iter()
        .map(|a| [u, u * -1., n, n * -1.].map(|r| Ebene { gx: s * r.x, gy: s * r.y, c: t - s * dot(r, a.ort) }))
        .collect();

    let mut flaechen = Vec::new();
    for (k, eigene) in ebenen.iter().enumerate() {
        for (i, &e) in eigene.iter().enumerate() {
            let mut stuecke: Vec<Vec<Pt>> = grund
                .iter()
                .map(|p| eigene.iter().filter(|f| !gleich(**f, e)).fold(p.clone(), |p, f| clip(&p, minus(*f, e))))
                .filter(|p| p.len() > 2)
                .collect();
            for (m, andere) in ebenen.iter().enumerate().filter(|(m, _)| *m != k) {
                // Dort ist die Dämmung zum anderen Ablauf hin dünner.
                let mut bereich: Vec<Ebene> = andere.iter().filter(|f| !gleich(**f, e)).map(|f| minus(*f, e)).collect();
                if bereich.len() < andere.len() {
                    // Dieselbe Ebene für beide Abläufe: Der nähere bekommt sie.
                    let (x, y) = (d.ablaeufe[k].ort, d.ablaeufe[m].ort);
                    bereich.push(Ebene { gx: 2. * (x.x - y.x), gy: 2. * (x.y - y.y), c: dot(y, y) - dot(x, x) });
                }
                stuecke = stuecke.into_iter().flat_map(|p| ohne(p, &bereich)).collect();
            }
            for ring in stuecke {
                let ring = geglaettet(ccw(ring));
                if ring.len() > 2 && signed(&ring).abs() > REST {
                    flaechen.push(Flaeche { teil: k, kante: i, ebene: e, neigung: s.atan().to_degrees(), ring });
                }
            }
        }
    }
    let (mut flaeche, mut volumen) = (0., 0.);
    for f in &flaechen {
        let (a, v) = inhalt(&f.ring, f.ebene);
        flaeche += a;
        volumen += v;
    }
    if (flaeche - soll).abs() > 0.02 + 1e-3 * soll {
        return Err("Die Gefälleflächen lassen sich für diesen Umriss nicht bilden. Abläufe versetzen.".into());
    }
    let dicken = || flaechen.iter().flat_map(|f| f.ring.iter().map(|&p| f.ebene.at(p)));
    let (kleinste, groesste) = (dicken().fold(f64::INFINITY, f64::min), dicken().fold(0., f64::max));
    let rand = aussenrand(&flaechen);
    let am_rand = rand.iter().flat_map(|&(i, a, b)| [flaechen[i].ebene.at(a), flaechen[i].ebene.at(b)]).fold(0., f64::max);
    let innenlinie = |l: &Linie| {
        let m = (l.a + l.b) * 0.5;
        matches!(l.art, Linienart::First | Linienart::Grat | Linienart::Kehle) && !rand.iter().any(|r| abstand(m, r.1, r.2) < 1e-4)
    };
    let linien: Vec<Linie> = linien(&flaechen).into_iter().flat_map(|l| am_knick_geteilt(l, &flaechen)).filter(innenlinie).collect();
    let lagen = |l: &'static [(&'static str, f64)]| l.iter().rev().map(|s| (s.0, s.1 / 1000.)).collect::<Vec<Lage>>();
    let mut keil = Keil {
        linien,
        rand,
        stau: Vec::new(),
        grund: flaeche,
        volumen,
        kleinste,
        groesste,
        am_rand,
        daemmung: schichten[ix].0,
        unter: lagen(&schichten[ix + 1..]),
        ueber: lagen(&schichten[..ix]),
        haut: schichten[haut..ix].iter().map(|s| s.1).sum::<f64>() / 1000.,
        sohle: d.traufe - Dach::aufbauhoehe(typ, d.neigung()),
        flaechen,
    };
    keil.stau = keil.staustellen();
    Ok(keil)
}
