//! KOD-03 · Vergleicht den Lagebezug, der für ein eigenes Fachmodell festgehalten
//! wurde, mit dem heutigen Bezug des Projekts aus KER-08. Hier wird nichts
//! umgerechnet oder eingepasst. Fremde Modelle richtet KIONOV.coordinate aus.
use crate::vermessung::{Pair, Role, System, P};
use std::collections::BTreeMap;
#[cfg(test)]
pub(super) mod tests;

/// Rechenrauschen bei Koordinaten im Millionenbereich, in Metern. Das ist keine
/// zulässige Abweichung: Jede messbare Änderung wird gemeldet.
const RAUSCHEN: f64 = 1e-6;

fn zahl(n: f64, stellen: usize) -> String {
    // Keine negative Null anzeigen.
    let klein = n.abs() < 0.5 * 10f64.powi(-(stellen as i32));
    let n = if klein { 0. } else { n };
    format!("{n:.stellen$}").replace('.', ",")
}
fn laenge(m: f64) -> String {
    if m.abs() < 1. {
        format!("{} mm", zahl(m * 1000., 3))
    } else {
        format!("{} m", zahl(m, 3))
    }
}
fn differenz(a: P, b: P) -> P {
    std::array::from_fn(|i| b[i] - a[i])
}
fn abstand(a: P, b: P) -> f64 {
    let [x, y, z] = differenz(a, b);
    x.hypot(y).hypot(z)
}
fn gleich(a: &str, b: &str) -> bool {
    a.trim().to_uppercase() == b.trim().to_uppercase()
}
fn rolle(p: &Pair) -> &'static str {
    match p.role {
        Role::Tie => "Passpunkt",
        Role::Control => "Kontrollpunkt",
    }
}
/// Ohne Kontrollpunkt ließe sich eine spätere Verschiebung nicht erkennen.
pub(super) fn verwendbar(s: &System) -> Result<(), String> {
    s.validate()?;
    if s.pairs.iter().any(|p| p.role == Role::Control) {
        Ok(())
    } else {
        Err("Der Vermessungsbezug hat keinen Kontrollpunkt. Unter Grundstück → Vermessung mindestens einen ergänzen.".into())
    }
}
/// Wanderung des lokalen Nullpunkts in Ost, Nord und Höhe, in Metern.
fn nullpunkt(alt: &System, neu: &System) -> P {
    differenz(alt.placement.map([0.; 3]), neu.placement.map([0.; 3]))
}
/// Gründe, aus denen das Fachmodell nicht mehr zur heutigen Lage passt.
pub(super) fn abweichungen(alt: &System, neu: &System) -> Vec<String> {
    let mut gruende = Vec::new();
    for (was, a, b) in [
        ("Koordinatensystem", &alt.crs, &neu.crs),
        ("Höhenbezug", &alt.height, &neu.height),
    ] {
        if !gleich(a, b) {
            gruende.push(format!("{was} geändert: festgehalten „{a}“, heute „{b}“."));
        }
    }
    // Zahlen aus verschiedenen Systemen sind nicht vergleichbar.
    if !gruende.is_empty() {
        return gruende;
    }
    let [ost, nord, hoehe] = nullpunkt(alt, neu);
    if ost.hypot(nord).hypot(hoehe) > RAUSCHEN {
        gruende.push(format!(
            "Nullpunkt abweichend: Ost {}, Nord {}, Höhe {}.",
            laenge(ost),
            laenge(nord),
            laenge(hoehe)
        ));
    }
    let drehung = 180. - (180. - neu.placement.angle + alt.placement.angle).rem_euclid(360.);
    if drehung.abs() > 1e-6 {
        gruende.push(format!("Drehung abweichend: {}°.", zahl(drehung, 6)));
    }
    if (neu.placement.scale - alt.placement.scale).abs() > 1e-9 {
        gruende.push(format!(
            "Horizontaler Maßstab geändert: festgehalten {}, heute {}.",
            zahl(alt.placement.scale, 9),
            zahl(neu.placement.scale, 9)
        ));
    }
    let heute: BTreeMap<String, &Pair> = neu
        .pairs
        .iter()
        .map(|p| (p.name.to_lowercase(), p))
        .collect();
    for p in &alt.pairs {
        let kontrolle = p.role == Role::Control;
        let Some(n) = heute.get(&p.name.to_lowercase()) else {
            if kontrolle {
                gruende.push(format!("Kontrollpunkt „{}“ fehlt.", p.name));
            }
            continue;
        };
        if kontrolle && n.role != Role::Control {
            gruende.push(format!("„{}“ ist kein Kontrollpunkt mehr.", p.name));
        }
        let (landes, lokal) = (abstand(p.grid, n.grid), abstand(p.local, n.local));
        if landes > RAUSCHEN || lokal > RAUSCHEN {
            gruende.push(format!(
                "{} „{}“ verschoben: Landeskoordinate um {}, Lage im Projekt um {}.",
                rolle(p),
                p.name,
                laenge(landes),
                laenge(lokal)
            ));
        }
    }
    gruende
}
