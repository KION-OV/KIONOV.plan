use super::super::blatt::Extent;
use super::*;
use egui::{PointerButton, Response, Shape};
const WASH: Color32 = Color32::from_rgb(245, 248, 250);
const CONCRETE: Color32 = Color32::from_rgb(202, 225, 230);
const TINT: Color32 = Color32::from_rgb(222, 239, 241);
const SHADOW: Color32 = Color32::from_rgb(115, 142, 163);
const WALL: Color32 = Color32::from_rgb(198, 210, 220);
const BLUE: Color32 = Color32::from_rgb(34, 84, 119);
fn text(p: &Painter, x: Pos2, a: Align2, t: impl Into<String>, size: f32, c: Color32) {
    let s = t.into();
    let f = FontId::proportional(size);
    p.text(x, a, s, f, c);
}
fn tag(p: &Painter, x: Pos2, s: &str, active: bool) {
    let r = Rect::from_center_size(x, vec2((s.len() as f32 * 6. + 12.).max(21.), 20.));
    p.rect_filled(r, 10, if active { TEAL } else { WHITE });
    p.rect_stroke(
        r,
        10,
        Stroke::new(1.0_f32, if active { TEAL } else { SHADOW }),
        StrokeKind::Inside,
    );
    text(
        p,
        x,
        Align2::CENTER_CENTER,
        s,
        12.,
        if active { WHITE } else { NAVY },
    );
}
fn line(p: &Painter, a: Pos2, b: Pos2, w: f32, col: Color32) {
    p.line_segment([a, b], (w, col));
}
fn marks(p: &Painter, a: Pos2, b: Pos2, col: Color32) {
    if a.distance(b) < 1. {
        return;
    }
    let u = (b - a).normalized();
    let x = (p.clip_rect().center() - a).dot(u);
    let rad = p.clip_rect().size().length() * 0.55;
    let mut at = (((x - rad) / 12.).floor() * 12.).max(0.);
    let end = (x + rad).min(a.distance(b));
    while at < end {
        line(p, a + u * at, a + u * (at + 7.5).min(end), 1.1, col);
        at += 12.
    }
}
#[derive(Clone, Copy)]
struct Map {
    middle: Pt,
    focus: Pos2,
    px: f32,
}
impl Map {
    fn pixel(self, t: Pt) -> Pos2 {
        self.focus + vec2((t.x - self.middle.x) as f32, (t.y - self.middle.y) as f32) * self.px
    }
    fn world(self, x: Pos2) -> Pt {
        let d = (x - self.focus) / self.px;
        self.middle + Pt::new(d.x as f64, d.y as f64)
    }
}
fn grid(p: &Painter, r: Rect, m: Map) {
    let mut delta = 0.05;
    while m.px * delta < 26. {
        delta *= if delta < 0.09 {
            2.
        } else if delta < 0.19 {
            5.
        } else {
            2.
        }
    }
    let start = m.pixel(Pt::default());
    let dx = delta * m.px;
    let mut x = r.left() + (start.x - r.left()).rem_euclid(dx);
    let mut y = r.top() + (start.y - r.top()).rem_euclid(dx);
    while x < r.right() {
        line(
            p,
            pos2(x, r.top()),
            pos2(x, r.bottom()),
            0.65,
            EDGE.gamma_multiply(0.54),
        );
        x += dx
    }
    while y < r.bottom() {
        line(
            p,
            pos2(r.left(), y),
            pos2(r.right(), y),
            0.65,
            EDGE.gamma_multiply(0.54),
        );
        y += dx
    }
}
fn precise(doc: &Doc, x: Pt, limit: f64) -> Pt {
    doc.items
        .iter()
        .filter(|v| v.kind == Drawing::Wall)
        .flat_map(|w| [w.a, w.b])
        .map(|p| (p, p.dist(x)))
        .filter(|(_, r)| *r < limit)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|v| v.0)
        .unwrap_or_else(|| Pt::new((x.x * 20.).round() / 20., (x.y * 20.).round() / 20.))
}
fn right_angle(a: Pt, z: Pt) -> Pt {
    if (z.x - a.x).abs() < (z.y - a.y).abs() {
        Pt::new(a.x, z.y)
    } else {
        Pt::new(z.x, a.y)
    }
}
fn near(doc: &Doc, at: Pt, m: f64) -> Option<&Item> {
    doc.items
        .iter()
        .filter(|w| w.kind == Drawing::Wall)
        .filter_map(|w| {
            let delta = w.b - w.a;
            let u = dot(at - w.a, delta) / dot(delta, delta).max(EPS);
            let d = (w.a + delta * u.clamp(0., 1.)).dist(at);
            (d < m + w.thick * 0.5).then_some((w, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|v| v.0)
}
fn contains(f: &Footing, t: Pt, tol: f64) -> bool {
    let u = f.tangent();
    let d = t - f.a;
    (-tol..=f.length() + tol).contains(&dot(d, u)) && dot(d, normal(u)).abs() <= f.width * 0.5 + tol
}
fn grips(f: &Footing) -> Vec<(Grip, Pt)> {
    let mut v = vec![];
    if f.tie.is_none() {
        v.extend([
            (Grip::Head, f.a),
            (Grip::End, f.b),
            (Grip::Center, f.center()),
        ]);
    }
    v.extend(
        f.steps
            .iter()
            .enumerate()
            .map(|(i, s)| (Grip::Step(i), f.a + f.tangent() * s.at)),
    );
    v
}
fn zone(p: &Painter, r: Rect, active: bool) {
    let c = if active { TEAL } else { BLUE };
    let k = if active { CONCRETE } else { TINT };
    p.rect_filled(r, 0, k);
    let mut a = -r.height();
    while a < r.width() {
        let x = a.max(0.);
        let y = (a + r.height()).min(r.width());
        if y > x {
            line(
                p,
                pos2(r.left() + x, r.bottom() - x + a),
                pos2(r.left() + y, r.bottom() - y + a),
                0.7,
                c.gamma_multiply(0.48),
            )
        }
        a += 7.
    }
    p.rect_stroke(
        r,
        0,
        Stroke::new(if active { 1.8_f32 } else { 1. }, c),
        StrokeKind::Middle,
    );
}
fn footing(p: &Painter, f: &Footing, m: Map, on: bool) {
    let c = if on { TEAL } else { BLUE };
    let valid = f.check().is_ok();
    let wall = if valid { c } else { RED };
    let pts = f.footprint().map(|u| m.pixel(u));
    let mut edge = Stroke::new(if on { 1.8_f32 } else { 1.15 }, wall);
    if !valid {
        edge.width = 2.;
    }
    p.add(Shape::convex_polygon(
        pts.to_vec(),
        if on { CONCRETE } else { TINT },
        edge,
    ));
    if valid {
        let v = normal(f.tangent()) * (f.width * 0.5);
        for s in &f.steps {
            let u = f.a + f.tangent() * s.at;
            line(p, m.pixel(u - v), m.pixel(u + v), 1., wall)
        }
    }
    marks(p, m.pixel(f.a), m.pixel(f.b), wall.gamma_multiply(0.74))
}
fn section(
    p: &Painter,
    r: Rect,
    s: &Set,
    b: &Book,
    id: Option<usize>,
    long: bool,
    small: bool,
) -> R<()> {
    let p = &p.with_clip_rect(r.intersect(p.clip_rect()));
    p.rect_filled(r, 4, WASH);
    let (a, t) = if long {
        let f = id
            .and_then(|i| s.items.get(i))
            .ok_or("Kein Fundament in diesem Stand.")?;
        ([f.a, f.b], format!("Längsschnitt   ·   {}", f.label))
    } else {
        (s.axis(b), "Schnitt A–A".into())
    };
    text(p, r.min + vec2(12., 9.), Align2::LEFT_TOP, t, 13., NAVY);
    let [a, e] = a;
    if a.dist(e) < 0.02 {
        return Err("Die Schnittpunkte brauchen Abstand.".into());
    }
    s.check()?;
    let sec = s.section_data(b, [a, e])?;
    if sec.slabs.is_empty() && sec.spans.is_empty() {
        text(
            p,
            r.center(),
            Align2::CENTER_CENTER,
            "Schnitt liegt außerhalb der Gründung.",
            13.,
            SUB,
        );
        return Ok(());
    }
    let h = sec.z[1] - sec.z[0];
    let w = sec.a.dist(sec.b);
    let space = Rect::from_min_max(
        r.min + vec2(39., if small { 32. } else { 79. }),
        r.max - vec2(39., if small { 29. } else { 42. }),
    );
    let k = (space.width() / w as f32)
        .min(space.height() / h.max(0.02) as f32)
        .max(0.001);
    let horizon = space.center();
    let z = |x: f64, y: f64| {
        horizon
            + vec2(
                (x - w * 0.5) as f32,
                ((sec.z[1] + sec.z[0]) * 0.5 - y) as f32,
            ) * k
    };
    for &(x, y, under, top) in &sec.slabs {
        let plate = Rect::from_two_pos(z(x, under), z(y, top));
        p.rect_filled(plate, 0, WALL);
        p.rect_stroke(plate, 0, Stroke::new(0.9_f32, SHADOW), StrokeKind::Middle);
    }
    let mut labels = Vec::<Rect>::new();
    for &(i, ref v) in &sec.spans {
        let low = v.underside(v.z0);
        let q = Rect::from_two_pos(z(v.x0, v.z0), z(v.x1, low));
        let focus = Some(i) == id;
        zone(p, q, focus);
        if !small && q.width() > 62. {
            let y = z(0., sec.z[1]).y - 14.;
            let l = pos2(q.left(), y);
            let end = pos2(q.right(), y);
            line(p, l, end, 0.9, SHADOW);
            for b in [l, end] {
                line(p, b - vec2(3., -4.), b + vec2(3., -4.), 1., NAVY)
            }
            let center = l.lerp(end, 0.5);
            p.rect_filled(Rect::from_center_size(center, vec2(56., 16.)), 0, WASH);
            text(p, center, Align2::CENTER_CENTER, mm(v.x1 - v.x0), 12., SUB)
        }
        let x = q.center_bottom();
        let mut box_1 = Rect::from_center_size(x + vec2(0., 13.), vec2(60., 16.));
        if labels.iter().any(|b| b.intersects(box_1)) {
            box_1 = box_1.translate(vec2(0., 16.));
        }
        if box_1.bottom() < r.bottom() && !labels.iter().any(|b| b.intersects(box_1)) {
            labels.push(box_1);
            line(p, x, box_1.center_top(), 0.8, SHADOW);
            text(
                p,
                box_1.center(),
                Align2::CENTER_CENTER,
                height(low),
                11.5,
                if focus { TEAL } else { NAVY },
            );
        }
        if !small && !long {
            tag(
                p,
                pos2(
                    q.center().x,
                    z(0., sec.z[1]).y - if q.width() > 62. { 41. } else { 21. },
                ),
                &format!("{:02}", i + 1),
                focus,
            )
        }
    }
    if r.width() > 445. {
        text(
            p,
            r.right_top() + vec2(-12., 9.),
            Align2::RIGHT_TOP,
            "Sohlen ab Projektbezug",
            12.,
            SUB,
        )
    }
    Ok(())
}
impl Pad {
    fn map(&mut self, r: Rect, doc: &Doc) -> Map {
        let (middle, k, _) = *self.fit.get_or_insert_with(|| {
            let set = &self.draft.data;
            let mut extent = Extent::from(
                doc.items
                    .iter()
                    .filter(|q| q.kind == Drawing::Wall)
                    .flat_map(|w| [w.a, w.b]),
            )
            .or_else(|| set.extent(&self.backing))
            .unwrap_or(Extent {
                lo: Pt::new(0., 0.),
                hi: Pt::new(12., 8.),
            });
            if let Some(q) = set.extent(&self.backing) {
                extent.push(q.lo);
                extent.push(q.hi);
            }
            if let Ok(ground) = self.base.resolve(&self.backing) {
                for t in ground.perimeter {
                    extent.push(t)
                }
            }
            if !set.is_empty() {
                for t in set.axis(&self.backing) {
                    extent.push(t)
                }
            }
            let extent = if let Some(v) = set.section {
                if v[0].dist(v[1]) > 1e4 {
                    set.extent(&self.backing).unwrap_or(extent)
                } else {
                    extent
                }
            } else {
                extent
            };
            let size = extent.size();
            (
                extent.center(),
                ((r.width() - 84.) / size.x.max(0.2) as f32)
                    .min((r.height() - 54.) / size.y.max(0.2) as f32)
                    .max(0.005),
                r.size(),
            )
        });
        Map {
            middle,
            focus: r.center() + self.pan,
            px: k * self.zoom,
        }
    }
    fn place(&mut self, p: &Plan, level: usize, here: Pt, raw: Pt, margin: f64) -> R<()> {
        match self.tool {
            Tool::Move => {
                let hit = self
                    .draft
                    .data
                    .items
                    .iter()
                    .enumerate()
                    .rev()
                    .filter(|(_, f)| contains(f, raw, margin))
                    .max_by_key(|(_, q)| usize::from(q.base == self.base))
                    .map(|r| r.0);
                if let Some(i) = hit {
                    self.choose(i);
                    self.page = Page::Measures
                } else {
                    self.selected = None;
                    self.page = Page::Draw;
                    self.top = true
                }
            }
            Tool::Tie => {
                let doc = plan(&p.doc, &p.book, level);
                let wall = near(doc, raw, margin).ok_or("Auf die Wandachse klicken.")?;
                let ix = self.draft.along(&self.backing, &self.base, wall)?;
                self.insert(ix)
            }
            Tool::Pad => {
                let k = Pt::new(0.7, 0.);
                let ix = self.draft.add(&self.base, Form::Pad, here - k, here + k)?;
                self.insert(ix)
            }
            t => {
                let Some(a) = self.first else {
                    self.first = Some(here);
                    self.clear();
                    return Ok(());
                };
                if a.dist(here) < 0.02 {
                    return Err("Die Punkte liegen zu nahe beieinander.".into());
                }
                match t {
                    Tool::Strip => {
                        let ix = self.draft.add(&self.base, Form::Strip, a, here)?;
                        self.insert(ix)
                    }
                    Tool::Plate => {
                        let key = self.draft.add_plate(
                            &p.book,
                            level,
                            vec![a, Pt::new(here.x, a.y), here, Pt::new(a.x, here.y)],
                            self.plate_depth,
                            self.offset,
                        )?;
                        self.base = key;
                        self.refresh(p);
                        self.selected = None;
                        self.reset_touch();
                        self.clear();
                        self.info = "Neue Bodenplatte im Entwurf.".into()
                    }
                    Tool::Axis => {
                        self.draft.data.section = Some([a, here]);
                        self.reset_touch();
                        self.clear();
                    }
                    _ => unreachable!(),
                }
            }
        }
        Ok(())
    }
    fn finger(&mut self, m: Map, input: &Response, at: Pos2, raw: Pt, here: Pt, ortho: bool) {
        if self.tool != Tool::Move {
            return;
        }
        if input.drag_started_by(PointerButton::Primary) {
            let hit = input.ctx.input(|i| i.pointer.press_origin()).unwrap_or(at);
            if let Ok(f) = self.active() {
                let handle = grips(f)
                    .into_iter()
                    .map(|(g, q)| (g, q, m.pixel(q).distance(hit)))
                    .filter(|t| t.2 < 12.)
                    .min_by(|u, v| u.2.total_cmp(&v.2));
                if let Some((kind, _, _)) = handle {
                    self.drag = Some(Handle {
                        kind,
                        original: f.clone(),
                        from: m.world(hit),
                    });
                }
            }
        }
        if let (Some(grab), Some(i)) = (&self.drag, self.selected) {
            let mut next = grab.original.clone();
            match grab.kind {
                Grip::Head => {
                    next.a = if ortho {
                        right_angle(next.b, here)
                    } else {
                        here
                    }
                }
                Grip::End => {
                    next.b = if ortho {
                        right_angle(next.a, here)
                    } else {
                        here
                    }
                }
                Grip::Center => {
                    let ctr = next.center();
                    let delta = if self.guide {
                        here - ctr
                    } else {
                        raw - grab.from
                    };
                    next.a = next.a + delta;
                    next.b = next.b + delta;
                }
                Grip::Step(j) => {
                    let t = dot(here - next.a, next.tangent());
                    if let Some(s) = next.steps.get_mut(j) {
                        s.at = (t * 1000.).round() * 0.001
                    }
                }
            }
            match next.check() {
                Ok(()) => {
                    self.draft.data.items[i] = next;
                    self.error.clear()
                }
                Err(e) => self.error = e,
            }
        }
        if input.drag_stopped() || !input.ctx.input(|i| i.pointer.primary_down()) {
            self.drag = None
        }
    }

    fn surface(&mut self, p: &Plan, ui: &mut Ui, r: Rect, input: &Response) -> R<()> {
        let at = self.base.resolve(&self.backing)?;
        let doc = plan(&p.doc, &p.book, at.level);
        let painter = &ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        painter.rect_filled(r, 5, WHITE);
        if self.fit.is_some_and(|(_, _, s)| s != r.size()) {
            self.fit = None;
        }
        let mut m = self.map(r, doc);
        let over = input.hover_pos().filter(|x| r.contains(*x));
        let pos = input
            .interact_pointer_pos()
            .filter(|x| r.contains(*x) || self.drag.is_some())
            .or(over);
        if let Some(cursor) = over {
            let dy = ui.input(|j| j.smooth_scroll_delta.y);
            if dy.abs() > 0.01 {
                let factor = (self.zoom * (dy * 0.0035).exp()).clamp(0.25, 56.) / self.zoom;
                self.pan += (cursor - m.focus) * (1. - factor);
                self.zoom *= factor;
            }
        }
        if input.dragged_by(PointerButton::Middle) || input.dragged_by(PointerButton::Secondary) {
            self.pan += input.drag_delta()
        }
        if input.double_clicked() && self.tool == Tool::Move {
            self.reset_camera()
        }
        m = self.map(r, doc);
        grid(painter, r, m);
        self.mouse = None;
        self.focus = None;
        let tolerance = (9. / m.px) as f64;
        if let Some(pos) = pos {
            let raw = m.world(pos);
            let modifiers = ui.input(|j| j.modifiers);
            let mut here = if self.guide && !modifiers.ctrl {
                precise(doc, raw, tolerance)
            } else {
                raw
            };
            if modifiers.shift && self.tool != Tool::Plate {
                if let Some(a) = self.first {
                    here = right_angle(a, here)
                }
            }
            self.mouse = Some(here);
            if self.editable() {
                self.finger(m, input, pos, raw, here, modifiers.shift);
                if input.clicked_by(PointerButton::Primary) {
                    self.clear();
                    self.place(p, at.level, here, raw, tolerance)?;
                }
                if input.clicked_by(PointerButton::Secondary) {
                    self.reset_touch()
                }
            }
        } else if !ui.input(|j| j.pointer.primary_down()) {
            self.drag = None
        }
        let set = self.visible();
        let show = self.visible_id(&set);
        let to = |pt| m.pixel(pt);
        let draw_polygon = |ring: &[Pt], active: bool| {
            if ring.len() >= 3 {
                painter.add(Shape::closed_line(
                    ring.iter().copied().map(to).collect(),
                    Stroke::new(1.05_f32, if active { SHADOW } else { WALL }),
                ));
            }
        };
        let present = self.visible_id(&set).is_some();
        let mut rings = vec![];
        for k in &set.bases {
            let d = k.resolve(&self.backing)?;
            let active = d.key == at.key && (!self.previous || present);
            let mut plate = egui::Mesh::default();
            let parts = d.triangles(&self.backing)?;
            for t in parts {
                let ix = plate.vertices.len() as u32;
                for u in t {
                    plate.colored_vertex(to(u), if active { TINT } else { WASH });
                }
                plate.add_triangle(ix, ix + 1, ix + 2);
            }
            painter.add(plate);
            rings.push((d, active));
        }
        if !self.previous && !set.is_base(&at.key) {
            draw_polygon(&at.perimeter, false)
        }
        let hit = self
            .mouse
            .and_then(|mouse| near(doc, mouse, tolerance))
            .map(|q| q.id);
        for w in doc.items.iter().filter(|v| v.kind == Drawing::Wall) {
            let on = self.tool == Tool::Tie && Some(w.id) == hit;
            let col = if on { TEAL } else { WALL };
            let stroke = (m.px * w.thick as f32).clamp(1.5, 512.);
            line(painter, to(w.a), to(w.b), stroke, col);
            if on {
                tag(painter, to((w.a + w.b) * 0.5), &format!("#{}", w.id), true)
            }
        }
        for item in doc.items.iter().filter(|v| v.kind.is_opening()) {
            line(
                painter,
                to(item.a),
                to(item.b),
                (m.px * item.thick as f32).clamp(3., 99.),
                WHITE,
            );
            line(painter, to(item.a), to(item.b), 1., SHADOW);
        }
        for (d, active) in rings {
            draw_polygon(&d.perimeter, active);
            for cut in d.holes(&self.backing) {
                draw_polygon(&cut, active)
            }
        }
        for (i, q) in set.items.iter().enumerate() {
            if Some(i) != show {
                footing(painter, q, m, false)
            }
        }
        if let Some(i) = show {
            footing(painter, &set.items[i], m, true)
        }
        let mut marked = Vec::<Pos2>::new();
        if !set.is_empty() {
            let [a, e] = set.axis(&self.backing).map(to);
            marked.extend([a, e]);
            marks(painter, a, e, TEAL);
            tag(painter, a, "A", true);
            tag(painter, e, "A", true);
        }
        let mut grip_center = None;
        for (i, q) in set.items.iter().enumerate() {
            let ctr = to(q.center());
            let normal = normal(q.tangent());
            let side = if normal.x > 0. { -1. } else { 1. };
            let m1 = to(q.center() + normal * (side * q.width * 0.5));
            let n = (m1 - ctr).normalized();
            let t = vec2(-n.y, n.x);
            let Some(label) = [
                n * 24.,
                n * 21. - t * 31.,
                n * 21. + t * 31.,
                -n * 23. - t * 29.,
                -n * 23. + t * 29.,
                n * 48.,
            ]
            .into_iter()
            .map(|d| {
                if d.dot(n) < 0. {
                    ctr - (m1 - ctr) + d
                } else {
                    m1 + d
                }
            })
            .find(|at| {
                r.shrink(14.).contains(*at) && marked.iter().all(|other| at.distance(*other) > 30.)
            }) else {
                continue;
            };
            if Some(i) == show || set.items.len() < 48 || m.px * q.length() as f32 > 100. {
                marked.push(label);
                line(
                    painter,
                    if (label - ctr).dot(n) >= 0. {
                        m1
                    } else {
                        ctr - (m1 - ctr)
                    },
                    label,
                    0.9,
                    if Some(i) == show { TEAL } else { SUB },
                );
                tag(painter, label, &format!("{:02}", i + 1), Some(i) == show)
            }
        }
        if self.editable() && self.tool == Tool::Move {
            if let Some(i) = show {
                let q = &set.items[i];
                for (g, t) in grips(q) {
                    let x = to(t);
                    if !r.contains(x) {
                        continue;
                    }
                    if grip_center.is_none() || matches!(g, Grip::Step(0)) {
                        grip_center = Some(x)
                    }
                    if matches!(g, Grip::Step(_)) {
                        let body = Rect::from_center_size(x, vec2(10., 10.));
                        painter.rect_filled(body, 1, WHITE);
                        painter.rect_stroke(
                            body,
                            1,
                            Stroke::new(2.0_f32, TEAL),
                            StrokeKind::Middle,
                        );
                    } else {
                        painter.circle(x, 5., WHITE, (2., TEAL));
                    }
                }
            }
        }
        if let Some(here) = self
            .mouse
            .filter(|_| self.tool != Tool::Move && self.editable())
        {
            let x = to(here);
            if let Some(first) = self.first {
                let start = to(first);
                if self.tool == Tool::Plate {
                    painter.rect_stroke(
                        Rect::from_two_pos(start, x),
                        0,
                        Stroke::new(1.5_f32, TEAL),
                        StrokeKind::Middle,
                    );
                } else {
                    line(painter, start, x, 2., TEAL)
                }
                let dim = if self.tool == Tool::Plate {
                    format!(
                        "{} × {}",
                        mm((here.x - first.x).abs()),
                        mm((here.y - first.y).abs())
                    )
                } else {
                    mm(here.dist(first))
                };
                text(
                    painter,
                    x + vec2(8., -10.),
                    Align2::LEFT_BOTTOM,
                    dim,
                    13.,
                    TEAL,
                );
                painter.circle_filled(start, 4., TEAL);
            }
            if self.tool != Tool::Tie {
                for dir in [vec2(12., 0.), vec2(0., 12.)] {
                    line(painter, x - dir, x + dir, 1., TEAL)
                }
                painter.circle_stroke(x, 4., Stroke::new(1.5_f32, TEAL));
            }
        }
        let label = if self.previous {
            "Bisher".into()
        } else {
            format!("{}   ·   {}", at.title, height(at.z))
        };
        text(
            painter,
            r.min + vec2(11., 9.),
            Align2::LEFT_TOP,
            label,
            12.5,
            NAVY,
        );
        if let Some(h) = self.mouse {
            text(
                painter,
                r.right_bottom() - vec2(11., 7.),
                Align2::RIGHT_BOTTOM,
                xy(h),
                12.,
                SUB,
            )
        }
        self.focus = grip_center;
        Ok(())
    }
    pub(super) fn canvas(&mut self, p: &Plan, ui: &mut Ui, w: f32, h: f32) {
        let size = vec2(w, h.max(120.));
        let (r, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = &ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        painter.rect_filled(r, 6, WASH);
        let display = |rect: Rect, e: String| {
            text(painter, rect.center(), Align2::CENTER_CENTER, e, 13., RED)
        };
        if self.view == View::Sheet {
            let count = self.visible().items.len().max(1).div_ceil(10);
            self.tab = self.tab.min(count - 1);
            let mut paper = r.shrink(9.);
            if count > 1 {
                let head = Rect::from_min_size(paper.min, vec2(paper.width(), 29.));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(head), |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(self.tab > 0, Button::new("Vorheriges Blatt"))
                            .clicked()
                        {
                            self.tab -= 1
                        }
                        ui.label(txt(format!("{} / {}", self.tab + 1, count)));
                        if ui
                            .add_enabled(self.tab + 1 < count, Button::new("Nächstes Blatt"))
                            .clicked()
                        {
                            self.tab += 1
                        }
                    });
                });
                paper.min.y += 34.;
            }
            let out = self
                .visible()
                .page(&self.backing, &self.backing.meta, self.tab)
                .and_then(|page| crate::planblatt::paint_page(painter, paper, page));
            if let Err(e) = out {
                display(r, e)
            }
            return;
        }
        if self.view != View::Plan {
            let s = self.visible();
            if let Err(e) = section(
                painter,
                r,
                &s,
                &self.backing,
                self.visible_id(&s),
                self.view == View::Long,
                false,
            ) {
                display(r, e)
            }
            return;
        }
        let mut work = r;
        let has = !self.draft.data.is_empty() && h >= 316.;
        let mut bottom = r;
        if has {
            bottom.min.y = r.bottom() - (h * 0.29).clamp(113., 224.);
            work.max.y = bottom.top() - 6.;
        }
        let mut field = work;
        field.max.y -= 28.;
        if let Err(e) = self.surface(p, ui, field, &response) {
            self.error = e
        }
        let place = pos2(work.left() + 9., work.bottom() - 14.);
        let sub = if self.previous {
            "Bisheriger Modellstand"
        } else if self.offer.is_some() || self.receipt.is_some() {
            "Vorschau der vorgesehenen Änderungen"
        } else if self.tool == Tool::Move && self.active().is_ok_and(|f| !f.steps.is_empty()) {
            "Quadratischen Griff ziehen, um eine Stufe zu verschieben."
        } else {
            self.tool_hint()
        };
        text(painter, place, Align2::LEFT_CENTER, sub, 12., SUB);
        if has {
            line(painter, bottom.left_top(), bottom.right_top(), 1., EDGE);
            let s = self.visible();
            if let Err(e) = section(
                painter,
                bottom,
                &s,
                &self.backing,
                self.visible_id(&s),
                false,
                true,
            ) {
                display(bottom, e)
            }
        }
    }
}
