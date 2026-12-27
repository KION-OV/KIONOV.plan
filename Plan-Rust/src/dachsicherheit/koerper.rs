//! Körper für 3D und Zeichen für den Gebäudeschnitt. Nur die Höhe des
//! Geländers ist eine Angabe. Alle übrigen Querschnitte sind Sinnbilder, weil
//! das Produkt offen ist.
use super::flaeche::*;
use super::kontrolle::baender;
use super::*;
use crate::baukoerper::dach::{daecher, wand};
use crate::detail::Book;
use crate::platte::strecken;

/// Sinnbildliche Höhen über der Dachhaut in Metern.
const PUNKT: f64 = 0.35;
const FANG: f64 = 0.2;
const WEG: f64 = 0.05;
/// Größter Abstand der gezeichneten Pfosten.
const PFOSTEN: f64 = 1.5;
/// So weit neben der Schnittlinie erscheinen Anschlagpunkte in der Ansicht.
const SICHT: f64 = 0.5;

pub(super) const ORANGE: [u8; 3] = [198, 98, 16];
pub(super) const BLAU: [u8; 3] = [44, 92, 158];
pub(super) const GRAU: [u8; 3] = [112, 122, 130];

type Ecke = (Pt, f64);

/// Stab mit rechteckigem Querschnitt, `oben` und `dicke` gelten lotrecht.
fn stab(a: Ecke, b: Ecke, breite: f64, dicke: f64, farbe: [u8; 3], melden: &mut impl FnMut([Ecke; 3], [u8; 3])) {
    let u = richtung(a.0, b.0);
    let q = Pt::new(-u.y, u.x) * (breite * 0.5);
    let ecken = [a, b].map(|(p, z)| [(p - q, z - dicke), (p + q, z - dicke), (p + q, z), (p - q, z)]);
    kasten(ecken, farbe, melden);
}
fn pfosten(p: Pt, z0: f64, z1: f64, breite: f64, farbe: [u8; 3], melden: &mut impl FnMut([Ecke; 3], [u8; 3])) {
    let r = breite * 0.5;
    let ring = [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| p + Pt::new(x, y));
    kasten([z0, z1].map(|z| ring.map(|q| (q, z))), farbe, melden);
}
/// Sechs Seiten zwischen zwei Vierecken.
fn kasten(e: [[Ecke; 4]; 2], farbe: [u8; 3], melden: &mut impl FnMut([Ecke; 3], [u8; 3])) {
    let mut viereck = |v: [Ecke; 4]| {
        melden([v[0], v[1], v[2]], farbe);
        melden([v[0], v[2], v[3]], farbe);
    };
    viereck([e[0][3], e[0][2], e[0][1], e[0][0]]);
    viereck(e[1]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        viereck([e[0][i], e[0][j], e[1][j], e[1][i]]);
    }
}
/// Pfosten mit gleichmäßigem Abstand, einschließlich der Enden.
fn teilung(a: Ecke, b: Ecke) -> Vec<Ecke> {
    let n = (a.0.dist(b.0) / PFOSTEN).ceil().max(1.) as usize;
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        })
        .collect()
}

/// Bauteile als Dreiecke für die 3D-Ansicht. `gap` rückt Geschosse
/// auseinander, die Bauteile folgen dabei ihrem Dach.
pub(crate) fn flaechen(b: &Book, gap: f64, mut melden: impl FnMut([Ecke; 3], [u8; 3])) {
    let s = &b.dachsicherheit;
    if s.bauteile.is_empty() {
        return;
    }
    let melden = &mut melden;
    for d in daecher(b) {
        if !s.bauteile.iter().any(|t| t.dach == d.id) {
            continue;
        }
        let (Ok(h), Some(ix)) = (Haut::neu(d), wand::ebene_von(b, d)) else { continue };
        let z0 = wand::hoehe_von(b, ix) + gap * (ix + 1) as f64;
        // Neben dem Dach gibt es keine Höhe und damit keinen Körper.
        let auf = |p: Pt| h.raum(p).map(|r| (p, z0 + r[2]));
        for t in s.bauteile.iter().filter(|t| t.dach == d.id) {
            match &t.lage {
                Lage::Anschlagpunkt { ort } => {
                    if let Some((p, z)) = auf(ort.ort) {
                        pfosten(p, z, z + 0.03, 0.3, GRAU, melden);
                        pfosten(p, z, z + PUNKT, 0.07, ORANGE, melden);
                    }
                }
                Lage::Seilsystem { punkte } => {
                    let ecken: Vec<Option<Ecke>> = punkte.iter().map(|p| s.punkt(p).and_then(auf)).collect();
                    for w in ecken.windows(2) {
                        if let [Some(a), Some(e)] = w {
                            let hoch = |x: &Ecke| (x.0, x.1 + PUNKT - 0.03);
                            stab(hoch(a), hoch(e), 0.03, 0.03, ORANGE, melden);
                        }
                    }
                }
                Lage::Gelaender { hoehe, strecken } => {
                    for r in strecken {
                        let (Some(a), Some(e)) = (auf(r.von), auf(r.bis)) else { continue };
                        for (p, z) in teilung(a, e) {
                            pfosten(p, z, z + hoehe, 0.05, ORANGE, melden);
                        }
                        for anteil in [1., 0.5] {
                            let hoch = |x: Ecke| (x.0, x.1 + hoehe * anteil);
                            stab(hoch(a), hoch(e), 0.05, 0.05, ORANGE, melden);
                        }
                    }
                }
                Lage::Schneefang { von, bis } => {
                    let (Some(a), Some(e)) = (auf(von.ort), auf(bis.ort)) else { continue };
                    for (p, z) in teilung(a, e) {
                        pfosten(p, z, z + FANG, 0.04, BLAU, melden);
                    }
                    for hoch in [FANG, FANG * 0.5] {
                        stab((a.0, a.1 + hoch), (e.0, e.1 + hoch), 0.04, 0.04, BLAU, melden);
                    }
                }
                Lage::Wartungsweg { breite, punkte } => {
                    let achse: Vec<Pt> = punkte.iter().map(|p| p.ort).collect();
                    for v in baender(&h, &achse, *breite) {
                        let (a, e) = ((v[0] + v[3]) * 0.5, (v[1] + v[2]) * 0.5);
                        let (u, q) = (richtung(a, e), (v[3] - v[0]) * 0.5);
                        // Je Dachfläche ein Stück, damit der Weg am First knickt.
                        for f in &h.f {
                            for (x, y) in strecken(&f.ring, a, e) {
                                let ecke = |m: Pt, z: f64| (m, z0 + f.ebene.at(m) + z);
                                let quer = |m: Pt| {
                                    [ecke(m - q, 0.), ecke(m + q, 0.), ecke(m + q, WEG), ecke(m - q, WEG)]
                                };
                                kasten([quer(a + u * x), quer(a + u * y)], GRAU, melden);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Bauteil im Gebäudeschnitt. `x` zählt entlang der Schnittlinie, Höhen sind
/// auf das Projekt bezogen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Schnittzeichen {
    /// Geschnittener Wartungsweg mit Unterseite und Dicke.
    Belag { x: [f64; 2], z: [f64; 2], dicke: f64 },
    /// Lotrechter Pfosten mit zwei Holmen, für Geländer und Schneefang.
    Pfosten { x: f64, z: [f64; 2], fang: bool },
    /// Anschlagpunkt in der Ansicht oder geschnittenes Seil.
    Punkt { x: f64, z: [f64; 2] },
}
pub(crate) fn hoechster_punkt(z: &[Schnittzeichen]) -> Option<f64> {
    z.iter()
        .map(|z| match z {
            Schnittzeichen::Belag { z, dicke, .. } => z[0].max(z[1]) + dicke,
            Schnittzeichen::Pfosten { z, .. } | Schnittzeichen::Punkt { z, .. } => z[1],
        })
        .reduce(f64::max)
}

/// Stelle, an der die Schnittlinie a → e die Strecke p → q kreuzt.
fn kreuzung(a: Pt, e: Pt, p: Pt, q: Pt) -> Option<f64> {
    let (u, v) = (richtung(a, e), q - p);
    let n = cross(u, v);
    if n.abs() < 1e-9 {
        return None;
    }
    let x = cross(p - a, v) / n;
    let t = cross(p - a, u) / n;
    ((-1e-9..=a.dist(e) + 1e-9).contains(&x) && (-1e-9..=1. + 1e-9).contains(&t)).then_some(x)
}

pub(crate) fn schnitt(b: &Book, a: Pt, e: Pt) -> Vec<Schnittzeichen> {
    let s = &b.dachsicherheit;
    let mut out = Vec::new();
    if s.bauteile.is_empty() || a.dist(e) < 1e-6 {
        return out;
    }
    let u = richtung(a, e);
    for d in daecher(b) {
        let (Ok(h), Some(ix)) = (Haut::neu(d), wand::ebene_von(b, d)) else { continue };
        let z0 = wand::hoehe_von(b, ix);
        let auf = |x: f64| h.raum(a + u * x).map(|r| z0 + r[2]);
        for t in s.bauteile.iter().filter(|t| t.dach == d.id) {
            match &t.lage {
                Lage::Anschlagpunkt { ort } => {
                    let r = ort.ort - a;
                    let x = dot(r, u);
                    let sichtbar = cross(u, r).abs() <= SICHT && x >= 0. && x <= a.dist(e);
                    if let Some(z) = h.raum(ort.ort).filter(|_| sichtbar).map(|r| z0 + r[2]) {
                        out.push(Schnittzeichen::Punkt { x, z: [z, z + PUNKT] });
                    }
                }
                Lage::Seilsystem { punkte } => {
                    let ecken: Vec<Pt> = punkte.iter().filter_map(|p| s.punkt(p)).collect();
                    for x in ecken.windows(2).filter_map(|w| kreuzung(a, e, w[0], w[1])) {
                        if let Some(z) = auf(x) {
                            out.push(Schnittzeichen::Punkt { x, z: [z + PUNKT - 0.06, z + PUNKT] });
                        }
                    }
                }
                Lage::Gelaender { hoehe, strecken } => {
                    for x in strecken.iter().filter_map(|r| kreuzung(a, e, r.von, r.bis)) {
                        if let Some(z) = auf(x) {
                            out.push(Schnittzeichen::Pfosten { x, z: [z, z + hoehe], fang: false });
                        }
                    }
                }
                Lage::Schneefang { von, bis } => {
                    if let Some((x, z)) = kreuzung(a, e, von.ort, bis.ort).and_then(|x| Some((x, auf(x)?))) {
                        out.push(Schnittzeichen::Pfosten { x, z: [z, z + FANG], fang: true });
                    }
                }
                Lage::Wartungsweg { breite, punkte } => {
                    let achse: Vec<Pt> = punkte.iter().map(|p| p.ort).collect();
                    for v in baender(&h, &achse, *breite) {
                        for (x0, x1) in strecken(&v, a, e) {
                            // Je Dachfläche ein Stück mit eigener Neigung.
                            for f in &h.f {
                                for (y0, y1) in strecken(&f.ring, a, e) {
                                    let (x0, x1) = (x0.max(y0), x1.min(y1));
                                    if x1 - x0 > 1e-6 {
                                        let z = [x0, x1].map(|x| z0 + f.ebene.at(a + u * x));
                                        out.push(Schnittzeichen::Belag { x: [x0, x1], z, dicke: WEG });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}
