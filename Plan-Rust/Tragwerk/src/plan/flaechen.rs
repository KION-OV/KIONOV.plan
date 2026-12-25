//! STR-11 · Grundrissgeometrie für freie Bauteile. Nur Lageprüfungen und die
//! Teilung an einer Geraden und der Abzug einer Öffnung.
use super::Pt;
use std::{collections::BTreeSet, f64::consts::TAU};
const EPS: f64 = 1e-7;

fn kreuz(a: Pt, b: Pt, c: Pt) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}
fn weite(a: Pt, b: Pt) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}
pub(super) fn kanten(r: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    r.iter().copied().zip(r.iter().copied().cycle().skip(1))
}
/// Fläche mit Vorzeichen, positiv gegen den Uhrzeigersinn.
pub(super) fn flaeche(r: &[Pt]) -> f64 {
    r.first().map_or(0., |&o| {
        kanten(r).map(|(a, b)| kreuz(o, a, b)).sum::<f64>() / 2.
    })
}
fn abstand(a: Pt, b: Pt, p: Pt) -> f64 {
    let l = weite(a, b);
    if l < EPS {
        return weite(a, p);
    }
    let t = (((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / (l * l)).clamp(0., 1.);
    let q = Pt {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    };
    weite(p, q)
}
fn am_rand(r: &[Pt], p: Pt) -> bool {
    kanten(r).any(|(a, b)| abstand(a, b, p) <= EPS)
}
fn innen(r: &[Pt], p: Pt) -> bool {
    kanten(r)
        .filter(|(a, b)| {
            (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
        })
        .count()
        % 2
        == 1
}
fn kreuzt(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    kreuz(a, b, c) * kreuz(a, b, d) < 0. && kreuz(c, d, a) * kreuz(c, d, b) < 0.
}
fn kanten_kreuzen(a: &[Pt], b: &[Pt]) -> bool {
    kanten(a).any(|(p, q)| kanten(b).any(|(u, v)| kreuzt(p, q, u, v)))
}
/// Ein Punkt sicher im Inneren eines einfachen Rings.
fn innenpunkt(r: &[Pt]) -> Option<Pt> {
    let mut ys: Vec<f64> = r.iter().map(|p| p.y).collect();
    ys.sort_by(f64::total_cmp);
    let (u, v) = ys
        .windows(2)
        .map(|w| (w[0], w[1]))
        .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))?;
    let y = (u + v) / 2.;
    let mut xs: Vec<f64> = kanten(r)
        .filter(|(a, b)| (a.y > y) != (b.y > y))
        .map(|(a, b)| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y))
        .collect();
    xs.sort_by(f64::total_cmp);
    match xs.as_slice() {
        [a, b, ..] if v - u > EPS => Some(Pt { x: (a + b) / 2., y }),
        _ => None,
    }
}
fn rahmen(r: &[Pt]) -> [f64; 4] {
    let u = f64::INFINITY;
    r.iter().fold([u, u, -u, -u], |v, p| {
        [v[0].min(p.x), v[1].min(p.y), v[2].max(p.x), v[3].max(p.y)]
    })
}
/// Zwei Ringe ohne gemeinsame Fläche. Berührende Kanten sind erlaubt. Im
/// Zweifel gilt eine Überdeckung.
pub(super) fn getrennt(a: &[Pt], b: &[Pt]) -> bool {
    let (p, q) = (rahmen(a), rahmen(b));
    if p[2] <= q[0] + EPS || q[2] <= p[0] + EPS || p[3] <= q[1] + EPS || q[3] <= p[1] + EPS {
        return true;
    }
    let drin = |r: &[Pt], p: Pt| !am_rand(r, p) && innen(r, p);
    !kanten_kreuzen(a, b)
        && !a.iter().any(|&p| drin(b, p))
        && !b.iter().any(|&p| drin(a, p))
        && innenpunkt(a).is_some_and(|p| !innen(b, p))
        && innenpunkt(b).is_some_and(|p| !innen(a, p))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Oeffnungslage {
    Innen,
    Ausserhalb,
    /// Berührt oder schneidet den Rand oder eine vorhandene Öffnung.
    Rand,
}
/// Lage einer neuen Öffnung in einer Fläche mit vorhandenen Öffnungen.
pub(super) fn lage(ring: &[Pt], vorhanden: &[Vec<Pt>], loch: &[Pt]) -> Oeffnungslage {
    if getrennt(ring, loch) {
        return Oeffnungslage::Ausserhalb;
    }
    let frei =
        |r: &[Pt], l: &[Pt]| l.iter().all(|&p| !am_rand(r, p)) && r.iter().all(|&p| !am_rand(l, p));
    let drin = loch.iter().all(|&p| innen(ring, p))
        && !ring.iter().any(|&p| innen(loch, p))
        && frei(ring, loch)
        && !kanten_kreuzen(ring, loch)
        && vorhanden.iter().all(|v| getrennt(v, loch) && frei(v, loch));
    if drin {
        Oeffnungslage::Innen
    } else {
        Oeffnungslage::Rand
    }
}
/// Zusammenhängende Fläche mit ihren Öffnungen.
pub(super) type Stueck = (Vec<Pt>, Vec<Vec<Pt>>);

fn umlauf(r: &[Pt], positiv: bool) -> Vec<Pt> {
    if (flaeche(r) > 0.) == positiv {
        r.to_vec()
    } else {
        r.iter().rev().copied().collect()
    }
}
/// Eckpunkte mit gemeinsamer Nummer, damit deckungsgleiche Kanten eindeutig sind.
#[derive(Default)]
struct Orte(Vec<Pt>);
impl Orte {
    fn nummer(&mut self, p: Pt) -> usize {
        if let Some(i) = self.0.iter().position(|&q| weite(p, q) <= 2. * EPS) {
            return i;
        }
        self.0.push(p);
        self.0.len() - 1
    }
    /// Kanten von u an allen Berührungen und Schnitten mit v teilen.
    fn teilen(&mut self, u: &[Vec<Pt>], v: &[Vec<Pt>]) -> Vec<(usize, usize)> {
        let mut aus = vec![];
        for (a, b) in u.iter().flat_map(|r| kanten(r)) {
            let l = weite(a, b);
            let mut t = vec![(0., a), (l, b)];
            for (c, d) in v.iter().flat_map(|r| kanten(r)) {
                if abstand(a, b, c) <= EPS {
                    t.push((weite(a, c), c));
                }
                if kreuzt(a, b, c, d) {
                    let (x, y) = (kreuz(c, d, a), kreuz(c, d, b));
                    let f = x / (x - y);
                    let p = Pt {
                        x: a.x + (b.x - a.x) * f,
                        y: a.y + (b.y - a.y) * f,
                    };
                    t.push((l * f, p));
                }
            }
            t.sort_by(|p, q| p.0.total_cmp(&q.0));
            let k: Vec<usize> = t.iter().map(|q| self.nummer(q.1)).collect();
            aus.extend(k.windows(2).map(|w| (w[0], w[1])).filter(|(i, j)| i != j));
        }
        aus
    }
    fn mitte(&self, (i, j): (usize, usize)) -> Pt {
        let (a, b) = (self.0[i], self.0[j]);
        Pt {
            x: (a.x + b.x) / 2.,
            y: (a.y + b.y) / 2.,
        }
    }
    fn richtung(&self, i: usize, j: usize) -> f64 {
        (self.0[j].y - self.0[i].y).atan2(self.0[j].x - self.0[i].x)
    }
}
/// Fläche abzüglich einer weiteren Öffnung. Deckungsgleiche Kanten sind
/// erlaubt. Zerfällt die Fläche, kommen mehrere Stücke zurück. Berührt sich
/// ein Ergebnis selbst in einem Punkt, ist es kein gültiger Plattenrand.
pub(super) fn abziehen(
    ring: &[Pt],
    loecher: &[Vec<Pt>],
    schnitt: &[Pt],
) -> Result<Vec<Stueck>, String> {
    // Die Fläche liegt immer links der Kante.
    let mut a = vec![umlauf(ring, true)];
    a.extend(loecher.iter().map(|l| umlauf(l, false)));
    let b = vec![umlauf(schnitt, true)];
    let mut orte = Orte::default();
    for &p in a.iter().flatten() {
        orte.nummer(p);
    }
    let fest = orte.0.len();
    let ka = orte.teilen(&a, &b);
    let kb = orte.teilen(&b, &a);
    let (ma, mb): (BTreeSet<_>, BTreeSet<_>) =
        (ka.iter().copied().collect(), kb.iter().copied().collect());
    let mut zug: Vec<(usize, usize)> = ka
        .iter()
        .copied()
        .filter(|&(i, j)| {
            mb.contains(&(j, i)) || !mb.contains(&(i, j)) && !innen(schnitt, orte.mitte((i, j)))
        })
        .collect();
    zug.extend(
        kb.iter()
            .filter(|&&(i, j)| {
                let m = orte.mitte((i, j));
                !ma.contains(&(i, j))
                    && !ma.contains(&(j, i))
                    && innen(ring, m)
                    && !loecher.iter().any(|l| innen(l, m))
            })
            .map(|&(i, j)| (j, i)),
    );
    let mut frei = vec![true; zug.len()];
    let (mut aussen, mut innere): (Vec<Stueck>, Vec<Vec<Pt>>) = (vec![], vec![]);
    for start in 0..zug.len() {
        if !frei[start] {
            continue;
        }
        let mut r: Vec<usize> = vec![];
        let mut k = start;
        loop {
            frei[k] = false;
            let (i, j) = zug[k];
            r.push(i);
            // An Mehrfachpunkten folgt die nächste Kante im Uhrzeigersinn. So
            // bleiben nur punktweise verbundene Stücke getrennt.
            let zurueck = orte.richtung(j, i);
            let drehung = |q: usize| {
                let d = (zurueck - orte.richtung(j, zug[q].1)).rem_euclid(TAU);
                if d > 1e-9 {
                    d
                } else {
                    TAU
                }
            };
            k = (0..zug.len())
                .filter(|&q| zug[q].0 == j && (frei[q] || q == start))
                .min_by(|&p, &q| drehung(p).total_cmp(&drehung(q)))
                .ok_or("Rand nicht eindeutig")?;
            if k == start {
                break;
            }
        }
        // Eigene Teilpunkte auf geraden Kanten wieder entfernen.
        while let Some(n) = (0..r.len()).filter(|_| r.len() > 3).find(|&n| {
            let (u, v) = (r[(n + r.len() - 1) % r.len()], r[(n + 1) % r.len()]);
            r[n] >= fest && abstand(orte.0[u], orte.0[v], orte.0[r[n]]) <= EPS
        }) {
            r.remove(n);
        }
        let r: Vec<Pt> = r.into_iter().map(|i| orte.0[i]).collect();
        let f = flaeche(&r);
        if f.abs() <= 1e-6 {
            continue;
        }
        let hoch: Vec<_> = r.iter().map(|p| [p.x, p.y, 0.]).collect();
        crate::polygon::pruefe_ring_xy(&hoch)?;
        if f > 0. {
            aussen.push((r, vec![]));
        } else {
            innere.push(r);
        }
    }
    for l in innere {
        let mut ziel = aussen.iter_mut().filter(|(a, _)| {
            kanten(&l).any(|(p, q)| {
                innen(
                    a,
                    Pt {
                        x: (p.x + q.x) / 2.,
                        y: (p.y + q.y) / 2.,
                    },
                )
            })
        });
        match (ziel.next(), ziel.next()) {
            (Some((_, v)), None) => v.push(umlauf(&l, true)),
            _ => return Err("Öffnung nicht eindeutig zugeordnet".into()),
        }
    }
    // Umlaufsinn des Plattenrands beibehalten.
    let sinn = flaeche(ring) > 0.;
    for (r, _) in &mut aussen {
        *r = umlauf(r, sinn);
    }
    Ok(aussen)
}
/// Gerade n·p = c im Grundriss, n ist ein Einheitsvektor.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gerade {
    pub n: Pt,
    pub c: f64,
}
impl Gerade {
    pub fn abstand(&self, p: Pt) -> f64 {
        self.n.x * p.x + self.n.y * p.y - self.c
    }
    fn laengs(&self, p: Pt) -> f64 {
        self.n.x * p.y - self.n.y * p.x
    }
    /// Teilt einen einfachen Ring. Auch nicht konvexe Ringe liefern je
    /// zusammenhängendes Stück genau einen Ring. Beide Seiten verwenden
    /// dieselben Punkte auf der Geraden. Zuerst die negative Seite.
    pub fn teilen(&self, ring: &[Pt]) -> Result<Vec<Vec<Pt>>, String> {
        let mut v: Vec<(Pt, f64)> = Vec::with_capacity(ring.len() + 4);
        let d = |p: Pt| {
            let d = self.abstand(p);
            if d.abs() < EPS {
                0.
            } else {
                d
            }
        };
        for (a, b) in kanten(ring) {
            let (da, db) = (d(a), d(b));
            v.push((a, da));
            if da * db < 0. {
                let t = da / (da - db);
                let q = Pt {
                    x: a.x + (b.x - a.x) * t,
                    y: a.y + (b.y - a.y) * t,
                };
                v.push((q, 0.));
            }
        }
        let mut aus = vec![];
        for s in [-1., 1.] {
            if !v.iter().any(|q| q.1 * s > 0.) {
                continue;
            }
            if v.iter().all(|q| q.1 * s >= 0.) {
                aus.push(ring.to_vec());
                continue;
            }
            aus.extend(self.seite(&v, s)?);
        }
        Ok(aus)
    }
    fn seite(&self, v: &[(Pt, f64)], s: f64) -> Result<Vec<Vec<Pt>>, String> {
        let n = v.len();
        let zug: Vec<Vec<(Pt, f64)>> = (0..n)
            .filter(|&i| v[i].1 == 0. && v[(i + 1) % n].1 * s > 0.)
            .map(|i| {
                let mut z = vec![v[i]];
                for k in 1..=n {
                    let q = v[(i + k) % n];
                    z.push(q);
                    if q.1 == 0. {
                        break;
                    }
                }
                z
            })
            .collect();
        // Knapp neben der Geraden wechseln die Zugenden zwischen innen und
        // außen. Bei gleichem Ort entscheidet die Richtung in die Fläche.
        let mut enden: Vec<(i64, f64, usize, bool)> = vec![];
        for (i, z) in zug.iter().enumerate() {
            let m = z.len();
            for (ende, a, b) in [(false, z[0], z[1]), (true, z[m - 1], z[m - 2])] {
                let x = self.laengs(a.0);
                let steigung = (self.laengs(b.0) - x) / b.1.abs();
                enden.push(((x / EPS).round() as i64, steigung, i, ende));
            }
        }
        enden.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut weiter: Vec<Option<usize>> = vec![None; zug.len()];
        for p in enden.chunks(2) {
            let (von, nach) = match p {
                [a, b] if a.3 && !b.3 => (a.2, b.2),
                [a, b] if !a.3 && b.3 => (b.2, a.2),
                _ => return Err("Kontur an der Firstlinie nicht eindeutig teilbar".into()),
            };
            weiter[von] = Some(nach);
        }
        let mut frei = vec![true; zug.len()];
        let mut aus = vec![];
        for i in 0..zug.len() {
            let mut r: Vec<Pt> = vec![];
            let mut j = i;
            while std::mem::take(&mut frei[j]) {
                for q in &zug[j] {
                    if r.last().is_none_or(|p| weite(*p, q.0) > EPS) {
                        r.push(q.0);
                    }
                }
                j = weiter[j].ok_or("Kontur an der Firstlinie offen")?;
            }
            if r.len() > 1 && weite(r[0], r[r.len() - 1]) <= EPS {
                r.pop();
            }
            if r.len() > 2 && flaeche(&r).abs() > 1e-6 {
                aus.push(r);
            }
        }
        Ok(aus)
    }
}
/// Paralleler Versatz nach innen, auch an Innenecken.
pub(super) fn einwaerts(r: &[Pt], d: f64) -> Result<Vec<Pt>, String> {
    let sinn = flaeche(r).signum();
    let normale = |a: Pt, b: Pt| {
        let l = weite(a, b);
        Pt {
            x: (a.y - b.y) * sinn / l,
            y: (b.x - a.x) * sinn / l,
        }
    };
    let n = r.len();
    let aus: Vec<Pt> = (0..n)
        .map(|i| {
            let u = normale(r[(n + i - 1) % n], r[i]);
            let v = normale(r[i], r[(i + 1) % n]);
            let f = 1. + u.x * v.x + u.y * v.y;
            Pt {
                x: r[i].x + (u.x + v.x) * d / f,
                y: r[i].y + (u.y + v.y) * d / f,
            }
        })
        .collect();
    let gleich = kanten(r)
        .zip(kanten(&aus))
        .all(|((a, b), (u, v))| (b.x - a.x) * (v.x - u.x) + (b.y - a.y) * (v.y - u.y) > EPS);
    if gleich && aus.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
        Ok(aus)
    } else {
        Err("Kontur für diese Wanddicke zu eng".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ring(v: &[[f64; 2]]) -> Vec<Pt> {
        v.iter().map(|&[x, y]| Pt { x, y }).collect()
    }
    #[test]
    fn nicht_konvexe_kontur_zerfaellt_in_einzelne_stuecke() {
        // U-Form, die Gerade y = 2 schneidet beide Schenkel.
        let u = ring(&[
            [0., 0.],
            [6., 0.],
            [6., 4.],
            [4., 4.],
            [4., 1.],
            [2., 1.],
            [2., 4.],
            [0., 4.],
        ]);
        let g = Gerade {
            n: Pt { x: 0., y: 1. },
            c: 2.,
        };
        let v = g.teilen(&u).unwrap();
        assert_eq!(v.len(), 3);
        let f: Vec<f64> = v.iter().map(|r| flaeche(r)).collect();
        assert!((f[0] - 10.).abs() < 1e-9);
        assert!((f[1] - 4.).abs() < 1e-9 && (f[2] - 4.).abs() < 1e-9);
        // Umgekehrter Umlauf liefert dieselben Flächen.
        let w: Vec<Pt> = u.iter().rev().copied().collect();
        let h: f64 = g.teilen(&w).unwrap().iter().map(|r| flaeche(r)).sum();
        assert!((h + 18.).abs() < 1e-9);
        // Eine Gerade außerhalb lässt die Kontur unverändert.
        let g = Gerade { c: -1., ..g };
        assert_eq!(g.teilen(&u).unwrap(), vec![u]);
    }
    #[test]
    fn einspringende_ecke_genau_auf_der_geraden() {
        // Kerbe von oben bis auf die Gerade y = 1.
        let r = ring(&[[0., 0.], [4., 0.], [4., 3.], [2., 1.], [0., 3.]]);
        let g = Gerade {
            n: Pt { x: 0., y: 1. },
            c: 1.,
        };
        let v = g.teilen(&r).unwrap();
        assert_eq!(v.len(), 3);
        let summe: f64 = v.iter().map(|r| flaeche(r)).sum();
        assert!((summe - flaeche(&r)).abs() < 1e-9);
    }
    fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
        ring(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
    }
    #[test]
    fn abzug_am_plattenrand() {
        let r = rechteck(0., 0., 6., 5.);
        // Fläche und Eckenzahl je Stück, dazu die Öffnungen.
        let probe = |loecher: &[Vec<Pt>], schnitt: Vec<Pt>| -> Vec<(i64, usize, Vec<i64>)> {
            let mm = |r: &[Pt]| (flaeche(r) * 1e6).round() as i64;
            abziehen(&r, loecher, &schnitt)
                .unwrap()
                .iter()
                .map(|(a, l)| (mm(a), a.len(), l.iter().map(|l| mm(l).abs()).collect()))
                .collect()
        };
        let m = 1_000_000;
        // Bündiger Streifen, Kerbe und Überstand über den Rand.
        assert_eq!(probe(&[], rechteck(4., 0., 6., 5.)), [(20 * m, 4, vec![])]);
        assert_eq!(probe(&[], rechteck(2., 3., 4., 5.)), [(26 * m, 8, vec![])]);
        assert_eq!(probe(&[], rechteck(5., 1., 7., 2.)), [(29 * m, 8, vec![])]);
        // Quer durchgehend zerfällt die Platte, deckungsgleich bleibt nichts.
        assert_eq!(probe(&[], rechteck(2., 0., 4., 5.)).len(), 2);
        assert!(probe(&[], r.clone()).is_empty());
        // Benachbarte Öffnungen verschmelzen, entfernte bleiben unverändert.
        let loch = [rechteck(1., 1., 2., 2.)];
        assert_eq!(
            probe(&loch, rechteck(2., 1., 3., 2.)),
            [(30 * m, 4, vec![2 * m])]
        );
        assert_eq!(
            probe(&loch, rechteck(4., 0., 6., 5.)),
            [(20 * m, 4, vec![m])]
        );
        // Umgekehrter Umlauf bleibt erhalten.
        let links: Vec<Pt> = r.iter().rev().copied().collect();
        let v = abziehen(&links, &[], &rechteck(4., 0., 6., 5.)).unwrap();
        assert!((flaeche(&v[0].0) + 20.).abs() < 1e-9);
        // Eine Öffnung, die den Rand nur in einer Ecke berührt, wird abgelehnt.
        let raute = ring(&[[3., 0.], [4., 1.], [3., 2.], [2., 1.]]);
        assert!(abziehen(&r, &[], &raute).is_err());
    }
    #[test]
    fn lage_von_oeffnungen_und_nachbarn() {
        let r = ring(&[[0., 0.], [6., 0.], [6., 5.], [0., 5.]]);
        let k = |x: f64, y: f64| ring(&[[x, y], [x + 1., y], [x + 1., y + 1.], [x, y + 1.]]);
        assert_eq!(lage(&r, &[], &k(2., 2.)), Oeffnungslage::Innen);
        assert_eq!(lage(&r, &[], &k(5., 2.)), Oeffnungslage::Rand);
        assert_eq!(lage(&r, &[], &k(5.5, 2.)), Oeffnungslage::Rand);
        assert_eq!(lage(&r, &[], &k(6., 2.)), Oeffnungslage::Ausserhalb);
        assert_eq!(lage(&r, &[k(1., 1.)], &k(2., 1.)), Oeffnungslage::Rand);
        assert!(getrennt(&r, &k(6., 0.)));
        assert!(!getrennt(&r, &r));
        let i = einwaerts(&r, 0.5).unwrap();
        assert!((flaeche(&i) - 20.).abs() < 1e-9);
        assert!(einwaerts(&r, 3.).is_err());
    }
}
