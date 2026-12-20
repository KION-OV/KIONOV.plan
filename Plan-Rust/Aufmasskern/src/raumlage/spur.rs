//! Die bereits geprüften Paarungen behalten ihre Kennungen. Die Verfeinerung
//! rechnet für längere Spuren unmittelbar vom ersten Bild der Spur.
use super::*;
use crate::bildfolge::Frame as Image;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Refinement {
    pub point: usize,
    pub camera: usize,
    pub observation: Observation,
}
fn refine(
    s: &Solution,
    input: &[InputPair],
    images: &[&Image],
    mut ray: impl FnMut(usize, Ray) -> Result<Ray>,
    mut check: impl FnMut() -> Result<()>,
) -> Result<Vec<Refinement>> {
    s.validate(input)?;
    if s.poses.len() != images.len() {
        return Err(BAD.into());
    }
    let mut changes = vec![];
    let poses = s.poses.iter().map(|p| p.motion()).collect::<Vec<_>>();
    let frames = s.poses.iter().map(|p| p.frame).collect::<Vec<_>>();
    for (n, p) in s.points.iter().enumerate() {
        if n % 64 == 0 {
            check()?
        }
        if p.views.len() < 3 {
            continue;
        }
        let first = p.views[0];
        let mut obs = p.views.clone();
        let start = changes.len();
        for v in obs.iter_mut().skip(2) {
            let j = v.camera;
            if let Some(q) =
                images[first.camera].follow(images[j], first.image.pixel, v.image.pixel)
            {
                let before = v.image.pixel;
                if !(1e-8..=2.6).contains(&(q[0] - before[0]).hypot(q[1] - before[1])) {
                    continue;
                }
                let Ok(r) = ray(j, q) else { continue };
                if gap(r, v.image.ray, frames[j].focal) > 4. {
                    continue;
                }
                let candidate = Observation {
                    pixel: q,
                    ray: r,
                    feature: v.image.feature,
                };
                v.image = candidate;
                changes.push(Refinement {
                    point: n,
                    camera: j,
                    observation: candidate,
                });
            }
        }
        if changes.len() > start {
            if let Ok(refined) = triangulate(&poses, &frames, obs) {
                if refined.peak < 1.6f64.max(p.peak) {
                    continue;
                }
            }
            changes.truncate(start)
        }
    }
    Ok(changes)
}

const FAILED: &str = "Die verfeinerte Spur passt nicht zu den ursprünglichen Punktpaaren.";
/// Nur geänderte Beobachtungen und die zuvor triangulierten Spuren.
/// Der unveränderte Rest der Szene bleibt einfach gespeichert.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Relink {
    pub version: u8,
    pub changes: Vec<Refinement>,
    original: Vec<(usize, Track)>,
}
fn relink(input: &[InputPair], updates: &[Refinement]) -> Result<Vec<InputPair>> {
    if input.is_empty() || input.len() > 59 || updates.is_empty() || updates.len() > 75000 {
        return Err(FAILED.into());
    }
    let mut pairs = input.to_vec();
    let mut byframe = vec![BTreeMap::new(); pairs.len() + 1];
    let mut ids = BTreeSet::new();
    for x in updates {
        let b = x.observation;
        if x.camera < 2
            || x.camera > input.len()
            || !b.valid()
            || !ids.insert((x.point, x.camera))
            || byframe[x.camera].insert(b.feature, b).is_some()
        {
            return Err(FAILED.into());
        }
    }
    let mut found = 0;
    for (i, pair) in pairs.iter_mut().enumerate() {
        for t in &mut pair.ties {
            if let Some(&v) = byframe[i].get(&t.a.feature) {
                t.a = v
            }
            if let Some(&v) = byframe[i + 1].get(&t.b.feature) {
                if gap(t.b.pixel, v.pixel, [1.; 2]) > 2.6
                    || gap(t.b.ray, v.ray, pair.right.focal) > 4.
                {
                    return Err(FAILED.into());
                }
                found += 1;
                t.b = v
            }
        }
    }
    if found != updates.len() {
        return Err(FAILED.into());
    }
    Ok(pairs)
}
fn corrected(raw: &Solution, input: &[InputPair], updates: &[Refinement]) -> Result<Solution> {
    raw.validate(input)?;
    let pairs = relink(input, updates)?;
    let poses = raw.poses.iter().map(|p| p.motion()).collect::<Vec<_>>();
    let frames = raw.poses.iter().map(|p| p.frame).collect::<Vec<_>>();
    let mut s = raw.clone();
    let mut changed = BTreeSet::new();
    for h in updates {
        let t = s.points.get_mut(h.point).ok_or(FAILED)?;
        let v = t
            .views
            .iter_mut()
            .skip(2)
            .find(|e| e.camera == h.camera)
            .ok_or(FAILED)?;
        if v.image.feature != h.observation.feature {
            return Err(FAILED.into());
        }
        v.image = h.observation;
        changed.insert(h.point);
    }
    for j in changed {
        s.points[j] =
            triangulate(&poses, &frames, s.points[j].views.clone()).map_err(|_| FAILED)?;
    }
    s.validate(&pairs)?;
    Ok(s)
}
impl Relink {
    pub fn run(
        s: &Solution,
        input: &[InputPair],
        images: &[&Image],
        ray: impl FnMut(usize, Ray) -> Result<Ray>,
        mut check: impl FnMut() -> Result<()>,
    ) -> Result<(Solution, Self)> {
        let changes = refine(s, input, images, ray, &mut check)?;
        if changes.is_empty() {
            return Err("Keine über mehrere Bilder wiedererkannten Punkte zu verfeinern.".into());
        }
        let original = changes
            .iter()
            .map(|p| p.point)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|i| (i, s.points[i].clone()))
            .collect();
        let data = corrected(s, input, &changes)?;
        check()?;
        Ok((
            data,
            Self {
                version: 1,
                changes,
                original,
            },
        ))
    }
    pub fn pairs(&self, input: &[InputPair]) -> Result<Vec<InputPair>> {
        if self.version != 1 {
            return Err(FAILED.into());
        }
        relink(input, &self.changes)
    }
    pub fn count(&self) -> usize {
        self.original.len()
    }
    pub fn original(&self, current: &Solution, input: &[InputPair]) -> Result<Solution> {
        current.validate(&self.pairs(input)?)?;
        let ids = self
            .changes
            .iter()
            .map(|x| x.point)
            .collect::<BTreeSet<_>>();
        if ids.len() != self.original.len()
            || ids.into_iter().ne(self.original.iter().map(|(i, _)| *i))
        {
            return Err(FAILED.into());
        }
        let mut raw = current.clone();
        for (i, p) in &self.original {
            *raw.points.get_mut(*i).ok_or(FAILED)? = p.clone()
        }
        let rebuilt = corrected(&raw, input, &self.changes)?;
        // Rundungsunterschiede nach der Rücknahme des gemeinsamen Ausgleichs
        // betreffen Fehlerstatistik und Längen der Basis, nicht die Messungen.
        for (a, b) in rebuilt.points.iter().zip(&current.points) {
            if (V::from(a.xyz) - V::from(b.xyz)).norm() > 1e-7
                || a.views.len() != b.views.len()
                || a.views
                    .iter()
                    .zip(&b.views)
                    .any(|(x, y)| x.camera != y.camera || x.image != y.image)
            {
                return Err(FAILED.into());
            }
        }
        Ok(raw)
    }
}
