//! Eine Messlücke ist nur ein Vorschlag. Die seitlichen und oberen
//! Nachweise müssen aus derselben Wand stammen. Kein automatischer Einbau.
use super::*;
#[derive(Clone, Copy)]
struct Sample<'a> {
    x: f64,
    z: f64,
    p: &'a Point,
}
fn support<'a>(
    p: &[Sample<'a>],
    vertical: bool,
    start: f64,
    end: f64,
    edge: f64,
    sign: f64,
    width: f64,
    pitch: f64,
) -> Option<(f64, Witness, u32)> {
    // Pro Zeile bzw. Spalte zählt der am nächsten gelegene Punkt der
    // flankierenden Messfläche. Ein einzelner Ausreißer definiert keine Kante.
    let bins = ((end - start) / (1.8 * pitch)).floor().clamp(4., 160.) as usize;
    let mut best: Vec<Option<(f64, f64, &Point)>> = vec![None; bins];
    for s in p {
        let (along, across) = if vertical { (s.z, s.x) } else { (s.x, s.z) };
        if along < start || along > end {
            continue;
        }
        let d = (across - edge) * sign;
        if d < -width * 0.5 || d > width * 2.7 {
            continue;
        }
        let k = (((along - start) / (end - start) * bins as f64) as usize).min(bins - 1);
        if best[k].is_none_or(|(prev, _, _)| prev > d) {
            best[k] = Some((d, across, s.p));
        }
    }
    let mut observed = best.into_iter().flatten().collect::<Vec<_>>();
    if observed.len() < 4 || observed.len() * 10 < bins * 6 {
        return None;
    }
    observed.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
    let (_, mid, p) = observed[observed.len() / 2];
    let stable = observed
        .iter()
        .filter(|x| (x.1 - mid).abs() <= pitch * 1.6)
        .count();
    if stable * 4 < observed.len() * 3 {
        return None;
    }
    Some((mid - sign * pitch * 0.5, Witness::from(p), stable as u32))
}
pub(super) fn find(w: &Wall, points: &[&Point], floor: f64) -> Vec<Opening> {
    let pitch = w.spacing;
    let width = w.length();
    let height = w.height;
    if !(0.5..=190.).contains(&width) || !(0.7..=30.).contains(&height) || points.len() < 160 {
        return Vec::new();
    }
    let nominal = (pitch * 1.5).clamp(0.018, 0.2);
    let cols = (width / nominal).floor().clamp(5., 800.) as usize;
    let rows = (height / nominal).floor().clamp(5., 500.) as usize;
    let dx = width / cols as f64;
    let dz = height / rows as f64;
    let mut samples = Vec::new();
    let mut seen = vec![false; cols * rows];
    for &p in points {
        let [x, z, _] = w.local(p.xyz, floor);
        if x < 0. || x > width || z < 0. || z > height {
            continue;
        }
        samples.push(Sample { x, z, p });
        let i = ((x / dx) as usize).min(cols - 1);
        let j = ((z / dz) as usize).min(rows - 1);
        seen[j * cols + i] = true;
    }
    let mut out = Vec::new();
    for seed in 0..seen.len() {
        if seen[seed] {
            continue;
        }
        let mut stack = vec![seed];
        seen[seed] = true;
        let (mut l, mut b, mut r, mut t) = (cols, rows, 0, 0);
        let mut count = 0usize;
        while let Some(k) = stack.pop() {
            let x = k % cols;
            let y = k / cols;
            l = l.min(x);
            r = r.max(x + 1);
            b = b.min(y);
            t = t.max(y + 1);
            count += 1;
            let mut visit = |n: usize| {
                if !seen[n] {
                    stack.push(n);
                    seen[n] = true;
                }
            };
            if x > 0 {
                visit(k - 1)
            }
            if y > 0 {
                visit(k - cols)
            }
            if x + 1 < cols {
                visit(k + 1)
            }
            if y + 1 < rows {
                visit(k + cols)
            }
        }
        if l == 0
            || r >= cols
            || t >= rows
            || r - l < 3
            || t - b < 4
            || count * 10 < 8 * (r - l) * (t - b)
        {
            continue;
        }
        let x0 = dx * l as f64;
        let x1 = dx * r as f64;
        let z0 = dz * b as f64;
        let z1 = dz * t as f64;
        if x1 - x0 < 0.18 || z1 - z0 < 0.28 {
            continue;
        }
        let flank = |x, s| {
            support(
                &samples,
                true,
                z0 + dz * 0.6,
                z1 - dz * 0.6,
                x,
                s,
                dx,
                pitch,
            )
        };
        let horizontal = |z, s| {
            support(
                &samples,
                false,
                x0 + dx * 0.6,
                x1 - dx * 0.6,
                z,
                s,
                dz,
                pitch,
            )
        };
        let Some((start, p0, n0)) = flank(x0, -1.) else {
            continue;
        };
        let Some((end, p1, n1)) = flank(x1, 1.) else {
            continue;
        };
        let Some((head, p3, n3)) = horizontal(z1, 1.) else {
            continue;
        };
        let (sill, p2, n2) = if b == 0 {
            // Eine bis zum Messrand offene Lücke ohne Bodenbezug ist
            // nur ein bodennaher Kandidat und erfordert Sichtprüfung.
            (0., None, 0)
        } else if let Some((z, q, n)) = horizontal(z0, -1.) {
            (z, Some(q), n)
        } else {
            continue;
        };
        if start < 0.04
            || end > width - 0.04
            || end - start < 0.2
            || sill < 0.
            || head - sill < 0.3
            || head > height - 0.02
        {
            continue;
        }
        if b == 0 && head < 1.4 {
            continue;
        }
        out.push(Opening {
            start,
            end,
            sill,
            head,
            step: pitch,
            evidence: [Some(p0), Some(p1), p2, Some(p3)],
            support: [n0, n1, n2, n3],
        });
        if out.len() >= 64 {
            break;
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}
