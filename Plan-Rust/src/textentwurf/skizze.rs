//! ENT-03 · Einfache Aufteilung einer festgehaltenen Hülle.
//! Die Wunschreihenfolge folgt der gewählten Richtung. Die Schnitte dürfen
//! nur ein zusammenhängendes Intervall treffen. Fassaden bleiben unverändert.
type P = [f64; 2];
pub(crate) fn aufteilen(
    ring: &[P],
    count: usize,
    vertical: bool,
) -> Result<(Vec<[P; 2]>, Vec<P>), String> {
    if ring.len() < 3 || count < 2 {
        return Err("Zuerst die Hülle schließen und mindestens zwei Räume nennen.".into());
    }
    let k = usize::from(!vertical);
    let pos = |x, y| if k == 0 { [x, y] } else { [y, x] };
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for p in ring {
        low = low.min(p[k]);
        high = high.max(p[k]);
    }
    let span = |x: f64| -> Result<[P; 2], String> {
        let mut hits = vec![];
        for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            if (a[k] > x) != (b[k] > x) {
                let t = (x - a[k]) / (b[k] - a[k]);
                hits.push(a[1 - k] + t * (b[1 - k] - a[1 - k]));
            }
        }
        hits.sort_by(f64::total_cmp);
        if hits.len() != 2 || hits[1] - hits[0] < 1. {
            return Err(
                "Mehrere getrennte Bereiche. Richtung wechseln oder Wände einzeln setzen.".into(),
            );
        }
        Ok([pos(x, hits[0]), pos(x, hits[1])])
    };
    let mut walls = vec![];
    let mut names = vec![];
    for i in 0..count {
        let step = (high - low) / count as f64;
        if i > 0 {
            let x = low + step * i as f64;
            if ring.iter().any(|p| (p[k] - x).abs() < 0.01) {
                return Err(
                    "Die Teilung trifft eine Ecke. Richtung wechseln oder die Wand selbst setzen."
                        .into(),
                );
            }
            walls.push(span(x)?);
        }
        let [a, b] = span(low + step * (i as f64 + 0.5))?;
        names.push([(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]);
    }
    Ok((walls, names))
}
