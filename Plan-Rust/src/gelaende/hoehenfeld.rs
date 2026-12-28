//! LAND-13 · Bestandshöhen für viele Punkte auf einmal. Ein Raster über dem
//! Dreiecksnetz erspart die Suche durch alle Dreiecke. Hier wird nichts
//! geändert.
use super::*;

const TEILE: usize = 48;

pub(crate) struct Hoehenfeld<'a> {
    land: &'a Terrain,
    min: Pt,
    max: Pt,
    /// Dreiecke, deren Umgebungsrechteck die Zelle berührt.
    zellen: Vec<Vec<[usize; 3]>>,
}

impl Site {
    /// Leer ohne Bestandsgelände oder ohne gültiges Netz.
    pub(crate) fn hoehenfeld(&self) -> Option<Hoehenfeld<'_>> {
        let land = self.land.as_ref()?;
        let netz = land.triangulate().ok()?;
        let (mut min, mut max) = (Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
        for n in &land.points {
            min = Pt::new(min.x.min(n.p.x), min.y.min(n.p.y));
            max = Pt::new(max.x.max(n.p.x), max.y.max(n.p.y));
        }
        if land.limits.len() < 3 || !(max.x > min.x && max.y > min.y) {
            return None;
        }
        let mut f = Hoehenfeld { land, min, max, zellen: vec![Vec::new(); TEILE * TEILE] };
        for t in netz {
            let p = t.map(|i| land.points[i].p);
            let lo = p.iter().fold(p[0], |a, b| Pt::new(a.x.min(b.x), a.y.min(b.y)));
            let hi = p.iter().fold(p[0], |a, b| Pt::new(a.x.max(b.x), a.y.max(b.y)));
            let ([x0, y0], [x1, y1]) = (f.zelle(lo), f.zelle(hi));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    f.zellen[y * TEILE + x].push(t);
                }
            }
        }
        Some(f)
    }
}
impl Hoehenfeld<'_> {
    fn zelle(&self, p: Pt) -> [usize; 2] {
        let k = |v: f64, lo: f64, hi: f64| (((v - lo) / (hi - lo) * TEILE as f64).max(0.) as usize).min(TEILE - 1);
        [k(p.x, self.min.x, self.max.x), k(p.y, self.min.y, self.max.y)]
    }
    /// Absolute Höhe auf dem aufgenommenen Gelände.
    pub(crate) fn gelaende(&self, p: Pt) -> Option<f64> {
        const RAND: f64 = 1e-6;
        if p.x < self.min.x - RAND || p.x > self.max.x + RAND || p.y < self.min.y - RAND || p.y > self.max.y + RAND {
            return None;
        }
        let [x, y] = self.zelle(p);
        self.land.height(&self.zellen[y * TEILE + x], p)
    }
    /// Absolute Höhe am nächsten Punkt des Geländerands.
    pub(crate) fn rand(&self, p: Pt) -> f64 {
        let l = &self.land.limits;
        let mut best = (f64::INFINITY, 0.);
        for (i, &a) in l.iter().enumerate() {
            let (a, b) = (&self.land.points[a], &self.land.points[l[(i + 1) % l.len()]]);
            let d = b.p - a.p;
            let q = p - a.p;
            let t = ((q.x * d.x + q.y * d.y) / (d.x * d.x + d.y * d.y).max(1e-12)).clamp(0., 1.);
            let weit = p.dist(a.p + d * t);
            if weit < best.0 {
                best = (weit, a.z + (b.z - a.z) * t);
            }
        }
        best.1
    }
}
