//! BIM-22 · Eigenlast der Solaranlage auf den tragenden Dachflächen.
//!
//! PLAN liefert je Modulreihe eine Linie im Grundriss mit ihrer Summe. Hier
//! wandert sie auf die Mittelfläche der Schale und wird zur Streckenlast im
//! ständigen Lastfall. Was nicht aufgeht, steht als offener Punkt da.
use super::{ablauf::Lauf, *};
use crate::{
    fem::norm,
    polygon::{innen_xy, ringe},
    streckenlast::Linie,
    system::{kreuz, minus, Körper},
    Dachlast, Dachlinie,
};
use serde_json::Value;

/// Modulfelder im Projektkopf. Damit fällt auf, wenn eine Datei ohne PLAN
/// gelesen wurde und die Lasten deshalb fehlen.
fn felder(p: &Plan) -> usize {
    let kopf = p.bild.as_ref().and_then(|b| serde_json::from_slice::<Value>(&b.project).ok());
    kopf.and_then(|k| k["book"]["solar"]["felder"].as_array().map(Vec::len)).unwrap_or(0)
}
/// Punkt senkrecht über oder unter `p` auf der Ebene der Schale.
fn auf_schale(ring: &[Punkt], p: [f64; 2]) -> R<Punkt> {
    let a = ring[0];
    let n = (1..ring.len() - 1)
        .map(|i| kreuz(minus(ring[i], a), minus(ring[i + 1], a)))
        .max_by(|x, y| norm(*x).total_cmp(&norm(*y)))
        .ok_or("Fläche ohne Ebene")?;
    if n[2].abs() < 1e-6 * norm(n) {
        return Err("Fläche steht senkrecht".into());
    }
    Ok([p[0], p[1], a[2] - (n[0] * (p[0] - a[0]) + n[1] * (p[1] - a[1])) / n[2]])
}
fn zeile(t: &Körper, l: &Dachlinie) -> R<Last> {
    let ringe = ringe(t)?;
    let (a, b) = (auf_schale(&ringe[0], l.a)?, auf_schale(&ringe[0], l.b)?);
    // Die Enden und Punkte alle 10 cm müssen auf der Schale liegen.
    let n = (norm(minus(b, a)) / 0.1).ceil().clamp(1., 10_000.) as usize;
    for i in 0..=n {
        let f = i as f64 / n as f64;
        let q: Punkt = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f);
        if !innen_xy(&ringe[0], q) || ringe[1..].iter().any(|r| innen_xy(r, q)) {
            return Err("Modulreihe liegt nicht ganz auf der Fläche im Tragwerk".into());
        }
    }
    let linie = Linie { a, b, faktor_b: 1. };
    let last = Last {
        fall: G.into(),
        id: t.id.clone(),
        v: [0., 0., -l.kn / linie.laenge()],
        linie: Some(linie.clone()),
        ..Default::default()
    };
    linie.pruefen(&last, t)?;
    Ok(last)
}
impl Lauf<'_> {
    pub(super) fn solaranlage(&mut self) {
        let p = self.p;
        let anlagen: &[Dachlast] = p.bild.as_ref().map_or(&[], |b| &b.solar);
        if anlagen.is_empty() {
            if felder(p) > 0 {
                self.melden(
                    "solar",
                    "Das Projekt hat eine Solaranlage. Ihre Eigenlast kommt nur aus dem geöffneten PLAN-Projekt.".into(),
                    false,
                );
            }
            return;
        }
        for x in anlagen {
            let kennung = format!("solar/{}", x.id);
            let mut offen = x.offen.clone();
            let mut lasten = vec![];
            for l in &x.linien {
                let t = self.s.teile.iter().find(|t| t.id == l.bauteil);
                let r = match t {
                    None => Err(format!("{} fehlt im Tragwerk", l.bauteil)),
                    Some(t) if t.rolle != Rolle::Tragend || !t.flaeche => {
                        Err(format!("{} ist keine tragende Fläche", l.bauteil))
                    }
                    Some(t) => zeile(t, l),
                };
                match r {
                    Ok(z) => lasten.push((z, l)),
                    Err(e) if !offen.contains(&e) => offen.push(e),
                    Err(_) => {}
                }
            }
            // Ein halbes Feld wäre eine plausible, aber falsche Summe.
            if lasten.len() == x.linien.len() && !lasten.is_empty() {
                let summe: f64 = x.linien.iter().map(|l| l.kn).sum();
                self.hinweise.push(format!(
                    "{} · Eigenlast der Solaranlage {summe:.2} kN in {} Streckenlasten. {}. Eine schon von Hand erfasste Last dieser Anlage entfernen.",
                    x.name,
                    lasten.len(),
                    x.quelle
                ));
                for (z, l) in lasten {
                    self.dachlasten.insert(hash(&z), l.name.clone());
                    self.s.lasten.push(z);
                }
            } else if !lasten.is_empty() {
                offen.push("Die ganze Anlage bleibt deshalb ohne Last".into());
            }
            if !offen.is_empty() {
                self.melden(&kennung, format!("{} · {}.", x.name, offen.join(". ")), false);
            }
        }
    }
}
