//! Kleine Räume auf einem Blatt mit mehreren Geschossen.
//!
//! Nur nach einem ausdrücklichen Klick auf eine freie Fläche auswerten.
//! Eine halb offene Linie oder ein rechteckiges Tabellenfeld reichen
//! nicht aus. Ein geschlossener Türschwenk bleibt eine Rückfrage.
use super::super::{dist, project, simplify};
use super::{kontur, Lines, P};
use crate::kern::Pt;

/// Den hellen zusammenhängenden Bereich am Klick untersuchen. Nicht
/// verbundene Zeichen in seiner Mitte ändern die Außenkontur nicht.
fn umfahren(maske: &[bool], w: usize, h: usize, start: usize) -> Option<(Vec<P>, f64)> {
    if *maske.get(start)? || w.min(h) < 270 {
        return None;
    }
    let mut innen = vec![false; maske.len()];
    let mut q = Vec::with_capacity(4096);
    let mut ecke = start;
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    q.push(start);
    innen[start] = true;
    let grenze = (maske.len() / 6).min(260_000);
    let mut ix = 0;
    while let Some(&v) = q.get(ix) {
        if q.len() > grenze {
            return None;
        }
        ix += 1;
        let (x, y) = (v % w, v / w);
        if x < 4 || y < 4 || x + 5 >= w || y + 5 >= h {
            return None;
        }
        ecke = ecke.min(v);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
        for b in [v - w, v + w, v - 1, v + 1] {
            if !innen[b] && !maske[b] {
                innen[b] = true;
                q.push(b);
            }
        }
    }
    let breit = (x1 + 1 - x0) as f64;
    let hoch = (y1 + 1 - y0) as f64;
    let d = breit.max(hoch);
    if breit.min(hoch) < (d * 0.36).max(46.)
        || q.len() < 3000
        || (q.len() as f64) < 0.54 * breit * hoch
    {
        return None;
    }
    // Vierer-Nachbarschaft. Immer an der eigenen Fläche entlanggehen,
    // auch wenn sie ein anderes Feld diagonal berührt.
    let mut ring = Vec::new();
    let mut i = ecke;
    let mut seite = 0;
    let schritte = [1, w, usize::MAX, 0usize.wrapping_sub(w)];
    loop {
        if ring.len() as f64 > 4. * (breit + hoch) {
            return None;
        }
        ring.push([(i % w) as f64, (i / w) as f64]);
        i = i.wrapping_add(schritte[seite]);
        let rechts = [i, i - 1, i - 1 - w, i - w];
        if !innen[rechts[seite]] {
            seite = (seite + 1) % 4;
        } else if innen[rechts[(seite + 3) % 4]] {
            seite = (seite + 3) % 4;
        }
        if i == ecke && seite == 0 {
            break;
        }
    }
    let von = (0..ring.len()).min_by_key(|&i| (ring[i][0] + ring[i][1]) as usize)?;
    ring.rotate_left(von);
    ring.push(ring[0]);
    let mut wege = simplify(&ring, (d * 0.025).clamp(3.1, 8.));
    wege.pop();
    (4..=46).contains(&wege.len()).then_some((wege, d))
}

fn glatten(r: &mut Vec<P>, tol: f64) {
    while r.len() > 3 {
        let n = r.len();
        let k = (0..n).find(|&i| {
            let e = [r[(i + n - 1) % n], r[(i + 1) % n]];
            let (f, t) = project(e, r[i]);
            t > 0. && t < 1. && dist(f, r[i]) <= tol
        });
        let Some(k) = k else { break };
        r.remove(k);
    }
}
/// Das längere, schräg gezeichnete Blatt läuft auf einen kurzen Bogen zu.
/// Eine längere parallele Rückseite kennzeichnet dagegen etwa einen Erker
/// oder eine Kaminnische. Die beiden bleiben im Wandzug erhalten.
fn schwenk(r: &mut Vec<P>, d: f64) -> Option<[P; 2]> {
    let n = r.len();
    let mut beste = None;
    let mut wert = 0.;
    let eps = (d * 0.022).clamp(2.4, 5.);
    for i in 0..n {
        let a = r[i];
        let vor = r[(i + n - 1) % n];
        for m in 2..=(n.saturating_sub(3)).min(6) {
            let j = (i + m) % n;
            let b = r[j];
            let nach = r[(j + 1) % n];
            let k = usize::from((b[0] - a[0]).abs() > (b[1] - a[1]).abs());
            let u = 1 - k;
            let lang = (b[u] - a[u]).abs();
            if lang < 12_f64.max(d * 0.105) || lang > d * 0.49 || (a[k] - b[k]).abs() > eps {
                continue;
            }
            let seite = (b[u] - a[u]).signum();
            let vorlauf = seite * (a[u] - vor[u]) >= 0.11 * d && (vor[k] - a[k]).abs() <= eps;
            let nachlauf = seite * (nach[u] - b[u]) >= 0.11 * d && (nach[k] - b[k]).abs() <= eps;
            if !vorlauf && !nachlauf {
                continue;
            }
            let mut min = 0f64;
            let mut max = 0f64;
            let mut diagonal = 0f64;
            let mut moeglich = true;
            for l in 0..m {
                let p = r[(i + l) % n];
                let q = r[(i + l + 1) % n];
                let t = seite * (q[u] - p[u]);
                let v = (q[k] - p[k]).abs();
                if t < -0.07 * lang || (t > lang * 0.34 && v < 0.13 * lang) {
                    moeglich = false;
                    break;
                }
                min = min.min(q[k] - a[k]);
                max = max.max(q[k] - a[k]);
                if v >= 0.23 * lang {
                    diagonal = diagonal.max(t);
                }
            }
            if !moeglich || max.min(-min) > eps || diagonal < 0.43 * lang {
                continue;
            }
            let tiefe = max.max(-min);
            if !(0.265..=0.82).contains(&(tiefe / lang)) {
                continue;
            }
            let guete =
                diagonal / lang - (tiefe / lang - 0.50).abs() * 0.5 - (a[k] - b[k]).abs() / lang;
            if guete > wert {
                beste = Some((i, m, [a, b]));
                wert = guete;
            }
        }
    }
    let (i, m, spalt) = beste?;
    r.rotate_left(i);
    r.drain(1..m);
    glatten(r, eps);
    Some(spalt)
}

/// An den langen Abschnitten die Strichmitte aus dem unveränderten
/// Bild ermitteln. Die angenommene Öffnung ist von der Probe ausgenommen.
fn wand(e: [P; 2], luecken: &[[P; 2]], maske: &[bool], w: usize, h: usize) -> Option<(Pt, Pt)> {
    let [a, b] = e;
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let k = usize::from(x.abs() > y.abs());
    let u = 1 - k;
    let quer = (a[k] - b[k]).abs();
    let lang = (a[u] - b[u]).abs();
    let schraeg = quer > (lang * 0.045).max(4.);
    if schraeg && quer < lang * 0.69 {
        return None;
    }
    let mut achsen = Vec::new();
    let mut erwartet = 0;
    for z in ((a[u].min(b[u]) + 1.5).ceil() as usize)..((a[u].max(b[u]) - 1.5) as usize) {
        let t = (z as f64 - a[u]) / (b[u] - a[u]);
        let p = [a[0] + x * t, a[1] + y * t];
        if luecken.iter().any(|&l| dist(project(l, p).0, p) < 3.) {
            continue;
        }
        erwartet += 1;
        let v = p[k].round() as i32;
        let dunkel = |j: i32| {
            let (x, y) = if k == 0 { (j, z as i32) } else { (z as i32, j) };
            x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && maske[y as usize * w + x as usize]
        };
        let Some(mitte) = (v - 4..=v + 4)
            .filter(|&j| dunkel(j))
            .min_by_key(|j| (j - v).abs())
        else {
            continue;
        };
        let (mut l, mut r) = (mitte, mitte);
        while l > v - 8 && dunkel(l - 1) {
            l -= 1
        }
        while r < v + 8 && dunkel(r + 1) {
            r += 1
        }
        if r - l > 9 {
            continue;
        }
        let ort = if schraeg { p[k] - a[k] } else { 0. };
        achsen.push((l + r) as f64 * 0.5 - ort);
    }
    if achsen.len() < 5 || achsen.len() * 10 < erwartet * 7 {
        return None;
    }
    achsen.sort_by(f64::total_cmp);
    let ort = achsen[achsen.len() / 2];
    let streuung = achsen.iter().filter(|x| (**x - ort).abs() < 2.3).count();
    if streuung * 10 < achsen.len() * 8 || (ort - a[k]).abs() > 5.5 {
        return None;
    }
    let mut punkt = a;
    punkt[k] = ort;
    let mut richtung = [x, y];
    if !schraeg {
        richtung[k] = 0.;
    }
    let l = richtung[0].hypot(richtung[1]);
    Some((
        Pt::new(punkt[0], punkt[1]),
        Pt::new(richtung[0] / l, richtung[1] / l),
    ))
}

/// Bei zwei gegenüberliegenden Einbauzeilen kann die freie Bodenfläche
/// deutlich kleiner sein als der Raum. Nur fortfahren, wenn beide Rückwände
/// einschließlich ihrer Anschlüsse durchgehend auf dem Blatt zu sehen sind.
/// Eine Aussparung ohne dahinterliegende Linie bleibt Teil der Kontur.
fn einbauten(r: &mut Vec<P>, maske: &[bool], w: usize, h: usize) -> Option<()> {
    let n = r.len();
    if n < 8 {
        return Some(());
    }
    let dunkel = |p: P| {
        let [x, y] = p.map(|v| v.round() as i32);
        x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && maske[y as usize * w + x as usize]
    };
    let quer = |a: P, b: P| {
        let d = dist(a, b).round() as usize;
        if d < 6 {
            return false;
        }
        let schritte = (2..d - 1)
            .filter(|&j| {
                let t = j as f64 / d as f64;
                let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                (-2..=2).any(|s| {
                    let k = s as f64 / d as f64;
                    dunkel([p[0] + (b[1] - a[1]) * k, p[1] - (b[0] - a[0]) * k])
                })
            })
            .count();
        schritte * 10 >= (d - 3) * 9
    };
    for i in 0..n {
        let [a, b, c, e, f, g, u, v] = std::array::from_fn(|j| r[(i + j) % n]);
        let k = usize::from((a[0] - g[0]).abs() > (a[1] - g[1]).abs());
        let laenge = dist(a, g);
        let tiefe = c[k] - b[k];
        if tiefe.abs() < 10.
            || !(0.07..=0.36).contains(&(tiefe.abs() / laenge))
            || dist(b, f) < 0.28 * laenge
            || [b, f, g].iter().any(|q| (q[k] - a[k]).abs() > 3.)
            || (c[k] - e[k]).abs() > 3.
            || (e[1 - k] - f[1 - k]).abs() > 4.
            || (c[1 - k] - b[1 - k]).abs() > 4.
            || !quer(b, f)
        {
            continue;
        }
        // Eine Kastenfront darf nicht als Wand in das Modell gelangen.
        if n != 8
            || (u[k] - v[k]).abs() > 3.
            || (u[k] - c[k]) * tiefe <= 0.
            || (a[1 - k] - v[1 - k]).abs() > 3.
            || (u[1 - k] - g[1 - k]).abs() > 3.
        {
            return None;
        }
        let rand = tiefe.round() as i32;
        let suche = (rand.abs() as f64 * 0.21).round() as i32;
        for schritt in (0..=suche).flat_map(|j| [rand - j, rand + j]) {
            let (mut neu, mut ende) = (u, v);
            neu[k] += schritt as f64;
            ende[k] += schritt as f64;
            if !quer(neu, ende) || !quer(u, neu) || !quer(v, ende) {
                continue;
            }
            // Mindestens ein Zwischensteg in der zweiten Zeile.
            let unterteilt = (1..20).any(|j| {
                let t = j as f64 / 20.;
                let p = [u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t];
                let mut q = p;
                q[k] += schritt as f64;
                quer(p, q)
            });
            if unterteilt && wand([neu, ende], &[], maske, w, h).is_some() {
                *r = vec![a, g, neu, ende];
                return Some(());
            }
        }
        return None;
    }
    Some(())
}

pub(super) fn lesen(maske: &[bool], w: usize, h: usize, start: u32) -> Option<Lines> {
    let (mut r, d) = umfahren(maske, w, h, start as usize)?;
    let mut offen = vec![schwenk(&mut r, d)?];
    while let Some(l) = schwenk(&mut r, d) {
        if offen.len() >= 4 {
            return None;
        }
        offen.push(l);
    }
    glatten(&mut r, (d * 0.022).clamp(2.5, 4.5));
    let n = r.len();
    if !(4..=20).contains(&n) {
        return None;
    }
    einbauten(&mut r, maske, w, h)?;
    let n = r.len();
    let mut seiten = Vec::with_capacity(n);
    for i in 0..n {
        let e = [r[i], r[(i + 1) % n]];
        if dist(e[0], e[1]) < (0.057 * d).max(8.) {
            return None;
        }
        seiten.push(wand(e, &offen, maske, w, h)?);
    }
    let mut ring = Vec::new();
    for i in 0..n {
        let q = kontur::schnitt(seiten[(i + n - 1) % n], seiten[i])?;
        if dist(q, r[i]) > 6.
            || q[0] < 2.
            || q[1] < 2.
            || q[0] >= w as f64 - 2.
            || q[1] >= h as f64 - 2.
        {
            return None;
        }
        ring.push(q);
    }
    let punkte = ring.iter().map(|&[x, y]| Pt::new(x, y)).collect::<Vec<_>>();
    crate::platte::pruefe(&punkte).ok()?;
    let mut linien = Lines {
        ring,
        ..Default::default()
    };
    let p = [(start as usize % w) as f64, (start as usize / w) as f64];
    if linien
        .edges()
        .filter(|[a, b]| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        })
        .count()
        % 2
        == 0
    {
        return None;
    }
    for [a, b] in offen {
        let mut fund = None;
        for e in linien.edges() {
            let (p, u) = project(e, a);
            let (q, v) = project(e, b);
            if dist(p, a) <= 5. && dist(q, b) <= 5. && v > u && dist(p, q) > 0.88 * dist(a, b) {
                if fund.is_some() {
                    return None;
                }
                fund = Some([p, q]);
            }
        }
        linien.luecken.push(fund?);
    }
    Some(linien)
}
