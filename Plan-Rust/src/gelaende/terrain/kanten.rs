//! LAND-02 · Kürzeste kreuzungsfreie Verbindungen zuerst, auch für große
//! Vermessungen. Das Ergebnis ist Kante für Kante dasselbe wie beim Vergleich
//! aller Punktpaare. Ein Gitter und die Nachbarn eines Punktes sparen nur die
//! Prüfungen, deren Ergebnis schon feststeht.
use super::{intersects, on, side};
use crate::kern::Pt;
use std::collections::HashSet;

/// Zugabe für die Suche im Gitter, größer als jede Toleranz der Prüfungen.
const RAND: f64 = 2e-5;

struct Gitter {
    lo: Pt,
    zelle: f64,
    nx: usize,
    ny: usize,
}
impl Gitter {
    fn neu(p: &[Pt]) -> Self {
        let (mut lo, mut hi) = (p[0], p[0]);
        for q in p {
            lo = Pt::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Pt::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        let weit = (hi.x - lo.x).max(hi.y - lo.y).max(1e-3);
        let zelle = weit / (p.len() as f64).sqrt().ceil();
        let anzahl = |w: f64| (w / zelle) as usize + 1;
        Self {
            lo,
            zelle,
            nx: anzahl(hi.x - lo.x),
            ny: anzahl(hi.y - lo.y),
        }
    }
    fn spalte(&self, x: f64) -> usize {
        (((x - self.lo.x) / self.zelle).max(0.) as usize).min(self.nx - 1)
    }
    fn zeile(&self, y: f64) -> usize {
        (((y - self.lo.y) / self.zelle).max(0.) as usize).min(self.ny - 1)
    }
    /// Zellen eines Rechtecks. Bricht ab, sobald `f` zutrifft.
    fn fenster(&self, lo: Pt, hi: Pt, mut f: impl FnMut(usize) -> bool) -> bool {
        for j in self.zeile(lo.y)..=self.zeile(hi.y) {
            for i in self.spalte(lo.x)..=self.spalte(hi.x) {
                if f(j * self.nx + i) {
                    return true;
                }
            }
        }
        false
    }
    /// Zellen entlang einer Strecke. Bricht ab, sobald `f` zutrifft.
    fn strecke(&self, a: Pt, b: Pt, mut f: impl FnMut(usize) -> bool) -> bool {
        let (a, b) = if a.x <= b.x { (a, b) } else { (b, a) };
        let (unten, oben) = (a.y.min(b.y), a.y.max(b.y));
        for i in self.spalte(a.x - RAND)..=self.spalte(b.x + RAND) {
            let links = self.lo.x + i as f64 * self.zelle - RAND;
            let rechts = links + self.zelle + 2. * RAND;
            let (y0, y1) = if b.x - a.x < 4. * RAND {
                (unten, oben)
            } else {
                let y = |x: f64| a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)).clamp(0., 1.);
                let (u, v) = (y(links), y(rechts));
                (u.min(v), u.max(v))
            };
            for j in self.zeile(y0 - RAND)..=self.zeile(y1 + RAND) {
                if f(j * self.nx + i) {
                    return true;
                }
            }
        }
        false
    }
}

pub(super) struct Kanten<'a> {
    p: &'a [Pt],
    gitter: Gitter,
    punkte: Vec<Vec<usize>>,
    strecken: Vec<Vec<(usize, usize)>>,
    /// Nachbarn je Punkt, nach Richtung geordnet.
    nachbarn: Vec<Vec<(f64, usize)>>,
    da: HashSet<(usize, usize)>,
}
impl<'a> Kanten<'a> {
    pub fn neu(p: &'a [Pt]) -> Self {
        let gitter = Gitter::neu(p);
        let zellen = gitter.nx * gitter.ny;
        let mut punkte = vec![vec![]; zellen];
        for (i, q) in p.iter().enumerate() {
            punkte[gitter.zeile(q.y) * gitter.nx + gitter.spalte(q.x)].push(i);
        }
        Self {
            p,
            gitter,
            punkte,
            strecken: vec![vec![]; zellen],
            nachbarn: vec![vec![]; p.len()],
            da: HashSet::new(),
        }
    }
    /// Erster Punkt vor `i` an derselben Stelle.
    pub fn doppelt(&self, i: usize) -> Option<usize> {
        let (p, r) = (self.p[i], Pt::new(RAND, RAND));
        let mut out: Option<usize> = None;
        self.gitter.fenster(p - r, p + r, |z| {
            for &k in &self.punkte[z] {
                if k < i && self.p[k].dist(p) < 1e-5 {
                    out = Some(out.map_or(k, |o| o.min(k)));
                }
            }
            false
        });
        out
    }
    /// Punkte auf der Strecke in Laufrichtung, einschließlich der Enden.
    pub fn auf(&self, a: usize, b: usize) -> Vec<usize> {
        let (p, q) = (self.p[a], self.p[b]);
        let mut out = Vec::new();
        self.gitter.strecke(p, q, |z| {
            out.extend(
                self.punkte[z]
                    .iter()
                    .copied()
                    .filter(|&k| on(self.p[k], p, q)),
            );
            false
        });
        out.sort_unstable();
        out.dedup();
        out.sort_by(|&u, &v| p.dist(self.p[u]).total_cmp(&p.dist(self.p[v])));
        out
    }
    pub fn kreuzt(&self, a: usize, b: usize) -> bool {
        let (p, q) = (self.p[a], self.p[b]);
        self.gitter.strecke(p, q, |z| {
            self.strecken[z].iter().any(|&(c, d)| {
                a != c && a != d && b != c && b != d && intersects(p, q, self.p[c], self.p[d])
            })
        })
    }
    fn hat(&self, a: usize, b: usize) -> bool {
        self.da.contains(&(a.min(b), a.max(b)))
    }
    fn richtung(&self, von: usize, nach: usize) -> f64 {
        let v = self.p[nach] - self.p[von];
        v.y.atan2(v.x)
    }
    pub fn dazu(&mut self, a: usize, b: usize) {
        let e = (a.min(b), a.max(b));
        if !self.da.insert(e) {
            return;
        }
        for (u, v) in [e, (e.1, e.0)] {
            let w = self.richtung(u, v);
            let k = self.nachbarn[u].partition_point(|n| n.0 < w);
            self.nachbarn[u].insert(k, (w, v));
        }
        let strecken = &mut self.strecken;
        self.gitter.strecke(self.p[e.0], self.p[e.1], |z| {
            strecken[z].push(e);
            false
        });
    }
    /// Die Nachbarn eines Endes versperren die Verbindung bereits.
    fn versperrt(&self, a: usize, b: usize) -> bool {
        let (p, q) = (self.p[a], self.p[b]);
        [(a, b), (b, a)].into_iter().any(|(u, v)| {
            let list = &self.nachbarn[u];
            if list.is_empty() {
                return false;
            }
            let w = self.richtung(u, v);
            let k = list.partition_point(|n| n.0 < w);
            let c = list[(k + list.len() - 1) % list.len()].1;
            let d = list[k % list.len()].1;
            on(self.p[c], p, q)
                || on(self.p[d], p, q)
                || self.hat(c, d) && intersects(p, q, self.p[c.min(d)], self.p[c.max(d)])
        })
    }
    /// Rundum leere Dreiecke. Von diesem Punkt geht keine Kante mehr aus.
    fn fertig(&self, u: usize) -> bool {
        let list = &self.nachbarn[u];
        list.len() > 2
            && (0..list.len()).all(|i| {
                let (c, d) = (list[i].1, list[(i + 1) % list.len()].1);
                let t = [self.p[u], self.p[c], self.p[d]];
                if !self.hat(c, d) || side(t[0], t[1], t[2]) <= 0. {
                    return false;
                }
                let lo = Pt::new(
                    t[0].x.min(t[1].x).min(t[2].x),
                    t[0].y.min(t[1].y).min(t[2].y),
                );
                let hi = Pt::new(
                    t[0].x.max(t[1].x).max(t[2].x),
                    t[0].y.max(t[1].y).max(t[2].y),
                );
                !self.gitter.fenster(lo, hi, |z| {
                    self.punkte[z].iter().any(|&q| {
                        q != u
                            && q != c
                            && q != d
                            && (0..3).all(|k| side(t[k], t[(k + 1) % 3], self.p[q]) >= -1e-7)
                    })
                })
            })
    }
    /// Ergänzt alle Verbindungen, die kürzeste zuerst.
    pub fn fuellen(&mut self) {
        let n = self.p.len();
        let weit = self.gitter.zelle * ((self.gitter.nx + self.gitter.ny) as f64 + 1.);
        let mut offen = vec![true; n];
        let (mut von, mut bis) = (-1., 1.5 * self.gitter.zelle);
        loop {
            let mut paare: Vec<(f64, usize, usize)> = Vec::new();
            for a in (0..n).filter(|&a| offen[a]) {
                let (p, r) = (self.p[a], Pt::new(bis + RAND, bis + RAND));
                self.gitter.fenster(p - r, p + r, |z| {
                    for &b in &self.punkte[z] {
                        if b > a && offen[b] {
                            let d = p.dist(self.p[b]);
                            if d > von && d <= bis && !self.versperrt(a, b) && !self.hat(a, b) {
                                paare.push((d, a, b));
                            }
                        }
                    }
                    false
                });
            }
            paare.sort_unstable_by(|x, y| {
                x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2))
            });
            for (_, a, b) in paare {
                if self.versperrt(a, b)
                    || self.kreuzt(a, b)
                    || self.auf(a, b).iter().any(|&c| c != a && c != b)
                {
                    continue;
                }
                self.dazu(a, b);
            }
            if bis >= weit {
                return;
            }
            for a in 0..n {
                offen[a] = offen[a] && !self.fertig(a);
            }
            von = bis;
            bis *= 2.;
        }
    }
    /// Nachbarn je Punkt in aufsteigender Richtung.
    pub fn umlauf(self) -> Vec<Vec<usize>> {
        self.nachbarn
            .into_iter()
            .map(|l| l.into_iter().map(|(_, k)| k).collect())
            .collect()
    }
}
