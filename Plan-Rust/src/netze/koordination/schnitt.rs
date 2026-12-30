//! Schnitt zweier Prismen mit ebenen, auch geneigten Deckflächen.
//! Erst die Grundfläche auf die wirkliche Überdeckung beschränken.
//! Die zwei Höhenbedingungen sind dort lineare Halbräume.
use super::{direction, dot, normal, Edge, Pt, EPS};

pub(super) struct Prisma {
    ring: Vec<Pt>,
    lo: Pt,
    hi: Pt,
    achse: [Pt; 2],
    unten: [f64; 2],
    oben: [f64; 2],
}

fn schneiden(p: &mut Vec<Pt>, frei: impl Fn(Pt) -> f64) {
    let Some(mut a) = p.last().copied() else { return };
    let mut u = frei(a);
    let mut rest = Vec::with_capacity(p.len() + 1);
    for &b in p.iter() {
        let v = frei(b);
        if (u > 0.) != (v > 0.) {
            rest.push(a + (b - a) * (u / (u - v)));
        }
        if v > 0. {
            rest.push(b);
        }
        (a, u) = (b, v);
    }
    *p = rest;
}

impl Prisma {
    pub fn neu(ring: Vec<Pt>, achse: [Pt; 2], unten: [f64; 2], oben: [f64; 2]) -> Self {
        let mut lo = Pt::new(f64::MAX, f64::MAX);
        let mut hi = Pt::new(f64::MIN, f64::MIN);
        for p in &ring {
            lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        Self { ring, lo, hi, achse, unten, oben }
    }

    pub fn gerade(ring: Vec<Pt>, unten: f64, oben: f64) -> Self {
        Self::neu(ring, [Pt::default(); 2], [unten; 2], [oben; 2])
    }

    pub fn grenzen(&self) -> [f64; 2] {
        [self.unten[0].min(self.unten[1]), self.oben[0].max(self.oben[1])]
    }

    fn hoehe(&self, v: [f64; 2], p: Pt) -> f64 {
        if v[0] == v[1] {
            return v[0];
        }
        let u = self.achse[1] - self.achse[0];
        v[0] + (v[1] - v[0]) * dot(p - self.achse[0], u) / dot(u, u)
    }

    /// Intervall auf der Leitungsachse. Reine Berührung zählt nicht.
    pub fn treffer(&self, e: Edge, r: f64, h: f64, c: f64) -> Option<[f64; 2]> {
        let l = e.a.dist(e.b);
        let senkrecht = l < EPS;
        let rand = r.max(h) + 2. * c;
        let dz = if senkrecht { c } else { h + c };
        let [u, o] = self.grenzen();
        if self.hi.x <= e.a.x.min(e.b.x) - rand
            || self.lo.x >= e.a.x.max(e.b.x) + rand
            || self.hi.y <= e.a.y.min(e.b.y) - rand
            || self.lo.y >= e.a.y.max(e.b.y) + rand
            || o <= e.z0.min(e.z1) - dz + EPS
            || u >= e.z0.max(e.z1) + dz - EPS
        {
            return None;
        }
        let weg = if senkrecht { Pt::new(1., 0.) } else { direction(e.a, e.b) };
        let x = |p| dot(p - e.a, weg);
        let y = |p| dot(p - e.a, normal(weg));
        let (start, ende, halb) = if senkrecht { (-r - c, r + c, h + c) } else { (-c, l + c, r + c) };
        let mut ring = self.ring.clone();
        schneiden(&mut ring, |p| x(p) - start - EPS);
        schneiden(&mut ring, |p| ende - x(p) - EPS);
        schneiden(&mut ring, |p| halb - y(p) - EPS);
        schneiden(&mut ring, |p| halb + y(p) - EPS);
        if ring.len() < 3 {
            return None;
        }
        if senkrecht {
            let unten = ring.iter().map(|&p| self.hoehe(self.unten, p)).fold(f64::MAX, f64::min) - c;
            let oben = ring.iter().map(|&p| self.hoehe(self.oben, p)).fold(f64::MIN, f64::max) + c;
            if e.z0.max(e.z1) <= unten + EPS || e.z0.min(e.z1) >= oben - EPS {
                return None;
            }
            let z = e.z1 - e.z0;
            if z.abs() < EPS {
                return Some([0., 1.]);
            }
            let (a, b) = ((unten - e.z0) / z, (oben - e.z0) / z);
            return Some([a.min(b).max(0.), a.max(b).min(1.)]);
        }
        // Die Reserve vor und hinter der Leitung verlängert das Gefälle nicht.
        let bereiche = [(0., l, None), (-c, 0., Some(e.z0)), (l, l + c, Some(e.z1))];
        for (a, b, z) in bereiche {
            if z.is_some() && c <= EPS {
                break;
            }
            let mut teil = ring.clone();
            if c > EPS {
                schneiden(&mut teil, |p| x(p) - a);
                schneiden(&mut teil, |p| b - x(p));
            }
            let mitte = |p| z.unwrap_or_else(|| e.elevation(x(p) / l));
            schneiden(&mut teil, |p| self.hoehe(self.oben, p) - mitte(p) + dz - EPS);
            schneiden(&mut teil, |p| mitte(p) + dz - self.hoehe(self.unten, p) - EPS);
            if teil.len() >= 3 {
                let t = teil.iter().map(|&p| (x(p) / l).clamp(0., 1.));
                return Some([t.clone().fold(1., f64::min), t.fold(0., f64::max)]);
            }
        }
        None
    }
}
