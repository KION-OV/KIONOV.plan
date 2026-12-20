//! Nur der Anteil der diffusen Nahverschattung wird geglättet.
//! Vor dem Export enthält das vierte Byte die Flächenrichtung und den
//! Helligkeitsverlust. Alle fertigen Bildpunkte sind wieder vollständig opak.
//! Eine Objektkennung würde eine ebene, geteilte Putzfläche erneut trennen.
use super::*;
pub(crate) fn tag(n: V, role: Role) -> u8 {
    if role == Role::Ground {
        return 6;
    }
    if n.2.abs() > 0.76 {
        return if n.2 > 0. { 4 } else { 5 };
    }
    if n.0.abs() > n.1.abs() {
        if n.0 > 0. {
            0
        } else {
            1
        }
    } else if n.1 > 0. {
        2
    } else {
        3
    }
}
pub(crate) fn finish(mut r: Raster, stop: &AtomicBool) -> R<Raster> {
    let w = r.w as usize;
    let h = r.h as usize;
    if w < 1 || h < 1 || w * h * 4 != r.rgba.len() {
        return Err("Rohbild unvollständig.".into());
    }
    let mut field = vec![0.0_f32; w * h];
    let slope = [1., 0.923, 0.726, 0.487, 0.278, 0.135, 0.056];
    let guide = |a: &[u8], b: &[u8]| -> f32 {
        if a[3] >> 5 != b[3] >> 5 {
            return 0.;
        }
        let delta = a[0]
            .abs_diff(b[0])
            .max(a[1].abs_diff(b[1]))
            .max(a[2].abs_diff(b[2]));
        let d = if a[3] >> 5 == 6 { 62. } else { 27. };
        (1. - delta as f32 / d).max(0.).powi(2)
    };
    let p = &r.rgba;
    for y in 0..h {
        if y % 12 == 0 {
            active(stop)?
        }
        for x in 0..w {
            let i = y * w + x;
            let v = &p[i * 4..i * 4 + 4];
            if v[3] >= 224 {
                continue;
            }
            let mut total = 1.;
            let mut sum = (v[3] & 31) as f32;
            for k in x.saturating_sub(6)..=(x + 6).min(w - 1) {
                if k == x {
                    continue;
                }
                let t = y * w + k;
                let b = &p[t * 4..t * 4 + 4];
                let weight = slope[x.abs_diff(k)] * guide(v, b);
                sum += weight * (b[3] & 31) as f32;
                total += weight
            }
            field[i] = sum / total;
        }
    }
    let mut column = vec![0.0_f32; h];
    // Den zweiten Durchlauf in Streifen schreiben. Ein noch unbehandelter
    // Nachbar in derselben Spalte bleibt bis zur gesamten Auswertung intakt.
    for x in 0..w {
        if x % 24 == 0 {
            active(stop)?
        }
        let p = &r.rgba;
        for (y, entry) in column.iter_mut().enumerate() {
            let i = y * w + x;
            let v = &p[i * 4..i * 4 + 4];
            if v[3] >= 224 {
                *entry = 0.;
                continue;
            }
            let mut total = 1.;
            let mut sum = field[i];
            for k in y.saturating_sub(6)..=(y + 6).min(h - 1) {
                if k == y {
                    continue;
                }
                let t = k * w + x;
                let b = &p[t * 4..t * 4 + 4];
                let weight = slope[y.abs_diff(k)] * guide(v, b);
                sum += weight * field[t];
                total += weight;
            }
            *entry = sum / total;
        }
        for (y, &q) in column.iter().enumerate() {
            let i = (y * w + x) * 4;
            if r.rgba[i + 3] < 224 {
                let f = 1. - q / 48.;
                for c in &mut r.rgba[i..i + 3] {
                    *c = (*c as f32 * f + 0.5) as u8
                }
            }
            r.rgba[i + 3] = 255;
        }
    }
    active(stop)?;
    Ok(r)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verschattung_wird_nur_auf_der_richtigen_flaeche_gefiltert() {
        let mut a = Raster {
            w: 13,
            h: 11,
            rgba: Vec::new(),
        };
        for i in 0..143 {
            let c = match i % 13 {
                0..=4 => [173, 160, 148, if i % 2 == 0 { 15 } else { 3 }],
                5 => [173, 160, 148, 255], // subpixelgroße Kante
                6..=8 => [173, 160, 148, 1 << 5],
                9 => [173, 160, 148, (1 << 5) | 24],
                _ => [80, 60, 55, 1 << 5],
            };
            a.rgba.extend_from_slice(&c)
        }
        let stop = AtomicBool::new(false);
        let b = finish(a.clone(), &stop).unwrap();
        assert_eq!(&b.rgba[5 * 4..6 * 4], &[173, 160, 148, 255]);
        assert_eq!(&b.rgba[10 * 4..11 * 4], &[80, 60, 55, 255]);
        assert!(b.rgba[0].abs_diff(b.rgba[4]) <= 3);
        assert!(b.rgba.chunks_exact(4).all(|p| p[3] == 255));
        assert!(finish(a, &AtomicBool::new(true)).is_err())
    }
}
