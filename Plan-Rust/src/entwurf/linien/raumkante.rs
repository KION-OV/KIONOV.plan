//! Gezeichnete Raumkanten und mehrdeutige Striche.
use super::*;
/// Zwei schräge Striche zwischen den Laibungen einer kurzen Raumkante
/// sind ein Türvorschlag. Die lichte Breite bleibt bis zur Maßwahl in
/// Bildpunkten. Weder Wandstärke noch Anschlagrichtung daraus ableiten.
pub(super) fn tuerzeichen(lin: &mut Lines, maske: &[bool], w: usize, h: usize, d: f64) {
    for (i, [a, b]) in lin
        .edges()
        .take(lin.ring.len())
        .collect::<Vec<_>>()
        .into_iter()
        .enumerate()
    {
        let n = dist(a, b);
        if !(0.07 * d..=0.36 * d).contains(&n) || lin.cuts.iter().any(|q| q.0 == i) {
            continue;
        }
        let [dx, dy] = [(b[0] - a[0]) / n, (b[1] - a[1]) / n];
        let strich = |t: f64, q: f64| {
            let x = (a[0] + n * (dx * t - dy * q)).round() as i32;
            let y = (a[1] + n * (dy * t + dx * q)).round() as i32;
            x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && maske[y as usize * w + x as usize]
        };
        let r = (n * 0.012).ceil().max(2.) as i32;
        let fluegel = |seitlich: f64, oben: bool| {
            (0..35)
                .filter(|&j| {
                    let t = 0.07 + 0.38 * j as f64 / 34.;
                    (-r..=r).any(|s| {
                        strich(
                            if oben { t } else { 1. - t },
                            2. * seitlich * t + (s as f64 / n),
                        )
                    })
                })
                .count()
        };
        let beste = (14..=34)
            .map(|p| {
                let q = p as f64 / 100.;
                fluegel(q, true).min(fluegel(q, false))
            })
            .max()
            .unwrap_or(0);
        if beste >= 29 {
            lin.cuts.push((i, 0.5, n, false))
        }
    }
}

/// Bei einer Raumnotiz stehen Schranktüren gelegentlich schräg vor der
/// durchgezogenen Wand. Die durchgehende dünne Linie ist aussagekräftiger
/// als die Mitte beider Striche. Beide Enden der Raumkante müssen sie tragen.
pub(super) fn einzellinie(ring: &mut [P], maske: &[bool], w: usize, h: usize, d: f64) {
    for i in 0..ring.len() {
        let j = (i + 1) % ring.len();
        let (a, b) = (ring[i], ring[j]);
        let k = usize::from(a[1] == b[1]);
        if dist(a, b) < d * 0.36 {
            continue;
        }
        let alt = a[k].round() as i32;
        let r = (d * 0.017).round() as i32;
        let laenge = dist(a, b).round() as usize;
        let punkte = |u: i32| {
            let mut treffer = [0; 4];
            for v in 0..laenge {
                let t = a[1 - k].min(b[1 - k]).round() as i32 + v as i32;
                if (-2..=2).any(|s| {
                    let (x, y) = if k == 0 { (u + s, t) } else { (t, u + s) };
                    x >= 0
                        && y >= 0
                        && x < w as i32
                        && y < h as i32
                        && maske[y as usize * w + x as usize]
                }) {
                    treffer[4 * v / laenge] += 1;
                }
            }
            *treffer.iter().min().unwrap()
        };
        let vorher = punkte(alt);
        if vorher * 8 > laenge {
            continue;
        }
        let (neu, stark) = ((alt - r)..=(alt + r))
            .map(|u| (u, punkte(u)))
            .max_by_key(|&(u, n)| (n, -(u - alt).abs()))
            .unwrap();
        if stark * 6 >= laenge
            && stark > vorher * 2
            && neu > 0
            && neu < (if k == 0 { w } else { h }) as i32
        {
            ring[i][k] = neu as f64;
            ring[j][k] = neu as f64;
        }
    }
}

/// Zwei Querkanten können eine sehr dünne Maßlinie zu einer scheinbar
/// geschlossenen Wand machen. Nur bei mehrfach unterbrochener, überwiegend
/// leerer Flanke oder mehreren winzigen Zacken eine Korrektur anfordern.
pub(super) fn konturpruefung(
    lin: &Lines,
    maske: &[bool],
    w: usize,
    h: usize,
    d: f64,
) -> Result<(), String> {
    let mut kurz = 0;
    for [a, b] in lin.edges() {
        let n = dist(a, b).round() as usize;
        if (n as f64) < d * 0.026 {
            kurz += 1
        }
        if (n as f64) < d * 0.18 {
            continue;
        }
        let k = usize::from(a[1] == b[1]);
        let r = (d * 0.024).ceil() as i32;
        let mut leer = 0;
        let mut strecke = 0;
        let mut luecken = 0;
        for v in 0..n {
            let z = a[1 - k].min(b[1 - k]).round() as i32 + v as i32;
            let belegt = (-r..=r).any(|s| {
                let t = a[k].round() as i32 + s;
                let (x, y) = if k == 0 { (t, z) } else { (z, t) };
                x >= 0
                    && y >= 0
                    && x < w as i32
                    && y < h as i32
                    && maske[y as usize * w + x as usize]
            });
            if belegt {
                strecke = 0
            } else {
                leer += 1;
                strecke += 1;
                if strecke == (d * 0.02).ceil() as usize {
                    luecken += 1
                }
            }
        }
        if leer * 2 > n && luecken >= 2 {
            let ort = if k == 0 {
                if a[k] < w as f64 * 0.5 {
                    "links"
                } else {
                    "rechts"
                }
            } else if a[k] < h as f64 * 0.5 {
                "oben"
            } else {
                "unten"
            };
            return Err(format!("Die Linie {ort} hat mehrere große Lücken. Maßkette aus dem Ausschnitt nehmen oder die Raumecken selbst setzen."));
        }
    }
    if kurz >= 2 {
        return Err("Mehrere sehr kurze Wandstücke. Einen größeren Bildausschnitt wählen oder die Ecken selbst setzen.".into());
    }
    Ok(())
}
