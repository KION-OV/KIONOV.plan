//! Lage der Fundamente zueinander und zur Grundstücksgrenze sowie Vergleich
//! der Fundamentlasten mit den Auflagerkräften. Beides braucht alle Vorschläge
//! und wird deshalb nach der Suche über das ganze Gebäude aufgerufen.
use super::*;
use crate::gruendung::{self as ec7, Eingabe, Fundament};
use std::collections::{BTreeMap, BTreeSet};

type P = [f64; 2];
/// Kleinere Überdeckungen in m² gelten als Berührung.
const BERUEHRUNG: f64 = 1e-6;

struct Rechteck {
    name: String,
    ecken: Vec<P>,
    /// Unterkante und Oberkante in m.
    z: P,
}
impl Rechteck {
    fn neu(name: &str, ort: [f64; 3], winkel: f64, seiten: P, dicke: f64) -> Self {
        let (s, c) = winkel.to_radians().sin_cos();
        Self {
            name: name.into(),
            ecken: [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
                .map(|[x, y]| {
                    let [u, v] = [x * seiten[0] / 2., y * seiten[1] / 2.];
                    [ort[0] + c * u - s * v, ort[1] + s * u + c * v]
                })
                .to_vec(),
            z: [ort[2], ort[2] + dicke],
        }
    }
    fn fundament(f: &Fundament) -> Self {
        Self::neu(&f.id, f.ort, f.winkel, [f.bx, f.by], f.dicke)
    }
    fn text(&self, b: &Self) -> Option<String> {
        let a = flaeche(&schneiden(&self.ecken, &b.ecken));
        if a <= BERUEHRUNG {
            return None;
        }
        let gleiche_hoehe = self.z[0] < b.z[1] - 1e-6 && b.z[0] < self.z[1] - 1e-6;
        let was = if gleiche_hoehe {
            "überschneiden sich"
        } else {
            "liegen in verschiedenen Höhen übereinander"
        };
        Some(format!(
            "Fundamente {} und {} {was} · {} m² im Grundriss",
            self.name,
            b.name,
            format!("{a:.3}").replace('.', ",")
        ))
    }
}
fn flaeche(p: &[P]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum::<f64>()
        .abs()
        / 2.
}
/// Schnittfläche eines beliebigen Rings mit einem konvexen Ring, der gegen den
/// Uhrzeigersinn läuft.
fn schneiden(ring: &[P], konvex: &[P]) -> Vec<P> {
    let mut p = ring.to_vec();
    for i in 0..konvex.len() {
        let (a, b) = (konvex[i], konvex[(i + 1) % konvex.len()]);
        let innen = |q: P| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
        let alt = std::mem::take(&mut p);
        for j in 0..alt.len() {
            let (q, r) = (alt[j], alt[(j + 1) % alt.len()]);
            let (u, v) = (innen(q), innen(r));
            if u >= 0. {
                p.push(q);
            }
            if (u > 0. && v < 0.) || (u < 0. && v > 0.) {
                let t = u / (u - v);
                p.push([q[0] + t * (r[0] - q[0]), q[1] + t * (r[1] - q[1])]);
            }
        }
    }
    p
}

/// Überschneidungen eines Kandidaten mit bereits eingetragenen Gründungen.
pub(super) fn mit_bestand(
    f: &Fundament,
    e: &Eingabe,
    p: Option<&crate::pfahlgruppe::Eingabe>,
) -> Vec<String> {
    let neu = Rechteck::fundament(f);
    let flach = e
        .fundamente
        .iter()
        .filter(|a| !a.knoten.is_empty() && a.id != f.id)
        .map(Rechteck::fundament);
    let platten = p.into_iter().flat_map(|p| &p.gruppen).map(|g| {
        let [x, y, h] = g.platte;
        Rechteck::neu(&g.id, g.ort, 0., [x, y], h)
    });
    flach
        .chain(platten)
        .filter_map(|a| neu.text(&a))
        .map(|t| format!("{t}. Lage oder Form klären."))
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lagebefund {
    /// Kennungen der betroffenen Bauteile.
    pub bauteile: Vec<String>,
    pub text: String,
}
fn eingaben(v: &[Vorschlag]) -> Vec<(usize, Eingabe)> {
    v.iter()
        .enumerate()
        .filter(|(_, v)| v.nachweis == FLACHGRUENDUNG && !v.angaben.is_empty())
        .filter_map(|(i, v)| Some((i, serde_json::from_value(v.eingabe.clone()).ok()?)))
        .collect()
}
/// Überschneidungen der vorgeschlagenen Fundamente untereinander und Überstand
/// über die Grundstücksgrenze. Jeder Befund sperrt die betroffenen Vorschläge.
/// Ohne `grenze` bleibt der Überstand ungeprüft. Das ist kein Nachweis.
pub(crate) fn lagepruefung(v: &mut [Vorschlag], grenze: Option<&[P]>) -> Vec<Lagebefund> {
    let alle: Vec<(usize, Rechteck)> = eingaben(v)
        .iter()
        .flat_map(|(i, e)| e.fundamente.iter().map(|f| (*i, Rechteck::fundament(f))))
        .collect();
    let mut befunde = vec![];
    for (k, (i, a)) in alle.iter().enumerate() {
        for (j, b) in &alle[k + 1..] {
            if let Some(t) = a.text(b) {
                befunde.push((
                    vec![*i, *j],
                    format!("{t}. Gemeinsames Fundament oder Lage klären."),
                ));
            }
        }
        if let Some(g) = grenze {
            let aussen = flaeche(&a.ecken) - flaeche(&schneiden(g, &a.ecken));
            if aussen > BERUEHRUNG {
                befunde.push((
                    vec![*i],
                    format!(
                        "Fundament {} ragt mit {} m² über die Grundstücksgrenze.",
                        a.name,
                        format!("{aussen:.3}").replace('.', ",")
                    ),
                ));
            }
        }
    }
    befunde
        .into_iter()
        .map(|(ids, text)| {
            for &i in &ids {
                anfuegen(&mut v[i].offen, [text.clone()]);
            }
            Lagebefund {
                bauteile: ids.iter().map(|&i| v[i].bauteil.clone()).collect(),
                text,
            }
        })
        .collect()
}

/// Senkrechte Lasten einer Kombination aus dem Gebäudelauf, abwärts positiv.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bilanz {
    pub fall: String,
    /// Summe der Auflagerkräfte ohne Bettung.
    pub auflager_kn: f64,
    /// Summe an den Fundamentsohlen aus dem Nachweis, ohne Fundamentgewicht.
    pub fundamente_kn: f64,
    /// Lagerknoten ohne Fundament.
    pub ohne: Vec<usize>,
    /// Lagerknoten unter mehreren Fundamenten.
    pub mehrfach: Vec<usize>,
}
/// Vergleich je Kombination, die alle vorgeschlagenen Fundamente enthalten.
pub(crate) fn bilanz(a: &Auftrag, v: &[Vorschlag]) -> Vec<Bilanz> {
    let s = &a.stand.system;
    let lager = stelle::lagerknoten(s, a.netz);
    let mut zahl = BTreeMap::<usize, usize>::new();
    let mut summe = BTreeMap::<String, (usize, f64)>::new();
    let mut fundamente = 0;
    for (_, mut e) in eingaben(v) {
        for i in 0..e.fundamente.len() {
            fundamente += 1;
            for k in e.fundamente[i].knoten.keys() {
                *zahl.entry(*k).or_default() += 1;
            }
            e.fundamente[i].stand = e.fundamente[i].schluessel(&e, a.run);
        }
        let r = ec7::ausgabe(&e, s, a.run, a.netz, a.lauf);
        for f in r["foundations"].as_array().into_iter().flatten() {
            // Je Kombination nur einmal, auch bei mehreren Situationen.
            let mut gesehen = BTreeSet::new();
            for q in f["cases"].as_array().into_iter().flatten() {
                let (Some(name), Some(z)) = (
                    q["sourceCombination"].as_str(),
                    q["atBaseLocal"][2].as_f64(),
                ) else {
                    continue;
                };
                if gesehen.insert(name) {
                    let e = summe.entry(name.into()).or_default();
                    e.0 += 1;
                    e.1 -= z;
                }
            }
        }
    }
    let ohne: Vec<_> = lager
        .iter()
        .copied()
        .filter(|k| !zahl.contains_key(k))
        .collect();
    let mehrfach: Vec<_> = zahl
        .iter()
        .filter(|(_, n)| **n > 1)
        .map(|(k, _)| *k)
        .collect();
    summe
        .into_iter()
        .filter(|(_, (n, _))| *n == fundamente)
        .filter_map(|(fall, (_, fundamente_kn))| {
            let j = a.netz.faelle.iter().position(|f| *f == fall)?;
            let r = &a.lauf.faelle.get(j)?.lager;
            let auflager_kn = a
                .netz
                .lager
                .iter()
                .zip(r)
                .filter(|(k, _)| lager.contains(k))
                .map(|(_, r)| r[2])
                .sum();
            Some(Bilanz {
                fall,
                auflager_kn,
                fundamente_kn,
                ohne: ohne.clone(),
                mehrfach: mehrfach.clone(),
            })
        })
        .collect()
}
