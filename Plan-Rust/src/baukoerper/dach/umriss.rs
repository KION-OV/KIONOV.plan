//! Dachteile aus dem Gebäudeumriss. Konvexe Umrisse bleiben ein Teil.
//! Rechtwinklige, konkave Umrisse (L, T, U) zerfallen in ein Hauptdach und
//! Anbauten. Ein Anbau reicht bis zur Mitte des Hauptdachs, dort liegt seine
//! innere Anschlusskante. Seine Ebenen schneiden das Hauptdach in der Kehle.
use super::flaechen::{bereinigen, ccw, innen, konvex, signed};
use super::*;
use crate::kern::{Doc, Kind as ItemKind};

fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Parallelversatz nach außen je Kante (gegen den Uhrzeigersinn).
pub(crate) fn versatz(ring: &[Pt], d: &[f64]) -> R<Vec<Pt>> {
    let n = ring.len();
    let lines: Vec<(Pt, Pt)> = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let u = (b - a) * (1. / a.dist(b));
            (a + Pt::new(u.y, -u.x) * d[i], u)
        })
        .collect();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p, u) = lines[(i + n - 1) % n];
        let (q, v) = lines[i];
        let k = cross(u, v);
        if k.abs() < 1e-9 {
            return Err("Zwei aufeinanderfolgende Kanten verlaufen parallel.".into());
        }
        out.push(p + u * (cross(q - p, v) / k));
    }
    crate::platte::pruefe(&out).map_err(|_| "Der Versatz ist für diesen Umriss zu groß.".to_string())?;
    Ok(out)
}

/// Umriss der Außenwände in der Außenwandflucht. Grundlage ist die Hülle
/// der Wandachsen, jede Kante rückt um die halbe Dicke ihrer Wand nach außen.
pub(crate) fn aus_waenden(doc: &Doc) -> R<Vec<Pt>> {
    an_waenden(doc, crate::platte::umriss(doc)?)
}
/// BIM-47: Außenwandflucht des Hauses. Wintergärten haben ein eigenes Dach und
/// zählen nicht mit.
pub(super) fn hausflucht(doc: &Doc, book: &Book) -> R<Vec<Pt>> {
    aus_waenden(&crate::vorbau::ohne_vorbau(doc, book))
}
/// BIM-34: Rückt eine geschlossene Hülle aus Wandachsen auf die Außenwandflucht.
pub(crate) fn an_waenden(doc: &Doc, achse: Vec<Pt>) -> R<Vec<Pt>> {
    let achse = bereinigen(ccw(achse), 1e-6);
    let n = achse.len();
    let d: Vec<f64> = (0..n)
        .map(|i| {
            let (a, b) = (achse[i], achse[(i + 1) % n]);
            doc.items
                .iter()
                .filter(|w| w.kind == ItemKind::Wall)
                .filter(|w| {
                    let near = |p: Pt| {
                        let u = b - a;
                        cross(u, p - a).abs() < 1e-3 * a.dist(b)
                    };
                    near(w.a) && near(w.b)
                })
                .map(|w| w.thick * 0.5)
                .fold(0., f64::max)
        })
        .collect();
    versatz(&achse, &d)
}

fn rechtwinklig(p: &[Pt]) -> bool {
    let n = p.len();
    (0..n).all(|i| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        (a.x - b.x).abs() < 1e-7 || (a.y - b.y).abs() < 1e-7
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rechteck {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}
impl Rechteck {
    fn ring(self) -> Vec<Pt> {
        vec![
            Pt::new(self.x0, self.y0),
            Pt::new(self.x1, self.y0),
            Pt::new(self.x1, self.y1),
            Pt::new(self.x0, self.y1),
        ]
    }
    fn w(self) -> f64 {
        self.x1 - self.x0
    }
    fn h(self) -> f64 {
        self.y1 - self.y0
    }
}

/// Seite des Anbaus, an der er das Wirtsteil berührt: 0 Süd (y0), 1 Ost (x1),
/// 2 Nord (y1), 3 West (x0). Dazu die gemeinsame Länge.
fn beruehrung(a: Rechteck, h: Rechteck) -> Option<(usize, f64)> {
    let ueber = |p0: f64, p1: f64, q0: f64, q1: f64| (p1.min(q1) - p0.max(q0)).max(0.);
    let e = 1e-7;
    let mut best: Option<(usize, f64)> = None;
    let mut nimm = |s: usize, l: f64| {
        if l > 1e-6 && best.is_none_or(|b| l > b.1) {
            best = Some((s, l))
        }
    };
    if (a.y0 - h.y1).abs() < e {
        nimm(0, ueber(a.x0, a.x1, h.x0, h.x1))
    }
    if (a.x1 - h.x0).abs() < e {
        nimm(1, ueber(a.y0, a.y1, h.y0, h.y1))
    }
    if (a.y1 - h.y0).abs() < e {
        nimm(2, ueber(a.x0, a.x1, h.x0, h.x1))
    }
    if (a.x0 - h.x1).abs() < e {
        nimm(3, ueber(a.y0, a.y1, h.y0, h.y1))
    }
    best
}

/// Hauptdach und Anbauten eines rechtwinkligen Umrisses.
fn zerlegen(ring: &[Pt]) -> R<(Rechteck, Vec<(Rechteck, usize, usize)>)> {
    let mut xs: Vec<f64> = ring.iter().map(|p| p.x).collect();
    let mut ys: Vec<f64> = ring.iter().map(|p| p.y).collect();
    for v in [&mut xs, &mut ys] {
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    }
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    if nx * ny > 400 {
        return Err("Der Umriss ist für eine automatische Dachzerlegung zu verwinkelt.".into());
    }
    let mut frei = vec![vec![false; ny]; nx];
    for (i, col) in frei.iter_mut().enumerate() {
        for (j, c) in col.iter_mut().enumerate() {
            *c = innen(ring, Pt::new((xs[i] + xs[i + 1]) * 0.5, (ys[j] + ys[j + 1]) * 0.5));
        }
    }
    let mut teile: Vec<Rechteck> = Vec::new();
    let mut anbauten = Vec::new();
    loop {
        // Größtes freies Rechteck aus Rasterzellen. Für das Hauptdach zählt
        // zuerst die kleinere Seite, damit es das breiteste Dach trägt.
        let erstes = teile.is_empty();
        let mut best: Option<(f64, f64, (usize, usize, usize, usize))> = None;
        for i0 in 0..nx {
            for j0 in 0..ny {
                if !frei[i0][j0] {
                    continue;
                }
                let mut j_max = ny;
                for i1 in i0..nx {
                    let mut j1 = j0;
                    while j1 < j_max && frei[i1][j1] {
                        j1 += 1;
                    }
                    j_max = j1;
                    if j_max == j0 {
                        break;
                    }
                    let w = xs[i1 + 1] - xs[i0];
                    let h = ys[j_max] - ys[j0];
                    let key = if erstes { (w.min(h), w * h) } else { (w * h, w.min(h)) };
                    if best.is_none_or(|b| key.0 > b.0 + 1e-9 || (key.0 > b.0 - 1e-9 && key.1 > b.1 + 1e-9)) {
                        best = Some((key.0, key.1, (i0, j0, i1, j_max)));
                    }
                }
            }
        }
        let Some((_, _, (i0, j0, i1, j1))) = best else { break };
        for col in &mut frei[i0..=i1] {
            for c in &mut col[j0..j1] {
                *c = false;
            }
        }
        let r = Rechteck { x0: xs[i0], y0: ys[j0], x1: xs[i1 + 1], y1: ys[j1] };
        if !erstes {
            let (host, seite) = teile
                .iter()
                .enumerate()
                .filter_map(|(k, h)| beruehrung(r, *h).map(|(s, l)| (k, s, l)))
                .max_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(k, s, _)| (k, s))
                .ok_or("Ein Anbau berührt kein anderes Dachteil.")?;
            anbauten.push((r, host, seite));
        }
        teile.push(r);
        if teile.len() > 8 {
            return Err("Mehr als acht Dachteile. Den Umriss vereinfachen.".into());
        }
    }
    Ok((teile[0], anbauten))
}

fn rollen(n: usize, k: Kante) -> Vec<Kante> {
    vec![k; n]
}

/// Dachteile mit Kantenrollen für eine Dachform.
pub(crate) fn teile(umriss: &[Pt], form: Form, neigung: f64) -> R<Vec<Teil>> {
    teile_mit(umriss, form, neigung, &Formmasse::default())
}
/// Wie [`teile`], mit eigenen Maßen der Dachform (BIM-36).
pub(super) fn teile_mit(umriss: &[Pt], form: Form, neigung: f64, masse: &Formmasse) -> R<Vec<Teil>> {
    let ring = bereinigen(ccw(umriss.to_vec()), 1e-6);
    crate::platte::pruefe(&ring)?;
    if signed(&ring) < 0.5 {
        return Err("Der Dachumriss ist zu klein.".into());
    }
    let n = ring.len();
    let laenge = |i: usize| ring[i].dist(ring[(i + 1) % n]);
    let richtung = |i: usize| (ring[(i + 1) % n] - ring[i]) * (1. / laenge(i));
    let laengste = (0..n).max_by(|a, b| laenge(*a).total_cmp(&laenge(*b))).unwrap();
    // Gegenüberliegende, parallele Kanten zur längsten Kante.
    let gegenueber = |k: usize| -> Vec<usize> {
        let u = richtung(k);
        (0..n)
            .filter(|&i| i != k)
            .filter(|&i| {
                let v = richtung(i);
                cross(u, v).abs() < 0.02 && u.x * v.x + u.y * v.y < 0.
            })
            .collect()
    };
    match form {
        Form::Zelt | Form::Krueppelwalm | Form::Mansard | Form::Shed | Form::Tonne => {
            formen::teile(&ring, form, neigung, masse)
        }
        Form::Flach | Form::Pult => {
            let mut kanten = rollen(n, Kante::Giebel);
            kanten[laengste] = Kante::Traufe;
            if form == Form::Pult {
                // Die am weitesten entfernte Gegenkante wird Pultfirst.
                let (a, _, m) = (ring[laengste], (), Pt::new(-richtung(laengste).y, richtung(laengste).x));
                if let Some(k) = gegenueber(laengste).into_iter().max_by(|x, y| {
                    let d = |i: usize| (ring[i] - a).x * m.x + (ring[i] - a).y * m.y;
                    d(*x).total_cmp(&d(*y))
                }) {
                    kanten[k] = Kante::Pultfirst;
                }
            }
            Ok(vec![Teil {
                ring,
                kanten,
                neigung: if form == Form::Flach { FLACH } else { neigung },
                profil: None,
            }])
        }
        _ if konvex(&ring) => {
            let mut kanten = rollen(n, Kante::Traufe);
            let gegen = gegenueber(laengste);
            if form == Form::Sattel && !gegen.is_empty() {
                kanten = rollen(n, Kante::Giebel);
                kanten[laengste] = Kante::Traufe;
                for k in gegen {
                    kanten[k] = Kante::Traufe;
                }
            }
            Ok(vec![Teil { ring, kanten, neigung, profil: None }])
        }
        _ if rechtwinklig(&ring) => {
            let (haupt, anbauten) = zerlegen(&ring)?;
            let mut out = Vec::new();
            // Hauptdach. Beim Satteldach liegen die Traufen an den langen
            // Seiten, beim Quadrat parallel zum ersten Anschluss.
            let quer = |s: usize| s % 2; // 0: Anschluss waagerecht (Süd/Nord)
            let traufen_waagerecht = if (haupt.w() - haupt.h()).abs() < 1e-6 {
                anbauten.first().is_none_or(|a| quer(a.2) == 0)
            } else {
                haupt.w() > haupt.h()
            };
            let kanten = match form {
                Form::Sattel => {
                    if traufen_waagerecht {
                        vec![Kante::Traufe, Kante::Giebel, Kante::Traufe, Kante::Giebel]
                    } else {
                        vec![Kante::Giebel, Kante::Traufe, Kante::Giebel, Kante::Traufe]
                    }
                }
                _ => rollen(4, Kante::Traufe),
            };
            let mut rechtecke = vec![haupt];
            out.push(Teil { ring: haupt.ring(), kanten, neigung, profil: None });
            for (r, host, seite) in anbauten {
                let h = rechtecke[host];
                let mut e = r;
                // Bis zur Mitte des Wirts verlängern, wenn der Anschluss ganz
                // an dessen Seite liegt.
                let innerhalb = match seite {
                    0 | 2 => r.x0 >= h.x0 - 1e-7 && r.x1 <= h.x1 + 1e-7,
                    _ => r.y0 >= h.y0 - 1e-7 && r.y1 <= h.y1 + 1e-7,
                };
                if innerhalb {
                    match seite {
                        0 => e.y0 -= h.h() * 0.5,
                        1 => e.x1 += h.w() * 0.5,
                        2 => e.y1 += h.h() * 0.5,
                        _ => e.x0 -= h.w() * 0.5,
                    }
                }
                let mut kanten = rollen(4, Kante::Traufe);
                kanten[seite] = Kante::Anschluss;
                if form != Form::Walm {
                    kanten[(seite + 2) % 4] = Kante::Giebel;
                }
                rechtecke.push(r);
                out.push(Teil { ring: e.ring(), kanten, neigung, profil: None });
            }
            Ok(out)
        }
        _ => Err(
            "Sattel- und Walmdächer brauchen einen konvexen oder rechtwinkligen Umriss. Flach- und Pultdach gehen immer."
                .into(),
        ),
    }
}
