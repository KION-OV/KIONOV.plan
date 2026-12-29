//! Orthographischer Sehstrahl in der tatsächlich gezeigten Projektion.
//! Die Auswahl liest die parametrischen Abmessungen, auch wenn gerade erst
//! die vereinfachten Baukörper sichtbar sind.
use super::*;
use crate::moebel::schrank::Pick;
use crate::{app::Plan, kern::Item};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Hit3d {
    Element(usize, u32),
    Cabinet(Pick),
}
impl Hit3d {
    pub(crate) fn element(self) -> Option<(usize, u32)> {
        if let Self::Element(ix, id) = self {
            Some((ix, id))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
struct Ray {
    origin: V,
    direction: V,
}
impl Ray {
    fn new(cam: &Camera, x: f32, y: f32) -> Self {
        Self {
            origin: cam.right * ((x - cam.ox) / cam.scale) + cam.down * ((y - cam.oy) / cam.scale),
            direction: cam.eye,
        }
    }
    fn interval(self, view: gpu::kennung::Visual) -> Option<(f32, f32)> {
        let mut a = f32::NEG_INFINITY;
        let mut b = f32::INFINITY;
        if view.lo[3] > 0.5 {
            for (k, (o, d)) in [
                (self.origin.0, self.direction.0),
                (self.origin.1, self.direction.1),
                (self.origin.2, self.direction.2),
            ]
            .into_iter()
            .enumerate()
            {
                let (lo, hi) = (view.lo[k], view.hi[k]);
                if d.abs() < 1e-8 {
                    if o < lo || o > hi {
                        return None;
                    }
                } else {
                    let u = (lo - o) / d;
                    let v = (hi - o) / d;
                    a = a.max(u.min(v));
                    b = b.min(u.max(v));
                    if a > b {
                        return None;
                    }
                }
            }
        }
        Some((a, b))
    }
    fn wall(
        self,
        i: &Item,
        origin: Pt,
        z: f32,
        (mut start, mut stop): (f32, f32),
    ) -> Option<(f32, Pt, f32)> {
        let d = V::from(i.b - i.a);
        let len = d.len();
        if len <= 0.0001 {
            return None;
        }
        let u = d * (1. / len);
        let v = u.side();
        let a = V::from(i.a - origin).z(z);
        let p = self.origin - a;
        let half = i.thick as f32 * 0.5;
        for (dir, lo, hi) in [
            (u, 0., len),
            (v, -half, half),
            (V(0., 0., 1.), 0., i.height as f32),
        ] {
            let s = p.dot(dir);
            let d = self.direction.dot(dir);
            if d.abs() < 1e-8 {
                if s < lo || s > hi {
                    return None;
                }
            } else {
                let (t, k) = ((lo - s) / d, (hi - s) / d);
                start = start.max(t.min(k));
                stop = stop.min(t.max(k));
                if start > stop {
                    return None;
                }
            }
        }
        let rel = p + self.direction * stop;
        let at = i.a + (i.b - i.a) * ((rel.dot(u) / len) as f64);
        Some((stop, at, rel.2))
    }
}
fn triangle([a, b, c]: [V; 3], cam: &Camera, x: f32, y: f32) -> Option<f32> {
    let p = cam.project(a);
    let u = cam.project(b) - p;
    let v = cam.project(c) - p;
    let det = u.0 * v.1 - v.0 * u.1;
    if det.abs() < 1e-7 {
        return None;
    }
    let s = ((x - p.0) * v.1 - (y - p.1) * v.0) / det;
    let t = (u.0 * (y - p.1) - u.1 * (x - p.0)) / det;
    (s >= -1e-6 && t >= -1e-6 && s + t <= 1.000001).then_some(p.2 + s * u.2 + t * v.2)
}

#[cfg(test)]
pub(super) fn pick(p: &Plan, sc: &Scene, cam: &Camera, x: f32, y: f32) -> Option<(usize, u32)> {
    clipped(p, sc, cam, x, y, Default::default())
}
#[cfg(test)]
pub(super) fn clipped(
    p: &Plan,
    sc: &Scene,
    cam: &Camera,
    x: f32,
    y: f32,
    view: gpu::kennung::Visual,
) -> Option<(usize, u32)> {
    surface(p, sc, cam, x, y, view).and_then(Hit3d::element)
}
pub(super) fn surface(
    p: &Plan,
    sc: &Scene,
    cam: &Camera,
    x: f32,
    y: f32,
    view: gpu::kennung::Visual,
) -> Option<Hit3d> {
    let ray = Ray::new(cam, x, y);
    let bounds = ray.interval(view)?;
    let inside = |t: &f32| *t >= bounds.0 && *t <= bounds.1;
    let mut front = f32::NEG_INFINITY;
    let mut visible = None;
    // Eine geschlossene Platte oder Dachfläche verdeckt die Räume dahinter.
    let mut range = None;
    for (index, &(tri, _)) in sc.volumes.iter().enumerate() {
        if let Some(t) = triangle(tri, cam, x, y).filter(inside) {
            if t > front + 1e-5 {
                range = Some((index, index));
            } else if (t - front).abs() <= 1e-5 {
                if let Some((_, last)) = &mut range {
                    *last = index;
                }
            }
            front = front.max(t);
        }
    }
    let nearest = front;
    for deck in &sc.decks {
        for tri in &deck.triangles {
            if let Some(t) = triangle(tri.map(|q| q.z(deck.top)), cam, x, y).filter(inside) {
                front = front.max(t);
            }
        }
        for ring in std::iter::once(deck.outline.as_slice()).chain(deck.wells.iter().map(|q| q.as_slice())) {
            let edges = ring.iter().zip(ring.iter().cycle().skip(1));
            for (&a, &b) in edges {
                let (a, b, c, d) = (a.z(deck.low), b.z(deck.low), b.z(deck.top), a.z(deck.top));
                for tri in [[a, b, c], [a, c, d]] {
                    if let Some(t) = triangle(tri, cam, x, y).filter(inside) {
                        front = front.max(t);
                    }
                }
            }
        }
    }
    let house = p.book.house.as_ref();
    let origin = fokus::origin(p.current(), &p.book);
    for ix in 0..house.map_or(1, |h| h.levels.len()) {
        if p.view.single && ix != p.book.index() {
            continue;
        }
        let doc = house.map_or(p.current(), |h| h.doc(p.current(), ix));
        let z = house.map_or(0., |h| h.z(ix) as f32 + p.bau.gap.max(0.) * ix as f32);
        let mut ceiling = 0_f32;
        // Nur den getroffenen Host auf Öffnungen prüfen. Beim Ausblenden
        // kann hinter ihm eine zweite, ebenfalls getroffene Wand liegen.
        let mut candidates = Vec::new();
        for i in &doc.items {
            if i.kind != Kind::Wall {
                continue;
            }
            ceiling = ceiling.max(i.height as f32);
            // BIM-46: Gebogene und geneigte Wände trifft der Strahl an ihrer Form.
            let form = wandform::treffer(&p.book, doc, i, origin, z, |tri| {
                let t = triangle(tri, cam, x, y).filter(inside)?;
                Some((t, ray.origin + ray.direction * t))
            });
            if let Some(form) = form {
                if let Some(h) = form.filter(|h| h.t > front + 1e-5 - h.spiel) {
                    candidates.push((h.t, i.id, i.a, 0., Some(h.oeffnung)));
                }
                continue;
            }
            let Some((t, at, height)) = ray.wall(i, origin, z, bounds) else {
                continue;
            };
            if t > front + 1e-5 {
                candidates.push((t, i.id, at, height, None))
            }
        }
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (t, wall, at, height, form) in candidates {
            let opening = doc.items.iter().find(|o| {
                if let Some(treffer) = form {
                    return treffer == Some(o.id);
                }
                o.host == wall
                    && o.kind.is_opening()
                    && height >= o.sill as f32
                    && height <= (o.sill + o.height) as f32
                    && o.a.dist(at) + o.b.dist(at) <= o.a.dist(o.b) + 1e-4
            });
            let id = opening.map_or(wall, |o| o.id);
            if id == view.keys[1] {
                continue;
            }
            visible = Some((ix, id));
            front = t;
            break;
        }
        for i in doc
            .items
            .iter()
            .filter(|i| matches!(i.kind, Kind::Light | Kind::Air))
        {
            let pos = cam.project(V::from(i.a - origin).z(z + (ceiling - 0.08).max(0.06)));
            if i.id != view.keys[1]
                && inside(&pos.2)
                && (pos.0 - x).hypot(pos.1 - y) < 6.
                && pos.2 > front
            {
                visible = Some((ix, i.id));
                front = pos.2;
            }
        }
    }
    if let Some((ix, id)) = visible {
        return Some(Hit3d::Element(ix, id));
    }
    if front > nearest || sc.cabinets.is_empty() {
        return None;
    }
    let (first, last) = range?;
    // Zwei flächengleiche Möbel oder eine bündige Fremdfläche sind kein
    // eindeutiges Zeigeziel. Niemals aus einem leeren Pixel ein Möbel ableiten.
    let (index, faces) = sc
        .cabinets
        .iter()
        .find(|(_, r)| r.contains(&first) && r.contains(&last))?;
    let cabinet = p.book.volumes.furniture.get(*index)?;
    if sc.decks.iter().any(|deck| {
        deck.triangles.iter().any(|tri| {
            [deck.top, deck.low].into_iter().any(|z| {
                triangle(tri.map(|q| q.z(z)), cam, x, y)
                    .filter(inside)
                    .is_some_and(|t| t >= front - 1e-5)
            })
        })
    }) {
        return None;
    }
    // Auch Treppen, Brüstungen und nicht auswählbare Bauteile verdecken Möbel.
    let blocks = |[a, b, c, d]: [V; 4]| {
        [[a, b, c], [a, c, d]].into_iter().any(|tri| {
            triangle(tri, cam, x, y)
                .filter(inside)
                .is_some_and(|t| t >= front - 1e-5)
        })
    };
    let shown = |owner: u32| owner == 0 || owner != view.keys[1];
    if sc.bricks.iter().filter(|b| shown(b.owner)).any(|b| {
        let l = b.floor;
        let h = b.upper();
        blocks(h)
            || blocks(l)
            || (0..4).any(|i| {
                let j = (i + 1) % 4;
                blocks([l[i], l[j], h[j], h[i]])
            })
    }) || sc
        .panes
        .iter()
        .any(|pane| shown(pane.owner) && blocks(pane.corners))
    {
        return None;
    }
    let v = ray.origin + ray.direction * front;
    let at = origin + Pt::new(f64::from(v.0), f64::from(v.1));
    Some(Hit3d::Cabinet(Pick::mesh(cabinet, at, first-faces.start,last-faces.start)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;
    #[test]
    fn schrank_3d_verdeckung_und_schnittbox() -> Result<(), String> {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.cabinet_case(false)?;
        let (slot, a, _) = p.twin_cabinets();
        p.bau.gap = 0.45;
        let ix = p.book.index();
        let z = p.book.house.as_ref().unwrap().z(ix) as f32 + p.bau.gap * ix as f32;
        let pt = V::from(a - fokus::origin(&p.doc, &p.book))
            .z(z + p.book.volumes.furniture[slot].size[2] as f32);
        let mut sc = prepare(&p.doc, &p.book, None, p.bau.gap, true);
        let cam = Camera::new(&sc, 0.17, std::f32::consts::FRAC_PI_2, 1280, 720);
        let q = cam.project(pt);
        let cast = |s: &Scene, v| surface(&p, s, &cam, q.0, q.1, v);
        assert!(!matches!(
            cast(&sc, Default::default()),
            Some(Hit3d::Cabinet(_))
        ));
        let mut cut = gpu::kennung::Visual::default();
        cut.lo = [-500., -500., z - 0.1, 1.];
        cut.hi = [500., 500., pt.2 + 0.12, 1.];
        let target = cast(&sc, cut);
        assert!(matches!(target, Some(Hit3d::Cabinet(_))), "{target:?}");
        let block = [
            pt + V(-1., -1., 0.04),
            pt + V(1., -1., 0.04),
            pt + V(0., 1., 0.04),
        ];
        sc.volumes.push((block, [20, 30, 40]));
        assert_eq!(cast(&sc, cut), None);
        sc.volumes.pop();
        let floor = [
            pt + V(-1., -1., 0.02),
            pt + V(1., -1., 0.02),
            pt + V(1., 1., 0.02),
            pt + V(-1., 1., 0.02),
        ];
        sc.bricks.push(Brick {
            owner: 0,
            skin: false,
            massiv: false,
            floor,
            top: pt.2 + 0.06,
            rise: 0.,
            color: OAK,
        });
        assert_eq!(cast(&sc, cut), None);
        cut.hi[2] = pt.2 + 0.01;
        assert_eq!(cast(&sc, cut), target);
        Ok(())
    }
    #[test]
    fn schrank_3d_hinter_wand_bleibt_unerreichbar() -> Result<(), String> {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.cabinet_case(false)?;
        let (_, a, _) = p.twin_cabinets();
        let y = a.y + 2.;
        let wall = Item {
            id: 719,
            kind: Kind::Wall,
            a: Pt::new(a.x - 2., y),
            b: Pt::new(a.x + 2., y),
            height: 2.9,
            thick: 0.25,
            ..Default::default()
        };
        p.doc.items = vec![wall];
        p.view.single = true;
        p.bau.gap = 0.;
        let h = p.book.house.as_ref().unwrap();
        let origin = fokus::origin(&p.doc, &p.book);
        let sc = storey_scene(&p.doc, h, None, 0., false, &p.book, true, scene_at);
        let cam = Camera::new(&sc, 0., 0.12, 1024, 720);
        let pt = cam.project(V::from(a - origin).z(h.z(h.active) as f32 + 1.));
        let mut cut = gpu::kennung::Visual::default();
        let cast = |v| surface(&p, &sc, &cam, pt.0, pt.1, v);
        assert_eq!(cast(cut), Some(Hit3d::Element(h.active, 719)));
        cut.keys[1] = 719;
        assert!(matches!(cast(cut), Some(Hit3d::Cabinet(_))));
        Ok(())
    }
    #[test]
    fn fenster_und_wand_bei_schräger_kamera_und_explosionsabstand() {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        let h = p.book.house.as_ref().unwrap();
        let sc = prepare(&p.doc, &p.book, None, p.bau.gap, true);
        let mut camera = Camera::new(&sc, -0.23, 0.31, 960, 640);
        camera.adjust(960, 640, 1.3, [0.03, -0.1]);
        for ix in 0..2 {
            let z = h.z(ix) as f32 + p.bau.gap * ix as f32;
            for (height, first) in [(1.4, 21), (0.5, 5)] {
                let v = camera.project(V(1.8, 8.18, z + height));
                assert_eq!(
                    pick(&p, &sc, &camera, v.0, v.1),
                    Some((ix, first + ix as u32 * 36))
                );
            }
        }
        let top = Camera::new(&sc, 0., std::f32::consts::FRAC_PI_2, 960, 640);
        let a = top.project(V(3., 4.75, 0.));
        assert_eq!(pick(&p, &sc, &top, a.0, a.1), None);
    }
    #[test]
    fn lokaler_ursprung_und_gedrehte_wand() {
        let mut p = Plan::new(&Context::default());
        let d = Doc {
            items: vec![Item {
                id: 44,
                kind: Kind::Wall,
                a: Pt::new(41002., 80001.),
                b: Pt::new(41006., 80004.),
                height: 2.6,
                thick: 0.23,
                ..Default::default()
            }],
        };
        p.replace(d, "Wand");
        let s = prepare(&p.doc, &p.book, None, 0., true);
        let c = Camera::new(&s, 0.5, 0.25, 1200, 820);
        let q = c.project(V(2., 1.5, 0.8));
        assert_eq!(pick(&p, &s, &c, q.0, q.1), Some((0, 44)));
        assert_eq!(pick(&p, &s, &c, -20., -20.), None);
    }
}
