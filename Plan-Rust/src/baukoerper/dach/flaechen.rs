//! Dachebenen, sichtbare Dachflächen und Dachlinien.
//!
//! Jede Traufe einer Kante spannt eine Ebene auf. Im konvexen Dachteil gilt
//! die niedrigste Ebene, zwischen Teilen die höchste. Alle Flächenstücke sind
//! konvex, weil nur mit Halbebenen geschnitten wird. Bei gleicher Höhe gewinnt
//! das zuerst genannte Teil, deckungsgleiche Ebenen erzeugen keine Linie.
use super::*;

const EPS: f64 = 1e-9;
/// Kleinere Flächenstücke sind Rechenreste.
const REST: f64 = 1e-3;

fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(crate) fn signed(p: &[Pt]) -> f64 {
    let n = p.len();
    (0..n).map(|i| cross(p[i], p[(i + 1) % n])).sum::<f64>() * 0.5
}
pub(crate) fn ccw(mut p: Vec<Pt>) -> Vec<Pt> {
    if signed(&p) < 0. {
        p.reverse()
    }
    p
}
/// Entfernt doppelte und gerade durchlaufende Punkte.
pub(crate) fn bereinigen(mut p: Vec<Pt>, tol: f64) -> Vec<Pt> {
    loop {
        let n = p.len();
        if n < 3 {
            return p;
        }
        let mut weg = None;
        for i in 0..n {
            let a = p[(i + n - 1) % n];
            let b = p[i];
            let c = p[(i + 1) % n];
            if a.dist(b) < tol || cross(b - a, c - b).abs() < tol * a.dist(c).max(tol) {
                weg = Some(i);
                break;
            }
        }
        match weg {
            Some(i) => {
                p.remove(i);
            }
            None => return p,
        }
    }
}
pub(crate) fn konvex(p: &[Pt]) -> bool {
    let n = p.len();
    let s = signed(p).signum();
    (0..n).all(|i| {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        cross(b - a, c - b) * s >= -1e-9 * a.dist(b) * b.dist(c)
    })
}
pub(crate) fn innen(p: &[Pt], q: Pt) -> bool {
    let mut yes = false;
    let n = p.len();
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        if (a.y > q.y) != (b.y > q.y) && a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y) > q.x {
            yes = !yes
        }
    }
    yes
}
/// BIM-24: Liegt `form` ganz im Umriss? Kanten auf dem Rand zählen dazu.
pub(crate) fn umschliesst(ring: &[Pt], form: &[Pt]) -> bool {
    (0..form.len()).all(|i| {
        let (a, b) = (form[i], form[(i + 1) % form.len()]);
        matches!(crate::platte::strecken(ring, a, b)[..], [(u, v)] if u < 1e-7 && v > a.dist(b) - 1e-7)
    })
}

/// Lineare Funktion a·x + b·y + c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ebene {
    pub gx: f64,
    pub gy: f64,
    pub c: f64,
}
impl Ebene {
    pub fn at(self, p: Pt) -> f64 {
        self.gx * p.x + self.gy * p.y + self.c
    }
    pub(super) fn minus(self, o: Self, t: f64) -> Self {
        Self {
            gx: self.gx - o.gx,
            gy: self.gy - o.gy,
            c: self.c - o.c - t,
        }
    }
    fn gleich(self, o: Self) -> bool {
        (self.gx - o.gx).abs() < 1e-7 && (self.gy - o.gy).abs() < 1e-7 && (self.c - o.c).abs() < 1e-6
    }
    /// Waagerechte Richtung des stärksten Anstiegs.
    pub fn steigung(self) -> Pt {
        Pt::new(self.gx, self.gy)
    }
}
/// Behält den Teil mit f(p) ≤ 0.
pub(crate) fn clip(p: &[Pt], f: Ebene) -> Vec<Pt> {
    let n = p.len();
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let (fa, fb) = (f.at(a), f.at(b));
        if fa <= 0. {
            out.push(a)
        }
        if (fa < 0. && fb > 0.) || (fa > 0. && fb < 0.) {
            out.push(a + (b - a) * (fa / (fa - fb)));
        }
    }
    let out = bereinigen(out, 1e-10);
    if out.len() < 3 || signed(&out).abs() < 1e-12 {
        Vec::new()
    } else {
        out
    }
}
/// Konvexes Stück ohne den konvexen Bereich aller `f ≤ 0`.
fn ohne(p: Vec<Pt>, bereich: &[Ebene]) -> Vec<Vec<Pt>> {
    // Berührt der Bereich die Fläche nicht, bleibt sie ganz. Sonst entstünde
    // eine Teilung entlang seiner verlängerten Kanten.
    let gemeinsam = bereich.iter().fold(p.clone(), |r, f| if r.is_empty() { r } else { clip(&r, *f) });
    if signed(&gemeinsam).abs() <= REST {
        return vec![p];
    }
    let mut out = Vec::new();
    let mut rest = p;
    for f in bereich {
        let aussen = clip(&rest, Ebene { gx: -f.gx, gy: -f.gy, c: -f.c });
        if signed(&aussen).abs() > REST {
            out.push(aussen)
        }
        rest = clip(&rest, *f);
        if rest.is_empty() {
            break;
        }
    }
    out
}
/// Halbebenen der konvexen Fläche, innen ist f ≤ 0.
pub(super) fn halbebenen(ring: &[Pt]) -> Vec<Ebene> {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            // Innen links bei Umlauf gegen den Uhrzeigersinn: cross(b-a, p-a) ≥ 0.
            let u = b - a;
            Ebene { gx: u.y, gy: -u.x, c: -(u.y * a.x - u.x * a.y) }
        })
        .collect()
}

impl Teil {
    /// Anfang der Umrisskante unter der Dachebene `k`, Richtung und Normale
    /// ins Dach.
    pub(crate) fn umrisskante(&self, k: usize) -> (Pt, Pt, Pt) {
        let n = self.ring.len();
        let (a, b) = (self.ring[k % n], self.ring[(k + 1) % n]);
        let u = (b - a) * (1. / a.dist(b));
        (a, u, Pt::new(-u.y, u.x))
    }
    /// Wie [`Self::umrisskante`], aber ab der Linie, an der die Ebene beginnt.
    /// Über der Traufe ist das die Umrisskante, sonst die Knicklinie.
    pub(crate) fn innen_normale(&self, k: usize) -> (Pt, Pt, Pt) {
        let (a, u, m) = self.umrisskante(k);
        (a + m * self.beginn(k).0, u, m)
    }
    /// Dachebene der Traufkante `k`. Höhe über dem Bezugsgeschoss.
    pub(crate) fn ebene(&self, k: usize, traufe: f64) -> Ebene {
        let (a, _, m) = self.innen_normale(k);
        let (_, z, s) = self.beginn(k);
        Ebene { gx: s * m.x, gy: s * m.y, c: traufe + z - s * dot(a, m) }
    }
    /// Umriss mit Überstand. Innere Anschlusskanten bleiben stehen.
    pub(crate) fn aussen(&self, ueberstand: f64) -> R<Vec<Pt>> {
        let d: Vec<f64> = self
            .ring
            .iter()
            .enumerate()
            .map(|(k, _)| self.ueberstand(k, ueberstand))
            .collect();
        super::umriss::versatz(&self.ring, &d)
            .map(ccw)
            .map_err(|_| "Der Dachüberstand ist für diesen Umriss zu groß.".into())
    }
}

/// Sichtbares, ebenes Dachflächenstück.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Flaeche {
    pub teil: usize,
    pub kante: usize,
    pub ebene: Ebene,
    pub neigung: f64,
    /// Gegen den Uhrzeigersinn, in Grundrisskoordinaten.
    pub ring: Vec<Pt>,
}
impl Flaeche {
    pub fn grundflaeche(&self) -> f64 {
        signed(&self.ring).abs()
    }
    pub fn dachflaeche(&self) -> f64 {
        self.grundflaeche() / self.neigung.to_radians().cos()
    }
    /// Kante mit der niedrigsten Mitte, also die Traufe des Stücks.
    pub fn tiefste_kante(&self) -> (Pt, Pt) {
        let n = self.ring.len();
        (0..n)
            .map(|i| (self.ring[i], self.ring[(i + 1) % n]))
            .min_by(|x, y| {
                let h = |(a, b): (Pt, Pt)| self.ebene.at((a + b) * 0.5) - 1e-3 * a.dist(b);
                h(*x).total_cmp(&h(*y))
            })
            .unwrap()
    }
}

impl Dach {
    /// Alle sichtbaren Flächenstücke in fester Reihenfolge.
    pub(crate) fn flaechen(&self) -> R<Vec<Flaeche>> {
        let mut teile = Vec::new();
        for (i, t) in self.teile.iter().enumerate() {
            let ext = t.aussen(self.randmass()).map_err(|e| format!("Dachteil {} · {e}", i + 1))?;
            let ebenen: Vec<(usize, Ebene)> =
                t.dachkanten().into_iter().map(|k| (k, t.ebene(k, self.traufe))).collect();
            teile.push((ext, ebenen));
        }
        let mut out = Vec::new();
        for (i, (ext, ebenen)) in teile.iter().enumerate() {
            for &(k, e) in ebenen {
                let mut stuecke = vec![ext.clone()];
                // Innerhalb des Teils gilt die niedrigste Ebene.
                for &(j, f) in ebenen {
                    if j != k {
                        stuecke = stuecke.iter().map(|p| clip(p, e.minus(f, 0.))).filter(|p| !p.is_empty()).collect();
                    }
                }
                // Zwischen den Teilen gilt die höchste Ebene. Bei
                // deckungsgleicher Ebene gewinnt das zuerst genannte Teil.
                'teile: for (o, (ext_o, ebenen_o)) in teile.iter().enumerate() {
                    if o == i {
                        continue;
                    }
                    let mut bereich = halbebenen(ext_o);
                    for (_, f) in ebenen_o {
                        if e.gleich(*f) {
                            if o > i {
                                continue 'teile;
                            }
                        } else {
                            bereich.push(e.minus(*f, 0.));
                        }
                    }
                    stuecke = stuecke.into_iter().flat_map(|p| ohne(p, &bereich)).collect();
                }
                for ring in stuecke {
                    let ring = bereinigen(ccw(ring), 1e-7);
                    if ring.len() >= 3 && signed(&ring).abs() > REST {
                        out.push(Flaeche { teil: i, kante: k, ebene: e, neigung: self.teile[i].neigung_von(k), ring });
                    }
                }
            }
        }
        if out.is_empty() {
            return Err("Das Dach hat keine sichtbare Fläche.".into());
        }
        Ok(out)
    }
}

/// Höhe der Dachoberfläche über dem Bezugsgeschoss.
pub(crate) fn hoehe(f: &[Flaeche], p: Pt) -> Option<f64> {
    let hoechste = |liegt: &dyn Fn(&[Pt]) -> bool| f.iter().filter(|x| liegt(&x.ring)).map(|x| x.ebene.at(p)).reduce(f64::max);
    // Auf einer gemeinsamen Kante liegt der Punkt durch Rundung mitunter in keiner Fläche.
    let am_rand = |r: &[Pt]| (0..r.len()).any(|i| super::werkzeug::abstand(p, r[i], r[(i + 1) % r.len()]) < 1e-6);
    hoechste(&|r| innen(r, p)).or_else(|| hoechste(&am_rand))
}

/// Schnitt durch die Dachflächen: (x0, z0, x1, z1) entlang a → b.
pub(crate) fn schnitt(f: &[Flaeche], a: Pt, b: Pt) -> Vec<(f64, f64, f64, f64)> {
    let len = a.dist(b);
    if len < EPS {
        return Vec::new();
    }
    let d = (b - a) * (1. / len);
    let mut out: Vec<_> = f
        .iter()
        .flat_map(|x| {
            crate::platte::strecken(&x.ring, a, b)
                .into_iter()
                .map(move |(u, v)| (u, x.ebene.at(a + d * u), v, x.ebene.at(a + d * v)))
        })
        .filter(|s| s.2 - s.0 > 1e-6)
        .collect();
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Art {
    Traufe,
    Ortgang,
    First,
    Grat,
    Kehle,
    /// Höhenversatz zwischen zwei Dachteilen.
    Versatz,
    /// BIM-36: waagerechte Linie zwischen einer steilen und einer flacheren
    /// Fläche, die weiter steigt.
    Knick,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Traufe => "Traufe",
            Self::Ortgang => "Ortgang",
            Self::First => "First",
            Self::Grat => "Grat",
            Self::Kehle => "Kehle",
            Self::Versatz => "Versatz",
            Self::Knick => "Knick",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Linie {
    pub a: Pt,
    pub b: Pt,
    pub za: f64,
    pub zb: f64,
    pub art: Art,
}
impl Linie {
    pub fn laenge(&self) -> f64 {
        (self.a.dist(self.b).powi(2) + (self.zb - self.za).powi(2)).sqrt()
    }
}

fn auf_strecke(p: Pt, a: Pt, b: Pt) -> Option<f64> {
    let l = a.dist(b);
    let u = (b - a) * (1. / l);
    let t = dot(p - a, u);
    (t > 1e-6 && t < l - 1e-6 && cross(u, p - a).abs() < 1e-6).then_some(t / l)
}

/// Dachlinien mit Art. Gemeinsame Kanten erscheinen einmal.
pub(crate) fn linien(f: &[Flaeche]) -> Vec<Linie> {
    let mut out: Vec<Linie> = Vec::new();
    for (i, x) in f.iter().enumerate() {
        let n = x.ring.len();
        for e in 0..n {
            let (a, b) = (x.ring[e], x.ring[(e + 1) % n]);
            let l = a.dist(b);
            if l < 1e-6 {
                continue;
            }
            let mut ts = vec![0., 1.];
            for y in f {
                for &p in &y.ring {
                    if let Some(t) = auf_strecke(p, a, b) {
                        ts.push(t)
                    }
                }
            }
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|u, v| (*u - *v).abs() < 1e-9);
            let u = (b - a) * (1. / l);
            let nrm = Pt::new(u.y, -u.x); // aussen bei Umlauf gegen den Uhrzeigersinn
            for w in ts.windows(2) {
                let (p, q) = (a + (b - a) * w[0], a + (b - a) * w[1]);
                let m = (p + q) * 0.5;
                let probe = m + nrm * 1e-4;
                let nachbar = f.iter().enumerate().find(|(j, y)| *j != i && innen(&y.ring, probe));
                let art = match nachbar {
                    None => {
                        if (x.ebene.at(p) - x.ebene.at(q)).abs() > 1e-6 {
                            Art::Ortgang
                        } else if x.ebene.at(m - nrm * 0.1) > x.ebene.at(m) {
                            Art::Traufe
                        } else {
                            // Hohe Kante eines Pult- oder Flachdachs.
                            Art::First
                        }
                    }
                    Some((j, y)) => {
                        if j < i || y.ebene.gleich(x.ebene) {
                            continue;
                        }
                        if (y.ebene.at(m) - x.ebene.at(m)).abs() > 1e-4 {
                            Art::Versatz
                        } else {
                            let z = x.ebene.at(m);
                            let innen_z = x.ebene.at(m - nrm * 0.1);
                            let aussen_z = y.ebene.at(m + nrm * 0.1);
                            if 2. * z > innen_z + aussen_z + 1e-9 {
                                if (x.ebene.at(p) - x.ebene.at(q)).abs() < 1e-6 {
                                    if innen_z.max(aussen_z) <= z + 1e-9 {
                                        Art::First
                                    } else if (x.neigung - y.neigung).abs() < super::formen::KNICKWINKEL - 1e-6 {
                                        // Zwei Streifen eines Bogens.
                                        continue;
                                    } else {
                                        Art::Knick
                                    }
                                } else {
                                    Art::Grat
                                }
                            } else {
                                Art::Kehle
                            }
                        }
                    }
                };
                out.push(Linie { a: p, b: q, za: x.ebene.at(p), zb: x.ebene.at(q), art });
            }
        }
    }
    zusammenfassen(out)
}

/// Fügt gerade fortlaufende Linien gleicher Art und Steigung zusammen. Über
/// First und Walmspitze hinweg bleiben zwei Linien, sonst ginge mit der Höhe
/// am Knick auch die wahre Länge verloren.
fn zusammenfassen(mut l: Vec<Linie>) -> Vec<Linie> {
    'neu: loop {
        for i in 0..l.len() {
            for j in 0..l.len() {
                if i == j || l[i].art != l[j].art {
                    continue;
                }
                let (x, y) = (l[i], l[j]);
                let (x, y) = if x.b.dist(y.a) < 1e-7 {
                    (x, y)
                } else if x.b.dist(y.b) < 1e-7 {
                    (x, Linie { a: y.b, b: y.a, za: y.zb, zb: y.za, art: y.art })
                } else {
                    continue;
                };
                let u = x.b - x.a;
                let v = y.b - y.a;
                if cross(u, v).abs() > 1e-9 * u.dist(Pt::default()) * v.dist(Pt::default()) || dot(u, v) <= 0. {
                    continue;
                }
                let steigung = |l: Linie| (l.zb - l.za) / l.a.dist(l.b);
                if (steigung(x) - steigung(y)).abs() > 1e-6 {
                    continue;
                }
                // Zwischen zwei Sheds springt der Ortgang in der Höhe.
                if (x.zb - y.za).abs() > 1e-6 {
                    continue;
                }
                let neu = Linie { a: x.a, b: y.b, za: x.za, zb: y.zb, art: x.art };
                let (hi, lo) = (i.max(j), i.min(j));
                l.remove(hi);
                l.remove(lo);
                l.push(neu);
                continue 'neu;
            }
        }
        return l;
    }
}

/// Summe der Linienlängen je Art (wahre Länge im Raum).
pub(crate) fn laengen(l: &[Linie]) -> Vec<(Art, f64)> {
    let mut m = std::collections::BTreeMap::new();
    for x in l {
        *m.entry(x.art).or_insert(0.) += x.laenge();
    }
    m.into_iter().collect()
}
