//! Geschlossene Wandzüge in einer Ebene. Türen und Fenster unterbrechen die
//! Wandachse nicht. Die Flächen sind geometrische Entwurfswerte.
use crate::kern::{Doc, Item, Kind, Pt};
use std::collections::{BTreeMap, HashMap};

mod form; // BIM-48
mod index;
pub(crate) use form::{aussenflucht, im_modell, vor_oeffnung};
use index::{Bounds, Index};

const EPS: f64 = 1e-6; // Meter. Nur numerisches Rauschen ausgleichen.
                       // Dieselbe Größenordnung wie die maximale Objektzahl einer Zeichnung in kern.rs.
const MAX_WALLS: usize = 20_000;
// Lange Achsen können auch bei kleiner Eingabe quadratisch viele Schnitte erzeugen.
// Grenzen gelten für den gesamten Graphen, nie für einzelne Räume eines Rasters.
const MAX_EDGES: usize = 100_000;
const MAX_CUTS: usize = 4 * MAX_EDGES;
const INDEX_BUDGET: usize = 8_000_000;
const POLYGON_BUDGET: usize = 32_000_000;

#[derive(Clone, Debug)]
pub struct Raum {
    /// Schnittpunkte der Wandachsen vor dem Versatz zur Innenkante.
    pub(crate) achsen: Vec<Pt>,
    pub mitte: Pt,
    pub flaeche: f64,
    /// true für Innenkanten, false für die Fläche bis zu den Wandachsen.
    pub innen: bool,
    /// Offener Punktspeicher. Die letzte Kante führt zurück zum ersten Punkt.
    pub punkte: Vec<Pt>,
    pub waende: Vec<u32>,
    /// BIM-48: Raumkanten an gebogenen, geneigten und verjüngten Wänden.
    kontur: Option<std::sync::Arc<form::Kontur>>,
    /// BIM-48: Wandachsen mit ihren Bögen. Fehlt bei geraden Wänden.
    bogen: Option<std::sync::Arc<Vec<Pt>>>,
}

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn normal(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}
fn unit(v: Pt) -> Pt {
    v * dot(v, v).sqrt().recip()
}

fn pairs(poly: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    poly.iter()
        .copied()
        .zip(poly.iter().copied().cycle().skip(1))
}

// Lokale Koordinaten erhalten die Genauigkeit auch fern vom Nullpunkt.
fn area(poly: &[Pt]) -> f64 {
    let o = poly[0];
    pairs(poly).map(|(a, b)| cross(a - o, b - o)).sum::<f64>() * 0.5
}

fn distance2(p: Pt, a: Pt, b: Pt) -> f64 {
    let e = b - a;
    let t = (dot(p - a, e) / dot(e, e).max(1e-24)).clamp(0., 1.);
    let d = p - a - e * t;
    dot(d, d)
}

// Positives Abstandsquadrat im Inneren, negatives außerhalb.
fn clearance(poly: &[Pt], p: Pt) -> f64 {
    let mut inside = false;
    let mut best = f64::INFINITY;
    for (a, b) in pairs(poly) {
        best = best.min(distance2(p, a, b));
        if (a.y > p.y) != (b.y > p.y) && a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) > p.x {
            inside = !inside;
        }
    }
    if inside {
        best
    } else {
        -best
    }
}

struct Wall {
    id: u32,
    a: Pt,
    b: Pt,
    dir: Pt,
    len: f64,
    half: f64,
    cuts: Vec<f64>,
}

impl Wall {
    fn new(i: &Item) -> Self {
        let len = i.a.dist(i.b);
        Self {
            id: i.id,
            a: i.a,
            b: i.b,
            dir: (i.b - i.a) * len.recip(),
            len,
            half: i.thick * 0.5,
            cuts: vec![0., len],
        }
    }
    fn cut(&mut self, t: f64) {
        if t > EPS && t < self.len - EPS {
            self.cuts.push(t);
        }
    }
}

fn separate(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    a.x.max(b.x) + EPS < c.x.min(d.x)
        || c.x.max(d.x) + EPS < a.x.min(b.x)
        || a.y.max(b.y) + EPS < c.y.min(d.y)
        || c.y.max(d.y) + EPS < a.y.min(b.y)
}

fn split(a: &mut Wall, b: &mut Wall) {
    if separate(a.a, a.b, b.a, b.b) {
        return;
    }
    let d = b.a - a.a;
    let det = cross(a.dir, b.dir);
    if det.abs() < 1e-12 {
        // Deckungsgleiche Teilstücke erhalten dieselben Endpunkte.
        if cross(d, a.dir).abs() <= EPS {
            for p in [b.a, b.b] {
                a.cut(dot(p - a.a, a.dir));
            }
            for p in [a.a, a.b] {
                b.cut(dot(p - b.a, b.dir));
            }
        }
        return;
    }
    let u = cross(d, b.dir) / det;
    let v = cross(d, a.dir) / det;
    if u >= -EPS && u <= a.len + EPS && v >= -EPS && v <= b.len + EPS {
        a.cut(u);
        b.cut(v);
    }
}

#[derive(Default)]
struct Nodes {
    points: Vec<Pt>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}
impl Nodes {
    fn insert(&mut self, p: Pt) -> usize {
        let x = (p.x / EPS).floor() as i64;
        let y = (p.y / EPS).floor() as i64;
        // Exakt gemeinsame Endpunkte dominieren ein segmentiertes Raster.
        // Hier kann kein anderer, bereits gespeicherter Knoten innerhalb EPS liegen.
        if let Some(&id) = self
            .cells
            .get(&(x, y))
            .and_then(|ids| ids.iter().find(|&&id| self.points[id] == p))
        {
            return id;
        }
        for u in x - 1..=x + 1 {
            for v in y - 1..=y + 1 {
                if let Some(ids) = self.cells.get(&(u, v)) {
                    if let Some(&id) = ids.iter().find(|&&id| self.points[id].dist(p) <= EPS) {
                        return id;
                    }
                }
            }
        }
        let id = self.points.len();
        self.points.push(p);
        self.cells.entry((x, y)).or_default().push(id);
        id
    }
}

struct Edge {
    ends: [usize; 2],
    half: f64,
    ids: Vec<u32>,
}
struct Graph {
    pts: Vec<Pt>,
    edges: Vec<Edge>,
}
/// Ein geschlossener Wandzug als Folge gerichteter Kanten.
struct Face {
    /// Raumgrenze ohne Sackgassen.
    rand: Vec<usize>,
    /// Voller Umlauf. Freie Wandstücke mit Anschluss an den Rand kommen
    /// darin einmal je Laufrichtung vor.
    umlauf: Vec<usize>,
}

impl Graph {
    fn build(mut walls: Vec<Wall>) -> Option<Self> {
        let index = Index::new(walls.iter().map(|w| Bounds::segment(w.a, w.b)));
        let mut work = INDEX_BUDGET;
        let mut cuts = MAX_CUTS;
        for i in 0..walls.len() {
            let (left, right) = walls.split_at_mut(i);
            let wall = &mut right[0];
            let query = Bounds::segment(wall.a, wall.b);
            index.any(
                |b| query.touches(b),
                &mut work,
                |j| {
                    // Gleiche Argumentfolge wie beim früheren Vollvergleich.
                    // Die Positionen werden pro Wand anschließend sortiert.
                    if j < i {
                        let prior = &mut left[j];
                        let old = prior.cuts.len() + wall.cuts.len();
                        split(prior, wall);
                        cuts = cuts.checked_sub(prior.cuts.len() + wall.cuts.len() - old)?;
                    }
                    Some(false)
                },
            )?;
        }
        drop(index);
        let mut nodes = Nodes {
            points: Vec::with_capacity(walls.len()),
            cells: HashMap::with_capacity(walls.len()),
        };
        let mut edges = BTreeMap::new();
        for mut w in walls {
            w.cuts.sort_unstable_by(f64::total_cmp);
            w.cuts.dedup_by(|a, b| (*a - *b).abs() <= EPS);
            let mut u = nodes.insert(w.a);
            for &t in &w.cuts[1..] {
                let v = nodes.insert(if t == w.len { w.b } else { w.a + w.dir * t });
                if u == v {
                    continue;
                }
                let ends = [u.min(v), u.max(v)];
                let e = edges.entry(ends).or_insert_with(|| Edge {
                    ends,
                    half: w.half,
                    ids: Vec::new(),
                });
                e.half = e.half.max(w.half);
                e.ids.push(w.id);
                if edges.len() > MAX_EDGES {
                    return None;
                }
                u = v;
            }
        }
        Some(Self {
            pts: nodes.points,
            edges: edges.into_values().collect(),
        })
    }
    // Jede Kante hat zwei Laufrichtungen. h ^ 1 ist die Gegenrichtung.
    fn start(&self, h: usize) -> usize {
        self.edges[h / 2].ends[h % 2]
    }
    fn point(&self, h: usize) -> Pt {
        self.pts[self.start(h)]
    }
    fn faces(&self) -> Vec<Face> {
        let count = self.edges.len() * 2;
        let mut exits = vec![Vec::new(); self.pts.len()];
        let mut angles = Vec::with_capacity(count);
        for h in 0..count {
            exits[self.start(h)].push(h);
            let d = self.point(h ^ 1) - self.point(h);
            angles.push(d.y.atan2(d.x));
        }
        let mut next = vec![0; count];
        for out in &mut exits {
            out.sort_unstable_by(|&a, &b| angles[a].total_cmp(&angles[b]));
            for (i, &h) in out.iter().enumerate() {
                next[h ^ 1] = out[(i + out.len() - 1) % out.len()];
            }
        }
        let mut seen = vec![false; count];
        let mut last_path = vec![usize::MAX; self.pts.len()];
        let mut faces = Vec::new();
        for start in 0..count {
            if seen[start] {
                continue;
            }
            let mut h = start;
            let mut path = Vec::new();
            let mut umlauf = Vec::new();
            while !seen[h] {
                seen[h] = true;
                umlauf.push(h);
                // Sackgassen erzeugen keine zusätzliche Raumgrenze.
                if path.last() == Some(&(h ^ 1)) {
                    path.pop();
                } else {
                    path.push(h);
                }
                h = next[h];
            }
            let mut from = 0;
            while path.len() > from + 1 && path[from] == (path[path.len() - 1] ^ 1) {
                from += 1;
                path.pop();
            }
            let path = &path[from..];
            if path.len() < 3 {
                continue;
            }
            let poly: Vec<_> = path.iter().map(|&h| self.point(h)).collect();
            if area(&poly) <= EPS * EPS {
                continue;
            }
            // Ein Umlauf mit wiederholtem Knoten kann einen Innenhof enthalten.
            if path
                .iter()
                .any(|&h| std::mem::replace(&mut last_path[self.start(h)], start) == start)
            {
                continue;
            }
            faces.push(Face { rand: path.to_vec(), umlauf });
        }
        faces
    }
}

fn intersects(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    if separate(a, b, c, d) {
        return false;
    }
    let x = b - a;
    let y = d - c;
    (cross(x, c - a) * cross(x, d - a) < 0. && cross(y, a - c) * cross(y, b - c) < 0.)
        || [
            distance2(a, c, d),
            distance2(b, c, d),
            distance2(c, a, b),
            distance2(d, a, b),
        ]
        .iter()
        .any(|&v| v <= EPS * EPS)
}

// Gehrung aus den Schnittpunkten zweier nach innen versetzter Achsen.
// Bei geradem Verlauf und wechselnder Wandstärke entsteht eine Stufe.
// Am freien Ende einer Wand kehrt der Umlauf um. Dort wird die Stirnfläche zur
// Kante. `rand` ist derselbe Zug ohne freie Wandstücke.
fn inset(poly: &[Pt], half: &[f64], rand: &[Pt]) -> Option<Vec<Pt>> {
    let n = poly.len();
    let dirs: Vec<_> = pairs(poly).map(|(a, b)| unit(b - a)).collect();
    let mut corners = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + n - 1) % n;
        let (u, v) = (dirs[j], dirs[i]);
        let a = poly[i] + normal(u) * half[j];
        let b = poly[i] + normal(v) * half[i];
        let det = cross(u, v);
        if det.abs() < 1e-10 {
            if dot(u, v) < 0. && poly[j] != poly[(i + 1) % n] {
                return None;
            }
            corners.push((a, b));
        } else {
            let q = a + u * (cross(b - a, v) / det);
            corners.push((q, q));
        }
    }
    let mut result = Vec::with_capacity(n);
    for (i, &(a, b)) in corners.iter().enumerate() {
        let end = corners[(i + 1) % n].0;
        // Eine umgekehrte Kante weist auf einen kollabierten Raum hin.
        if dot(end - b, dirs[i]) <= EPS {
            return None;
        }
        result.push(a);
        if a.dist(b) > EPS {
            result.push(b);
        }
    }
    let size = area(&result);
    if !size.is_finite() || size <= EPS * EPS || size >= area(rand) {
        return None;
    }
    for (i, (a, b)) in pairs(&result).enumerate() {
        if clearance(rand, a) <= 0. || clearance(rand, (a + b) * 0.5) <= 0. {
            return None;
        }
        for (j, (c, d)) in pairs(&result).enumerate().skip(i + 2) {
            if i == 0 && j + 1 == result.len() {
                continue;
            }
            if intersects(a, b, c, d) {
                return None;
            }
        }
    }
    Some(result)
}

// Den Schwerpunkt bevorzugen. In konkaven Räumen weitere innen liegende
// Kandidaten über horizontale Schnitte suchen und den Randabstand vergrößern.
fn label(poly: &[Pt], obstacles: &[(Pt, Pt)]) -> Option<Pt> {
    let o = poly[0];
    let mut center = Pt::default();
    let mut low = o;
    let mut high = o;
    for (a, b) in pairs(poly) {
        center = center + ((a - o) + (b - o)) * cross(a - o, b - o);
        low.x = low.x.min(a.x);
        low.y = low.y.min(a.y);
        high.x = high.x.max(a.x);
        high.y = high.y.max(a.y);
    }
    center = o + center * (1. / (6. * area(poly)));
    let score = |p| {
        obstacles
            .iter()
            .fold(clearance(poly, p), |s, &(a, b)| s.min(distance2(p, a, b)))
    };
    let mut best = (score(center), center);
    let side = (high.x - low.x).min(high.y - low.y);
    if best.0 > 0.15 * side * side {
        return Some(center);
    }
    let mut ys: Vec<_> = poly.iter().map(|p| p.y).collect();
    ys.sort_unstable_by(f64::total_cmp);
    let gap = ys
        .windows(2)
        .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
    let mut xs = Vec::new();
    for y in std::iter::once((gap[0] + gap[1]) * 0.5)
        .chain((0..7).map(|i| low.y + (high.y - low.y) * (i as f64 + 0.5) / 7.))
    {
        xs.clear();
        for (a, b) in pairs(poly) {
            if (a.y > y) != (b.y > y) {
                xs.push(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y));
            }
        }
        xs.sort_unstable_by(f64::total_cmp);
        for span in xs.chunks_exact(2) {
            let p = Pt::new((span[0] + span[1]) * 0.5, y);
            let s = score(p);
            if s > best.0 {
                best = (s, p);
            }
        }
    }
    let mut step = side * 0.25;
    for _ in 0..6 {
        let base = best.1;
        for x in [-step, 0., step] {
            for y in [-step, 0., step] {
                let p = base + Pt::new(x, y);
                let s = score(p);
                if s > best.0 {
                    best = (s, p);
                }
            }
        }
        step *= 0.5;
    }
    (best.0 > 0.).then_some(best.1)
}

/// Einfache Räume ohne Löcher. Bei Überschreitung der Komplexitätsgrenzen
/// wird die Erkennung für das Blatt ausgelassen, statt Teilmengen zu summieren.
pub fn erkennen(doc: &Doc) -> Vec<Raum> {
    suchen(doc, false).into_iter().map(|(r, _)| r).collect()
}
/// Räume und auf Wunsch die Wandachsen um jeden Raum.
fn suchen(doc: &Doc, umlaeufe: bool) -> Vec<(Raum, form::Umlauf)> {
    let mut walls = Vec::new();
    for i in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        if walls.len() >= MAX_WALLS
            || !i.a.dist(i.b).is_finite()
            || i.a.dist(i.b) <= EPS
            || !i.thick.is_finite()
            || i.thick <= 0.
            || [i.a.x, i.a.y, i.b.x, i.b.y]
                .iter()
                .any(|v| v.abs() > 100_000.)
        {
            return Vec::new();
        }
        walls.push(Wall::new(i));
    }
    if walls.len() < 3 {
        return Vec::new();
    }
    let Some(graph) = Graph::build(walls) else {
        return Vec::new();
    };
    collect(&graph, umlaeufe).unwrap_or_default()
}

fn collect(graph: &Graph, umlaeufe: bool) -> Option<Vec<(Raum, form::Umlauf)>> {
    let faces = graph.faces();
    if faces.is_empty() {
        return Some(Vec::new());
    }
    // Ein gemeinsamer Index liefert nur Punkte innerhalb des jeweiligen
    // Hüllrechtecks. Die eigentliche Polygonprüfung bleibt unverändert.
    let middle = |e: &Edge| (graph.pts[e.ends[0]] + graph.pts[e.ends[1]]) * 0.5;
    let index = Index::new(
        faces
            .iter()
            .map(|f| Bounds::point(graph.point(f.rand[0])))
            .chain(graph.edges.iter().map(|e| Bounds::point(middle(e)))),
    );
    let mut work = INDEX_BUDGET;
    let mut shape_work = POLYGON_BUDGET;
    let mut rooms = Vec::with_capacity(faces.len());
    for Face { rand: face, umlauf } in &faces {
        let poly: Vec<_> = face.iter().map(|&h| graph.point(h)).collect();
        let mut bounds = Bounds::point(poly[0]);
        for &p in &poly[1..] {
            bounds.extend(p);
        }
        // Ein einzelnes Polygon kann keine Insel abziehen. Nur die inneren
        // geschlossenen Räume ausgeben, niemals die gleiche Fläche doppelt.
        let mut obstacles = Vec::new();
        let nested = index.any(
            |b| bounds.interior(b),
            &mut work,
            |id| {
                shape_work = shape_work.checked_sub(poly.len())?;
                if id < faces.len() {
                    return Some(clearance(&poly, graph.point(faces[id].rand[0])) > EPS * EPS);
                }
                let e = &graph.edges[id - faces.len()];
                if clearance(&poly, middle(e)) > EPS * EPS {
                    obstacles.push((graph.pts[e.ends[0]], graph.pts[e.ends[1]]));
                }
                Some(false)
            },
        )?;
        if nested {
            continue;
        }
        // Versatz und Beschriftung prüfen im ungünstigsten Fall jedes
        // Kantenpaar. Auch dieser Aufwand muss auf einem Blatt endlich bleiben.
        shape_work =
            shape_work.checked_sub(umlauf.len().checked_mul(umlauf.len() + obstacles.len())?)?;
        let mut ids = Vec::with_capacity(face.len());
        for &h in face {
            ids.extend_from_slice(&graph.edges[h / 2].ids);
        }
        ids.sort_unstable();
        ids.dedup();
        // Hängen alle Wandstücke im Raum am Rand, führt der volle Umlauf um
        // sie herum. Eine Wand ohne Anschluss wäre ein Loch. Dafür bleibt es
        // bei der Fläche bis zu den Wandachsen.
        let angeschlossen = face.len() + 2 * obstacles.len() == umlauf.len();
        let inner = if angeschlossen {
            let zug: Vec<_> = umlauf.iter().map(|&h| graph.point(h)).collect();
            let half: Vec<_> = umlauf.iter().map(|&h| graph.edges[h / 2].half).collect();
            inset(&zug, &half, &poly)
        } else {
            None
        };
        let innen = inner.is_some();
        let punkte = inner.unwrap_or_else(|| poly.clone());
        if let Some(mitte) = label(&punkte, &obstacles) {
            let kette = |zug: &[usize]| {
                let kante = |&h: &usize| {
                    let e = &graph.edges[h / 2];
                    form::Achskante { ids: e.ids.clone(), half: e.half, a: graph.point(h), b: graph.point(h ^ 1) }
                };
                zug.iter().map(kante).collect::<Vec<_>>()
            };
            let wege = if umlaeufe {
                form::Umlauf { innen: angeschlossen.then(|| kette(umlauf)), achsen: kette(face) }
            } else {
                form::Umlauf::default()
            };
            let raum = Raum {
                achsen: poly,
                mitte,
                flaeche: area(&punkte),
                innen,
                punkte,
                waende: ids,
                kontur: None,
                bogen: None,
            };
            rooms.push((raum, wege));
        }
    }
    rooms.sort_by(|(a, _), (b, _)| {
        a.mitte
            .y
            .total_cmp(&b.mitte.y)
            .then_with(|| a.mitte.x.total_cmp(&b.mitte.x))
    });
    Some(rooms)
}

// Dieselbe geometrische Schnittfläche für Planblatt, Mengen- und Raumstempel.
pub fn mit_oeffnung(doc: &Doc, h: Option<&crate::gebaeude::House>, ix: usize) -> Vec<Raum> {
    geschnitten(erkennen(doc), h, ix)
}
fn geschnitten(mut rooms: Vec<Raum>, h: Option<&crate::gebaeude::House>, ix: usize) -> Vec<Raum> {
    for s in h.into_iter().flat_map(|h| h.treppen_in(ix)) {
        let (lo, hi) = s.hole();
        for r in &mut rooms {
            r.flaeche = (r.flaeche - crate::mengen::room_cut(&r.punkte, (lo, hi))).max(0.);
        }
    }
    rooms
}

/// Wie [`mit_oeffnung`] mit den Raumkanten geformter Wände (BIM-48).
pub(crate) fn im_haus(doc: &Doc, book: &crate::detail::Book, ix: usize) -> Vec<Raum> {
    geschnitten(im_modell(doc, book), book.house.as_ref(), ix)
}

/// Wie [`im_haus`], zusätzlich ohne die Grundfläche der Schornsteine,
/// die im Raum stehen (BIM-47).
pub(crate) fn im_projekt(doc: &Doc, book: &crate::detail::Book, ix: usize) -> Vec<Raum> {
    let mut rooms = im_haus(doc, book, ix);
    if !book.schornsteine.zuege.is_empty() {
        for r in &mut rooms {
            r.flaeche = (r.flaeche - crate::schornstein::oeffnung::raumabzug(book, ix, &r.punkte)).max(0.);
        }
    }
    rooms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(doc: &mut Doc, a: (f64, f64), b: (f64, f64)) {
        doc.items.push(Item {
            id: doc.items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(a.0, a.1),
            b: Pt::new(b.0, b.1),
            thick: 0.2,
            ..Item::default()
        });
    }

    fn ring(points: &[(f64, f64)]) -> Doc {
        let mut doc = Doc::default();
        for i in 0..points.len() {
            add(&mut doc, points[i], points[(i + 1) % points.len()]);
        }
        doc
    }

    fn rect() -> Doc {
        ring(&[(0., 0.), (6., 0.), (6., 4.), (0., 4.)])
    }
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-7, "{a} != {b}");
    }

    #[test]
    fn mixed_thickness_reversed_axis_and_open_gap() {
        let mut doc = rect();
        doc.items[0].thick = 0.4;
        let w = &mut doc.items[1];
        std::mem::swap(&mut w.a, &mut w.b);
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        assert!(rooms[0].innen);
        near(rooms[0].flaeche, 5.8 * 3.7);
        near(rooms[0].mitte.x, 3.);
        near(rooms[0].mitte.y, 2.05);
        doc.items[0].a.x = 0.01;
        assert!(erkennen(&doc).is_empty());
    }

    #[test]
    fn t_and_crossings_split_continuous_axes() {
        let mut doc = rect();
        add(&mut doc, (-1., 2.), (7., 2.));
        add(&mut doc, (3., 0.), (3., 2.));
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 3);
        assert!(rooms.iter().all(|r| r.innen));
        near(
            rooms.iter().map(|r| r.flaeche).sum(),
            (2. * 2.8 + 5.8) * 1.8,
        );
        doc.items[5].b.y = 4.;
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 4);
        for r in rooms {
            assert!(r.innen && r.waende.contains(&5) && r.waende.contains(&6));
            near(r.flaeche, 2.8 * 1.8);
        }
    }

    #[test]
    fn angled_triangle_far_from_origin() {
        // 3–4–5 triangle, inradius 1 m. Offset by 10 cm scales each side to 90 %.
        let doc = ring(&[(80_000., 10_000.), (80_003., 10_000.), (80_000., 10_004.)]);
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        assert!(rooms[0].innen);
        near(rooms[0].flaeche, 6. * 0.9 * 0.9);
    }

    #[test]
    fn concave_label_avoids_empty_corner() {
        let doc = ring(&[(0., 0.), (6., 0.), (6., 1.), (1., 1.), (1., 6.), (0., 6.)]);
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        let r = &rooms[0];
        assert!(r.innen && clearance(&r.punkte, r.mitte) > 0.);
        near(r.flaeche, 5.8 * 5.8 - 25.);
    }

    #[test]
    fn freie_wandstuecke_zaehlen_nicht_zur_lichten_flaeche() {
        // 5,80 × 3,80 abzüglich 2,90 × 0,20 Wandstück ab der Innenkante.
        let mut doc = rect();
        add(&mut doc, (3., 0.), (3., 3.));
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        assert!(rooms[0].innen && rooms[0].achsen.len() == 5);
        near(rooms[0].flaeche, 21.46);
        assert!((rooms[0].mitte.x - 3.).abs() > 0.1);
        assert!(clearance(&rooms[0].punkte, Pt::new(3., 1.5)) < 0.);
        assert!(clearance(&rooms[0].punkte, Pt::new(3., 3.05)) > 0.);
        // Zwei Reste nach einem Teilabbruch, der linke 0,40 dick:
        // 5,80 × 3,80 − 1,90 × 0,40 − 0,90 × 0,20.
        let mut doc = rect();
        add(&mut doc, (0., 2.), (2., 2.));
        add(&mut doc, (6., 2.), (5., 2.));
        doc.items[4].thick = 0.4;
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        assert!(rooms[0].innen);
        near(rooms[0].flaeche, 21.1);
        // Der Rest ragt über eine einmündende Wand hinaus. Oben 5,80 × 1,80,
        // rechts unten 3,80 × 1,80 und dazwischen der offene Streifen
        // 2,90 × 0,20 neben dem Wandstück von x 2 bis 3.
        let mut doc = rect();
        add(&mut doc, (0., 2.), (3., 2.));
        add(&mut doc, (2., 2.), (2., 4.));
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 2);
        assert!(rooms.iter().all(|r| r.innen));
        near(rooms.iter().map(|r| r.flaeche).fold(0., f64::max), 10.44 + 6.84 + 0.58);
    }

    #[test]
    fn island_wall_touching_end_and_collapsed_offset_use_axis_area() {
        // Ohne Anschluss an den Rand.
        let mut doc = rect();
        add(&mut doc, (2., 2.), (4., 2.));
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        assert!(!rooms[0].innen);
        near(rooms[0].flaeche, 24.);
        // Das freie Ende steckt in der gegenüberliegenden Wand.
        let mut doc = rect();
        add(&mut doc, (3., 0.), (3., 3.95));
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        assert!(!rooms[0].innen);
        near(rooms[0].flaeche, 24.);
        let narrow = ring(&[(0., 0.), (0.15, 0.), (0.15, 2.), (0., 2.)]);
        let rooms = erkennen(&narrow);
        assert_eq!(rooms.len(), 1);
        assert!(!rooms[0].innen);
        near(rooms[0].flaeche, 0.3);
    }

    #[test]
    fn overlapping_segments_are_not_double_counted() {
        let mut doc = rect();
        add(&mut doc, (5., 0.), (1., 0.));
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        assert!(rooms[0].innen && rooms[0].waende.contains(&5));
        near(rooms[0].flaeche, 5.8 * 3.8);
    }

    #[test]
    fn no_double_counting_for_nested_rings() {
        let mut doc = rect();
        for mut i in ring(&[(1., 1.), (3., 1.), (3., 3.), (1., 3.)]).items {
            i.id += 4;
            doc.items.push(i);
        }
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 1);
        near(rooms[0].flaeche, 1.8 * 1.8);
    }

    #[test]
    fn beispielhaus_open_circulation_and_four_enclosed_rooms() {
        let mut doc = crate::beispiel::haus();
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 5);
        assert!(rooms
            .iter()
            .all(|r| r.innen && clearance(&r.punkte, r.mitte) > 0.));
        let northwest = rooms.iter().find(|r| r.waende == vec![1, 6, 7, 9]).unwrap();
        near(northwest.flaeche, (5.6 - 0.24) * (3.25 - 0.24));
        doc.items.retain(|i| i.kind == Kind::Wall);
        let bare = erkennen(&doc);
        assert_eq!(rooms.len(), bare.len());
        for (a, b) in rooms.iter().zip(bare.iter()) {
            near(a.flaeche, b.flaeche);
        }
    }

    #[test]
    fn subdivision_with_150_input_walls_and_size_guard() {
        let mut doc = Doc::default();
        for i in 0..=17 {
            let x = (i % 6) as f64 * 10.;
            let y = (i / 6) as f64 * 8.;
            for mut wall in rect().items {
                wall.id = doc.items.len() as u32 + 1;
                wall.a = wall.a + Pt::new(x, y);
                wall.b = wall.b + Pt::new(x, y);
                doc.items.push(wall);
            }
            for k in 1..=4 {
                let t = x + k as f64;
                add(&mut doc, (t, y), (t, y + 4.));
            }
        }
        for n in 0..6 {
            let x = 10. * n as f64;
            add(&mut doc, (x, 2.), (x + 6., 2.));
        }
        assert_eq!(doc.items.len(), 150);
        let rooms = erkennen(&doc);
        assert_eq!(rooms.len(), 120);
        assert!(rooms.iter().all(|r| r.innen));
        while doc.items.len() <= MAX_WALLS {
            add(&mut doc, (0., 0.), (1., 1.));
        }
        assert!(erkennen(&doc).is_empty());
    }

    fn grid(cols: usize, rows: usize, segmented: bool) -> Doc {
        let mut d = Doc::default();
        let point = |x: usize, y: usize| (x as f64 * 4., y as f64 * 3.);
        for y in 0..=rows {
            for x in 0..if segmented { cols } else { 1 } {
                add(
                    &mut d,
                    point(x, y),
                    point(if segmented { x + 1 } else { cols }, y),
                );
            }
        }
        for y in 0..if segmented { rows } else { 1 } {
            for x in 0..=cols {
                add(
                    &mut d,
                    point(x, y),
                    point(x, if segmented { y + 1 } else { rows }),
                );
            }
        }
        for i in &mut d.items {
            i.thick = 0.25;
        }
        d
    }

    #[test]
    fn grid_4898_walls_yields_2400_ordered_rooms_with_same_area_as_full_axes() {
        let (cols, rows) = (50, 48);
        let d = grid(cols, rows, true);
        assert_eq!(d.items.len(), 4898);
        let rooms = erkennen(&d);
        let continuous = erkennen(&grid(cols, rows, false));
        assert_eq!(rooms.len(), 2400);
        assert_eq!(continuous.len(), rooms.len());
        let first_vertical = (rows + 1) * cols + 1;
        for (i, (r, t)) in rooms.iter().zip(&continuous).enumerate() {
            let (x, y) = (i % cols, i / cols);
            assert!(r.innen && t.innen);
            near(r.mitte.x, x as f64 * 4. + 2.);
            near(r.mitte.y, y as f64 * 3. + 1.5);
            near(r.mitte.dist(t.mitte), 0.);
            near(r.flaeche, 3.75 * 2.75);
            near(t.flaeche, r.flaeche);
            let v = first_vertical + y * (cols + 1) + x;
            assert_eq!(
                r.waende,
                [
                    (i + 1) as u32,
                    (i + cols + 1) as u32,
                    v as u32,
                    (v + 1) as u32
                ]
            );
            assert_eq!(r.achsen.len(), 4);
            assert_eq!(r.punkte.len(), 4);
        }
    }

    #[test]
    fn sparse_index_preserves_all_near_pairs_including_eps_and_slanted_axes() {
        let mut d = grid(9, 7, true);
        add(&mut d, (0., 0.), (36., 21.));
        add(&mut d, (-8., 3. - EPS * 0.9), (5., 3. - EPS * 0.9));
        add(&mut d, (34., 14.), (5., 2.));
        add(&mut d, (15., 0.), (15., 25.));
        let idx = Index::new(d.items.iter().map(|w| Bounds::segment(w.a, w.b)));
        let mut work = INDEX_BUDGET;
        for w in &d.items {
            let bounds = Bounds::segment(w.a, w.b);
            let mut candidates = Vec::new();
            idx.any(
                |b| bounds.touches(b),
                &mut work,
                |i| {
                    candidates.push(i);
                    Some(false)
                },
            )
            .unwrap();
            candidates.sort_unstable();
            let expected: Vec<_> = d
                .items
                .iter()
                .enumerate()
                .filter(|(_, r)| !separate(w.a, w.b, r.a, r.b))
                .map(|(i, _)| i)
                .collect();
            assert_eq!(candidates, expected);
        }
        assert!(INDEX_BUDGET - work < d.items.len() * d.items.len());
    }

    #[test]
    fn large_subdivided_perimeter_has_no_fixed_side_limit() {
        let mut d = Doc::default();
        for k in 0..150 {
            let x = k as f64;
            add(&mut d, (x, 0.), (x + 1., 0.));
            add(&mut d, (150., x), (150., x + 1.));
            add(&mut d, (x + 1., 150.), (x, 150.));
            add(&mut d, (0., x + 1.), (0., x));
        }
        let r = erkennen(&d);
        assert_eq!(r.len(), 1);
        assert!(r[0].innen);
        assert_eq!(r[0].waende.len(), 600);
        near(r[0].flaeche, 149.8 * 149.8);
    }

    #[test]
    fn invalid_or_excessive_geometry_never_returns_partial_totals() {
        let mut d = rect();
        let mut invalid = d.items[0].clone();
        invalid.a.x = f64::NAN;
        d.items.push(invalid);
        assert!(erkennen(&d).is_empty());
        // 500 × 500 Kreuzungen benötigen über eine halbe Million Teilkanten.
        // Ein vorher vorhandener, gültiger Raum darf nicht allein übrig bleiben.
        let mut many = grid(500, 500, false);
        for mut wall in rect().items {
            wall.id = many.items.len() as u32 + 1;
            wall.a.x -= 30.;
            wall.b.x -= 30.;
            many.items.push(wall);
        }
        assert!(erkennen(&many).is_empty());
    }
}
