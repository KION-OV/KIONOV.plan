//! Stationäre, vorgegebene Entnahmen. Kein Druckabgleich und keine Auslegung.
use super::*;
use crate::netze::analyse::{segments, Segment};
use std::collections::{BTreeMap, VecDeque};
use std::f64::consts::PI;
pub(super) type Flows = BTreeMap<String, Result<Vec<Row>, String>>;
#[derive(Serialize, Debug)]
pub(super) struct Row {
    pub model: Segment,
    pub computed: [Loss; 2],
}
#[derive(Serialize, Debug)]
pub(super) struct Loss {
    pub hydraulic_m: f64,
    pub velocity_m_s: f64,
    pub reynolds: f64,
    pub friction: f64,
    pub section_pa: f64,
    pub path_pa: f64,
}
pub(super) fn factor(re: f64, relative: f64, iterations: usize) -> Result<f64, String> {
    if !re.is_finite() || re <= 0. || !(0.0..=0.1).contains(&relative) {
        return Err("Reynoldszahl oder Rauheit außerhalb des Modells.".into());
    }
    if re < 2300. {
        return Ok(64. / re);
    }
    if re < 4000. {
        return Err("Übergangsströmung. Keine eindeutige Reibungszahl.".into());
    }
    // Colebrook in 1/sqrt(f). Begrenzte Iteration ohne Ersatzwert.
    let mut inv = 7.;
    for _ in 0..iterations {
        let next = -2. * (relative / 3.7 + 2.51 * inv / re).log10();
        if (next - inv).abs() < 1e-10 {
            return Ok(1. / (next * next));
        }
        inv = next;
    }
    Err("Rohrreibung konvergiert nicht.".into())
}
pub(super) fn loss(l: &Segment, scale: f64, params: &[f64; 7]) -> Result<Loss, String> {
    let [rho_air, nu_air, rho_w, nu_w, rough, zeta, _] = *params;
    if !(l.length_m > 0. && l.design > 0. && scale > 0.) {
        return Err("Länge oder Last fehlt.".into());
    }
    let [w, h] = l.size_mm.map(|v| v * 0.001 * scale);
    let (a, d, rho, nu, q) = if l.air {
        (
            w * h,
            2. * w * h / (w + h),
            rho_air,
            nu_air,
            l.design / 3600.,
        )
    } else {
        (PI * w * w / 4., w, rho_w, nu_w, l.design / 3_600_000.)
    };
    let v = q / a;
    let re = v * d / (nu * 1e-6);
    let f = factor(re, rough * 0.001 / d, 50)?;
    let dp = (f * l.length_m / d + zeta) * rho * v * v / 2.;
    if !dp.is_finite() {
        return Err("Kein endlicher Wert.".into());
    }
    Ok(Loss {
        hydraulic_m: d,
        velocity_m_s: v,
        reynolds: re,
        friction: f,
        section_pa: dp,
        path_pa: dp,
    })
}
pub(super) fn solve(segments: Vec<Segment>, params: [f64; 7]) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    let mut out = BTreeMap::<u32, Vec<usize>>::new();
    let mut via = BTreeMap::new();
    for s in segments {
        let calc = |k: f64| loss(&s, k, &params).map_err(|e| format!("Strecke {} · {e}", s.id));
        let computed = [calc(1.)?, calc(params[6] * 0.01)?];
        if via.insert(s.child, rows.len()).is_some() {
            return Err("Mehrere Zuleitungen.".into());
        }
        out.entry(s.parent).or_default().push(rows.len());
        rows.push(Row { model: s, computed });
    }
    if rows.is_empty() {
        return Err("Keine verbundenen Strecken.".into());
    }
    let mut ready: VecDeque<_> = out
        .keys()
        .filter(|k| !via.contains_key(*k))
        .copied()
        .collect();
    let mut count = 0;
    while let Some(node) = ready.pop_front() {
        let path = via.get(&node).map_or([0.; 2], |i| {
            [rows[*i].computed[0].path_pa, rows[*i].computed[1].path_pa]
        });
        for &idx in out.get(&node).into_iter().flatten() {
            for (v, base) in rows[idx].computed.iter_mut().zip(path) {
                v.path_pa += base;
            }
            ready.push_back(rows[idx].model.child);
            count += 1;
        }
    }
    if count != rows.len() {
        return Err("Kein eindeutiger Flussweg.".into());
    }
    Ok(rows)
}
pub(super) fn calculate(d: &Doc, b: &Book, s: &Settings) -> Result<Flows, String> {
    let params = s.values(4)?;
    let branches = segments(d, b);
    if branches.is_empty() {
        return Err("Ein bestätigtes Luft- oder Flüssigkeitsnetz mit Entnahmen anlegen.".into());
    }
    Ok(branches
        .into_iter()
        .map(|(name, v)| (name, v.and_then(|rows| solve(rows, params))))
        .collect())
}
