use super::seite::swatch;
use super::*;
use bildkern::{
    fassade::{Band, Region},
    V,
};
use bildkern::{licht::Plaster, Role};
use egui::Painter;
type Edge = Vec<[f32; 2]>;
fn contours(edges: Vec<[[f32; 2]; 2]>, w: usize, h: usize) -> Vec<Edge> {
    use std::collections::BTreeMap;
    let key = |a: [f32; 2]| {
        (a[0] * (w as f32)).round() as usize + (w + 1) * (a[1] * (h as f32)).round() as usize
    };
    let pt = |p: usize| [(p % (w + 1)) as f32, (p / (w + 1)) as f32];
    let mut at = BTreeMap::<usize, Vec<usize>>::new();
    for [a, b] in edges {
        at.entry(key(a)).or_default().push(key(b));
    }
    let mut result = Vec::new();
    while let Some(&start) = at.keys().next() {
        let mut path = vec![pt(start)];
        let mut k = start;
        while let Some(list) = at.get_mut(&k) {
            let next = list.pop().unwrap();
            if list.is_empty() {
                at.remove(&k);
            }
            path.push(pt(next));
            k = next;
            if k == start {
                break;
            }
        }
        let last = path.len() - 1;
        if last < 3 {
            continue;
        }
        // Die Anzeige wird auf weniger als einen Rasterpunkt vereinfacht.
        // Die Materialgrenze selbst bleibt metrisch und unberührt.
        let mut keep = vec![false; last + 1];
        let mut stack = vec![(0, last)];
        while let Some((a, b)) = stack.pop() {
            keep[a] = true;
            keep[b] = true;
            if b <= a + 1 {
                continue;
            }
            let [x, y] = path[a];
            let du = path[b][0] - x;
            let dv = path[b][1] - y;
            let len = du * du + dv * dv;
            let split = if b - a > 400 {
                Some((a + b) / 2)
            } else {
                let mut err = 0.76 * 0.76;
                let mut best = None;
                for i in a + 1..b {
                    let u = path[i][0] - x;
                    let v = path[i][1] - y;
                    let t = if len > 0. {
                        ((u * du + v * dv) / len).clamp(0., 1.)
                    } else {
                        0.
                    };
                    let delta = (u - du * t).powi(2) + (v - dv * t).powi(2);
                    if delta > err {
                        err = delta;
                        best = Some(i)
                    }
                }
                best
            };
            if let Some(mid) = split {
                stack.extend([(a, mid), (mid, b)])
            }
        }
        let line: Vec<_> = path
            .into_iter()
            .zip(keep)
            .filter(|(_, yes)| *yes)
            .map(|([x, y], _)| [x / w as f32, y / h as f32])
            .collect();
        if line.len() >= 3 {
            result.push(line)
        }
    }
    result
}
impl Stencil {
    pub(in crate::atelier) fn vertices(&self) -> usize {
        self.marks.iter().map(Vec::len).sum()
    }
}

#[derive(Default)]
pub(in crate::atelier) struct Stencil {
    key: Option<(u32, bildkern::Frame, bool, f32, [f32; 4], Option<Band>)>,
    pub(in crate::atelier) work: Option<Job<Vec<Edge>>>,
    pub(in crate::atelier) marks: Vec<Edge>,
}

fn plane_point(s: &Shot, r: Rect, at: egui::Pos2, info: Region) -> Option<[f32; 2]> {
    let [x, y] = info.all.axis;
    let (o, d) = s
        .frame
        .ray((at.x - r.left()) / r.width(), (at.y - r.top()) / r.height());
    let n = V(-y, x, 0.);
    let denom = n.dot(d);
    if denom.abs() < 1e-6 {
        return None;
    }
    let t = n.dot((info.max + info.min) * 0.5 - o) / denom;
    if !(0.0001..2e6).contains(&t) {
        return None;
    }
    let p = o + d * t;
    Some([p.0 * x + p.1 * y, p.2])
}
fn drawn(all: Band, a: [f32; 2], b: [f32; 2]) -> Band {
    let interval = |range: [f32; 2], i: usize| {
        let snap = |v: f32| {
            if (v - range[0]).abs() < 0.06 {
                return range[0];
            }
            if (v - range[1]).abs() < 0.06 {
                return range[1];
            }
            ((1000. * v).round() * 0.001).clamp(range[0], range[1])
        };
        [snap(a[i].min(b[i])), snap(a[i].max(b[i]))]
    };
    Band {
        span: interval(all.span, 0),
        level: interval(all.level, 1),
        ..all
    }
}
fn show_draft(p: &Painter, r: Rect, s: &Shot, q: Region, b: Band) {
    let [x, y] = b.axis;
    let n = V(-y, x, 0.);
    let origin = n * ((q.min + q.max) * 0.5).dot(n);
    let [u, v] = b.span;
    let [lo, hi] = b.level;
    let mut pts = vec![];
    for (a, z) in [(u, lo), (v, lo), (v, hi), (u, hi)] {
        let Some([h, k, _]) = s.frame.project(origin + V(a * x, a * y, z)) else {
            return;
        };
        pts.push(r.min + vec2(h * r.width(), k * r.height()));
    }
    let at = pts[2];
    let painter = p.with_clip_rect(p.clip_rect().intersect(r));
    painter.add(egui::Shape::convex_polygon(
        pts.clone(),
        Color32::from_rgba_unmultiplied(0, 120, 140, 51),
        Stroke::new(4.0_f32, Color32::from_black_alpha(140)),
    ));
    painter.add(egui::Shape::closed_line(
        pts,
        Stroke::new(2.0_f32, Color32::from_rgb(67, 213, 230)),
    ));
    let [w, h] = b.size();
    let label = format!("{w:.3} × {h:.3} m").replace('.', ",");
    let pt = egui::pos2(
        (at.x - 8.).clamp(r.left() + 6., (r.right() - 143.).max(r.left() + 6.)),
        (at.y - 27.).clamp(r.top() + 6., (r.bottom() - 32.).max(r.top() + 6.)),
    );
    painter.rect_filled(Rect::from_min_size(pt, vec2(136., 24.)), 3, INK);
    painter.text(
        pt + vec2(68., 12.),
        Align2::CENTER_CENTER,
        label,
        crate::app::sem(12.5),
        WHITE,
    );
}
impl Session {
    fn crop_input(
        &mut self,
        ui: &Ui,
        p: &Painter,
        r: Rect,
        res: &egui::Response,
        s: &Shot,
        small: bool,
    ) {
        let Some(q) = self.finish.info else {
            self.finish.crop = false;
            return;
        };
        if ui.input(|i| i.pointer.secondary_clicked() || i.key_pressed(egui::Key::Escape)) {
            self.finish.begin = None;
            self.finish.crop = false;
            self.info.clear();
            self.side = small;
            return;
        }
        if res.hovered() || res.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair)
        }
        if res.drag_started() {
            self.finish.begin = ui
                .input(|i| i.pointer.press_origin())
                .filter(|a| r.contains(*a))
                .and_then(|a| plane_point(s, r, a, q))
        }
        let current = ui
            .input(|i| i.pointer.latest_pos())
            .and_then(|a| plane_point(s, r, a, q));
        let b = self
            .finish
            .begin
            .zip(current)
            .map(|(a, v)| drawn(q.all, a, v));
        if let Some(b) = b.filter(|v| v.valid()) {
            show_draft(p, r, s, q, b)
        }
        if res.drag_stopped() {
            self.finish.begin = None;
            let Some(b) = b.filter(|v| v.valid()) else {
                self.error = "Zwei Ecken innerhalb der Fassade aufziehen.".into();
                return;
            };
            match self.set_band(Some(b)) {
                Ok(()) => {
                    self.finish.crop = false;
                    self.side = small;
                    self.error.clear();
                    self.info = "Maße der Teilfläche prüfen.".into()
                }
                Err(e) => self.error = e,
            }
        }
    }
}

fn metric(ui: &mut Ui, name: &str, v: &mut f32, bounds: [f32; 2]) -> (bool, bool) {
    if bounds[0] >= bounds[1] {
        return (false, false);
    }
    ui.horizontal(|ui| {
        ui.add_sized(
            [104., 28.],
            egui::Label::new(txt(name).size(13.5)).halign(Align::Min),
        );
        let res = ui.add_sized(
            [128., 28.],
            egui::DragValue::new(v)
                .range(bounds[0]..=bounds[1])
                .speed(0.005)
                .fixed_decimals(3)
                .custom_formatter(|v, _| format!("{v:.3}").replace('.', ","))
                .custom_parser(|s| {
                    s.trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                }),
        );
        ui.label(txt("m").size(13.5));
        (res.changed(), res.dragged())
    })
    .inner
}
impl Session {
    fn crop_controls(&mut self, ui: &mut Ui, q: Region) {
        ui.horizontal_wrapped(|ui| {
            if action(
                ui,
                if self.finish.crop {
                    "Abbrechen"
                } else {
                    "Im Bild aufziehen"
                },
                155.,
                true,
                self.finish.crop,
            ) {
                self.finish.crop = !self.finish.crop;
                self.finish.begin = None;
                self.finish.hide = false;
                self.finish.pick = false;
                self.side = false;
                self.final_mode = false;
                self.compare = Compare::After;
                self.preview.paused = false;
                self.info = if self.finish.crop {
                    "Zwei Ecken auf der Fläche aufziehen. Rechtsklick bricht ab."
                } else {
                    ""
                }
                .into();
                self.error.clear();
            }
            if self.finish.band.is_some() {
                if action(ui, "Ganze Fläche", 132., true, false) {
                    self.finish.crop = false;
                    self.finish.begin = None;
                    let result = self.set_band(None);
                    self.check(result)
                }
            } else if action(ui, "Maße setzen", 121., q.all.valid(), false) {
                self.finish.crop = false;
                self.finish.begin = None;
                let result = self.set_band(Some(q.all));
                self.check(result)
            }
        });
        if self.finish.crop {
            help(ui, "Im Bild ziehen. Die Kanten folgen der Wand.");
            return;
        }
        let Some(mut b) = self.finish.band else {
            return;
        };
        let all = q.all;
        let [w, h] = all.size();
        if w < 0.003 || h < 0.003 {
            return;
        }
        let left = b.axis[0].abs() >= b.axis[1].abs();
        let reverse = ui
            .horizontal(|ui| {
                ui.label(txt("Bezug").size(13.));
                if ui
                    .selectable_label(
                        !self.finish.reverse,
                        txt(if left { "von −X" } else { "von +Y" }).size(13.),
                    )
                    .clicked()
                {
                    self.finish.reverse = false;
                }
                if ui
                    .selectable_label(
                        self.finish.reverse,
                        txt(if left { "von +X" } else { "von −Y" }).size(13.),
                    )
                    .clicked()
                {
                    self.finish.reverse = true;
                }
                self.finish.reverse
            })
            .inner;
        let mut length = b.size()[0].min(w);
        let mut offset = if reverse {
            all.span[1] - b.span[1]
        } else {
            b.span[0] - all.span[0]
        };
        let mut drag = false;
        let mut edit = false;
        let top = b.level[1];
        for (c, d) in [
            metric(ui, "Breite", &mut length, [0.002, w]),
            metric(ui, "Abstand", &mut offset, [0., w - length]),
            metric(
                ui,
                "Unterkante",
                &mut b.level[0],
                [all.level[0], top - 0.002],
            ),
            {
                let low = b.level[0];
                metric(
                    ui,
                    "Oberkante",
                    &mut b.level[1],
                    [low + 0.002, all.level[1]],
                )
            },
        ] {
            drag |= d;
            edit |= c;
        }
        if edit {
            offset = offset.clamp(0., w - length);
            b.span = if reverse {
                let v = all.span[1] - offset;
                [v - length, v]
            } else {
                let u = all.span[0] + offset;
                [u, u + length]
            };
            let result = self.set_band_inner(Some(b), drag);
            self.check(result)
        }
        help(
            ui,
            "Abstand ab gewähltem Wandende. Höhen ab Projektbezug. Zahlen anklicken oder ziehen.",
        );
    }
}
fn outline(
    tree: &Tree,
    s: Shot,
    field: u32,
    band: Option<Band>,
    stop: &std::sync::atomic::AtomicBool,
) -> R<Vec<Edge>> {
    let [a, b, _, _] = s.params.output;
    let f = 920. / a.max(b) as f32;
    let w = (a as f32 * f).round() as usize;
    let h = (b as f32 * f).round() as usize;
    let mut lo = [1f32, 1.];
    let mut hi = [0f32, 0.];
    for t in tree.triangles.iter().filter(|x| x.field == field) {
        for v in [t.origin, t.origin + t.u, t.origin + t.v] {
            if let Some([x, y, _]) = s.frame.project(v).filter(|r| r[2] > 0.0001) {
                lo[0] = lo[0].min(x);
                lo[1] = lo[1].min(y);
                hi[0] = hi[0].max(x);
                hi[1] = hi[1].max(y);
            } else {
                lo = [0., 0.];
                hi = [1., 1.]
            }
        }
    }
    let mut edges = Vec::new();
    if hi[0] < lo[0] || hi[1] < lo[1] {
        return Ok(vec![]);
    }
    let start = |i: usize, n: usize| {
        ((lo[i] * n as f32).floor() as usize)
            .saturating_sub(2)
            .min(n)
    };
    let end = |i: usize, n: usize| {
        ((hi[i] * n as f32).ceil() as usize)
            .min(n)
            .saturating_add(2)
            .min(n)
    };
    let x0 = start(0, w);
    let x1 = end(0, w);
    let y0 = start(1, h);
    let y1 = end(1, h);
    let mut above = vec![false; w + 1];
    let norm = |a: usize, b: usize| [a as f32 / w as f32, b as f32 / h as f32];
    for y in y0..=y1 {
        bildkern::active(stop)?;
        let mut last = false;
        for x in x0..=x1 {
            let u = (x as f32 + 0.5) / w as f32;
            let v = (y as f32 + 0.5) / h as f32;
            let on = x < w
                && y < h
                && tree.front(&s, u, v).is_some_and(|t| {
                    t.field == field
                        && band.is_none_or(|b| {
                            let (o, d) = s.frame.ray(u, v);
                            t.intersection(o, d, 2e6)
                                .is_some_and(|z| b.contains(o + d * z))
                        })
                });
            if on != last {
                let pair = [norm(x, y), norm(x, y + 1)];
                edges.push(if on { [pair[1], pair[0]] } else { pair });
            }
            if above[x] != on {
                let pair = [norm(x, y), norm(x + 1, y)];
                edges.push(if on { pair } else { [pair[1], pair[0]] });
            }
            last = on;
            above[x] = on;
            if edges.len() > 24000 {
                return Err(
                    "Die Kontur hat zu viele Abschnitte. Einen kleineren Ausschnitt wählen.".into(),
                );
            }
        }
    }
    Ok(contours(edges, w, h))
}

impl Session {
    fn paint_selection(&mut self, c: &Context, p: &Painter, r: Rect, s: Shot) -> R<()> {
        if self.finish.hide
            || self.panel != Panel::Finish
            || self.final_mode
            || self.compare != Compare::After
            || self.stale
        {
            return Ok(());
        }
        let Some(k) = self.finish.field else {
            return Ok(());
        };
        let scene = self.ready()?;
        let band = self.finish.band;
        let key = (
            k,
            s.frame,
            s.params.style[0] != 0,
            s.recipe.grade,
            s.params.well,
            band,
        );
        let mask = &mut self.finish.stencil;
        if mask.key != Some(key) {
            mask.key = Some(key);
            mask.marks.clear();
            mask.work = Some(Job::spawn(c, move |stop, _| {
                outline(&scene.tree, s, k, band, stop)
            })?);
        }
        if let Some(result) = jobs::poll(&mut mask.work, c) {
            mask.marks = result?
        }
        let at = |q: [f32; 2]| r.min + vec2(q[0] * r.width(), q[1] * r.height());
        let p = p.with_clip_rect(p.clip_rect().intersect(r));
        for (size, col) in [
            (3.3, Color32::from_rgba_unmultiplied(15, 35, 52, 170)),
            (1.75, Color32::from_rgb(67, 213, 230)),
        ] {
            for line in &mask.marks {
                let points = line.iter().copied().map(at).collect();
                p.add(egui::Shape::line(points, Stroke::new(size as f32, col)));
            }
        }
        Ok(())
    }
    pub(super) fn surface_input(
        &mut self,
        ui: &Ui,
        paint: &Painter,
        r: Rect,
        response: &egui::Response,
        small: bool,
    ) {
        if self.panel != Panel::Finish
            || self.final_mode
            || self.compare != Compare::After
            || self.stale
        {
            return;
        }
        if self.finish.pick {
            if ui.input(|i| i.pointer.secondary_clicked()) {
                self.finish.pick = false;
                return;
            }
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair)
            }
        }
        if self.finish.field.is_none() && !self.finish.pick || !self.preview.status(&self.recipe) {
            return;
        }
        let Ok(scene) = self.ready() else { return };
        let Some(view) = self.preview.latest.as_ref() else {
            return;
        };
        let Ok(shot) = Shot::new(&scene.m, self.recipe, view.key.long, view.key.q) else {
            return;
        };
        if self.finish.crop {
            self.crop_input(ui, paint, r, response, &shot, small);
            if self.finish.begin.is_some() {
                return;
            }
        }
        if self.finish.pick {
            if let Some(at) = response
                .interact_pointer_pos()
                .filter(|v| r.contains(*v) && response.clicked())
            {
                match self.select_at(
                    &shot,
                    (at.x - r.left()) / r.width(),
                    (at.y - r.top()) / r.height(),
                ) {
                    Err(e) => self.error = e,
                    Ok(()) => {
                        self.info = format!("{} gewählt.", self.area_name());
                        self.side = small;
                    }
                }
            }
        }
        if let Err(e) = self.paint_selection(ui.ctx(), paint, r, shot) {
            self.error = e
        }
    }
    pub(super) fn field_tools(&mut self, ui: &mut Ui, small: bool) -> bool {
        let selected = self.finish.field;
        let locked = self.offer.is_some()
            || self.order.is_some()
            || self.remote.open()
            || self.voice
            || self.stale;
        if !locked {
            ui.horizontal_wrapped(|ui| {
                if action(
                    ui,
                    if self.finish.pick {
                        "Wahl abbrechen"
                    } else {
                        "Fläche wählen"
                    },
                    145.,
                    self.scene.is_some(),
                    self.finish.pick,
                ) {
                    self.finish.pick = !self.finish.pick;
                    self.finish.crop = false;
                    self.finish.begin = None;
                    self.finish.hide = false;
                    self.final_mode = false;
                    self.compare = Compare::After;
                    self.side = false;
                    self.preview.paused = false;
                    self.info = if self.finish.pick {
                        "Wand im Bild anklicken. Rechtsklick beendet die Wahl."
                    } else {
                        ""
                    }
                    .into();
                    self.error.clear();
                }
                if selected.is_some() && action(ui, "Ganzes Haus", 131., true, false) {
                    let res = self.select_field(None);
                    self.check(res)
                }
            });
        }
        if self.finish.pick {
            help(ui,"Klicke auf eine Wand. Der zusammenhängende Putz bis zur nächsten Kante gehört zur Fläche.");
            return true;
        }
        let Some(field) = self.finish.field else {
            if !self.recipe.paint.surfaces.is_empty() {
                help(
                    ui,
                    "Der Grundanstrich lässt einzeln belegte Flächen unverändert.",
                );
                self.list_fields(ui, locked);
            }
            ui.add_space(4.);
            return false;
        };
        title(ui, &self.area_name());
        if !locked {
            if let Some(q) = self.finish.info {
                self.crop_controls(ui, q);
                if self.finish.crop {
                    return true;
                }
            }
        }
        if self.finish.band.is_none() {
            help(ui, "Zusammenhängender Putz bis zur nächsten Kante.")
        }
        let other = self.order.is_some() || self.remote.open() || self.voice || self.stale;
        ui.add_enabled_ui(!other, |ui| {
            let paint = self.recipe.paint;
            let value = paint.surfaces.get(field).unwrap_or(paint.plaster);
            ui.horizontal_wrapped(|ui| {
                for v in Plaster::ALL {
                    let tint = bildkern::Paint {
                        plaster: v,
                        ..paint
                    };
                    if swatch(ui, v.label(), tint.srgb(Role::Wall), value == v) {
                        let res = self.refinish(Some(v));
                        self.check(res)
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if action(
                    ui,
                    if self.finish.hide {
                        "Kontur an"
                    } else {
                        "Kontur aus"
                    },
                    112.,
                    true,
                    false,
                ) {
                    self.finish.hide = !self.finish.hide;
                }
                if small && !locked && action(ui, "Mit KI gestalten", 154., true, false) {
                    self.panel = Panel::Agent;
                    self.fixed = true;
                    self.side = true;
                }
                if paint.surfaces.get(field).is_some() {
                    if action(ui, "Wie das Haus", 133., true, false) {
                        let res = self.refinish(None);
                        self.check(res)
                    }
                }
            });
        });
        if !locked {
            ui.separator();
            if !small && action(ui, "Mit KI gestalten", 162., true, false) {
                self.panel = Panel::Agent;
                self.fixed = true;
                self.side = true;
            }
            self.list_fields(ui, locked);
            self.mark_button(ui);
        } else if self.offer.is_some() && action(ui, "Zur Prüfung", 153., true, true) {
            self.panel = Panel::Agent;
            self.side = true
        }

        true
    }
    fn list_fields(&mut self, ui: &mut Ui, locked: bool) {
        let s = self.recipe.paint.surfaces;
        if s.is_empty() {
            return;
        }
        ui.add_space(5.);
        title(ui, "Einzelne Flächen");
        for choice in s.iter() {
            let typ = if choice.band.is_some() {
                "Teilfläche"
            } else {
                "Fläche"
            };
            let name = format!("{typ} {}  ·  {}", choice.field, choice.material.label());
            if ui
                .add_enabled_ui(!locked, |ui| {
                    ui.selectable_label(
                        Some(choice.field) == self.finish.field,
                        txt(name).size(13.),
                    )
                })
                .inner
                .clicked()
            {
                let res = self.select_field(Some(choice.field));
                self.check(res)
            }
        }
    }
}
