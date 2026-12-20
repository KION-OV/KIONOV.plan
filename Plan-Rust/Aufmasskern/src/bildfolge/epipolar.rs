//! Robuste Bildgeometrie ohne vorweggenommene Brennweite.
//! Eine Homografie ist eine gute Zuordnung für ebene Bereiche, aber kein Tiefennachweis.
use super::*;
use nalgebra::{Matrix3, SMatrix, SVector, SymmetricEigen, Vector3};
type M = Matrix3<f64>;
type V = Vector3<f64>;
type A = SMatrix<f64, 9, 9>;
type Row = SVector<f64, 9>;
fn h(p: P) -> V {
    V::new(p[0], p[1], 1.)
}
fn norm(p: &[Match], keys: &[usize], a: bool) -> Option<M> {
    let point = |i: usize| if a { p[i].a } else { p[i].b };
    let n = keys.len() as f64;
    let [x, y] = keys
        .iter()
        .fold([0., 0.], |[x, y], &i| [x + point(i)[0], y + point(i)[1]])
        .map(|a| a / n);
    let r = keys
        .iter()
        .map(|&i| (point(i)[0] - x).hypot(point(i)[1] - y))
        .sum::<f64>()
        / n;
    if r < 1e-10 || !r.is_finite() {
        return None;
    }
    let k = 2f64.sqrt() / r;
    Some(M::new(k, 0., -x * k, 0., k, -y * k, 0., 0., 1.))
}
fn solve(p: &[Match], keys: &[usize], planar: bool) -> Option<M> {
    if keys.len() < if planar { 4 } else { 8 } {
        return None;
    }
    let a = norm(p, keys, true)?;
    let b = norm(p, keys, false)?;
    let mut t = A::zeros();
    for &i in keys {
        let x = a * h(p[i].a);
        let y = b * h(p[i].b);
        let (u, v, r, s) = (x.x, x.y, y.x, y.y);
        if planar {
            let j = Row::from([u, v, 1., 0., 0., 0., -r * u, -r * v, -r]);
            let k = Row::from([0., 0., 0., u, v, 1., -s * u, -s * v, -s]);
            t += j * j.transpose() + k * k.transpose();
        } else {
            let j = Row::from([r * u, r * v, r, s * u, s * v, s, u, v, 1.]);
            t += j * j.transpose()
        }
    }
    let eig = SymmetricEigen::try_new(t, 1e-13, 240)?;
    let mut perm = [0, 1, 2, 3, 4, 5, 6, 7, 8];
    perm.sort_by(|&i, &j| {
        eig.eigenvalues[i]
            .abs()
            .total_cmp(&eig.eigenvalues[j].abs())
    });
    if eig.eigenvalues[perm[1]].abs() < eig.eigenvalues[perm[8]].abs() * 1e-12 {
        return None;
    }
    let f = M::from_row_slice(eig.eigenvectors.column(perm[0]).as_slice());
    let f = if planar {
        if f.determinant().abs() < 1e-10 {
            return None;
        }
        b.try_inverse()? * f * a
    } else {
        let svd = f.try_svd(true, true, 1e-13, 90)?;
        let mut s = svd.singular_values;
        if s[1] < s[0] * 1e-6 {
            return None;
        }
        s[2] = 0.;
        b.transpose() * svd.u? * M::from_diagonal(&s) * svd.v_t? * a
    };
    (f.norm() > 1e-15 && f.iter().all(|n| n.is_finite())).then(|| f / f.norm())
}
pub fn fundamental(p: &[Match]) -> Option<M> {
    solve(p, &(0..p.len()).collect::<Vec<_>>(), false)
}
pub fn error(f: &M, p: &Match, planar: bool) -> f64 {
    let l = f * h(p.a);
    if planar {
        if l.z.abs() < 1e-14 {
            return f64::INFINITY;
        }
        return (l.x / l.z - p.b[0]).hypot(l.y / l.z - p.b[1]);
    }
    let k = f.transpose() * h(p.b);
    let d = l.x * l.x + l.y * l.y + k.x * k.x + k.y * k.y;
    if d < 1e-24 {
        f64::INFINITY
    } else {
        (p.b[0] * l.x + p.b[1] * l.y + l.z).abs() / d.sqrt()
    }
}
struct Model {
    m: M,
    ids: Vec<usize>,
    cost: f64,
}
fn evaluate(p: &[Match], m: M, planar: bool) -> Model {
    let mut ids = Vec::new();
    let mut cost = 0.;
    let eps = if planar { 1.8 } else { 1.2 };
    for (i, t) in p.iter().enumerate() {
        let e = error(&m, t, planar);
        if e <= eps {
            ids.push(i);
            cost += e * e
        }
    }
    Model { m, ids, cost }
}
fn robust(
    p: &[Match],
    planar: bool,
    poll: &mut impl FnMut() -> Result<()>,
) -> Result<Option<Model>> {
    let k = if planar { 4 } else { 8 };
    let n = p.len();
    if n < k {
        return Ok(None);
    }
    let mut best = None::<Model>;
    let mut gen = 12734619u32;
    let mut cap = if planar { 96 } else { 352 };
    let mut ids = Vec::with_capacity(k);
    let mut iter = 0;
    while iter < cap {
        if iter % 8 == 0 {
            poll()?
        }
        ids.clear();
        while ids.len() < k {
            gen ^= gen << 13;
            gen ^= gen >> 17;
            gen ^= gen << 5;
            let x = (gen as usize) % n;
            if !ids.contains(&x) {
                ids.push(x)
            }
        }
        iter += 1;
        let Some(m) = solve(p, &ids, planar) else {
            continue;
        };
        let scene = evaluate(p, m, planar);
        if scene.ids.len() < k {
            continue;
        }
        if best.as_ref().is_none_or(|b| {
            scene.ids.len() > b.ids.len() || scene.ids.len() == b.ids.len() && scene.cost < b.cost
        }) {
            let ratio = scene.ids.len() as f64 / n as f64;
            let confidence = (0.001f64.ln() / (-ratio.powi(k as i32)).ln_1p()).ceil() as usize;
            cap = cap.min(confidence.max(12));
            best = Some(scene);
        }
    }
    if let Some(b) = best.as_mut() {
        for _ in 0..3 {
            let Some(m) = solve(p, &b.ids, planar) else {
                break;
            };
            let next = evaluate(p, m, planar);
            if next.ids.len() < k || next.ids.len() * 10 < b.ids.len() * 9 {
                break;
            }
            let done = next.ids == b.ids;
            *b = next;
            if done {
                break;
            }
        }
    }
    Ok(best)
}
type ResultSet = (Vec<Match>, Option<[[f64; 3]; 3]>, bool);
pub fn filter(p: &[Match], poll: &mut impl FnMut() -> Result<()>) -> Result<ResultSet> {
    if p.len() > super::LIMIT {
        return Err("Zu viele Merkmalskandidaten.".into());
    }
    if p.len() < 8 {
        return Ok((vec![], None, false));
    }
    let plane = robust(p, true, poll)?;
    let f = if plane.as_ref().is_some_and(|h| h.ids.len() == p.len()) {
        None
    } else {
        robust(p, false, poll)?
    };
    let planar = plane
        .as_ref()
        .is_some_and(|h| h.ids.len() * 100 >= 94 * f.as_ref().map_or(0, |x| x.ids.len()));
    let Some(best) = (if planar { plane } else { f }) else {
        return Ok((vec![], None, false));
    };
    let points = best
        .ids
        .into_iter()
        .map(|i| {
            let mut m = p[i].clone();
            m.error = error(&best.m, &m, planar);
            m
        })
        .collect();
    let param = (!planar).then(|| std::array::from_fn(|i| std::array::from_fn(|j| best.m[(i, j)])));
    Ok((points, param, planar))
}
