//! Kreismarken eines 8 × 6-Messfelds suchen und nach der Projektion der
//! vier Ecken zuordnen. Kein Punkt wird ergänzt, wenn kein Fleck vorliegt.
use super::{distance, Photo, Point, Result, COUNT, NX, NY};
use image::GrayImage;

#[derive(Clone, Copy, Debug)]
pub(super) struct Candidate {
    pub point: Point,
    area: f64,
}
fn threshold(histogram: &[usize; 256]) -> u8 {
    let n = histogram.iter().sum::<usize>() as f64;
    let s = histogram
        .iter()
        .enumerate()
        .map(|(i, &k)| (i * k) as f64)
        .sum::<f64>();
    let (mut count, mut sum, mut maximum, mut best) = (0., 0., 0., 95usize);
    for (i, &k) in histogram.iter().enumerate().take(246) {
        count += k as f64;
        sum += (k * i) as f64;
        if count <= 0. || count >= n {
            continue;
        }
        let gap = (sum * n - s * count).powi(2) / (count * (n - count));
        if gap > maximum {
            maximum = gap;
            best = i;
        }
    }
    best.clamp(36, 193) as u8
}
pub(super) fn candidates(image: &GrayImage, size: [u32; 2]) -> Result<Vec<Candidate>> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    if w < 64 || h < 64 || w * h > 6_000_000 {
        return Err("Die Bildgröße für die Punktsuche prüfen.".into());
    }
    let mut hist = [0usize; 256];
    for &p in image.as_raw() {
        hist[p as usize] += 1;
    }
    let t = threshold(&hist);
    let mut bits: Vec<_> = image.as_raw().iter().map(|v| u8::from(*v <= t)).collect();
    let mut found = Vec::new();
    let mut pending = Vec::new();
    let sx = size[0] as f64 / w as f64;
    let sy = size[1] as f64 / h as f64;
    for start in 0..bits.len() {
        if bits[start] == 0 {
            continue;
        }
        pending.push(start);
        bits[start] = 0;
        let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
        let (mut ax, mut ay, mut n) = (0., 0., 0usize);
        while let Some(ix) = pending.pop() {
            let (x, y) = (ix % w, ix / w);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            ax += x as f64 + 0.5;
            ay += y as f64 + 0.5;
            n += 1;
            for j in [
                if x > 0 { ix - 1 } else { ix },
                if y > 0 { ix - w } else { ix },
                if x + 1 < w { ix + 1 } else { ix },
                if y + 1 < h { ix + w } else { ix },
            ] {
                if bits[j] != 0 {
                    bits[j] = 0;
                    pending.push(j)
                }
            }
        }
        let (a, b) = (x1 + 1 - x0, y1 + 1 - y0);
        if n < 12
            || a.min(b) < 4
            || a.max(b) > w.max(h) / 6
            || x0 == 0
            || x1 + 1 == w
            || y0 == 0
            || y1 + 1 == h
        {
            continue;
        }
        let ratio = a as f64 / b as f64;
        let fill = n as f64 / (a * b) as f64;
        if !(0.42..=2.35).contains(&ratio) || !(0.46..=0.96).contains(&fill) {
            continue;
        }
        let p = [ax / n as f64, ay / n as f64];
        if (p[0] - (x0 + x1 + 1) as f64 * 0.5).abs() > a as f64 * 0.15
            || (p[1] - (y0 + y1 + 1) as f64 * 0.5).abs() > b as f64 * 0.15
        {
            continue;
        }
        // Die Schwerpunkte mit einem lokalen Grauwertfenster nachführen.
        // Die Zuordnung benutzt die Zentren auch bei geglätteten Kanten.
        let mut sum = 0.;
        let mut center = [0.; 2];
        let pad = 2;
        let bg_level = |x: usize, y: usize| image.as_raw()[y * w + x] as f64;
        let x_min = x0.saturating_sub(pad);
        let x_max = (x1 + pad).min(w - 1);
        let y_min = y0.saturating_sub(pad);
        let y_max = (y1 + pad).min(h - 1);
        let background = [
            bg_level(x_min, y_min),
            bg_level(x_min, y_max),
            bg_level(x_max, y_min),
            bg_level(x_max, y_max),
        ]
        .iter()
        .sum::<f64>()
            * 0.25;
        for y in y_min..=y_max {
            for x in x_min..=x_max {
                let weight = (background - bg_level(x, y) - 2.).max(0.);
                sum += weight;
                center[0] += (x as f64 + 0.5) * weight;
                center[1] += (y as f64 + 0.5) * weight;
            }
        }
        if sum < 15. * n as f64 {
            continue;
        }
        found.push(Candidate {
            point: [center[0] / sum * sx, center[1] / sum * sy],
            area: n as f64 * sx * sy,
        });
        if found.len() > 4096 {
            return Err(
                "Zu viele ähnliche Punkte. Das Messfeld vor einem ruhigen Hintergrund aufnehmen."
                    .into(),
            );
        }
    }
    Ok(found)
}

fn cross(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
// Ein umschließendes Viereck aus der längsten Diagonale und ihren Extrema.
fn corners(points: &[Candidate]) -> Option<[Point; 4]> {
    if points.len() < COUNT {
        return None;
    }
    let p = points.first()?.point;
    let far = |q| {
        points
            .iter()
            .map(|u| u.point)
            .max_by(|a, b| distance(*a, q).total_cmp(&distance(*b, q)))
    };
    let a = far(p)?;
    let c = far(a)?;
    let order = |x: &Point, y: &Point| cross(a, c, *x).total_cmp(&cross(a, c, *y));
    let b = points.iter().map(|u| u.point).min_by(order)?;
    let d = points.iter().map(|u| u.point).max_by(order)?;
    Some([a, b, c, d])
}
fn initial([a, b, c, d]: [Point; 4]) -> Option<Vec<Point>> {
    let (a, b, c, d) = (
        nalgebra::Vector2::from(a),
        nalgebra::Vector2::from(b),
        nalgebra::Vector2::from(c),
        nalgebra::Vector2::from(d),
    );
    let skew = nalgebra::Matrix2::from_columns(&[b - c, d - c]).try_inverse()? * (a - b + c - d);
    let mut out = Vec::with_capacity(COUNT);
    for j in 0..NY {
        for i in 0..NX {
            let (x, y) = (i as f64 / (NX - 1) as f64, j as f64 / (NY - 1) as f64);
            let den = 1. + skew.x * x + skew.y * y;
            if den < 0.05 {
                return None;
            }
            let v = (a + ((1. + skew.x) * b - a) * x + ((1. + skew.y) * d - a) * y) / den;
            out.push([v.x, v.y]);
        }
    }
    Some(out)
}
pub(super) fn assign(corners: [Point; 4], source: &[Candidate]) -> Result<Vec<Point>> {
    let reference = initial(corners).ok_or("Ecken des Messfelds der Reihe nach wählen.")?;
    let mut actual = vec![];
    let mut used = std::collections::BTreeSet::new();
    for (i, &p) in reference.iter().enumerate() {
        let a = if i % NX == 0 { i + 1 } else { i - 1 };
        let b = if i < NX { i + NX } else { i - NX };
        let r = distance(p, reference[a]).min(distance(p, reference[b]));
        let Some((j, v)) = source
            .iter()
            .enumerate()
            .min_by(|(_, x), (_, y)| distance(p, x.point).total_cmp(&distance(p, y.point)))
        else {
            return Err("Punkte fehlen.".into());
        };
        if r < 6. || distance(p, v.point) > r * 0.37 || !used.insert(j) {
            return Err(format!("Marke {} in Reihe {} ist nicht eindeutig. Vier Ecken neu wählen oder Aufnahme ändern.",i%NX+1,i/NX+1));
        }
        actual.push(v.point);
    }
    Ok(actual)
}
pub(super) fn auto(photo: &mut Photo, marks: &[Candidate]) -> Result<()> {
    if marks.len() < COUNT {
        return Err(format!(
            "Nur {} mögliche Marken für 48 Punkte. Das ganze Feld mit weißem Rand aufnehmen.",
            marks.len()
        ));
    }
    let mut sizes = marks.to_vec();
    sizes.sort_by(|a, b| b.area.total_cmp(&a.area));
    let mut sets = vec![&sizes[..COUNT]];
    if sizes.len() > COUNT {
        let start = sizes.len() - COUNT;
        sets.push(&sizes[start..]);
        let step = (start / 12).max(1);
        for i in (1..start).step_by(step) {
            sets.push(&sizes[i..i + COUNT]);
        }
    }
    for set in sets {
        let Some(q) = corners(set) else { continue };
        // Das Punktfeld ist rotationssymmetrisch. Die Orientierung innerhalb
        // der Ebene darf frei sein. Die lange Achse muss acht Punkte tragen.
        for k in 0..4 {
            let ring = std::array::from_fn(|j| q[(j + k) % 4]);
            let Ok(centers) = assign(ring, set) else {
                continue;
            };
            photo.centers = centers;
            if photo.check().is_ok() {
                return Ok(());
            }
            photo.centers.clear();
        }
    }
    Err("Das Raster ist noch nicht eindeutig. Zuerst oben links, oben rechts, unten rechts und unten links wählen.".into())
}
