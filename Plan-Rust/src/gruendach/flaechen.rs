//! Zerlegung der Dachfläche in begrünte Felder, Kiesstreifen, Durchdringungen
//! und übrige Dachfläche.
//!
//! Alle Stücke sind konvex und überdecken das Dach genau einmal:
//! 1. Durchdringungen, Dacheinbauten, Gauben und Wartungswege werden
//!    ausgeschnitten.
//! 2. Flächen mit eigenem Umriss nehmen ihren Teil, danach die Fläche für das
//!    übrige Dach den Rest.
//! 3. Was davon in einem freizuhaltenden Streifen liegt, wird Kies.
use super::*;
use crate::baukoerper::dach::wand::{konvexe, ohne, und};
use crate::baukoerper::dach::{ccw, innen, linien, signed, Flaeche, Gaube, Linie};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Bereich {
    /// Index in `Gruendach::felder`.
    Feld(usize),
    Kies,
    Durchdringung,
    Gaube,
    /// Wartungsweg oder Freiraum um einen Anschlagpunkt.
    Weg,
    Rest,
}

/// Belegte Stelle aus einem anderen Fachteil. Sie bleibt ohne Begrünung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fremd {
    pub name: String,
    /// Konvex, im Grundriss.
    pub ring: Vec<Pt>,
    /// Ein Dacheinbau bekommt den Streifen um Durchdringungen, ein
    /// Wartungsweg oder Freiraum nicht.
    pub einbau: bool,
}

/// Konvexes Stück einer Dachfläche.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stueck {
    /// Index in `Aufteilung::dach`.
    pub flaeche: usize,
    pub bereich: Bereich,
    /// Gegen den Uhrzeigersinn, in Grundrisskoordinaten.
    pub ring: Vec<Pt>,
}

/// Eine Schubschwelle entlang einer Höhenlinie der Dachfläche.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Schwelle {
    pub flaeche: usize,
    pub a: Pt,
    pub b: Pt,
    /// Waagerechte Richtung bergauf.
    pub auf: Pt,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Aufteilung {
    pub dach: Vec<Flaeche>,
    pub fremd: Vec<Fremd>,
    pub stuecke: Vec<Stueck>,
}

/// Schneidet jedes Stück mit einem konvexen Bereich: innen und außen.
fn teile(stuecke: Vec<(usize, Vec<Pt>)>, zone: &[Pt]) -> [Vec<(usize, Vec<Pt>)>; 2] {
    let (mut drin, mut aussen) = (Vec::new(), Vec::new());
    for (i, p) in stuecke {
        let d = und(p.clone(), zone);
        if d.is_empty() {
            aussen.push((i, p));
        } else {
            drin.push((i, d));
            aussen.extend(ohne(p, zone).into_iter().map(|q| (i, q)));
        }
    }
    [drin, aussen]
}

/// Öffnung einer Gaube, um `rand` vergrößert. Gauben sitzen nur an
/// achsparallelen Traufen, die Öffnung ist deshalb ein achsparalleles Rechteck.
fn gaubenring(d: &Dach, g: &Gaube, rand: f64) -> R<Vec<Pt>> {
    let c = g.rahmen(d)?.ecken();
    let m = (c[0] + c[2]) * 0.5;
    Ok(rechteck(m, (c[2].x - c[0].x).abs() * 0.5 + rand, (c[2].y - c[0].y).abs() * 0.5 + rand))
}

/// Konvexer Ring, dessen Kanten um `w` nach außen rücken.
fn weiter(ring: &[Pt], w: f64) -> Vec<Pt> {
    let r = ccw(ring.to_vec());
    let n = r.len();
    let kante = |i: usize| {
        let (a, b) = (r[i], r[(i + 1) % n]);
        let u = (b - a) * (1. / a.dist(b).max(1e-12));
        (a + Pt::new(u.y, -u.x) * w, u)
    };
    (0..n)
        .map(|i| {
            let ((a, u), (b, v)) = (kante((i + n - 1) % n), kante(i));
            let kreuz = u.x * v.y - u.y * v.x;
            if kreuz.abs() < 1e-9 {
                return b;
            }
            let d = b - a;
            a + u * ((d.x * v.y - d.y * v.x) / kreuz)
        })
        .collect()
}

/// Teilt eine Dachlinie an den Ecken der Dachflächen. Ein Ortgang läuft über
/// den First hinweg, seine Mitte läge sonst auf der Grenze zweier Flächen.
fn abschnitte(l: &Linie, f: &[Flaeche]) -> Vec<(Linie, Pt, Pt)> {
    let laenge = l.a.dist(l.b);
    if laenge < 1e-6 {
        return Vec::new();
    }
    let u = (l.b - l.a) * (1. / laenge);
    let mut ts = vec![0., laenge];
    for q in f.iter().flat_map(|x| &x.ring) {
        let r = *q - l.a;
        let t = r.x * u.x + r.y * u.y;
        if t > 1e-6 && t < laenge - 1e-6 && (u.x * r.y - u.y * r.x).abs() < 1e-6 {
            ts.push(t);
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    ts.windows(2).map(|w| (*l, l.a + u * w[0], l.a + u * w[1])).collect()
}

/// Freizuhaltende Streifen als konvexe Bereiche: am Dachrand, an
/// Höhenversätzen, um Abläufe, Durchdringungen und Gauben. Um einen Ablauf
/// zählt die Breite ab seinem Rand, ohne Durchmesser ab der Mitte.
pub(super) fn streifen(d: &Dach, g: &Gruendach, f: &[Flaeche], fremd: &[Fremd]) -> R<Vec<Vec<Pt>>> {
    let breite = |key: &str| g.angaben.wert(key).filter(|w| *w > 0.);
    let mut out = Vec::new();
    if let Some(w) = breite("rand") {
        let im_dach = |p: Pt| f.iter().any(|x| innen(&x.ring, p));
        for (l, von, bis) in linien(f).iter().flat_map(|l| abschnitte(l, f)) {
            let u = (bis - von) * (1. / von.dist(bis));
            let n = Pt::new(-u.y, u.x);
            let m = (von + bis) * 0.5;
            let seiten = [n, n * -1.];
            let drin = seiten.map(|n| im_dach(m + n * 1e-4));
            // First, Grat und Kehle liegen in der Fläche und bleiben begrünt.
            if drin == [true, true] && l.art != crate::baukoerper::dach::Linienart::Versatz {
                continue;
            }
            for (n, da) in seiten.into_iter().zip(drin) {
                if da {
                    // An den Enden um die Breite länger, damit auch
                    // einspringende Ecken frei bleiben.
                    let (a, b) = (von - u * w, bis + u * w);
                    out.push(ccw(vec![a, b, b + n * w, a + n * w]));
                }
            }
        }
    }
    if let Some(w) = breite("ablauf") {
        out.extend(d.ablaeufe.iter().map(|a| {
            let w = w + a.durchmesser.unwrap_or(0.) / 2000.;
            rechteck(a.ort, w, w)
        }));
    }
    if let Some(w) = breite("durchdringung") {
        out.extend(g.durchdringungen.iter().map(|x| x.ring(w)));
        out.extend(fremd.iter().filter(|x| x.einbau).map(|x| weiter(&x.ring, w)));
        for x in &d.gauben {
            out.push(gaubenring(d, x, w)?);
        }
    }
    Ok(out)
}

/// Teilt das Dach auf. Dacheinbauten, Wartungswege und Anschlagpunkte liest
/// die Funktion aus dem Projekt.
pub(crate) fn aufteilen(b: &Book, d: &Dach, g: &Gruendach) -> R<Aufteilung> {
    let fremd = uebergabe::fremde(b, &d.id);
    let dach = d.flaechen()?;
    let mut frei: Vec<(usize, Vec<Pt>)> = Vec::new();
    for (i, f) in dach.iter().enumerate() {
        frei.extend(konvexe(&f.ring).into_iter().map(|r| (i, r)));
    }
    let mut stuecke = Vec::new();
    let mut lege = |bereich: Bereich, liste: Vec<(usize, Vec<Pt>)>| {
        stuecke.extend(liste.into_iter().map(|(flaeche, ring)| Stueck { flaeche, bereich, ring }));
    };
    for x in &g.durchdringungen {
        let [drin, rest] = teile(frei, &x.ring(0.));
        lege(Bereich::Durchdringung, drin);
        frei = rest;
    }
    for x in fremd.iter().filter(|x| x.einbau) {
        let [drin, rest] = teile(frei, &x.ring);
        lege(Bereich::Durchdringung, drin);
        frei = rest;
    }
    for x in &d.gauben {
        let [drin, rest] = teile(frei, &gaubenring(d, x, 0.)?);
        lege(Bereich::Gaube, drin);
        frei = rest;
    }
    for x in fremd.iter().filter(|x| !x.einbau) {
        let [drin, rest] = teile(frei, &x.ring);
        lege(Bereich::Weg, drin);
        frei = rest;
    }
    let zonen = streifen(d, g, &dach, &fremd)?;
    // Eigene Umrisse zuerst, das übrige Dach zuletzt.
    let mut folge: Vec<usize> = (0..g.felder.len()).collect();
    folge.sort_by_key(|&i| g.felder[i].umriss.is_empty());
    for i in folge {
        let umriss = &g.felder[i].umriss;
        let mut feld = Vec::new();
        if umriss.is_empty() {
            feld = std::mem::take(&mut frei);
        } else {
            for zone in konvexe(umriss) {
                let [drin, rest] = teile(frei, &zone);
                feld.extend(drin);
                frei = rest;
            }
        }
        for zone in &zonen {
            let [drin, rest] = teile(feld, zone);
            lege(Bereich::Kies, drin);
            feld = rest;
        }
        lege(Bereich::Feld(i), feld);
    }
    lege(Bereich::Rest, frei);
    Ok(Aufteilung { dach, fremd, stuecke })
}

impl Aufteilung {
    pub fn in_bereich(&self, b: Bereich) -> impl Iterator<Item = &Stueck> {
        self.stuecke.iter().filter(move |s| s.bereich == b)
    }
    /// Fläche im Grundriss in m².
    pub fn grund(&self, b: Bereich) -> f64 {
        self.in_bereich(b).map(|s| signed(&s.ring).abs()).sum()
    }
    /// Wahre Fläche in der Dachneigung in m².
    pub fn dachflaeche(&self, b: Bereich) -> f64 {
        self.in_bereich(b).map(|s| signed(&s.ring).abs() / self.cos(s)).sum()
    }
    pub fn gesamt(&self) -> f64 {
        self.dach.iter().map(Flaeche::grundflaeche).sum()
    }
    pub fn cos(&self, s: &Stueck) -> f64 {
        self.dach[s.flaeche].neigung.to_radians().cos()
    }
    /// Wahre Länge einer Strecke in der Dachfläche.
    pub fn laenge(&self, flaeche: usize, p: Pt, q: Pt) -> f64 {
        let e = self.dach[flaeche].ebene;
        p.dist(q).hypot(e.at(p) - e.at(q))
    }
    /// Bereich an einer Stelle im Grundriss.
    pub fn an(&self, p: Pt) -> Option<Bereich> {
        self.stuecke.iter().find(|s| innen(&s.ring, p)).map(|s| s.bereich)
    }
    /// Außenrand eines Bereichs. Kanten zwischen zwei Stücken desselben
    /// Bereichs gehören nicht dazu.
    pub fn rand(&self, b: Bereich) -> Vec<(usize, Pt, Pt)> {
        let teile: Vec<&Stueck> = self.in_bereich(b).collect();
        let mut out = Vec::new();
        for (i, s) in teile.iter().enumerate() {
            let n = s.ring.len();
            for e in 0..n {
                let (a, c) = (s.ring[e], s.ring[(e + 1) % n]);
                let l = a.dist(c);
                if l < 1e-6 {
                    continue;
                }
                let u = (c - a) * (1. / l);
                // Ecken der Nachbarn auf dieser Kante teilen sie.
                let mut ts = vec![0., l];
                for q in teile.iter().flat_map(|t| &t.ring) {
                    let r = *q - a;
                    let t = r.x * u.x + r.y * u.y;
                    if t > 1e-6 && t < l - 1e-6 && (u.x * r.y - u.y * r.x).abs() < 1e-6 {
                        ts.push(t);
                    }
                }
                ts.sort_by(f64::total_cmp);
                ts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
                let aus = Pt::new(u.y, -u.x) * 1e-5;
                for w in ts.windows(2) {
                    let m = a + u * ((w[0] + w[1]) * 0.5) + aus;
                    let nachbar = teile.iter().enumerate().any(|(j, t)| j != i && innen(&t.ring, m));
                    if !nachbar {
                        out.push((s.flaeche, a + u * w[0], a + u * w[1]));
                    }
                }
            }
        }
        out
    }
    /// Kanten von Begrünung und Kies am freien Dachrand, mit Bereich und
    /// Index der Dachfläche. Jede läuft mit der Dachfläche links.
    pub fn dachkanten(&self) -> Vec<(Bereich, usize, Pt, Pt)> {
        let bereiche: std::collections::BTreeSet<Bereich> = self.stuecke.iter().map(|s| s.bereich).collect();
        let mut out = Vec::new();
        for b in bereiche.into_iter().filter(|b| matches!(b, Bereich::Feld(_) | Bereich::Kies)) {
            for (i, p, q) in self.rand(b) {
                let u = (q - p) * (1. / p.dist(q));
                // Zwei Stellen, falls eine auf der Grenze zweier Dachflächen liegt.
                let frei = [0.5, 0.37].iter().all(|t| {
                    let aussen = p + (q - p) * *t + Pt::new(u.y, -u.x) * 1e-4;
                    !self.dach.iter().any(|f| innen(&f.ring, aussen))
                });
                if frei {
                    out.push((b, i, p, q));
                }
            }
        }
        out
    }
    /// Schubschwellen einer begrünten Fläche. Der Abstand zählt in der
    /// Dachneigung ab der tiefsten Stelle jeder Dachfläche.
    pub fn schwellen(&self, feld: usize, abstand: f64) -> Vec<Schwelle> {
        let mut out = Vec::new();
        for (i, f) in self.dach.iter().enumerate() {
            let steil = Pt::new(f.ebene.gx, f.ebene.gy);
            let l = steil.dist(Pt::default());
            if l < 1e-9 || abstand <= 0. {
                continue;
            }
            let auf = steil * (1. / l);
            let quer = Pt::new(-auf.y, auf.x);
            let hoch = |p: Pt| p.x * auf.x + p.y * auf.y;
            let schritt = abstand * f.neigung.to_radians().cos();
            let (von, bis) = f.ring.iter().fold((f64::MAX, f64::MIN), |(u, o), p| (u.min(hoch(*p)), o.max(hoch(*p))));
            let mut t = von + schritt;
            while t < bis - 1e-6 {
                let mut strecken: Vec<(f64, f64)> = Vec::new();
                for s in self.in_bereich(Bereich::Feld(feld)).filter(|s| s.flaeche == i) {
                    let n = s.ring.len();
                    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
                    for k in 0..n {
                        let (a, b) = (s.ring[k], s.ring[(k + 1) % n]);
                        let (x, y) = (hoch(a) - t, hoch(b) - t);
                        if (x <= 0.) != (y <= 0.) {
                            let p = a + (b - a) * (x / (x - y));
                            let q = p.x * quer.x + p.y * quer.y;
                            (lo, hi) = (lo.min(q), hi.max(q));
                        }
                    }
                    if hi - lo > 1e-6 {
                        strecken.push((lo, hi));
                    }
                }
                strecken.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut ganz: Vec<(f64, f64)> = Vec::new();
                for s in strecken {
                    match ganz.last_mut() {
                        Some(l) if s.0 <= l.1 + 1e-6 => l.1 = l.1.max(s.1),
                        _ => ganz.push(s),
                    }
                }
                let p = |q: f64| auf * t + quer * q;
                out.extend(ganz.into_iter().map(|(x, y)| Schwelle { flaeche: i, a: p(x), b: p(y), auf }));
                t += schritt;
            }
        }
        out
    }
    /// Grundfläche je Bereich innerhalb beliebiger Teilstücke einer Dachebene.
    /// Die Teilstücke dürfen konkav sein, geschnitten wird mit den konvexen
    /// Stücken der Aufteilung.
    pub fn anteil(&self, (teil, kante): (usize, usize), stuecke: &[Vec<Pt>]) -> Vec<(Bereich, f64)> {
        let mut out: std::collections::BTreeMap<Bereich, f64> = Default::default();
        for s in &self.stuecke {
            let f = &self.dach[s.flaeche];
            // Flächen desselben Dachteils überdecken sich nicht. Zur selben
            // Traufe gehören am Mansarddach zwei davon (BIM-36).
            if f.teil != teil {
                continue;
            }
            let a: f64 = stuecke.iter().map(|p| signed(&und(ccw(p.clone()), &s.ring)).abs()).sum();
            if a > if f.kante == kante { 0. } else { 1e-6 } {
                *out.entry(s.bereich).or_default() += a;
            }
        }
        out.into_iter().collect()
    }
}
