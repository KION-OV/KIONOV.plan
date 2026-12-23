//! Tragachsen aus Stützen, Trägern und belegten tragenden Wänden. Im Modell
//! gibt es keine gezeichneten Achsen, sie werden aus der Lage der Bauteile
//! abgeleitet. Bauteile auf derselben Geraden gehören über alle Geschosse zu
//! einer Achse.
use super::bauteile::{Art, Bauteil, Form};
use super::geometrie::{dot, richtung};
use crate::kern::Pt;
use std::collections::BTreeSet;

/// Bauteile bis zu diesem seitlichen Abstand liegen auf einer Achse, in
/// Metern. Festlegung des Programms.
pub(super) const ACHSTOLERANZ: f64 = 0.05;
/// Größter Winkel zwischen Bauteil und Achse in Grad.
const WINKELTOLERANZ: f64 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tragachse {
    /// Zahl für Achsen, die im Plan senkrecht laufen, Buchstabe für
    /// waagerechte, „S1“ für schräge.
    pub name: String,
    /// Richtung in Grad, −0,5 bis unter 179,5.
    pub winkel: f64,
    /// Abstand der Geraden vom Projektnullpunkt in Metern.
    pub abstand: f64,
    pub von: Pt,
    pub bis: Pt,
    pub teile: Vec<usize>,
    pub ebenen: BTreeSet<usize>,
}

fn einheit(winkel: f64) -> Pt {
    let (s, c) = winkel.to_radians().sin_cos();
    Pt::new(c, s)
}
fn normale(winkel: f64) -> Pt {
    let u = einheit(winkel);
    Pt::new(-u.y, u.x)
}
fn winkel_von(a: Pt, b: Pt) -> f64 {
    let u = richtung(a, b);
    let w = u.y.atan2(u.x).to_degrees().rem_euclid(180.);
    // 179,8° wird −0,2°, damit die Normale zu der von 0° passt.
    if 180. - w <= WINKELTOLERANZ {
        w - 180.
    } else {
        w
    }
}
fn winkelabstand(a: f64, b: f64) -> f64 {
    let d = (a - b).abs();
    d.min(180. - d)
}

/// Gerade mit den Bauteilen darauf.
struct Gerade {
    winkel: f64,
    abstand: f64,
    teile: Vec<usize>,
}

pub(crate) fn ableiten(teile: &[Bauteil]) -> Vec<Tragachse> {
    let mut geraden: Vec<Gerade> = Vec::new();
    let mut linien: Vec<(usize, Pt, Pt)> = teile
        .iter()
        .enumerate()
        .filter(|(_, t)| t.geklaert && matches!(t.art, Art::Wand | Art::Traeger))
        .filter_map(|(i, t)| match t.form {
            Form::Linie { a, b, .. } => Some((i, a, b)),
            _ => None,
        })
        .collect();
    // Lange Bauteile legen die Lage fest, kurze ordnen sich zu.
    linien.sort_by(|x, y| y.1.dist(y.2).total_cmp(&x.1.dist(x.2)).then(x.0.cmp(&y.0)));
    for (i, a, b) in linien {
        let w = winkel_von(a, b);
        let passt = geraden.iter_mut().find(|g| {
            let n = normale(g.winkel);
            winkelabstand(g.winkel, w) <= WINKELTOLERANZ
                && [a, b]
                    .iter()
                    .all(|p| (dot(*p, n) - g.abstand).abs() <= ACHSTOLERANZ)
        });
        match passt {
            Some(g) => g.teile.push(i),
            None => geraden.push(Gerade {
                winkel: w,
                abstand: dot(a, normale(w)),
                teile: vec![i],
            }),
        }
    }
    let stuetzen: Vec<(usize, Pt)> = teile
        .iter()
        .enumerate()
        .filter_map(|(i, t)| match t.form {
            Form::Punkt(p) if t.art == Art::Stuetze => Some((i, p)),
            _ => None,
        })
        .collect();
    let mut frei: Vec<(usize, Pt)> = Vec::new();
    for &(i, p) in &stuetzen {
        let mut drauf = false;
        for g in &mut geraden {
            if (dot(p, normale(g.winkel)) - g.abstand).abs() <= ACHSTOLERANZ {
                g.teile.push(i);
                drauf = true;
            }
        }
        if !drauf {
            frei.push((i, p));
        }
    }
    // Reihen aus mindestens zwei Stützen an verschiedenen Orten.
    for winkel in [0., 90.] {
        let n = normale(winkel);
        let mut rest = frei.clone();
        while let Some((_, p)) = rest.first().copied() {
            let s = dot(p, n);
            let (reihe, andere): (Vec<_>, Vec<_>) = rest
                .into_iter()
                .partition(|(_, q)| (dot(*q, n) - s).abs() <= ACHSTOLERANZ);
            rest = andere;
            if reihe.iter().any(|(_, q)| q.dist(p) > ACHSTOLERANZ) {
                geraden.push(Gerade {
                    winkel,
                    abstand: s,
                    teile: reihe.into_iter().map(|(i, _)| i).collect(),
                });
            }
        }
    }
    benennen(geraden, teile)
}

fn benennen(mut geraden: Vec<Gerade>, teile: &[Bauteil]) -> Vec<Tragachse> {
    // Von links nach rechts und von oben nach unten im Plan.
    let lage = |g: &Gerade| -> f64 {
        if ist(g.winkel, 90.) {
            // Die Normale einer senkrechten Achse zeigt nach links.
            -g.abstand
        } else {
            g.abstand
        }
    };
    let gruppe = |g: &Gerade| -> u8 {
        if ist(g.winkel, 90.) {
            0
        } else if ist(g.winkel, 0.) {
            1
        } else {
            2
        }
    };
    geraden.sort_by(|a, b| {
        gruppe(a)
            .cmp(&gruppe(b))
            .then(lage(a).total_cmp(&lage(b)))
            .then(a.winkel.total_cmp(&b.winkel))
    });
    let mut zaehler = [0_usize; 3];
    geraden
        .into_iter()
        .map(|g| {
            let art = usize::from(gruppe(&g));
            zaehler[art] += 1;
            let nr = zaehler[art];
            let name = match art {
                0 => nr.to_string(),
                1 => buchstaben(nr),
                _ => format!("S{nr}"),
            };
            let (u, n) = (einheit(g.winkel), normale(g.winkel));
            let (mut min, mut max) = (f64::MAX, f64::MIN);
            for i in &g.teile {
                let enden = match teile[*i].form {
                    Form::Linie { a, b, .. } => [a, b],
                    _ => [teile[*i].mitte(); 2],
                };
                for p in enden {
                    min = min.min(dot(p, u));
                    max = max.max(dot(p, u));
                }
            }
            Tragachse {
                name,
                winkel: g.winkel,
                abstand: g.abstand,
                von: n * g.abstand + u * min,
                bis: n * g.abstand + u * max,
                ebenen: g.teile.iter().map(|i| teile[*i].ebene).collect(),
                teile: g.teile,
            }
        })
        .collect()
}
fn ist(winkel: f64, soll: f64) -> bool {
    winkelabstand(winkel, soll) <= WINKELTOLERANZ
}

/// 1 → A, 26 → Z, 27 → AA.
fn buchstaben(mut n: usize) -> String {
    let mut t = Vec::new();
    while n > 0 {
        n -= 1;
        t.push(char::from(b'A' + (n % 26) as u8));
        n /= 26;
    }
    t.iter().rev().collect()
}

/// Abstände benachbarter paralleler Achsen: erste, zweite, Meter.
pub(crate) fn abstaende(achsen: &[Tragachse]) -> Vec<(usize, usize, f64)> {
    achsen
        .windows(2)
        .enumerate()
        .filter(|(_, p)| winkelabstand(p[0].winkel, p[1].winkel) <= WINKELTOLERANZ)
        .map(|(i, p)| (i, i + 1, (p[1].abstand - p[0].abstand).abs()))
        .collect()
}
