//! Eine dünne, frei gezogene Kontur kann an einer Ecke knapp offen sein.
//! Der verbreiterte Strich sucht nur den Innenraum. Die Achsen und ihre
//! Enden müssen anschließend im unveränderten Strich nachweisbar sein.
use super::super::{dist, project, simplify};
use super::{felder, Lines, P};
use crate::kern::Pt;
use std::collections::BTreeMap;

fn rand(innen: &[u32], w: usize, h: usize) -> Option<Vec<P>> {
    let mut teil = vec![false; w * h];
    for &p in innen {
        teil[p as usize] = true;
    }
    let mut kanten = BTreeMap::new();
    for &q in innen {
        let i = q as usize;
        // felder() liefert nur Flächen ohne Randkontakt. Die Kanten
        // laufen im Bild jeweils mit der freien Fläche auf der rechten Seite.
        if i < w || i >= w * (h - 1) || i % w == 0 || i % w + 1 == w {
            return None;
        }
        for (neben, a, b) in [
            (i - w, i, i + 1),
            (i + 1, i + 1, i + 1 + w),
            (i + w, i + w + 1, i + w),
            (i - 1, i + w, i),
        ] {
            if !teil[neben] && kanten.insert(a, b).is_some() {
                return None;
            }
        }
        if kanten.len() > 10 * (w + h) {
            return None;
        }
    }
    let start = *kanten.keys().min_by_key(|&&q| q / w + q % w)?;
    let mut ring = Vec::new();
    let mut q = start;
    loop {
        ring.push([(q % w) as f64, (q / w) as f64]);
        q = kanten.remove(&q)?;
        if q == start {
            break;
        }
    }
    ring.push(ring[0]);
    kanten.is_empty().then_some(ring)
}

fn gerade([a, b]: [P; 2], tinte: &[P], radius: f64) -> Option<(Pt, Pt)> {
    let l = dist(a, b);
    let u = Pt::new((b[0] - a[0]) / l, (b[1] - a[1]) / l);
    let n = Pt::new(-u.y, u.x);
    let mut belegt = [false; 16];
    let (mut sx, mut sy, mut sxx, mut syy, mut sxy, mut menge) = (0., 0., 0., 0., 0., 0.);
    for &[x, y] in tinte {
        let (dx, dy) = (x - a[0], y - a[1]);
        let (t, k) = (dx * u.x + dy * u.y, dx * n.x + dy * n.y);
        if k.abs() > radius || t < 0.09 * l || t > 0.91 * l {
            continue;
        }
        belegt[(((t / l - 0.09) / 0.82 * 16.) as usize).min(15)] = true;
        sx += t;
        sy += k;
        sxx += t * t;
        syy += k * k;
        sxy += t * k;
        menge += 1.;
    }
    if menge < l * 0.52 || !belegt.into_iter().all(|v| v) {
        return None;
    }
    let ux = sxx - sx * sx / menge;
    if ux <= 0. {
        return None;
    }
    let xy = sxy - sx * sy / menge;
    let m = xy / ux;
    let fehler = (syy - sy * sy / menge - m * xy) / menge;
    if m.abs() > 0.30 || fehler > (radius * 0.31).powi(2) {
        return None;
    }
    Some((Pt::new(a[0], a[1]) + n * ((sy - m * sx) / menge), u + n * m))
}

pub(super) fn schnitt((a, u): (Pt, Pt), (b, v): (Pt, Pt)) -> Option<P> {
    let kreuz = |s: Pt, t: Pt| s.x * t.y - s.y * t.x;
    let nenner = kreuz(u, v);
    if nenner.abs() < 0.35 {
        return None;
    }
    let p = a + u * (kreuz(b - a, v) / nenner);
    Some([p.x, p.y])
}

pub(super) fn lesen(maske: &[bool], w: usize, h: usize, wahl: Option<u32>) -> Option<Lines> {
    let d = w.min(h);
    if d < 240 || w > 4 * h || h > 4 * w {
        return None;
    }
    // Tischkanten, flächige Fotos und dichte Pläne gehören nicht in
    // diese Suche nach einem einzelnen, weitgehend leeren Umriss.
    let mut tinte = Vec::new();
    for (i, &an) in maske.iter().enumerate() {
        if an {
            if tinte.len() >= w * h / 18 {
                return None;
            }
            tinte.push([(i % w) as f64, (i / w) as f64]);
        }
    }
    if tinte.len() < d {
        return None;
    }
    let r = (d as f64 * 0.0085).ceil() as usize;
    let mut breit = vec![false; w * h];
    for &[x, y] in &tinte {
        let (i, j) = (x as usize, y as usize);
        let x0 = i.saturating_sub(r);
        let x1 = (i + r + 1).min(w);
        for k in j.saturating_sub(r)..(j + r + 1).min(h) {
            breit[k * w + x0..k * w + x1].fill(true)
        }
    }
    let flaechen = felder(&breit, w, h, d as f64)?;
    let mut gueltig = flaechen.iter().filter(|f| {
        f.punkte.len() > w * h / 21
            && f.frei > 0.30
            && f.klein() > 0.16 * d as f64
            && wahl.is_none_or(|p| f.punkte.contains(&p))
    });
    let feld = gueltig.next()?;
    if gueltig.next().is_some() {
        return None;
    }
    let laenge = feld.gross();
    let mut grob = simplify(&rand(&feld.punkte, w, h)?, laenge * 0.036);
    grob.pop();
    let n = grob.len();
    if !(4..=18).contains(&n) {
        return None;
    }
    let mut achsen = Vec::new();
    for i in 0..n {
        let e = [grob[i], grob[(i + 1) % n]];
        if dist(e[0], e[1]) < laenge * 0.09 {
            return None;
        }
        achsen.push(gerade(
            e,
            &tinte,
            (r as f64 * 1.6 + laenge * 0.025).min(dist(e[0], e[1]) * 0.21),
        )?);
    }
    let mut ring = Vec::new();
    for i in 0..n {
        let p = schnitt(achsen[(i + n - 1) % n], achsen[i])?;
        if dist(p, grob[i]) > laenge * 0.10
            || p[0] < 2.
            || p[0] > w as f64 - 2.
            || p[1] < 2.
            || p[1] > h as f64 - 2.
        {
            return None;
        }
        ring.push(p)
    }
    let ecken = ring.iter().map(|&[x, y]| Pt::new(x, y)).collect::<Vec<_>>();
    crate::platte::pruefe(&ecken).ok()?;
    let linien = Lines {
        ring,
        ..Default::default()
    };
    // Keine zusätzlichen Wände oder Maßketten im erkannten Innenraum.
    let weitere = tinte
        .iter()
        .filter(|&&[x, y]| {
            if x < feld.von[0] || x > feld.bis[0] || y < feld.von[1] || y > feld.bis[1] {
                return false;
            }
            if linien
                .edges()
                .any(|e| dist([x, y], project(e, [x, y]).0) < laenge * 0.045)
            {
                return false;
            }
            let kreuze = linien.edges().filter(|[a, b]| {
                (a[1] > y) != (b[1] > y) && x < a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1])
            });
            kreuze.count() % 2 == 1
        })
        .take(d / 5 + 1)
        .count();
    if weitere > d / 5 {
        return None;
    }
    let mut linien = linien;
    offene_stellen(&mut linien, maske, w, h);
    Some(linien)
}

/// An den Ecken dürfen sich die Striche knapp verfehlen. Eine weiße
/// Strecke mitten auf der Wand bleibt bis zur Entscheidung durch den
/// Anwender offen. Aus einer Lücke allein folgt keine Tür.
pub(in crate::entwurf::linien) fn offene_stellen(
    l: &mut Lines,
    maske: &[bool],
    w: usize,
    h: usize,
) {
    let d = w.min(h) as f64;
    let r = (d * 0.008).ceil() as i32;
    let mut neu = Vec::new();
    for (i, [a, b]) in l.edges().take(l.ring.len()).enumerate() {
        let laenge = dist(a, b);
        if laenge < 16. {
            continue;
        }
        let n = laenge.ceil() as usize;
        let (x, y) = ((b[0] - a[0]) / laenge, (b[1] - a[1]) / laenge);
        let punkt = |k: usize| {
            let t = k as f64 / n as f64;
            [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
        };
        let mut start = None;
        for k in 0..=n {
            let [u, v] = punkt(k);
            let tinte = (-r..=r).any(|s| {
                let j = (u - y * s as f64).round() as i32;
                let q = (v + x * s as f64).round() as i32;
                j >= 0
                    && q >= 0
                    && j < w as i32
                    && q < h as i32
                    && maske[q as usize * w + j as usize]
            });
            if !tinte {
                start.get_or_insert(k);
                continue;
            }
            let Some(von) = start.take() else { continue };
            let laenge_leer = (k - von) as f64;
            let mitte = (k + von) as f64 * 0.5;
            if laenge_leer < (d * 0.0075).max(4.)
                || (laenge_leer <= d * 0.022
                    && (von <= (d * 0.022) as usize || n - k <= (d * 0.022) as usize))
            {
                continue;
            }
            if l.cuts.iter().any(|&(wand, t, breite, _)| {
                wand == i && (t * n as f64 - mitte).abs() <= breite * 0.5 + 2.
            }) {
                continue;
            }
            neu.push([punkt(von), punkt(k)]);
        }
    }
    l.luecken.extend(neu);
}
