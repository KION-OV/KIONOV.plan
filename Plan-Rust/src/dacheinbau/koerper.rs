//! Einfache Körper der Einbauten für 3D, Schnitt und IFC.
//!
//! Jeder Körper ist konvex und besteht aus zwei Umrissen mit gleicher
//! Eckenzahl. Rahmendicke, Glasdicke und Wölbung sind nur Darstellung.
use super::pruefung::Lage;
use super::*;
use crate::baukoerper::Face;

type Punkt = (Pt, f64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Farbe {
    Rahmen,
    Glas,
    Deckel,
    Metall,
    Mauerwerk,
    Ungueltig,
    Oeffnung,
    // BIM-38
    Holz,
    Beton,
    Behang,
    // BIM-37: Keller und Schornstein.
    Abdichtung,
    Schutzschicht,
    Rost,
    Rohr,
}
impl Farbe {
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Rahmen => [70, 98, 112],
            Self::Glas | Self::Oeffnung => [157, 202, 211],
            Self::Deckel => [168, 178, 186],
            Self::Metall => [146, 156, 164],
            Self::Mauerwerk => [170, 108, 84],
            Self::Ungueltig => [196, 44, 32],
            Self::Holz => [219, 175, 125],
            Self::Beton => [195, 202, 206],
            Self::Behang => [206, 198, 178],
            Self::Abdichtung => [38, 62, 92],
            Self::Schutzschicht => [122, 146, 126],
            Self::Rost => [104, 112, 120],
            Self::Rohr => [214, 160, 60],
        }
    }
    pub fn zahl(self) -> u32 {
        let [r, g, b] = self.rgb();
        (r as u32) << 16 | (g as u32) << 8 | b as u32
    }
}

/// Konvexer Körper zwischen zwei Umrissen, beide von oben gesehen gegen den
/// Uhrzeigersinn. Höhen über dem Bezugsgeschoss des Dachs.
#[derive(Clone, Debug)]
pub(crate) struct Stueck {
    pub unten: Vec<Punkt>,
    pub oben: Vec<Punkt>,
    pub farbe: Farbe,
}
impl Stueck {
    /// BIM-38: Beide Umrisse in beliebigem, aber gleichem Umlaufsinn.
    pub fn neu(mut unten: Vec<Punkt>, mut oben: Vec<Punkt>, farbe: Farbe) -> Self {
        let ring: Vec<Pt> = unten.iter().map(|p| p.0).collect();
        if crate::baukoerper::dach::signed(&ring) < 0. {
            unten.reverse();
            oben.reverse();
        }
        Self { unten, oben, farbe }
    }
    pub fn dreiecke(&self, z: f64) -> Vec<Face> {
        let color = self.farbe.rgb();
        let mut out = Vec::new();
        let mut tri = |a: Punkt, b: Punkt, c: Punkt| {
            out.push(Face { points: [a, b, c].map(|(p, h)| (p, h + z)), color })
        };
        let (u, o) = (&self.unten, &self.oben);
        let n = u.len();
        for i in 1..n - 1 {
            tri(o[0], o[i], o[i + 1]);
            tri(u[0], u[i + 1], u[i]);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            tri(u[i], u[j], o[j]);
            tri(u[i], o[j], o[i]);
        }
        // Seiten je nach Richtung dunkler, damit Kanten erkennbar bleiben.
        for (i, f) in out[2 * (n - 2)..].iter_mut().enumerate() {
            let (a, b) = (u[i / 2].0, u[(i / 2 + 1) % n].0);
            let hell = 0.92 - 0.2 * (b.x - a.x).abs() / a.dist(b).max(1e-9);
            f.color = color.map(|c| (f64::from(c) * hell).round() as u8);
        }
        out
    }
    /// Schnittfigur mit der lotrechten Ebene durch a und b, als Weg ab a und
    /// Höhe. Leer, wenn die Strecke den Körper nicht trifft.
    pub fn schnitt(&self, a: Pt, b: Pt, z: f64) -> Vec<[f64; 2]> {
        let laenge = a.dist(b);
        if laenge < 1e-9 {
            return Vec::new();
        }
        let d = (b - a) * (1. / laenge);
        let weg = |p: Pt| (p.x - a.x) * d.x + (p.y - a.y) * d.y;
        let quer = |p: Pt| (p.x - a.x) * -d.y + (p.y - a.y) * d.x;
        let ecken: Vec<(f64, f64, f64)> =
            self.unten.iter().chain(&self.oben).map(|&(p, h)| (quer(p), weg(p), h + z)).collect();
        // Der Körper ist konvex. Alle Verbindungen seiner Ecken liegen in ihm,
        // die Hülle ihrer Durchstoßpunkte ist genau die Schnittfigur.
        let mut punkte = Vec::new();
        for (i, p) in ecken.iter().enumerate() {
            for q in &ecken[i + 1..] {
                if (p.0 <= 0.) != (q.0 <= 0.) {
                    let t = p.0 / (p.0 - q.0);
                    punkte.push([p.1 + (q.1 - p.1) * t, p.2 + (q.2 - p.2) * t]);
                }
            }
        }
        let innen = kappen(huelle(punkte), |p| p[0]);
        kappen(innen, |p| laenge - p[0])
    }
    /// BIM-38: Umriss in einer Ansicht. `weg` gibt die Lage auf dem Blatt.
    pub fn ansicht(&self, weg: impl Fn(Pt) -> f64, z: f64) -> Vec<[f64; 2]> {
        huelle(self.unten.iter().chain(&self.oben).map(|&(p, h)| [weg(p), h + z]).collect())
    }
}

/// Konvexe Hülle, gegen den Uhrzeigersinn.
fn huelle(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    if p.len() < 3 {
        return Vec::new();
    }
    let kette = |p: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut k: Vec<[f64; 2]> = Vec::new();
        for q in p {
            while let [.., a, b] = k[..] {
                if (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) > 1e-12 {
                    break;
                }
                k.pop();
            }
            k.push(q);
        }
        k.pop();
        k
    };
    let mut out = kette(&mut p.iter().copied());
    out.extend(kette(&mut p.iter().rev().copied()));
    if out.len() < 3 {
        out.clear();
    }
    out
}
/// Behält den Teil mit `f ≥ 0`.
fn kappen(p: Vec<[f64; 2]>, f: impl Fn([f64; 2]) -> f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for (i, &a) in p.iter().enumerate() {
        let b = p[(i + 1) % p.len()];
        let (fa, fb) = (f(a), f(b));
        if fa >= 0. {
            out.push(a);
        }
        if fa * fb < 0. {
            let t = fa / (fa - fb);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    if out.len() < 3 {
        out.clear();
    }
    out
}

/// Alle Körper eines Einbaus. Ungültige sind einheitlich rot. Für eine geführte
/// Durchführung liefert der Schornstein seinen Körper selbst.
pub(crate) fn koerper(s: &Stand) -> Vec<Stueck> {
    let Some(l) = s.lage.as_ref().filter(|_| !s.gefuehrt) else { return Vec::new() };
    let mut out = if s.einbau.art.lotrecht() { schacht(s, l) } else { aufsatz(&s.einbau, l, -s.tiefer) };
    if !s.gueltig() {
        for k in &mut out {
            k.farbe = Farbe::Ungueltig;
        }
    }
    out
}

/// Lotrechter Körper von der Unterseite des Dachs bis zur Oberkante. Liegt der
/// Dachaufbau auf der Dachplatte, beginnt er an deren Unterseite.
fn schacht(s: &Stand, l: &Lage) -> Vec<Stueck> {
    let e = &s.einbau;
    let oben = l.ebene.at(e.ort) + e.hoehe;
    vec![Stueck {
        unten: s.umriss.iter().map(|&p| (p, s.platte.map_or(l.ebene.at(p) - s.dicke - s.tiefer, |d| d.unten))).collect(),
        // Eine zu kurze Durchdringung ist ungültig, bleibt aber sichtbar.
        oben: s.umriss.iter().map(|&p| (p, oben.max(l.ebene.at(p) + 0.01))).collect(),
        farbe: if e.art == Art::Kamin { Farbe::Mauerwerk } else { Farbe::Metall },
    }]
}

/// Rahmen oder Kranz senkrecht auf der Dachfläche, darauf Glas, Kuppel oder
/// Deckel. BIM-36: `fuss` führt den Rahmen auf dem Tonnendach bis auf den Bogen.
fn aufsatz(e: &Einbau, l: &Lage, fuss: f64) -> Vec<Stueck> {
    const GLAS: f64 = 0.03;
    let h = e.hoehe.max(0.04);
    // BIM-38: Randprofil, Sprossen und Glas aus der Teilung.
    if let Some(v) = &e.verglasung {
        let profil = h.min(0.06);
        let ecke = |x: f64, y: f64, h: f64| l.punkt(x - e.breite * 0.5, y - e.laenge * 0.5, h);
        return v.koerper([e.breite, e.laenge], [fuss, h - profil, profil], ecke);
    }
    let kurz = e.breite.min(e.laenge);
    let rand = (kurz * 0.2).min(0.06);
    let aussen = e.kontur();
    // Gleiche Rahmenbreite auf allen Seiten.
    let faktor = |mass: f64| (mass - 2. * rand) / mass;
    let innen: Vec<(f64, f64)> =
        aussen.iter().map(|&(x, y)| (x * faktor(e.breite), y * faktor(e.laenge))).collect();
    let ring = |k: &[(f64, f64)], teil: f64, h: f64| -> Vec<Punkt> {
        k.iter().map(|&(x, y)| l.punkt(x * teil, y * teil, h)).collect()
    };
    let n = aussen.len();
    let mut out: Vec<Stueck> = (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            let k = [aussen[i], aussen[j], innen[j], innen[i]];
            Stueck { unten: ring(&k, 1., fuss), oben: ring(&k, 1., h), farbe: Farbe::Rahmen }
        })
        .collect();
    match e.art {
        Art::Lichtkuppel => {
            // Drei Stufen einer flachen Wölbung.
            let stich = kurz * 0.16;
            let stufe = |i: usize| {
                let w = [0f64, 30., 55., 78.][i].to_radians();
                (w.cos(), h + GLAS + stich * w.sin())
            };
            out.push(Stueck { unten: ring(&aussen, 1., h), oben: ring(&aussen, 1., h + GLAS), farbe: Farbe::Glas });
            for i in 0..3 {
                let ((a, ha), (b, hb)) = (stufe(i), stufe(i + 1));
                out.push(Stueck { unten: ring(&aussen, a, ha), oben: ring(&aussen, b, hb), farbe: Farbe::Glas });
            }
        }
        Art::Dachausstieg => {
            out.push(Stueck { unten: ring(&aussen, 1., h), oben: ring(&aussen, 1., h + 0.06), farbe: Farbe::Deckel });
        }
        _ => out.push(Stueck { unten: ring(&innen, 1., h - GLAS), oben: ring(&innen, 1., h - 0.005), farbe: Farbe::Glas }),
    }
    out
}

/// Lotrechtes Prisma der Öffnung durch die ganze Dachdicke, mit 5 mm Zugabe
/// auf beiden Seiten.
pub(crate) fn oeffnungskoerper(s: &Stand) -> Option<Stueck> {
    let l = s.lage.as_ref()?;
    let hoehe = |ab: f64| s.umriss.iter().map(|&p| (p, l.ebene.at(p) + ab)).collect();
    Some(Stueck { unten: hoehe(-s.dicke - s.tiefer - 0.005), oben: hoehe(0.005), farbe: Farbe::Oeffnung })
}
