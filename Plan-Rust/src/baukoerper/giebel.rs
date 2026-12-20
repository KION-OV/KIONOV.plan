//! Exakter Dachabschluss auf dem Umriss der obersten Platte.
//! Außen liegt er an deren Stirnseite, innen auf deren Oberseite.
//! Die Oberkante folgt beiden Dachflächen, auch bei außermittigem First.
use super::geometrie::{divide, intervals, Ridge};
use super::*;
type R<T> = Result<T, String>;
const EPS: f64 = 1e-8;
const WHITE: [u8; 3] = [250, 249, 242];
const INNER: [u8; 3] = [247, 248, 244];
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn pairs(p: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
fn inside(p: &[Pt], a: Pt, b: Pt) -> bool {
    let l = a.dist(b);
    let spans = platte::strecken(p, a, b);
    matches!(spans.as_slice(),[(u,v)] if *u<EPS && *v>=l-EPS)
}
fn offset(r: &[Pt], d: f64) -> R<Vec<Pt>> {
    let normal = |a: Pt, b: Pt| Pt::new(a.y - b.y, b.x - a.x) * (1. / a.dist(b));
    let n = r.len();
    let mut result = Vec::with_capacity(n);
    for (i, &p) in r.iter().enumerate() {
        let a = normal(r[(i + n - 1) % n], p);
        let b = normal(p, r[(i + 1) % n]);
        let f = 1. + dot(a, b);
        if f < 0.015 {
            return Err("Eine spitze Ecke lässt keine saubere Gehrung zu.".into());
        }
        result.push(p + (a + b) * (d / f))
    }
    if pairs(r)
        .zip(pairs(&result))
        .any(|((a, b), (c, d))| dot(b - a, d - c) < EPS)
        || platte::pruefe(&result).is_err()
    {
        return Err(
            "Für den Dachabschluss ist die Wand zu dick. Die Kontur überschneidet sich.".into(),
        );
    }
    Ok(result)
}
#[derive(Clone, Debug)]
pub(crate) struct Closure {
    pub outer: Vec<Pt>,
    pub inner: Vec<Pt>,
    plate: Vec<Pt>,
    pub low: f64,
    pub high: f64,
    pub volume: f64,
    pub facade: f64,
    pub cap: f64,
    pub faces: Vec<Face>,
    pub thickness: f64,
}
impl Closure {
    fn end(&mut self, a: Pt, b: Pt, bottom: f64, ceiling: f64, r: Ridge, outside: bool) {
        let top = |p| ceiling + r.height(p);
        let mut path = vec![(a, top(a))];
        if let Some(t) = r.split(a, b) {
            if t > 1e-9 && t < 1. - 1e-9 {
                let q = a + (b - a) * t;
                path.push((q, top(q)))
            }
        }
        path.push((b, top(b)));
        let col = if outside { WHITE } else { INNER };
        self.face([(a, bottom), (b, bottom), (b, top(b))], col);
        for x in path.windows(2) {
            self.face([(a, bottom), x[1], x[0]], col);
            if outside {
                self.facade += x[0].0.dist(x[1].0) * ((x[0].1 + x[1].1) * 0.5 - bottom)
            }
        }
    }
    fn face(&mut self, points: [(Pt, f64); 3], color: [u8; 3]) {
        self.faces.push(Face { points, color })
    }
    fn back(&mut self, [a, b, c, d]: [Pt; 4], z: f64) {
        for q in [[a, c, b], [a, d, c]] {
            self.face(q.map(|p| (p, z)), INNER)
        }
    }
    fn cover(&mut self, ring: [Pt; 4], ceiling: f64, r: Ridge) {
        let [a, b, c, d] = ring;
        for t in [[a, b, c], [a, c, d]] {
            for poly in divide(&t, |p| {
                let v = r.distance(p);
                if v.abs() < 1e-9 {
                    0.
                } else {
                    v
                }
            }) {
                if poly.len() < 3 {
                    continue;
                }
                for j in 1..poly.len() - 1 {
                    let q = [poly[0], poly[j], poly[j + 1]];
                    let area = 0.5 * cross(q[1] - q[0], q[2] - q[0]);
                    if area.abs() < 1e-12 {
                        continue;
                    }
                    let h = q.map(|p| ceiling + r.height(p));
                    self.volume += area * ((h[0] + h[1] + h[2]) / 3. - self.low);
                    self.cap += area;
                    self.face(std::array::from_fn(|i| (q[i], h[i])), INNER)
                }
            }
        }
    }
    /// Zwei jeweils gegenläufige Halbkanten je Körperkante.
    pub fn closed(&self) -> bool {
        use std::collections::BTreeMap;
        let key = |(p, z): (Pt, f64)| [p.x, p.y, z].map(|v| (v * 1e7).round() as i64);
        let mut map = BTreeMap::new();
        for f in &self.faces {
            let [a, b, c] = f.points.map(key);
            if a == b || b == c || c == a {
                return false;
            }
            for (p, q) in [(a, b), (b, c), (c, a)] {
                let x = map.entry((p.min(q), p.max(q))).or_insert((0usize, 0usize));
                if p < q {
                    x.0 += 1
                } else {
                    x.1 += 1
                }
            }
        }
        !map.is_empty() && map.values().all(|v| *v == (1, 1))
    }
    pub fn spans(&self, roof: &Body, book: &Book, a: Pt, b: Pt, out: &mut Vec<Span>) {
        let len = a.dist(b);
        if len < EPS {
            return;
        }
        let dir = (b - a) * (1. / len);
        let r = Ridge::new(roof);
        let ceiling = roof.z(book) - roof.depth * roof.area_factor();
        let mid = platte::strecken(&self.plate, a, b);
        let outer = intervals(platte::strecken(&self.outer, a, b), mid.clone());
        let inner = intervals(mid, platte::strecken(&self.inner, a, b));
        for (pieces, base) in [(outer, self.low), (inner, self.high)] {
            for (x, y) in pieces {
                let p = |v| a + dir * v;
                let mut record = |u: f64, v: f64| {
                    if v - u < EPS {
                        return;
                    }
                    let z0 = ceiling + r.height(p(u));
                    let z1 = ceiling + r.height(p(v));
                    out.push(Span {
                        x0: u,
                        x1: v,
                        z0,
                        z1,
                        depth: z0 - base,
                        base: Some(base),
                        kind: Kind::Roof,
                        wall: true,
                    });
                };
                if let Some(t) = r.split(p(x), p(y)) {
                    let m = x + t * (y - x);
                    record(x, m);
                    record(m, y)
                } else {
                    record(x, y)
                }
            }
        }
    }
}
impl Body {
    pub(crate) fn gable(&self, book: &Book) -> R<Option<Closure>> {
        let Some(t) = self.gable else { return Ok(None) };
        if self.kind != Kind::Roof || !(0.08..=1.5).contains(&t) {
            return Err("Einen Dachabschluss zwischen 80 und 1.500 mm am Satteldach wählen.".into());
        }
        self.check()?;
        let house = book
            .house
            .as_ref()
            .ok_or("Das Haus benötigt eine obere Dachplatte.")?;
        let top = house
            .levels
            .len()
            .checked_sub(1)
            .ok_or("Oberstes Geschoss fehlt.")?;
        if self.ix(book) != Some(top) {
            return Err("Das Satteldach auf das oberste Geschoss beziehen.".into());
        }
        let mut ring = house.roof.outline.clone();
        platte::pruefe(&ring)?;
        let origin = ring[0];
        if pairs(&ring)
            .map(|(a, b)| cross(a - origin, b - origin))
            .sum::<f64>()
            < 0.
        {
            ring.reverse()
        }
        let inner = offset(&ring, t * 0.5)?;
        let outer = offset(&ring, -t * 0.5)?;
        if platte::flaeche(&inner) >= platte::flaeche(&ring)
            || platte::flaeche(&ring) >= platte::flaeche(&outer)
            || pairs(&inner).any(|(a, b)| !inside(&ring, a, b))
            || pairs(&ring).any(|(a, b)| !inside(&outer, a, b))
        {
            return Err("Dachkante und Wandstärke ergeben keine umlaufende Wand.".into());
        }
        if pairs(&outer).any(|(a, b)| !inside(&self.ring, a, b)) {
            return Err("Das Dach deckt die Außenwand nicht überall ab. Überstand vergrößern oder Wanddicke prüfen.".into());
        }
        for hole in &self.cuts {
            if pairs(&hole.ring()).all(|(a, b)| inside(&inner, a, b)) {
                continue;
            }
            // Öffnungen außerhalb der Wand sind zulässig, sofern sie
            // weder die ringförmige Wand schneiden noch umschließen.
            if pairs(&hole.ring()).any(|(a, b)| !platte::strecken(&outer, a, b).is_empty())
                || pairs(&outer).any(|(a, b)| !platte::strecken(&hole.ring(), a, b).is_empty())
            {
                return Err("Eine Dachöffnung liegt über der geplanten Giebelwand.".into());
            }
        }
        let low = house.z(top) + house.levels[top].clear;
        let high = low + house.roof.depth();
        let rz = self.z(book) - self.depth * self.area_factor();
        let ridge = Ridge::new(self);
        if outer
            .iter()
            .chain(&inner)
            .chain(&ring)
            .any(|&p| rz + ridge.height(p) < high + 0.001)
        {
            return Err(
                "Die Dachunterseite liegt zu tief. Traufhöhe, Aufbau und Neigung prüfen.".into(),
            );
        }
        let mut e = Closure {
            outer,
            inner,
            plate: ring,
            low,
            high,
            volume: 0.,
            facade: 0.,
            cap: 0.,
            faces: vec![],
            thickness: t,
        };
        for i in 0..e.outer.len() {
            let j = (i + 1) % e.outer.len();
            let [a, b, c, d] = [e.outer[i], e.outer[j], e.inner[j], e.inner[i]];
            let [p, q] = [e.plate[i], e.plate[j]];
            e.end(a, b, low, rz, ridge, true);
            e.end(c, d, high, rz, ridge, false);
            e.cover([a, b, c, d], rz, ridge);
            e.back([a, b, q, p], low);
            e.back([p, q, c, d], high);
            e.face([(q, low), (p, low), (p, high)], INNER);
            e.face([(q, low), (p, high), (q, high)], INNER)
        }
        e.volume -= (high - low) * (platte::flaeche(&e.plate) - platte::flaeche(&e.inner));
        if !e.volume.is_finite() || e.volume <= 0. || !e.closed() {
            return Err("Die Wand lässt sich an diesen Gehrungen nicht eindeutig schließen.".into());
        }
        Ok(Some(e))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> (Doc, Book, Body) {
        let (d, b) = crate::typen::probe::residence().unwrap();
        let mut v = b.volumes.bodies[2].clone();
        v.gable = Some(0.36);
        (d, b, v)
    }
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 2e-7, "{a} != {b}")
    }
    fn volume(g: &Closure) -> f64 {
        g.faces
            .iter()
            .map(|f| {
                let [(a, z), (b, y), (c, x)] = f.points;
                (z * cross(b, c) + y * cross(c, a) + x * cross(a, b)) / 6.
            })
            .sum()
    }
    #[test]
    fn auflager_am_knick_und_geschlossene_haut() {
        let (_, b, roof) = sample();
        let g = roof.gable(&b).unwrap().unwrap();
        assert!(g.closed() && g.faces.len() >= 60);
        near(g.low, 6.08);
        near(g.high, 6.28);
        for p in [
            Pt::new(-0.18, -0.18),
            Pt::new(8.18, 1.82),
            Pt::new(12.18, 8.18),
        ] {
            assert!(
                g.outer.iter().any(|q| q.dist(p) < EPS),
                "{p:?} / {:?}",
                g.outer
            );
        }
        let area = |d: f64| (12. + 2. * d) * (8. + 2. * d) - 8.;
        near(g.cap, area(0.18) - area(-0.18));
        near(g.volume, volume(&g));
        for f in &g.faces {
            for (p, h) in f.points {
                let top = 6.28 + (6.3 - (p.x - 6.).abs()) * 27f64.to_radians().tan();
                assert!([g.low, g.high, top].iter().any(|z| (h - z).abs() < EPS));
            }
        }
        // Unabhängige Integration an den sechs Außenkanten.
        let mut a = 0.;
        for (u, v) in pairs(&g.outer) {
            let h = |x: f64| 0.2 + (6.3 - (x - 6.).abs()) * 27f64.to_radians().tan();
            let full = if (u.x - 6.) * (v.x - 6.) < 0. {
                let t = (6. - u.x) / (v.x - u.x);
                t * (h(u.x) + h(6.)) + (1. - t) * (h(6.) + h(v.x))
            } else {
                h(u.x) + h(v.x)
            };
            a += u.dist(v) * full * 0.5;
        }
        near(g.facade, a);
    }
    #[test]
    fn firstwinkel_schraege_traufe_und_gegensinn() {
        let (_, mut b, mut roof) = sample();
        for angle in [0., 12.5, 35., 73., 90., 138., 180.] {
            for r in [0.35, 0.5, 0.77] {
                roof.angle = angle;
                roof.ridge = r;
                let g = roof.gable(&b).unwrap().unwrap();
                near(volume(&g), g.volume);
                b.house.as_mut().unwrap().roof.outline.reverse();
                let rev = roof.gable(&b).unwrap().unwrap();
                near(g.volume, rev.volume);
                near(g.facade, rev.facade);
            }
        }
    }
    #[test]
    fn schnitt_zeigt_verschiedene_auflager_und_gleiche_neigung() {
        let (_, mut b, v) = sample();
        b.volumes.bodies[2] = v.clone();
        let spans = b.volumes.sections(&b, Pt::new(6., -1.), Pt::new(6., 9.));
        let pieces: Vec<_> = spans.iter().filter(|s| s.base.is_some()).collect();
        assert_eq!(pieces.len(), 4);
        near(pieces.iter().map(|s| s.x1 - s.x0).sum(), 0.72);
        assert_eq!(
            pieces
                .iter()
                .filter(|s| (s.underside(s.z0) - 6.08).abs() < EPS)
                .count(),
            2
        );
        for w in pieces {
            near(w.z0, w.z1);
            near(w.z1, 6.28 + 6.3 * 27f64.to_radians().tan())
        }
        let a = b.volumes.mesh(&b, 0., true).len();
        let base = b.volumes.mesh(&b, 0., false);
        b.volumes.bodies[2].gable = None;
        assert_eq!(
            a,
            b.volumes.mesh(&b, 0., true).len() + v.gable(&b).unwrap().unwrap().faces.len()
        );
        assert_eq!(base.len(), b.volumes.mesh(&b, 0., false).len());
    }
    #[test]
    fn ueberstand_schnitt_mit_fenster_und_doppelter_abschluss() {
        let (_, mut b, v) = sample();
        {
            let mut r = v.clone();
            r.gable = Some(0.80);
            assert!(r.gable(&b).unwrap_err().contains("Überstand"));
            r.gable = Some(0.36);
            r.z -= 0.5;
            assert!(r.gable(&b).unwrap_err().contains("tief"));
            r.z += 0.5;
            r.level = Some(b.identity.part("storey", 0));
            assert!(r.gable(&b).unwrap_err().contains("oberste"));
        }
        let mut p = v.clone();
        p.cuts.push(Cut::new(Pt::new(2., 2.), Pt::new(3., 4.)));
        assert!(p.gable(&b).is_ok());
        p.cuts[0] = Cut::new(Pt::new(2., -0.1), Pt::new(3., 1.));
        assert!(p.gable(&b).unwrap_err().contains("Dachöffnung"));
        b.volumes.bodies[2] = v.clone();
        b.volumes.bodies.push(v);
        assert!(b.volumes.validate_levels(&b).unwrap_err().contains("schon"));
    }
    #[test]
    fn altprojekt_bleibt_bis_zur_freigabe_unveraendert() {
        let (d, b, v) = sample();
        let source = serde_json::to_string(&b.volumes).unwrap();
        assert!(!source.contains("gable"));
        let read: Volumes = serde_json::from_str(&source).unwrap();
        assert_eq!(read, b.volumes);
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.show_residence(d, b);
        let old = p.book.clone();
        p.open_gable();
        assert_eq!(p.book, old);
        let g = std::mem::take(&mut p.volumes);
        assert!(g.pending());
        g.apply(&mut p).unwrap();
        assert_eq!(p.book.volumes.bodies[2], v);
        assert!(g.apply(&mut p).is_err());
        p.history(false);
        assert_eq!(p.book, old);
        p.history(true);
        assert_eq!(p.book.volumes.bodies[2], v);
    }
}
