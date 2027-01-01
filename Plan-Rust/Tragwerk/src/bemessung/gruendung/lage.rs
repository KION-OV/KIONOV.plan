//! Lage der Fundamente zueinander und zur Grundstücksgrenze sowie Vergleich
//! der Fundamentlasten mit den Auflagerkräften. Beides braucht alle Vorschläge
//! und wird deshalb nach der Suche über das ganze Gebäude aufgerufen.
use super::*;
use crate::gruendung::{self as ec7, Eingabe, Fundament};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod stoss;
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
        let schnitt = schneiden(&self.ecken, &b.ecken);
        let a = flaeche(&schnitt);
        if a <= BERUEHRUNG {
            return None;
        }
        let gleiche_hoehe = self.z[0] < b.z[1] - 1e-6 && b.z[0] < self.z[1] - 1e-6;
        let was = if gleiche_hoehe {
            "überschneiden sich"
        } else {
            "liegen in verschiedenen Höhen übereinander"
        };
        let mut meldung = format!(
            "Fundamente {} und {} {was} · {} m² im Grundriss",
            self.name,
            b.name,
            format!("{a:.3}").replace('.', ",")
        );
        if self.z == b.z {
            let (f, [x, y]) = vereinigung(&self.ecken, &b.ecken, &schnitt);
            let v = f * (self.z[1] - self.z[0]);
            meldung.push_str(&format!(" · Paar ohne Doppelzählung {f:.3} m² und {v:.3} m³, Schwerpunkt X {x:.3} m, Y {y:.3} m"));
        }
        Some(meldung)
    }
}
// Erstes Flächenmoment relativ zum ersten Eckpunkt, auch bei großen
// Projektkoordinaten. Alle Ringe sind gegen den Uhrzeigersinn orientiert.
fn vereinigung(a: &[P], b: &[P], schnitt: &[P]) -> (f64, P) {
    let o = a[0];
    let mut sum = [0.; 3];
    for (p, vorzeichen) in [(a, 1.), (b, 1.), (schnitt, -1.)] {
        let lokal = |[x, y]: P| [x - o[0], y - o[1]];
        for i in 0..p.len() {
            let [x, y] = lokal(p[i]);
            let [u, v] = lokal(p[(i + 1) % p.len()]);
            let teil = vorzeichen * (x * v - y * u) / 2.;
            sum[0] += teil;
            sum[1] += teil * (x + u) / 3.;
            sum[2] += teil * (y + v) / 3.;
        }
    }
    (sum[0], [o[0] + sum[1] / sum[0], o[1] + sum[2] / sum[0]])
}
#[test]
fn str08_ecke_und_t_stoss_ohne_doppelzaehlung() {
    let a = Rechteck::neu("S1", [2., 0., 0.], 0., [4., 2.], 0.5);
    for (x, soll) in [
        (0., [13., 15.5 / 13., 8.5 / 13.]),
        (2., [12., 2., 8. / 12.]),
    ] {
        let b = Rechteck::neu("S2", [x, 1.5, 0.], 90., [3., 2.], 0.5);
        let (f, [u, v]) = vereinigung(&a.ecken, &b.ecken, &schneiden(&a.ecken, &b.ecken));
        for (z, w) in [f, u, v].into_iter().zip(soll) {
            assert!((z - w).abs() < 1e-10, "{z} {w}");
        }
    }
}
fn flaeche(p: &[P]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            (a[0] - p[0][0]) * (b[1] - p[0][1]) - (a[1] - p[0][1]) * (b[0] - p[0][0])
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
    /// Reaktionen und entgegengesetzte Sohlenlasten, global um den Ursprung.
    pub lager_xy_mz: [f64; 3],
    /// Seitliche Halter ohne senkrechte Lagerung. Auch gegenläufige
    /// Reaktionen brauchen einen zugeordneten Lastpfad.
    pub seitlich: Vec<usize>,
    pub sohlen_xy_mz: [f64; 3],
    /// Lagerknoten ohne Fundament.
    pub ohne: Vec<usize>,
    /// Lagerknoten unter mehreren Fundamenten.
    pub mehrfach: Vec<usize>,
}
/// Lokale Sohlenkräfte ins globale System zurückdrehen und Mz um den
/// gemeinsamen Ursprung bilden. Alle Größen ohne Eigengewicht der Gründung.
fn horizontal(f: &Fundament, q: &Value) -> Option<[f64; 3]> {
    let (s, c) = f.winkel.to_radians().sin_cos();
    let (u, v) = (q[0].as_f64()?, q[1].as_f64()?);
    let (x, y) = (c * u - s * v, s * u + c * v);
    Some([x, y, q[5].as_f64()? + f.ort[0] * y - f.ort[1] * x])
}
/// Vergleich je Kombination, die alle vorgeschlagenen Fundamente enthalten.
#[cfg(test)]
pub(crate) fn bilanz(a: &Auftrag, v: &[Vorschlag]) -> Vec<Bilanz> {
    mit_stoessen(a, v, &mut vec![])
}
pub(crate) fn mit_stoessen(
    a: &Auftrag,
    v: &[Vorschlag],
    paare: &mut Vec<(usize, usize, String)>,
) -> Vec<Bilanz> {
    let mut werte = vec![];
    let s = &a.stand.system;
    let lager = stelle::lagerknoten(s, a.netz);
    let alle_lager = stelle::ohne_bettung(s, a.netz);
    let mut zahl = BTreeMap::<usize, usize>::new();
    let mut summe = BTreeMap::<String, (usize, f64, [f64; 3])>::new();
    let mut fundamente = 0;
    for (index, mut e) in eingaben(v) {
        for i in 0..e.fundamente.len() {
            fundamente += 1;
            for k in e.fundamente[i].knoten.keys() {
                *zahl.entry(*k).or_default() += 1;
            }
            e.fundamente[i].stand = e.fundamente[i].schluessel(&e, a.run);
        }
        let r = ec7::ausgabe(&e, s, a.run, a.netz, a.lauf);
        for (f, sohle) in r["foundations"]
            .as_array()
            .into_iter()
            .flatten()
            .zip(&e.fundamente)
        {
            werte.push((index, sohle.clone(), f["cases"].clone()));
            // Je Kombination nur einmal, auch bei mehreren Situationen.
            let mut gesehen = BTreeSet::new();
            for q in f["cases"].as_array().into_iter().flatten() {
                let (Some(name), Some(z)) = (
                    q["sourceCombination"].as_str(),
                    q["atBaseLocal"][2].as_f64(),
                ) else {
                    continue;
                };
                let Some([hx, hy, mz]) = horizontal(sohle, &q["atBaseLocal"]) else {
                    continue;
                };
                if gesehen.insert(name) {
                    let e = summe.entry(name.into()).or_default();
                    e.0 += 1;
                    e.1 -= z;
                    for (a, b) in e.2.iter_mut().zip([hx, hy, mz]) {
                        *a -= b;
                    }
                }
            }
        }
    }
    paare.extend(stoss::paar(&werte));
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
        .filter(|(_, (n, _, _))| *n == fundamente)
        .filter_map(|(fall, (_, fundamente_kn, sohlen_xy_mz))| {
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
            let mut lager_xy_mz = [0.; 3];
            let mut seitlich = vec![];
            for (k, v) in a
                .netz
                .lager
                .iter()
                .zip(r)
                .filter(|(k, _)| alle_lager.contains(k))
            {
                if !lager.contains(k) && [v[0], v[1], v[5]].iter().any(|q| *q != 0.) {
                    seitlich.push(*k);
                }
                let [x, y, _] = a.netz.punkte[*k];
                lager_xy_mz[0] += v[0];
                lager_xy_mz[1] += v[1];
                lager_xy_mz[2] += v[5] + x * v[1] - y * v[0];
            }
            Some(Bilanz {
                fall,
                lager_xy_mz,
                seitlich,
                sohlen_xy_mz,
                auflager_kn,
                fundamente_kn,
                ohne: ohne.clone(),
                mehrfach: mehrfach.clone(),
            })
        })
        .collect()
}

#[test]
fn str08_lastpfad_gedrehte_sohle_mit_torsion() {
    let f = Fundament {
        winkel: 90.,
        ort: [4., 2., -1.],
        ..Default::default()
    };
    let q = serde_json::json!([10., -3., -500., 0., 0., 7.]);
    let [x, y, t] = horizontal(&f, &q).unwrap();
    assert!((x - 3.).abs() < 1e-10 && (y - 10.).abs() < 1e-10 && (t - 41.).abs() < 1e-10);
    assert!(horizontal(&f, &serde_json::json!([10., -3., -500.])).is_none());
}
