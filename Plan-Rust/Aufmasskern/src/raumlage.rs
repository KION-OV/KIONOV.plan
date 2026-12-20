//! Kalibrierte Mehrbildgeometrie einer zusammenhängenden Bildfolge.
//! Die erste Kamera ist der Ursprung. Die erste Basis ist genau 1.
//! Es gibt keinen impliziten Übergang von diesen Einheiten zu Metern.
use crate::Result;
use nalgebra::{Matrix3, Rotation3, SMatrix, SVector, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[path = "raumlage/abgleich.rs"]
mod abgleich;
#[path = "raumlage/ausgleich.rs"]
mod ausgleich;
pub use ausgleich::{adjust, Adjustment};
#[path = "raumlage/anschluss.rs"]
mod anschluss;
#[path = "raumlage/paar.rs"]
mod paar;
#[path = "raumlage/sicht.rs"]
mod sicht;
pub use sicht::Visibility;
#[path = "raumlage/spur.rs"]
mod spur;
pub use spur::Relink;
#[cfg(test)]
#[path = "raumlage/tests.rs"]
mod tests;
pub type Ray = [f64; 2];
type V = Vector3<f64>;
type M = Matrix3<f64>;
type Vec6 = SVector<f64, 6>;
type H6 = SMatrix<f64, 6, 6>;
const BAD: &str = "Die kalibrierten Bildpaare sind unvollständig oder ungültig.";
const CONNECTION:&str="Kein sicherer Anschluss zur bisherigen Kamerabahn. Mehr Zwischenbilder mit gemeinsamer Sicht oder eine andere Auswahl verwenden.";
const REJECT: f64 = 2.2;
const MIN_ANGLE: f64 = 0.5;
fn h(p: Ray) -> V {
    V::new(p[0], p[1], 1.)
}
fn rotation(v: V) -> M {
    Rotation3::new(v).into_inner()
}
fn gap(a: Ray, b: Ray, f: Ray) -> f64 {
    ((a[0] - b[0]) * f[0]).hypot((a[1] - b[1]) * f[1])
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub feature: u32,
    pub ray: Ray,
    pub pixel: Ray,
}
impl Observation {
    fn valid(self) -> bool {
        self.feature < 100_000
            && self.ray.iter().all(|v| v.abs() < 16.)
            && self
                .pixel
                .iter()
                .all(|v| v.is_finite() && *v >= -0.01 && *v <= 200_000.)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tie {
    pub id: u32,
    pub a: Observation,
    pub b: Observation,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    /// Nummer der Aufnahme in der ursprünglichen, ungefilterten Bildfolge ab 1.
    pub number: u32,
    /// Brennweiten in Pixeln in der tatsächlichen Auflösung für den Abgleich.
    pub focal: Ray,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InputPair {
    pub left: Frame,
    pub right: Frame,
    pub ties: Vec<Tie>,
    pub planar: bool,
}
impl InputPair {
    fn focal(&self) -> f64 {
        (self.left.focal[0] + self.left.focal[1] + self.right.focal[0] + self.right.focal[1]) * 0.25
    }
    fn validate(&self) -> Result<()> {
        if self.left.number == 0
            || self.right.number <= self.left.number
            || self.ties.len() < 12
            || self.ties.len() > 5000
            || [self.left, self.right]
                .iter()
                .any(|q| q.focal.iter().any(|v| !(10.0..=200000.).contains(v)))
        {
            return Err(BAD.into());
        }
        let (mut a, mut b, mut ids) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for q in &self.ties {
            if !q.a.valid()
                || !q.b.valid()
                || !a.insert(q.a.feature)
                || !b.insert(q.b.feature)
                || !ids.insert(q.id)
            {
                return Err(BAD.into());
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug)]
struct Motion {
    r: M,
    t: V,
}
impl Motion {
    fn empty() -> Self {
        Self {
            r: M::identity(),
            t: V::zeros(),
        }
    }
    fn center(&self) -> V {
        -(self.r.transpose() * self.t)
    }
    fn map(&self, p: V) -> V {
        self.r * p + self.t
    }
    fn world_dir(&self, r: Ray) -> V {
        self.r.transpose() * h(r).normalize()
    }
    fn after(&self, first: Self, scale: f64) -> Self {
        Self {
            r: self.r * first.r,
            t: self.r * first.t + self.t * scale,
        }
    }
    fn moved(&self, delta: &Vec6) -> Self {
        let d = rotation(V::new(delta[0], delta[1], delta[2]));
        Self {
            r: d * self.r,
            t: d * self.t + V::new(delta[3], delta[4], delta[5]),
        }
    }
    fn save(self, frame: Frame) -> Pose {
        Pose {
            frame,
            center: self.center().into(),
            rotation: std::array::from_fn(|r| std::array::from_fn(|c| self.r[(r, c)])),
        }
    }
    fn error(self, x: V, o: Observation, f: Ray) -> Option<f64> {
        let p = self.map(x);
        if p.z <= 1e-8 {
            return None;
        }
        Some(gap([p.x / p.z, p.y / p.z], o.ray, f))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub frame: Frame,
    pub center: [f64; 3],
    pub rotation: [[f64; 3]; 3],
}
impl Pose {
    fn motion(self) -> Motion {
        let r = M::from_fn(|i, j| self.rotation[i][j]);
        Motion {
            r,
            t: -(r * V::from(self.center)),
        }
    }
    pub fn camera(&self, p: [f64; 3]) -> [f64; 3] {
        self.motion().map(V::from(p)).into()
    }
    pub fn forward(&self) -> [f64; 3] {
        self.rotation[2]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sight {
    pub camera: usize,
    pub image: Observation,
    pub error: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub xyz: [f64; 3],
    pub views: Vec<Sight>,
    pub angle: f64,
    pub peak: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub first: u32,
    pub last: u32,
    pub links: usize,
    pub common: usize,
    pub scale: f64,
    pub initial_positive: usize,
    pub median_angle: f64,
    pub inserted: usize,
    pub extended: usize,
    pub rejected: Vec<(u32, Reason)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    Behind,
    Angle,
    Projection,
    Inconsistent,
}
impl Reason {
    pub fn label(self) -> &'static str {
        match self {
            Self::Behind => "Hinter der Kamera",
            Self::Angle => "Zu spitzer Schnittwinkel",
            Self::Projection => "Abweichung im Bild",
            Self::Inconsistent => "Widersprüchliche Beobachtung",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solution {
    pub poses: Vec<Pose>,
    pub points: Vec<Track>,
    pub steps: Vec<Step>,
}
impl Solution {
    pub fn errors(&self) -> Vec<(u32, usize, f64, f64)> {
        let mut data = vec![vec![]; self.poses.len()];
        for p in &self.points {
            for o in &p.views {
                data[o.camera].push(o.error)
            }
        }
        data.into_iter()
            .zip(&self.poses)
            .map(|(mut values, c)| {
                values.sort_by(f64::total_cmp);
                let n = values.len();
                let rms = (values.iter().map(|x| x * x).sum::<f64>() / n.max(1) as f64).sqrt();
                (
                    c.frame.number,
                    n,
                    rms,
                    values[n.saturating_mul(95).div_ceil(100).saturating_sub(1)],
                )
            })
            .collect()
    }
    pub fn rms(&self) -> f64 {
        let (mut n, mut total) = (0, 0.);
        for t in &self.points {
            for o in &t.views {
                total += o.error.powi(2);
                n += 1;
            }
        }
        (total / (n.max(1) as f64)).sqrt()
    }
    pub fn confirmed(&self) -> usize {
        self.points.iter().filter(|p| p.views.len() >= 3).count()
    }
}
fn triangulate(
    poses: &[Motion],
    frames: &[Frame],
    mut sights: Vec<Sight>,
) -> std::result::Result<Track, Reason> {
    let mut a = M::zeros();
    let mut b = V::zeros();
    let mut rays = vec![];
    let mut min = 1_f64;
    for s in &sights {
        let m = poses[s.camera];
        let dir = m.world_dir(s.image.ray);
        for &d in &rays {
            min = min.min(dir.dot(&d))
        }
        rays.push(dir);
        let w = M::identity() - dir * dir.transpose();
        a += w;
        b += w * m.center();
    }
    let angle = min.clamp(-1., 1.).acos().to_degrees();
    if angle < MIN_ANGLE {
        return Err(Reason::Angle);
    }
    let point = a.cholesky().ok_or(Reason::Angle)?.solve(&b);
    if point.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
        return Err(Reason::Angle);
    }
    let mut peak = 0_f64;
    for s in &mut sights {
        s.error = poses[s.camera]
            .error(point, s.image, frames[s.camera].focal)
            .ok_or(Reason::Behind)?;
        if !s.error.is_finite() || s.error > REJECT {
            return Err(Reason::Projection);
        }
        peak = peak.max(s.error)
    }
    Ok(Track {
        xyz: point.into(),
        views: sights,
        angle,
        peak,
    })
}
pub fn solve(pairs: &[InputPair], mut check: impl FnMut() -> Result<()>) -> Result<Solution> {
    if pairs.is_empty()
        || pairs.len() > 59
        || pairs.iter().map(|x| x.ties.len()).sum::<usize>() > 75000
    {
        return Err(BAD.into());
    }
    check()?;
    let mut frames = vec![pairs[0].left];
    let mut cams = vec![Motion::empty()];
    let mut tracks = Vec::<Track>::new();
    let mut steps = vec![];
    let mut last = BTreeMap::<u32, usize>::new();
    for (i, pair) in pairs.iter().enumerate() {
        check()?;
        pair.validate()?;
        if frames[i] != pair.left {
            return Err(BAD.into());
        }
        let issue = |reason: &str| {
            format!(
                "Bild {} → {} · {reason}",
                pair.left.number, pair.right.number
            )
        };
        if pair.planar {
            return Err(issue("Nahezu ebene Zuordnung oder Drehung. Weitere Aufnahmen mit Perspektivwechsel wählen."));
        }
        let (rel, angle, positive) = paar::estimate(pair, &mut check).map_err(|e| issue(&e))?;
        let (cam, common) = if i == 0 {
            (rel, 0)
        } else {
            anschluss::pose(pair, &tracks, &last, cams[i], rel).ok_or_else(|| issue(CONNECTION))?
        };
        let scale = (cam.center() - cams[i].center()).norm();
        if !(0.004..=200.).contains(&scale) {
            return Err(issue(CONNECTION));
        }
        let mut step = Step {
            first: pair.left.number,
            last: pair.right.number,
            links: pair.ties.len(),
            scale,
            initial_positive: positive,
            common,
            median_angle: angle,
            inserted: 0,
            extended: 0,
            rejected: vec![],
        };
        frames.push(pair.right);
        cams.push(cam);
        let mut next = BTreeMap::new();
        for tie in &pair.ties {
            let o = Sight {
                camera: i + 1,
                image: tie.b,
                error: 0.,
            };
            if let Some(&j) = last.get(&tie.a.feature) {
                let mut sights = tracks[j].views.clone();
                let d = gap(sights.last().unwrap().image.ray, tie.a.ray, pair.left.focal);
                if d > 2.6 {
                    step.rejected.push((tie.id, Reason::Inconsistent));
                    continue;
                }
                sights.push(o);
                match triangulate(&cams, &frames, sights) {
                    Ok(p) => {
                        tracks[j] = p;
                        next.insert(tie.b.feature, j);
                        step.extended += 1;
                    }
                    Err(e) => step.rejected.push((tie.id, e)),
                }
            } else {
                let a = Sight {
                    camera: i,
                    image: tie.a,
                    error: 0.,
                };
                match triangulate(&cams, &frames, vec![a, o]) {
                    Ok(p) => {
                        next.insert(tie.b.feature, tracks.len());
                        tracks.push(p);
                        step.inserted += 1;
                    }
                    Err(e) => step.rejected.push((tie.id, e)),
                }
            }
        }
        if next.len() < 12 || next.len() * 3 < pair.ties.len() || (i > 0 && step.extended < 8) {
            return Err(issue(CONNECTION));
        }
        last = next;
        steps.push(step);
    }
    let poses = cams
        .into_iter()
        .zip(frames)
        .map(|(c, f)| c.save(f))
        .collect();
    check()?;
    Ok(Solution {
        poses,
        points: tracks,
        steps,
    })
}
