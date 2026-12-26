//! Zerlegung der Dachfläche in begrünte Felder, Kiesstreifen, Durchdringungen
//! und übrige Dachfläche.
//!
//! Alle Stücke sind konvex und überdecken das Dach genau einmal:
//! 1. Durchdringungen werden ausgeschnitten.
//! 2. Flächen mit eigenem Umriss nehmen ihren Teil, danach die Fläche für das
//!    übrige Dach den Rest.
//! 3. Was davon in einem freizuhaltenden Streifen liegt, wird Kies.
use super::*;
use crate::baukoerper::dach::wand::{konvexe, ohne, und};
use crate::baukoerper::dach::{ccw, innen, linien, signed, Flaeche};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Bereich {
    /// Index in `Gruendach::felder`.
    Feld(usize),
    Kies,
    Durchdringung,
    Rest,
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

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Aufteilung {
    pub dach: Vec<Flaeche>,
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

/// Freizuhaltende Streifen als konvexe Bereiche: am Dachrand, an
/// Höhenversätzen, um Abläufe und um Durchdringungen.
pub(super) fn streifen(d: &Dach, g: &Gruendach, f: &[Flaeche]) -> Vec<Vec<Pt>> {
    let breite = |key: &str| g.angaben.wert(key).filter(|w| *w > 0.);
    let mut out = Vec::new();
    if let Some(w) = breite("rand") {
        let im_dach = |p: Pt| f.iter().any(|x| innen(&x.ring, p));
        for l in linien(f) {
            let laenge = l.a.dist(l.b);
            if laenge < 1e-6 {
                continue;
            }
            let u = (l.b - l.a) * (1. / laenge);
            let n = Pt::new(-u.y, u.x);
            let m = (l.a + l.b) * 0.5;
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
                    let (a, b) = (l.a - u * w, l.b + u * w);
                    out.push(ccw(vec![a, b, b + n * w, a + n * w]));
                }
            }
        }
    }
    if let Some(w) = breite("ablauf") {
        out.extend(d.ablaeufe.iter().map(|a| rechteck(a.ort, w, w)));
    }
    if let Some(w) = breite("durchdringung") {
        out.extend(g.durchdringungen.iter().map(|x| x.ring(w)));
    }
    out
}

pub(crate) fn aufteilen(d: &Dach, g: &Gruendach) -> R<Aufteilung> {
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
    let zonen = streifen(d, g, &dach);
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
    Ok(Aufteilung { dach, stuecke })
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
    /// Grundfläche je Bereich innerhalb beliebiger Teilstücke einer Dachebene.
    /// Die Teilstücke dürfen konkav sein, geschnitten wird mit den konvexen
    /// Stücken der Aufteilung.
    pub fn anteil(&self, (teil, kante): (usize, usize), stuecke: &[Vec<Pt>]) -> Vec<(Bereich, f64)> {
        let mut out: std::collections::BTreeMap<Bereich, f64> = Default::default();
        for s in &self.stuecke {
            let f = &self.dach[s.flaeche];
            if (f.teil, f.kante) != (teil, kante) {
                continue;
            }
            let a: f64 = stuecke.iter().map(|p| signed(&und(ccw(p.clone()), &s.ring)).abs()).sum();
            if a > 0. {
                *out.entry(s.bereich).or_default() += a;
            }
        }
        out.into_iter().collect()
    }
}
