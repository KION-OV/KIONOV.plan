use super::*;
use crate::{
    app::{bold, txt, RED, SUB, TEAL},
    detail_ui::button,
};
use egui::{Align, Label, Layout};

struct Job {
    pr: Progress,
    rx: mpsc::Receiver<Result<PreparedCloud>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.pr.stop();
    }
}
#[derive(Default)]
pub(crate) struct Viewer {
    pub(super) which: bool,
    pub(super) view: View,
    pub(super) stream: Option<Stream>,
    job: Option<Job>,
    pub(super) a: Option<Point>,
    pub(super) b: Option<Point>,
    pub(super) note: String,
    pub(super) bad: bool,
    pub(super) last_rect: Option<Rect>,
    pub(super) surface: flaechen::Surface,
    pub(super) bauteile: bauteile::Bauteile,
}
fn n(x: u64) -> String {
    let s = x.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            result.push('\u{202f}')
        };
        result.push(c)
    }
    result
}
fn position(p: Point) -> String {
    let [x, y, z] = p.xyz;
    format!(
        "Punkt {} · Station {}\nX {x:.5} m   Y {y:.5} m   Z {z:.5} m",
        n(p.row),
        p.scan + 1
    )
}
pub(super) fn coords(source: &Source, d: Distance) -> Vec<u8> {
    let mut out = String::from(
        "Punkt;Quelle_SHA256;Station;Quellnummer;X_m;Y_m;Z_m;Abstand_m;Grundriss_m;Delta_Z_m\r\n",
    );
    for (s, p) in [("A", d.a), ("B", d.b)] {
        let [x, y, z] = p.xyz;
        out += &format!(
            "{s};{};{};{};{x};{y};{z};{};{};{}\r\n",
            source.hash,
            p.scan + 1,
            p.row,
            d.metres(),
            d.flat(),
            d.height()
        );
    }
    out.into_bytes()
}
pub(super) fn pick<'a>(
    cam: &Camera,
    points: impl Iterator<Item = &'a Point>,
    cursor: Pos2,
    radius: f32,
) -> Option<Point> {
    if !cam.rect.contains(cursor) {
        return None;
    }
    let mut best = None;
    let mut score = (false, -f64::INFINITY, -f32::INFINITY);
    let extent = radius.max(1.0) * radius.max(1.0);
    for p in points {
        let s = cam.map(p.xyz);
        let ds = cursor.distance_sq(s);
        if ds > 64. || !cam.rect.contains(s) {
            continue;
        }
        let near = dot(delta(p.xyz, cam.center), cam.eye);
        // Bei überdeckten Punkten gilt zuerst der Tiefentest am Klick.
        // Im Fangkreis gewinnt der nächste sichtbare Messpunkt.
        let key = if ds <= extent {
            (true, near, -ds)
        } else {
            (false, -(ds as f64), near as f32)
        };
        if key > score {
            score = key;
            best = Some(*p);
        }
    }
    best
}
fn gesture(view: &mut View, r: Rect, response: &egui::Response) {
    let shift = response.ctx.input(|s| s.modifiers.shift);
    if response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
        || response.dragged() && shift
    {
        view.pan += response.drag_delta();
    } else if response.dragged() {
        let d = response.drag_delta();
        view.yaw = (view.yaw + f64::from(d.x) * 0.008).rem_euclid(std::f64::consts::TAU);
        view.pitch = (view.pitch + f64::from(d.y) * 0.009)
            .clamp(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
    }
    if response.hovered() {
        let (scroll, z) = response
            .ctx
            .input(|s| (s.smooth_scroll_delta.y, s.zoom_delta()));
        let zoom = (view.zoom * z * (scroll / 250.).exp()).clamp(0.15, 4096.);
        if zoom != view.zoom {
            let at = response.hover_pos().unwrap_or(r.center()) - r.center();
            view.pan = at - (at - view.pan) * (zoom / view.zoom);
            view.zoom = zoom;
        }
    }
    if response.double_clicked() {
        *view = View::default();
    }
}
fn overlay(p: &egui::Painter, cam: &Camera, a: Option<Point>, b: Option<Point>) {
    let Some(a) = a else { return };
    let aa = cam.map(a.xyz);
    if let Some(b) = b {
        let bb = cam.map(b.xyz);
        p.line_segment([aa, bb], Stroke::new(4.5_f32, Color32::WHITE));
        p.line_segment([aa, bb], Stroke::new(2_f32, TEAL));
    }
    for (i, m) in [Some(a), b].into_iter().enumerate() {
        if let Some(q) = m {
            let pos = cam.map(q.xyz);
            if !cam.rect.expand(12.).contains(pos) {
                continue;
            }
            p.circle_filled(pos, 6., Color32::WHITE);
            p.circle_filled(pos, 3.8, TEAL);
            let d = pos + vec2(if i == 0 { -14. } else { 14. }, -14.);
            p.circle_filled(d, 10., Color32::from_rgb(17, 32, 51));
            p.text(
                d,
                egui::Align2::CENTER_CENTER,
                if i == 0 { "A" } else { "B" },
                egui::FontId::proportional(13.),
                Color32::WHITE,
            );
        }
    }
}
impl Viewer {
    #[cfg(test)]
    pub(crate) fn faces(&self) -> bool {
        self.surface.result.is_some()
    }
    #[cfg(test)]
    pub(crate) fn status(&self) -> String {
        if self.surface.open {
            return self.surface.state().to_owned();
        }
        self.note.clone()
    }
    #[cfg(test)]
    pub(crate) fn ready(&self) -> bool {
        self.stream.is_some() && !self.bad
    }
    pub(crate) fn loading(&self) -> bool {
        self.job.is_some() || self.surface.loading() || self.bauteile.laedt()
    }
    pub(in crate::laserscan) fn start(
        scene: &Scene,
        other: bool,
        root: Option<PathBuf>,
        c: &Context,
        rebuild: bool,
    ) -> Self {
        let mut v = Self {
            which: other,
            ..Default::default()
        };
        let Some(s) = (if other { &scene.other } else { &scene.base }).clone() else {
            v.fail("Kein Scan ausgewählt.");
            return v;
        };
        let Some(root) = root else {
            v.fail("Kein lokaler Arbeitsordner verfügbar.");
            return v;
        };
        v.launch(c, move |pr| cache::prepare(&s, &root, pr, rebuild));
        v
    }
    pub(super) fn launch(
        &mut self,
        c: &Context,
        f: impl FnOnce(&Progress) -> Result<PreparedCloud> + Send + 'static,
    ) {
        let pr = Progress::default();
        let p = pr.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = c.clone();
        match std::thread::Builder::new()
            .name("Punktwolke vorbereiten".into())
            .spawn(move || {
                let result = f(&p);
                let _ = tx.send(result);
                ctx.request_repaint()
            }) {
            Ok(_) => self.job = Some(Job { pr, rx }),
            Err(e) => self.fail(e.to_string()),
        }
    }
    fn fail(&mut self, m: impl Into<String>) {
        self.note = m.into();
        self.bad = true;
    }
    fn poll(&mut self, c: &Context) {
        let Some(j) = self.job.as_ref() else { return };
        let result = match j.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(95));
                return;
            }
            Err(_) => Err("Aufbau der Punktwolke unterbrochen.".into()),
            Ok(v) => v.and_then(|prepared| {
                j.pr.check()?;
                Stream::new(prepared, c.clone())
            }),
        };
        self.job = None;
        match result {
            Ok(stream) => {
                self.stream = Some(stream);
                self.bad = false;
                self.note.clear()
            }
            Err(e) => self.fail(e),
        }
    }
    pub(super) fn select(&mut self, p: Option<Point>) {
        self.bad = false;
        self.note.clear();
        let Some(p) = p else {
            self.note = "Kein Messpunkt getroffen. Näher heranzoomen und erneut wählen.".into();
            return;
        };
        if self.b.is_some() || self.a.is_none() {
            self.a = Some(p);
            self.b = None
        } else if self.a.is_some_and(|a| a.row == p.row) {
            self.note = "Für B einen anderen Messpunkt wählen.".into()
        } else {
            self.b = Some(p)
        }
    }
    pub(super) fn plot(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let (rect, response) = ui.allocate_exact_size(vec2(w, h.max(84.)), Sense::click_and_drag());
        self.last_rect = Some(rect);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4., Color32::from_rgb(239, 245, 248));
        if self.stream.is_none() {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(18.)), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((rect.height() * 0.32 - 18.).max(0.));
                    if let Some(j) = self.job.as_ref() {
                        ui.spinner();
                        ui.label(bold("Punkte einlesen und Kacheln prüfen", 16.));
                        let (done, total) = j.pr.counts();
                        if total > 0 {
                            ui.add(
                                egui::ProgressBar::new(
                                    (done as f64 / total as f64).clamp(0., 1.) as f32
                                )
                                .desired_width(280.)
                                .show_percentage(),
                            );
                        }
                        if ui.button("Stoppen").clicked() {
                            j.pr.stop()
                        }
                    } else {
                        ui.label(bold("Keine Punktwolke verfügbar", 16.));
                        ui.label(txt(&self.note).color(RED));
                    }
                })
            });
            return;
        }
        let stream = self.stream.as_mut().unwrap();
        gesture(&mut self.view, rect, &response);
        let cam = Camera::new(self.view, stream.source.bounds, rect);
        let moving = stream.update(&cam, self.view, ui.ctx());
        let list = stream.current(&cam, moving);
        let r = (1.03 + self.view.zoom.sqrt() * 0.24).clamp(1.12, 3.4);
        let click = if response.clicked() && !response.double_clicked() {
            response.interact_pointer_pos()
        } else {
            None
        };
        let mut chosen = None;
        if let Some(format) = crate::raum::point_target(ui.ctx()) {
            if let Some(pos) = click {
                chosen = pick(&cam, list.iter().flat_map(|b| b.points.iter()), pos, r);
            }
            painter.add(gpu::paint(format, list, &cam, stream.stats.clone(), r));
        } else {
            // Ersatzanzeige ohne WGPU. Zeichnen und Treffen verwenden dieselbe Auswahl.
            let step = list
                .iter()
                .map(|b| b.points.len())
                .sum::<usize>()
                .div_ceil(22_000)
                .max(1);
            let mut pts = list
                .iter()
                .flat_map(|b| b.points.iter().step_by(step))
                .filter_map(|p| {
                    let at = cam.map(p.xyz);
                    if !rect.contains(at) {
                        return None;
                    }
                    Some((dot(delta(p.xyz, cam.center), cam.eye), p, at))
                })
                .collect::<Vec<_>>();
            pts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            for &(_, p, at) in &pts {
                let [r0, g, b] = gpu::color(p, stream.source.bounds);
                painter.circle_filled(at, r, Color32::from_rgb(r0, g, b));
            }
            if let Some(pos) = click {
                chosen = pick(&cam, pts.iter().map(|p| p.1), pos, r)
            }
        }
        let failed = stream.error.clone();
        let progress = if stream.desired.is_empty() {
            if stream.source.points <= OVERVIEW as u64 {
                format!("{} Punkte", n(stream.source.points))
            } else {
                format!("Übersicht · {} Punkte", n(stream.low.points.len() as u64))
            }
        } else {
            format!(
                "{} von {} Kacheln",
                stream.blocks.len(),
                stream.desired.len()
            )
        };
        let line = format!("{progress}    ·    {:.1}×", self.view.zoom).replace('.', ",");
        let font = egui::FontId::proportional(12.);
        let label = painter.layout_no_wrap(line, font, Color32::WHITE);
        let pos = rect.left_top() + vec2(16., 13.);
        painter.rect_filled(
            Rect::from_min_size(pos, label.size()).expand2(vec2(8., 5.)),
            4.,
            Color32::from_rgb(17, 32, 51),
        );
        painter.galley(pos, label, Color32::WHITE);
        if let Some(e) = failed {
            self.fail(e);
            self.a = None;
            self.b = None
        } else if click.is_some() {
            if self.surface.open && self.surface.bauteile {
                self.bauteile.pick(chosen)
            } else if self.surface.open {
                self.surface.pick(chosen)
            } else {
                self.select(chosen)
            }
        }
        if self.surface.open && self.surface.bauteile {
            self.bauteile.mark(&painter, &cam)
        } else if self.surface.open {
            self.surface.mark(&painter, &cam)
        } else {
            overlay(&painter, &cam, self.a, self.b);
        }
    }
    fn values(&mut self, ui: &mut Ui, w: f32) {
        if let (Some(a), Some(b)) = (self.a, self.b) {
            let d = Distance { a, b };
            ui.horizontal(|ui| {
                ui.label(
                    bold(
                        format!("Raummaß {:.1} mm", d.metres() * 1000.).replace('.', ","),
                        15.,
                    )
                    .color(TEAL),
                );
                ui.label(
                    txt(format!(
                        "Grundriss {:.1} mm   ·   ΔZ {:+.1} mm",
                        d.flat() * 1000.,
                        d.height() * 1000.
                    ))
                    .size(13.),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("CSV …").clicked() {
                        if let (Some(s), Some(dir)) =
                            (&self.stream, rfd::FileDialog::new().pick_folder())
                        {
                            match crate::ausgabe::save_folder(
                                &dir,
                                "Scanmass",
                                vec![("Messpunkte.csv".into(), coords(&s.source, d))],
                            ) {
                                Ok(v) => {
                                    self.note = format!(
                                        "Maß und Messpunkte in {} gespeichert.",
                                        v.display()
                                    );
                                    self.bad = false
                                }
                                Err(e) => self.fail(e),
                            }
                        }
                    }
                });
            });
        } else if self.stream.is_some() {
            ui.label(bold(
                if self.a.is_some() {
                    "Zweiten Messpunkt wählen"
                } else {
                    "Zwei Messpunkte für den Abstand wählen"
                },
                14.,
            ));
        }
        if let Some(a) = self.a {
            ui.horizontal(|ui| {
                for (i, p) in [Some(a), self.b].into_iter().enumerate() {
                    if let Some(p) = p {
                        let [x, y, z] = p.xyz;
                        let name = if i == 0 { 'A' } else { 'B' };
                        let t = if w > 1080. {
                            format!("{name} · #{}    {x:.3} / {y:.3} / {z:.3} m", n(p.row))
                        } else {
                            format!("{name} · #{}    Z {z:.4} m", n(p.row))
                        };
                        ui.add_sized(
                            [w * 0.48, 18.],
                            Label::new(txt(t.replace('.', ",")).size(13.).color(SUB)).truncate(),
                        )
                        .on_hover_text(position(p));
                    }
                }
            });
        } else if self.stream.is_some() {
            ui.add(Label::new(txt("Ziehen zum Drehen · Umschalt und Ziehen zum Verschieben · Mausrad zum Zoomen").size(13.).color(SUB)).truncate());
        }
    }
    /// AUF-15: Bestätigter Auftrag aus der Bauteilprüfung.
    pub(in crate::laserscan) fn take_vorgang(
        &mut self,
    ) -> Option<super::super::kandidaten::Vorgang> {
        self.bauteile.auftrag()
    }
    pub(in crate::laserscan) fn melden(&mut self, r: Result<String>) {
        self.bauteile.melden(r)
    }
    pub(in crate::laserscan) fn take_room(
        &mut self,
        c: &Context,
        s: &Scene,
    ) -> Option<Box<modell::dialog::Session>> {
        let v = &mut self.surface;
        if !std::mem::take(&mut v.requested) {
            return None;
        }
        let st = v.result.as_ref()?.clone();
        Some(Box::new(modell::dialog::Session::launch(
            c,
            s,
            st,
            v.ignored.clone(),
        )))
    }
    pub(in crate::laserscan) fn show(
        &mut self,
        ui: &mut Ui,
        w: f32,
        h: f32,
        scene: &Scene,
        p: &Plan,
    ) -> bool {
        self.poll(ui.ctx());
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(bold("Punktwolke", 20.));
            if scene.other.is_some() {
                for (other, text) in [(false, "Scan A"), (true, "Scan B")] {
                    if ui.selectable_label(other == self.which, text).clicked()
                        && other != self.which
                    {
                        *self = Self::start(scene, other, p.files.scan_root(), ui.ctx(), false);
                    }
                }
            }
            if ui.button("Übersicht").clicked() {
                self.view = View::default()
            }
            if ui.button("Vorne").clicked() {
                self.view = View {
                    pitch: 0.,
                    yaw: 0.,
                    ..View::default()
                }
            }
            if ui.button("Oben").clicked() {
                self.view = View {
                    pitch: std::f64::consts::FRAC_PI_2,
                    yaw: 0.,
                    ..View::default()
                }
            }
            if self.a.is_some() && ui.button("Maß löschen").clicked() {
                self.a = None;
                self.b = None;
                self.note.clear();
            }
        });
        ui.separator();
        if self.surface.open && self.stream.as_ref().is_some_and(|s| s.error.is_none()) {
            // AUF-15
            if self.surface.bauteile {
                self.plot(ui, w, (h - if w < 850. { 190. } else { 142. }).max(95.));
                ui.add_space(3.);
                let f = &self.surface;
                let study = f.result.as_ref().filter(|_| !f.stale());
                let zurueck =
                    self.bauteile
                        .zeigen(ui, study, &f.ignored, scene, self.which, p);
                if zurueck {
                    self.surface.bauteile = false;
                    // Nach neuer Flächenauswahl keine früheren Funde vormerken.
                    self.bauteile = Default::default();
                }
                return false;
            }
            let rect = self
                .last_rect
                .unwrap_or_else(|| ui.available_rect_before_wrap());
            self.surface
                .tools(ui, self.stream.as_ref().unwrap(), self.view, rect);
            self.plot(ui, w, (h - 76.).max(95.));
            ui.add_space(3.);
            self.surface.results(ui, w);
            ui.separator();
            self.surface.footer(ui, self.stream.as_ref().unwrap());
            return false;
        } else if self.surface.open {
            self.surface = Default::default();
        }
        self.plot(ui, w, (h - 40.).max(115.));
        ui.add_space(4.);
        self.values(ui, w);
        ui.separator();
        if self.note.is_empty() {
            if let Some(s) = self.stream.as_ref() {
                let kind = if crate::raum::point_target(ui.ctx()).is_some() {
                    "GPU"
                } else {
                    "CPU · Auswahl"
                };
                let info = format!(
                    "{} · {} Messpunkte · lokale Scankoordinaten",
                    kind,
                    n(s.source.points)
                );
                ui.add(Label::new(txt(info).size(13.).color(SUB)).truncate())
                    .on_hover_text(format!(
                        "{} · {} Kacheln · {:.1} MiB\nSHA-256 · {}",
                        if s.cached {
                            "Wieder geöffnet"
                        } else {
                            "Neu aufgebaut"
                        },
                        s.pages.len(),
                        s.bytes as f64 / 1048576.,
                        s.source.hash
                    ));
            }
        } else {
            ui.add(
                Label::new(
                    txt(&self.note)
                        .size(13.)
                        .color(if self.bad { RED } else { SUB }),
                )
                .truncate(),
            )
            .on_hover_text(&self.note);
        }
        ui.horizontal(|ui| {
            if button(ui, 157., "Zum Scanvergleich", false).clicked() {
                close = true
            }
            if self.stream.as_ref().is_some_and(|q| q.error.is_none())
                && button(ui, 106., "Flächen", true).clicked()
            {
                self.surface.begin();
                self.a = None;
                self.b = None;
                self.note.clear();
                self.bad = false;
            }
            if self.bad && self.job.is_none() && button(ui, 137., "Neu aufbauen", true).clicked() {
                *self = Self::start(scene, self.which, p.files.scan_root(), ui.ctx(), true);
            }
        });
        close
    }
}
