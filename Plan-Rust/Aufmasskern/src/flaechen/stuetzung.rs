use super::*;
use std::collections::HashMap;
fn basis(n: V) -> (V, V) {
    // Für Wände läuft die zweite Achse bergauf, selbst bei leichter Schiefstellung.
    let u = if n.z.abs() < 0.999 {
        V::z().cross(&n).normalize()
    } else {
        (V::x() - n * n.x).normalize()
    };
    (u, n.cross(&u).normalize())
}
fn extent(values: &[[f64; 2]], k: usize) -> f64 {
    let mut a = values.iter().map(|p| p[k]).collect::<Vec<_>>();
    a.sort_unstable_by(f64::total_cmp);
    let trim = a.len() / 50;
    a[a.len() - 1 - trim] - a[trim]
}
/// Zwei getrennte Flächen in derselben Ebene sind keine geschlossene Wand.
/// Nur räumlich benachbarte Messzellen mit Beobachtungen zusammenfassen.
pub(super) fn connected(
    samples: &[Point],
    ids: &[usize],
    p: Plane,
    t: f64,
    seed: Option<[u64; 3]>,
) -> Option<Vec<usize>> {
    let (u, v) = basis(p.n);
    let points = ids
        .iter()
        .map(|&i| {
            let d = V::from(samples[i].xyz) - p.base;
            [u.dot(&d), v.dot(&d)]
        })
        .collect::<Vec<_>>();
    let dx = extent(&points, 0);
    let dy = extent(&points, 1);
    if dx < 0.015 || dy < 0.015 {
        return None;
    }
    let gap = (2.05 * (dx * dy / ids.len() as f64).sqrt())
        .max(t * 1.5)
        .clamp(0.005, 2.);
    let key = |a: [f64; 2]| a.map(|x| (x / gap).floor() as i64);
    let mut cells = HashMap::<[i64; 2], Vec<usize>>::with_capacity(ids.len() / 2);
    for (&i, &a) in ids.iter().zip(&points) {
        cells.entry(key(a)).or_default().push(i)
    }
    let mut best = Vec::new();
    for a in points {
        let at = key(a);
        let Some(mut found) = cells.remove(&at) else {
            continue;
        };
        let mut stack = vec![at];
        while let Some([x, y]) = stack.pop() {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let q = [x + dx, y + dy];
                    if let Some(ix) = cells.remove(&q) {
                        stack.push(q);
                        found.extend(ix)
                    }
                }
            }
        }
        if found.len() < MIN {
            continue;
        }
        if let Some(seed) = seed {
            if seed
                .iter()
                .all(|&row| found.iter().any(|&i| samples[i].row == row))
            {
                best = found;
                break;
            }
        } else if found.len() > best.len() {
            best = found
        }
    }
    if best.len() < MIN {
        return None;
    }
    best.sort_unstable();
    Some(best)
}
pub(super) fn describe(
    points: &[Point],
    ids: Vec<usize>,
    p: Plane,
    t: f64,
    seeds: Option<[u64; 3]>,
) -> Option<Face> {
    let (u, v) = basis(p.n);
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut errors = Vec::with_capacity(ids.len());
    let mut uv = Vec::with_capacity(ids.len());
    let mut rows = Vec::with_capacity(ids.len());
    let mut sum = 0.;
    for i in ids {
        let d = V::from(points[i].xyz) - p.base;
        let local = [u.dot(&d), v.dot(&d)];
        let err = p.error(&points[i]);
        for k in 0..2 {
            min[k] = min[k].min(local[k]);
            max[k] = max[k].max(local[k])
        }
        errors.push(err);
        uv.push(local);
        sum += err * err;
        rows.push(points[i].row)
    }
    errors.sort_unstable_by(f64::total_cmp);
    let n = errors.len() as f64;
    let dx = max[0] - min[0];
    let dy = max[1] - min[1];
    if dx.min(dy) < 0.02 {
        return None;
    }
    let delta = (dx * dy * 5. / n).sqrt().max(t * 1.5);
    let cols = (dx / delta).round().clamp(2., 96.) as usize;
    let ny = (dy / delta).round().clamp(2., 96.) as usize;
    let mut face = Face {
        origin: p.base.into(),
        normal: p.n.into(),
        u: u.into(),
        v: v.into(),
        min,
        max,
        rows,
        seeds,
        tolerance: t,
        support: Support {
            columns: cols,
            rows: ny,
            counts: vec![0; cols * ny],
        },
        peak: *errors.last()?,
        rms: (sum / n).sqrt(),
        p95: errors[(0.95 * n).ceil() as usize - 1],
    };
    for a in uv {
        let i = face.cell(a)?;
        face.support.counts[i] += 1
    }
    face.validate().ok()?;
    Some(face)
}
