//! Der Rand einer zusammenhängenden weißen Bildfläche wird einmal
//! umlaufen. Möbel im Inneren besitzen eigene Ränder und gehen nicht in
//! die Wandachsen ein. Die Belegung des Achsrasters ergibt sich danach aus
//! der ursprünglichen Fläche, auch bei L-, U- oder T-förmigen Zimmern.
use super::{Feld, P};

fn rand(raum: &Feld, maske: &mut [bool], w: usize) -> Option<Vec<P>> {
    for &p in &raum.punkte {
        maske[p as usize] = true
    }
    let start = raum.punkte[0] as usize;
    let (mut x, mut y) = (start % w, start / w);
    let mut spur = vec![];
    let mut lauf = 0;
    loop {
        spur.push([x as f64, y as f64]);
        // Alle vier Pixel um den Gitterpunkt sind adressierbar, weil
        // Komponenten am Bildrand bereits verworfen worden sind.
        match lauf {
            0 => x += 1,
            1 => y += 1,
            2 => x -= 1,
            _ => y -= 1,
        }
        let p = y * w + x;
        if p == start {
            break;
        }
        if spur.len() > 16 * maske.len().isqrt() {
            return None;
        }
        let nah = [maske[p], maske[p - 1], maske[p - w - 1], maske[p - w]];
        lauf = [(lauf + 1) % 4, lauf, (lauf + 3) % 4]
            .into_iter()
            .find(|&r| nah[r] && !nah[(r + 3) % 4])?;
    }
    for &p in &raum.punkte {
        maske[p as usize] = false
    }
    Some(spur)
}

fn tragend(spur: &[P], d: f64, werte: &mut [Vec<f64>; 2]) {
    let n = spur.len();
    let r = (d * 0.044).round() as usize;
    if n <= 4 * r {
        return;
    }
    for i in 0..n {
        let anfang = spur[(i + n - r) % n];
        let ende = spur[(i + r) % n];
        let hier = spur[i];
        for k in 0..2 {
            // Die Umgebung muss auf beiden Seiten in gleicher Richtung
            // weiterlaufen. So erzeugt eine Rundung keine durchgehende Achse.
            let l = 1 - k;
            let links = hier[l] - anfang[l];
            let rechts = ende[l] - hier[l];
            if links * rechts < (r * r) as f64 * 0.66
                || (hier[k] - anfang[k]).abs() > 0.012 * d
                || (hier[k] - ende[k]).abs() > 0.012 * d
            {
                continue;
            }
            werte[k].push(hier[k]);
        }
    }
}
fn gruppieren(mut normal: Vec<f64>, d: f64) -> Vec<f64> {
    normal.sort_by(f64::total_cmp);
    let mut t = normal.as_slice();
    let mut out: Vec<f64> = vec![];
    while !t.is_empty() {
        let n = t.partition_point(|&x| x - t[0] <= d * 0.032);
        if n as f64 >= d * 0.039 {
            let u = t[..n].iter().sum::<f64>() / n as f64;
            if let Some(v) = out.last_mut() {
                if u - *v <= 0.028 * d {
                    *v = (*v + u) * 0.5;
                    t = &t[n..];
                    continue;
                }
            }
            out.push(u);
        }
        t = &t[n..];
    }
    out
}
type Raster = (Vec<f64>, Vec<f64>, Vec<Vec<Option<usize>>>, Vec<[P; 2]>);
pub(super) fn aufteilen(raeume: &[Feld], w: usize, h: usize, d: f64) -> Option<Raster> {
    let mut maske = vec![false; w * h];
    let mut werte = [vec![], vec![]];
    let mut schraeg = vec![];
    for f in raeume {
        let mut rand = rand(f, &mut maske, w)?;
        // Lange, geneigte Seiten separat sichern. Türflügel und kurze
        // Unebenheiten zählen nicht zur Außenkante eines Baukörpers.
        rand.push(rand[0]);
        let kontur = super::super::simplify(&rand, d * 0.018);
        for p in kontur.windows(2) {
            let dx = (p[0][0] - p[1][0]).abs();
            let dy = (p[0][1] - p[1][1]).abs();
            if dx.min(dy) > 0.06 * d && dx.hypot(dy) > 0.16 * d {
                schraeg.push([p[0], p[1]]);
            }
        }
        rand.pop();
        tragend(&rand, d, &mut werte);
    }
    let [x, y] = werte.map(|v| gruppieren(v, d));
    if !(2..=64).contains(&x.len()) || !(2..=64).contains(&y.len()) {
        return None;
    }
    let (nx, ny) = (x.len() - 1, y.len() - 1);
    let ordnen = |t: &[f64], n| {
        (0..n)
            .map(|p| {
                let p = p as f64;
                if p < t[0] - d * 0.018 || p > t[t.len() - 1] + d * 0.018 {
                    return None;
                }
                Some(
                    t.partition_point(|u| *u <= p)
                        .saturating_sub(1)
                        .min(t.len() - 2),
                )
            })
            .collect::<Vec<_>>()
    };
    let spalte = ordnen(&x, w);
    let reihe = ordnen(&y, h);
    let mut besetzung = vec![vec![None; nx]; ny];
    for (nr, f) in raeume.iter().enumerate() {
        let mut anzahl = vec![0usize; nx * ny];
        for &p in &f.punkte {
            let p = p as usize;
            if let (Some(i), Some(j)) = (spalte[p % w], reihe[p / w]) {
                anzahl[j * nx + i] += 1
            }
        }
        let mut belegt = 0;
        for j in 0..ny {
            for i in 0..nx {
                let flaeche = (x[i + 1] - x[i]) * (y[j + 1] - y[j]);
                let n = anzahl[j * nx + i];
                if (n as f64) < flaeche * 0.28 {
                    continue;
                }
                if besetzung[j][i].replace(nr).is_some() {
                    return None;
                }
                belegt += n;
            }
        }
        if belegt * 100 < f.punkte.len() * 91 {
            // Bei einem schmalen Bad kann sich die von Hand gezogene Wand
            // um eine Strichbreite neben der gemittelten Achse befinden.
            // Ausschließlich Randpixel vor einer eigenen belegten Zelle
            // nachzählen. Zwischenräume bleiben leer.
            if belegt * 100 < f.punkte.len() * 76 {
                return None;
            }
            let tol = 0.018 * d;
            let am_rand = |&p: &u32| {
                let (u, v) = (p as usize % w, p as usize / w);
                let (Some(i), Some(j)) = (spalte[u], reihe[v]) else {
                    return false;
                };
                if besetzung[j][i] == Some(nr) {
                    return false;
                }
                let (u, v) = (u as f64, v as f64);
                for b in j.saturating_sub(1)..=(j + 1).min(ny - 1) {
                    for a in i.saturating_sub(1)..=(i + 1).min(nx - 1) {
                        if besetzung[b][a] != Some(nr) {
                            continue;
                        }
                        let dx = u - u.clamp(x[a], x[a + 1]);
                        let dy = v - v.clamp(y[b], y[b + 1]);
                        if dx * dx + dy * dy <= tol * tol {
                            return true;
                        }
                    }
                }
                false
            };
            let zusatz = f.punkte.iter().copied().filter(am_rand).count();
            if (belegt + zusatz) * 100 < f.punkte.len() * 91 {
                return None;
            }
        }
    }
    Some((x, y, besetzung, schraeg))
}
