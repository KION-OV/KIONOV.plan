use super::*;
use crate::app::{INK, SUB, TEAL, WHITE};
use dialog::{Editor, Tool};
use eframe::egui::{self, vec2, Align2, Color32, FontId, Pos2, Stroke, Ui, Vec2};
mod hangbild;
mod erdbild; // LAND-06, LAND-07
mod gartenbild; // LAND-09
mod netzbild;
mod wasserbild; // LAND-11
mod wegbild;

#[derive(Clone, Copy)]
pub(super) struct Orbit {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    /// LAND-02 · Verschiebung im Lageplan.
    pan: Vec2,
}
impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: -0.39,
            pitch: 0.87,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }
}
#[derive(Clone, Copy)]
enum Knob {
    Point(usize),
    A,
    B,
    Center,
    Corner,
    Vertex(usize),
    Rotate,
    /// Punkt im Lageplan in der Lage ziehen.
    Lage(usize),
}
pub(super) struct Drag {
    start: Pos2,
    mode: Knob,
    initial: Forms,
    orbit: Orbit,
}
#[derive(Clone, Copy)]
struct Camera {
    mid: Pos2,
    origin: V,
    s: f32,
    c: f32,
    up: f32,
    h: f32,
    k: f32,
}
impl Orbit {
    /// Senkrecht von oben, Norden oben.
    pub(super) fn lageplan() -> Self {
        Self {
            yaw: 0.,
            pitch: std::f32::consts::FRAC_PI_2,
            ..Default::default()
        }
    }
    fn camera(self, r: egui::Rect, t: &Terrain) -> Camera {
        let (s, c) = self.yaw.sin_cos();
        let (up, h) = self.pitch.sin_cos();
        let (origin, w, hgt, z) = bounds(t);
        let size = (w as f32 * c.abs() + hgt as f32 * s.abs()).max(0.5);
        let height = (hgt as f32 * c.abs() + w as f32 * s.abs()).max(0.5);
        Camera {
            mid: r.center() + self.pan,
            origin,
            s,
            c,
            up,
            h,
            k: self.zoom
                * ((r.width() - 34.).max(60.) / size)
                    .min((r.height() - 54.).max(60.) / (up * height + z.max(6.) as f32 * h)),
        }
    }
}
impl Camera {
    fn project(&self, [x, y, z]: V) -> Pos2 {
        let (x, y, z) = (
            (x - self.origin[0]) as f32,
            (y - self.origin[1]) as f32,
            (z - self.origin[2]) as f32,
        );
        self.mid
            + vec2(
                self.c * x - self.s * y,
                self.up * (self.s * x + self.c * y) - self.h * z,
            ) * self.k
    }
    fn depth(&self, [x, y, z]: V) -> f32 {
        (self.s * (x - self.origin[0]) as f32 + self.c * (y - self.origin[1]) as f32) * self.h
            + (z - self.origin[2]) as f32 * self.up
    }
    fn delta(&self, d: Vec2) -> Pt {
        let (x, y) = (d.x / self.k, d.y / (self.k * self.up));
        Pt::new(
            (self.c * x + self.s * y) as f64,
            (-self.s * x + self.c * y) as f64,
        )
    }
}
// Schnitt des Mausstrahls mit der vordersten sichtbaren Dreiecksfläche.
fn pick(cam: Camera, at: Pos2, faces: &[Facet]) -> Option<V> {
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    faces
        .iter()
        .filter_map(|f| {
            let [a, b, c] = f.v.map(|q| cam.project(q));
            let den = cross(b - a, c - a);
            if den.abs() < 1e-6 {
                return None;
            }
            let u = cross(at - a, c - a) / den;
            let v = cross(b - a, at - a) / den;
            if u < 0. || v < 0. || u + v > 1. {
                return None;
            }
            Some(std::array::from_fn(|i| {
                f.v[0][i] + u as f64 * (f.v[1][i] - f.v[0][i]) + v as f64 * (f.v[2][i] - f.v[0][i])
            }))
        })
        .max_by(|a, b| cam.depth(*a).total_cmp(&cam.depth(*b)))
}
fn move_knob(
    params: &mut Forms,
    drag: &Drag,
    delta: Vec2,
    cam: Camera,
    tool: Tool,
    t: &Terrain,
    item: usize,
) {
    let shift = cam.delta(delta);
    let xy = |p: Pt| {
        let p = p + shift;
        let round = |n: f64| (n * 100.).round().clamp(-1e7, 1e7) / 100.;
        Pt::new(round(p.x), round(p.y))
    };
    match drag.mode {
        Knob::Point(i) => {
            let start = drag.initial.changes.get(&i).copied().unwrap_or(0);
            let mm = (start as f32 - delta.y / (cam.k * cam.h) * 1000.)
                .round()
                .clamp(-5000., 5000.) as i32;
            if mm == 0 {
                params.changes.remove(&i);
            } else {
                params.changes.insert(i, mm);
            }
        }
        Knob::A | Knob::B => {
            let first = matches!(drag.mode, Knob::A);
            if tool == Tool::Bank {
                if let Some(mut b) = drag.initial.slope.get(item).copied() {
                    let i = if first { &mut b.a } else { &mut b.b };
                    let target = xy(t.points[*i].p);
                    if let Some(j) =
                        (0..t.points.len())
                            .filter(|&j| movable(t, j))
                            .min_by(|&a, &b| {
                                target
                                    .dist(t.points[a].p)
                                    .total_cmp(&target.dist(t.points[b].p))
                            })
                    {
                        *i = j;
                        if span(t, b.a, b.b).is_ok() {
                            params.slope[item] = b;
                        }
                    }
                }
            } else if let Some(mut w) = drag.initial.wall.get(item).copied() {
                if first {
                    w.a = xy(w.a)
                } else {
                    w.b = xy(w.b)
                }
                params.wall[item] = w;
            }
        }
        Knob::Vertex(i) => {
            if let Some(mut q) = drag.initial.pit.get(item).cloned() {
                if let Some(p) = q.outline.get_mut(i) {
                    *p = xy(*p);
                    q.resize_bounds();
                    params.pit[item] = q;
                }
            }
        }
        Knob::Center | Knob::Corner => {
            if let Some(mut q) = drag.initial.pit.get(item).cloned() {
                if matches!(drag.mode, Knob::Center) {
                    let delta = xy(q.center) - q.center;
                    q.center = q.center + delta;
                    for p in &mut q.outline {
                        *p = *p + delta;
                    }
                    q.bau_schieben(delta);
                } else {
                    q.width = (q.width + 2. * shift.x).clamp(0.25, 24.);
                    q.length = (q.length + 2. * shift.y).clamp(0.25, 24.);
                }
                params.pit[item] = q;
            }
        }
        // Lage und Drehung behandelt die Ansicht selbst.
        Knob::Rotate | Knob::Lage(_) => {}
    }
}
fn projected_faces(ui: &Ui, r: egui::Rect, cam: Camera, ground: &[Facet], walls: &[Facet]) {
    let pen = ui.painter_at(r);
    let mut list = ground
        .iter()
        .chain(walls)
        .map(|t| (t.v.iter().map(|&q| cam.depth(q)).sum::<f32>(), t))
        .collect::<Vec<_>>();
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Gemeinsame Dreiecksliste ohne polygonweise Konturen. Bei spitzen
    // Winkeln würden die Gehrungen weit über die Grundstücksgrenze ragen.
    let mut mesh = egui::Mesh::default();
    for (_, f) in list {
        let pts = f.v.map(|q| cam.project(q));
        let n = normal(f.v[0], f.v[1], f.v[2]);
        let shade = (0.80 + 0.20 * dot(n, [-0.45, 0.5, 0.77]) / norm(n).max(1e-8)).clamp(0.6, 1.);
        let [a, b, c] = f.rgb.map(|v| (f64::from(v) * shade) as u8);
        let color = Color32::from_rgb(a, b, c);
        let first = mesh.vertices.len() as u32;
        for pt in pts {
            mesh.colored_vertex(pt, color);
        }
        mesh.add_triangle(first, first + 1, first + 2);
    }
    pen.add(egui::Shape::mesh(mesh));
}
impl Editor {
    fn profile(&self, ui: &Ui, r: egui::Rect) {
        let pen = ui.painter_at(r);
        let x = self.section_x;
        let facets = self.current.soil.section(x);
        if facets.is_empty() {
            pen.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Kein Profil an dieser Stelle",
                FontId::proportional(14.),
                INK,
            );
            return;
        }
        let mut y0 = f64::INFINITY;
        let mut y1 = f64::NEG_INFINITY;
        let mut z0 = f64::INFINITY;
        let mut z1 = f64::NEG_INFINITY;
        for v in facets.iter().flat_map(|f| f.v) {
            y0 = y0.min(v[1]);
            y1 = y1.max(v[1]);
            z0 = z0.min(v[2]);
            z1 = z1.max(v[2]);
        }
        let area = r.shrink2(vec2(48., 58.));
        if area.width() < 1. || area.height() < 1. {
            return;
        }
        let scale = (area.width() / (y1 - y0).max(0.01) as f32)
            .min(area.height() / (z1 - z0).max(0.01) as f32);
        let xy = |y: f64, z: f64| {
            area.center() + vec2((y - (y1 + y0) / 2.) as f32, ((z1 + z0) / 2. - z) as f32) * scale
        };
        let font = FontId::proportional(12.);
        let steps = if r.width() > 560. { 5 } else { 2 };
        for i in 0..=steps {
            let d = i as f64 / steps as f64;
            let y = y0 + d * (y1 - y0);
            let z = z0 + d * (z1 - z0);
            pen.line_segment(
                [xy(y0, z), xy(y1, z)],
                Stroke::new(1_f32, Color32::from_black_alpha(28)),
            );
            pen.text(
                xy(y0, z) - vec2(4., 0.),
                Align2::RIGHT_CENTER,
                format!("{z:.1}"),
                font.clone(),
                SUB,
            );
            pen.text(
                xy(y, z0) + vec2(0., 8.),
                Align2::CENTER_TOP,
                format!("{y:.1}"),
                font.clone(),
                SUB,
            );
        }
        let mut mesh = egui::Mesh::default();
        for f in &facets {
            let [a, b, c] = f.rgb;
            let idx = mesh.vertices.len() as u32;
            for p in f.v {
                mesh.colored_vertex(xy(p[1], p[2]), Color32::from_rgb(a, b, c));
            }
            mesh.add_triangle(idx, idx + 1, idx + 2);
        }
        pen.add(egui::Shape::mesh(mesh));
        // Schnitt der tatsächlich ausgehobenen Oberfläche mit der Profilebene.
        if let Some(step) = self.current.dig.as_ref().and_then(|d| {
            d.steps
                .iter()
                .find(|q| q.phase == self.phase)
                .or_else(|| d.steps.last())
        }) {
            let clip =
                pen.with_clip_rect(egui::Rect::from_two_pos(xy(y0, z0), xy(y1, z1)).intersect(r));
            for face in &step.mesh {
                let mut hits = vec![];
                for i in 0..3 {
                    let a = face.v[i];
                    let b = face.v[(i + 1) % 3];
                    if (a[0] <= x && x < b[0]) || (b[0] <= x && x < a[0]) {
                        let t = (x - a[0]) / (b[0] - a[0]);
                        hits.push(xy(a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2])));
                    }
                }
                if hits.len() == 2 {
                    clip.line_segment([hits[0], hits[1]], Stroke::new(2.4_f32, INK));
                }
            }
            pen.text(
                r.center_bottom() - vec2(0., 9.),
                Align2::CENTER_BOTTOM,
                format!("Dunkle Linie · Oberfläche nach Phase {}", step.phase),
                font.clone(),
                INK,
            );
        }
        pen.text(
            r.center_top() + vec2(0., 8.),
            Align2::CENTER_TOP,
            format!("X = {x:.2} m   ·   Y / Höhe in m"),
            FontId::proportional(15.),
            INK,
        );
    }
    pub(super) fn viewport(&mut self, ui: &mut Ui, interactive: bool) {
        let (r, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let pen = ui.painter_at(r);
        let hover = response.hover_pos();
        let plan = self.im_lageplan();
        let rad = (ui.input(|i| i.smooth_scroll_delta.y) * 0.0015).exp();
        if let (true, Some(at)) = (plan, hover) {
            // Der Ort unter dem Zeiger bleibt beim Zoomen stehen.
            let o = &mut self.netz.plan;
            let zoom = (o.zoom * rad).clamp(0.55, 20.);
            let weg = at - r.center();
            o.pan = weg - (weg - o.pan) * (zoom / o.zoom);
            o.zoom = zoom;
        } else if response.hovered() {
            self.camera.zoom = (self.camera.zoom * rad).clamp(0.55, 3.);
        }
        let orbit = self.blick();
        #[cfg(test)]
        {
            self.netz.bild = r;
        }
        let mut cam = orbit.camera(r, &self.before.surface);
        let mut auftrag = None;
        let mut wegpunkt = None;
        let mut gartenpunkt = None;
        if self.tool == Tool::Layers && !self.review {
            if self.erdbau.bohrschnitt {
                self.bohrschnitt_malen(ui, r);
                return;
            }
            if self.section {
                self.profile(ui, r);
                return;
            }
            if self.current.soil.mesh.is_empty() {
                pen.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "Kein interpolierbarer Bereich",
                    FontId::proportional(16.),
                    SUB,
                );
                return;
            }
            let mut bottom = f64::INFINITY;
            let mut top = f64::NEG_INFINITY;
            for f in &self.current.soil.mesh {
                for v in f.v {
                    bottom = bottom.min(v[2]);
                    top = top.max(v[2]);
                }
            }
            cam.origin[2] = (bottom + top) * 0.5;
            let half = self
                .current
                .soil
                .mesh
                .iter()
                .flat_map(|f| f.v)
                .map(|p| (cam.project(p).y - cam.mid.y).abs())
                .fold(1., f32::max);
            cam.k *= ((r.height() - 54.).max(60.) * 0.5 * self.camera.zoom / half).min(1.);
            projected_faces(ui, r, cam, &self.current.soil.mesh, &[]);
            for (i, b) in self.params.bores.iter().enumerate() {
                if let Some(z) = self
                    .base
                    .land
                    .as_ref()
                    .and_then(|t| t.height(&self.stock_tin, b.at))
                {
                    let pos = cam.project(v(b.at, z));
                    pen.circle_filled(pos, 4., INK);
                    pen.text(
                        pos - vec2(0., 6.),
                        Align2::CENTER_BOTTOM,
                        format!("B{}", i + 1),
                        FontId::proportional(13.),
                        INK,
                    );
                }
            }
            if response.dragged() {
                let delta = response.drag_delta();
                self.camera.yaw += delta.x * 0.008;
                self.camera.pitch = (self.camera.pitch + delta.y * 0.008).clamp(0.10, 1.39);
            }
            pen.text(
                r.left_bottom() - vec2(-5., 6.),
                Align2::LEFT_BOTTOM,
                "Ziehen · Drehen     Rad · Zoom",
                FontId::proportional(12.),
                SUB,
            );
            return;
        }
        let data = if self.original_view {
            &self.before
        } else {
            &self.current
        };
        let ground = &data.surface;
        let dig = data
            .dig
            .as_ref()
            .filter(|_| self.excavation && !self.original_view);
        let faces = dig.map_or(data.terrain.as_slice(), |d| {
            d.steps
                .iter()
                .find(|q| q.phase == self.phase)
                .map_or(d.mesh.as_slice(), |s| s.mesh.as_slice())
        });
        let mauern = dig.map(|_| self.mauern_im_aushub(data));
        projected_faces(ui, r, cam, faces, mauern.as_ref().unwrap_or(&data.wall));
        let point = |i: usize| {
            let n = &ground.points[i];
            cam.project(v(n.p, n.z))
        };
        let stroke = |p: Pos2, q: Pos2, w: f32, col: Color32| {
            pen.line_segment([p, q], Stroke::new(w, col));
        };
        if dig.is_none() {
            if self.grid {
                for tri in faces {
                    let [a, b, c] = tri.v.map(|q| cam.project(q));
                    for (p, q) in [(a, b), (b, c), (c, a)] {
                        stroke(p, q, 0.65, Color32::from_black_alpha(32));
                    }
                }
            }
            // Grundlinien der tatsächlichen EG-Wände als Orientierung.
            for &(a, b) in &self.walls {
                stroke(
                    cam.project(v(a, data.site.datum)),
                    cam.project(v(b, data.site.datum)),
                    1.6,
                    Color32::from_black_alpha(128),
                );
            }
        }
        let lauf = crate::text::bildschirm::beginnen(&pen); // PLN-07
        if dig.is_none() {
            let forms = if self.original_view {
                &self.original
            } else {
                &self.params
            };
            for &[a, b] in &forms.edges {
                if a < ground.points.len() && b < ground.points.len() {
                    stroke(point(a), point(b), 2.5, TEAL);
                }
            }
            if self.tool == Tool::Bore {
                for (i, b) in forms.bores.iter().enumerate() {
                    if let Some(z) = ground.height(&data.tin, b.at) {
                        let a = cam.project(v(b.at, z));
                        pen.circle_filled(a, 6., if i == self.item { TEAL } else { INK });
                        pen.text(
                            a + vec2(8., -6.),
                            Align2::LEFT_BOTTOM,
                            format!("B{}", i + 1),
                            FontId::proportional(14.),
                            INK,
                        );
                    }
                }
            }
        }
        if dig.is_none() {
            self.netz_malen(&pen, cam, data);
            self.hang_malen(&pen, cam, data);
            self.wege_malen(&pen, cam, data);
            self.garten_malen(&pen, cam, data);
            self.wasser_malen(&pen, cam, data);
        }
        self.erdbau_malen(&pen, cam, data, dig.is_some());
        lauf.ordnen(&pen, None);
        let mut handles = vec![];
        if interactive && self.drawing.is_none() && (self.tool == Tool::Pit) == self.excavation {
            match self.tool {
                Tool::Bore
                | Tool::Layers
                | Tool::Phases
                | Tool::Proof
                | Tool::Contour
                | Tool::Hole
                | Tool::Zone
                | Tool::Query
                | Tool::Wege
                | Tool::Garten
                | Tool::Wasser => {}
                Tool::Hang => {
                    let hilf = self.params.hilfspunkte();
                    let frei = (0..data.ansprechbar).filter(|i| !hilf.contains(i));
                    handles.extend(frei.map(|i| (point(i), Knob::Point(i), "")));
                }
                Tool::Point | Tool::Edge => {
                    let hilf = self.params.hilfspunkte();
                    for i in (0..data.ansprechbar).filter(|i| !hilf.contains(i)) {
                        if (self.tool == Tool::Edge || self.params.gesperrt(data, i).is_none())
                            && !self.placing
                        {
                            let knob = if plan && self.tool == Tool::Point {
                                Knob::Lage(i)
                            } else {
                                Knob::Point(i)
                            };
                            handles.push((point(i), knob, ""))
                        }
                    }
                }
                Tool::Bank => {
                    if let Some(b) = self.params.slope.get(self.item) {
                        let [a, d] = [point(b.a), point(b.b)];
                        let (p, q) = (ground.points[b.a].p, ground.points[b.b].p);
                        let corner = |r| {
                            cam.project(v(
                                r,
                                ground.height(&data.tin, r).unwrap_or(self.base.datum),
                            ))
                        };
                        let b1 = corner(Pt::new(q.x, p.y));
                        let b2 = corner(Pt::new(p.x, q.y));
                        pen.add(egui::Shape::closed_line(
                            vec![a, b1, d, b2],
                            Stroke::new(2_f32, TEAL),
                        ));
                        handles.extend([(a, Knob::A, "A"), (d, Knob::B, "B")]);
                    }
                }
                Tool::Wall => {
                    if let Some(w) = self.params.wall.get(self.item) {
                        for (p, k, label) in [(w.a, Knob::A, "A"), (w.b, Knob::B, "B")] {
                            // Bezugspunkt ist die Achse am Fuß, unabhängig von Mauerdicke und Höhe.
                            let z = ground.height(&data.tin, p).unwrap_or(self.base.datum);
                            handles.push((cam.project(v(p, z)), k, label));
                        }
                    }
                }
                Tool::Pit => {
                    if let Some(q) = self.params.pit.get(self.item) {
                        let z = q.floor(self.current.site.datum);
                        let corners = q
                            .ring()
                            .iter()
                            .map(|&p| cam.project(v(p, z)))
                            .collect::<Vec<_>>();
                        pen.add(egui::Shape::closed_line(
                            corners.clone(),
                            Stroke::new(2_f32, INK),
                        ));
                        handles.push((cam.project(v(q.center, z)), Knob::Center, "M"));
                        if q.outline.is_empty() {
                            handles.push((corners[2], Knob::Corner, "↔"));
                        } else {
                            for (i, p) in corners.into_iter().enumerate() {
                                handles.push((p, Knob::Vertex(i), ""));
                            }
                        }
                    }
                }
            }
        }
        let nearest = |at: Pos2| {
            handles
                .iter()
                .filter(|(p, _, _)| p.distance(at) < 12.)
                .min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)))
                .copied()
        };
        let mass = cam.punktmass(ground);
        for &(p, knob, name) in &handles {
            let active = match knob {
                Knob::Point(j) if self.tool == Tool::Edge => self.edge_from == Some(j),
                Knob::Point(j) if self.tool == Tool::Hang => self.hang.auswahl.contains(&j),
                Knob::Point(j) | Knob::Lage(j) => j == self.point,
                Knob::Vertex(i) => i == self.corner,
                _ => true,
            };
            let near = hover.is_some_and(|q| q.distance(p) < 11.);
            pen.circle_filled(
                p,
                if active || near { 6.5 } else { 3.5 * mass },
                if active || near { TEAL } else { WHITE },
            );
            pen.circle_stroke(
                p,
                if active || near { 6.5 } else { 3.5 * mass },
                Stroke::new(
                    if active || near { 1.4 } else { 1.4 * mass },
                    if active { WHITE } else { INK },
                ),
            );
            if active || near {
                let title = if let Knob::Point(i) | Knob::Lage(i) = knob {
                    format!("{} · {:.2} m", ground.points[i].code, ground.points[i].z)
                } else {
                    if let Knob::Vertex(i) = knob {
                        format!("E{}", i + 1)
                    } else {
                        name.into()
                    }
                };
                let text = pen.layout_no_wrap(title, FontId::proportional(12.), WHITE);
                let pos = p + vec2(8., -23.);
                pen.rect_filled(
                    egui::Rect::from_min_size(pos, text.size()).expand(3.),
                    4.,
                    INK,
                );
                pen.galley(pos, text, WHITE);
            }
        }
        if response.clicked() && interactive {
            let rast = hover.and_then(|m| self.raste(cam, m));
            let ort = rast.or_else(|| {
                let [x, y, _] = hover.and_then(|m| pick(cam, m, faces))?;
                Some(Pt::new(
                    (x * 1000.).round() / 1000.,
                    (y * 1000.).round() / 1000.,
                ))
            });
            if let Some(poly) = &mut self.drawing {
                if let Some(p) = ort {
                    if poly.len() < 64 && poly.iter().all(|q| q.dist(p) > 0.001) {
                        poly.push(p);
                    }
                }
            } else if self.placing && !self.excavation {
                auftrag = ort.map(|p| netz::Eingriff::PunktSetzen {
                    x: p.x,
                    y: p.y,
                    hoehe: None,
                });
            } else if matches!(self.tool, Tool::Wege | Tool::Wasser) {
                wegpunkt = ort;
            } else if self.tool == Tool::Garten {
                gartenpunkt = ort;
            } else if self.tool == Tool::Query {
                if let Some(p) = ort {
                    let v = &mut self.netz.messung;
                    if v.len() < 32 && v.last().is_none_or(|q| q.dist(p) > 0.005) {
                        v.push(p);
                    }
                }
            } else if let Some((_, Knob::Point(i) | Knob::Lage(i), _)) = hover.and_then(nearest) {
                if self.tool == Tool::Hang {
                    self.hang.waehle(i);
                } else if self.tool == Tool::Edge {
                    if let Some(a) = self.edge_from.take() {
                        if a != i {
                            let [von, bis] = [a, i].map(|k| ground.points[k].code.clone());
                            auftrag = Some(netz::Eingriff::KanteErzwingen {
                                von,
                                bis,
                                verbinden: false,
                            });
                        }
                    } else {
                        self.edge_from = Some(i)
                    }
                } else {
                    self.point = i;
                }
            } else if let Some((_, Knob::Vertex(i), _)) = hover.and_then(nearest) {
                self.corner = i;
            } else if self.tool == Tool::Edge {
                self.netz.kante = hover.and_then(|m| self.kante_unter(cam, m));
                self.netz.diagonale = hover
                    .filter(|_| self.netz.kante.is_none())
                    .and_then(|m| self.diagonale_unter(cam, m));
            }
        }
        let farbe = self.zeichenfarbe();
        if let Some(poly) = &self.drawing {
            let path = poly
                .iter()
                .map(|&p| cam.project(v(p, ground.height(&data.tin, p).unwrap_or(self.base.datum))))
                .collect::<Vec<_>>();
            for edge in path.windows(2) {
                stroke(edge[0], edge[1], 2.5, farbe);
            }
            for (i, &p) in path.iter().enumerate() {
                pen.circle_filled(p, 5., farbe);
                pen.text(
                    p + vec2(5., -8.),
                    Align2::LEFT_BOTTOM,
                    format!("{}", i + 1),
                    FontId::proportional(14.),
                    INK,
                );
            }
            if let (Some(q), Some(at)) = (path.last(), hover) {
                stroke(*q, at, 1.5, farbe);
            }
            let offen =
                self.netz.art == Some(dialog::netzwerk::Art::Hoehenlinie) && !self.netz.geschlossen;
            if path.len() > 2 && !offen {
                stroke(path[0], *path.last().unwrap(), 1., INK);
            }
        }
        if response.drag_started() {
            if let Some(start) = ui.input(|i| i.pointer.press_origin()) {
                let mode = if matches!(
                    self.tool,
                    Tool::Edge | Tool::Hang | Tool::Wege | Tool::Garten | Tool::Wasser
                ) {
                    Knob::Rotate
                } else {
                    nearest(start).map_or(Knob::Rotate, |q| q.1)
                };
                if let Knob::Point(i) | Knob::Lage(i) = mode {
                    self.point = i;
                }
                self.drag = Some(Drag {
                    start,
                    mode,
                    initial: self.params.clone(),
                    orbit,
                });
            }
        }
        if response.dragged() || response.drag_stopped() {
            if let (Some(d), Some(at)) = (&self.drag, response.interact_pointer_pos()) {
                let delta = at - d.start;
                if plan && matches!(d.mode, Knob::Rotate) {
                    self.netz.plan.pan = d.orbit.pan + delta;
                } else if let (Knob::Lage(i), true) = (d.mode, interactive) {
                    let n = self.current.grund.points.len();
                    let alt = if i < n {
                        let fest = self.current.grund.points[i].p;
                        d.initial.moves.get(&i).copied().unwrap_or(fest)
                    } else {
                        d.initial.nodes.get(i - n).map_or(Pt::default(), |q| q.p)
                    };
                    let cm = |x: f64| (x * 100.).round() / 100.;
                    let um = cam.delta(delta);
                    // Ohne Weg bleibt die gemessene Lage auf den Millimeter erhalten.
                    let ziel = if delta == Vec2::ZERO {
                        alt
                    } else {
                        Pt::new(cm(alt.x + um.x), cm(alt.y + um.y))
                    };
                    self.params.lege(&self.current.grund, i, ziel);
                } else if matches!(d.mode, Knob::Rotate) {
                    self.camera.yaw = d.orbit.yaw + delta.x * 0.008;
                    self.camera.pitch = (d.orbit.pitch + delta.y * 0.008).clamp(0.35, 1.39);
                } else if interactive {
                    if let Knob::Vertex(i) = d.mode {
                        self.corner = i;
                    }
                    move_knob(
                        &mut self.params,
                        d,
                        delta,
                        cam,
                        self.tool,
                        ground,
                        self.item,
                    );
                }
            }
        }
        if response.drag_stopped() {
            self.drag = None
        }
        pen.text(
            r.left_bottom() - vec2(-5., 6.),
            Align2::LEFT_BOTTOM,
            if plan && self.tool == Tool::Point {
                "Ziehen · Verschieben     Rad · Zoom     Punkt ziehen · Lage"
            } else if plan {
                "Ziehen · Verschieben     Rad · Zoom"
            } else if r.width() > 450. {
                "Ziehen · Drehen     Rad · Zoom     Griffe · Bearbeiten"
            } else {
                "Ziehen · Drehen     Rad · Zoom"
            },
            FontId::proportional(12.),
            SUB,
        );
        let n = vec2(cam.s, -cam.up * cam.c);
        let center = r.right_top() + vec2(-32., 35.);
        pen.arrow(center, n.normalized() * 19., Stroke::new(1.6_f32, INK));
        pen.text(
            center + n.normalized() * 28.,
            Align2::CENTER_CENTER,
            "N",
            FontId::proportional(12.),
            INK,
        );
        if let Some(p) = wegpunkt {
            if self.tool == Tool::Wasser {
                self.wasser_klick(p);
            } else {
                self.weg_klick(p);
            }
        }
        if let Some(p) = gartenpunkt {
            self.garten_klick(p);
        }
        if let Some(e) = auftrag {
            let setzt = matches!(e, netz::Eingriff::PunktSetzen { .. });
            if self.eingriff(&e) && setzt {
                self.placing = false;
                self.point = self.current.grund.points.len() + self.params.nodes.len() - 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Rect};

    fn frame(e: &mut Editor, c: &Context, events: Vec<Event>) -> Camera {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1050., 750.));
        let input = RawInput {
            screen_rect: Some(rect),
            events,
            ..Default::default()
        };
        let mut cam = None;
        let _ = c.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                cam = Some(
                    e.camera
                        .camera(ui.available_rect_before_wrap(), &e.before.surface),
                );
                e.viewport(ui, true);
            });
        });
        cam.unwrap()
    }
    fn drag(e: &mut Editor, c: &Context, start: Pos2, end: Pos2) {
        let click = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        frame(e, c, vec![Event::PointerMoved(start)]);
        frame(e, c, vec![click(start, true)]);
        frame(e, c, vec![Event::PointerMoved(end)]);
        frame(e, c, vec![click(end, false)]);
        assert!(e.drag.is_none());
        e.current = Study::prepare(&e.base, &e.params).unwrap();
    }
    #[test]
    fn hanghaus_freie_grube_per_maus() {
        let (doc, book) = project().unwrap();
        let mut p = Plan::new(&Default::default());
        p.show_hill(doc, book);
        let mut e = Editor::new(&p).unwrap();
        let c = Context::default();
        let cam = frame(&mut e, &c, vec![]);
        let click = |e: &mut Editor, pos| {
            frame(e, &c, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    e,
                    &c,
                    vec![Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            e.current = Study::prepare(&e.base, &e.params).unwrap();
        };
        e.start_outline();
        for q in [
            Pt::new(1., 2.),
            Pt::new(8., 2.),
            Pt::new(8., 5.),
            Pt::new(5., 5.),
            Pt::new(5., 8.),
            Pt::new(1., 8.),
        ] {
            let at = cam.project(v(q, e.current.surface.height(&e.current.tin, q).unwrap()));
            click(&mut e, at);
            assert!(e.drawing.as_ref().unwrap().last().unwrap().dist(q) < 0.001);
        }
        e.finish_outline().unwrap();
        assert_eq!(e.params.pit.last().unwrap().outline.len(), 6);
        assert!(
            Study::prepare(&e.base, &e.params)
                .unwrap()
                .dig
                .unwrap()
                .volume
                > 0.
        );
    }
    #[test]
    fn hanghaus_neue_punkte_und_bruchkante_per_maus() {
        let (doc, book) = project().unwrap();
        let mut p = Plan::new(&Default::default());
        p.show_hill(doc, book);
        let mut e = Editor::new(&p).unwrap();
        let c = Context::default();
        let cam = frame(&mut e, &c, vec![]);
        let click = |e: &mut Editor, pos| {
            frame(e, &c, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    e,
                    &c,
                    vec![Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            e.current = Study::prepare(&e.base, &e.params).unwrap();
        };
        let mut points = vec![];
        for q in [Pt::new(1.25, 4.75), Pt::new(6.5, 7.25)] {
            e.placing = true;
            let at = cam.project(v(q, e.current.surface.height(&e.current.tin, q).unwrap()));
            click(&mut e, at);
            assert!(!e.placing);
            assert!(e.params.nodes.last().unwrap().p.dist(q) < 0.001);
            points.push(at);
        }
        e.tool = Tool::Edge;
        for at in points {
            click(&mut e, at)
        }
        assert_eq!(e.params.edges, vec![[80, 81]]);
        assert!(e
            .current
            .tin
            .iter()
            .any(|e| e.contains(&80) && e.contains(&81)));
        assert_eq!(e.base.land, e.current.site.land);
    }
    #[test]
    fn hanghaus_ziehen_in_der_ansicht() {
        let (doc, book) = project().unwrap();
        let mut p = Plan::new(&Default::default());
        p.show_hill(doc, book);
        let mut e = Editor::new(&p).unwrap();
        let c = Context::default();
        let cam = frame(&mut e, &c, vec![]);
        let at = |e: &Editor, i: usize| {
            let n = &e.current.surface.points[i];
            cam.project(v(n.p, n.z))
        };
        let start = at(&e, 61);
        drag(&mut e, &c, start, start - vec2(0., 14.));
        assert!(e.params.changes[&61] > 0);
        e.tool = Tool::Bank;
        e.params.slope = vec![Bank::default()];
        e.current = Study::prepare(&e.base, &e.params).unwrap();
        let start = at(&e, 41);
        let end = at(&e, 42);
        drag(&mut e, &c, start, end);
        assert_eq!(e.params.slope[0].a, 42);
        e.tool = Tool::Wall;
        let wall = Wall::default();
        e.params.wall = vec![wall];
        e.current = Study::prepare(&e.base, &e.params).unwrap();
        let start = at(&e, 61);
        drag(&mut e, &c, start, start + vec2(30., 2.));
        assert_ne!(e.params.wall[0].a, wall.a);
        e.tool = Tool::Pit;
        let pit = Pit::default();
        e.params.pit = vec![pit.clone()];
        e.excavation = true;
        e.current = Study::prepare(&e.base, &e.params).unwrap();
        let start = cam.project(v(pit.center, e.base.datum - pit.depth));
        drag(&mut e, &c, start, start + vec2(15., 10.));
        assert_ne!(e.params.pit[0].center, pit.center);
        assert_eq!(p.book.site, e.base);
    }
}
