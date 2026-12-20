//! Aufmaß → Übergänge. An den Einträgen arbeiten, Ergebnis neu berechnen,
//! die Folgen vor einer einzigen Übernahme sichtbar machen.
use super::*;
use crate::{
    app::{bold, txt, INK, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::{
    self, vec2, Align, Button, Color32, Context, Label, Layout, ScrollArea, Ui,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
mod eingabe;
mod plan;
#[derive(Default, Debug, Clone, Copy, PartialEq)]
enum Page {
    #[default]
    Summary,
    Nodes,
    Ties,
    NewRoom,
    NewPoint,
    Review,
}
#[derive(Clone, PartialEq)]
struct Form {
    name: String,
    source: String,
    index: Option<usize>,
    relative: bool,
    mark: Tie,
    replace: Option<usize>,
    number: u32,
}
impl Default for Form {
    fn default() -> Self {
        Self {
            name: String::new(),
            source: String::new(),
            index: None,
            relative: false,
            mark: Tie {
                code: String::new(),
                role: Role::Anchor,
                point: None,
                at: [0.; 3],
            },
            replace: None,
            number: 1,
        }
    }
}
enum Task {
    Check,
    Report(PathBuf),
    Row(crate::laserscan::Scan, u32),
}
enum Outcome {
    Apply,
    Written(String),
    Point(u32, Xyz),
}
struct Job {
    pr: Progress,
    receive: Receiver<Result<Outcome>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.pr.stop()
    }
}
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    saved: Arc<Book>,
    draft: Atlas,
    start: Atlas,
    sets: Vec<InputSet>,
    solution: Option<Network>,
    page: Page,
    current: usize,
    form: Form,
    pristine: Form,
    cut: Option<usize>,
    discard: bool,
    import: Option<Atlas>,
    message: String,
    bad: bool,
    worker: Option<Job>,
    side: bool,
}
fn de(x: f64, k: usize) -> String {
    format!("{x:.k$}").replace('.', ",")
}
fn note(ui: &mut Ui, msg: impl Into<String>) {
    ui.label(txt(msg.into()).size(12.).color(SUB));
}
fn clip(ui: &mut Ui, msg: impl Into<String>) {
    let label = msg.into();
    ui.add(Label::new(txt(&label).size(13.).color(SUB)).truncate())
        .on_hover_text(label);
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open
            && (self.worker.is_some()
                || self.start != self.draft
                || self.form != self.pristine
                || self.import.is_some())
    }
    fn new(b: &Book) -> Result<Self> {
        let saved = Arc::new(Book {
            images: b.images.clone(),
            media: b.media.clone(),
            scans: b.scans.clone(),
            bridges: b.bridges.clone(),
            ..Default::default()
        });
        let sets = choices(&saved)?;
        let start = if saved.bridges.is_empty() {
            Atlas::project()
        } else {
            saved.bridges.clone()
        };
        let solution = Some(start.solve(&sets)?);
        Ok(Self {
            open: true,
            saved,
            draft: start.clone(),
            start,
            solution,
            sets,
            side: true,
            ..Default::default()
        })
    }
    fn edit(&mut self, s: Form, page: Page) {
        self.form = s.clone();
        self.pristine = s;
        self.page = page;
        self.discard = false;
        self.cut = None;
        self.message.clear();
    }
    fn idle(&mut self, page: Page) {
        self.edit(Form::default(), page)
    }
    fn message(&mut self, bad: bool, text: impl Into<String>) {
        self.bad = bad;
        self.message = text.into();
    }
    fn update(&mut self, page: Page) {
        self.current = self.current.min(self.draft.nodes.len() - 1);
        self.idle(page);
        match self.draft.solve(&self.sets) {
            Ok(n) => self.solution = Some(n),
            Err(e) => {
                self.solution = None;
                self.message(true, e)
            }
        }
    }
    fn replace(&mut self, new: Atlas) {
        self.import = None;
        self.draft = new;
        self.current = 0;
        self.update(Page::Summary);
    }
    fn offer(&mut self, a: Atlas) {
        if self.draft == Atlas::project() {
            self.replace(a)
        } else {
            self.import = Some(a);
        }
    }
    fn launch(&mut self, c: &Context, p: &Plan, task: Task) {
        if self.worker.is_some() {
            return;
        }
        if !self.draft.same_input(&self.saved, &p.book) {
            self.message(
                true,
                "Die Aufnahmen haben sich geändert. Übergänge erneut öffnen.",
            );
            return;
        }
        let doc = p.files.media_origin().map(PathBuf::from);
        let pr = Progress::default();
        let poll = pr.clone();
        let book = self.saved.clone();
        let a = self.draft.clone();
        let (sender, receive) = mpsc::channel();
        let ctx = c.clone();
        let worker = std::thread::Builder::new()
            .name("Plan · Übergänge".into())
            .spawn(move || {
                let run = || -> Result<Outcome> {
                    match task {
                        Task::Row(ref scan, id) => {
                            let path = doc
                                .as_deref()
                                .ok_or("Das Projekt zuerst mit Aufnahmeordner speichern.")?;
                            let (values, _) = crate::laserscan::anschluss::points_for_join(
                                path,
                                &book.media,
                                scan,
                                &BTreeSet::from([id]),
                                &poll,
                            )?;
                            Ok(Outcome::Point(
                                id,
                                *values.get(&id).ok_or("Zeile nicht gefunden.")?,
                            ))
                        }
                        Task::Check => {
                            a.check_inputs(&book, doc.as_deref(), &poll)?;
                            poll.check()?;
                            Ok(Outcome::Apply)
                        }
                        Task::Report(ref dir) => {
                            let files = a.files(&book, doc.as_deref(), &poll)?;
                            let path = crate::ausgabe::save_folder(dir, "Aufnahmebereiche", files)?;
                            Ok(Outcome::Written(format!(
                                "Arbeitsbericht in {} gespeichert.",
                                path.display()
                            )))
                        }
                    }
                };
                let _ = sender.send(run());
                ctx.request_repaint();
            });
        if let Err(e) = worker {
            self.message(true, e.to_string())
        } else {
            self.worker = Some(Job { pr, receive });
            self.message.clear();
            c.request_repaint_after(Duration::from_millis(32));
        }
    }
    fn poll(&mut self, p: &mut Plan, c: &Context) -> bool {
        let Some(job) = self.worker.as_ref() else {
            return false;
        };
        let result = match job.receive.try_recv() {
            Ok(v) => {
                if matches!(v, Ok(Outcome::Written(_))) {
                    v
                } else {
                    job.pr.check().and(v)
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => Err("Aufnahmeprüfung unterbrochen.".into()),
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(65));
                return false;
            }
        };
        self.worker = None;
        match result {
            Ok(Outcome::Written(msg)) => self.message(false, msg),
            Ok(Outcome::Point(id, xyz)) => {
                self.form.mark.point = Some(id);
                self.form.mark.at = xyz;
                self.message(false, "Originalzeile aus der Scanaufnahme geprüft.");
            }
            Ok(Outcome::Apply) => match p.commit_atlas(&self.saved, &self.draft) {
                Ok(()) => {
                    p.note("Übergänge übernommen. Mit dem Projekt sichern.", true);
                    return true;
                }
                Err(e) => self.message(true, e),
            },
            Err(e) => self.message(true, e),
        }
        false
    }
    fn header(&mut self, ui: &mut Ui, w: f32) {
        let wide = w >= 740.;
        ui.horizontal(|ui| {
            if wide {
                ui.label(bold("Übergänge", 20.));
            }
            let edit = matches!(self.page, Page::NewRoom | Page::NewPoint | Page::Review);
            if edit {
                ui.label(bold(
                    match self.page {
                        Page::NewRoom => "Aufnahmebereich",
                        Page::NewPoint => "Marke zuordnen",
                        _ => "Übernahme prüfen",
                    },
                    16.,
                ));
            } else {
                for (k, label) in [
                    (Page::Summary, "Bezug"),
                    (Page::Nodes, "Bereiche"),
                    (Page::Ties, "Marken"),
                ] {
                    if ui.selectable_label(self.page == k, label).clicked() {
                        self.idle(k);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .button("Rundgang laden")
                        .on_hover_text("Synthetisches Wohnhaus mit drei Übergängen")
                        .clicked()
                    {
                        self.offer(Atlas::example())
                    }
                    if ui.button("CSV öffnen …").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Punktliste", &["csv"])
                            .pick_file()
                        {
                            match liste::file(&path) {
                                Ok(a) => self.offer(a),
                                Err(e) => self.message(true, e),
                            }
                        }
                    }
                });
            }
        });
        ui.separator();
    }
    fn body(&mut self, ui: &mut Ui, c: &Context, p: &Plan, w: f32, h: f32) {
        self.header(ui, w);
        ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            ui.set_max_height(h);
            match self.page {
                Page::Summary => self.summary(ui, w, h),
                Page::Review => self.review(ui, h),
                Page::NewRoom => self.new_node(ui, h),
                Page::NewPoint => self.new_tie(ui, c, p, h),
                Page::Nodes => self.nodes(ui, h),
                Page::Ties => self.ties(ui, w, h),
            }
        });
    }
    fn foot(&mut self, ui: &mut Ui, c: &Context, p: &Plan, close: &mut bool) {
        ui.separator();
        if let Some(task) = &self.worker {
            let (n, d) = task.pr.counts();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(bold("Originale prüfen", 13.));
                if d > 0 {
                    ui.add(
                        egui::ProgressBar::new((n as f64 / d as f64).min(1.) as f32)
                            .desired_width(140.)
                            .show_percentage(),
                    );
                }
                if ui.button("Stoppen").clicked() {
                    task.pr.stop();
                }
            });
            return;
        }
        if self.import.is_some() {
            ui.label(bold("Aktuellen Entwurf der Übergänge ersetzen?", 14.).color(RED));
            ui.horizontal(|ui| {
                if ui.button("Zurück").clicked() {
                    self.import = None
                }
                if ui.button("Entwurf ersetzen").clicked() {
                    if let Some(a) = self.import.take() {
                        self.replace(a)
                    }
                }
            });
            return;
        }
        if self.discard {
            ui.label(bold("Den Entwurf mit allen Änderungen verwerfen?", 14.).color(RED));
            ui.horizontal(|ui| {
                if ui.button("Weiter prüfen").clicked() {
                    self.discard = false
                }
                if ui.button("Entwurf verwerfen").clicked() {
                    *close = true
                }
            });
            return;
        }
        let status = self
            .message
            .is_empty()
            .then_some(
                "Lokaler Entwurf · Projektachsen in Metern. Kontrollpunkte ändern die Lage nicht.",
            )
            .unwrap_or(&self.message);
        ui.add(
            Label::new(
                txt(status)
                    .size(13.)
                    .color(if self.bad && !self.message.is_empty() {
                        RED
                    } else {
                        SUB
                    }),
            )
            .truncate(),
        )
        .on_hover_text(status);
        ui.horizontal(|ui| {
            if matches!(self.page, Page::NewPoint | Page::NewRoom) {
                if button(ui, 157., "Eingabe abbrechen", false).clicked() {
                    self.idle(if self.page == Page::NewRoom {
                        Page::Nodes
                    } else {
                        Page::Ties
                    })
                }
                return;
            }
            if self.page == Page::Review {
                if button(ui, 130., "Zur Übersicht", false).clicked() {
                    self.idle(Page::Summary)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 211., "Übergänge übernehmen", true).clicked() {
                        self.launch(c, p, Task::Check)
                    }
                });
                return;
            }
            if button(ui, 117., "Zum Aufmaß", false).clicked() {
                if self.pending() {
                    self.discard = true
                } else {
                    *close = true
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled_ui(self.solution.is_some() && self.draft != self.start, |ui| {
                        button(ui, 147., "Stand prüfen", true)
                    })
                    .inner
                    .clicked()
                {
                    self.idle(Page::Review)
                }
                if ui
                    .add_enabled(
                        self.solution.is_some() && self.draft.nodes.len() > 1,
                        Button::new("Bericht …"),
                    )
                    .clicked()
                {
                    if let Some(dir) = rfd::FileDialog::new()
                        .set_title("Zielordner für den Abgleich")
                        .pick_folder()
                    {
                        self.launch(c, p, Task::Report(dir));
                    }
                }
            });
        });
    }
}
impl Plan {
    pub(crate) fn open_bridges(&mut self) {
        if self.job.is_some() || self.proposal.is_some() {
            self.note("Den laufenden Entwurf zuerst prüfen.", false);
            return;
        }
        match Editor::new(&self.book) {
            Ok(e) => self.bridges = e,
            Err(err) => self.note(err, false),
        }
    }
    pub(crate) fn bridges_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.bridges);
        let mut close = e.poll(self, c);
        if !close {
            let modal = crate::bereich::show(c, eframe::egui::Id::new("Aufmaß · Übergänge"), |ui| {
                let w = crate::bereich::breite(c, 530.);
                let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Aufmaß · Übergänge"), 222., 222.);
                ui.set_width(w);
                ui.add_enabled_ui(
                    e.worker.is_none() && !e.discard && e.import.is_none(),
                    |ui| e.body(ui, c, self, w, h),
                );
                e.foot(ui, c, self, &mut close);
            });
            if modal.should_close() && !close && e.worker.is_none() {
                if e.import.take().is_none() {
                    if e.pending() {
                        e.discard = !e.discard
                    } else {
                        close = true
                    }
                }
            }
        }
        if close {
            self.open_survey()
        } else {
            self.bridges = e
        }
    }
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> Result<()> {
    if k == 42 {
        p.photos = Default::default();
        let mut e = Editor::new(&p.book)?;
        e.replace(Atlas::example());
        p.bridges = e;
    } else if k == 43 {
        let e = &mut p.bridges;
        e.draft.nodes[2]
            .ties
            .retain(|p| p.code != "T03" && p.code != "T04");
        e.update(Page::Summary);
        e.message(
            true,
            "Am Eingang fehlen zwei Passpunkte. Treppenhaus und Keller haben keinen Projektbezug.",
        );
    }
    Ok(())
}
