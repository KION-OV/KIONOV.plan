//! Der Scan, die korrigierbare Zeichnung und der tatsächliche Einbau
//! teilen sich einen Prüfweg. Rohdaten werden außerhalb der UI gelesen.
use super::*;
use crate::{
    app::{bold, txt, INK, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::{
    self, vec2, Align, Color32, Context, Label, Layout, Pos2, Rect, ScrollArea, Stroke, Ui,
};
use std::sync::mpsc;
use std::time::Duration;
mod beleg;
mod werkzeug;
mod zeichnung;
use beleg::View;
use werkzeug::Picker;
use zeichnung::{floor, side, site};
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Plan,
    Profile,
    Site,
}
#[derive(Clone, Copy)]
pub(in crate::laserscan) enum Route {
    Stay,
    Back,
    Show(u32),
    BackTo(u32),
}
enum Ready {
    Rooms(Box<(Record, Bundle, Proof)>),
    Assets(Box<Application>),
    Points(Proof),
}
struct Job {
    pr: Progress,
    receive: mpsc::Receiver<Result<Ready>>,
    label: &'static str,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.pr.stop()
    }
}
#[derive(Default)]
pub(in crate::laserscan) struct Session {
    work: Option<Job>,
    edit: Option<Box<Edit>>,
    ui: Picker,
    preview: Option<Box<Preview>>,
    test: Option<Comparison>,
    from: Option<u32>,
    view: Option<Box<View>>,
    accepted: bool,
    discard: bool,
    error: String,
}
fn dist(v: f64) -> String {
    format!("{:.3}", if v.abs() < 0.0005 { 0. } else { v }).replace('.', ",")
}
fn delta(v: f64) -> String {
    format!("{v:+.1}").replace('.', ",")
}
fn measure(v: Option<f64>) -> String {
    v.map_or_else(
        || "offen".into(),
        |x| format!("{x:.1} mm").replace('.', ","),
    )
}
fn short(ui: &mut Ui, v: impl Into<String>, c: Color32) {
    let s = v.into();
    ui.add(Label::new(txt(&s).color(c).size(13.)).truncate())
        .on_hover_text(s);
}
impl Session {
    fn start(
        &mut self,
        ctx: &Context,
        label: &'static str,
        f: impl FnOnce(&Progress) -> Result<Ready> + Send + 'static,
    ) {
        if self.work.is_some() {
            return;
        }
        let (sender, receive) = mpsc::channel();
        let pr = Progress::default();
        let worker = pr.clone();
        let c = ctx.clone();
        let result = std::thread::Builder::new()
            .name("Plan · Bestandsraum".into())
            .spawn(move || {
                let value = f(&worker);
                let _ = sender.send(value);
                c.request_repaint();
            });
        if let Err(e) = result {
            self.error = e.to_string();
            return;
        }
        self.work = Some(Job { pr, receive, label });
        self.error.clear();
        ctx.request_repaint_after(Duration::from_millis(45));
    }
    pub(in crate::laserscan) fn launch(
        c: &Context,
        scene: &Scene,
        st: Study,
        ignored: BTreeSet<usize>,
    ) -> Self {
        let mut s = Self::default();
        let capture = scene.record();
        s.start(
            c,
            "Wandzüge und Öffnungen aus den Messflächen ableiten",
            move |pr| {
                pr.check()?;
                let record = capture?;
                let (data, proof) = Bundle::new(&st, &ignored, &record)?;
                pr.check()?;
                Ok(Ready::Rooms(Box::new((record, data, proof))))
            },
        );
        s
    }
    pub(in crate::laserscan) fn entries(p: &Plan) -> Vec<(usize, String)> {
        p.book
            .stock
            .entries()
            .rev()
            .enumerate()
            .map(|(i, r)| {
                let s = r
                    .snapshot
                    .recipe
                    .rooms
                    .iter()
                    .filter(|v| v.keep)
                    .map(|v| v.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" · ");
                (i, s)
            })
            .collect()
    }
    pub(in crate::laserscan) fn open(
        c: &Context,
        p: &Plan,
        n: usize,
        from: Option<u32>,
    ) -> Option<Box<Self>> {
        let r = if let Some(id) = from {
            let token = key(&p.book, id);
            p.book.stock.entries().find(|v| {
                v.snapshot
                    .items
                    .iter()
                    .any(|a| a.item.id == id && a.key == token)
            })?
        } else {
            p.book.stock.entries().rev().nth(n)?
        };
        Some(Box::new(Self::history(c, p, r, from)))
    }
    pub(in crate::laserscan) fn sample(scene: &Scene, p: &Plan) -> Result<Box<Self>> {
        let study = probe::study(scene, 0.008, &Progress::default())?;
        let e = probe::proposal(p, scene, &study)?;
        let mut v = Self::default();
        v.ui = Picker::new(&e);
        v.edit = Some(Box::new(e));
        Ok(Box::new(v))
    }
    pub(in crate::laserscan) fn screen(
        &mut self,
        scene: &Scene,
        p: &mut Plan,
        k: usize,
    ) -> Result<()> {
        match k {
            65..=68 => {
                if k == 65 {
                    let e = self.edit.as_ref().ok_or("Entwurf fehlt.")?;
                    let ix = bild::probe::location(e)?;
                    let [i, j, n] = ix;
                    self.ui.page = Page::Profile;
                    self.ui.fields = true;
                    self.ui.room = i;
                    self.ui.wall = j;
                    self.ui.cut = n;
                    let c = &e.recipe.rooms[i].walls[j].cuts[n];
                    let measured = c.source.and_then(|k| e.data.rooms[i].walls[j].gaps.get(k));
                    self.ui.photo = Some(Box::new(bild::ansicht::Editor::new(ix, c, measured)));
                }
                self.ui
                    .photo
                    .as_mut()
                    .ok_or("Bildprüfung fehlt.")?
                    .sample(k)?;
            }
            57 => {
                self.ui.page = Page::Profile;
                self.ui.fields = false;
            }
            58 => {
                self.ui.page = Page::Profile;
                self.ui.fields = true;
            }
            59 => {
                self.ui.page = Page::Site;
                self.ui.fields = false;
            }
            60 => {
                self.review(p)?;
                self.accepted = true;
            }
            61 => {
                let pr = Progress::default();
                let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("target")
                    .join("Konturprobe");
                std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                let path = folder.join(format!("Fenster-{}.kplan", crate::ausgabe::uid()));
                p.save_to(&path, "kplan")?;
                let mut e = self.edit.take().ok_or("Veränderung fehlt.")?;
                e.start.title = p.title.clone();
                let preview = self.preview.take().ok_or("Vorschau fehlt.")?;
                let id = preview
                    .receipt
                    .snapshot
                    .items
                    .iter()
                    .find(|q| q.item.kind == Kind::Window && q.item.a.dist(q.item.b) > 2.)
                    .ok_or("Fenster fehlt.")?
                    .item
                    .id;
                let prep = e.materialize(&path, &scene.originals(), &pr)?;
                e.apply(p, *preview, prep)?;
                let mut value = find(&p.doc, id).unwrap().clone();
                value.b = value.b + (value.b - value.a) * (0.16 / value.a.dist(value.b));
                if !p.execute(&[kern::Op::Set { item: value }]) {
                    return Err("Fenster wurde nicht geändert.".into());
                }
                let receipt = p.book.stock.entries().next().unwrap();
                let proof = receipt.snapshot.basis.reopen(&path, &p.book.media, &pr)?;
                let result = Comparison::calculate(&receipt, p, &proof, true)?;
                let mut view = View::new(receipt, Some(id));
                view.proof = Some(proof);
                view.result = Some(result);
                self.view = Some(Box::new(view));
            }
            62 => self.view.as_mut().unwrap().details = true,
            _ => {}
        }
        Ok(())
    }
    fn history(c: &Context, p: &Plan, receipt: Arc<Receipt>, from: Option<u32>) -> Self {
        let mut s = Self {
            from,
            view: Some(Box::new(View::new(receipt, from))),
            ..Self::default()
        };
        s.refresh(c, p);
        s
    }
    fn refresh(&mut self, c: &Context, p: &Plan) {
        let Some(file) = p.files.media_origin().map(Path::to_owned) else {
            self.error = "Für die Prüfung wird die lokale Projektdatei benötigt.".into();
            return;
        };
        let m = p.book.media.clone();
        let Some(v) = &mut self.view else { return };
        let receipt = v.receipt.clone();
        v.result = None;
        v.proof = None;
        self.start(
            c,
            "Originalaufnahme und Bauteilbezug erneut prüfen",
            move |pr| {
                let proof = receipt.snapshot.basis.reopen(&file, &m, pr)?;
                Ok(Ready::Points(proof))
            },
        )
    }
    fn publish(&mut self, c: &Context, p: &mut Plan, s: &Scene) -> Result<()> {
        if !self.accepted {
            return Err("Lage, Innenseite und Annahmen zuerst prüfen.".into());
        }
        let e = self.edit.as_ref().ok_or("Erneut öffnen.")?;
        e.current(p)?;
        if p.files.project_path().is_none() {
            if p.save("kplan") {
                if let Some(v) = self.edit.as_mut() {
                    v.start.title = p.title.clone();
                }
                self.error.clear();
            }
            return Ok(());
        }
        let path = p.files.project_path().unwrap().to_owned();
        let m = p.book.media.clone();
        let data = e.data.clone();
        let files = s.originals();
        self.start(c, "Original prüfen und Bestand vorbereiten", move |pr| {
            Ok(Ready::Assets(Box::new(Application::prepare(
                &data, &m, &path, &files, pr,
            )?)))
        });
        Ok(())
    }
    fn poll(&mut self, p: &mut Plan, c: &Context) -> Result<Route> {
        let Some(j) = self.work.as_ref() else {
            return Ok(Route::Stay);
        };
        let value = match j.receive.try_recv() {
            Ok(v) => j.pr.check().and(v),
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Der Arbeitsschritt wurde unterbrochen.".into())
            }
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(65));
                return Ok(Route::Stay);
            }
        };
        self.work = None;
        match value? {
            Ready::Rooms(data) => {
                let (r, a, b) = *data;
                let e = Edit::from(p, r, a, b)?;
                self.ui = Picker::new(&e);
                self.edit = Some(Box::new(e));
            }
            Ready::Assets(a) => {
                let preview = self.preview.take().ok_or("Erneut prüfen.")?;
                let e = self.edit.as_mut().ok_or("Erneut öffnen.")?;
                let n = preview.counts();
                let id = e.apply(p, *preview, *a)?;
                p.note(
                    format!("Bestand übernommen. {n}. Projekt zum Sichern speichern."),
                    false,
                );
                return Ok(Route::Show(id));
            }
            Ready::Points(proof) => {
                let v = self.view.as_mut().ok_or("Prüfbereich wurde geschlossen.")?;
                if !p.book.stock.entries().any(|r| r.sum == v.receipt.sum) {
                    return Err("Dieser Einbau wurde zurückgenommen.".into());
                }
                v.result = Some(Comparison::calculate(&v.receipt, p, &proof, true)?);
                v.proof = Some(proof);
            }
        }
        Ok(Route::Stay)
    }
    #[cfg(test)]
    pub(in crate::laserscan) fn busy(&self) -> bool {
        self.work.is_some() || self.ui.photo.as_ref().is_some_and(|x| x.busy())
    }
    pub(in crate::laserscan) fn pending(&self) -> bool {
        self.work.is_some() || self.edit.is_some()
    }
    #[cfg(test)]
    pub(in crate::laserscan) fn state(&self) -> String {
        self.error.clone()
    }
    pub(in crate::laserscan) fn escape(&mut self) -> Route {
        if let Some(x) = self.ui.photo.as_mut() {
            if x.escape() {
                self.ui.photo = None
            }
            return Route::Stay;
        }
        if let Some(job) = self.work.as_ref() {
            job.pr.stop();
            return Route::Stay;
        }
        if self.preview.take().is_some() {
            self.accepted = false;
            self.error.clear();
            return Route::Stay;
        }
        if self.edit.is_some() {
            self.discard = !self.discard;
            return Route::Stay;
        }
        self.from.map_or(Route::Back, Route::BackTo)
    }
    fn review(&mut self, p: &Plan) -> Result<()> {
        let e = self.edit.as_ref().ok_or("Raum fehlt.")?;
        let v = e.make(p)?;
        let c = Comparison::calculate(&v.receipt, p, &e.proof, false)?;
        self.preview = Some(Box::new(v));
        self.test = Some(c);
        self.error.clear();
        self.accepted = false;
        Ok(())
    }
    pub(in crate::laserscan) fn show(
        &mut self,
        ui: &mut Ui,
        w: f32,
        h: f32,
        p: &mut Plan,
        s: &Scene,
    ) -> Route {
        match self.poll(p, ui.ctx()) {
            Ok(Route::Stay) => {}
            Ok(q) => return q,
            Err(e) => self.error = e,
        }
        if let Some(j) = &self.work {
            ui.label(bold("Bestand aus Laserscan", 19.));
            ui.separator();
            ui.add_space(16.);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(bold(j.label, 14.));
            });
            let (n, d) = j.pr.counts();
            if d > 0 {
                ui.add(
                    egui::ProgressBar::new((n as f64 / d as f64).clamp(0., 1.) as f32)
                        .show_percentage(),
                );
            }
            ui.add_space(12.);
            if ui.button("Stoppen").clicked() {
                j.pr.stop()
            }
            return Route::Stay;
        }
        if let Some(v) = self.view.as_mut() {
            let (refresh, route) = v.show(ui, w, h, p, &mut self.error, self.from);
            if refresh {
                self.refresh(ui.ctx(), p)
            }
            return route;
        }
        if let (Some(v), Some(c)) = (&self.preview, &self.test) {
            beleg::summary(ui, v, c, p, w, h, &mut self.accepted);
            ui.separator();
            if self.error.is_empty() {
                short(
                    ui,
                    "Alle Änderungen lassen sich gemeinsam mit Strg+Z zurücknehmen.",
                    SUB,
                )
            } else {
                short(ui, &self.error, RED)
            }
            ui.horizontal(|ui| {
                if button(ui, 127., "Korrigieren", false).clicked() {
                    self.preview = None;
                    self.accepted = false;
                    self.error.clear();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let caption = if p.files.project_path().is_none() {
                        "Projekt speichern …"
                    } else {
                        "Bestand übernehmen"
                    };
                    if ui
                        .add_enabled_ui(self.accepted, |ui| button(ui, 201., caption, true))
                        .inner
                        .clicked()
                    {
                        if let Err(e) = self.publish(ui.ctx(), p, s) {
                            self.error = e;
                        }
                    }
                });
            });
            return Route::Stay;
        }
        let Some(e) = &mut self.edit else {
            ui.label(bold("Raum aus Messflächen", 19.));
            ui.separator();
            ui.colored_label(RED, &self.error);
            ui.label(txt("Aufrechte, benachbarte Wände wählen. Einzelne Flächen und verdeckte Bereiche bleiben als Befund erhalten."));
            if button(ui, 163., "Zu den Flächen", false).clicked() {
                return Route::Back;
            }
            return Route::Stay;
        };
        if let Some(x) = self.ui.photo.as_mut() {
            if x.show(ui, w, h, p, e) {
                self.ui.photo = None;
                self.error.clear()
            }
            return Route::Stay;
        }
        ui.add_enabled_ui(!self.discard, |ui| {
            if self.ui.draw(ui, e, p, w, h) {
                self.error.clear()
            }
        });
        ui.separator();
        if self.discard {
            let mut leave = false;
            ui.horizontal(|ui| {
                ui.label(bold("Entwurf verwerfen?", 14.));
                if ui.button("Weiter prüfen").clicked() {
                    self.discard = false
                }
                if ui.button("Ja, verwerfen").clicked() {
                    leave = true;
                }
            });
            return if leave { Route::Back } else { Route::Stay };
        }
        if !self.error.is_empty() {
            short(ui, &self.error, RED)
        } else {
            let hint = self.ui.hint(e);
            short(ui, hint, SUB)
        }
        let mut check = false;
        ui.horizontal(|ui| {
            if button(ui, 139., "Zu den Flächen", false).clicked() {
                self.discard = true
            }
            if ui
                .button("Zurücksetzen")
                .on_hover_text("Korrekturen am angezeigten Bereich zurücksetzen")
                .clicked()
            {
                self.ui.reset(e);
                self.error.clear()
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, 175., "Änderungen prüfen", true).clicked() {
                    check = true;
                }
            });
        });
        if check {
            if let Err(err) = self.review(p) {
                self.error = err;
            }
        }
        Route::Stay
    }
}
