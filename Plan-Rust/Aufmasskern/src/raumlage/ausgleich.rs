//! Gemeinsamer Bündelausgleich in den lokal entzerrten Arbeitsbildern.
//! Feste Optik, festes erstes Kamerasystem und Einheitsbasis. Der Maßstab
//! wird nach der Ausgleichung in einer eigenen Prüfung bestimmt.
use super::*;
use nalgebra::{DMatrix, DVector};
type Cross = SMatrix<f64, 6, 3>;
const FAILED: &str =
    "Die Bildfolge lässt sich nicht stabil ausgleichen. Zuordnung, Optik und Sichtwinkel prüfen.";
const WIDTH: f64 = 0.90;
// Bei Version 2 bleibt eine kleine quadratische Komponente bestehen.
// Auch die schlechteste noch gültige Beobachtung behält Einfluss.
// Die Zahlen aus Projekten der ersten Fassung werden unverändert geprüft.
const SHARE: f64 = 0.15;
const DRIFT: f64 = 0.005;
// Als Näherung für isotrope Bildfehler repräsentiert der zweidimensionale
// RMS die Unsicherheit der Differenz zweier eindimensionaler Bildmessungen.
// Der Schnittwinkel liefert die wirksame Parallaxe, auch bei Kameradrehung.
// Der Korridor steuert nur den zweiten Lösungsversuch, keine Messfreigabe.
fn drift_limit(s: &Solution) -> f64 {
    let mut px = vec![];
    for t in s.points.iter().filter(|p| p.views.len() >= 3) {
        let x = V::from(t.xyz);
        for pair in t.views.windows(2) {
            let a = s.poses[pair[0].camera];
            let b = s.poses[pair[1].camera];
            let u = x - V::from(a.center);
            let v = x - V::from(b.center);
            let f =
                (a.frame.focal[0] + a.frame.focal[1] + b.frame.focal[0] + b.frame.focal[1]) * 0.25;
            let d = f * u.cross(&v).norm() / (u.norm() * v.norm());
            if d.is_finite() && d > 0. {
                px.push(d);
            }
        }
    }
    if px.len() < 12 {
        return DRIFT;
    }
    px.sort_by(f64::total_cmp);
    let median = (px[px.len() / 2] + px[(px.len() - 1) / 2]) * 0.5;
    (s.rms() / median).clamp(0.002, 0.015)
}
fn loss(x: f64, version: u8) -> f64 {
    let cauchy = WIDTH * WIDTH * (x * x / (WIDTH * WIDTH)).ln_1p();
    if version == 1 {
        cauchy
    } else {
        SHARE * x * x + (1. - SHARE) * cauchy
    }
}
fn cost(s: &Solution, version: u8) -> f64 {
    s.points
        .iter()
        .flat_map(|p| &p.views)
        .map(|o| loss(o.error, version))
        .sum()
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Adjustment {
    pub version: u8,
    /// Frühere Kameraorte und Punktkoordinaten, ohne die Bilddaten zu duplizieren.
    pub original_cameras: Vec<Pose>,
    pub original_points: Vec<[f64; 3]>,
    pub attempts: usize,
    pub stabilized: bool,
    pub unconstrained_shift: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drift_limit: Option<f64>,
    /// Robuste Summe für den Start und alle akzeptierten Schritte.
    pub costs: Vec<f64>,
    pub rms: Vec<f64>,
    pub before: Vec<(u32, usize, f64, f64)>,
}
/// Für annähernd frontale Bewegungen ist die gemeinsame Tiefe schwach
/// bestimmt. Bei systematischer Drift über der Bildunsicherheit stabilisiert ein
/// schwacher Tiefenterm den zweiten Versuch. Fünf Prozent relative Änderung
/// entsprechen in diesem Term einer Pixelabweichung. Keine Längenreferenz.
const WEIGHT: f64 = 20.;
fn objective(s: &Solution, start: &Solution, stabilized: bool, version: u8) -> f64 {
    let prior = if stabilized {
        s.points
            .iter()
            .zip(&start.points)
            .map(|(p, q)| {
                let z = q.xyz[2];
                if z > 0.1 {
                    (WEIGHT * (p.xyz[2] - z) / z).powi(2)
                } else {
                    0.
                }
            })
            .sum::<f64>()
    } else {
        0.
    };
    cost(s, version) + prior
}
fn median_shift(s: &Solution, start: &Solution) -> f64 {
    let mut x = s
        .points
        .iter()
        .zip(&start.points)
        .filter(|(_, q)| q.views.len() >= 3 && q.xyz[2] > 0.1)
        .map(|(p, q)| p.xyz[2] / q.xyz[2] - 1.)
        .collect::<Vec<_>>();
    x.sort_unstable_by(f64::total_cmp);
    if x.len() < 12 {
        0.
    } else {
        x[x.len() / 2]
    }
}
impl Adjustment {
    pub fn original(&self, current: &Solution, pairs: &[InputPair]) -> Result<Solution> {
        current.validate(pairs)?;
        if !matches!(self.version, 1..=3)
            || !self.unconstrained_shift.is_finite()
            || self.drift_limit.is_some() != (self.version == 3)
            || self.original_cameras.len() != current.poses.len()
            || self.original_points.len() != current.points.len()
            || self.attempts > 32
            || self.costs.is_empty()
            || self.costs.len() != self.rms.len()
            || self.costs.len() > self.attempts + 1
            || self.before.len() != current.poses.len()
            || self
                .costs
                .iter()
                .chain(&self.rms)
                .any(|n| !n.is_finite() || *n < 0.)
            || self.costs.windows(2).any(|w| w[1] >= w[0])
            || self.rms.iter().any(|&v| v > self.rms[0] + 1e-10)
            || self
                .original_cameras
                .iter()
                .zip(&current.poses)
                .any(|(a, b)| a.frame != b.frame)
        {
            return Err(FAILED.into());
        }
        let mut original = current.clone();
        original.poses.clone_from(&self.original_cameras);
        for (p, &x) in original.points.iter_mut().zip(&self.original_points) {
            p.xyz = x
        }
        refresh(&mut original)?;
        original.validate(pairs)?;
        let limit = match self.version {
            1 => 0.010,
            2 => DRIFT,
            _ => drift_limit(&original),
        };
        if self
            .drift_limit
            .is_some_and(|x| !x.is_finite() || (x - limit).abs() > 1e-10)
            || self.stabilized != (self.unconstrained_shift.abs() > limit)
        {
            return Err(FAILED.into());
        }
        for (s, k) in [(&original, 0), (current, self.rms.len() - 1)] {
            if (s.rms() - self.rms[k]).abs() > 1e-7
                || (objective(s, &original, self.stabilized, self.version) - self.costs[k]).abs()
                    > 1e-6 * (1. + self.costs[k])
            {
                return Err(FAILED.into());
            }
        }
        for (a, b) in self.before.iter().zip(original.errors()) {
            if a.0 != b.0
                || a.1 != b.1
                || !a.2.is_finite()
                || !a.3.is_finite()
                || (a.2 - b.2).abs() > 1e-7
                || (a.3 - b.3).abs() > 1e-7
            {
                return Err(FAILED.into());
            }
        }
        Ok(original)
    }
}
/// Hesse-Blöcke für einen Objektpunkt und die an ihm beteiligten Kameras.
struct Block {
    h: M,
    v: V,
    camera: Vec<(usize, Cross)>,
}
struct Normal {
    diagonal: Vec<H6>,
    rhs: Vec<Vec6>,
    points: Vec<Block>,
}
fn gradient(c: Motion, x: V, f: Ray, o: Observation) -> Result<[(Vec6, V, f64); 2]> {
    let p = c.map(x);
    if p.z <= 1e-8 {
        return Err(FAILED.into());
    }
    let u = p.x / p.z;
    let v = p.y / p.z;
    let z = p.z.recip();
    let jx = Vec6::new(-u * v, 1. + u * u, -v, z, 0., -u * z) * f[0];
    let jy = Vec6::new(-1. - v * v, u * v, u, 0., z, -v * z) * f[1];
    let kx = c.r.transpose() * V::new(z, 0., -u * z) * f[0];
    let ky = c.r.transpose() * V::new(0., z, -v * z) * f[1];
    Ok([
        (jx, kx, (o.ray[0] - u) * f[0]),
        (jy, ky, (o.ray[1] - v) * f[1]),
    ])
}
impl Normal {
    fn build(
        s: &Solution,
        prior: Option<&Solution>,
        check: &mut impl FnMut() -> Result<()>,
    ) -> Result<Self> {
        let k = s.poses.len() - 1;
        let mut n = Self {
            diagonal: vec![H6::zeros(); k],
            rhs: vec![Vec6::zeros(); k],
            points: Vec::with_capacity(s.points.len()),
        };
        let cameras = s.poses.iter().map(|p| p.motion()).collect::<Vec<_>>();
        for (idx, point) in s.points.iter().enumerate() {
            if idx % 256 == 0 {
                check()?
            }
            let x = V::from(point.xyz);
            let mut b = Block {
                h: M::zeros(),
                v: V::zeros(),
                camera: Vec::with_capacity(point.views.len()),
            };
            if let Some(start) = prior {
                let z = start.points[idx].xyz[2];
                if z > 0.1 {
                    let w = (WEIGHT / z).powi(2);
                    b.h[(2, 2)] += w;
                    b.v[2] += w * (z - x.z);
                }
            }
            for o in &point.views {
                let i = o.camera;
                let jac = gradient(cameras[i], x, s.poses[i].frame.focal, o.image)?;
                let w = SHARE + (1. - SHARE) / (1. + (o.error / WIDTH).powi(2));
                let mut cross = Cross::zeros();
                for (mut j, a, e) in jac {
                    if i == 1 {
                        let t = cameras[1].t;
                        let v = V::new(j[3], j[4], j[5]).dot(&t);
                        for d in 0..3 {
                            j[3 + d] -= t[d] * v
                        }
                    }
                    b.h += w * (a * a.transpose());
                    b.v += a * (w * e);
                    if i > 0 {
                        n.diagonal[i - 1] += w * (j * j.transpose());
                        n.rhs[i - 1] += j * (w * e);
                        cross += w * (j * a.transpose());
                    }
                }
                if i > 0 {
                    b.camera.push((i - 1, cross))
                }
            }
            n.points.push(b)
        }
        Ok(n)
    }
    fn step(
        &self,
        damping: f64,
        check: &mut impl FnMut() -> Result<()>,
    ) -> Result<(Vec<Vec6>, Vec<V>)> {
        // Erst die drei Unbekannten jedes Objektpunkts eliminieren.
        // Für 60 Kameras bleiben höchstens 354 Zeilen im dichten System.
        let count = self.diagonal.len();
        let mut lhs = DMatrix::<f64>::zeros(count * 6, count * 6);
        let mut rhs = DVector::<f64>::zeros(count * 6);
        let mut inv = Vec::with_capacity(self.points.len());
        for i in 0..count {
            for j in 0..6 {
                rhs[6 * i + j] = self.rhs[i][j];
                for k in 0..6 {
                    lhs[(6 * i + j, 6 * i + k)] = self.diagonal[i][(j, k)]
                }
                lhs[(6 * i + j, 6 * i + j)] += damping * self.diagonal[i][(j, j)].max(1.);
            }
        }
        for (i, b) in self.points.iter().enumerate() {
            if i % 256 == 0 {
                check()?
            }
            let mut h = b.h;
            for k in 0..3 {
                h[(k, k)] += damping * b.h[(k, k)].max(1e-5)
            }
            let a = h.cholesky().ok_or(FAILED)?.inverse();
            for &(j, m) in &b.camera {
                let q = m * a;
                let v = q * b.v;
                for u in 0..6 {
                    rhs[6 * j + u] -= v[u]
                }
                for &(k, r) in &b.camera {
                    let t = q * r.transpose();
                    for u in 0..6 {
                        for w in 0..6 {
                            lhs[(6 * j + u, 6 * k + w)] -= t[(u, w)];
                        }
                    }
                }
            }
            inv.push(a);
        }
        check()?;
        let dc = lhs.cholesky().ok_or(FAILED)?.solve(&rhs);
        if !dc.iter().all(|v| v.is_finite()) {
            return Err(FAILED.into());
        }
        let cameras = dc
            .as_slice()
            .chunks_exact(6)
            .map(Vec6::from_column_slice)
            .collect::<Vec<_>>();
        let mut points = Vec::with_capacity(self.points.len());
        for (b, a) in self.points.iter().zip(inv) {
            let mut v = b.v;
            for &(i, cross) in &b.camera {
                v -= cross.transpose() * cameras[i]
            }
            points.push(a * v);
        }
        Ok((cameras, points))
    }
}
fn refresh(s: &mut Solution) -> Result<()> {
    let cams = s.poses.iter().map(|p| p.motion()).collect::<Vec<_>>();
    for step in 0..s.steps.len() {
        s.steps[step].scale = (cams[step].center() - cams[step + 1].center()).norm()
    }
    for p in &mut s.points {
        let mut low = 1_f64;
        let mut directions = vec![];
        p.peak = 0.;
        for sight in &mut p.views {
            let i = sight.camera;
            let c = cams[i];
            sight.error = c
                .error(V::from(p.xyz), sight.image, s.poses[i].frame.focal)
                .ok_or(FAILED)?;
            if !sight.error.is_finite() || sight.error > REJECT {
                return Err(FAILED.into());
            }
            p.peak = p.peak.max(sight.error);
            let dir = c.world_dir(sight.image.ray);
            for prev in &directions {
                low = low.min(dir.dot(prev))
            }
            directions.push(dir);
        }
        p.angle = low.clamp(-1., 1.).acos().to_degrees();
        if p.angle < MIN_ANGLE {
            return Err(FAILED.into());
        }
    }
    Ok(())
}
fn apply(s: &Solution, poses: &[Vec6], points: &[V]) -> Result<Solution> {
    let mut next = s.clone();
    let mut scale = 1.;
    for (k, (cam, step)) in next.poses[1..].iter_mut().zip(poses).enumerate() {
        let mut d = *step;
        if k == 0 {
            let t = cam.motion().t;
            let v = V::new(d[3], d[4], d[5]).dot(&t);
            for j in 0..3 {
                d[3 + j] -= t[j] * v
            }
        }
        let mut m = cam.motion().moved(&d);
        if k == 0 {
            let base = m.t.norm();
            if !(0.8..1.25).contains(&base) {
                return Err(FAILED.into());
            }
            scale = base.recip();
        }
        m.t *= scale;
        *cam = m.save(cam.frame);
    }
    for (p, v) in next.points.iter_mut().zip(points) {
        p.xyz = ((V::from(p.xyz) + v) * scale).into()
    }
    refresh(&mut next)?;
    Ok(next)
}
/// Ausschließlich Bildbeobachtungen. Die Funktion akzeptiert weder Kontroll-
/// noch Passmaße als Eingabe und verändert die Ausgangslösung niemals.
pub fn adjust(
    initial: &Solution,
    pairs: &[InputPair],
    mut check: impl FnMut() -> Result<()>,
) -> Result<(Solution, Adjustment)> {
    check()?;
    initial.validate(pairs)?;
    let limit = drift_limit(initial);
    let (answer, mut log) = optimize(initial, pairs, &mut check, 0., limit)?;
    let drift = median_shift(&answer, initial);
    if drift.abs() > limit {
        optimize(initial, pairs, &mut check, drift, limit)
    } else {
        log.unconstrained_shift = drift;
        Ok((answer, log))
    }
}
fn optimize(
    initial: &Solution,
    pairs: &[InputPair],
    mut check: impl FnMut() -> Result<()>,
    drift: f64,
    limit: f64,
) -> Result<(Solution, Adjustment)> {
    let stabilized = drift.abs() > limit;
    let mut current = initial.clone();
    let mut record = Adjustment {
        version: 3,
        drift_limit: Some(limit),
        original_cameras: initial.poses.clone(),
        original_points: initial.points.iter().map(|p| p.xyz).collect(),
        attempts: 0,
        stabilized,
        unconstrained_shift: drift,
        costs: vec![cost(initial, 3)],
        rms: vec![initial.rms()],
        before: initial.errors(),
    };
    let mut damp = 0.0001_f64;
    let mut accepted = 0;
    while record.attempts < 30 && accepted < 16 {
        check()?;
        let norm = Normal::build(&current, stabilized.then_some(initial), &mut check)?;
        let before = *record.costs.last().unwrap();
        let mut improved = false;
        for _ in 0..6 {
            if record.attempts >= 30 {
                break;
            }
            check()?;
            record.attempts += 1;
            let (dc, dx) = norm.step(damp, &mut check)?;
            if let Ok(next) = apply(&current, &dc, &dx) {
                let after = objective(&next, initial, stabilized, 3);
                let rms = next.rms();
                if after + 1e-11 < before && rms <= record.rms[0] + 1e-12 {
                    current = next;
                    record.costs.push(after);
                    record.rms.push(rms);
                    damp = (damp * 0.25).max(1e-10);
                    accepted += 1;
                    improved = true;
                    break;
                }
            }
            damp = (damp * 6.).min(1e5)
        }
        if !improved || before - *record.costs.last().unwrap() < 1e-8 * (1. + before) {
            break;
        }
    }
    check()?;
    current.validate(pairs)?;
    Ok((current, record))
}

#[cfg(test)]
mod tests {
    #[test]
    fn drift_aus_beobachteten_bildwinkeln_bleibt_pruefbar() {
        let (pairs, _) = super::super::tests::sequence(5);
        let mut initial = solve(&pairs, || Ok(())).unwrap();
        assert_eq!(drift_limit(&initial), 0.002);
        let (sol, mut record) = adjust(&initial, &pairs, || Ok(())).unwrap();
        record.original(&sol, &pairs).unwrap();
        record.drift_limit = Some(0.004);
        assert!(record.original(&sol, &pairs).is_err());
        for v in initial.points.iter_mut().flat_map(|p| &mut p.views) {
            v.error = 1.0
        }
        let before = drift_limit(&initial);
        assert!(before > 0.002 && before <= 0.015);
        for c in &mut initial.poses {
            c.frame.focal = c.frame.focal.map(|v| v * 10.);
        }
        assert!(drift_limit(&initial) < before);
    }
    #[test]
    fn gemeinsame_korrektur_von_kamera_und_objektpunkten() {
        let (pairs, _) = super::super::tests::sequence(5);
        let true_scene = solve(&pairs, || Ok(())).unwrap();
        let mut shifted = true_scene.clone();
        let count = shifted.poses.len();
        for index in 2..count {
            shifted.poses[index].center[1] += 0.009 * (index % 2) as f64;
            shifted.poses[index].center[2] += 0.006;
        }
        for (i, p) in shifted.points.iter_mut().enumerate() {
            p.xyz[0] += 0.005 * ((i % 5) as f64 * 1.25).cos()
        }
        refresh(&mut shifted).unwrap();
        shifted.validate(&pairs).unwrap();
        assert!(shifted.rms() > 0.15);
        let (sol, _) = adjust(&shifted, &pairs, || Ok(())).unwrap();
        assert!(sol.rms() < 1e-4);
        for (p, q) in sol.poses.iter().zip(&true_scene.poses) {
            assert!((V::from(p.center) - V::from(q.center)).norm() < 0.0001)
        }
        for (p, q) in sol.points.iter().zip(&true_scene.points) {
            assert!((V::from(p.xyz) - V::from(q.xyz)).norm() < 0.001)
        }
    }
    use super::*;
    #[test]
    fn ableitungen_gegen_zentrale_differenzen() {
        let c = Motion {
            r: rotation(V::new(0.3, -0.05, 0.2)),
            t: V::new(-1., 0.4, 0.08),
        };
        let x = V::new(1.1, 0.71, 5.3);
        let f = [740., 612.];
        let obs = Observation {
            ray: [0.08, -0.02],
            pixel: [210., 290.],
            feature: 15,
        };
        let j = gradient(c, x, f, obs).unwrap();
        let delta = 1e-6;
        for row in 0..2 {
            for col in 0..9 {
                let eval = |eps: f64| {
                    let mut m = Vec6::zeros();
                    let mut p = x;
                    if col < 6 {
                        m[col] = eps
                    } else {
                        p[col - 6] += eps
                    }
                    let a = c.moved(&m).map(p);
                    f[row] * (a[row] / a.z - obs.ray[row])
                };
                let ref_ = (eval(delta) - eval(-delta)) / (2. * delta);
                let closed = if col < 6 {
                    j[row].0[col]
                } else {
                    j[row].1[col - 6]
                };
                assert!((ref_ - closed).abs() < 2e-6);
            }
        }
    }
}
