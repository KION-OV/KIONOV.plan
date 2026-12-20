//! Konsistenz des gespeicherten Standes gegen die konkret akzeptierten
//! Bildpaare. Eine gültige Quellnummer allein genügt nicht.
use super::*;
const ERROR:&str="Kamerabahn, Punktbeobachtungen und Bildauswahl passen nicht zusammen. Die Raumtiefe erneut berechnen.";
impl Solution {
    pub fn validate(&self, input: &[InputPair]) -> Result<()> {
        if input.is_empty()
            || input.len() > 59
            || self.poses.len() != input.len() + 1
            || self.steps.len() != input.len()
            || self.points.len() < 12
            || self.points.len() > 75000
        {
            return Err(ERROR.into());
        }
        let mut allowed = Vec::new();
        let mut counts = vec![0; input.len()];
        let mut seen = BTreeSet::new();
        for (i, p) in self.poses.iter().enumerate() {
            let c = p.motion();
            if p.frame
                != if i == 0 {
                    input[0].left
                } else {
                    input[i - 1].right
                }
                || p.center.iter().any(|a| a.abs() > 20000. || !a.is_finite())
                || c.r.iter().any(|x| !x.is_finite())
                || (c.r.transpose() * c.r - M::identity()).norm() > 1e-8
                || (c.r.determinant() - 1.).abs() > 1e-8
                || (i == 0 && ((c.r - M::identity()).norm() > 1e-8 || c.center().norm() > 1e-8))
                || (i == 1 && (c.center().norm() - 1.).abs() > 1e-7)
            {
                return Err(ERROR.into());
            }
        }
        for (i, (actual, step)) in input.iter().zip(&self.steps).enumerate() {
            actual.validate()?;
            let n = actual.ties.len();
            let delta = V::from(self.poses[i].center) - V::from(self.poses[i + 1].center);
            if actual.planar
                || actual.left != self.poses[i].frame
                || step.first != actual.left.number
                || step.last != actual.right.number
                || step.links != n
                || step.common > n
                || step.initial_positive > n
                || step.inserted > n
                || step.extended > n
                || step.inserted + step.extended + step.rejected.len() != n
                || step.inserted + step.extended < 12
                || !(0.004..=200.).contains(&step.scale)
                || (delta.norm() - step.scale).abs() > 1e-6
                || !(0.65..=180.).contains(&step.median_angle)
            {
                return Err(ERROR.into());
            }
            let drop = step.rejected.iter().map(|q| q.0).collect::<BTreeSet<_>>();
            if drop.len() != step.rejected.len() {
                return Err(ERROR.into());
            }
            let kept = actual
                .ties
                .iter()
                .filter(|q| !drop.contains(&q.id))
                .map(|q| ((q.a.feature, q.b.feature), q))
                .collect::<BTreeMap<_, _>>();
            if kept.len() + drop.len() != n {
                return Err(ERROR.into());
            }
            allowed.push(kept);
        }
        for t in &self.points {
            if t.views.len() < 2
                || t.views.len() > self.poses.len()
                || t.xyz.iter().any(|x| !x.is_finite() || x.abs() > 1e6)
                || !t.peak.is_finite()
                || !(MIN_ANGLE..=180.).contains(&t.angle)
            {
                return Err(ERROR.into());
            }
            let mut max = 0_f64;
            let mut rays = vec![];
            let mut min = 1_f64;
            for (j, a) in t.views.iter().enumerate() {
                if a.camera >= self.poses.len()
                    || !seen.insert((a.camera, a.image.feature))
                    || !a.image.valid()
                    || !a.error.is_finite()
                {
                    return Err(ERROR.into());
                }
                let c = self.poses[a.camera];
                let p = c.motion();
                let err = p
                    .error(V::from(t.xyz), a.image, c.frame.focal)
                    .ok_or(ERROR)?;
                if !err.is_finite() || err > REJECT + 1e-7 || (err - a.error).abs() > 1e-6 {
                    return Err(ERROR.into());
                }
                max = max.max(err);
                let d = p.world_dir(a.image.ray);
                for prev in &rays {
                    min = min.min(d.dot(prev))
                }
                rays.push(d);
                if j == 0 {
                    continue;
                }
                let prev = t.views[j - 1];
                if prev.camera + 1 != a.camera {
                    return Err(ERROR.into());
                }
                let obs = allowed[prev.camera]
                    .remove(&(prev.image.feature, a.image.feature))
                    .ok_or(ERROR)?;
                if j == 1 {
                    counts[prev.camera] += 1;
                    if prev.image != obs.a {
                        return Err(ERROR.into());
                    }
                } else if gap(prev.image.ray, obs.a.ray, input[prev.camera].left.focal) > 2.6 {
                    return Err(ERROR.into());
                }
                if a.image != obs.b {
                    return Err(ERROR.into());
                }
            }
            if (max - t.peak).abs() > 1e-6
                || (min.clamp(-1., 1.).acos().to_degrees() - t.angle).abs() > 1e-6
            {
                return Err(ERROR.into());
            }
        }
        if !allowed.iter().all(|v| v.is_empty())
            || !self.steps.iter().zip(counts).all(|(s, n)| s.inserted == n)
        {
            return Err(ERROR.into());
        }
        Ok(())
    }
}
