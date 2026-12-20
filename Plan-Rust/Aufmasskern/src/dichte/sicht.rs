//! Gemeinsamer Sichttest auf den vorläufigen Tiefen. Das Raster wird
//! nicht aufgefüllt. Unbelegte Zwischenräume bleiben Löcher.
use super::*;
fn neighbors(map: &mut Map) {
    let [w, h] = map.grid;
    let input = map.cells.clone();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = x + y * w;
            let Some(p) = input[i].hit() else { continue };
            let mut good = 0;
            let mut edge = 0;
            let mut bad = 0;
            for k in [
                i - w - 1,
                i - w,
                i - w + 1,
                i - 1,
                i + 1,
                i + w - 1,
                i + w,
                i + w + 1,
            ] {
                if let Some(q) = input[k].hit() {
                    let relative = (q.z / p.z - 1.).abs();
                    if relative < 0.019 {
                        good += 1
                    }
                    if relative > 0.065 {
                        edge += 1;
                    }
                    if relative > 0.024 {
                        bad += 1;
                    }
                }
            }
            if edge >= 2 || bad > good {
                map.cells[i] = Cell::Missing(Gap::Edge);
            } else if good < 2 {
                map.cells[i] = Cell::Missing(Gap::Isolated);
            }
        }
    }
}
pub(super) fn filter(
    map: &mut Map,
    pairs: &[Pair<'_>],
    mut check: impl FnMut() -> Result<()>,
) -> Result<()> {
    neighbors(map);
    let [w, h] = map.grid;
    let s = map.settings.step as f64;
    let mut invalid = vec![false; w * h];
    for pair in pairs {
        check()?;
        let mut closest = vec![f64::INFINITY; w * h];
        let mut seen = vec![];
        for (i, c) in map.cells.iter().enumerate() {
            let Some(p) = c.hit() else { continue };
            let Some([a, b]) = map.lens.ray(map.pixel(i)) else {
                continue;
            };
            let q = pair.r * V::new(a * p.z, b * p.z, p.z) + pair.t;
            let Some([x, y]) = map.lens.project(q.into()) else {
                continue;
            };
            if x < 0. || y < 0. || x >= w as f64 * s || y >= h as f64 * s {
                continue;
            }
            let k = (x / s) as usize + (y / s) as usize * w;
            closest[k] = closest[k].min(q.z);
            if p.views & (1 << pair.id) != 0 {
                seen.push((i, k, q.z));
            }
        }
        // Ohne eine erneute Korrelationsprüfung einzelner Sichten blieben
        // Kennwerte eines verlorenen Bildes erhalten. Betroffene Treffer
        // deshalb insgesamt zur Nachprüfung aussondern.
        for (i, k, z) in seen {
            if z > closest[k] * 1.04 {
                invalid[i] = true;
            }
        }
    }
    for (q, is_hidden) in map.cells.iter_mut().zip(invalid) {
        if is_hidden {
            *q = Cell::Missing(Gap::Hidden);
        }
    }
    Ok(())
}
