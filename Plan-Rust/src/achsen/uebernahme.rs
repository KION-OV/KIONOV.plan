//! Raster aus fremden Achslinien, etwa aus einer IFC-Datei. Aus den Linien
//! entstehen Ursprung, Drehung und Lagen. Bezeichnungen bleiben erhalten.
use super::auftrag::{rund, Achsort, Auftrag};
use super::{loesen, punktprodukt, R, UEBERSTAND};
use crate::kern::Pt;

/// Achslinie in der Zeichenebene.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strecke {
    pub name: String,
    pub a: Pt,
    pub b: Pt,
}

/// Größte Abweichung von parallel und rechtwinklig, etwa 0,01°.
const SCHRAEG: f64 = 2e-4;

fn richtung(s: &Strecke) -> R<Pt> {
    let l = s.a.dist(s.b);
    if !l.is_finite() || l < 1e-6 {
        return Err(format!("Achse {} hat keine Länge.", s.name));
    }
    Ok((s.b - s.a) * (1. / l))
}
fn quer(u: Pt, v: Pt) -> f64 {
    u.x * v.y - u.y * v.x
}
fn zaehlt(v: &[Strecke]) -> bool {
    v.iter().filter(|s| s.name.starts_with(|c: char| c.is_ascii_digit())).count() * 2 > v.len()
}

/// Auftrag, der ein Raster aus zwei rechtwinkligen Scharen gerader Achsen
/// übernimmt. Die Schar mit Nummern wird zu den Achsen 1, 2, 3.
pub(crate) fn aus_linien(name: &str, scharen: &[Vec<Strecke>; 2]) -> R<Auftrag> {
    let [u, v] = scharen;
    let (zahlen, buchstaben) = if zaehlt(v) && !zaehlt(u) { (v, u) } else { (u, v) };
    let erste = zahlen.first().ok_or("Das Raster hat nicht in beiden Richtungen Achsen.")?;
    let lauf = richtung(erste)?;
    for s in zahlen {
        if quer(lauf, richtung(s)?).abs() > SCHRAEG {
            return Err(format!("Achse {} läuft nicht parallel zu Achse {}.", s.name, erste.name));
        }
    }
    for s in buchstaben {
        if punktprodukt(lauf, richtung(s)?).abs() > SCHRAEG {
            return Err(format!(
                "Achse {} steht nicht im rechten Winkel zu Achse {}. Schiefwinklige Raster lassen sich nicht übernehmen.",
                s.name, erste.name
            ));
        }
    }
    // Die Nummern steigen in der Reihenfolge der Datei. Bei nur einer Achse
    // zeigt die Richtung im Plan nach rechts oder unten.
    let mut n = Pt::new(-lauf.y, lauf.x);
    let letzte = &zahlen[zahlen.len() - 1];
    let steigt = punktprodukt(letzte.a - erste.a, n);
    let zurueck = if steigt.abs() > 1e-6 { steigt < 0. } else { n.x < -1e-9 || (n.x.abs() <= 1e-9 && n.y < 0.) };
    if zurueck {
        n = n * -1.;
    }
    let grad = (n.y.atan2(n.x).to_degrees() * 1e6).round() / 1e6;
    let drehung = grad.rem_euclid(360.);
    let (sin, cos) = super::winkel(drehung);
    let (n, m) = (Pt::new(cos, sin), Pt::new(-sin, cos));
    // Lage in der Mitte der Linie, damit kleine Schrägen nicht zählen.
    let lagen = |v: &[Strecke], n: Pt| -> Vec<(f64, String)> {
        let mut out: Vec<(f64, String)> = v
            .iter()
            .map(|s| (punktprodukt((s.a + s.b) * 0.5, n), s.name.chars().filter(|c| !c.is_whitespace()).collect()))
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    };
    let (z, b) = (lagen(zahlen, n), lagen(buchstaben, m));
    let ursprung = loesen((n, z[0].0), (m, b[0].0)).ok_or("Die Achsen schneiden sich nicht.")?;
    let ueberstand = [(zahlen, m, &b), (buchstaben, n, &z)]
        .into_iter()
        .flat_map(|(v, r, quer)| {
            let (lo, hi) = (quer[0].0, quer[quer.len() - 1].0);
            v.iter().flat_map(move |s| {
                let (p, q) = (punktprodukt(s.a, r), punktprodukt(s.b, r));
                [lo - p.min(q), p.max(q) - hi]
            })
        })
        .fold(0., f64::max);
    let ueberstand = if ueberstand > 20. { UEBERSTAND } else { rund(ueberstand) };
    let orte = |v: Vec<(f64, String)>| -> Vec<Achsort> {
        let null = v[0].0;
        let namen: Vec<String> = v.iter().map(|x| x.1.clone()).collect();
        let n = v.len();
        v.into_iter()
            .enumerate()
            .map(|(i, (lage, name))| Achsort {
                lage: rund(lage - null),
                zwischen: i > 0 && i + 1 < n && zwischen(&name, &namen),
                name,
            })
            .collect()
    };
    Ok(Auftrag::Uebernehmen {
        name: name.chars().filter(|c| !c.is_control()).take(40).collect(),
        ursprung: Pt::new(rund(ursprung.x), rund(ursprung.y)),
        drehung,
        zahlen: orte(z),
        buchstaben: orte(b),
        ueberstand,
        binden: true,
    })
}

/// „2.1“ gehört zur Hauptachse „2“.
fn zwischen(name: &str, namen: &[String]) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(haupt, k)| k.parse::<u32>().is_ok() && namen.iter().any(|n| n == haupt))
}
