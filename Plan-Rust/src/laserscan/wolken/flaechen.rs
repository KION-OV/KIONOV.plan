use super::super::befund::Study;
use super::*;
use crate::app::{bold, txt, RED, SUB, TEAL};
use crate::detail_ui::button;
use aufmasskern::flaechen::{self as plane, Face};
use egui::{Label, RichText};

#[derive(Default)]
pub(super) struct Surface {
    pub open: bool,
    pub result: Option<Study>,
    selected: usize,
    pub requested: bool,
    pub ignored: BTreeSet<usize>,
    /// AUF-15: Bauteilsuche statt der Flächen zeigen.
    pub bauteile: bool,
    tolerance: f64,
    pub manual: bool,
    scope: bool,
    seeds: Vec<Point>,
    job: Option<Job>,
    note: String,
    bad: bool,
}
struct Job {
    pr: Progress,
    rx: mpsc::Receiver<Result<Study>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.pr.stop()
    }
}
fn mm(t: f64) -> String {
    format!("{:.2}", t * 1000.).replace('.', ",")
}
fn size(t: f64) -> String {
    format!("{:.3}", t).replace('.', ",")
}
fn deg(t: f64) -> String {
    format!("{t:.2}°").replace('.', ",")
}
fn label(f: &Face) -> &'static str {
    match f.slope() {
        v if v >= 89.5 => "Stehend",
        v if v <= 0.5 => "Waagrecht",
        _ => "Geneigt",
    }
}

fn gather(
    list: Vec<Arc<Block>>,
    cam: Camera,
    scope: bool,
    seed: Vec<Point>,
    pr: &Progress,
) -> Result<(Vec<Point>, u64)> {
    let mut unique = BTreeMap::new();
    for b in list {
        pr.check()?;
        for p in &b.points {
            if !scope || cam.rect.contains(cam.map(p.xyz)) {
                unique.entry(p.row).or_insert(*p);
            }
        }
    }
    let mut keep = BTreeMap::new();
    for p in seed {
        unique.remove(&p.row);
        keep.insert(p.row, p);
    }
    let n = unique.len() + keep.len();
    let mut sample = Sample::new(98_304 - keep.len());
    for p in unique.into_values() {
        sample.offer(p)
    }
    for p in sample.finish() {
        keep.insert(p.row, p);
    }
    Ok((keep.into_values().collect(), n as u64))
}
impl Surface {
    pub fn loading(&self) -> bool {
        self.job.is_some()
    }
    #[cfg(test)]
    pub fn state(&self) -> &str {
        &self.note
    }
    pub fn begin(&mut self) {
        self.open = true;
        if self.tolerance <= 0. {
            self.tolerance = 8.
        }
    }
    pub fn set(&mut self, x: Study) {
        self.begin();
        self.ignored.clear();
        self.bad = false;
        self.note.clear();
        self.selected = x
            .found
            .iter()
            .position(|f| f.slope() > 5. && f.slope() < 89.5)
            .or_else(|| x.found.iter().position(|f| f.slope() > 75.))
            .unwrap_or_default();
        self.tolerance = x.tol * 1000.;
        self.scope = x.span;
        self.seeds.clear();
        self.result = Some(x);
        self.manual = false;
    }
    fn fail(&mut self, e: impl Into<String>) {
        self.note = e.into();
        self.bad = true;
    }
    fn clear(&mut self) {
        self.job = None;
        self.result = None;
        self.manual = false;
        self.ignored.clear();
        self.seeds.clear();
        self.selected = 0;
        self.bad = false;
        self.note.clear()
    }
    pub(super) fn stale(&self) -> bool {
        self.result
            .as_ref()
            .is_some_and(|x| x.span != self.scope || (x.tol * 1000. - self.tolerance).abs() > 1e-6)
    }
    fn run(&mut self, c: &Context, s: &Stream, v: View, rect: Rect) {
        if self.job.is_some() {
            return;
        }
        if s.error.is_some() {
            self.fail("Beschädigte Punktkacheln zuerst neu aufbauen.");
            return;
        }
        if self.manual && self.seeds.len() != 3 {
            self.fail("Drei Messpunkte auf derselben Fläche wählen.");
            return;
        }
        let cam = Camera::new(v, s.source.bounds, rect);
        // Liste der für diesen Durchgang verfügbaren Blöcke festhalten.
        let list = if self.scope {
            s.current(&cam, false)
        } else {
            vec![s.low.clone()]
        };
        let pr = Progress::default();
        let p = pr.clone();
        let seeds = if self.manual {
            self.seeds.clone()
        } else {
            vec![]
        };
        let scope = self.scope;
        let tol = self.tolerance * 0.001;
        let source = s.source.clone();
        let ctx = c.clone();
        let (tx, rx) = mpsc::channel();
        self.note.clear();
        self.bad = false;
        match std::thread::Builder::new()
            .name("Messflächen".into())
            .spawn(move || {
                let result = (|| {
                    let manual = if seeds.len() == 3 {
                        Some([seeds[0].row, seeds[1].row, seeds[2].row])
                    } else {
                        None
                    };
                    let (sample, n) = gather(list, cam, scope, seeds, &p)?;
                    Study::make(source, sample, n, scope, tol, manual, &p)
                })();
                let _ = tx.send(result);
                ctx.request_repaint()
            }) {
            Ok(_) => self.job = Some(Job { pr, rx }),
            Err(e) => self.fail(e.to_string()),
        }
    }
    fn ergaenzen(&mut self, c: &Context, s: &Stream) {
        let (Some(st), [a, b, d]) = (&self.result, self.seeds.as_slice()) else {
            return;
        };
        if st.source.hash != s.source.hash || st.source.unit != s.source.unit || self.stale() {
            return self.fail("Scan, Suchabstand oder Ausschnitt geändert. Zuerst neu bestimmen.");
        }
        if !self.ignored.is_empty() {
            return self.fail("Vor dem Ergänzen ausgeblendete Flächen wieder einblenden.");
        }
        let seed = [a.row, b.row, d.row];
        let st = st.clone();
        let pr = Progress::default();
        let (p, ctx) = (pr.clone(), c.clone());
        let (tx, rx) = mpsc::channel();
        match std::thread::Builder::new()
            .name("Messfläche ergänzen".into())
            .spawn(move || {
                let _ = tx.send(st.ergaenzen(seed, &p));
                ctx.request_repaint();
            }) {
            Ok(_) => self.job = Some(Job { pr, rx }),
            Err(e) => self.fail(e.to_string()),
        }
    }
    fn poll(&mut self, c: &Context) {
        let Some(j) = self.job.as_ref() else { return };
        let result = match j.rx.try_recv() {
            Ok(v) => j.pr.check().and(v),
            Err(mpsc::TryRecvError::Disconnected) => Err("Flächenprüfung unterbrochen.".into()),
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(100));
                return;
            }
        };
        self.job = None;
        match result {
            Ok(st) => self.set(st),
            Err(e) => self.fail(e),
        }
    }
    pub fn pick(&mut self, hit: Option<Point>) {
        if self.job.is_some() {
            return;
        }
        self.note.clear();
        self.bad = false;
        let Some(p) = hit else {
            self.fail("Keinen Messpunkt getroffen. Den Ausschnitt vergrößern.");
            return;
        };
        if self.manual {
            if let Some(i) = self.seeds.iter().position(|q| q.row == p.row) {
                self.seeds.remove(i);
                return;
            }
            if self.seeds.len() >= 3 {
                self.fail("Zum Austauschen einen markierten Punkt abwählen.");
                return;
            }
            self.seeds.push(p);
            return;
        }
        if let Some(x) = self.result.as_ref() {
            if let Some(i) = x
                .found
                .iter()
                .position(|f| f.rows.binary_search(&p.row).is_ok())
            {
                self.selected = i
            } else {
                self.note = format!("Punkt {} ist keiner ermittelten Fläche zugeordnet.", p.row);
            }
        }
    }
    pub fn mark(&self, p: &egui::Painter, cam: &Camera) {
        if !self.open {
            return;
        }
        if self.manual {
            for (i, s) in self.seeds.iter().enumerate() {
                let pos = cam.map(s.xyz);
                p.circle_filled(pos, 8., TEAL);
                p.circle_stroke(pos, 8., Stroke::new(1.5_f32, Color32::WHITE));
                p.text(
                    pos,
                    egui::Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    egui::FontId::proportional(12.),
                    Color32::WHITE,
                );
            }
            return;
        }
        let Some(x) = &self.result else { return };
        let Some(f) = x.found.get(self.selected) else {
            return;
        };
        let muted = self.ignored.contains(&self.selected) || self.stale();
        let stroke = if muted { SUB } else { TEAL };
        let fill = if muted {
            Color32::from_rgba_unmultiplied(78, 100, 119, 63)
        } else {
            Color32::from_rgba_unmultiplied(6, 185, 197, 122)
        };
        let sup = &f.support;
        let [w, h] = f.size();
        let point = |u: usize, v: usize| {
            cam.map(f.at([
                f.min[0] + u as f64 * w / sup.columns as f64,
                f.min[1] + v as f64 * h / sup.rows as f64,
            ]))
        };
        let mut mesh = egui::Mesh::default();
        let mut borders = Vec::new();
        for row in 0..sup.rows {
            for col in 0..sup.columns {
                let i = row * sup.columns + col;
                if sup.counts[i] == 0 {
                    continue;
                }
                let q = [
                    point(col, row),
                    point(col + 1, row),
                    point(col + 1, row + 1),
                    point(col, row + 1),
                ];
                if !cam.rect.intersects(Rect::from_points(&q)) {
                    continue;
                }
                let base = mesh.vertices.len() as u32;
                for a in q {
                    mesh.colored_vertex(a, fill)
                }
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base, base + 2, base + 3);
                let edge = [
                    row == 0 || sup.counts[i - sup.columns] == 0,
                    col + 1 == sup.columns || sup.counts[i + 1] == 0,
                    row + 1 == sup.rows || sup.counts[i + sup.columns] == 0,
                    col == 0 || sup.counts[i - 1] == 0,
                ];
                for j in 0..4 {
                    if edge[j] {
                        borders.push(egui::Shape::line_segment(
                            [q[j], q[(j + 1) % 4]],
                            Stroke::new(1.6_f32, stroke),
                        ))
                    }
                }
            }
        }
        p.add(egui::Shape::mesh(mesh));
        p.extend(borders);
        if !muted {
            for corner in x.kept(&self.ignored) {
                let Some(d) = corner.extension(self.selected) else {
                    continue;
                };
                let q = cam.map(corner.xyz);
                if d > f.tolerance {
                    let mut a = corner.xyz;
                    a[2] += if a[2] < f.origin[2] { d } else { -d };
                    p.line_segment([q, cam.map(a)], (2.2_f32, Color32::from_rgb(204, 107, 19)));
                    let label = p.layout_no_wrap(
                        format!("{} mm abgeleitet", mm(d)),
                        egui::FontId::proportional(12.),
                        Color32::WHITE,
                    );
                    let mut loc = q + vec2(12., 8.);
                    let clip = p.clip_rect().shrink(10.);
                    if !clip.contains(q) {
                        continue;
                    }
                    loc.x = loc.x.clamp(
                        clip.left(),
                        (clip.right() - label.size().x).max(clip.left()),
                    );
                    loc.y = loc
                        .y
                        .clamp(clip.top(), (clip.bottom() - label.size().y).max(clip.top()));
                    p.rect_filled(
                        Rect::from_min_size(loc, label.size()).expand2(vec2(6., 3.)),
                        3.,
                        Color32::from_rgb(135, 70, 21),
                    );
                    if clip.contains(q) {
                        p.galley(loc, label, Color32::WHITE);
                    }
                }
                p.circle_filled(q, 4.4, Color32::WHITE);
                p.circle_filled(q, 2.7, Color32::from_rgb(204, 107, 19));
            }
            for (j, g) in x.found.iter().enumerate() {
                if j == self.selected || self.ignored.contains(&j) {
                    continue;
                }
                if let Some(e) = plane::edge(f, g) {
                    let ends = [cam.map(e.start), cam.map(e.end)];
                    p.line_segment(ends, Stroke::new(3.8_f32, Color32::WHITE));
                    p.line_segment(ends, Stroke::new(2.2_f32, Color32::from_rgb(204, 107, 19)));
                    if f.slope() > 60. && g.slope() > 60. {
                        let at = ends[0].lerp(ends[1], 0.5);
                        let txt = p.layout_no_wrap(
                            deg(e.angle),
                            egui::FontId::proportional(13.),
                            Color32::WHITE,
                        );
                        let rect = Rect::from_center_size(at, txt.size());
                        p.rect_filled(
                            rect.expand2(vec2(7., 4.)),
                            4.,
                            Color32::from_rgb(17, 32, 51),
                        );
                        p.galley(rect.min, txt, Color32::WHITE);
                    }
                }
            }
        }
    }
    fn save(&mut self) {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let Some(x) = &self.result else { return };
        match x
            .files(&self.ignored)
            .and_then(|files| crate::ausgabe::save_folder(&dir, "Scanbefund", files))
        {
            Ok(path) => {
                self.bad = false;
                self.note = format!("Flächen und Messpunkte in {} gespeichert.", path.display())
            }
            Err(e) => self.fail(e),
        }
    }
    pub fn tools(&mut self, ui: &mut Ui, s: &Stream, v: View, rect: Rect) {
        self.poll(ui.ctx());
        if let Some(j) = &self.job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(bold("Ebenen und Schnittkanten prüfen", 14.));
                if ui.button("Stoppen").clicked() {
                    j.pr.stop()
                }
            });
            return;
        }
        ui.horizontal_wrapped(|ui|{
            if ui.selectable_label(!self.manual,"Automatisch").clicked()&&self.manual{self.manual=false;self.seeds.clear();self.note.clear();}
            if ui.selectable_label(self.manual,"Drei Punkte").clicked()&&!self.manual{self.manual=true;self.seeds.clear();self.note.clear();}
            ui.add(egui::DragValue::new(&mut self.tolerance).range(0.1..=250.).speed(0.25).custom_formatter(|n,_|format!("{n:.2}").replace('.',",")).custom_parser(|s|s.replace(',',".").parse::<f64>().ok()).suffix(" mm")).on_hover_text("Größter zulässiger Abstand eines Messpunkts von der Ebene");
            ui.checkbox(&mut self.scope,"Ausschnitt").on_hover_text("Messpunkte im Bildausschnitt einschließlich der dahinterliegenden Flächen. Ohne Haken die Übersicht des gesamten Scans verwenden.");
            if ui.add_enabled_ui(!self.manual||self.seeds.len()==3,|ui|button(ui,if self.manual{148.}else{135.},if self.manual{"Ebene bestimmen"}else{"Flächen suchen"},true)).inner.clicked(){self.run(ui.ctx(),s,v,rect)}
            if self.manual && self.result.is_some() && self.job.is_none()
                && ui.add_enabled(self.seeds.len()==3, egui::Button::new("Fläche ergänzen"))
                    .on_hover_text("Weitere Stufe, Podest oder Dachseite in derselben Prüfmenge bestimmen.").clicked() {
                self.ergaenzen(ui.ctx(),s);
            }
            if self.manual&&!self.seeds.is_empty()&&ui.button("Letzten lösen").clicked(){self.seeds.pop();}
            if !self.manual&&ui.button("Bauteile").on_hover_text("Bauteile und sichtbare Anlagen suchen und prüfen").clicked(){self.bauteile=true;} // AUF-15
        });
    }
    pub fn results(&mut self, ui: &mut Ui, w: f32) {
        if self.manual {
            ui.label(bold(
                format!(
                    "{} von 3 Punkten · dieselbe Oberfläche an drei getrennten Stellen wählen",
                    self.seeds.len()
                ),
                14.,
            ));
            ui.label(txt("Eine Markierung erneut anklicken, um sie zu lösen. Aus den Nachbarpunkten wird die Ebene verfeinert.").size(13.).color(SUB));
            return;
        }
        let Some(st) = self.result.as_ref() else {
            ui.label(bold("Flächen im Bestand erkennen", 15.));
            ui.label(txt("Suche zusammenhängende Ebenen oder wähle drei Punkte auf einer Fläche. Ausschnitt berücksichtigt auch verdeckte Messpunkte.").size(13.).color(SUB));
            return;
        };
        ui.horizontal_wrapped(|ui| {
            let selected = self.selected;
            let muted = self.ignored.contains(&selected);
            let f = &st.found[selected];
            egui::ComboBox::from_id_salt("Messflächen")
                .width(146.)
                .selected_text(format!("{} · {}", selected + 1, label(f)))
                .show_ui(ui, |ui| {
                    for (i, g) in st.found.iter().enumerate() {
                        let state = if self.ignored.contains(&i) {
                            " · verworfen"
                        } else {
                            ""
                        };
                        ui.selectable_value(
                            &mut self.selected,
                            i,
                            format!("{} · {} · {} Punkte{state}", i + 1, label(g), g.rows.len()),
                        );
                    }
                });
            if ui
                .button(if muted { "Einbeziehen" } else { "Verwerfen" })
                .clicked()
            {
                if muted {
                    self.ignored.remove(&selected);
                } else {
                    self.ignored.insert(selected);
                }
            }
            let [a, b] = f.size();
            ui.label(
                bold(format!("Messfeld {} × {} m", size(a), size(b)), 14.).color(if muted {
                    SUB
                } else {
                    TEAL
                }),
            )
            .on_hover_text(
                "Ausdehnung entlang der Ebenenachsen. Lücken sind möglich. Eine gemessene Raumhöhe braucht eigene Bezugspunkte oben und unten.",
            );
            ui.label(txt(deg(f.slope())).size(14.))
                .on_hover_text("Neigung der Ebene gegenüber der Horizontalen");
            if w > 850. {
                ui.label(txt(format!("{} Messpunkte", f.rows.len())).size(13.));
            }
        });
        let f = &st.found[self.selected];
        let count = st.found.len() - self.ignored.len();
        let t = format!(
            "{count} von {} Flächen · RMS {} mm · P95 {} mm · {:.0} % Raster belegt",
            st.found.len(),
            mm(f.rms),
            mm(f.p95),
            f.occupied() * 100.
        );
        ui.add(Label::new(txt(t).size(13.).color(SUB)).truncate()).on_hover_text(format!("{} von {} geprüften Punkten stützen diese Ebene. Abstand zur Ebene in 95 % der Fälle höchstens {} mm. Leere Rasterfelder bleiben unbekannt.",f.rows.len(),st.sample.len(),mm(f.p95)));
    }
    pub fn footer(&mut self, ui: &mut Ui, s: &Stream) -> bool {
        let stale = self.stale();
        let text = if !self.note.is_empty() {
            self.note.clone()
        } else if stale {
            "Der Suchbereich oder die Toleranz wurde geändert. Bitte neu berechnen.".into()
        } else if let Some(x) = &self.result {
            let extension = x
                .kept(&self.ignored)
                .filter_map(|j| j.extension(self.selected))
                .filter(|&gap| gap > x.tol)
                .max_by(f64::total_cmp);
            if let Some(extra) = extension {
                format!(
                    "Ecke geometrisch abgeleitet · {} mm bis zum Messfeld · Raumhöhe offen",
                    mm(extra)
                )
            } else {
                format!(
                    "{} aus {} Messpunkten ausgewertet · Flächenbeleg ohne Bauteiländerung",
                    x.sample.len(),
                    s.source.points
                )
            }
        } else {
            format!(
                "Scan mit {} Punkten · bis zu 98 304 Messpunkte je Prüfung",
                s.source.points
            )
        };
        ui.add(
            Label::new(
                RichText::new(&text)
                    .color(if self.bad || stale { RED } else { SUB })
                    .size(13.),
            )
            .truncate(),
        )
        .on_hover_text(text);
        let mut back = false;
        ui.horizontal(|ui| {
            if button(ui, 114., "Zur Messung", false).clicked() {
                self.open = false;
                self.job = None;
                back = true
            }
            if (self.result.is_some() || self.manual) && ui.button("Zurücksetzen").clicked() {
                self.clear()
            }
            let ready = !self.manual
                && self
                    .result
                    .as_ref()
                    .is_some_and(|v| v.found.len() > self.ignored.len())
                && !stale
                && self.job.is_none()
                && s.error.is_none();
            if ui
                .add_enabled_ui(ready, |ui| button(ui, 156., "Befund speichern …", false))
                .inner
                .clicked()
            {
                self.save()
            }
            if ui
                .add_enabled_ui(
                    ready && self.result.as_ref().is_some_and(|x| x.found.len() > 1),
                    |ui| button(ui, 137., "Raum ableiten", true),
                )
                .inner
                .clicked()
            {
                self.requested = true;
            }
        });
        back
    }
}
