//! Aus gemeinsam erkannten Raumseiten genau einen Umriss und die
//! dazwischenliegenden Wände bilden. Lücken, Höfe und Eckkontakte werden
//! nicht zu einem Rechteck aufgefüllt.
use super::{Lines, P};
use std::collections::BTreeMap;

fn belegt([a, b]: [P; 2], bild: &[bool], w: usize, h: usize, tol: f64) -> bool {
    let l = super::super::dist(a, b);
    let mut n = 0;
    let k = if (a[0] - b[0]).abs() < (a[1] - b[1]).abs() {
        0
    } else {
        1
    };
    // Die Toleranz gilt senkrecht zur Linie. Bei einer schrägen Wand
    // ist der in Bildzeilen gemessene Abstand entsprechend größer.
    if !l.is_finite() || l <= tol * 0.75 {
        return false;
    }
    let radius = (tol * l / (a[1 - k] - b[1 - k]).abs()).round() as isize;
    for i in 0..64 {
        let t = (i as f64 + 0.5) / 64.;
        let mut p = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
        let achse = p[k];
        if (-radius..=radius).any(|s| {
            p[k] = achse + s as f64;
            let (x, y) = (p[0].round() as isize, p[1].round() as isize);
            x >= 0
                && y >= 0
                && (x as usize) < w
                && (y as usize) < h
                && bild[y as usize * w + x as usize]
        }) {
            n += 1;
        }
    }
    n >= 54
}

pub(super) fn verbinden(
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<Vec<Option<usize>>>,
    schraeg: &[[P; 2]],
    bild: &[bool],
    w: usize,
    h: usize,
    d: f64,
) -> Option<Lines> {
    let punkt = |[i, j]: [usize; 2]| [x[i], y[j]];
    let mut weiter = BTreeMap::new();
    let mut innen = vec![];
    for k in 0..2 {
        let (quer, lang) = if k == 0 {
            (x.len(), y.len())
        } else {
            (y.len(), x.len())
        };
        let stelle = |u, v| if k == 0 { [u, v] } else { [v, u] };
        for u in 0..quer {
            let mut anfang = None;
            for v in 0..lang {
                let feld = |n| {
                    let [i, j] = stelle(n, v);
                    z.get(j).and_then(|r| r.get(i)).copied().flatten()
                };
                let a = u.checked_sub(1).and_then(feld);
                let b = feld(u);
                if a != b && a.is_some() && b.is_some() {
                    anfang.get_or_insert(v);
                    continue;
                }
                if let Some(v0) = anfang.take() {
                    innen.push([punkt(stelle(u, v0)), punkt(stelle(u, v))]);
                }
                if a.is_some() == b.is_some() {
                    continue;
                }
                let (q, r) = (stelle(u, v), stelle(u, v + 1));
                let (von, bis) = if (k == 0) == a.is_some() {
                    (q, r)
                } else {
                    (r, q)
                };
                // An einer bloßen Eckberührung verzweigt der Rand.
                if weiter.insert(von, bis).is_some() {
                    return None;
                }
            }
        }
    }
    let start = *weiter.keys().min_by_key(|&&[i, j]| (j, i))?;
    let mut ring = vec![];
    let mut hier = start;
    let mut kam_von = None;
    loop {
        let nach = weiter.remove(&hier)?;
        let richtung = hier[0] == nach[0];
        if kam_von != Some(richtung) {
            ring.push(punkt(hier))
        }
        kam_von = Some(richtung);
        hier = nach;
        if hier == start {
            break;
        }
    }
    if !weiter.is_empty() || ring.len() < 4 {
        return None;
    }
    let mut linien = Lines {
        ring,
        inside: innen,
        ..Default::default()
    };
    if !schraeg.is_empty() {
        anschnitt(&mut linien, schraeg, d, bild, w, h)
    }
    if linien.ring.len() < 3 {
        return None;
    }
    if linien.edges().any(|e| !belegt(e, bild, w, h, d * 0.031)) {
        return None;
    }
    Some(linien)
}
// Schrägen verbinden zwei nachgewiesene Wandstücke. Beide Enden
// müssen in der Skizze auf den benachbarten Achsen liegen. Ein kurzer
// Abstand zu einer Trennwand wird bis zu ihrem Anschluss ausgeglichen.
fn anschnitt(linien: &mut Lines, schraeg: &[[P; 2]], d: f64, bild: &[bool], w: usize, h: usize) {
    use super::super::{dist, project};
    let n = linien.ring.len();
    let mut neu = vec![];
    for i in 0..n {
        let e = linien.ring[i];
        let a = linien.ring[(n + i - 1) % n];
        let b = linien.ring[(i + 1) % n];
        let kante = |a: P, p: P| -> Option<P> {
            let (mut f, _) = project([a, e], p);
            if dist(p, f) > 0.046 * d || dist(f, e) < 0.058 * d {
                return None;
            }
            if let Some(q) = linien
                .inside
                .iter()
                .flatten()
                .copied()
                .filter(|&q| dist(project([a, e], q).0, q) < 0.01)
                .min_by(|&u, &v| dist(f, u).total_cmp(&dist(f, v)))
            {
                if dist(f, q) < 0.052 * d {
                    f = q
                }
            }
            if dist(f, a) < 0.032 * d {
                f = a;
            }
            if linien
                .inside
                .iter()
                .flatten()
                .any(|&q| dist(q, f) > 0.01 && dist(project([f, e], q).0, q) < 0.01)
            {
                return None;
            }
            Some(f)
        };
        let knick = schraeg
            .iter()
            .flat_map(|&[u, v]| [[u, v], [v, u]])
            .find_map(|[u, v]| {
                let links = kante(a, u)?;
                let rechts = kante(b, v)?;
                if !belegt([links, rechts], bild, w, h, d * 0.026) {
                    return None;
                }
                // Eine schon nachgewiesene Ecke nicht mit einer Linie im
                // Rauminneren abschneiden.
                let nah = |q: P| [e[0] + (q[0] - e[0]) * 0.62, e[1] + (q[1] - e[1]) * 0.62];
                if belegt([e, nah(links)], bild, w, h, 0.013 * d)
                    && belegt([e, nah(rechts)], bild, w, h, 0.013 * d)
                {
                    return None;
                }
                Some([links, rechts])
            });
        if let Some([l, r]) = knick {
            if l != a {
                neu.push(l);
            }
            if r != b {
                neu.push(r);
            }
        } else {
            neu.push(e)
        }
    }
    linien.ring = neu;
}
