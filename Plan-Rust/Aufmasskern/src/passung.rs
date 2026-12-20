//! Starre Einpassung in Metern. Mit jeder Lösung bleiben erste Lage, Verfeinerung
//! und unabhängige Kontrollen getrennt nachvollziehbar.
use crate::{
    wolke::{valid, Xyz},
    Result,
};
use nalgebra::{Matrix3, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
mod abgleich;
#[cfg(test)]
mod tests;
use abgleich::Cloud;
const ID: [[f64; 3]; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
const BAD: &str =
    "Keine eindeutige Lage. Drei gut verteilte Passpunkte abseits einer Geraden wählen.";
const INVALID: &str = "Der Einpassungsnachweis ist unvollständig oder widersprüchlich.";
type V = Vector3<f64>;
type M = Matrix3<f64>;
pub const MAX_SAMPLE: usize = 131072;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Rigid {
    pub rotation: [[f64; 3]; 3],
    pub offset: Xyz,
}
impl Default for Rigid {
    fn default() -> Self {
        Self {
            rotation: ID,
            offset: [0.; 3],
        }
    }
}
impl Rigid {
    pub fn map(&self, p: Xyz) -> Xyz {
        std::array::from_fn(|r| {
            self.rotation[r][0] * p[0]
                + self.rotation[r][1] * p[1]
                + self.rotation[r][2] * p[2]
                + self.offset[r]
        })
    }
    pub fn unmap(&self, p: Xyz) -> Xyz {
        std::array::from_fn(|k| {
            (0..3)
                .map(|j| self.rotation[j][k] * (p[j] - self.offset[j]))
                .sum()
        })
    }
    pub fn compose(&self, local: Self) -> Self {
        Self {
            rotation: std::array::from_fn(|r| {
                std::array::from_fn(|c| {
                    (0..3)
                        .map(|k| self.rotation[r][k] * local.rotation[k][c])
                        .sum()
                })
            }),
            offset: self.map(local.offset),
        }
    }
    pub fn validate(&self) -> Result<()> {
        let r = M::from_fn(|i, j| self.rotation[i][j]);
        if !valid(self.offset)
            || self.rotation.iter().any(|a| !valid(*a))
            || (r.transpose() * r - M::identity()).norm() > 1e-8
            || (r.determinant() - 1.).abs() > 1e-8
        {
            return Err("Die Zuordnung enthält eine Skalierung, Spiegelung oder nicht zulässige Koordinaten.".into());
        }
        Ok(())
    }
    pub fn yaw(&self) -> f64 {
        self.rotation[1][0].atan2(self.rotation[0][0]).to_degrees()
    }
}
pub fn distance(a: Xyz, b: Xyz) -> f64 {
    (V::from(a) - V::from(b)).norm()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Anchor,
    Check,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub id: String,
    pub role: Role,
    pub source: Xyz,
    pub target: Xyz,
}
impl Mark {
    pub fn difference(&self, r: Rigid) -> Xyz {
        let q = r.map(self.source);
        std::array::from_fn(|i| q[i] - self.target[i])
    }
    pub fn mm(&self, r: Rigid) -> f64 {
        distance(r.map(self.source), self.target) * 1000.
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sweep {
    pub pose: Rigid,
    pub max_mm: f64,
    pub matched: u32,
    pub kept: u32,
    pub rms_mm: f64,
    pub p95_mm: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub version: u8,
    pub marks: Vec<Mark>,
    pub source: u32,
    pub target: u32,
    pub sweeps: Vec<Sweep>,
    pub refine: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub n: usize,
    pub rms_mm: f64,
    pub max_mm: f64,
    pub outside: usize,
}

pub fn stats(marks: &[Mark], pose: Rigid, role: Role) -> Stats {
    let mut s = Stats::default();
    for m in marks.iter().filter(|m| m.role == role) {
        let e = m.mm(pose);
        s.n += 1;
        s.rms_mm += e * e;
        s.max_mm = s.max_mm.max(e);
        s.outside += (e > 20. + 1e-6) as usize;
    }
    s.rms_mm = (s.rms_mm / s.n.max(1) as f64).sqrt();
    s
}
fn validate_marks(marks: &[Mark]) -> Result<()> {
    if marks.len() > 256 || marks.iter().filter(|m| m.role == Role::Anchor).count() < 3 {
        return Err(BAD.into());
    }
    let mut ids = BTreeSet::new();
    for (i, p) in marks.iter().enumerate() {
        if p.id.trim().is_empty()
            || p.id.trim() != p.id
            || p.id.len() > 96
            || p.id.chars().any(|n| n.is_control() || ";\"=".contains(n))
            || !ids.insert(p.id.to_lowercase())
        {
            return Err("Eindeutige Namen für die Einpasspunkte verwenden.".into());
        }
        if !valid(p.source) || !valid(p.target) {
            return Err("Punkt liegt außerhalb des Koordinatenbereichs.".into());
        }
        for q in &marks[..i] {
            if distance(p.source, q.source) < 0.001 || distance(p.target, q.target) < 0.001 {
                return Err(format!(
                    "{} und {} belegen denselben Punkt. Kontrollpunkte separat messen.",
                    p.id, q.id
                ));
            }
        }
    }
    Ok(())
}
/// Gewichtete starre Zuordnung ohne Skalierung. Zentrierung relativ zur ersten Beobachtung.
fn fit(data: &[(Xyz, Xyz, f64)]) -> Result<Rigid> {
    if data.len() < 3 {
        return Err(BAD.into());
    }
    let (a, b) = (V::from(data[0].0), V::from(data[0].1));
    let (mut xx, mut yy, mut sum) = (V::zeros(), V::zeros(), 0.);
    for &(x, y, w) in data {
        xx += (V::from(x) - a) * w;
        yy += (V::from(y) - b) * w;
        sum += w;
    }
    if !sum.is_finite() || sum <= 0. {
        return Err(BAD.into());
    }
    let xbar = xx / sum;
    let ybar = yy / sum;
    let mut h = M::zeros();
    for &(x, y, w) in data {
        h += (V::from(x) - a - xbar) * (V::from(y) - b - ybar).transpose() * w;
    }
    if !h.iter().all(|n| n.is_finite()) {
        return Err(BAD.into());
    }
    let svd = h.try_svd(true, true, 1e-13, 100).ok_or(BAD)?;
    let s = svd.singular_values;
    // Fast kollineare Marken liefern auch bei winzigem Residuum keine belastbare Drehung.
    if s[1] < (s[0] * 1e-5).max(sum * 0.0001) {
        return Err(BAD.into());
    }
    let (u, v) = (svd.u.ok_or(BAD)?, svd.v_t.ok_or(BAD)?.transpose());
    let mut det = M::identity();
    if (v * u.transpose()).determinant() < 0. {
        det[(2, 2)] = -1.;
    }
    let r = v * det * u.transpose();
    let t = (b + ybar) - r * (a + xbar);
    let pose = Rigid {
        rotation: std::array::from_fn(|i| std::array::from_fn(|j| r[(i, j)])),
        offset: t.into(),
    };
    pose.validate()?;
    Ok(pose)
}
pub fn initial(marks: &[Mark]) -> Result<Rigid> {
    validate_marks(marks)?;
    let data: Vec<_> = marks
        .iter()
        .filter(|m| m.role == Role::Anchor)
        .map(|m| (m.source, m.target, 1.))
        .collect();
    let pose = fit(&data)?;
    let a = stats(marks, pose, Role::Anchor);
    if a.max_mm > 50. {
        return Err(format!("Die Passpunkte widersprechen sich um bis zu {:.1} mm. Reihenfolge und Einheiten prüfen.",a.max_mm));
    }
    Ok(pose)
}
impl Report {
    pub fn digest(&self) -> Result<String> {
        use sha2::{Digest, Sha256};
        self.validate()?;
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(self).map_err(|e| e.to_string())?)
        ))
    }
    pub fn pose(&self) -> Rigid {
        self.sweeps.last().map(|s| s.pose).unwrap_or_default()
    }
    pub fn anchors(&self) -> Stats {
        stats(&self.marks, self.pose(), Role::Anchor)
    }
    pub fn checks(&self) -> Stats {
        stats(&self.marks, self.pose(), Role::Check)
    }
    pub fn coverage(&self) -> f64 {
        self.sweeps.last().map_or(0., |s| {
            s.matched as f64 / self.source.min(self.target).max(1) as f64
        })
    }
    pub fn issue(&self) -> Option<String> {
        let c = self.checks();
        if self.anchors().outside > 0 {
            return Some("Passpunkt über 20 mm. Lage erneut prüfen.".into());
        }
        if c.n < 2 {
            return Some("Für die Lageprüfung zwei unabhängige Kontrollpunkte ergänzen.".into());
        }
        if c.outside > 0 {
            return Some(format!(
                "{} von {} Kontrollen über 20 mm. Nachmessen.",
                c.outside, c.n
            ));
        }
        if self.coverage() < 0.1 || self.sweeps.last().is_none_or(|s| s.matched < 24) {
            return Some("Zu wenig gemeinsame Scanfläche. Übergang nachmessen.".into());
        }
        None
    }
    pub fn validate(&self) -> Result<()> {
        let origin = initial(&self.marks)?;
        if self.version != 1
            || self.sweeps.is_empty()
            || self.sweeps.len() > 25
            || (!self.refine && self.sweeps.len() != 1)
            || self.source.min(self.target) == 0
            || self.source.max(self.target) > MAX_SAMPLE as u32
        {
            return Err(INVALID.into());
        }
        for (i, v) in self.sweeps.iter().enumerate() {
            v.pose.validate()?;
            if (i == 0 && !approx(v.pose, origin))
                || v.matched > self.source.min(self.target)
                || v.kept > v.matched
                || v.kept != used(v.matched as usize) as u32
                || v.max_mm != MAX_MM
                || !(0. ..=v.max_mm + 1e-6).contains(&v.p95_mm)
                || !(0. ..=v.max_mm + 1e-6).contains(&v.rms_mm)
                || (i != 0
                    && (v.kept < 12
                        || v.rms_mm > self.sweeps[i - 1].rms_mm + 1e-6
                        || stats(&self.marks, v.pose, Role::Anchor).max_mm > 50.))
            {
                return Err(INVALID.into());
            }
        }
        Ok(())
    }
}
fn approx(r: Rigid, s: Rigid) -> bool {
    distance(r.offset, s.offset) < 1e-6
        && (0..3).all(|k| distance(r.rotation[k], s.rotation[k]) < 1e-10)
}
const MAX_MM: f64 = 100.;
fn used(n: usize) -> usize {
    if n < 20 {
        n
    } else {
        n * 4 / 5
    }
}
pub fn register(
    source: &[Xyz],
    target: &[Xyz],
    marks: Vec<Mark>,
    refine: bool,
    mut progress: impl FnMut(usize) -> Result<()>,
) -> Result<Report> {
    if source.is_empty()
        || target.is_empty()
        || source.len().max(target.len()) > MAX_SAMPLE
        || source.iter().chain(target).any(|p| !valid(*p))
    {
        return Err("Eine gültige Auswahl beider Stationen ist erforderlich.".into());
    }
    progress(0)?;
    let mut pose = initial(&marks)?;
    let cloud = Cloud::new(target);
    let mut sweeps = Vec::<Sweep>::new();
    let first = stats(&marks, pose, Role::Anchor);
    for i in 0..=if refine { 24 } else { 0 } {
        progress(i)?;
        let mut pairs = cloud.pairs(source, pose, &mut || progress(i))?;
        let n = pairs.len();
        let k = used(n);
        let p95_mm = if n > 0 {
            pairs[(95 * n).div_ceil(100) - 1].2.sqrt() * 1000.
        } else {
            0.
        };
        pairs.truncate(k);
        let rms_mm = (pairs.iter().map(|p| p.2).sum::<f64>() / k.max(1) as f64).sqrt() * 1000.;
        let mut close = false;
        if let Some(prev) = sweeps.last() {
            let anchors = stats(&marks, pose, Role::Anchor);
            if k < 12
                || n * 10 < (prev.matched as usize) * 9
                || rms_mm > prev.rms_mm + 1e-9
                || anchors.max_mm > 50.
                || anchors.rms_mm > first.rms_mm + 4.
            {
                break;
            }
            close = prev.rms_mm - rms_mm < 0.0001;
        }
        sweeps.push(Sweep {
            pose,
            max_mm: MAX_MM,
            matched: n as u32,
            kept: k as u32,
            rms_mm,
            p95_mm,
        });
        if !refine || close || k < 12 || i == 24 || rms_mm < 1e-6 {
            break;
        }
        let knee = (rms_mm / 1000. * 1.5).clamp(0.001, 0.03);
        for p in &mut pairs {
            p.2 = knee / (p.2.sqrt().max(knee))
        }
        let Ok(next) = fit(&pairs) else { break };
        pose = next;
    }
    let report = Report {
        version: 1,
        source: source.len() as u32,
        target: target.len() as u32,
        marks,
        sweeps,
        refine,
    };
    report.validate()?;
    Ok(report)
}
pub fn example() -> Vec<Mark> {
    use crate::wolke::example::{local, TARGETS};
    TARGETS
        .into_iter()
        .enumerate()
        .map(|(i, target)| Mark {
            id: if i < 5 {
                format!("P{}", i + 1)
            } else {
                format!("K{}", i - 4)
            },
            role: if i < 5 { Role::Anchor } else { Role::Check },
            source: local(target),
            target,
        })
        .collect()
}
