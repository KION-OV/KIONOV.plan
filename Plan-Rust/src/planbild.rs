//! Maßstäbliche Draufsicht. Das Raster und die Bedienhilfen liegen außerhalb
//! dieses Moduls. Auch in der Agentenvorschau bleibt das Dokument unverändert.
use crate::kern::{Doc, Item, Kind, Pt};
use crate::text::bildschirm;
use eframe::egui::{
    epaint::{Mesh, TextShape},
    pos2, vec2, Color32 as Col, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
#[cfg(test)]
mod tests;

const INK: Col = Col::from_rgb(38, 56, 72);
const METAL: Col = Col::from_rgb(70, 91, 111);
const TEAL: Col = Col::from_rgb(0, 120, 140);
const GLASS: Col = Col::from_rgb(27, 116, 146);
const WHITE: Col = Col::WHITE;
const ICE: Col = Col::from_rgb(218, 245, 248);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Style {
    Plain,
    Hover,
    Changed,
    Selected,
    Ghost,
}
impl Style {
    fn color(self, base: Col) -> Col {
        match self {
            Self::Plain => base,
            Self::Hover => Col::from_rgb(42, 104, 121),
            Self::Changed | Self::Selected => TEAL,
            Self::Ghost => Col::from_rgb(6, 142, 161),
        }
    }
    fn width(self) -> f32 {
        match self {
            Self::Plain => 1.,
            Self::Hover => 1.23,
            _ => 1.50,
        }
    }
    fn haze(self) -> Col {
        Col::from_rgba_unmultiplied(
            0,
            161,
            182,
            match self {
                Self::Plain => 0,
                Self::Hover => 25,
                Self::Ghost => 70,
                _ => 49,
            },
        )
    }
}
#[derive(Clone, Copy)]
struct View {
    origin: Pos2,
    scale: f32,
}
impl View {
    fn pos(self, pt: Pt) -> Pos2 {
        pos2(
            (self.origin.x as f64 + self.scale as f64 * pt.x) as f32,
            (self.origin.y as f64 + self.scale as f64 * pt.y) as f32,
        )
    }
}
fn side(v: Vec2) -> Vec2 {
    vec2(-v.y, v.x)
}
fn line(p: &Painter, a: Pos2, b: Pos2, weight: f32, ink: Col) {
    p.line_segment([a, b], Stroke::new(weight, ink));
}
fn band(p: &Painter, a: Pos2, b: Pos2, n: Vec2, fill: Col, stroke: Stroke) {
    p.add(Shape::convex_polygon(
        vec![a - n, b - n, b + n, a + n],
        fill,
        stroke,
    ));
}
fn dashed(p: &Painter, a: Pos2, b: Pos2, ink: Col) {
    let d = b - a;
    if d.length_sq() < 1e-5 {
        return;
    }
    // Auch beim Zoomen in kilometerlange Linien nur den sichtbaren Teil stricheln.
    let clip = p.clip_rect().expand(4.);
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for (v, w, l, r) in [
        (a.x, d.x, clip.min.x, clip.max.x),
        (a.y, d.y, clip.min.y, clip.max.y),
    ] {
        if w.abs() < 1e-6 {
            if v < l || v > r {
                return;
            }
        } else {
            let f = (l - v) / w;
            let g = (r - v) / w;
            lo = lo.max(f.min(g));
            hi = hi.min(f.max(g));
        }
    }
    if hi > lo {
        p.extend(Shape::dashed_line(
            &[a + d * lo, a + d * hi],
            Stroke::new(1.05_f32, ink),
            5.,
            4.,
        ));
    }
}

// Gerundete Modellkoordinaten statt gerundeter Pixel. Ein Zoom darf die
// Topologie der gemeinsam genutzten Wandenden nicht verändern.
type Corner = (i64, i64);
fn key(q: Pt) -> Corner {
    (
        (q.x * 100_000.).round() as i64,
        (q.y * 100_000.).round() as i64,
    )
}
#[derive(Clone, Copy)]
struct Ray {
    a: Pos2,
    dir: Vec2,
    half: f32,
}
type Specs = BTreeMap<u32, crate::detail::Spec>;
// Pro egui-Kontext je ein Stand für den geschichteten Grundriss und die
// einfache Vorschau. Exakter Vergleich statt Dokumentadresse oder Prüfsumme:
// Eine Mausbewegung kann denselben Entwurf direkt im Speicher verändern.
struct Model {
    parts: Doc,
    specs: Option<(Specs, Specs, crate::typen::TypeBook)>,
    /// DET-05: Fenstertyp und Freiräume bestimmen Fuge und Rahmentiefe.
    einbau: Option<(crate::oeffnung::Oeffnungen, crate::anschlusskante::Freiraeume, crate::glaswand::Glaswaende)>,
    /// KOD-06: Ein Durchbruch in Schnitthöhe unterbricht die Wand.
    durchbrueche: crate::durchbruch::Durchbrueche,
    /// BIM-46: Wandformen des gezeichneten Stands.
    formen: crate::baukoerper::wandform::Profiles,
    bogen: crate::baukoerper::wandform::schichtung::Planlage,
    layers: BTreeMap<u32, crate::schichten::Wand>,
    walls: HashMap<u32, usize>,
    nodes: HashMap<Corner, Vec<usize>>,
    next: Vec<usize>,
    forks: Vec<Corner>,
}
impl Model {
    fn relevant(i: &&Item) -> bool {
        i.kind == Kind::Wall || i.kind.is_opening()
    }
    fn matches(&self, doc: &Doc, book: Option<&crate::detail::Book>) -> bool {
        let current = match (book, &self.specs) {
            (None, None) => true,
            (Some(b), Some((walls, windows, types))) => {
                b.volumes.forms == self.formen
                    && b.durchbrueche == self.durchbrueche
                    && b.walls == *walls
                    && b.windows == *windows
                    && b.types == *types
                    && self
                        .einbau
                        .as_ref()
                        .is_some_and(|(o, f, g)| b.oeffnungen == *o && b.freiraeume == *f && b.glaswaende == *g)
            }
            _ => false,
        };
        current
            && doc
                .items
                .iter()
                .filter(Self::relevant)
                .eq(self.parts.items.iter())
    }
    fn new(doc: &Doc, book: Option<&crate::detail::Book>) -> Self {
        let parts = Doc {
            items: doc.items.iter().filter(Self::relevant).cloned().collect(),
        };
        // Die Platte liefert ausschließlich dreidimensionale Randstreifen
        // (im_plan=false). Für die Draufsicht genügen diese beiden Vorgaben.
        let mut layers = BTreeMap::new();
        let specs = book.map(|b| {
            let input = crate::detail::Book {
                walls: b.walls.clone(),
                windows: b.windows.clone(),
                types: b.types.clone(),
                oeffnungen: b.oeffnungen.clone(),
                freiraeume: b.freiraeume.clone(),
                glaswaende: b.glaswaende.clone(), // BIM-39
                durchbrueche: b.durchbrueche.clone(), // KOD-06
                ..Default::default()
            };
            layers = crate::schichten::modell(&parts, &input);
            for (id, w) in &mut layers {
                // BIM-46: Bogen, Enddicke und schräge Laibung im Grundriss.
                if let Some(teile) = crate::baukoerper::wandform::schichtung::plan(b, &parts, *id, &w.teile) {
                    w.teile = teile;
                }
                w.teile.retain(|t| t.im_plan);
                w.teile.shrink_to_fit();
            }
            (input.walls, input.windows, input.types)
        });
        let einbau = book.map(|b| (b.oeffnungen.clone(), b.freiraeume.clone(), b.glaswaende.clone()));
        let durchbrueche = book.map(|b| b.durchbrueche.clone()).unwrap_or_default();
        let mut walls = HashMap::new();
        let mut nodes = HashMap::<Corner, Vec<usize>>::new();
        let mut next = Vec::new();
        for (index, i) in parts
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.kind == Kind::Wall)
        {
            walls.insert(i.id, index);
            for pt in [i.a, i.b] {
                nodes.entry(key(pt)).or_default().push(next.len());
                next.push(0);
            }
        }
        // Einzelne und doppelte Wandenden brauchen unabhängig vom Zoom
        // keine Winkelsortierung. Verzweigungen bleiben ansichtsabhängig.
        let mut forks = Vec::new();
        for (&q, arms) in &nodes {
            match arms.as_slice() {
                &[a] => next[a ^ 1] = a,
                &[a, b] => {
                    next[a ^ 1] = b;
                    next[b ^ 1] = a;
                }
                _ => forks.push(q),
            }
        }
        let bogen = book.map(|b| crate::baukoerper::wandform::schichtung::Planlage::neu(b, &parts)).unwrap_or_default();
        Self {
            parts,
            specs,
            bogen,
            einbau,
            durchbrueche,
            formen: book.map(|b| b.volumes.forms.clone()).unwrap_or_default(),
            layers,
            walls,
            nodes,
            next,
            forks,
        }
    }
    fn get(p: &Painter, doc: &Doc, book: Option<&crate::detail::Book>) -> Arc<Self> {
        // Zwei sichtbare Grundrisse dürfen sich nicht pro Bild gegenseitig verdrängen.
        let id = eframe::egui::Id::new(("planbild/aufbau", book.is_some()));
        let mut recent = p.ctx().data(|d| d.get_temp::<Vec<Arc<Self>>>(id)).unwrap_or_default();
        if let Some(index)=recent.iter().position(|old|old.matches(doc,book)) {
            return recent[index].clone();
        }
        let model = Arc::new(Self::new(doc, book));
        recent.insert(0,model.clone());
        recent.truncate(2);
        p.ctx().data_mut(|d| d.insert_temp(id, recent));
        model
    }
    fn host(&self, i: &Item) -> Option<&Item> {
        if i.host == 0 {
            None
        } else {
            self.walls.get(&i.host).map(|&ix| &self.parts.items[ix])
        }
    }
    fn network(&self, view: View) -> Network<'_> {
        let mut rays = Vec::with_capacity(self.next.len());
        for i in self.parts.items.iter().filter(|i| i.kind == Kind::Wall) {
            let a = view.pos(i.a);
            let b = view.pos(i.b);
            let u = (b - a).normalized();
            let half = (i.thick as f32 * view.scale * 0.5).max(0.85);
            rays.push(Ray { a, dir: u, half });
            rays.push(Ray {
                a: b,
                dir: -u,
                half,
            });
        }
        Network { model: self, rays }
    }
}
struct Network<'a> {
    model: &'a Model,
    rays: Vec<Ray>,
}
impl Network<'_> {
    fn end(&self, q: Pt, dir: Vec2) -> f32 {
        // Rechtwinklige Außenkanten bündig bis zur Außenfläche des Nachbarn führen.
        self.model
            .nodes
            .get(&key(q))
            .into_iter()
            .flatten()
            .map(|&k| self.rays[k])
            .filter(|r| r.dir.dot(dir).abs() < 0.0001)
            .map(|r| r.half)
            .fold(0., f32::max)
    }
    fn floors(&self, p: &Painter) {
        if self.rays.len() < 6 {
            return;
        }
        let mut next = self.model.next.clone();
        let mut arms = Vec::new();
        for q in &self.model.forks {
            arms.clone_from(&self.model.nodes[q]);
            arms.sort_by(|&a, &b| {
                let v = self.rays[a].dir;
                let w = self.rays[b].dir;
                v.y.atan2(v.x).total_cmp(&w.y.atan2(w.x))
            });
            for (j, &k) in arms.iter().enumerate() {
                next[k ^ 1] = arms[(j + arms.len() - 1) % arms.len()];
            }
        }
        let clip = p.clip_rect();
        let mut ring = Vec::new();
        let mut mesh = Mesh::default();
        for start in 0..self.rays.len() {
            if next[start] == usize::MAX {
                continue;
            }
            let mut j = start;
            ring.clear();
            let mut bounds = Rect::NOTHING;
            while next[j] != usize::MAX {
                let a = self.rays[j].a;
                bounds.extend_with(a);
                ring.push(a);
                j = std::mem::replace(&mut next[j], usize::MAX);
            }
            // Ein vollständig außerhalb liegender Rand kann den gesamten
            // Ausschnitt einschließen. Nur den ganzen Umlauf verwerfen.
            if ring.len() < 3 || !bounds.intersects(clip) {
                continue;
            }
            let pivot = ring[0];
            ring.push(pivot);
            let area: f32 = ring
                .windows(2)
                .map(|w| side(w[0] - pivot).dot(w[1] - pivot))
                .sum();
            // Nur im Bildsinn rechts umlaufene Innenflächen. Lose Wandzüge
            // werden in beiden Richtungen durchlaufen und haben keine Fläche.
            if area > 0.5 {
                fill_ring(&mut mesh, &ring, clip);
            }
        }
        if !mesh.indices.is_empty() {
            p.add(Shape::mesh(mesh));
        }
    }
}
/// Horizontale Trapeze bleiben auch bei L-Grundrissen und einspringenden
/// Wänden korrekt. Das gemeinsame Mesh vermeidet sichtbare Fugen.
fn fill_ring(mesh: &mut Mesh, ring: &[Pos2], clip: Rect) {
    fill_segments(mesh, ring.windows(2), clip)
}
pub(crate) fn fill_segments<'a>(
    mesh: &mut Mesh,
    lines: impl Iterator<Item = &'a [Pos2]>,
    clip: Rect,
) {
    let mut edges: Vec<_> = lines
        .filter_map(|s| {
            let (a, b) = if s[0].y < s[1].y {
                (s[0], s[1])
            } else {
                (s[1], s[0])
            };
            if b.y - a.y < 1e-5 || a.y >= clip.max.y || b.y <= clip.min.y {
                None
            } else {
                Some((a, b))
            }
        })
        .collect();
    let mut levels: Vec<f32> = edges
        .iter()
        .flat_map(|(a, b)| [a.y.max(clip.min.y), b.y.min(clip.max.y)])
        .collect();
    levels.sort_by(f32::total_cmp);
    levels.dedup();
    edges.sort_by(|a, b| b.0.y.total_cmp(&a.0.y));
    let mut live: Vec<(Pos2, Pos2)> = Vec::new();
    let mut slices = Vec::new();
    for pair in levels.windows(2) {
        let y = pair[0];
        let end = pair[1];
        live.retain(|(_, b)| b.y > y);
        while edges.last().is_some_and(|(a, _)| a.y <= y) {
            live.push(edges.pop().unwrap());
        }
        slices.clear();
        for &(a, b) in &live {
            let k = (b.x - a.x) / (b.y - a.y);
            slices.push((a.x + (y - a.y) * k, a.x + (end - a.y) * k));
        }
        slices.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
        for seg in slices.chunks_exact(2) {
            let (left, right) = (seg[0], seg[1]);
            if left.0.min(left.1) > clip.max.x || right.0.max(right.1) < clip.min.x {
                continue;
            }
            let n = mesh.vertices.len() as u32;
            for pt in [
                pos2(left.0, y),
                pos2(right.0, y),
                pos2(right.1, end),
                pos2(left.1, end),
            ] {
                mesh.colored_vertex(pt, WHITE);
            }
            mesh.add_triangle(n, n + 1, n + 2);
            mesh.add_triangle(n, n + 2, n + 3);
        }
    }
}

fn wall(p: &Painter, a: Pos2, b: Pos2, half: f32, style: Style) {
    let d = b - a;
    if d.length_sq() < 0.0001 {
        return;
    }
    let v = side(d.normalized());
    let half = half.max(0.85);
    if style != Style::Plain {
        band(p, a, b, v * (half + 3.), style.haze(), Stroke::NONE);
    }
    let ink = style.color(INK);
    if style == Style::Ghost {
        band(p, a, b, v * half, style.haze(), Stroke::new(1.3_f32, ink));
        dashed(p, a, b, ink);
    } else {
        band(p, a, b, v * half, ink, Stroke::NONE);
        if half < 2. {
            line(p, a, b, half * 2., ink);
        }
    }
}
fn opening(
    p: &Painter,
    a: Pos2,
    b: Pos2,
    half: f32,
    window: bool,
    back_swing: bool,
    style: Style,
    frame: Option<(f32, f32, f32, Option<(f32, f32, f32)>)>,
) {
    let len = a.distance(b);
    if len < 0.01 {
        return;
    }
    let u = (b - a) / len;
    let v = if back_swing { -side(u) } else { side(u) };
    let half = half.max(1.4);
    let ink = style.color(if window { GLASS } else { METAL });
    let sw = style.width();
    if frame.is_none() {
        band(p, a, b, v * (half + 0.65), WHITE, Stroke::NONE);
    }
    if style != Style::Plain {
        band(p, a, b, v * (half + 2.), style.haze(), Stroke::NONE);
    }
    if window {
        let (offset, g, gap, division) = frame.unwrap_or((0., half * 0.44, 0., None));
        let g = g.max(1.55);
        let left = a + v * offset + u * gap;
        let right = b + v * offset - u * gap;
        band(
            p,
            left,
            right,
            v * g,
            if style == Style::Plain {
                Col::from_rgb(222, 239, 247)
            } else {
                ICE
            },
            Stroke::new(1.12 * sw, ink),
        );
        for s in [-1., 1.] {
            line(p, a + v * (half * s), b + v * (half * s), 0.84, ink);
        }
        let mid = left + (right - left) * 0.5;
        if g > 4. {
            line(p, left, right, 0.85, ink);
            for q in [left, right] {
                line(p, q - v * g, q + v * g, 2.25 * sw, ink);
            }
        }
        if let Some((post, width, rim)) = division {
            let q = left + u * post;
            for (center, size) in [
                (q, width),
                (left + u * rim * 0.5, rim),
                (right - u * rim * 0.5, rim),
            ] {
                let h = u * (size * 0.5).max(0.45);
                band(p, center - h, center + h, v * g, ink, Stroke::NONE)
            }
        } else if len > 42. {
            line(p, mid - v * g, mid + v * g, 1.6 * sw, ink);
        }
    } else {
        let hinge = a;
        let leaf = hinge + v * len;
        let steps = ((len * 0.62).sqrt() as usize * 3).clamp(16, 90);
        let arc: Vec<_> = (0..=steps)
            .map(|k| {
                let (sin, cos) = (std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32).sin_cos();
                hinge + (u * cos + v * sin) * len
            })
            .collect();
        if style != Style::Plain {
            p.add(Shape::line(arc.clone(), Stroke::new(5.0_f32, style.haze())));
        }
        p.add(Shape::line(
            arc,
            Stroke::new(sw, style.color(Col::from_rgb(118, 141, 159))),
        ));
        let thickness = (len * 0.026).clamp(1.0, 3.8);
        band(
            p,
            hinge,
            leaf,
            u * thickness,
            WHITE,
            Stroke::new(1.22 * sw, ink),
        );
        p.circle_filled(hinge, 2.1, ink);
    }
    for q in [a, b] {
        line(p, q - v * half, q + v * half, 1.45 * sw, ink);
    }
}

fn dimension(p: &Painter, a: Pos2, b: Pos2, len: f64, style: Style, labels: &mut Vec<Rect>) {
    if a.distance(b) < 0.001 {
        return;
    }
    let mut u = (b - a).normalized();
    if u.x < 0. || (u.x == 0. && u.y > 0.) {
        u = -u;
    }
    let v = side(u);
    let col = style.color(Col::from_rgb(74, 97, 118));
    let sw = style.width();
    let tick = (u - v) * 4.;
    line(p, a, b, sw, col);
    for q in [a, b] {
        line(p, q - v * 6., q + v * 6., 0.9 * sw, col);
        line(p, q - tick, q + tick, 1.5 * sw, col);
    }
    let val = if (len * 100. - (len * 100.).round()).abs() < 0.00001 {
        format!("{len:.2} m")
    } else {
        format!("{len:.3} m")
    }
    .replace('.', ",");
    let galley = p.layout_no_wrap(val, FontId::proportional(13.), col);
    let size = galley.size();
    let mid = a + (b - a) * 0.5;
    let clip = p.clip_rect();
    let mut center = mid - v * (size.y * 0.5 + 4.);
    let footprint = vec2(
        u.x.abs() * size.x + v.x.abs() * size.y,
        u.y.abs() * size.x + v.y.abs() * size.y,
    ) + vec2(4., 2.);
    // Ohne gemeinsame Anordnung, etwa in einer Vorschau, bekommen kurze
    // Maßketten versetzte Zahlen statt Überdruck.
    let geordnet = bildschirm::aktiv();
    let versuche: &[f32] = if geordnet { &[] } else { &[1., 2., -1., 3., -2.] };
    for &j in versuche {
        let q = mid
            - v * ((size.y * 0.5 + 4.) * j.signum() + j.signum() * (j.abs() - 1.) * (size.y + 2.));
        let rect = Rect::from_center_size(q, footprint);
        if clip.contains(rect.min)
            && clip.contains(rect.max)
            && !labels.iter().rev().take(64).any(|l| l.intersects(rect))
        {
            center = q;
            break;
        }
    }
    let bounds = Rect::from_center_size(center, footprint);
    if !geordnet && !clip.intersects(bounds) {
        return;
    }
    labels.push(bounds);
    let dx = u * (size.x * 0.5);
    let dy = v * (size.y * 0.5);
    let paper = if style >= Style::Changed {
        ICE
    } else {
        Col::from_white_alpha(241)
    };
    band(
        p,
        center - dx - u * 2.7,
        center + dx + u * 2.7,
        dy + v * 0.7,
        paper,
        Stroke::NONE,
    );
    p.add(TextShape::new(center - dx - dy, galley, col).with_angle(u.y.atan2(u.x)));
}
fn terminal(p: &Painter, a: Pos2, light: bool, scale: f32, style: Style) {
    let r = (scale * if light { 0.12 } else { 0.15 }).max(7.);
    let ink = style.color(if light {
        Col::from_rgb(161, 84, 12)
    } else {
        Col::from_rgb(5, 113, 113)
    });
    let sw = style.width();
    let bg = if style >= Style::Changed || !light {
        ICE
    } else {
        Col::from_rgb(255, 244, 211)
    };
    if style != Style::Plain {
        p.circle_filled(a, r + 5., style.haze());
    }
    if light {
        p.circle(a, r, bg, Stroke::new(1.75 * sw, ink));
        for s in [-1., 1.] {
            let d = vec2(0.707, s * 0.707) * r;
            line(p, a - d, a + d, 1.37 * sw, ink);
        }
    } else {
        band(
            p,
            a - vec2(r, 0.),
            a + vec2(r, 0.),
            vec2(0., r),
            bg,
            Stroke::new(1.58 * sw, ink),
        );
        for s in [-1., 1.] {
            let d = vec2(1., s) * r;
            line(p, a - d, a + d, 1.02 * sw, ink);
        }
        let t = r * 0.44;
        band(
            p,
            a - vec2(t, 0.),
            a + vec2(t, 0.),
            vec2(0., t),
            WHITE,
            Stroke::new(1.22 * sw, ink),
        );
    }
}
fn element(p: &Painter, view: View, i: &Item, half: f32, style: Style, labels: &mut Vec<Rect>) {
    let a = view.pos(i.a);
    let b = view.pos(i.b);
    let ink = style.color(METAL);
    let sw = style.width();
    match i.kind {
        Kind::Wall => wall(p, a, b, half, style),
        Kind::Line => {
            if style != Style::Plain {
                line(p, a, b, 6., style.haze());
            }
            if style == Style::Ghost {
                dashed(p, a, b, ink);
            } else {
                line(p, a, b, 1.65 * sw, ink);
            }
        }
        Kind::Circle => {
            let r = (i.a.dist(i.b) * view.scale as f64) as f32;
            if r < 0.01 {
                return;
            }
            if style != Style::Plain {
                p.circle_stroke(a, r, Stroke::new(6.0_f32, style.haze()));
            }
            if matches!(style, Style::Selected | Style::Ghost) {
                dashed(p, a, b, ink);
            }
            p.circle_stroke(a, r, Stroke::new(1.55 * sw, ink));
            if r > 15. {
                for d in [vec2(3.6, 0.), vec2(0., 3.6)] {
                    line(p, a - d, a + d, 1., ink);
                }
            }
        }
        Kind::Window | Kind::Door => opening(
            p,
            a,
            b,
            half,
            i.kind == Kind::Window,
            i.back_swing,
            style,
            None,
        ),
        Kind::Dim => dimension(p, a, b, i.a.dist(i.b), style, labels),
        Kind::Light | Kind::Air => terminal(p, a, i.kind == Kind::Light, view.scale, style),
    }
}
fn handle(p: &Painter, q: Pos2) {
    p.circle_filled(q, 6.0, WHITE);
    p.circle(q, 4.35, WHITE, Stroke::new(2.15_f32, TEAL));
}

pub fn draw(
    p: &Painter,
    doc: &Doc,
    origin: Pos2,
    scale: f32,
    selected: Option<u32>,
    changed: &[u32],
    hover: Option<u32>,
) {
    draw_inner(p, doc, None, origin, scale, selected, changed, hover);
}

pub fn draw_layers(
    p: &Painter,
    doc: &Doc,
    book: &crate::detail::Book,
    origin: Pos2,
    scale: f32,
    selected: Option<u32>,
    changed: &[u32],
    hover: Option<u32>,
) -> Vec<(u32, Rect)> {
    let zahlen = draw_inner(p, doc, Some(book), origin, scale, selected, changed, hover);
    crate::profil::overlay(p, book, origin, scale);
    zahlen
}

fn layer_wall(p: &Painter, w: &crate::schichten::Wand, v: View, style: Style, half: f32) {
    use crate::schichten::Lage;
    let clip = p.clip_rect().expand(8.);
    for t in w.teile.iter().filter(|t| t.im_plan) {
        let corners = t.polygon.map(|x| v.pos(x));
        // Lange Fensterreihen erzeugen viele kurze, separate Wandstreifen.
        // Die Umrisse einschließlich Laibung und Gehrung liegen bereits vor.
        if !clip.intersects(Rect::from_points(&corners)) {
            continue;
        }
        let grey = match t.lage {
            Lage::Massiv => INK,
            Lage::Kern => Col::from_rgb(70, 87, 101),
            Lage::Daemmung => Col::from_rgb(232, 211, 162),
            Lage::Aussen => Col::from_rgb(219, 214, 199),
            Lage::Innen => Col::from_rgb(230, 232, 231),
            Lage::Glas => Col::from_rgb(170, 214, 232), // BIM-39
            Lage::Profil => Col::from_rgb(70, 87, 101),
            Lage::Sturz | Lage::Randbeton | Lage::Randfuss | Lage::Randholz | Lage::Randdaemmung | Lage::Randputz => continue,
        };
        let color = if t.lage == Lage::Glas {
            grey
        } else if half < 3. {
            style.color(INK)
        } else if matches!(t.lage, Lage::Kern | Lage::Massiv | Lage::Profil) {
            style.color(grey)
        } else {
            grey
        };
        let edge = if half < 3. {
            0.25
        } else if t.laibung {
            0.44
        } else {
            0.67
        };
        p.add(Shape::convex_polygon(
            corners.to_vec(),
            color,
            Stroke::new(edge * style.width(), style.color(INK)),
        ));
        if style != Style::Plain {
            p.add(Shape::convex_polygon(
                corners.to_vec(),
                style.haze(),
                Stroke::NONE,
            ));
        }
    }
}

pub(crate) fn draw_inner(
    p: &Painter,
    doc: &Doc,
    book: Option<&crate::detail::Book>,
    origin: Pos2,
    scale: f32,
    selected: Option<u32>,
    changed: &[u32],
    hover: Option<u32>,
) -> Vec<(u32, Rect)> {
    if doc.items.is_empty() || !scale.is_finite() || scale <= 0. {
        return Vec::new();
    }
    let view = View { origin, scale };
    let clip = p.clip_rect().expand(8.);
    let model = Model::get(p, doc, book);
    let network = model.network(view);
    let changed: HashSet<u32> = changed.iter().copied().collect();
    let mut order: [Vec<&Item>; 20] = std::array::from_fn(|_| Vec::new());
    let mut handles = None;
    for item in &doc.items {
        if selected == Some(item.id) {
            handles = Some(item);
        }
        // Die weiteste Maßzahl, der komplette Türbogen und die Markierung
        // von Installationen reichen über die eigentlichen Achsen hinaus.
        // Erst nach dem Ausschnitttest Stil und Zeichenreihenfolge bestimmen.
        let a = view.pos(item.a);
        let b = view.pos(item.b);
        let half = model.host(item).map_or(item.thick, |w| w.thick) as f32 * scale * 0.5;
        // BIM-46: Ein Bogen reicht über die Zeichenachse hinaus.
        let margin = model.bogen.stich as f32 * scale + match item.kind {
            Kind::Door | Kind::Circle => a.distance(b) + half,
            Kind::Light | Kind::Air => (scale * 0.16).max(10.),
            Kind::Dim => 90.,
            _ => half * 2. + 4.,
        };
        if !clip.intersects(Rect::from_two_pos(a, b).expand(margin)) {
            continue;
        }
        let layer = match item.kind {
            Kind::Wall => 0,
            Kind::Window | Kind::Door => 1,
            Kind::Line | Kind::Circle => 2,
            Kind::Light | Kind::Air => 3,
            Kind::Dim => 4,
        };
        let s = if selected == Some(item.id) {
            Style::Selected
        } else if changed.contains(&item.id) {
            Style::Changed
        } else if hover == Some(item.id) {
            Style::Hover
        } else {
            Style::Plain
        };
        order[4 * layer + s as usize].push(item);
    }
    network.floors(p);
    if let Some(b) = book {
        let ix = doc.items.first().map_or(b.index(), |i| b.level(i.id));
        crate::moebel::draw(p, b, ix, |pt| view.pos(pt));
    }
    let mut labels = Vec::new();
    let mut zahlen = Vec::new();
    // Stabile Reihenfolge innerhalb jeder Ebene und jedes Stils wie bisher.
    for (index, items) in order.into_iter().enumerate() {
        if items.is_empty() {
            continue;
        }
        let s = [Style::Plain, Style::Hover, Style::Changed, Style::Selected][index % 4];
        for batch in items.chunk_by(|x, y| x.kind == y.kind) {
            if batch[0].kind == Kind::Line && s == Style::Plain {
                // Eine zusammenhängende Linienfolge in einem Zugriff an den
                // Painter senden. Kein zusätzlicher Shape-Puffer pro Frame.
                p.extend(batch.iter().map(|i| {
                    Shape::line_segment(
                        [view.pos(i.a), view.pos(i.b)],
                        Stroke::new(1.65_f32, METAL),
                    )
                }));
                continue;
            }
            for &i in batch {
                let am_bogen = model.bogen.oeffnung(i); // BIM-46
                let i = am_bogen.as_ref().unwrap_or(i);
                // In der Gesamtansicht wären Leuchte und Auslass sonst größer
                // als der Raum. Nur unmarkierte Elemente vereinfachen.
                if s == Style::Plain && scale < 9.0 && doc.items.len() > 1000 {
                    let a = view.pos(i.a);
                    let b = view.pos(i.b);
                    let w = model.host(i).map_or(i.thick, |wall| wall.thick) as f32 * scale;
                    match i.kind {
                        Kind::Light => {
                            p.circle_filled(
                                a,
                                (scale * 0.32).clamp(0.9, 2.4),
                                Col::from_rgb(161, 84, 12),
                            );
                            continue;
                        }
                        Kind::Air => {
                            p.rect_filled(
                                Rect::from_center_size(
                                    a,
                                    Vec2::splat((scale * 0.65).clamp(1.8, 5.)),
                                ),
                                0,
                                Col::from_rgb(5, 113, 113),
                            );
                            continue;
                        }
                        Kind::Wall if w < 3. && !model.layers.contains_key(&i.id) => {
                            let u = (b - a).normalized();
                            line(
                                p,
                                a - u * network.end(i.a, u),
                                b + u * network.end(i.b, u),
                                w.max(1.15),
                                INK,
                            );
                            continue;
                        }
                        Kind::Window | Kind::Door
                            if a.distance(b) < 22.
                                && w < 4.
                                && !model.layers.contains_key(&i.host) =>
                        {
                            line(p, a, b, w.max(1.15) + 0.9, WHITE);
                            if i.kind == Kind::Window {
                                line(p, a, b, 1.35, GLASS)
                            } else {
                                line(p, a, a + side(b - a) * (i.swing() as f32), 1., METAL)
                            }
                            continue;
                        }
                        _ => {}
                    }
                }
                if i.kind != Kind::Wall && !i.kind.is_opening() {
                    let vorher = labels.len();
                    if i.kind == Kind::Dim {
                        // PLN-07: Die Zahl ordnet die gemeinsame Anordnung.
                        let mitte = view.pos(i.a) + (view.pos(i.b) - view.pos(i.a)) * 0.5;
                        let name = || format!("mass:{}", i.id);
                        bildschirm::gruppe(p, name, Some(mitte), || element(p, view, i, 0., s, &mut labels));
                    } else {
                        element(p, view, i, 0., s, &mut labels);
                    }
                    if i.kind == Kind::Dim && labels.len() > vorher {
                        zahlen.push((i.id, labels[vorher]));
                    }
                    continue;
                }
                let host = model.host(i);
                let half = host.map_or(i.thick, |w| w.thick) as f32 * scale * 0.5;
                let a = view.pos(i.a);
                let b = view.pos(i.b);
                if i.kind == Kind::Wall {
                    if let Some(w) = model.layers.get(&i.id) {
                        layer_wall(p, w, view, s, half);
                        continue;
                    }
                    let u = (b - a).normalized();
                    let start = a - u * network.end(i.a, u);
                    let stop = b + u * network.end(i.b, u);
                    wall(p, start, stop, half, s);
                } else if let Some((w, f)) =
                    host.and_then(|w| model.layers.get(&i.host)?.rahmen.get(&i.id).map(|f| (w, f)))
                {
                    let axis = w.b - w.a;
                    let dir = i.b - i.a;
                    let sign = (dir.x * axis.x + dir.y * axis.y).signum() as f32;
                    let frame = Some((
                        sign * f.mitte as f32 * scale,
                        f.halb as f32 * scale,
                        f.fuge as f32 * scale,
                        f.division.map(|d| {
                            (
                                d.start(sign < 0.) as f32 * scale,
                                d.post as f32 * scale,
                                d.rim as f32 * scale,
                            )
                        }),
                    ));
                    opening(p, a, b, half, true, false, s, frame);
                } else if book.is_some_and(|b| b.oeffnungen.eigenes_symbol(i)) {
                    // BIM-14: Schiebe- und mehrflügelige Türen zeichnet
                    // `crate::oeffnung` ohne den einfachen Drehbogen.
                } else {
                    element(p, view, i, half, s, &mut labels);
                }
            }
        }
    }
    if let Some(i) = handles {
        // BIM-48: Griffe einer Öffnung liegen auf dem Bogen ihrer Wand.
        let am_bogen = model.bogen.oeffnung(i);
        let i = am_bogen.as_ref().unwrap_or(i);
        match i.kind {
            Kind::Light | Kind::Air => {}
            Kind::Circle => handle(p, view.pos(i.b)),
            _ => {
                handle(p, view.pos(i.a));
                handle(p, view.pos(i.b));
            }
        }
    }
    zahlen
}

pub fn ghost(p: &Painter, item: &Item, origin: Pos2, scale: f32) {
    if !scale.is_finite() || scale <= 0. {
        return;
    }
    element(
        p,
        View { origin, scale },
        item,
        item.thick as f32 * scale * 0.5,
        Style::Ghost,
        &mut Vec::new(),
    );
}
