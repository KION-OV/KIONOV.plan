//! LAND-14 · Oberer Abschluss einer Außenwand: wo die Dachhaut die
//! Außenwandflucht schneidet und ob die Wand an einer Traufe oder an einem
//! Giebel liegt.
//!
//! Die Dachflächen kommen unverändert aus dem Gebäudemodell. Hier wird nur
//! abgelesen und eingeordnet. Was keine der beiden Formen ist, bleibt offen und
//! wird benannt.
use super::haus::{Dachteil, Hauslage, Koerper};
use super::*;
use crate::platte::strecken;

/// So weit innerhalb der Flucht wird das Dach über der Wand gesucht. Auf der
/// Flucht selbst liegt ohne Überstand schon der Dachrand.
const VERSATZ: f64 = 0.005;
/// Kürzere Stücke entstehen an Graten durch den Versatz.
const SPLITTER: f64 = 0.05;
/// Bis zu dieser Neigung in Grad zählt ein Dach als flach, wie im Dachmodell.
/// Es gilt die steilste Fläche. Oben kann ein Mansard- oder Tonnendach flacher
/// sein.
const FLACH: f64 = 5.;
/// Höhen gelten bis zu diesem Unterschied in m als gleich.
const GLEICH: f64 = 0.01;
/// Steigung, bis zu der eine Dachkante als waagerecht gilt.
const WAAGERECHT: f64 = 0.01;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kopf {
    /// Die Wand zählt bis hierher voll. Höhe am Anfang und am Ende.
    Wand([f64; 2]),
    /// Höhe der Traufe, Dachhöhe darüber und steilste Neigung in Grad.
    Traufe { z: f64, dach: f64, neigung: f64 },
    /// Station und Höhe der Giebellinie über dem Fuß des Giebels.
    Giebel { profil: Vec<[f64; 2]>, fuss: f64, neigung: f64 },
    /// Nicht unterstützt. Bis `z` steht die Wand mindestens.
    Offen { z: f64, grund: String },
}
/// Stück der Wand zwischen zwei Stationen in Metern.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Abschnitt {
    pub von: f64,
    pub bis: f64,
    /// Dach über dem Stück, leer ohne Dach.
    pub dach: String,
    pub kopf: Kopf,
}

enum Oben<'a> {
    /// Ein höheres Geschoss oder kein Dach.
    Decke,
    Dach(&'a Dachteil),
}

/// Abschnitte der Wand `a`–`b` von Geschoss `k`. `innen` zeigt ins Haus.
pub(super) fn koepfe(haus: &Hauslage, k: &Koerper, a: Pt, b: Pt, innen: Pt) -> Vec<Abschnitt> {
    let l = a.dist(b);
    let u = (b - a) * (1. / l);
    let hinein = |d: f64| (a + innen * d, b + innen * d);
    let (p, q) = hinein(VERSATZ);
    let hoeher: Vec<(f64, f64)> =
        haus.koerper.iter().filter(|h| h.geschoss && h.unten > k.unten + GLEICH).flat_map(|h| strecken(&h.ring, p, q)).collect();
    let mut dach: Vec<(f64, f64, &Dachteil)> = Vec::new();
    for d in &haus.dach {
        // Hinter einer Attika endet das Dach an der Innenseite der Wand.
        let v = d.attika.map_or(VERSATZ, |x| x[1] + VERSATZ);
        let (p, q) = hinein(v);
        for (x, y) in strecken(&d.ring, p, q) {
            let rand = if d.attika.is_some() { v + 0.02 } else { 0. };
            dach.push((if x <= rand { 0. } else { x }, if y >= l - rand { l } else { y }, d));
        }
    }
    let mut marken: Vec<f64> = hoeher.iter().copied().chain(dach.iter().map(|d| (d.0, d.1))).flat_map(|(x, y)| [x, y]).filter(|x| (1e-4..l - 1e-4).contains(x)).collect();
    marken.extend([0., l]);
    marken.sort_by(f64::total_cmp);
    marken.dedup_by(|x, y| *x - *y < 1e-4);
    let ort = |s: f64| a + u * s;
    let mut stuecke: Vec<(f64, f64, Oben)> = Vec::new();
    for w in marken.windows(2) {
        let m = (w[0] + w[1]) * 0.5;
        let oben = if hoeher.iter().any(|h| h.0 <= m && m <= h.1) {
            Oben::Decke
        } else {
            // Das niedrigste Dach über dem Fußboden schließt die Wand ab.
            dach.iter()
                .filter(|d| d.0 <= m && m <= d.1)
                .map(|d| (d.2.attika.map_or_else(|| d.2.hoehe(ort(m)), |x| x[0]), d.2))
                .filter(|d| d.0 >= k.unten)
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .map_or(Oben::Decke, |d| Oben::Dach(d.1))
        };
        stuecke.push((w[0], w[1], oben));
    }
    // Splitter gehen im Nachbarstück auf.
    if stuecke.iter().any(|s| s.1 - s.0 >= SPLITTER) {
        stuecke.retain(|s| s.1 - s.0 >= SPLITTER);
        let n = stuecke.len();
        stuecke[0].0 = 0.;
        stuecke[n - 1].1 = l;
        for i in 1..n {
            stuecke[i].0 = stuecke[i - 1].1;
        }
    }
    let mut out: Vec<Abschnitt> = Vec::new();
    // Zusammenhängende Giebellinie: Dachname, Punkte und steilste Neigung.
    let mut giebel: Option<(String, Vec<[f64; 2]>, f64)> = None;
    for (von, bis, oben) in stuecke {
        let d = match oben {
            Oben::Decke => {
                out.extend(giebel.take().map(giebel_bilden));
                out.push(Abschnitt { von, bis, dach: String::new(), kopf: Kopf::Wand([k.oben; 2]) });
                continue;
            }
            Oben::Dach(d) => d,
        };
        let g = Pt::new(d.ebene[0], d.ebene[1]);
        let (quer, laengs) = (g.x * innen.x + g.y * innen.y, g.x * u.x + g.y * u.y);
        let (z0, z1) = (d.hoehe(ort(von)), d.hoehe(ort(bis)));
        let flach = haus.dach.iter().filter(|t| t.dach == d.dach).all(|t| t.neigung() <= FLACH);
        if d.attika.is_none() && !flach && quer.abs() <= WAAGERECHT && laengs.abs() > WAAGERECHT {
            match &mut giebel {
                Some((name, profil, neigung)) if *name == d.dach && profil.last().is_some_and(|x| (x[1] - z0).abs() <= GLEICH) => {
                    profil.push([bis, z1]);
                    *neigung = neigung.max(d.neigung());
                }
                _ => {
                    out.extend(giebel.take().map(giebel_bilden));
                    giebel = Some((d.dach.clone(), vec![[von, z0], [bis, z1]], d.neigung()));
                }
            }
            continue;
        }
        out.extend(giebel.take().map(giebel_bilden));
        let kopf = if let Some(x) = d.attika {
            Kopf::Wand([x[0]; 2])
        } else if flach || laengs.abs() <= WAAGERECHT && quer < 0. {
            // Am Pultfirst reicht die Wand bis zur Dachhaut.
            Kopf::Wand([z0, z1])
        } else if laengs.abs() <= WAAGERECHT {
            let z = z0.min(z1);
            let (dach, neigung) = aufstieg(&haus.dach, d, a, u, innen, [von, bis]);
            Kopf::Traufe { z, dach, neigung }
        } else {
            Kopf::Offen { z: z0.min(z1), grund: format!("„{}“ schneidet eine Außenwand schräg. Diese Form ist nicht unterstützt", d.dach) }
        };
        out.push(Abschnitt { von, bis, dach: d.dach.clone(), kopf });
    }
    out.extend(giebel.take().map(giebel_bilden));
    // Ein gewölbtes Dach hat keine Neigung, für die ein Anteil gelten könnte.
    // Die Wand steht mindestens bis zur Traufe.
    for x in &mut out {
        let z = match &x.kopf {
            Kopf::Traufe { z, .. } => *z,
            Kopf::Giebel { fuss, .. } => *fuss,
            _ => continue,
        };
        if haus.dach.iter().any(|t| t.gewoelbt && t.dach == x.dach) {
            x.kopf = Kopf::Offen { z, grund: format!("„{}“ ist gewölbt. Diese Form ist nicht unterstützt", x.dach) };
        }
    }
    // Neben einer offenen Form, etwa am Krüppelwalm, steht auch der Dachanteil
    // der übrigen Stücke nicht fest.
    if out.iter().any(|x| matches!(x.kopf, Kopf::Offen { .. })) {
        for x in &mut out {
            match &mut x.kopf {
                Kopf::Traufe { dach, .. } => *dach = 0.,
                Kopf::Giebel { fuss, .. } => x.kopf = Kopf::Wand([*fuss; 2]),
                _ => {}
            }
        }
    }
    out
}

fn giebel_bilden((dach, profil, neigung): (String, Vec<[f64; 2]>, f64)) -> Abschnitt {
    let (a, b) = (profil[0], profil[profil.len() - 1]);
    let fuss = profil.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let kopf = if (a[1] - b[1]).abs() <= GLEICH && (a[1] - fuss).abs() <= GLEICH {
        Kopf::Giebel { profil, fuss, neigung }
    } else {
        Kopf::Offen { z: fuss, grund: format!("„{dach}“ schließt eine Außenwand mit ungleich hohen Traufen ab. Diese Form ist nicht unterstützt") }
    };
    Abschnitt { von: a[0], bis: b[0], dach, kopf }
}

/// Höhe des Dachs über der Traufe, rechtwinklig zur Wand bis zum First
/// verfolgt, und die steilste Neigung auf diesem Weg.
fn aufstieg(teile: &[Dachteil], d: &Dachteil, a: Pt, u: Pt, innen: Pt, [von, bis]: [f64; 2]) -> (f64, f64) {
    let eigene: Vec<&Dachteil> = teile.iter().filter(|t| t.dach == d.dach).collect();
    let mut stationen = vec![(von + bis) * 0.5];
    for p in eigene.iter().flat_map(|t| &t.ring) {
        let v = *p - a;
        let s = v.x * u.x + v.y * u.y;
        stationen.extend([s - GLEICH, s + GLEICH].into_iter().filter(|s| (von + GLEICH..bis - GLEICH).contains(s)));
    }
    let (mut dach, mut neigung) = (0_f64, d.neigung());
    for s in stationen {
        let fuss = a + u * s;
        let zuege: Vec<(f64, f64, &Dachteil)> =
            eigene.iter().flat_map(|t| strecken(&t.ring, fuss, fuss + innen * 1000.).into_iter().map(move |(x, y)| (x, y, *t))).collect();
        let z0 = d.hoehe(fuss);
        let (mut ort, mut z) = (VERSATZ, d.hoehe(fuss + innen * VERSATZ));
        for _ in 0..=zuege.len() {
            let weiter = zuege.iter().find(|w| w.0 <= ort + 1e-3 && w.1 > ort + 2e-3 && (w.2.hoehe(fuss + innen * ort) - z).abs() <= GLEICH);
            let Some((_, y, t)) = weiter else { break };
            let ende = t.hoehe(fuss + innen * *y);
            if ende < z - 1e-6 {
                break;
            }
            if ende > z + 1e-6 {
                neigung = neigung.max(t.neigung());
            }
            (ort, z) = (*y, ende);
        }
        dach = dach.max(z - z0);
    }
    (dach, neigung)
}
