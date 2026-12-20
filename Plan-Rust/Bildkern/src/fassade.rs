//! Zusammenhängende, ebene Fassaden im Bildmodell. Eine Kennung gehört zu
//! genau einem Dreiecksmodell. Die Prüfsumme in der Bildkarte bindet beides.
//! Das Bauobjekt steht unverändert an Face.object. Ein Putzfeld kann mehrere
//! Bauobjekte enthalten und ein Bauobjekt mehrere Putzfelder.
use super::*;
use crate::{baum::Facet, licht::Plaster};
use std::sync::atomic::AtomicBool;

pub const MAX: usize = 12;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finish {
    /// Kleinste Dreiecksnummer im Feld, 1-basiert.
    pub field: u32,
    pub material: Plaster,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<Band>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Finishes([Option<Finish>; MAX]);
impl Serialize for Finishes {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter())
    }
}
impl<'de> Deserialize<'de> for Finishes {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let values = Vec::<Finish>::deserialize(d)?;
        let mut out = Self::default();
        for v in values {
            if out.get(v.field).is_some() {
                return Err(serde::de::Error::custom("Doppelte Fassadenfläche."));
            }
            out.assign_clipped(v.field, Some(v.material), v.band)
                .map_err(serde::de::Error::custom)?;
        }
        Ok(out)
    }
}
impl Finishes {
    pub fn iter(&self) -> impl Iterator<Item = &Finish> {
        self.0.iter().flatten()
    }
    pub fn is_empty(&self) -> bool {
        self.0[0].is_none()
    }
    pub fn get(&self, field: u32) -> Option<Plaster> {
        self.iter().find(|x| x.field == field).map(|v| v.material)
    }
    pub fn assign(&mut self, field: u32, value: Option<Plaster>) -> R<()> {
        self.assign_clipped(field, value, None)
    }
    pub fn band(&self, field: u32) -> Option<Band> {
        self.iter().find(|f| f.field == field).and_then(|f| f.band)
    }
    pub fn assign_clipped(
        &mut self,
        field: u32,
        value: Option<Plaster>,
        band: Option<Band>,
    ) -> R<()> {
        if !band.is_none_or(Band::valid) {
            return Err("Ungültige Begrenzung der Teilfläche.".into());
        }
        if field == 0 || field > szene::LIMIT as u32 {
            return Err("Unbekannte Fassadenfläche.".into());
        }
        let at = self
            .0
            .iter()
            .position(|v| v.is_some_and(|x| x.field == field));
        match (at, value) {
            (Some(i), v) => {
                self.0[i] = v.map(|material| Finish {
                    field,
                    material,
                    band,
                })
            }
            (None, None) => return Ok(()),
            (None, Some(material)) => {
                let i = self.0.iter().position(Option::is_none).ok_or(
                    "Bis zu zwölf Fassadenbereiche pro Bild. Zuerst eine Zuordnung lösen.",
                )?;
                self.0[i] = Some(Finish {
                    field,
                    material,
                    band,
                });
            }
        }
        self.0
            .sort_unstable_by_key(|v| v.map_or(u32::MAX, |q| q.field));
        Ok(())
    }
    pub(crate) fn parameters(&self, paint: Paint) -> [[f32; 4]; MAX] {
        let mut cells = [[0.; 4]; MAX];
        for (c, v) in cells.iter_mut().zip(self.iter()) {
            let V(r, g, b) = Paint {
                plaster: v.material,
                ..paint
            }
            .linear(Role::Wall);
            // Alle Kennungen bis 1.500.000 sind als f32 exakt darstellbar.
            *c = [
                r,
                g,
                b,
                if v.material == Plaster::Wood {
                    -(v.field as f32)
                } else {
                    v.field as f32
                },
            ];
        }
        cells
    }
    pub(crate) fn zones(&self, height: bool) -> [[f32; 4]; MAX] {
        let mut cells = [[0.; 4]; MAX];
        for (c, v) in cells.iter_mut().zip(self.iter()) {
            if let Some(b) = v.band {
                *c = if height {
                    [b.level[0], b.level[1], 0., 0.]
                } else {
                    [b.axis[0], b.axis[1], b.span[0], b.span[1]]
                }
            }
        }
        cells
    }
    pub fn verify(&self, tree: &Tree) -> R<()> {
        for f in self.iter() {
            if let Some(b) = f.band {
                tree.check_band(f.field, b)?
            }
        }
        if self.is_empty() {
            return Ok(());
        }
        let mut wanted = self.0.map(|l| l.map_or(0, |t| t.field));
        for v in &tree.triangles {
            if v.field != 0 && v.field == v.id + 1 {
                if let Some(slot) = wanted.iter_mut().find(|s| **s == v.field) {
                    *slot = 0
                }
            }
        }
        if wanted.iter().any(|id| *id != 0) {
            return Err("Die gespeicherte Fassadenfläche gehört nicht zu diesem Bildmodell.".into());
        }
        Ok(())
    }
}

/// Gerade Teilfläche im Modellraum. s läuft horizontal in Richtung
/// der länger projizierten positiven Projektachse, z in Projekthöhe.
/// Es gibt keine zusätzliche Geometrie, auch nicht an einer Schnittlinie.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Band {
    pub axis: [f32; 2],
    pub span: [f32; 2],
    pub level: [f32; 2],
}
impl Band {
    pub fn size(self) -> [f32; 2] {
        [self.span[1] - self.span[0], self.level[1] - self.level[0]]
    }
    pub fn valid(self) -> bool {
        self.axis
            .into_iter()
            .chain(self.span)
            .chain(self.level)
            .all(|x| x.is_finite() && x.abs() < 1e7)
            && (self.axis[0].hypot(self.axis[1]) - 1.).abs() < 1e-5
            && self.size().into_iter().all(|w| w >= 0.001)
    }
    pub fn within(self, all: Self) -> bool {
        self.valid()
            && self
                .axis
                .iter()
                .zip(all.axis)
                .all(|(a, b)| (*a - b).abs() < 2e-6)
            && [self.span, self.level]
                .into_iter()
                .zip([all.span, all.level])
                .all(|(v, q)| v[0] >= q[0] - EPS && v[1] <= q[1] + EPS)
    }
    fn u(self, p: V) -> f32 {
        p.0 * self.axis[0] + p.1 * self.axis[1]
    }
    pub fn contains(self, p: V) -> bool {
        let u = self.u(p);
        (self.span[0]..=self.span[1]).contains(&u) && (self.level[0]..=self.level[1]).contains(&p.2)
    }
    // Trennachsen des Rechtecks und der drei Dreieckskanten.
    // Eine Berührung am Fensterrahmen ist kein streichbarer Putz.
    fn covers(self, f: &Facet) -> bool {
        let center = [
            (self.span[0] + self.span[1]) * 0.5,
            (self.level[0] + self.level[1]) * 0.5,
        ];
        let [w, h] = self.size().map(|x| x * 0.5);
        let q = [f.origin, f.origin + f.u, f.origin + f.v]
            .map(|p| [self.u(p) - center[0], p.2 - center[1]]);
        for i in 0..5 {
            let [x, y] = match i {
                3 => [1., 0.],
                4 => [0., 1.],
                _ => {
                    let [a, b] = q[i];
                    let [c, d] = q[(i + 1) % 3];
                    let l = (a - c).hypot(b - d);
                    if l < 1e-8 {
                        continue;
                    }
                    [(d - b) / l, (a - c) / l]
                }
            };
            let r = x.abs() * w + y.abs() * h;
            let [a, b, c] = q.map(|[s, t]| x * s + y * t);
            if a.min(b).min(c) >= r - 1e-5 || a.max(b).max(c) <= -r + 1e-5 {
                return false;
            }
        }
        true
    }
}
impl Tree {
    pub fn check_band(&self, field: u32, b: Band) -> R<()> {
        if !b.within(self.region(field)?.all) {
            return Err("Die Teilfläche liegt außerhalb der gewählten Wand.".into());
        }
        if !self
            .triangles
            .iter()
            .any(|f| f.field == field && b.covers(f))
        {
            return Err("Diese Teilfläche enthält keinen Wandputz. Lage oder Maße ändern.".into());
        }
        Ok(())
    }
}
/// Toleranz ausschließlich für die sichtbare Oberfläche im lokalen Bildraum.
const EPS: f32 = 0.00012;
fn overlap(a: &Face, b: &Face) -> bool {
    let normal = a.normal().unit();
    if normal.cross(b.normal().unit()).length() > 0.0002 {
        return false;
    }
    if b.p.iter().any(|v| ((*v - a.p[0]).dot(normal)).abs() > EPS) {
        return false;
    }

    // Trennachsen beider Dreiecke. Bei einer Grenzlage muss sich ein
    // Kantenstück decken. Eine gemeinsame Ecke reicht dafür nicht.
    for (x, y) in [(a, b), (b, a)] {
        for i in 0..3 {
            let origin = x.p[i];
            let edge = x.p[(i + 1) % 3] - origin;
            let length = edge.length();
            if length < 1e-7_f32 {
                continue;
            }
            let tangent = edge / length;
            let mut axis = normal.cross(tangent);
            if axis.dot(x.p[(i + 2) % 3] - origin) < 0. {
                axis = -axis;
            }
            let delta = y.p.map(|p| (p - origin).dot(axis));
            let mx = delta[0].max(delta[1]).max(delta[2]);
            if mx < -EPS {
                return false;
            }
            if mx <= EPS {
                let (mut lo, mut hi) = (length, 0f32);
                for (p, d) in y.p.into_iter().zip(delta) {
                    if d.abs() <= EPS {
                        let k = (p - origin).dot(tangent);
                        lo = lo.min(k);
                        hi = hi.max(k);
                    }
                }
                if hi.min(length) - lo.max(0.) <= EPS {
                    return false;
                }
            }
        }
    }
    true
}
fn root(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        let next = parent[i as usize];
        let p = parent[next as usize];
        parent[i as usize] = p;
        i = p;
    }
    i
}
fn vertical(f: &Face) -> bool {
    f.material == Role::Wall && f.normal().unit().2.abs() < 0.0002
}
impl Tree {
    pub(crate) fn index_fields(&mut self, m: &Model, stop: &AtomicBool) -> R<()> {
        if m.counts[Role::Wall as usize] == 0 {
            return Ok(());
        }
        let mut parent = (0..m.faces.len() as u32).collect::<Vec<_>>();
        let mut visits = 0u64;
        let budget = 2_000_000 + 320 * m.faces.len() as u64;
        for (j, a) in m.faces.iter().enumerate() {
            if j % 1024 == 0 {
                active(stop)?
            }
            if !vertical(a) {
                continue;
            }
            let [p, q, r] = a.p;
            let min = p.min(q).min(r) - V::ONE * EPS;
            let max = p.max(q).max(r) + V::ONE * EPS;
            let mut k = 0;
            while k < self.nodes.len() {
                visits += 1;
                // Bei extrem überlagerten Modellen bleibt der Grundanstrich
                // verfügbar. Keinen teilweise aufgebauten Index herausgeben.
                if visits > budget {
                    return Ok(());
                }
                let node = &self.nodes[k];
                if node.lo.0 > max.0
                    || node.lo.1 > max.1
                    || node.lo.2 > max.2
                    || node.hi.0 < min.0
                    || node.hi.1 < min.1
                    || node.hi.2 < min.2
                {
                    k = node.after as usize;
                    continue;
                }
                for v in &self.triangles[node.first as usize..(node.first + node.count) as usize] {
                    visits += 1;
                    if v.id <= j as u32 || v.role != Role::Wall as u32 {
                        continue;
                    }
                    let b = &m.faces[v.id as usize];
                    if !vertical(b) {
                        continue;
                    }
                    let u = root(&mut parent, j as u32);
                    let w = root(&mut parent, v.id);
                    if u != w && overlap(a, b) {
                        parent[u.max(w) as usize] = u.min(w);
                    }
                }
                k += 1
            }
        }
        for item in &mut self.triangles {
            if vertical(&m.faces[item.id as usize]) {
                item.field = root(&mut parent, item.id) + 1
            }
        }
        Ok(())
    }
    pub fn pick_field(&self, shot: &Shot, x: f32, y: f32) -> R<u32> {
        let f = self
            .front(shot, x, y)
            .ok_or("Direkt auf eine sichtbare Wandfläche klicken.")?;
        if f.field == 0 {
            return Err(if f.role == Role::Wall as u32 {
                "Für diese Fläche ist kein durchgehendes Fassadenfeld verfügbar."
            } else {
                "Wandputz wählen. Dach, Glas und Rahmen bleiben separat."
            }
            .into());
        }
        Ok(f.field)
    }
    pub fn front(&self, shot: &Shot, x: f32, y: f32) -> Option<&Facet> {
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            return None;
        }
        let (o, d) = shot.frame.ray(x, y);
        let mut limit = 2e6;
        if shot.params.style[0] != 0 && d.2.abs() > 1e-6 {
            let depth = (shot.recipe.grade - o.2) / d.2;
            if depth > 0. {
                let v = o + d * depth;
                let [x0, y0, x1, y1] = shot.params.well;
                if !(v.0 > x0 && v.0 < x1 && v.1 > y0 && v.1 < y1) {
                    limit = depth
                }
            }
        }
        self.hit(o, d, limit, false, false).map(|(_, f)| f)
    }
    pub fn region(&self, field: u32) -> R<Region> {
        let mut best = 0.;
        let mut axis = [1., 0.];
        let mut count = 0;
        let mut min = V::ONE * f32::MAX;
        let mut max = -min;
        if field == 0 {
            return Err("Keine Fläche gewählt.".into());
        }
        for f in self.triangles.iter().filter(|v| v.field == field) {
            // Die größte Fläche bestimmt die Richtung robust auch an
            // sehr kleinen Anschlüssen und unabhängig von der BVH-Reihenfolge.
            let n = f.u.cross(f.v);
            let w = n.0.hypot(n.1);
            if w > best {
                let [x, y] = [n.1 / w, -n.0 / w];
                let dir = if x.abs() >= y.abs() {
                    x.signum()
                } else {
                    y.signum()
                };
                axis = [x * dir, y * dir];
                best = w
            }
            for q in [f.origin, f.origin + f.u, f.origin + f.v] {
                min = min.min(q);
                max = max.max(q)
            }
            count += 1
        }
        if count == 0 {
            return Err("Die gewählte Fläche fehlt.".into());
        }
        let s = [axis[0] * min.0, axis[0] * max.0];
        let t = [axis[1] * min.1, axis[1] * max.1];
        let all = Band {
            axis,
            span: [
                s[0].min(s[1]) + t[0].min(t[1]),
                s[0].max(s[1]) + t[0].max(t[1]),
            ],
            level: [min.2, max.2],
        };
        Ok(Region {
            field,
            min,
            max,
            count,
            all,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub field: u32,
    pub min: V,
    pub max: V,
    pub count: usize,
    pub all: Band,
}
impl Region {
    pub fn span(self) -> [f32; 2] {
        let V(x, y, z) = self.max - self.min;
        [x.hypot(y), z]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    fn wall(m: &mut Model, x: f32, end: f32, y: f32, z: f32, h: f32, k: u32) {
        m.quad(
            [V(x, y, z), V(end, y, z), V(end, y, h), V(x, y, h)],
            Role::Wall,
            k,
        )
        .unwrap()
    }
    fn forest(m: &Model) -> Tree {
        Tree::build(m, &AtomicBool::new(false)).unwrap()
    }
    fn group(t: &Tree, i: u32) -> u32 {
        t.triangles.iter().find(|f| f.id == i).unwrap().field
    }
    #[test]
    fn fenster_sturz_und_teilkanten_gehoeren_zusammen() {
        let mut m = Model::default();
        wall(&mut m, 0., 1., 0., 0., 3., 1);
        wall(&mut m, 3., 4., 0., 0., 3., 2);
        wall(&mut m, 1., 3., 0., 0., 0.9, 3);
        wall(&mut m, 1., 3., 0., 2.2, 3., 3);
        wall(&mut m, 0., 4., 0., 3., 6., 4);
        m.push([V(0., 0., 6.), V(4., 0., 6.), V(2., 0., 8.)], Role::Wall, 0)
            .unwrap();
        m.quad(
            [
                V(1., 0., 0.9),
                V(3., 0., 0.9),
                V(3., 0., 2.2),
                V(1., 0., 2.2),
            ],
            Role::Glass,
            5,
        )
        .unwrap();
        wall(&mut m, 4., 5., 0., 6., 8., 2); // nur ein Punkt
        wall(&mut m, 4., 6., -0.002, 0., 3., 2); // Parallelversatz
        wall(&mut m, 4.001, 5., 0., 1., 4., 2); // Luftfuge
        m.quad(
            [V(4., 0., 0.), V(4., 2., 0.), V(4., 2., 3.), V(4., 0., 3.)],
            Role::Wall,
            2,
        )
        .unwrap();
        let tree = forest(&m);
        for id in 0..11 {
            assert_eq!(group(&tree, id), 1, "Dreieck {id}")
        }
        for id in 11..13 {
            assert_eq!(group(&tree, id), 0)
        }
        for id in (13..21).step_by(2) {
            assert_eq!(group(&tree, id), id + 1);
            assert_eq!(group(&tree, id + 1), id + 1)
        }
        assert_eq!(tree.region(1).unwrap().span(), [4., 8.]);
        assert_eq!(tree.region(1).unwrap().count, 11);
    }
    #[test]
    fn schraege_aufteilung_und_unabhaengige_sichtrollen() {
        let mut m = Model::default();
        let point = |x: f32, z: f32| V(3.2 + 0.8137 * x, 7.2 - 0.581 * x, z);
        for i in 0..25 {
            let x = i as f32 * 0.24;
            let y = x + 0.24;
            m.quad(
                [point(x, 0.), point(x, 2.), point(y, 2.), point(y, 0.)],
                Role::Wall,
                i + 1,
            )
            .unwrap();
        }
        let tree = forest(&m);
        assert!(tree.triangles.iter().all(|q| q.field == 1));
        assert_eq!(m.faces.last().unwrap().object, 25);
    }
    #[test]
    fn gezielter_anstrich_nur_im_sichtfeld_nach_rezept_und_ruecknahme() {
        let mut m = Model::default();
        wall(&mut m, 0., 1., 0., 0., 3., 12);
        wall(&mut m, 1., 3., 0., 0., 3., 13);
        wall(&mut m, 3.8, 6., 0., 0., 3., 14);
        let tree = forest(&m);
        let mut r = Recipe::default();
        r.camera.yaw = 0.;
        r.paint.site = licht::Site::None;
        let hash = m.hash();
        let execute = |recipe| {
            let shot = Shot::new(&m, recipe, 320, Quality::Motion).unwrap();
            let raster = shot
                .render(&tree, 2, &AtomicBool::new(false), &AtomicU32::new(0))
                .unwrap();
            (shot, raster)
        };
        let (a, first) = execute(r);
        for (x, id) in [(0.8, 1), (2.3, 1), (4.5, 5)] {
            let [u, v, _] = a.frame.project(V(x, 0., 1.5)).unwrap();
            assert_eq!(tree.pick_field(&a, u, v).unwrap(), id)
        }
        let [u, v, _] = a.frame.project(V(3.5, 0., 1.4)).unwrap();
        assert!(tree.pick_field(&a, u, v).is_err());
        r.paint.surfaces.assign(1, Some(Plaster::Wood)).unwrap();
        let saved = serde_json::to_string(&r).unwrap();
        let (b, second) = execute(serde_json::from_str(&saved).unwrap());
        assert_eq!(a.frame, b.frame);
        assert_eq!(m.hash(), hash);
        let mut changes = 0;
        for (n, (old, new)) in first
            .rgba
            .chunks_exact(4)
            .zip(second.rgba.chunks_exact(4))
            .enumerate()
        {
            if old != new {
                let u = (n as u32 % first.w) as f32 + 0.5;
                let v = (n as u32 / first.w) as f32 + 0.5;
                assert_eq!(
                    tree.pick_field(&b, u / first.w as f32, v / first.h as f32)
                        .unwrap(),
                    1
                );
                changes += 1;
            }
        }
        assert!(changes > 500);
        r.paint.surfaces.assign(1, None).unwrap();
        assert_eq!(execute(r).1.rgba, first.rgba);
        assert!(!serde_json::to_string(&r).unwrap().contains("surfaces"));
        r.paint.surfaces.assign(2, Some(Plaster::Wood)).unwrap();
        assert!(r.paint.surfaces.verify(&tree).is_err());
    }
    #[test]
    fn bildkarte_ohne_doppelte_oder_verwaiste_zuordnung() {
        let mut a = Finishes::default();
        assert!(a.assign(0, Some(Plaster::Wood)).is_err());
        let s = r#"[{"field":2,"material":"wood"},{"field":2,"material":"chalk"}]"#;
        assert!(serde_json::from_str::<Finishes>(s).is_err());
        for i in (0..MAX).rev() {
            a.assign(i as u32 + 1, Some(Plaster::Sage)).unwrap()
        }
        let saved = a;
        assert!(a.assign(77, Some(Plaster::Wood)).is_err());
        assert_eq!(a, saved);
        a.assign(6, None).unwrap();
        a.assign(5, Some(Plaster::Cement)).unwrap();
        assert_eq!(a.get(6), None);
        assert_eq!(a.get(5), Some(Plaster::Cement));
        assert!(a
            .iter()
            .zip(a.iter().skip(1))
            .all(|(p, q)| p.field < q.field));
    }

    #[test]
    fn teilflaeche_ueber_wandgrenze_mit_fensterloch() {
        let mut m = Model::default();
        for (i, (a, b, c, d)) in [
            (0., 1., 0., 3.),
            (1., 3., 2., 3.),
            (3., 4., 0., 3.),
            (1., 3., 0., 1.),
        ]
        .into_iter()
        .enumerate()
        {
            wall(&mut m, a, b, 0., c, d, i as u32 + 1);
        }
        let t = forest(&m);
        let all = t.region(1).unwrap().all;
        assert_eq!(all.axis, [1., 0.]);
        assert_eq!(all.span, [0., 4.]);
        assert_eq!(all.level, [0., 3.]);
        let cut = Band {
            span: [0.5, 2.4],
            level: [0.5, 2.5],
            ..all
        };
        t.check_band(1, cut).unwrap();
        for b in [
            Band {
                span: [1., 3.],
                level: [1., 2.],
                ..all
            },
            Band {
                span: [0., 4.01],
                ..all
            },
            Band {
                axis: [0., 1.],
                ..all
            },
            Band {
                axis: [1., 1.],
                ..all
            },
            Band {
                level: [2., 2.],
                ..all
            },
            Band {
                level: [f32::NAN, 0.5],
                ..all
            },
        ] {
            assert!(t.check_band(1, b).is_err())
        }
        let mut r = Recipe::default();
        r.camera.yaw = 0.;
        r.paint.site = licht::Site::None;
        let run = |r| {
            let s = Shot::new(&m, r, 320, Quality::Motion).unwrap();
            let pix = s
                .render(&t, 2, &AtomicBool::new(false), &AtomicU32::new(0))
                .unwrap();
            (s, pix)
        };
        let (a, first) = run(r);
        r.paint
            .surfaces
            .assign_clipped(1, Some(Plaster::Wood), Some(cut))
            .unwrap();
        let data = serde_json::to_string(&r).unwrap();
        let copy: Recipe = serde_json::from_str(&data).unwrap();
        assert_eq!(copy, r);
        let (b, second) = run(copy);
        assert_eq!(a.frame, b.frame);
        let mut changed = 0;
        let mut clean = 0;
        for (n, (old, new)) in first
            .rgba
            .chunks_exact(4)
            .zip(second.rgba.chunks_exact(4))
            .enumerate()
        {
            let u = ((n as u32 % first.w) as f32 + 0.5) / first.w as f32;
            let v = ((n as u32 / first.w) as f32 + 0.5) / first.h as f32;
            let (o, d) = b.frame.ray(u, v);
            let take = t
                .front(&b, u, v)
                .is_some_and(|_| cut.contains(o - d * (o.1 / d.1)));
            if old != new {
                assert!(take);
                changed += 1
            } else if !take {
                clean += 1
            }
        }
        assert!(changed > 500 && clean > 12000);
        r.paint.surfaces.assign(1, Some(Plaster::Clay)).unwrap();
        assert_eq!(r.paint.surfaces.band(1), None);
    }
    #[test]
    fn gedrehte_flaeche_horizontale_masse_in_metern() {
        for dx in [-0.8f32, 0.8, -0.6, 0.6, 0.] {
            let dy = (1. - dx * dx).sqrt();
            let at = |s: f32, z| V(31. + s * dx, -22. + s * dy, z);
            let mut m = Model::default();
            m.quad(
                [at(0., -1.), at(0., 5.), at(12., 5.), at(12., -1.)],
                Role::Wall,
                1,
            )
            .unwrap();
            let t = forest(&m);
            let all = t.region(1).unwrap().all;
            assert!((all.size()[0] - 12.).abs() < 1e-4);
            let b = Band {
                span: [all.span[0] + 2., all.span[0] + 10.],
                ..all
            };
            t.check_band(1, b).unwrap();
            assert!(b.contains(at(4., 1.9)));
            assert!(!b.contains(at(10.2, 0.)));
        }
    }
}
