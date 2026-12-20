use super::*;
// Binäre Helligkeitsvergleiche mit festen, reproduzierbaren Stützstellen.
// Die zweite Beschreibung richtet das Muster nach dem lokalen Gradienten aus.
fn pattern() -> &'static [[i32; 4]; 256] {
    static PAIRS: std::sync::OnceLock<[[i32; 4]; 256]> = std::sync::OnceLock::new();
    PAIRS.get_or_init(|| {
        let mut seed = 0x5ca1abd3u32;
        let mut n = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 19) as i32 - 9
        };
        std::array::from_fn(|_| loop {
            let [a, b, c, d] = [n(), n(), n(), n()];
            if a * a + b * b <= 90 && c * c + d * d <= 90 && (a - c).pow(2) + (b - d).pow(2) >= 9 {
                break [a, b, c, d];
            }
        })
    })
}
fn describe(g: &Gray, x: usize, y: usize, k: f64) -> Feature {
    let mut m = [0i32; 2];
    let row =
        |dx: i32, dy: i32| g.data[(y as i32 + dy) as usize * g.w + (x as i32 + dx) as usize] as i32;
    for dy in -8..=8 {
        for dx in -8..=8 {
            if dx * dx + dy * dy <= 64 {
                let v = row(dx, dy);
                m[0] += v * dx;
                m[1] += v * dy;
            }
        }
    }
    let angle = (m[1] as f64).atan2(m[0] as f64);
    let (s, c) = angle.sin_cos();
    let turn = |u: i32, v: i32| {
        row(
            (c * u as f64 - s * v as f64).round() as i32,
            (s * u as f64 + c * v as f64).round() as i32,
        )
    };
    let mut desc = [0u64; 4];
    let mut rot = desc;
    for (i, &[a, b, d, e]) in pattern().iter().enumerate() {
        let mask = 1u64 << (i % 64);
        if row(a, b) < row(d, e) {
            desc[i / 64] |= mask
        }
        if turn(a, b) < turn(d, e) {
            rot[i / 64] |= mask
        }
    }
    Feature {
        xy: [x as f64 + 0.5, y as f64 + 0.5],
        desc,
        rot,
        strength: k,
        angle,
    }
}
// Strukturmatrix über 5 × 5 Bildpunkte, mit gleitender Summe über Zeilen.
// Der kleinere Eigenwert unterdrückt reine Kanten.
fn strengths(g: &Gray, mut poll: impl FnMut() -> Result<()>) -> Result<Vec<f32>> {
    let (w, h) = (g.w, g.h);
    let mut v = vec![0f32; w * h];
    let mut sum = vec![[0i32; 3]; w];
    let mut lines = vec![[0i32; 3]; w * 5];
    let src = &g.data;
    for y in 1..h - 1 {
        if y % 64 == 0 {
            poll()?
        }
        let mut acc = [0; 3];
        let offset = y % 5 * w;
        for x in 1..w - 1 {
            let i = y * w + x;
            let u = src[i + 1] as i32 - src[i - 1] as i32;
            let d = src[i + w] as i32 - src[i - w] as i32;
            let r = [u * u, u * d, d * d];
            let ix = offset + x;
            for k in 0..3 {
                sum[x][k] += r[k] - lines[ix][k];
                acc[k] += sum[x][k];
                if x > 5 {
                    acc[k] -= sum[x - 5][k]
                }
            }
            lines[ix] = r;
            if x < 5 || y < 5 {
                continue;
            }
            let [a, b, c] = acc.map(|n| n as f32);
            v[(y - 2) * w + x - 2] = 0.5 * ((a + c) - ((a - c) * (a - c) + 4. * b * b).sqrt())
        }
    }
    Ok(v)
}
pub(super) fn analyze(input: &Gray, mut poll: impl FnMut() -> Result<()>) -> Result<Frame> {
    poll()?;
    let (w, h) = (input.w, input.h);
    let g = input.blur();
    let mut val = 0f64;
    let mut val2 = 0f64;
    let mut l2 = 0f64;
    let s = &g.data;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let v = s[i] as i32;
            val += v as f64;
            val2 += (v * v) as f64;
            let lap = 4 * v - s[i - 1] as i32 - s[i + 1] as i32 - s[i - w] as i32 - s[i + w] as i32;
            l2 += (lap * lap) as f64;
        }
    }
    let n = ((h - 2) * (w - 2)) as f64;
    let contrast = (val2 / n - (val / n).powi(2)).max(0.).sqrt();
    let focus = (l2 / n).sqrt();
    let score = strengths(&g, &mut poll)?;
    let mut candidates = Vec::new();
    let limit = (0.0015 * score.iter().copied().fold(0., f32::max)).max(520.);
    for y in 13..h - 13 {
        for x in 13..w - 13 {
            let i = y * w + x;
            let q = score[i];
            if q >= limit
                && [
                    i - w - 1,
                    i - w,
                    i - w + 1,
                    i - 1,
                    i + 1,
                    i + w - 1,
                    i + w,
                    i + w + 1,
                ]
                .iter()
                .all(|&j| score[j] < q || score[j] == q && i < j)
            {
                candidates.push((x, y, q))
            }
        }
    }
    candidates.sort_unstable_by(|a, b| b.2.total_cmp(&a.2).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));
    let mut occupied = vec![false; w * h];
    let mut zones = [0; 192];
    let mut features = vec![];
    for (x, y, k) in candidates {
        let zone = 16 * (12 * y / h) + 16 * x / w;
        if occupied[y * w + x] || zones[zone] >= 13 {
            continue;
        }
        zones[zone] += 1;
        if features.len() % 64 == 0 {
            poll()?
        }
        features.push(describe(&g, x, y, k as f64));
        if features.len() >= LIMIT {
            break;
        }
        for j in y - 5..=y + 5 {
            occupied[j * w + x - 5..=j * w + x + 5].fill(true)
        }
    }
    let quality = Quality {
        size: g.size(),
        focus,
        contrast,
        features: features.len() as u32,
        coverage: coverage(g.size(), features.iter().map(|f| f.xy)),
    };
    Ok(Frame {
        quality,
        pixels: g,
        features,
    })
}
