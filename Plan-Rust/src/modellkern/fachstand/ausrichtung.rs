//! KOD-03 · Lage einer Quelle im Projekt. Quelle und Projekt haben je einen
//! eigenen Nullpunkt. Verbunden werden sie nur über den Vermessungsbezug aus
//! KER-08. Gemeinsame Kontrollpunkte müssen das Ergebnis bestätigen. Fehlt
//! dafür eine Angabe, gibt es keine Ausrichtung, sondern eine Liste der Gründe.
use crate::vermessung::{Pair, Placement, Role, System, P};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[cfg(test)]
pub(super) mod tests;

/// Rechenrauschen bei Koordinaten im Millionenbereich, in Millimetern.
const RAUSCHEN: f64 = 1e-4;

/// Zulässige Abweichung. Sie wird immer eingegeben und braucht eine Quelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Toleranz {
    pub lage_mm: f64,
    pub hoehe_mm: f64,
    pub beleg: String,
}
impl Toleranz {
    pub fn pruefen(&self) -> Result<(), String> {
        if ![self.lage_mm, self.hoehe_mm]
            .iter()
            .all(|n| *n > 0. && *n <= 1000.)
        {
            return Err(
                "Zulässige Abweichung für Lage und Höhe zwischen 0 und 1000 mm angeben.".into(),
            );
        }
        let n = self.beleg.chars().count();
        if self.beleg.trim().is_empty() || n > 180 || self.beleg.chars().any(char::is_control) {
            return Err("Angeben, woher die zulässige Abweichung stammt.".into());
        }
        Ok(())
    }
}
/// Geprüfter Übergang von den lokalen Koordinaten der Quelle in die des Projekts.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ausrichtung {
    quelle: Placement,
    projekt: Placement,
    /// Nullpunkt der Quelle in lokalen Projektkoordinaten, in Metern.
    pub versatz: P,
    /// Drehung der Quelle im Projekt, im Plan gegen den Uhrzeigersinn, in Grad.
    pub drehung: f64,
    /// Horizontaler Maßstab der Quelle gegenüber dem Projekt.
    pub faktor: f64,
    /// Gemeinsame Kontrollpunkte, die in beiden Bezügen unabhängig sind.
    pub kontrollen: usize,
    /// Größte Abweichung aller gemeinsamen Punkte in Millimetern.
    pub lage_mm: f64,
    pub hoehe_mm: f64,
}
impl Ausrichtung {
    /// X, Y, Z der Quelle in X, Y, Z des Projekts.
    pub fn abbilden(&self, p: P) -> P {
        self.projekt.inverse(self.quelle.map(p))
    }
}
/// Lage und Höhe in Millimetern.
fn abweichung(a: P, b: P) -> (f64, f64) {
    (
        (a[0] - b[0]).hypot(a[1] - b[1]) * 1000.,
        (a[2] - b[2]).abs() * 1000.,
    )
}
pub(crate) fn zahl(n: f64, stellen: usize) -> String {
    // Keine negative Null anzeigen.
    let klein = n.abs() < 0.5 * 10f64.powi(-(stellen as i32));
    let n = if klein { 0. } else { n };
    format!("{n:.stellen$}").replace('.', ",")
}
fn mm((lage, hoehe): (f64, f64)) -> String {
    format!("Lage {} mm, Höhe {} mm", zahl(lage, 1), zahl(hoehe, 1))
}
fn gleich(a: &str, b: &str) -> bool {
    a.trim().to_uppercase() == b.trim().to_uppercase()
}
pub(crate) fn ausrichten(
    quelle: &System,
    projekt: &System,
    toleranz: &Toleranz,
) -> Result<Ausrichtung, Vec<String>> {
    let mut gruende = Vec::new();
    if let Err(e) = toleranz.pruefen() {
        gruende.push(e);
    }
    for (wer, s) in [("Quelle", quelle), ("Projekt", projekt)] {
        if let Err(e) = s.validate() {
            gruende.push(format!("Vermessungsbezug {wer}: {e}"));
        }
    }
    for (was, a, b) in [
        ("Koordinatensystem", &quelle.crs, &projekt.crs),
        ("Höhenbezug", &quelle.height, &projekt.height),
    ] {
        if !gleich(a, b) {
            gruende.push(format!(
                "{was} verschieden: Quelle „{a}“, Projekt „{b}“. Zwischen Systemen wird nicht umgerechnet."
            ));
        }
    }
    if !gruende.is_empty() {
        return Err(gruende);
    }
    let zu_gross = |(lage, hoehe): (f64, f64)| {
        lage > toleranz.lage_mm + RAUSCHEN || hoehe > toleranz.hoehe_mm + RAUSCHEN
    };
    for (wer, s) in [("der Quelle", quelle), ("des Projekts", projekt)] {
        for p in &s.pairs {
            let d = abweichung(s.placement.map(p.local), p.grid);
            if zu_gross(d) {
                let rolle = match p.role {
                    Role::Tie => "Passpunkt",
                    Role::Control => "Kontrollpunkt",
                };
                gruende.push(format!(
                    "{rolle} „{}“ passt nicht zum Bezug {wer}: {}.",
                    p.name,
                    mm(d)
                ));
            }
        }
    }
    let mut a = Ausrichtung {
        quelle: quelle.placement,
        projekt: projekt.placement,
        versatz: [0.; 3],
        drehung: 180. - (180. - quelle.placement.angle + projekt.placement.angle).rem_euclid(360.),
        faktor: quelle.placement.scale / projekt.placement.scale,
        kontrollen: 0,
        lage_mm: 0.,
        hoehe_mm: 0.,
    };
    a.versatz = a.abbilden([0.; 3]);
    let bekannt: BTreeMap<String, &Pair> = projekt
        .pairs
        .iter()
        .map(|p| (p.name.to_lowercase(), p))
        .collect();
    for q in &quelle.pairs {
        let Some(p) = bekannt.get(&q.name.to_lowercase()) else {
            continue;
        };
        // Beides prüfen: dieselbe Landeskoordinate und dieselbe Stelle im Plan.
        let landes = abweichung(q.grid, p.grid);
        let lokal = abweichung(a.abbilden(q.local), p.local);
        let d = (landes.0.max(lokal.0), landes.1.max(lokal.1));
        a.lage_mm = a.lage_mm.max(d.0);
        a.hoehe_mm = a.hoehe_mm.max(d.1);
        if q.role == Role::Control && p.role == Role::Control {
            a.kontrollen += 1;
        }
        if zu_gross(d) {
            gruende.push(format!(
                "Punkt „{}“ liegt in Quelle und Projekt an verschiedenen Stellen: {}.",
                q.name,
                mm(d)
            ));
        }
    }
    if a.kontrollen == 0 {
        gruende.push("Quelle und Projekt haben keinen gemeinsamen Kontrollpunkt. Mindestens einen Punkt mit gleicher Bezeichnung in beiden Bezügen als Kontrolle führen.".into());
    }
    // Ein anderer Maßstab würde Bauteile verzerren. Er zählt erst, wenn er sich
    // über die Ausdehnung der Messpunkte stärker auswirkt als zugelassen.
    let mitte = quelle.placement.local;
    let weite = quelle
        .pairs
        .iter()
        .map(|p| (p.local[0] - mitte[0]).hypot(p.local[1] - mitte[1]))
        .fold(0., f64::max);
    if (a.faktor - 1.).abs() * weite * 1000. > toleranz.lage_mm + RAUSCHEN {
        gruende.push(format!(
            "Horizontaler Maßstab der Quelle gegenüber dem Projekt: {}. Das Modell würde verzerrt.",
            zahl(a.faktor, 6)
        ));
    }
    if gruende.is_empty() {
        Ok(a)
    } else {
        Err(gruende)
    }
}
