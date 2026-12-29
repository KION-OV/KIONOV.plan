//! ENT-04 · Maßzahlen, wie sie auf Bauplänen stehen: „5,76“, „36“, „36⁵“ oder
//! „1,01⁵“. Die hochgestellte Ziffer zählt halbe Zentimeter.
use super::R;

/// Länge in Metern mit zwei bis drei Stellen.
pub(super) fn meter(v: f64) -> String {
    let t = format!("{:.3}", v + 0.);
    let t = t.strip_suffix('0').unwrap_or(&t);
    t.replace('.', ",").replace('-', "−")
}

/// Mögliche Längen in Metern. Ganze Zahlen ohne Einheit können Zentimeter oder
/// Millimeter sein. Bei einer Stelle nach dem Komma kommen Meter und
/// Zentimeter infrage. Die übrigen Schreibweisen sind eindeutig.
pub(super) fn lesarten(text: &str) -> R<Vec<f64>> {
    let fehler = || format!("„{text}“ ist keine lesbare Maßzahl.");
    let t = text.trim().to_lowercase().replace(' ', "");
    let (t, einheit) = [("mm", 0.001), ("cm", 0.01), ("m", 1.)]
        .iter()
        .find_map(|(e, f)| t.strip_suffix(e).map(|r| (r.to_owned(), Some(*f))))
        .unwrap_or((t, None));
    // Hochgestellt sind Millimeter in einem Zentimetermaß, etwa 36⁵ = 36,5 cm.
    const HOCH: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let (kopf, hoch) = if let Some((k, h)) = t.split_once('^') {
        let ziffer = h.parse::<u32>().ok().filter(|v| *v < 10 && h.len() == 1).ok_or_else(fehler)?;
        (k.to_owned(), Some(ziffer))
    } else {
        match t.chars().last().and_then(|c| HOCH.iter().position(|h| *h == c)) {
            Some(z) => {
                let mut k = t.clone();
                k.pop();
                (k, Some(z as u32))
            }
            None => (t, None),
        }
    };
    let ziffern = |t: &str| !t.is_empty() && t.len() <= 6 && t.bytes().all(|b| b.is_ascii_digit());
    let zahl: f64;
    let stellen = match kopf.replace('.', ",").split_once(',') {
        Some((a, b)) if ziffern(a) && ziffern(b) && b.len() <= 3 => {
            zahl = format!("{a}.{b}").parse().map_err(|_| fehler())?;
            b.len()
        }
        None if ziffern(&kopf) => {
            zahl = kopf.parse().map_err(|_| fehler())?;
            0
        }
        _ => return Err(fehler()),
    };
    let zusatz = hoch.map_or(0., |z| z as f64 * 0.001);
    let werte = match (einheit, stellen) {
        (Some(f), _) => vec![zahl * f + zusatz],
        (None, 0) if hoch.is_some() => vec![zahl * 0.01 + zusatz],
        (None, 0) => vec![zahl * 0.01, zahl * 0.001],
        (None, 1) => vec![zahl + zusatz, zahl * 0.01 + zusatz],
        (None, _) => vec![zahl + zusatz],
    };
    if werte.iter().any(|v| !(0.001..=10_000.).contains(v)) {
        return Err(fehler());
    }
    Ok(werte)
}

/// Länge zu einer Maßzahl. Die gemessene Strecke entscheidet nur über die
/// Einheit, sie verändert keine Ziffer.
pub(super) fn deuten(text: &str, gemessen: f64) -> R<f64> {
    let werte = lesarten(text)?;
    let fern = |v: &f64| (v / gemessen.max(1e-6)).ln().abs();
    werte.into_iter().min_by(|a, b| fern(a).total_cmp(&fern(b))).ok_or_else(|| "Die Maßzahl fehlt.".into())
}

/// Zulässiger Unterschied zwischen Beschriftung und gemessener Strecke: zwei
/// Bildpunkte für die Maßstriche, 5 mm Rundung und 0,5 % für das Papier.
pub(super) fn zulaessig(laenge: f64, punkt: f64) -> f64 {
    2. * punkt + 0.005 + 0.005 * laenge
}
