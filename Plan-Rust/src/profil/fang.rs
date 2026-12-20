//! Fangpunkte auf den tatsächlichen Kanten und auf den lokalen Hilfsachsen.
//! Der unbewegte Grundriss bekommt pro Profilbearbeitung einen Boxenbaum.
//! Alle Abstände und geometrischen Entscheidungen bleiben in Metern.
use super::*;
use crate::kern::{Doc, Kind};
use geometriekern::konstruktion::Frame;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Reference {
    Sketch,
    Plan(u32),
    Drawing(u32),
    Axis,
    Cursor,
}
#[derive(Clone, Copy)]
enum Shape {
    Point(Point),
    Line(Point, Point),
    Other(Curve),
}
#[derive(Clone, Copy)]
struct Target {
    bbox: Bounds,
    source: Reference,
    kind: Shape,
}
impl Target {
    fn make(source: Reference, c: Curve) -> Self {
        let mut b = c.bounds();
        if let Some(d) = c.circle() {
            b.add(d.center)
        }
        Self {
            bbox: b,
            source,
            kind: Shape::Other(c),
        }
    }
    fn raw(self) -> Option<Curve> {
        match self.kind {
            Shape::Line(a, b) => Curve::new(a, Edge::line(b)).ok(),
            Shape::Other(c) => Some(c),
            _ => None,
        }
    }
}
struct Block {
    bounds: Bounds,
    start: usize,
    len: usize,
    right: usize,
}
#[derive(Default)]
pub(super) struct Background {
    entries: Vec<Target>,
    blocks: Vec<Block>,
}
fn walk(g: &Profile, mut take: impl FnMut(Curve)) {
    for r in g.rings() {
        for n in 0..r.edges.len() {
            if let Ok(c) = r.curve(n) {
                take(c)
            }
        }
    }
}
impl Background {
    pub fn build(doc: &Doc, drawings: &Registry, floor: &str, avoid: Option<&str>) -> Self {
        let mut bg = Self::default();
        bg.entries.reserve(doc.items.len());
        for i in &doc.items {
            let a = p(i.a.x, i.a.y);
            let b = p(i.b.x, i.b.y);
            if !a.valid() || !b.valid() {
                continue;
            }
            let source = Reference::Plan(i.id);
            if i.kind == Kind::Circle {
                if let Ok(path) = Path::circle(a, a.dist(b)) {
                    for k in 0..2 {
                        if let Ok(c) = path.curve(k) {
                            bg.entries.push(Target::make(source, c))
                        }
                    }
                }
                bg.entries.push(Target {
                    bbox: Bounds::new(b),
                    source,
                    kind: Shape::Point(b),
                });
            } else if matches!(i.kind, Kind::Light | Kind::Air) || a.dist(b) < geometriekern::GAP {
                bg.entries.push(Target {
                    bbox: Bounds::new(a),
                    source,
                    kind: Shape::Point(a),
                })
            } else {
                let mut bbox = Bounds::new(a);
                bbox.add(b);
                bg.entries.push(Target {
                    bbox,
                    source,
                    kind: Shape::Line(a, b),
                })
            }
        }
        for (index, (key, d)) in drawings.0.iter().enumerate() {
            if Some(key.as_str()) == avoid || d.floor != floor {
                continue;
            }
            walk(&d.shape, |c| {
                bg.entries
                    .push(Target::make(Reference::Drawing(index as u32 + 1), c))
            })
        }
        if !bg.entries.is_empty() {
            bg.divide(0, bg.entries.len());
        }
        bg
    }
    fn divide(&mut self, start: usize, len: usize) -> usize {
        let range = &mut self.entries[start..start + len];
        let mut b = range[0].bbox;
        for e in &range[1..] {
            b.add(e.bbox.lo);
            b.add(e.bbox.hi)
        }
        let id = self.blocks.len();
        self.blocks.push(Block {
            bounds: b,
            start,
            len,
            right: 0,
        });
        if len > 12 {
            let x = b.size().x >= b.size().y;
            let half = len / 2;
            let key = |v: &Target| {
                let m = v.bbox.middle();
                if x {
                    m.x
                } else {
                    m.y
                }
            };
            range.select_nth_unstable_by(half, |a, b| {
                key(a).total_cmp(&key(b)).then(a.source.cmp(&b.source))
            });
            self.divide(start, half);
            let right = self.divide(start + half, len - half);
            self.blocks[id].right = right;
        }
        id
    }
    fn find(&self, i: usize, r: Bounds, visit: &mut impl FnMut(Target)) {
        let Some(block) = self.blocks.get(i) else {
            return;
        };
        if !r.overlaps(block.bounds) {
            return;
        }
        if block.right == 0 {
            for e in &self.entries[block.start..block.start + block.len] {
                if r.overlaps(e.bbox) {
                    visit(*e)
                }
            }
        } else {
            self.find(i + 1, r, visit);
            self.find(block.right, r, visit)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Feature {
    Close,
    Reference,
    End,
    Center,
    Intersection,
    Mid,
    Foot,
    Along,
    Guide,
    OnEdge,
    Grid,
    Free,
}
impl Feature {
    pub fn label(self) -> &'static str {
        match self {
            Self::Close => "Schließen",
            Self::Reference => "Bezug",
            Self::End => "Endpunkt",
            Self::Center => "Mittelpunkt",
            Self::Intersection => "Kreuzung",
            Self::Mid => "Halbpunkt",
            Self::Foot => "Lotfuß",
            Self::Along => "Achse × Kante",
            Self::Guide => "Achse",
            Self::OnEdge => "Kante",
            Self::Grid => "Raster",
            Self::Free => "Frei",
        }
    }
    fn rank(self) -> u8 {
        match self {
            Self::Close => 0,
            Self::Reference
            | Self::End
            | Self::Center
            | Self::Intersection
            | Self::Mid
            | Self::Foot
            | Self::Along => 1,
            Self::Guide => 2,
            Self::OnEdge => 3,
            Self::Grid | Self::Free => 4,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Choice {
    pub at: Point,
    pub feature: Feature,
    pub tangent: Option<Point>,
    src: Reference,
    dist: f64,
}
impl Choice {
    pub fn message(self) -> String {
        let feature = self.feature.label();
        match self.src {
            Reference::Plan(i) => format!("{feature} #{i}"),
            Reference::Drawing(i) => format!("{feature} · Profil {i}"),
            _ => feature.into(),
        }
    }
    fn cmp(&self, b: &Self) -> Ordering {
        self.feature
            .rank()
            .cmp(&b.feature.rank())
            .then(self.dist.total_cmp(&b.dist))
            .then(self.feature.cmp(&b.feature))
            .then(self.src.cmp(&b.src))
            .then(self.at.x.total_cmp(&b.at.x))
            .then(self.at.y.total_cmp(&b.at.y))
    }
}
pub(super) fn end(sk: &skizze::Sketch) -> Option<Point> {
    sk.pending
        .last()
        .copied()
        .or_else(|| sk.current().map(Path::end))
}
pub(super) fn base(sk: &skizze::Sketch, pin: Option<Frame>) -> Frame {
    let origin = pin
        .map(Frame::origin)
        .or_else(|| end(sk))
        .unwrap_or_default();
    let axis = pin.map(Frame::axis).unwrap_or(p(1., 0.));
    Frame::new(origin, axis).unwrap()
}
#[derive(Clone, Copy)]
pub(super) struct Query {
    pub at: Point,
    pub scale: f64,
    pub snap: bool,
    pub grid: f64,
    pub shift: bool,
    pub detach: bool,
    pub pin: Option<Frame>,
}
pub(super) struct Picks {
    pub choices: Vec<Choice>,
    pub visits: usize,
    pub partial: bool,
    pub locked: Option<Frame>,
}
impl Query {
    pub fn hits(self, sk: &skizze::Sketch, bg: Option<&Background>) -> Picks {
        let axis = base(sk, self.pin);
        let start = (!self.detach).then(|| end(sk)).flatten();
        let pivot = self.pin.map(Frame::origin).or(start);
        let lock = if self.shift && pivot.is_some() {
            let delta = axis.parameters(self.at);
            Some(if delta.x.abs() >= delta.y.abs() {
                axis
            } else {
                axis.orthogonal()
            })
        } else {
            None
        };
        let q = lock.map(|l| l.project(self.at)).unwrap_or(self.at);
        let tol = 9. / self.scale;
        let mut hits = Vec::with_capacity(16);
        let mut visits = 0usize;
        let mut partial = false;
        let mut add = |at: Point, feature: Feature, src: Reference, tangent: Option<Point>| {
            if !at.valid() {
                return;
            }
            let dist = q.dist(at);
            if dist
                > if feature == Feature::Close {
                    12. / self.scale
                } else {
                    tol
                }
                || lock.is_some_and(|a| a.project(at).dist(at) > 1e-8)
            {
                return;
            }
            let t = Choice {
                at,
                feature,
                tangent,
                src,
                dist,
            };
            if hits.len() >= 160 {
                // Immer auch späte, nähere Kandidaten zulassen.
                hits.select_nth_unstable_by(64, Choice::cmp);
                hits.truncate(64)
            }
            hits.push(t)
        };
        if self.snap {
            if !self.detach {
                if let Some(r) = sk.current() {
                    if !r.edges.is_empty()
                        && !r.closed()
                        && sk.pending.is_empty()
                        && sk.tool == skizze::Tool::Line
                    {
                        add(r.start, Feature::Close, Reference::Sketch, None)
                    }
                    add(r.start, Feature::End, Reference::Sketch, None)
                }
            }
            if self.pin.is_some() {
                add(
                    axis.origin(),
                    Feature::Reference,
                    Reference::Axis,
                    Some(axis.axis()),
                );
                for l in [axis, axis.orthogonal()] {
                    let foot = l.project(q);
                    add(foot, Feature::Guide, Reference::Axis, Some(l.axis()))
                }
            }
            let query = Bounds::new(q).pad(tol);
            let mut curves: Vec<(f64, Reference, Curve)> = vec![];
            let mut test = |e: Target| {
                visits += 1;
                let src = e.source;
                if let Shape::Point(pt) = e.kind {
                    add(pt, Feature::End, src, None);
                    return;
                }
                let Some(c) = e.raw() else { return };
                if let Some(arc) = c.circle() {
                    add(arc.center, Feature::Center, src, None)
                }
                if !c.bounds().overlaps(query) {
                    return;
                }
                let h = c.nearest(q);
                if h.distance > tol {
                    return;
                }
                let dir = c.derivative(h.parameter).unit();
                for t in [0., 1.] {
                    add(c.at(t), Feature::End, src, c.derivative(t).unit())
                }
                add(c.at(0.5), Feature::Mid, src, c.derivative(0.5).unit());
                if let Some(from) = pivot {
                    let proj = c.nearest(from);
                    if proj.distance >= geometriekern::GAP
                        && proj.parameter > 1e-9
                        && proj.parameter < 1. - 1e-9
                    {
                        add(
                            proj.point,
                            Feature::Foot,
                            src,
                            c.derivative(proj.parameter).unit(),
                        )
                    }
                }
                add(h.point, Feature::OnEdge, src, dir);
                curves.push((h.distance, src, c))
            };
            if !self.detach {
                if let Some(g) = &sk.geom {
                    walk(g, |c| {
                        let e = Target::make(Reference::Sketch, c);
                        if query.overlaps(e.bbox) {
                            test(e)
                        }
                    })
                }
            }
            if let Some(scene) = bg {
                scene.find(0, query, &mut test)
            }
            let by = |a: &(f64, Reference, Curve), b: &(f64, Reference, Curve)| {
                a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
            };
            if curves.len() > 16 {
                partial = true;
                curves.select_nth_unstable_by(16, by);
                curves.truncate(16)
            }
            curves.sort_by(by);
            for (i, &(_, src, c)) in curves.iter().enumerate() {
                let mut line = |l: Frame| {
                    if l.project(q).dist(q) <= tol {
                        for hit in c.on_axis(l) {
                            add(
                                hit,
                                Feature::Along,
                                src,
                                c.derivative(c.nearest(hit).parameter).unit(),
                            )
                        }
                    }
                };
                if let Some(l) = lock {
                    line(l)
                } else if self.pin.is_some() {
                    line(axis);
                    line(axis.orthogonal())
                }
                for &(_, _, b) in &curves[..i] {
                    if b == c {
                        continue;
                    }
                    match c.intersections(b) {
                        Ok(list) => {
                            for at in list {
                                add(
                                    at,
                                    Feature::Intersection,
                                    src,
                                    c.derivative(c.nearest(at).parameter).unit(),
                                )
                            }
                        }
                        Err(_) => partial = true,
                    }
                }
            }
        }
        let (target, feature) = if lock.is_some() {
            (q, Feature::Guide)
        } else if self.snap && self.grid > 0. {
            let g = self.grid;
            (
                p((q.x / g).round() * g, (q.y / g).round() * g),
                Feature::Grid,
            )
        } else {
            (q, Feature::Free)
        };
        hits.push(Choice {
            at: target,
            feature,
            tangent: lock.map(Frame::axis),
            src: Reference::Cursor,
            dist: q.dist(target),
        });
        hits.sort_by(Choice::cmp);
        let mut choices = Vec::<Choice>::with_capacity(12);
        for h in hits {
            if let Some(a) = choices.iter_mut().find(|j| j.at.dist(h.at) < 1e-8) {
                if a.tangent.is_none() {
                    a.tangent = h.tangent
                }
            } else if choices.len() < 12 {
                choices.push(h)
            } else {
                partial = true
            }
        }
        Picks {
            choices,
            visits,
            partial,
            locked: lock,
        }
    }
}
