//! Vertikale Einzelfedern aus den Einzugsflächen des aktuellen Schalennetzes.
use crate::{
    fem::{norm, Netz},
    system::{kreuz, minus, Körper, R},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Bettung {
    pub ks: f64,
    pub nur_druck: bool,
    pub quelle: String,
    pub grenze_kpa: Option<f64>,
    pub setzung_mm: Option<f64>,
}
impl Bettung {
    /// Gemeinsame Plausibilitätskontrolle für Bericht und 3D-Messstellen.
    /// Rz in kN, Nettoeinzugsfläche in m², uz in mm.
    pub fn knotenwerte(&self, a: f64, r: f64, uz: f64) -> Option<(f64, f64)> {
        let druck = r / a;
        let setz = -uz;
        let soll = if self.nur_druck { setz.max(0.) } else { setz } * self.ks;
        (a.is_finite()
            && a > 0.
            && druck.is_finite()
            && setz.is_finite()
            && soll.is_finite()
            && (druck - soll).abs() * a <= 1e-5 + 1e-6 * r.abs())
        .then_some((druck, setz))
    }
    pub fn anschliessen(&self, t: &Körper, m: &mut Netz, anteile: &BTreeMap<usize, f64>) -> R<()> {
        if !t.flaeche
            || t.rolle != crate::bilanz::Rolle::Tragend
            || !(0.001..=1e7).contains(&self.ks)
            || self.quelle.trim().len() < 5
            || self.quelle.len() > 2048
            || self.grenze_kpa.is_some_and(|x| !(0.001..=1e8).contains(&x))
            || self
                .setzung_mm
                .is_some_and(|x| !(0.0001..=1e5).contains(&x))
        {
            return Err(format!(
                "{} · Bettungsmodul in MN/m³, Gutachten und zulässige Vergleichswerte prüfen.",
                t.id
            ));
        }
        let z = m.punkte[*anteile.keys().next().ok_or("Bodenplatte ohne Knoten.")?][2];
        for (&i, &a) in anteile {
            if (m.punkte[i][2] - z).abs() > 1e-7 || a <= 0. || !a.is_finite() {
                return Err(format!(
                    "{} · Flächenbettung nur für horizontale Bodenplatten zulässig.",
                    t.id
                ));
            }
            if m.fix.get(&i).is_some_and(|f| f[2]) || m.federn.get(&i).is_some_and(|f| f[2] != 0.) {
                return Err(format!("{} · Vertikales Lager oder zweite Bettung am Knoten K{i}. Überlagerung klären.",t.id));
            }
            let kz = a * self.ks * 1000.;
            if !kz.is_finite() || kz <= 0. {
                return Err("Bettungsfeder unzulässig.".into());
            }
            m.lager.insert(i);
            m.fix.entry(i).or_default();
            m.federn.entry(i).or_default()[2] = kz;
            if self.nur_druck {
                m.kontakt.insert((i, 2), 1);
            }
        }
        Ok(())
    }
}
pub fn koeffizienten(m: &Netz, id: &str) -> BTreeMap<usize, f64> {
    let mut q = BTreeMap::new();
    for (ind, _, obj) in &m.schalen {
        if obj != id || ind.len() != 3 {
            continue;
        }
        let a = m.punkte[ind[0]];
        let fl = norm(kreuz(
            minus(m.punkte[ind[1]], a),
            minus(m.punkte[ind[2]], a),
        )) / 6.;
        for &i in ind {
            *q.entry(i).or_default() += fl
        }
    }
    q
}
