//! Relative Drehung und normierte Verschiebung zweier kalibrierter Kameras.
use super::*;
use crate::bildfolge::{epipolar, Match};
use nalgebra::{SMatrix, SVector};
const PURE:&str="Fast reine Drehung oder zu geringe Basis. Seitlich versetzte Aufnahmen mit gemeinsam sichtbarer Tiefe wählen.";
fn skew(t: V) -> M {
    M::new(0., -t.z, t.y, t.z, 0., -t.x, -t.y, t.x, 0.)
}
fn axes(t: V) -> (V, V) {
    let u = t
        .cross(&if t.z.abs() < 0.8 { V::z() } else { V::x() })
        .normalize();
    (u, t.cross(&u))
}
/// p_b = R p_a + t, |t| = 1. Die gedrehte Alternative ergibt das
/// gleiche Epipolarfeld und wird über die Sichtbarkeit entschieden.
fn decompose(f: M) -> Option<(M, V)> {
    let s = f.try_svd(true, true, 1e-13, 120)?;
    if s.singular_values[1] < s.singular_values[0] * 0.1 {
        return None;
    }
    let mut u = s.u?;
    let mut v = s.v_t?;
    if u.determinant() < 0. {
        u = -u
    }
    if v.determinant() < 0. {
        v = -v
    }
    let w = M::new(0., -1., 0., 1., 0., 0., 0., 0., 1.);
    let r = u * w * v;
    let q = u * w.transpose() * v;
    Some((
        if r.trace() > q.trace() { r } else { q },
        u.column(2).into_owned(),
    ))
}
fn approximate_rotation(p: &[Match], f: f64) -> bool {
    let mut cov = M::zeros();
    for q in p {
        cov += h(q.b).normalize() * h(q.a).normalize().transpose();
    }
    let Some(s) = cov.try_svd(true, true, 1e-12, 80) else {
        return true;
    };
    let (Some(u), Some(v)) = (s.u, s.v_t) else {
        return true;
    };
    let d = u * v;
    let r = u * M::from_diagonal(&V::new(1., 1., d.determinant().signum())) * v;
    let small = p
        .iter()
        .filter(|m| (h(m.b).normalize() - r * h(m.a).normalize()).norm() * f < 1.6)
        .count();
    small * 10 >= p.len() * 9
}
fn residual(r: &M, t: &V, q: &Match, f: f64) -> f64 {
    let y = h(q.b);
    let a = r * h(q.a);
    let b = t.cross(&a);
    let c = r.transpose() * y.cross(t);
    let d = (b.x * b.x + b.y * b.y + c.x * c.x + c.y * c.y)
        .max(1e-18)
        .sqrt();
    y.dot(&b) * f / d
}
fn cost(r: M, t: V, points: &[Match], f: f64, limit: f64) -> f64 {
    points
        .iter()
        .map(|q| (residual(&r, &t, q, f) / limit).powi(2).ln_1p())
        .sum()
}
fn refine(mut r: M, mut t: V, p: &[Match], f: f64) -> (M, V) {
    type A = SMatrix<f64, 5, 5>;
    type Vec5 = SVector<f64, 5>;
    let mut lambda = 1e-5;
    for it in 0..22 {
        let cut = if it < 5 {
            2.8
        } else if it < 11 {
            1.1
        } else {
            0.48
        };
        let (u, v) = axes(t);
        let rt = r.transpose();
        let mut hess = A::zeros();
        let mut gradient = Vec5::zeros();
        let mut before = 0.;
        for q in p {
            let a = r * h(q.a);
            let y = h(q.b);
            let d = t.cross(&a);
            let w = y.cross(&t);
            let e = rt * w;
            let factor = f
                / (d.x * d.x + d.y * d.y + e.x * e.x + e.y * e.y)
                    .max(1e-18)
                    .sqrt();
            let err = y.dot(&d) * factor;
            let g = a.cross(&w);
            let at = a.cross(&y);
            let j = Vec5::new(g.x, g.y, g.z, at.dot(&u), at.dot(&v)) * factor;
            let a = (err / cut).powi(2);
            let wt = 1. / (1. + a);
            hess += j * j.transpose() * wt;
            gradient += j * (wt * err);
            before += a.ln_1p();
        }
        let mut accepted = false;
        for _ in 0..6 {
            let mut damped = hess;
            for k in 0..5 {
                damped[(k, k)] += lambda * hess[(k, k)].max(1.)
            }
            let Some(delta) = damped.cholesky().map(|p| p.solve(&-gradient)) else {
                break;
            };
            let dr = V::new(delta[0], delta[1], delta[2]);
            let factor = 1_f64
                .min(0.10 / dr.norm())
                .min(0.35 / delta[3].hypot(delta[4]));
            let next_r = rotation(dr * factor) * r;
            let next_t = (t + factor * (delta[3] * u + delta[4] * v)).normalize();
            let new = cost(next_r, next_t, p, f, cut);
            if new < before {
                r = next_r;
                t = next_t;
                lambda = (lambda / 4.).max(1e-9);
                accepted = true;
                break;
            }
            lambda *= 8.;
        }
        if !accepted && it >= 11 {
            break;
        }
        if !accepted {
            lambda = 1e-5
        }
    }
    (r, t)
}
fn cost_inliers(e: M, p: &[Match], f: f64) -> f64 {
    p.iter()
        .map(|q| {
            let v = epipolar::error(&e, q, false) * f;
            (v * v).min(1.7 * 1.7)
        })
        .sum()
}
fn sample(random: &mut u64, n: usize) -> usize {
    *random ^= *random << 13;
    *random ^= *random >> 7;
    *random ^= *random << 17;
    *random as usize % n
}
fn rotations(p: &[Match], f: f64, check: &mut impl FnMut() -> Result<()>) -> Result<Vec<(M, V)>> {
    let mut choices = Vec::<(f64, M, V)>::new();
    let mut rng = 0x9E3779B97F4A7C15;
    for j in 0..129 {
        if j % 12 == 0 {
            check()?
        }
        let mut subset = Vec::new();
        if j != 0 {
            let mut picked = BTreeSet::new();
            for _ in 0..120 {
                if picked.len() >= 12 {
                    break;
                }
                let index = sample(&mut rng, p.len());
                if picked.insert(index) {
                    subset.push(p[index].clone())
                }
            }
        }
        let Some(mat) = epipolar::fundamental(if j == 0 { p } else { &subset }) else {
            continue;
        };
        let Some((r, t)) = decompose(mat) else {
            continue;
        };
        let rating = cost_inliers(skew(t) * r, p, f);
        if !rating.is_finite() {
            continue;
        }
        choices.push((rating, r, t));
        if choices.len() > 8 {
            choices.sort_by(|a, b| a.0.total_cmp(&b.0));
            choices.truncate(8)
        }
    }
    let mut best = Vec::new();
    for (_, r, t) in choices {
        check()?;
        let (r, t) = refine(r, t, p, f);
        let score = cost_inliers(skew(t) * r, p, f);
        best.push((score, r, t))
    }
    best.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(best.into_iter().map(|(_, r, t)| (r, t)).collect())
}
fn signs(r: M, t: V, p: &[Match], f: f64) -> Option<(Motion, f64, usize)> {
    let mut best = None::<(Motion, f64, usize)>;
    for rot in [r, (2. * t * t.transpose() - M::identity()) * r] {
        for offset in [t, -t] {
            let c = -(rot.transpose() * offset);
            let mut angles = Vec::new();
            for q in p {
                if residual(&rot, &offset, q, f).abs() > 1.5 {
                    continue;
                }
                let d = h(q.a).normalize();
                let e = rot.transpose() * h(q.b).normalize();
                let cos = d.dot(&e).clamp(-1., 1.);
                let denom = 1. - cos * cos;
                if denom < 1e-8 {
                    continue;
                }
                let z0 = (d.dot(&c) - cos * e.dot(&c)) / denom;
                let z1 = (cos * d.dot(&c) - e.dot(&c)) / denom;
                if z0 > 0. && z1 > 0. {
                    angles.push(cos.acos().to_degrees())
                }
            }
            if angles.len() < 12 || best.as_ref().is_some_and(|b| b.2 >= angles.len()) {
                continue;
            }
            angles.sort_by(f64::total_cmp);
            best = Some((
                Motion { r: rot, t: offset },
                angles[angles.len() / 2],
                angles.len(),
            ));
        }
    }
    best
}
pub(super) fn estimate(
    pair: &InputPair,
    check: &mut impl FnMut() -> Result<()>,
) -> Result<(Motion, f64, usize)> {
    let f = pair.focal();
    let p = pair
        .ties
        .iter()
        .map(|q| Match {
            a: q.a.ray,
            b: q.b.ray,
            ia: q.a.feature,
            ib: q.b.feature,
            distance: 0,
            error: 0.,
        })
        .collect::<Vec<_>>();
    if approximate_rotation(&p, f) {
        return Err(PURE.into());
    }
    let mut best = None::<(Motion, f64, usize)>;
    for (r, t) in rotations(&p, f, check)? {
        if let Some((step, angle, n)) = signs(r, t, &p, f) {
            if angle >= 0.65 && n * 3 >= p.len() * 2 && best.as_ref().is_none_or(|q| n > q.2) {
                best = Some((step, angle, n));
                if n * 10 >= p.len() * 9 {
                    break;
                }
            }
        }
    }
    best.ok_or_else(|| PURE.into())
}
