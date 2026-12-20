use super::*;
/// Teilstrecke mit konstanter Sohlenhöhe. Die Trennebene dient nur der
/// Mengenermittlung und dem Schnitt. Im Dreiecksmodell ist sie nicht enthalten.
#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub start: f64,
    pub end: f64,
    pub footprint: [Pt; 4],
    pub depth: f64,
}
impl Footing {
    pub fn length(&self) -> f64 {
        self.a.dist(self.b)
    }
    pub fn center(&self) -> Pt {
        (self.a + self.b) * 0.5
    }
    pub fn tangent(&self) -> Pt {
        let d = self.length();
        if d > EPS {
            (self.b - self.a) * d.recip()
        } else {
            Pt::new(1., 0.)
        }
    }
    pub fn oriented(&mut self, c: Pt, length: f64, radians: f64) {
        let e = Pt::new(radians.cos(), radians.sin()) * (0.5 * length);
        self.a = c - e;
        self.b = c + e;
    }
    pub fn lowest(&self) -> f64 {
        self.steps.iter().fold(self.depth, |h, s| h.max(s.depth))
    }
    /// Die OK des Fundaments folgt dem Geschoss bzw. der Unterseite der Platte.
    pub fn top(&self, b: &Book) -> R<f64> {
        Ok(self.base.resolve(b)?.z - self.drop)
    }
    fn rect(&self, start: f64, end: f64) -> [Pt; 4] {
        let u = self.tangent();
        let k = normal(u) * (self.width * 0.5);
        let a = self.a + u * start;
        let b = self.a + u * end;
        [a - k, b - k, b + k, a + k]
    }
    pub fn footprint(&self) -> [Pt; 4] {
        self.rect(0., self.length())
    }
    pub fn parts(&self) -> Vec<Part> {
        let mut pieces = Vec::with_capacity(self.steps.len() + 1);
        let (mut start, mut depth) = (0., self.depth);
        for s in &self.steps {
            pieces.push(Part {
                start,
                end: s.at,
                depth,
                footprint: self.rect(start, s.at),
            });
            start = s.at;
            depth = s.depth;
        }
        let end = self.length();
        pieces.push(Part {
            start,
            end,
            depth,
            footprint: self.rect(start, end),
        });
        pieces
    }
    pub(super) fn profile(&self) -> Vec<Pt> {
        let mut ring = vec![Pt::new(0., 0.), Pt::new(0., -self.depth)];
        let mut depth = self.depth;
        for s in &self.steps {
            ring.push(Pt::new(s.at, -depth));
            ring.push(Pt::new(s.at, -s.depth));
            depth = s.depth;
        }
        ring.push(Pt::new(self.length(), -depth));
        ring.push(Pt::new(self.length(), 0.));
        ring
    }
    pub fn volume(&self) -> f64 {
        self.parts()
            .iter()
            .map(|p| (p.end - p.start) * p.depth)
            .sum::<f64>()
            * self.width
    }
    pub fn mesh(&self, z: f64) -> Vec<Face> {
        let profile = self.profile();
        let u = self.tangent();
        let v = normal(u) * (self.width * 0.5);
        let side = |p: Pt, k: f64| (self.a + u * p.x + v * k, z + p.y);
        let mut faces = Vec::with_capacity(4 * profile.len() - 4);
        let mut push = |points| {
            faces.push(Face {
                points,
                color: [125, 151, 167],
            })
        };
        for [a, b, c] in platte::dreiecke(&profile) {
            push([side(a, -1.), side(b, -1.), side(c, -1.)]);
            push([side(a, 1.), side(c, 1.), side(b, 1.)]);
        }
        for (&a, &b) in profile.iter().zip(profile.iter().cycle().skip(1)) {
            let p = side(a, -1.);
            let q = side(a, 1.);
            let r = side(b, 1.);
            let s = side(b, -1.);
            push([p, q, r]);
            push([p, r, s]);
        }
        faces
    }
    pub fn spans(&self, top: f64, a: Pt, b: Pt) -> Vec<Span> {
        let mut output: Vec<Span> = vec![];
        for part in self.parts() {
            for (x0, x1) in platte::strecken(&part.footprint, a, b) {
                // Die Schnittebene kann genau auf einer Stufengrenze liegen.
                // In diesem Fall wird die tiefere der beiden Sohlen sichtbar.
                if let Some(q) = output.last_mut() {
                    if (q.x0 - x0).abs() < EPS && (q.x1 - x1).abs() < EPS {
                        q.depth = q.depth.max(part.depth);
                        continue;
                    }
                }
                output.push(Span {
                    x0,
                    x1,
                    z0: top,
                    z1: top,
                    depth: part.depth,
                    base: None,
                    wall: false,
                    kind: Kind::Slab,
                });
            }
        }
        output.sort_by(|x, y| x.x0.total_cmp(&y.x0));
        output
    }
}
/// Separierende Achsen in verschobenen Koordinaten. Gemeinsame Flächen,
/// Kanten und Eckpunkte haben kein gemeinsames Volumen.
fn overlap(a: &[Pt], b: &[Pt]) -> bool {
    let base = a[0];
    for points in [a, b] {
        for (&p, &q) in points.iter().zip(points.iter().cycle().skip(1)) {
            let length = p.dist(q);
            if length < EPS {
                continue;
            }
            let n = normal((q - p) * length.recip());
            let bounds = |arr: &[Pt]| {
                arr.iter()
                    .map(|x| dot(*x - base, n))
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(u, v), x| {
                        (u.min(x), v.max(x))
                    })
            };
            let (lo0, hi0) = bounds(a);
            let (lo1, hi1) = bounds(b);
            if hi0.min(hi1) <= lo0.max(lo1) + EPS {
                return false;
            }
        }
    }
    true
}
struct Block {
    ident: usize,
    outline: Vec<Pt>,
    min: [f64; 3],
    max: [f64; 3],
}
impl Block {
    fn new(index: usize, ring: &[Pt], bottom: f64, top: f64) -> Self {
        let mut min = [f64::INFINITY, f64::INFINITY, bottom];
        let mut max = [f64::NEG_INFINITY, f64::NEG_INFINITY, top];
        for p in ring {
            min[0] = min[0].min(p.x);
            min[1] = min[1].min(p.y);
            max[0] = max[0].max(p.x);
            max[1] = max[1].max(p.y);
        }
        Self {
            ident: index,
            outline: ring.to_vec(),
            min,
            max,
        }
    }
}
impl Set {
    pub fn mesh(&self, b: &Book, explode: f64) -> Vec<Face> {
        let mut out = vec![];
        for f in &self.items {
            if let Ok(q) = f.base.resolve(b) {
                out.extend(f.mesh(q.z - f.drop + explode * q.level as f64));
            }
        }
        out
    }
    pub fn spans(&self, b: &Book, a: Pt, end: Pt) -> Vec<Span> {
        let mut out = vec![];
        for f in &self.items {
            if let Ok(z) = f.top(b) {
                out.extend(f.spans(z, a, end))
            }
        }
        out
    }
    pub(super) fn collisions(&self, b: &Book) -> R<()> {
        if self.items.is_empty() {
            return Ok(());
        }
        let mut boxes = vec![];
        let mut names: Vec<_> = self.items.iter().map(|q| q.label.clone()).collect();
        let mut bounds = BTreeMap::new();
        for (i, f) in self.items.iter().enumerate() {
            let z = if let Some(z) = bounds.get(&f.base) {
                *z
            } else {
                let z = f.base.resolve(b)?.z;
                bounds.insert(f.base.clone(), z);
                z
            } - f.drop;
            for part in f.parts() {
                boxes.push(Block::new(i, &part.footprint, z - part.depth, z))
            }
        }
        if boxes.len() > 8192 {
            return Err("Zu viele Stufen im Gründungsplan.".into());
        }
        let indices = self.items.len();
        let mut plate = |name: String, top: f64, depth: f64, tris: Vec<[Pt; 3]>| {
            let index = names.len();
            names.push(name);
            for t in tris {
                boxes.push(Block::new(index, &t, top - depth, top));
            }
        };
        // Öffnungen und Treppenlöcher bleiben aus der Kollisionsfläche heraus.
        if let Some(h) = &b.house {
            for (i, l) in h.levels.iter().enumerate() {
                let p = &l.plate;
                let cut = i.checked_sub(1).and_then(|n| h.stair(n)).map(|s| s.hole());
                let tris = if let Some((lo, hi)) = cut {
                    platte::mit_loch(&p.outline, lo, hi)
                } else {
                    platte::dreiecke(&p.outline)
                };
                plate(
                    format!("Platte {}", b.level_name(i)),
                    h.z(i),
                    p.depth(),
                    tris,
                );
            }
        }
        for v in b.volumes.bodies.iter().filter(|v| v.kind != Kind::Roof) {
            plate(v.label.clone(), v.z(b), v.depth, v.triangles())
        }
        boxes.sort_by(|a, b| a.min[0].total_cmp(&b.min[0]));
        let mut attempts = 0u32;
        for (i, q) in boxes.iter().enumerate() {
            for r in &boxes[i + 1..] {
                if r.min[0] >= q.max[0] - EPS {
                    break;
                }
                if q.ident == r.ident || q.ident.min(r.ident) >= indices {
                    continue;
                }
                if (1..3).any(|k| q.max[k].min(r.max[k]) <= q.min[k].max(r.min[k]) + EPS) {
                    continue;
                }
                attempts += 1;
                if attempts > 2_000_000 {
                    return Err(
                        "Die Gründung ist für diese Kollisionsprüfung zu umfangreich.".into(),
                    );
                }
                if overlap(&q.outline, &r.outline) {
                    let range = format!(
                        "{:+.3} und {:+.3} m",
                        q.min[2].max(r.min[2]),
                        q.max[2].min(r.max[2])
                    )
                    .replace('.', ",");
                    return Err(format!("{} und {} überschneiden sich zwischen {range}. Enden, Breite oder Höhenlage anpassen.",names[q.ident],names[r.ident]));
                }
            }
        }
        Ok(())
    }
}
pub(super) fn new_plates(b: &Book, fresh: &[Body]) -> R<()> {
    for plate in fresh {
        let z = plate.z(b);
        let mesh = plate.triangles();
        let hit = |top: f64, thick: f64, tris: &[[Pt; 3]]| {
            z.min(top) > (z - plate.depth).max(top - thick) + EPS
                && mesh.iter().any(|a| tris.iter().any(|r| overlap(a, r)))
        };
        if let Some(h) = &b.house {
            for (i, l) in h.levels.iter().enumerate() {
                let p = &l.plate;
                let top = h.z(i);
                if z.min(top) <= (z - plate.depth).max(top - p.depth()) + EPS {
                    continue;
                }
                let cut = i.checked_sub(1).and_then(|n| h.stair(n)).map(|s| s.hole());
                let tris = if let Some((lo, hi)) = cut {
                    platte::mit_loch(&p.outline, lo, hi)
                } else {
                    platte::dreiecke(&p.outline)
                };
                if hit(top, p.depth(), &tris) {
                    return Err(format!("{} überschneidet die Platte im {}. Die vorhandene Platte als Bezug wählen oder die Kontur anpassen.",plate.label,b.level_name(i)));
                }
            }
        }
        for item in &b.volumes.bodies {
            if item.id != plate.id
                && item.kind != Kind::Roof
                && hit(item.z(b), item.depth, &item.triangles())
            {
                return Err(format!("{} überschneidet {}. Die vorhandene Platte als Bezug verwenden oder die Kontur ändern.",plate.label,item.label));
            }
        }
    }
    Ok(())
}
