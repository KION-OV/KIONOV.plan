//! Profile hinter und zwischen den Platten: senkrechte Unterkonstruktion oder
//! Pfosten und Riegel. Öffnungen unterbrechen die Profile und erhalten eigene
//! Randprofile. Senkrechte Profile sind an jedem Geschoss gestoßen.
use super::geometrie::{Feld, Lauf, Loch, EPS};
use super::raster::{Reihe, REST};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Rolle {
    Tragprofil,
    /// Tragprofil neben einer Öffnung.
    Randprofil,
    Pfosten,
    Riegel,
    /// Rahmen einer Öffnung in der Pfosten-Riegel-Fassade.
    Rahmen,
}
impl Rolle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tragprofil => "Tragprofil",
            Self::Randprofil => "Tragprofil an Öffnung",
            Self::Pfosten => "Pfosten",
            Self::Riegel => "Riegel",
            Self::Rahmen => "Rahmen an Öffnung",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stab {
    pub ebene: usize,
    pub rolle: Rolle,
    pub senkrecht: bool,
    pub x: [f64; 2],
    pub z: [f64; 2],
    /// Abstand von der Wandoberfläche.
    pub d: [f64; 2],
}
impl Stab {
    pub fn laenge(&self) -> f64 {
        let r = if self.senkrecht { self.z } else { self.x };
        r[1] - r[0]
    }
}

/// Reststücke von `iv` ohne die ausgeschnittenen Bereiche.
fn ohne(iv: [f64; 2], schnitte: impl Iterator<Item = [f64; 2]>) -> Vec<[f64; 2]> {
    let mut out = vec![iv];
    for c in schnitte {
        out = out
            .into_iter()
            .flat_map(|t| [[t[0], t[1].min(c[0])], [t[0].max(c[1]), t[1]]])
            .filter(|t| t[1] - t[0] > REST)
            .collect();
    }
    out.retain(|t| t[1] - t[0] > REST);
    out
}

fn ueberlappt(a: [f64; 2], b: [f64; 2]) -> bool {
    a[0] < b[1] - EPS && a[1] > b[0] + EPS
}

fn schnittmenge(a: [f64; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let r = [a[0].max(b[0]), a[1].min(b[1])];
    (r[1] - r[0] > REST).then_some(r)
}

/// Oberkante des Felds über einem Profil. Ohne Wand dahinter kein Profil.
fn kopf(f: &Feld, x: [f64; 2]) -> Option<f64> {
    let m = (x[0] + x[1]) * 0.5;
    let s = f.strecken.iter().find(|s| s.von <= m + EPS && s.bis >= m - EPS)?;
    let z = s.oben_bei(x[0].max(s.von)).min(s.oben_bei(x[1].min(s.bis)));
    (z - f.unten > REST).then_some(z)
}

pub(crate) fn berechnen(lauf: &Lauf, f: &Fassade, spalten: &[[f64; 2]], reihen: &[Reihe]) -> Vec<Stab> {
    if spalten.is_empty() {
        return vec![];
    }
    match &f.typ.aufbau {
        Aufbau::Bekleidung { uk: Some(k), .. } => {
            let d = [f.typ.wandabstand - k.profil.tiefe, f.typ.wandabstand];
            unterkonstruktion(lauf, k, d, spalten)
        }
        Aufbau::Bekleidung { uk: None, .. } => vec![],
        Aufbau::PfostenRiegel { pfosten, riegel } => pfosten_riegel(lauf, f.typ.wandabstand, *pfosten, *riegel, spalten, reihen),
    }
}

/// Achsen der Tragprofile: Ränder, Fugenmitten und Zwischenprofile bis zum
/// größten Achsabstand.
pub(crate) fn achsen(lauf: &Lauf, breite: f64, abstand: f64, spalten: &[[f64; 2]]) -> Vec<f64> {
    let mut fest = vec![lauf.von + breite * 0.5];
    fest.extend(spalten.windows(2).map(|w| (w[0][1] + w[1][0]) * 0.5));
    fest.push(lauf.bis - breite * 0.5);
    // Schmale Randstücke tragen auf einem gemeinsamen Profil.
    fest.dedup_by(|b, a| *b - *a < breite);
    let mut out = vec![fest[0]];
    for w in fest.windows(2) {
        let n = ((w[1] - w[0]) / abstand - 1e-9).ceil().max(1.) as usize;
        out.extend((1..=n).map(|i| w[0] + (w[1] - w[0]) * i as f64 / n as f64));
    }
    out
}

fn unterkonstruktion(lauf: &Lauf, k: &Unterkonstruktion, d: [f64; 2], spalten: &[[f64; 2]]) -> Vec<Stab> {
    let b = k.profil.breite;
    let streifen = |x: f64| [x - b * 0.5, x + b * 0.5];
    let achsen = achsen(lauf, b, k.abstand, spalten);
    let mut out: Vec<Stab> = Vec::new();
    for feld in &lauf.felder {
        for x in achsen.iter().map(|x| streifen(*x)) {
            let Some(oben) = kopf(feld, x) else { continue };
            let frei = ohne([feld.unten, oben], lauf.loecher.iter().filter(|l| ueberlappt(l.x, x)).map(|l| l.z));
            out.extend(frei.into_iter().map(|z| Stab { ebene: feld.ebene, rolle: Rolle::Tragprofil, senkrecht: true, x, z, d }));
        }
        for l in &lauf.loecher {
            for x in [streifen(l.x[0] - b * 0.5), streifen(l.x[1] + b * 0.5)] {
                if x[0] < lauf.von - EPS || x[1] > lauf.bis + EPS {
                    continue;
                }
                let Some(z) = kopf(feld, x).and_then(|oben| schnittmenge(l.z, [feld.unten, oben])) else { continue };
                let andere = lauf.loecher.iter().filter(|m| m.id != l.id && ueberlappt(m.x, x)).map(|m| m.z);
                for z in ohne(z, andere) {
                    // Ein vorhandenes Profil an derselben Stelle übernimmt den Rand.
                    if out.iter().any(|s| ueberlappt(s.x, x) && s.z[0] <= z[0] + EPS && s.z[1] >= z[1] - EPS) {
                        continue;
                    }
                    out.push(Stab { ebene: feld.ebene, rolle: Rolle::Randprofil, senkrecht: true, x, z, d });
                }
            }
        }
    }
    out
}

fn pfosten_riegel(lauf: &Lauf, luft: f64, pfosten: Profil, riegel: Profil, spalten: &[[f64; 2]], reihen: &[Reihe]) -> Vec<Stab> {
    let vorn = luft + pfosten.tiefe;
    let (dp, dr) = ([luft, vorn], [vorn - riegel.tiefe, vorn]);
    let rahmen: Vec<Loch> = lauf.loecher.iter().map(|l| l.groesser(pfosten.breite, riegel.breite)).collect();
    let ganz = [lauf.von, lauf.bis];
    let mut out = Vec::new();
    // Pfosten an den Rändern und in jeder senkrechten Fuge.
    let mut streifen = vec![[lauf.von, lauf.von + pfosten.breite]];
    streifen.extend(spalten.windows(2).map(|w| [w[0][1], w[1][0]]));
    streifen.push([lauf.bis - pfosten.breite, lauf.bis]);
    for feld in &lauf.felder {
        for x in &streifen {
            let frei = ohne([feld.unten, feld.oben], rahmen.iter().filter(|l| ueberlappt(l.x, *x)).map(|l| l.z));
            out.extend(frei.into_iter().map(|z| Stab {
                ebene: feld.ebene,
                rolle: Rolle::Pfosten,
                senkrecht: true,
                x: *x,
                z,
                d: dp,
            }));
        }
    }
    // Riegel zwischen den Pfosten unter, zwischen und über den Reihen.
    let ebene = |z: f64| lauf.felder.iter().rev().find(|f| f.unten <= z + EPS).or(lauf.felder.first()).map_or(0, |f| f.ebene);
    let mut lagen = Vec::new();
    if let (Some(a), Some(b)) = (reihen.first(), reihen.last()) {
        lagen.push([a.z[0] - riegel.breite, a.z[0]]);
        lagen.extend(reihen.windows(2).map(|w| [w[0].z[1], w[1].z[0]]));
        lagen.push([b.z[1], b.z[1] + riegel.breite]);
    }
    for z in lagen {
        for x in spalten {
            let frei = ohne(*x, rahmen.iter().filter(|l| ueberlappt(l.z, z)).map(|l| l.x));
            out.extend(frei.into_iter().map(|x| Stab {
                ebene: ebene(z[0]),
                rolle: Rolle::Riegel,
                senkrecht: false,
                x,
                z,
                d: dr,
            }));
        }
    }
    // Rahmen um jede Öffnung, am Feldrand abgeschnitten.
    for (l, r) in lauf.loecher.iter().zip(&rahmen) {
        for feld in &lauf.felder {
            let hoehe = [feld.unten, feld.oben];
            for x in [[r.x[0], l.x[0]], [l.x[1], r.x[1]]] {
                if let (Some(x), Some(z)) = (schnittmenge(x, ganz), schnittmenge(r.z, hoehe)) {
                    out.push(Stab { ebene: feld.ebene, rolle: Rolle::Rahmen, senkrecht: true, x, z, d: dp });
                }
            }
            for z in [[r.z[0], l.z[0]], [l.z[1], r.z[1]]] {
                if let (Some(x), Some(z)) = (schnittmenge(l.x, ganz), schnittmenge(z, hoehe)) {
                    out.push(Stab { ebene: feld.ebene, rolle: Rolle::Rahmen, senkrecht: false, x, z, d: dr });
                }
            }
        }
    }
    out
}
