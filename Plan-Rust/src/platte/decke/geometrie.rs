//! Schichtflächen, 3D-Körper, Schnitt und Mengen einer mehrschichtigen Decke.
//! Jede Schichtdicke ist im Grundriss linear. Deshalb sind alle Ober- und
//! Unterseiten eben je Dreieck und das Volumen ist über die Eckdicken exakt.
use super::{Decke, Rolle, R};
use crate::kern::Pt;
use crate::platte::{cross, edges, flaeche, pruefe, signed, strecken, EPS};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

type Ring = Vec<[f64; 2]>;
type Shape = Vec<Ring>;

fn ring(p: &[Pt]) -> Ring {
    p.iter().map(|p| [p.x, p.y]).collect()
}

/// Grundrisskontur einer Schicht nach den Randanschlüssen. `kanten[e]` nennt
/// Anfang und Ende der verschobenen Kante e der Deckenkontur.
pub struct Umriss {
    pub punkte: Vec<Pt>,
    pub kanten: Vec<(Pt, Pt)>,
}

pub fn umriss(d: &Decke, schicht: usize) -> R<Umriss> {
    let k = &d.kontur;
    let n = k.len();
    pruefe(k)?;
    let innen = if signed(k) > 0. { 1. } else { -1. };
    let versatz = (0..n)
        .map(|e| {
            d.raender
                .iter()
                .find(|r| r.kante == e && r.schicht == schicht)
                .map_or(0., |r| r.art.versatz())
        })
        .collect::<Vec<_>>();
    let linie = |e: usize| {
        let (a, b) = (k[e], k[(e + 1) % n]);
        let dir = (b - a) * a.dist(b).recip();
        let normal = Pt::new(-dir.y, dir.x) * innen;
        (a + normal * versatz[e], dir, normal)
    };
    let mut punkte = Vec::with_capacity(n + 2);
    let mut erst = vec![0; n];
    let mut letzt = vec![0; n];
    for v in 0..n {
        let e0 = (v + n - 1) % n;
        let (p0, d0, n0) = linie(e0);
        let (p1, d1, n1) = linie(v);
        erst[v] = punkte.len();
        let det = cross(d0, d1);
        if det.abs() < 1e-9 {
            // Gerade durchlaufende Kante. Unterschiedliche Ränder bilden eine Stufe.
            punkte.push(k[v] + n0 * versatz[e0]);
            if (versatz[e0] - versatz[v]).abs() > EPS {
                punkte.push(k[v] + n1 * versatz[v]);
            }
        } else {
            let t = cross(p1 - p0, d1) / det;
            punkte.push(p0 + d0 * t);
        }
        letzt[v] = punkte.len() - 1;
    }
    if versatz.iter().any(|v| *v != 0.) {
        pruefe(&punkte).map_err(|_| {
            "Die Randanschlüsse sind für diese Kontur zu groß. Die Schicht würde sich selbst schneiden."
                .to_string()
        })?;
        if signed(&punkte) * innen <= EPS {
            return Err("Die Randanschlüsse lassen von der Schicht nichts übrig.".into());
        }
    }
    let kanten = (0..n)
        .map(|e| (punkte[letzt[e]], punkte[erst[(e + 1) % n]]))
        .collect();
    Ok(Umriss { punkte, kanten })
}

/// Triangulierte Fläche einer Schicht ohne die auf sie wirkenden Öffnungen.
#[derive(Default, Debug, Clone)]
pub struct Schichtflaeche {
    pub dreiecke: Vec<[Pt; 3]>,
    /// Alle Begrenzungskanten, außen und an Öffnungen.
    pub raender: Vec<(Pt, Pt)>,
}
impl Schichtflaeche {
    fn bauen(shapes: Vec<Shape>) -> Option<Self> {
        let mut f = Self::default();
        for shape in shapes {
            let mut punkte = Vec::new();
            let mut loecher = Vec::new();
            for (i, r) in shape.into_iter().enumerate() {
                if i > 0 {
                    loecher.push(punkte.len());
                }
                let pfad = r.into_iter().map(|[x, y]| Pt::new(x, y)).collect::<Vec<_>>();
                f.raender.extend(edges(&pfad));
                punkte.extend(pfad);
            }
            let o = *punkte.first()?;
            let xy = punkte
                .iter()
                .flat_map(|p| [p.x - o.x, p.y - o.y])
                .collect::<Vec<_>>();
            for t in earcutr::earcut(&xy, &loecher, 2).ok()?.chunks_exact(3) {
                let mut tri = [punkte[t[0]], punkte[t[1]], punkte[t[2]]];
                if signed(&tri) < 0. {
                    tri.swap(1, 2);
                }
                if flaeche(&tri) > EPS * EPS {
                    f.dreiecke.push(tri);
                }
            }
        }
        Some(f)
    }
    pub fn flaeche(&self) -> f64 {
        self.dreiecke.iter().map(|t| flaeche(t)).sum()
    }
    pub fn ecken(&self) -> impl Iterator<Item = Pt> + '_ {
        self.dreiecke.iter().flatten().copied()
    }
    /// Belegte Strecken auf der Linie A–B als Abstände ab A.
    pub fn strecken(&self, a: Pt, b: Pt) -> Vec<(f64, f64)> {
        let mut alle = self
            .dreiecke
            .iter()
            .flat_map(|t| strecken(t, a, b))
            .collect::<Vec<_>>();
        alle.sort_unstable_by(|x, y| x.0.total_cmp(&y.0));
        let mut out: Vec<(f64, f64)> = Vec::new();
        for (x, y) in alle {
            match out.last_mut() {
                Some(last) if x <= last.1 + 1e-7 => last.1 = last.1.max(y),
                _ => out.push((x, y)),
            }
        }
        out
    }
    /// Liegt der Punkt im Inneren der Fläche (nicht auf dem Rand)?
    pub fn enthaelt(&self, p: Pt) -> bool {
        self.dreiecke.iter().any(|t| {
            edges(t).all(|(a, b)| cross(b - a, p - a) > 1e-9)
        })
    }
}

/// Fläche der Schicht nach Randanschlüssen und Öffnungen.
pub fn schicht(d: &Decke, i: usize) -> R<Schichtflaeche> {
    let u = umriss(d, i)?;
    let loecher = d
        .oeffnungen
        .iter()
        .filter(|o| o.wirkt(i))
        .map(|o| ring(&o.kontur))
        .collect::<Vec<_>>();
    let basis: Vec<Shape> = vec![vec![ring(&u.punkte)]];
    let shapes = if loecher.is_empty() {
        basis
    } else {
        basis.overlay_as::<i64>(&loecher, OverlayRule::Difference, FillRule::NonZero)
    };
    let f = Schichtflaeche::bauen(shapes)
        .ok_or("Die Schichtfläche lässt sich nicht zerlegen. Öffnungen prüfen.")?;
    if f.flaeche() <= EPS {
        return Err(format!(
            "Die Öffnungen entfernen {} vollständig.",
            d.typ.schichten[i].rolle.label()
        ));
    }
    Ok(f)
}

/// Grundrissfläche, die eine Öffnung aus der Deckenkontur schneidet.
pub fn treffer(d: &Decke, kontur: &[Pt]) -> f64 {
    let basis: Vec<Shape> = vec![vec![ring(&d.kontur)]];
    let schnitt =
        basis.overlay_as::<i64>(&vec![ring(kontur)], OverlayRule::Intersect, FillRule::NonZero);
    Schichtflaeche::bauen(schnitt).map_or(0., |f| f.flaeche())
}

pub type P3 = [f64; 3];

#[derive(Debug, Clone)]
pub struct Koerper {
    pub schicht: usize,
    pub rolle: Rolle,
    pub stoff: String,
    pub oben: Vec<[P3; 3]>,
    pub unten: Vec<[P3; 3]>,
    /// Senkrechte Seitenflächen unten-unten-oben-oben, auch an Öffnungen.
    pub seiten: Vec<[P3; 4]>,
    pub volumen: f64,
}

pub fn koerper(d: &Decke) -> R<Vec<Koerper>> {
    (0..d.schichten())
        .map(|i| {
            let f = schicht(d, i)?;
            let s = &d.typ.schichten[i];
            let unten = |p: Pt| [p.x, p.y, d.z_unten(i, p)];
            let oben = |p: Pt| [p.x, p.y, d.z_oben(i, p)];
            Ok(Koerper {
                schicht: i,
                rolle: s.rolle,
                stoff: s.stoff.clone(),
                oben: f.dreiecke.iter().map(|t| t.map(oben)).collect(),
                unten: f
                    .dreiecke
                    .iter()
                    .map(|&[a, b, c]| [unten(a), unten(c), unten(b)])
                    .collect(),
                seiten: f
                    .raender
                    .iter()
                    .map(|&(a, b)| [unten(a), unten(b), oben(b), oben(a)])
                    .collect(),
                volumen: volumen(d, i, &f),
            })
        })
        .collect()
}

fn volumen(d: &Decke, i: usize, f: &Schichtflaeche) -> f64 {
    f.dreiecke
        .iter()
        .map(|t| flaeche(t) * t.iter().map(|&p| d.dicke(i, p)).sum::<f64>() / 3.)
        .sum()
}

/// Ein Schichtstück im senkrechten Schnitt entlang A–B.
#[derive(Debug, Clone, PartialEq)]
pub struct Schnittteil {
    pub schicht: usize,
    pub rolle: Rolle,
    /// Abstände ab A in Metern.
    pub von: f64,
    pub bis: f64,
    /// Unter- und Oberkante an beiden Enden.
    pub unten: [f64; 2],
    pub oben: [f64; 2],
}

pub fn schnitt(d: &Decke, a: Pt, b: Pt) -> R<Vec<Schnittteil>> {
    let len = a.dist(b);
    if !len.is_finite() || len <= EPS {
        return Err("Die Schnittlinie braucht zwei verschiedene Punkte.".into());
    }
    let dir = (b - a) * len.recip();
    let mut out = Vec::new();
    for i in 0..d.schichten() {
        let f = schicht(d, i)?;
        for (von, bis) in f.strecken(a, b) {
            let (p, q) = (a + dir * von, a + dir * bis);
            out.push(Schnittteil {
                schicht: i,
                rolle: d.typ.schichten[i].rolle,
                von,
                bis,
                unten: [d.z_unten(i, p), d.z_unten(i, q)],
                oben: [d.z_oben(i, p), d.z_oben(i, q)],
            });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menge {
    pub schicht: usize,
    pub rolle: Rolle,
    pub stoff: String,
    pub baustoff: String,
    pub flaeche: f64,
    pub volumen: f64,
    /// Aus der Rohdichte der Bibliothek.
    pub masse: f64,
    pub dicke_min: f64,
    pub dicke_max: f64,
    /// Länge der Randdämmstreifen dieser Schicht.
    pub randstreifen: f64,
}

pub fn mengen(d: &Decke) -> R<Vec<Menge>> {
    (0..d.schichten())
        .map(|i| {
            let f = schicht(d, i)?;
            let s = &d.typ.schichten[i];
            let stoff = super::baustoff(&s.stoff);
            let volumen = volumen(d, i, &f);
            let dicken = f.ecken().map(|p| d.dicke(i, p));
            let (lo, hi) = dicken.fold((f64::INFINITY, 0_f64), |(l, h), x| (l.min(x), h.max(x)));
            let u = umriss(d, i)?;
            let randstreifen = d
                .raender
                .iter()
                .filter(|r| r.schicht == i && matches!(r.art, super::Randart::Randstreifen { .. }))
                .map(|r| {
                    let (p, q) = u.kanten[r.kante];
                    p.dist(q)
                })
                .sum();
            Ok(Menge {
                schicht: i,
                rolle: s.rolle,
                stoff: s.stoff.clone(),
                baustoff: stoff.map_or_else(|| s.stoff.clone(), |m| super::kurz(&m.name).into()),
                flaeche: f.flaeche(),
                volumen,
                masse: volumen * stoff.map_or(0., |m| m.rho),
                dicke_min: lo,
                dicke_max: hi,
                randstreifen,
            })
        })
        .collect()
}
