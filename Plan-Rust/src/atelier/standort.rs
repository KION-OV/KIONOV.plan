//! Kamerastandpunkte im Grundriss, in Metern zum CAD-Ursprung.
//! Das Planbild und das Dreiecksmodell verwenden denselben Ursprung.
use super::{Scope, Source};
use crate::kern::{Doc, Kind, Pt};
use bildkern::{Camera, Lens, Role, Tree, R, V};
use std::collections::BTreeMap;

pub(super) struct Wall {
    pub a: Pt,
    pub b: Pt,
    pub depth: f64,
    pub doors: Vec<(Pt, Pt, f64)>,
}
pub(super) struct Map {
    pub level: usize,
    pub origin: Pt,
    pub bottom: f32,
    pub clear: f32,
    pub plate: Vec<Pt>,
    pub hole: Option<(Pt, Pt)>,
    pub walls: Vec<Wall>,
    pub windows: Vec<(Pt, Pt, f32)>,
    pub lo: Pt,
    pub hi: Pt,
    pub middle: Pt,
}
fn inside(poly: &[Pt], p: Pt) -> bool {
    let mut is = false;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            is = !is
        }
    }
    is
}
fn distance(q: Pt, a: Pt, b: Pt) -> f64 {
    let d = b - a;
    let length2 = d.x * d.x + d.y * d.y;
    if length2 < 1e-14 {
        return q.dist(a);
    }
    let t = (((q.x - a.x) * d.x + (q.y - a.y) * d.y) / length2).clamp(0., 1.);
    q.dist(a + d * t)
}
impl Map {
    pub fn from(src: &Source, idx: usize) -> Self {
        let origin = src.origin();
        let data = src.book.house.as_ref();
        let (doc, plate, bottom, clear, hole) =
            if let Some(h) = data.filter(|h| idx < h.levels.len()) {
                let level = &h.levels[idx];
                let hole = h
                    .stairs
                    .iter()
                    .find(|s| s.lower.checked_add(1) == Some(idx))
                    .map(|s| s.hole());
                (
                    h.doc(&src.doc, idx),
                    level.plate.outline.clone(),
                    h.z(idx) as f32,
                    level.clear as f32,
                    hole,
                )
            } else {
                (&src.doc, Vec::new(), 0., 80., None)
            };
        Self::make(doc, idx, origin, plate, bottom, clear, hole)
    }
    pub fn index(src: &Source, c: &Camera, scope: Scope) -> usize {
        let Some(h) = &src.book.house else { return 0 };
        if scope == Scope::Level {
            return h.active;
        }
        if let Some(p) = c.foot {
            if let Some(i) = (0..h.levels.len()).find(|&i| (h.z(i) - p.2 as f64).abs() < 0.0005) {
                return i;
            }
        }
        h.active
    }
    fn make(
        doc: &Doc,
        level: usize,
        origin: Pt,
        plate: Vec<Pt>,
        bottom: f32,
        clear: f32,
        hole: Option<(Pt, Pt)>,
    ) -> Self {
        let mut walls = Vec::new();
        let mut windows = Vec::new();
        let mut doors = BTreeMap::<u32, Vec<_>>::new();
        for w in &doc.items {
            if w.kind == Kind::Door && w.sill <= 0.05 {
                doors.entry(w.host).or_default().push((w.a, w.b, w.height));
            }
            if w.kind == Kind::Window {
                windows.push((w.a, w.b, (w.sill + 0.5 * w.height) as f32))
            }
        }
        for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
            let mut gaps = doors.remove(&w.id).unwrap_or_default();
            gaps.sort_by(|x, y| x.0.dist(w.a).total_cmp(&y.0.dist(w.a)));
            walls.push(Wall {
                a: w.a,
                b: w.b,
                depth: w.thick,
                doors: gaps,
            })
        }
        let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in plate
            .iter()
            .copied()
            .chain(walls.iter().flat_map(|w| [w.a, w.b]))
        {
            lo.x = lo.x.min(p.x);
            lo.y = lo.y.min(p.y);
            hi.x = hi.x.max(p.x);
            hi.y = hi.y.max(p.y);
        }
        if !lo.x.is_finite() {
            lo = origin - Pt::new(4., 4.);
            hi = origin + Pt::new(4., 4.);
        }
        let middle = (lo + hi) * 0.5;
        let size = (hi - lo).x.max((hi - lo).y).clamp(3., 120.);
        let extra = Pt::new(size * 0.145, size * 0.145);
        Self {
            level,
            origin,
            bottom,
            clear,
            plate,
            hole,
            walls,
            windows,
            lo: lo - extra,
            hi: hi + extra,
            middle,
        }
    }
    pub fn point(&self, cam: &Camera) -> Pt {
        let Some(p) = cam.foot else {
            return self.middle;
        };
        self.origin + Pt::new(p.0 as f64, -(p.1 as f64))
    }
    pub fn place(&self, cam: &mut Camera, pt: Pt) {
        let delta = pt - self.origin;
        cam.foot = Some(V(delta.x as f32, -(delta.y as f32), self.bottom));
    }
    pub fn inside(&self, p: Pt) -> bool {
        self.plate.is_empty() || inside(&self.plate, p)
    }
    pub fn clear(&self, cam: &Camera, p: Pt) -> R<()> {
        if !(self.lo.x..=self.hi.x).contains(&p.x) || !(self.lo.y..=self.hi.y).contains(&p.y) {
            return Err("Standpunkt außerhalb der Übersicht.".into());
        }
        if self
            .hole
            .is_some_and(|(lo, hi)| p.x > lo.x && p.x < hi.x && p.y > lo.y && p.y < hi.y)
        {
            return Err("Hier liegt die Aussparung der Treppe.".into());
        }
        if cam.eye > self.clear - 0.04 && self.inside(p) {
            return Err("Die Augenhöhe liegt an oder über der Decke.".into());
        }
        for w in &self.walls {
            let d = distance(p, w.a, w.b);
            if d > w.depth * 0.5 + 0.07 {
                continue;
            }
            // Öffnungen müssen neben dem Kopf auch Platz zu beiden Leibungen haben.
            if w.doors.iter().any(|&(a, b, h)| {
                let s = a.dist(b);
                if s <= 0.14 || h - 0.05 <= cam.eye as f64 {
                    return false;
                }
                let u = (b - a) * (1. / s);
                let v = p - a;
                let x = v.x * u.x + v.y * u.y;
                x >= 0.07 && x <= s - 0.07 && distance(p, a, b) <= w.depth * 0.5 + 0.07
            }) {
                continue;
            }
            return Err("Der Standpunkt liegt in einer Wand.".into());
        }
        Ok(())
    }
    pub fn aim(cam: &mut Camera, p: Pt, t: Pt) {
        let d = t - p;
        if t.dist(p) > 0.05 {
            cam.yaw = (-d.x).atan2(-d.y).to_degrees() as f32;
            cam.pan = [0., 0.];
        }
    }
    fn world(&self, p: Pt, height: f32) -> V {
        let v = p - self.origin;
        V(v.x as f32, -(v.y as f32), self.bottom + height)
    }
    // Der Luftraum ist geschossweise im Plan erfasst. Der Lauf darüber
    // ist hingegen nur in der räumlichen Geometrie zuverlässig zu finden.
    pub fn room(&self, cam: &Camera, p: Pt, tree: Option<&Tree>) -> R<()> {
        self.clear(cam, p)?;
        if let Some(t) = tree {
            for at in [
                p,
                p + Pt::new(0.072, 0.),
                p - Pt::new(0.072, 0.),
                p + Pt::new(0., 0.072),
                p - Pt::new(0., 0.072),
            ] {
                if let Some((_, f)) =
                    t.hit(self.world(at, 0.085), V::Z, cam.eye + 0.055, true, false)
                {
                    if f.role == Role::Stair as u32 {
                        return Err("Hier ist unter der Treppe zu wenig Platz.".into());
                    }
                }
            }
        }
        Ok(())
    }
    fn visible(&self, t: &Tree, p: Pt, eye: f32, a: Pt, b: Pt, height: f32) -> bool {
        // Quer durch das Sichtfeld prüfen. Glas und der letzte halbe
        // Meter der Fensterlaibung einschließlich Pfosten bleiben frei.
        let o = self.world(p, eye);
        for u in [0.14, 0.33, 0.5, 0.67, 0.86] {
            let goal = a + (b - a) * u;
            for h in [height, height.min(eye) * 0.6 + eye * 0.4] {
                let ray = self.world(goal, h) - o;
                if t.hit(o, ray.unit(), (ray.length() - 0.52).max(0.1), true, true)
                    .is_some()
                {
                    return false;
                }
            }
        }
        true
    }
    pub fn enter(&self, cam: &mut Camera, tree: Option<&Tree>) -> R<()> {
        let mut next = Camera {
            lens: Lens::Straight,
            mm: 23.,
            eye: 1.55f32.min(self.clear - 0.08).max(0.15),
            yaw: 180.,
            pitch: 0.,
            ..Camera::default()
        };
        let mut best = None;
        // Für den ersten Blick eine freie Stelle vor einer breiten Öffnung suchen.
        // Der Benutzer kann sie danach direkt durch Anklicken versetzen.
        if self.walls.len() <= 2500 {
            let mut found: Vec<_> = self.windows.iter().copied().collect();
            found.sort_by(|(a, b, _), (x, y, _)| x.dist(*y).total_cmp(&a.dist(*b)));
            'search: for span in [3.90, 3.25, 2.85, 1.85, 1.05] {
                for &(a, b, height) in found.iter().take(24) {
                    let mid = (a + b) * 0.5;
                    let len = a.dist(b).max(0.01);
                    let u = (b - a) * (1. / len);
                    let v = Pt::new(u.y, -u.x);

                    for side in [1., -1.] {
                        for turn in [0.34, -0.34, 0.] {
                            let p = mid + v * (span * side) - u * (span * turn);
                            if !self.inside(p) || self.clear(&next, p).is_err() {
                                continue;
                            }
                            let blocked = self.walls.iter().any(|w| {
                                if distance(mid, w.a, w.b) < w.depth + 0.01 {
                                    return false;
                                }
                                (0..=14).any(|i| {
                                    distance(p + (mid - p) * (i as f64 / 14.), w.a, w.b)
                                        < w.depth * 0.5
                                })
                            });
                            if !blocked
                                && self.room(&next, p, tree).is_ok()
                                && tree.is_none_or(|t| self.visible(t, p, next.eye, a, b, height))
                            {
                                let mut walk = next;
                                self.place(&mut walk, p);
                                Self::aim(&mut walk, p, mid);
                                if self.walk(&mut walk, 0.24, 0., tree).is_err() {
                                    continue;
                                }
                                best = Some((p, mid));
                                break 'search;
                            }
                        }
                    }
                }
            }
        }
        if best.is_none() {
            for (ix, iy) in [
                (0., 0.),
                (0.21, 0.21),
                (-0.21, 0.21),
                (-0.21, -0.21),
                (0.21, -0.21),
                (0., 0.26),
                (0.26, 0.),
                (-0.26, 0.),
                (0., -0.26),
                (0.41, 0.41),
                (-0.41, -0.41),
            ] {
                let p = self.middle
                    + Pt::new((self.hi.x - self.lo.x) * ix, (self.hi.y - self.lo.y) * iy);
                if self.inside(p) && self.room(&next, p, tree).is_ok() {
                    best = Some((p, self.middle));
                    break;
                }
            }
        }
        let (p, target) = best
            .or_else(|| {
                self.clear(&next, self.lo)
                    .ok()
                    .map(|_| (self.lo, self.middle))
            })
            .ok_or("Kein freier Standpunkt. Anderes Geschoss wählen.")?;
        Self::aim(&mut next, p, target);
        self.place(&mut next, p);
        next.validate()?;
        *cam = next;
        Ok(())
    }
    pub fn walk(&self, cam: &mut Camera, forward: f64, right: f64, tree: Option<&Tree>) -> R<()> {
        let p = self.point(cam);
        let (s, c) = (cam.yaw as f64).to_radians().sin_cos();
        let dir = Pt::new(-s, -c) * forward + Pt::new(c, -s) * right;
        let n = (dir.x.hypot(dir.y) / 0.04).ceil().clamp(1., 32.) as usize;
        let inside = self.inside(p);
        for i in 1..=n {
            let pos = p + dir * (i as f64 / n as f64);
            self.room(cam, pos, tree)?;
            if self.inside(pos) != inside {
                return Err(
                    "Rand der Geschossdecke erreicht. Im Grundriss neu positionieren.".into(),
                );
            }
        }
        self.place(cam, p + dir);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn freier_blick_aus_drei_ebenen_und_aus_der_laubung() {
        let (doc, book) = crate::baukoerper::giebelprobe::demo().unwrap();
        let src = Source { doc, book };
        let model = src
            .geometry(Scope::House, &std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let mut r = bildkern::Recipe::default();
        let t = Tree::build(&model, &std::sync::atomic::AtomicBool::new(false)).unwrap();
        for i in [0, 1, 2] {
            let map = Map::from(&src, i);
            let cam = &mut r.camera;
            map.enter(cam, Some(&t)).unwrap();
            assert!(map.inside(map.point(cam)));
            map.clear(cam, map.point(cam)).unwrap();
            let start = map.point(cam);
            let z = map.bottom;
            let p = cam.foot.unwrap();
            assert_eq!(p.2, z);
            assert_eq!(Map::index(&src, cam, Scope::House), i);
            let win = map.windows.iter().any(|&(a, b, h)| {
                let target = (a + b) * 0.5;
                let rel = target - map.origin;
                if !map.visible(&t, start, cam.eye, a, b, h) {
                    return false;
                }
                let f = cam.frame(model.lo, model.hi, r.grade, 1.6).unwrap();
                let Some([x, y, _]) = f.project(V(rel.x as f32, -(rel.y as f32), f.eye.2)) else {
                    return false;
                };
                (x - 0.5).abs() < 0.0001 && (y - 0.5).abs() < 0.0001
            });
            assert!(win);
            map.walk(cam, 0.12, 0., Some(&t)).unwrap();
            assert!((start.dist(map.point(cam)) - 0.12).abs() < 0.00001);
            let json = serde_json::to_string(&r).unwrap();
            let copy: bildkern::Recipe = serde_json::from_str(&json).unwrap();
            assert_eq!(model.frame(&r), model.frame(&copy))
        }
    }
    #[test]
    fn richtungswechsel_wand_und_tuer_bei_verschobenem_ursprung() {
        let offset = Pt::new(734520., 591230.);
        let at = |x, y| offset + Pt::new(x, y);
        let mut map = Map::make(
            &Doc::default(),
            0,
            offset,
            vec![at(0., 0.), at(6., 0.), at(6., 4.), at(0., 4.)],
            -2.85,
            2.4,
            Some((at(4., 1.), at(5., 3.))),
        );
        map.walls.push(Wall {
            a: at(3., 0.),
            b: at(3., 4.),
            depth: 0.22,
            doors: vec![(at(3., 1.4), at(3., 2.6), 2.1)],
        });
        let mut cam = Camera::default();
        cam.yaw = -90.;
        map.place(&mut cam, at(2.77, 1.));
        let copy = cam;
        assert!(map.walk(&mut cam, 0.58, 0., None).is_err());
        assert_eq!(cam, copy);
        map.place(&mut cam, at(2.77, 2.));
        map.walk(&mut cam, 0.58, 0., None).unwrap();
        assert!(map.point(&cam).dist(at(3.35, 2.)) < 0.00001);
        assert!(map.walk(&mut cam, 1., 0., None).is_err());
        assert!(map.clear(&cam, at(4.5, 2.)).is_err());
        cam.eye = 2.2;
        assert!(map.walk(&mut cam, -0.5, 0., None).is_err());
        map.place(&mut cam, at(5.96, 2.));
        assert!(map.walk(&mut cam, 0.15, 0., None).is_err());
        Map::aim(&mut cam, at(1., 1.), at(2., 2.));
        assert!((cam.yaw + 135.).abs() < 0.0001)
    }
}
