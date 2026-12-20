//! Anschluss des nächsten Bildes über bereits räumlich bestimmte Punkte.
//! Der Maßstab der jeweils ersten Kamerabasis wird nicht neu festgelegt.
use super::*;
type Data = (V, Observation);
fn cost(cam: Motion, p: &[Data], f: Ray, cut: f64) -> f64 {
    p.iter()
        .map(|&(x, o)| {
            let px = cam.error(x, o, f).unwrap_or(1e4);
            (px * px / (cut * cut)).ln_1p()
        })
        .sum()
}
fn update(mut cam: Motion, points: &[Data], f: Ray) -> Option<Motion> {
    let mut damp = 1e-4;
    for it in 0..28 {
        let threshold = if it < 7 {
            6.0
        } else if it < 15 {
            2.6
        } else {
            0.95
        };
        let current = cost(cam, points, f, threshold);
        let mut hess = H6::zeros();
        let mut gradient = Vec6::zeros();
        for &(x, o) in points {
            let p = cam.map(x);
            if p.z <= 1e-7 {
                continue;
            }
            let u = p.x / p.z;
            let v = p.y / p.z;
            let ex = f[0] * (u - o.ray[0]);
            let ey = f[1] * (v - o.ray[1]);
            let wt = 1. / (1. + (ex * ex + ey * ey) / (threshold * threshold));
            let jx = Vec6::new(-u * v, 1. + u * u, -v, 1. / p.z, 0., -u / p.z) * f[0];
            let jy = Vec6::new(-1. - v * v, u * v, u, 0., 1. / p.z, -v / p.z) * f[1];
            hess += wt * (jx * jx.transpose() + jy * jy.transpose());
            gradient += wt * (jx * ex + jy * ey)
        }
        let mut improvement = false;
        for _ in 0..6 {
            let mut a = hess;
            for k in 0..6 {
                a[(k, k)] += damp * hess[(k, k)].max(1.)
            }
            let delta = a.cholesky()?.solve(&-gradient);
            let guess = cam.moved(&delta);
            if cost(guess, points, f, threshold) < current {
                cam = guess;
                improvement = true;
                damp = (damp / 4.).max(1e-10);
                break;
            }
            damp *= 8.;
        }
        if !improvement {
            if it >= 15 {
                break;
            }
            damp = 1e-4
        }
    }
    Some(cam)
}
pub(super) fn pose(
    pair: &InputPair,
    tracks: &[Track],
    last: &BTreeMap<u32, usize>,
    prev: Motion,
    rel: Motion,
) -> Option<(Motion, usize)> {
    let mut common = vec![];
    let mut scales = vec![];
    for q in &pair.ties {
        let Some(&j) = last.get(&q.a.feature) else {
            continue;
        };
        let point = &tracks[j];
        let x = V::from(point.xyz);
        if gap(point.views.last()?.image.ray, q.a.ray, pair.left.focal) > 2.6 {
            continue;
        }
        let b = h(q.b.ray).normalize();
        let k = rel.t - b * rel.t.dot(&b);
        if k.norm() < 0.02 {
            continue;
        }
        let initial = rel.r * prev.map(x);
        let step = -initial.dot(&k) / k.norm_squared();
        if (0.004..200.).contains(&step) && step.is_finite() {
            scales.push(step);
        }
        common.push((x, q.b));
    }
    if scales.len() < 8 || scales.len() * 2 < common.len() {
        return None;
    }
    scales.sort_by(f64::total_cmp);
    let scale = scales[scales.len() / 2];
    let backed = scales
        .iter()
        .filter(|&&s| (s / scale - 1.).abs() < 0.24)
        .count();
    if backed < 7 || backed * 3 < scales.len() {
        return None;
    }
    let mut initial = rel.after(prev, scale);
    let focal = pair.right.focal;
    for _ in 0..2 {
        initial = update(initial, &common, focal)?;
        let n = common.len();
        let max = if n > 24 { 2.7 } else { 3.5 };
        common.retain(|&(x, o)| initial.error(x, o, focal).is_some_and(|e| e <= max));
        if common.len() < 8 || common.len() * 3 < n {
            return None;
        }
    }
    let baseline = initial.center() - prev.center();
    if baseline.norm() / scale > 1.8
        || baseline.norm() / scale < 0.6
        || baseline
            .normalize()
            .dot(&(prev.r.transpose() * rel.center()))
            < 0.8
    {
        return None;
    }
    Some((initial, common.len()))
}
