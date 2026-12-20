//! Mehrere lokale Aufnahmen über eindeutig bezeichnete Marken verknüpfen.
//! Die erste Station ist das Projekt. Kontrollpunkte werden erst nach dem
//! Aufbau der gesamten Bezugskette ausgewertet und verändern keine Lage.
use crate::{
    passung::{self, Mark, Rigid, Role},
    wolke::{valid, Xyz},
    Result,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub mod beispiel;
#[cfg(test)]
mod tests;
pub const CAP: usize = 48;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tie {
    pub code: String,
    pub role: Role,
    pub at: Xyz,
    /// Unveränderliche Nummer einer Beobachtung in der gebundenen Bildserie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<u32>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Station {
    pub label: String,
    /// Nur bei relativen Kameraeinheiten zulassen. Ein Scan behält Meter.
    pub relative: bool,
    pub ties: Vec<Tie>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Placement {
    /// Meter je Einheit der Station, für metrische Beobachtungen immer 1.
    pub scale: f64,
    pub pose: Rigid,
    pub via: Option<usize>,
    pub steps: usize,
    pub fit_mm: f64,
}
impl Placement {
    pub fn map(&self, p: Xyz) -> Xyz {
        self.pose.map(p.map(|v| v * self.scale))
    }
    pub fn local(&self, p: Xyz) -> Xyz {
        self.pose.unmap(p).map(|v| v / self.scale)
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Residual {
    pub code: String,
    pub role: Role,
    pub delta_mm: Xyz,
    pub mm: f64,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Link {
    /// Die Reihenfolge folgt der Liste, keine Aussage über die Kettenrichtung.
    pub left: usize,
    pub right: usize,
    pub anchors: usize,
    pub controls: usize,
    pub used: bool,
    pub deltas: Vec<Residual>,
    pub warning: Option<String>,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Network {
    pub locations: Vec<Option<Placement>>,
    pub links: Vec<Link>,
    pub open: Vec<usize>,
    pub located: usize,
    pub controls: usize,
    pub within: usize,
}
impl Network {
    pub fn complete(&self) -> bool {
        self.locations.len() > 1
            && self.open.is_empty()
            && self.links.iter().all(|l| l.warning.is_none())
    }
    pub fn map(&self, i: usize, p: Xyz) -> Option<Xyz> {
        self.locations
            .get(i)?
            .map(|t| t.map(p))
            .filter(|q| valid(*q))
    }
}
pub fn name(s: &str) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.len() <= 92
        && !s.starts_with(['=', '+', '-', '@'])
        && !s.chars().any(|c| c.is_control() || ";\"".contains(c))
}
pub fn code(s: &str) -> bool {
    name(s)
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}
pub fn validate(stations: &[Station]) -> Result<()> {
    if stations.is_empty()
        || stations.len() > CAP
        || stations[0].relative
        || stations.iter().map(|s| s.ties.len()).sum::<usize>() > 4096
    {
        return Err("Ein metrischer Projektbezug und höchstens 47 weitere Bereiche mit insgesamt 4.096 Punkten sind möglich.".into());
    }
    let mut names = BTreeSet::new();
    let mut roles = BTreeMap::new();
    for s in stations {
        if !name(&s.label) || !names.insert(s.label.to_lowercase()) || s.ties.len() > 128 {
            return Err(
                "Eindeutige Bereichsnamen und höchstens 128 Punkte je Bereich verwenden.".into(),
            );
        }
        let mut keys = BTreeSet::new();
        let mut points = BTreeSet::new();
        for (i, t) in s.ties.iter().enumerate() {
            if !code(&t.code)
                || !keys.insert(t.code.to_ascii_uppercase())
                || !valid(t.at)
                || t.point.is_some_and(|n| n == 0 || !points.insert(n))
            {
                return Err(format!(
                    "{} · Je Marke genau eine gültige Nummer, Aufnahme und Koordinate verwenden.",
                    s.label
                ));
            }
            if roles
                .insert(t.code.to_ascii_uppercase(), t.role)
                .is_some_and(|v| v != t.role)
            {
                return Err(format!("{} ist bereits mit einer anderen Rolle belegt. Pass- und Kontrollpunkte trennen.",t.code));
            }
            if s.ties[..i]
                .iter()
                .any(|b| passung::distance(t.at, b.at) < if s.relative { 1e-8 } else { 0.001 })
            {
                return Err(format!(
                    "{} · {} belegt einen bereits verwendeten Ort.",
                    s.label, t.code
                ));
            }
        }
    }
    Ok(())
}
#[derive(Clone)]
struct Common {
    a: usize,
    b: usize,
    ids: Vec<[usize; 2]>,
    anchors: usize,
}
fn common(s: &[Station]) -> Vec<Common> {
    let maps: Vec<BTreeMap<_, _>> = s
        .iter()
        .map(|a| {
            a.ties
                .iter()
                .enumerate()
                .map(|(i, x)| (x.code.to_ascii_uppercase(), i))
                .collect()
        })
        .collect();
    let mut links = vec![];
    for a in 0..s.len() {
        for b in a + 1..s.len() {
            let ids: Vec<_> = maps[a]
                .iter()
                .filter_map(|(k, &i)| maps[b].get(k).map(|&j| [i, j]))
                .collect();
            if ids.is_empty() {
                continue;
            }
            let anchors = ids
                .iter()
                .filter(|[i, _]| s[a].ties[*i].role == Role::Anchor)
                .count();
            links.push(Common { a, b, ids, anchors });
        }
    }
    links
}
fn average(q: &[Mark], source: bool) -> Xyz {
    let at = |v: &Mark| if source { v.source } else { v.target };
    let p = at(&q[0]);
    std::array::from_fn(|i| p[i] + q.iter().map(|v| at(v)[i] - p[i]).sum::<f64>() / q.len() as f64)
}
fn sub(a: Xyz, b: Xyz) -> Xyz {
    std::array::from_fn(|k| a[k] - b[k])
}
fn dot(a: Xyz, b: Xyz) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn registration(raw: Vec<Mark>, free: bool) -> Result<(Rigid, f64, f64)> {
    if raw.len() < 3 {
        return Err("Mindestens drei gemeinsame Passpunkte fehlen.".into());
    }
    let mut marks = raw.clone();
    let mut k = 1.;
    if free {
        // Zuerst aus der zentrierten Streuung den Startmaßstab bestimmen.
        let a = average(&raw, true);
        let b = average(&raw, false);
        let x: Vec<_> = raw.iter().map(|v| sub(v.source, a)).collect();
        let y: Vec<_> = raw.iter().map(|v| sub(v.target, b)).collect();
        let norm = |points: &[Xyz]| points.iter().map(|&p| dot(p, p)).sum::<f64>();
        let xx = norm(&x);
        k = (norm(&y) / xx).sqrt();
        let valid = |v: f64| v.is_finite() && (1e-5..=10000.).contains(&v);
        if !valid(k) {
            return Err("Kein eindeutiger Maßstab aus den Passpunkten.".into());
        }
        for (m, r) in marks.iter_mut().zip(&raw) {
            m.source = r.source.map(|v| v * k)
        }
        let mut rotation = passung::initial(&marks)?;
        rotation.offset = [0.; 3];
        // Kleinste Quadrate in Metern. Die Rotation ist schon maßstabsfrei.
        k = x
            .iter()
            .zip(&y)
            .map(|(&s, &t)| dot(rotation.map(s), t))
            .sum::<f64>()
            / xx;
        if !valid(k) {
            return Err("Ungültiger Maßstab der Sichtstrahlen.".into());
        }
        for (m, r) in marks.iter_mut().zip(&raw) {
            m.source = r.source.map(|v| v * k)
        }
    }
    let pose = passung::initial(&marks)?;
    let err = passung::stats(&marks, pose, Role::Anchor).max_mm;
    Ok((pose, k, err))
}
fn candidate(s: &[Station], link: &Common, from: usize, reference: Placement) -> Result<Placement> {
    let target = if from == link.a { link.b } else { link.a };
    let q = link
        .ids
        .iter()
        .filter_map(|&[i, j]| {
            let (pa, pb) = (&s[link.a].ties[i], &s[link.b].ties[j]);
            if pa.role != Role::Anchor {
                return None;
            }
            let (x, y) = if from == link.a { (pa, pb) } else { (pb, pa) };
            Some(Mark {
                id: x.code.clone(),
                role: Role::Anchor,
                source: x.at,
                target: reference.map(y.at),
            })
        })
        .collect();
    let (pose, k, fit_mm) = registration(q, s[from].relative)?;
    let result = Placement {
        pose,
        scale: k,
        fit_mm,
        via: Some(target),
        steps: reference.steps + 1,
    };
    if s[from]
        .ties
        .iter()
        .filter(|p| p.role == Role::Anchor)
        .any(|p| !valid(result.map(p.at)))
    {
        return Err("Lage liegt außerhalb des Koordinatenbereichs.".into());
    }
    Ok(result)
}

/// Erweitert den Bezug schrittweise. Sind mehrere Wege gleich kurz, wird
/// die Lage mit dem kleinsten größten Passfehler verwendet, danach die mit
/// mehr Passpunkten. Auch die unbenutzten Wege werden nachgerechnet.
pub fn solve(s: &[Station], available: &[bool]) -> Result<Network> {
    validate(s)?;
    if available.len() != s.len() || !available[0] {
        return Err("Der Projektbezug fehlt.".into());
    }
    let mut loc = vec![None; s.len()];
    loc[0] = Some(Placement {
        scale: 1.,
        pose: Rigid::default(),
        via: None,
        steps: 0,
        fit_mm: 0.,
    });
    let shared = common(s);
    let mut failures = vec![None; shared.len()];
    for depth in 0..s.len() {
        let mut next = vec![None::<(Placement, usize)>; s.len()];
        for (i, l) in shared.iter().enumerate() {
            if !available[l.a] || !available[l.b] || l.anchors < 3 {
                continue;
            }
            let (new, reference) = match (loc[l.a], loc[l.b]) {
                (Some(p), None) | (None, Some(p)) if p.steps != depth => continue,
                (Some(p), None) => (l.b, p),
                (None, Some(p)) => (l.a, p),
                _ => continue,
            };
            match candidate(s, l, new, reference) {
                Err(e) => failures[i] = Some(e),
                Ok(p) => {
                    let better = next[new].is_none_or(|(old, n)| {
                        p.fit_mm < old.fit_mm - 1e-6
                            || ((p.fit_mm - old.fit_mm).abs() <= 1e-6 && l.anchors > n)
                    });
                    if better {
                        next[new] = Some((p, l.anchors))
                    }
                }
            }
        }
        let mut changed = false;
        for (i, item) in next.into_iter().enumerate() {
            if let Some((pose, _)) = item {
                loc[i] = Some(pose);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let open: Vec<_> = loc
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.is_none().then_some(i))
        .collect();
    let mut out = Network {
        located: s.len() - open.len(),
        open,
        locations: loc,
        links: vec![],
        controls: 0,
        within: 0,
    };
    for (i, l) in shared.into_iter().enumerate() {
        let count = l.ids.len() - l.anchors;
        let mut link = Link {
            left: l.a,
            right: l.b,
            anchors: l.anchors,
            controls: count,
            used: false,
            deltas: vec![],
            warning: None,
        };
        if let (Some(left), Some(right)) = (out.locations[l.a], out.locations[l.b]) {
            link.used = left.via == Some(l.b) || right.via == Some(l.a);
            for [a, b] in l.ids {
                let p = &s[l.a].ties[a];
                let q = &s[l.b].ties[b];
                let x = left.map(p.at);
                let y = right.map(q.at);
                if !valid(x) || !valid(y) {
                    return Err("Verknüpfte Marke liegt außerhalb des Koordinatenbereichs.".into());
                }
                let delta_mm = sub(y, x).map(|d| d * 1000.);
                let mm = passung::distance(x, y) * 1000.;
                if p.role == Role::Check {
                    out.controls += 1;
                    if mm <= 20. {
                        out.within += 1
                    }
                }
                link.deltas.push(Residual {
                    code: p.code.clone(),
                    role: p.role,
                    delta_mm,
                    mm,
                })
            }
            link.warning = if link
                .deltas
                .iter()
                .any(|d| d.role == Role::Anchor && d.mm > 20.)
            {
                Some(
                    if link.used {
                        "Passfehler über 20 mm."
                    } else {
                        "Widerspruch zum zweiten Weg über 20 mm."
                    }
                    .into(),
                )
            } else if link
                .deltas
                .iter()
                .any(|d| d.role == Role::Check && d.mm > 20.)
            {
                Some("Kontrollabweichung über 20 mm.".into())
            } else if link.used && count < 1 {
                Some("Unabhängige Kontrolle am Übergang fehlt.".into())
            } else {
                None
            };
        } else {
            link.warning = Some(if !available[l.a] || !available[l.b] {
                "Aufnahme fehlt oder wurde verändert.".into()
            } else if l.anchors < 3 {
                format!("{} von 3 Passpunkten vorhanden.", l.anchors)
            } else {
                failures[i]
                    .take()
                    .unwrap_or_else(|| "Keine Verbindung zum Projekt.".into())
            });
        }
        out.links.push(link);
    }
    Ok(out)
}
