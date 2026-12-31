//! Geschwärzte Wände und Öffnungen im Scan.
use super::*;

/// An einer Außentür überragt die gezeichnete Schwelle oft die Wandachse.
/// Entferne nur einen flachen, dünn umrandeten Vorsprung mit einer lichten
/// Öffnung zwischen zwei voll geschwärzten Wandstücken. Echte Versprünge
/// und doppelt gezeichnete, ungefüllte Wände bleiben unangetastet.
pub(super) fn schwelle(ring: &mut Vec<P>, maske: &[bool], w: usize, h: usize, d: f64) {
    while ring.len() >= 8 {
        let n = ring.len();
        let mut fund = None;
        for i in 0..n {
            let [a, b, c, e, f, g] = [0, 1, 2, 3, 4, 5].map(|j| ring[(i + j) % n]);
            let k = usize::from(a[1] == b[1]);
            let entlang = 1 - k;
            let achse = b[k];
            let lang = e[entlang] - c[entlang];
            let quer = c[k] - achse;
            if a[k] != achse
                || f[k] != achse
                || g[k] != achse
                || c[k] != e[k]
                || c[entlang] != b[entlang]
                || e[entlang] != f[entlang]
                || (k == 0 && quer * lang <= 0.)
                || (k == 1 && quer * lang >= 0.)
                || (b[entlang] - a[entlang]) * lang <= 0.
                || (g[entlang] - f[entlang]) * lang <= 0.
                || !(d * 0.055..=d * 0.26).contains(&lang.abs())
                || quer.abs() > 0.60 * lang.abs()
                || quer.abs() > 0.075 * d
                || quer.abs() < 8.
                || dist(a, b).min(dist(f, g)) < lang.abs() * 0.55
            {
                continue;
            }
            // Die beiden Schultern nahe am Sturz mit der Öffnung und der
            // äußeren Linie vergleichen. Alle Maße folgen der Bildgeometrie.
            let r = (0.22 * quer.abs()).round() as i32;
            let deckung = |u: f64, start: f64, span: f64| {
                let mut belegt = 0;
                let mut breite = 0;
                for j in 0..19 {
                    let v = (start + span * (j as f64 + 0.5) / 19.).round() as i32;
                    let mut an = 0;
                    for p in -r..=r {
                        let t = u.round() as i32 + p;
                        let (x, y) = if k == 0 { (t, v) } else { (v, t) };
                        if x >= 0
                            && y >= 0
                            && x < w as i32
                            && y < h as i32
                            && maske[y as usize * w + x as usize]
                        {
                            an += 1;
                        }
                    }
                    breite += an;
                    belegt += i32::from(an > 0);
                }
                (belegt, breite as f64 / (19. * (2 * r + 1) as f64))
            };
            let v = b[entlang];
            let vorn = deckung(achse, v - lang * 0.06, -lang * 0.42);
            let hinten = deckung(achse, v + lang * 1.06, lang * 0.42);
            let luecke = deckung(achse, v + lang * 0.14, lang * 0.72);
            let rand = deckung(c[k], v + lang * 0.14, lang * 0.72);
            if vorn.1.min(hinten.1) > 0.42 && luecke.0 <= 3 && rand.0 >= 14 && rand.1 < 0.44 {
                fund = Some(i);
                break;
            }
        }
        let Some(i) = fund else { break };
        ring.rotate_left(i);
        ring.drain(1..5);
    }
}

// Flächig gezeichnetes Mauerwerk ist deutlich breiter als ein Stuhl,
// Türbogen oder eine Maßkette. Der lokale Tintenanteil trennt beides.
fn mauerkern(maske: &[bool], w: usize, h: usize, d: f64) -> Vec<bool> {
    let r = ((d * 0.005).round() as usize).clamp(2, 7);
    if w < 2 * r + 1 || h < 2 * r + 1 {
        return vec![false; w * h];
    }
    let stride = w + 1;
    let mut sum = vec![0u32; stride * (h + 1)];
    for y in 0..h {
        let mut zeile = 0;
        for x in 0..w {
            zeile += u32::from(maske[y * w + x]);
            sum[(y + 1) * stride + x + 1] = sum[y * stride + x + 1] + zeile;
        }
    }
    let soll = (2 * r + 1).pow(2) as u32;
    let mut innen = vec![false; w * h];
    for y in r..h - r {
        let oben = (y - r) * stride;
        let unten = (y + r + 1) * stride;
        for x in r..w - r {
            let links = x - r;
            let rechts = x + r + 1;
            let an =
                sum[unten + rechts] + sum[oben + links] - sum[oben + rechts] - sum[unten + links];
            innen[y * w + x] = an * 100 >= soll * 78;
        }
    }
    innen
}

// Nur auf Plänen mit mehreren geschwärzten Außenwänden trägt die
// Strichstärke auch innen als Beleg. Für die Handskizze bleibt der
// Linienzug maßgebend. Ein zweiter Grundriss braucht einen Ausschnitt.
pub(super) fn massiv(
    lin: &mut Lines,
    maske: &[bool],
    w: usize,
    h: usize,
    d: f64,
    raum: bool,
) -> Result<bool, String> {
    let kern = mauerkern(maske, w, h, d);
    if kern.iter().filter(|v| **v).count() < (0.008 * d * d) as usize {
        return Ok(false);
    }
    let mut achsen = [bands(&kern, w, h, true, d), bands(&kern, w, h, false, d)];
    let mut rand = [Vec::new(), Vec::new()];
    let mut belegt = [0; 2];
    let mut aussen = [0; 2];
    let mut deckung = 0.;
    let mut umfang = 0.;
    for [a, b] in lin.edges() {
        let k = usize::from(a[1] == b[1]);
        let l = Band {
            u: a[k],
            lo: a[1 - k].min(b[1 - k]),
            hi: a[1 - k].max(b[1 - k]),
            half: 0.,
        };
        rand[k].push(l);
        umfang += l.hi - l.lo;
        let belegt_am_rand = achsen[k]
            .iter()
            .filter(|q| (q.u - l.u).abs() < 0.027 * d)
            .map(|&q| q.overlap(l))
            .fold(0., f64::max);
        if belegt_am_rand > d * 0.16 {
            belegt[k] += 1;
        }
        deckung += belegt_am_rand;
    }
    for k in 0..2 {
        let lo = lin.ring.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let hi = lin
            .ring
            .iter()
            .map(|p| p[k])
            .fold(f64::NEG_INFINITY, f64::max);
        aussen[k] = achsen[k]
            .iter()
            .filter(|a| {
                (a.u < lo - d * 0.13 || a.u > hi + d * 0.13)
                    && a.hi - a.lo > d * 0.23
                    && achsen[1 - k]
                        .iter()
                        .filter(|b| {
                            b.hi - b.lo > 0.20 * d
                                && b.reaches(a.u, 0.03 * d)
                                && a.reaches(b.u, 0.03 * d)
                        })
                        .count()
                        >= 2
            })
            .count()
    }
    if aussen.iter().sum::<usize>() > 0 && belegt.iter().sum::<usize>() >= 1 {
        return Err(
            "Mehrere Wandgruppen auf dem Blatt. Bitte einen Grundriss als Ausschnitt wählen."
                .into(),
        );
    }
    if belegt.contains(&0) || belegt.iter().sum::<usize>() < 3 || deckung < 0.44 * umfang {
        return Ok(false);
    }
    for k in 0..2 {
        achsen[k].retain(|l| l.hi - l.lo > d * 0.13);
        // Gleiche längere Innenwand beiderseits einer unterbrochenen Stelle.
        // Ein Strichversatz unter einer Strichbreite bleibt im Bild prüfbar.
        let mut gerade: Vec<Band> = vec![];
        for a in achsen[k].drain(..) {
            if let Some(b) = gerade.iter_mut().find(|b| {
                a.hi - a.lo > d * 0.30
                    && b.hi - b.lo > d * 0.30
                    && (a.u - b.u).abs() < 0.025 * d
                    && a.lo > b.hi
                    && a.lo - b.hi < d * 0.17
                    && !rand[k].iter().any(|r| (r.u - b.u).abs() < d * 0.03)
            }) {
                b.hi = a.hi;
                b.u = (a.u + b.u) * 0.5;
            } else {
                gerade.push(a);
            }
        }
        achsen[k] = gerade;
        for l in &mut achsen[k] {
            if let Some(b) = rand[k]
                .iter()
                .filter(|b| (b.u - l.u).abs() < d * 0.027)
                .min_by(|a, b| (a.u - l.u).abs().total_cmp(&(b.u - l.u).abs()))
            {
                l.u = b.u;
            }
        }
    }
    if !raum {
        for k in 0..2 {
            for l in &achsen[k] {
                // Ein langer Spalt bis zum Anschluss zählt nur, wenn der
                // gezeichnete Rahmen die komplette Richtung fortsetzt.
                let rahmen = |v: f64, z: f64| {
                    let r = (d * 0.022).ceil() as i32;
                    let getroffen = (0..23)
                        .filter(|&j| {
                            let t = (v + (z - v) * (j as f64 + 0.5) / 23.).round() as i32;
                            let mut an = false;
                            let mut zahl = 0;
                            for p in -r..=r {
                                let u = l.u.round() as i32 + p;
                                let (x, y) = if k == 0 { (u, t) } else { (t, u) };
                                let aktiv = x >= 0
                                    && y >= 0
                                    && x < w as i32
                                    && y < h as i32
                                    && maske[y as usize * w + x as usize];
                                if aktiv && !an {
                                    zahl += 1
                                }
                                an = aktiv;
                            }
                            zahl >= 2
                        })
                        .count();
                    getroffen >= 14
                };
                let anschluss = |v: f64, richtung: f64| -> Option<f64> {
                    achsen[1 - k]
                        .iter()
                        .chain(rand[1 - k].iter())
                        .filter(|b| {
                            b.reaches(l.u, d * 0.035)
                                && ((b.u - v).abs() < d * 0.063
                                    || (richtung * (b.u - v) > 0.
                                        && ((b.u - v).abs() < d * 0.14
                                            || ((b.u - v).abs() < d * 0.22 && rahmen(v, b.u)))))
                        })
                        .min_by(|a, b| (a.u - v).abs().total_cmp(&(b.u - v).abs()))
                        .map(|b| b.u)
                };
                let (Some(mut lo), Some(mut hi)) = (anschluss(l.lo, -1.), anschluss(l.hi, 1.))
                else {
                    continue;
                };
                for b in rand[k].iter().filter(|b| b.u == l.u) {
                    if b.reaches(lo, 0.) {
                        lo = b.hi
                    }
                    if b.reaches(hi, 0.) {
                        hi = b.lo
                    }
                    if b.lo > lo && b.hi < hi {
                        hi = lo
                    }
                }
                if hi - lo < 0.10 * d {
                    continue;
                }
                let p = |v| if k == 0 { [l.u, v] } else { [v, l.u] };
                let m = p((lo + hi) * 0.5);
                if rand[0]
                    .iter()
                    .filter(|q| q.u > m[0] && q.lo <= m[1] && q.hi > m[1])
                    .count()
                    % 2
                    == 0
                {
                    continue;
                }
                let e = [p(lo), p(hi)];
                if !lin.inside.contains(&e) {
                    lin.inside.push(e)
                }
            }
        }
        loop {
            let lose = lin.inside.iter().position(|kante| {
                kante.iter().any(|&p| {
                    !lin.edges()
                        .any(|e| e != *kante && dist(project(e, p).0, p) < 1.)
                })
            });
            let Some(i) = lose else { break };
            lin.inside.remove(i);
        }
    }
    for (i, [a, b]) in lin.edges().collect::<Vec<_>>().into_iter().enumerate() {
        let k = usize::from(a[1] == b[1]);
        let n = dist(a, b).round() as usize;
        let radius = if i < lin.ring.len() {
            (d * 0.011).round() as i32
        } else {
            (d * 0.016).round() as i32
        };
        let quer = (d * 0.027).round() as i32;
        let pixel = |j: usize, t: i32| {
            let u = a[k].round() as i32 + t;
            let v = (a[1 - k] + (b[1 - k] - a[1 - k]) * j as f64 / n.max(1) as f64).round() as i32;
            let (x, y) = if k == 0 { (u, v) } else { (v, u) };
            (x >= 0 && y >= 0 && x < w as i32 && y < h as i32).then(|| y as usize * w + x as usize)
        };
        let min_breite = ((d * 0.005).floor() as usize).max(1);
        let mauer = |j: usize| {
            (-radius..=radius)
                .filter(|&s| pixel(j, s).is_some_and(|p| kern[p]))
                .count()
                >= min_breite
        };
        let mut start = 0;
        for j in 0..n {
            if !mauer(j) {
                continue;
            }
            let breit = (j - start) as f64;
            if start > radius as usize
                && j + (radius as usize) < n
                && (0.046 * d..0.25 * d).contains(&breit)
            {
                let mut parallel = 0;
                let mut leer = 0;
                for u in start..j {
                    let mut striche = 0;
                    let mut an = false;
                    for v in -quer..=quer {
                        let dunkel = pixel(u, v).is_some_and(|p| maske[p]);
                        if dunkel && !an {
                            striche += 1;
                        }
                        an = dunkel;
                    }
                    parallel += usize::from(striche >= 2);
                    leer += usize::from(striche == 0);
                }
                let fenster = parallel * 2 > j - start;
                let tuer = leer * 5 > 2 * (j - start) && parallel * 5 < j - start;
                if fenster && i >= lin.ring.len() {
                    let p = |v: usize| {
                        let t = v as f64 / n as f64;
                        [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
                    };
                    lin.luecken.push([p(start), p(j)]);
                } else if fenster || tuer {
                    lin.cuts
                        .push((i, (start + j) as f64 / (2. * n as f64), breit, fenster));
                }
            }
            start = j + 1;
        }
    }
    Ok(true)
}
