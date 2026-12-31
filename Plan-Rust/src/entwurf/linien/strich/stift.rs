//! Nachzeichnung im markierten Korridor einer blassen Vorlage.
//! Beidseits einer Bleistiftspur muss das Papier heller werden. Ein
//! einzelnes Wort oder eine Schraffur reicht als Beleg nicht aus.
use super::*;

struct Profil {
    t: f64,
    tinte: Vec<f64>,
}
#[derive(Clone, Copy, Debug)]
struct Linie {
    a: f64,
    b: f64,
    staerke: f64,
    deckung: f64,
}

fn profile(img: &GrayImage, a: Pt, b: Pt, n: Pt, r: i32) -> Vec<Profil> {
    let anzahl = (a.dist(b) * 0.82).round().clamp(54., 256.) as usize;
    (0..anzahl)
        .map(|j| {
            let t = 0.05 + 0.9 * (j as f64 + 0.5) / anzahl as f64;
            let ort = a + (b - a) * t;
            let licht = (-r - 8..=r + 8)
                .map(|k| helle(img, ort + n * k as f64))
                .collect::<Vec<_>>();
            let mut delta = licht
                .windows(2)
                .map(|p| (p[1] - p[0]).abs())
                .collect::<Vec<_>>();
            delta.sort_by(f64::total_cmp);
            let unruhe = delta[delta.len() / 2].max(0.35);
            let linie = |j: usize| {
                let links = (licht[j - 4] + licht[j - 5] + licht[j - 6]) / 3.;
                let rechts = (licht[j + 4] + licht[j + 5] + licht[j + 6]) / 3.;
                let z = licht[j] * 0.68 + 0.16 * (licht[j - 1] + licht[j + 1]);
                let kontrast = 0.6 * links.min(rechts) + 0.2 * (links + rechts) - z;
                ((kontrast - 1.1 * unruhe - 0.65) / (7. + 2. * unruhe)).clamp(0., 1.)
            };
            let roh = (6..licht.len() - 6).map(linie).collect::<Vec<_>>();
            let tinte = roh
                .windows(3)
                .map(|v| 0.24 * (v[0] + v[2]) + 0.52 * v[1])
                .collect();
            Profil { t, tinte }
        })
        .collect()
}

fn messen(stationen: &[Profil], r: i32, a: f64, b: f64) -> Linie {
    let mut teil = [0.; 9];
    let mut deckung = 0.;
    let n = stationen.len();
    for (j, p) in stationen.iter().enumerate() {
        let k = (r + 1) as f64 + a + (b - a) * p.t;
        let i = k.floor() as usize;
        let z = p.tinte[i] + (p.tinte[i + 1] - p.tinte[i]) * (k - i as f64);
        teil[j * 9 / n] += z;
        if z > 0.085 {
            deckung += 1.;
        }
    }
    // Die beiden stärksten Abschnitte zählen nur wie der drittstärkste.
    // So dominieren die Enden einer Maßlinie und dunkle Zahlen nicht.
    teil.sort_by(f64::total_cmp);
    let staerke = (teil[..7].iter().sum::<f64>() + 2. * teil[6]) / n as f64;
    Linie {
        a,
        b,
        staerke,
        deckung: deckung / n as f64,
    }
}
fn unabhaengig(k: Linie, l: Linie) -> bool {
    let (a, b) = (k.a - l.a, k.b - l.b);
    a * b > 0. && a.abs().min(b.abs()) > 4.5
}

pub(super) fn suchen(img: &GrayImage, a: Pt, b: Pt, radius: i32) -> Option<(Pt, Pt)> {
    let l = a.dist(b);
    if l < 44. {
        return None;
    }
    let n = Pt::new((b.y - a.y) / l, (a.x - b.x) / l);
    let r = radius.min((0.20 * l) as i32);
    let p = profile(img, a, b, n, r);
    let mut alle = Vec::new();
    for x in (-r..=r).step_by(2) {
        for y in (-r..=r).step_by(2) {
            if (x - y).abs() as f64 > l * 0.22 {
                continue;
            }
            alle.push(messen(&p, r, x as f64, y as f64));
        }
    }
    alle.sort_by(|x, y| x.staerke.total_cmp(&y.staerke));
    let dunkel = alle[alle.len() / 2].staerke;
    let schwankung = (alle[alle.len() * 3 / 4].staerke - dunkel).max(0.003);
    let grenze = (dunkel + 5. * schwankung).max(dunkel * 2.).max(0.06);
    let mut kandidaten = Vec::<Linie>::new();
    for k in alle.iter().rev() {
        if k.staerke < 0.7 * grenze || kandidaten.len() >= 8 {
            break;
        }
        if kandidaten.iter().any(|&v| !unabhaengig(*k, v)) {
            continue;
        }
        let mut best = *k;
        for schritt in [1., 0.5, 0.25] {
            let start = best;
            for x in -2..=2 {
                for y in -2..=2 {
                    let u = start.a + schritt * x as f64;
                    let v = start.b + schritt * y as f64;
                    if u.abs().max(v.abs()) > r as f64 {
                        continue;
                    }
                    let q = messen(&p, r, u, v);
                    if q.staerke > best.staerke {
                        best = q
                    }
                }
            }
        }
        if best.staerke >= grenze && best.deckung >= 0.34 {
            kandidaten.push(best);
        }
    }
    kandidaten.sort_by(|x, y| y.staerke.total_cmp(&x.staerke));
    let k = *kandidaten.first()?;
    let mut zweite = None;
    for &z in kandidaten.iter().skip(1) {
        if z.staerke < 0.46 * k.staerke {
            continue;
        }
        let (x, y) = (k.a - z.a, k.b - z.b);
        let parallel = (x - y).abs() <= 3.0 + 0.12 * x.abs().min(y.abs());
        if parallel
            && (x.abs() + y.abs()) * 0.5 <= (r as f64 * 1.25).min(l * 0.20)
            && zweite.is_none()
        {
            zweite = Some(z);
        } else if z.staerke > 0.8 * k.staerke
            || (zweite.is_some() && parallel && z.staerke > 0.65 * k.staerke)
        {
            return None;
        }
    }
    // Eine Doppellinie beschreibt zwei Wandflanken, deren Achse genau
    // dazwischen liegt. Die Wahl der Achse bleibt in der Vorschau prüfbar.
    // Ein einzelner Strich kann eine Raumkante, eine Maßlinie oder
    // eine Wandseite sein. Er belegt noch keine Wandachse.
    let z = zweite?;
    let x = (k.a + z.a) * 0.5;
    let y = (k.b + z.b) * 0.5;
    Some((a + n * x, b + n * y))
}
