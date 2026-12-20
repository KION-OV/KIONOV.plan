use super::*;
type FacePoints<'a> = (Surface, Vec<&'a Point>);
pub(super) fn simple(points: &[Xy]) -> bool {
    let n = points.len();
    if n < 3 || points.iter().flatten().any(|v| !v.is_finite()) {
        return false;
    }
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        if len(minus(b, a)) < 0.035 {
            return false;
        }
        for j in i + 1..n {
            if j == i + 1 || i == 0 && j + 1 == n {
                continue;
            }
            let c = points[j];
            let d = points[(j + 1) % n];
            let line = |a, b, p| det(minus(b, a), minus(p, a));
            let bound = |i: usize| {
                a[i].max(b[i]) + 1e-8 >= c[i].min(d[i]) && c[i].max(d[i]) + 1e-8 >= a[i].min(b[i])
            };
            if bound(0)
                && bound(1)
                && line(a, b, c) * line(a, b, d) <= 1e-12
                && line(c, d, a) * line(c, d, b) <= 1e-12
            {
                return false;
            }
        }
    }
    true
}
fn quantile(mut data: Vec<f64>, p: f64) -> f64 {
    data.sort_unstable_by(f64::total_cmp);
    data[((data.len() - 1) as f64 * p).round() as usize]
}
fn on_wall(surface: &Surface, p: &Point, z: f64) -> Xy {
    let n = xy(surface.normal);
    let at = xy(surface.origin);
    let d = dot(minus(xy(p.xyz), at), n) + (z - surface.origin[2]) * surface.normal[2];
    minus(xy(p.xyz), mul(n, d / dot(n, n)))
}
fn outline(surface: &Surface, pts: &[&Point], floor: f64) -> Option<Wall> {
    let u = unit(left(xy(surface.normal)));
    let mut ranked = pts
        .iter()
        .map(|p| {
            let v = on_wall(surface, p, floor);
            (dot(minus(v, xy(surface.origin)), u), v, *p)
        })
        .collect::<Vec<_>>();
    ranked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let trim = (pts.len() / 800).min(12);
    let first = ranked[trim];
    let last = ranked[ranked.len() - trim - 1];
    let span = last.0 - first.0;
    let low = quantile(pts.iter().map(|p| p.xyz[2]).collect(), 0.002);
    let high = quantile(pts.iter().map(|p| p.xyz[2]).collect(), 0.998);
    if span < 0.20 || high - low < 0.7 || span > 300. || high - low > 50. {
        return None;
    }
    let pitch = (span * (high - low) / pts.len() as f64)
        .sqrt()
        .clamp(0.003, 0.2);
    let top = *pts
        .iter()
        .min_by(|p, q| (p.xyz[2] - high).abs().total_cmp(&(q.xyz[2] - high).abs()))?;
    Some(Wall {
        plane: surface.clone(),
        a: first.1,
        b: last.1,
        height: high - floor,
        ends: [Witness::from(first.2), Witness::from(last.2)],
        top: Witness::from(top),
        spacing: pitch,
        gaps: Vec::new(),
        low,
        high,
    })
}
fn flip(w: &mut Wall) {
    std::mem::swap(&mut w.a, &mut w.b);
    w.ends.swap(0, 1);
}
fn chain(walls: &[Wall]) -> Vec<(Vec<Wall>, bool)> {
    // Pro Endpunkt nur der gegenseitig beste Schnitt. Eine große Lücke
    // erzeugt niemals eine erfundene vierte Wand.
    let mut candidates = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        for (j, v) in walls.iter().enumerate().skip(i + 1) {
            if w.low.max(v.low) > w.high.min(v.high) - 0.25 {
                continue;
            }
            let Some(x) = intersection(w.a, w.unit(), v.a, v.unit()) else {
                continue;
            };
            let threshold = |s: &Wall| {
                (s.spacing * 3. + s.tilt().abs() * s.height)
                    .clamp(0.06, 0.38)
                    .min(s.length() * 0.32)
            };
            for (p, a) in [w.a, w.b].into_iter().enumerate() {
                let da = len(minus(x, a));
                if da > threshold(w) {
                    continue;
                }
                for (q, b) in [v.a, v.b].into_iter().enumerate() {
                    let db = len(minus(x, b));
                    if db <= threshold(v) {
                        candidates.push((da + db, i * 2 + p, j * 2 + q, x));
                    }
                }
            }
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut links = vec![None; 2 * walls.len()];
    let mut preferred = vec![None; 2 * walls.len()];
    for (_, a, b, q) in candidates {
        preferred[a].get_or_insert(b);
        preferred[b].get_or_insert(a);
        if preferred[a] == Some(b) && preferred[b] == Some(a) {
            links[a] = Some((b, q));
            links[b] = Some((a, q));
        }
    }
    let mut paths = Vec::new();
    let mut used = BTreeSet::new();
    for first in (0..links.len())
        .filter(|&j| links[j].is_none())
        .chain(0..links.len())
    {
        if used.contains(&(first / 2)) {
            continue;
        }
        let mut path = Vec::new();
        let mut k = first;
        let mut closed = false;
        while used.insert(k / 2) {
            let mut wall = walls[k / 2].clone();
            if k % 2 == 1 {
                flip(&mut wall)
            }
            if let Some((_, a)) = links[k] {
                wall.a = a;
            }
            if let Some((_, b)) = links[k ^ 1] {
                wall.b = b;
            }
            path.push(wall);
            let Some((next, _)) = links[k ^ 1] else { break };
            if next == first {
                closed = true;
                break;
            }
            k = next;
        }
        let ring = path.iter().map(|w| w.a).collect::<Vec<_>>();
        if closed && (!simple(&ring) || area(&ring).abs() < 0.3) {
            continue;
        }
        if closed && area(&ring) > 0. {
            path.reverse();
            for w in &mut path {
                flip(w);
            }
        }
        if path.len() >= 2 {
            paths.push((path, closed));
        }
    }
    paths
}
fn mean_z(f: &Surface, q: Xy) -> f64 {
    f.origin[2] - dot(minus(q, xy(f.origin)), xy(f.normal)) / f.normal[2]
}
fn flat_surface(sets: &[FacePoints<'_>], walls: &[Wall], closed: bool, z: f64) -> Option<Surface> {
    let ring = walls.iter().map(|s| s.a).collect::<Vec<_>>();
    let lo = walls.iter().map(|s| s.spacing).fold(0., f64::max);
    let tol = (lo * 3.).clamp(0.1, 0.42);
    let mut best = None;
    for (s, points) in sets {
        let ok = walls
            .iter()
            .filter(|w| (mean_z(s, w.a) - z).abs() < tol)
            .count();
        if ok * 3 < walls.len() * 2 {
            continue;
        }
        let score = if closed {
            points.iter().filter(|q| inside(&ring, xy(q.xyz))).count()
        } else {
            points
                .iter()
                .filter(|p| {
                    walls.iter().any(|w| {
                        let v = minus(xy(p.xyz), w.a);
                        let d = dot(v, w.unit());
                        d >= 0. && d <= w.length() && dot(v, w.outer()).abs() < tol * 2.
                    })
                })
                .count()
        };
        if score >= 20 && best.as_ref().is_none_or(|(n, _)| *n < score) {
            best = Some((score, s.clone()));
        }
    }
    best.map(|q| q.1)
}
pub(super) fn assemble(
    vertical: Vec<FacePoints<'_>>,
    flat: Vec<FacePoints<'_>>,
    count: usize,
    ignored: &BTreeSet<usize>,
) -> Result<Floorplan> {
    let empty="Mindestens zwei benachbarte, ausreichend hohe Wandflächen und den Boden erfassen. Überlappungen und Messlücken prüfen.";
    if vertical.len() < 2 {
        return Err(empty.into());
    }
    let parts = vertical
        .iter()
        .filter_map(|(s, pts)| {
            let low = quantile(pts.iter().map(|p| p.xyz[2]).collect(), 0.002);
            outline(s, pts, low)
        })
        .collect::<Vec<_>>();
    let mut rooms = Vec::new();
    let mut used = BTreeSet::new();
    for (mut walls, closed) in chain(&parts) {
        let raw_low = quantile(walls.iter().map(|s| s.low).collect(), 0.5);
        let raw_high = quantile(walls.iter().map(|s| s.high).collect(), 0.5);
        let base = flat_surface(&flat, &walls, closed, raw_low);
        let ceiling = flat_surface(&flat, &walls, closed, raw_high);
        let mean =
            |s: &Surface| walls.iter().map(|w| mean_z(s, w.a)).sum::<f64>() / walls.len() as f64;
        let floor = base.as_ref().map(&mean).unwrap_or(raw_low);
        let height = ceiling.as_ref().map(mean).unwrap_or(raw_high) - floor;
        if !(0.7..=50.).contains(&height) {
            continue;
        }
        let n = walls.len();
        let lines = walls
            .iter()
            .map(|w| {
                let p = Point {
                    row: w.ends[0].row,
                    xyz: w.ends[0].xyz,
                    rgb: None,
                    scan: w.ends[0].scan,
                };
                (on_wall(&w.plane, &p, floor), w.unit())
            })
            .collect::<Vec<_>>();
        for i in 0..n {
            let j = (i + 1) % n;
            if j == 0 && !closed {
                break;
            }
            if let Some(q) = intersection(lines[i].0, lines[i].1, lines[j].0, lines[j].1) {
                walls[i].b = q;
                walls[j].a = q
            }
        }
        if !closed {
            for (i, side) in [(0, 0), (n - 1, 1)] {
                let p = walls[i].ends[side];
                let pt = Point {
                    row: p.row,
                    scan: p.scan,
                    xyz: p.xyz,
                    rgb: None,
                };
                let q = on_wall(&walls[i].plane, &pt, floor);
                if side == 0 {
                    walls[i].a = q
                } else {
                    walls[i].b = q
                }
            }
        }
        if walls.iter().any(|s| s.length() < 0.15) {
            continue;
        }
        if closed && !simple(&walls.iter().map(|s| s.a).collect::<Vec<_>>()) {
            continue;
        }
        for w in &mut walls {
            let p = vertical
                .iter()
                .find(|(s, _)| s.face == w.plane.face)
                .unwrap();
            let gap = (w.high - floor - height).abs();
            w.height = if gap < 0.18 { height } else { w.high - floor };
            w.gaps = luecken::find(w, &p.1, floor);
            used.insert(w.plane.face);
        }
        for item in [base.as_ref(), ceiling.as_ref()].into_iter().flatten() {
            used.insert(item.face);
        }
        rooms.push(Room {
            walls,
            closed,
            floor,
            height,
            base,
            ceiling,
        });
    }
    if rooms.is_empty() {
        return Err(empty.into());
    }
    rooms.sort_by(|a, b| b.area().unwrap_or(0.).total_cmp(&a.area().unwrap_or(0.)));
    Ok(Floorplan {
        rooms,
        left_out: (1..=count)
            .filter(|i| !used.contains(i) && !ignored.contains(&(i - 1)))
            .collect(),
    })
}
