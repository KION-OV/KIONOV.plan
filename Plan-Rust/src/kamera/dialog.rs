//! Lokale Prüfung einer Optik. Der Zeichenstand wird erst nach der
//! Bestätigung im Projekt verändert. Im Hintergrund läuft nur ein Auftrag.
use super::{bilder::Source, *};
use crate::{
    app::{bold, txt, Plan, EDGE, PAPER, RED, SUB, TEAL, WHITE},
    aufnahme::Capture,
    detail_ui::button,
};
use eframe::egui::*;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc, Arc,
};
mod bild;
mod werte;

#[derive(Default, Copy, Clone, PartialEq)]
enum Mode {
    #[default]
    Field,
    Manual,
    Saved,
}
enum Task {
    Example,
    Files(Vec<PathBuf>),
    Depot(PathBuf, Vec<(Capture, String)>),
    Fit(Vec<Photo>, String, f64, Origin),
}
enum Output {
    Fields(Vec<Source>, Vec<String>, Origin),
    Report(Profile),
}
struct Job {
    stop: Arc<AtomicBool>,
    progress: Arc<AtomicUsize>,
    n: usize,
    rx: mpsc::Receiver<Result<Output>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
fn load_set<T>(
    inputs: Vec<T>,
    stop: &AtomicBool,
    next: &AtomicUsize,
    mut decode: impl FnMut(T) -> Result<Source>,
) -> Result<Output> {
    if inputs.is_empty() || inputs.len() > 24 {
        return Err("Bitte zunächst eine bis 24 Aufnahmen auswählen.".into());
    }
    let mut images = vec![];
    let mut errors = vec![];
    for (i, p) in inputs.into_iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err("Gestoppt.".into());
        }
        match decode(p) {
            Ok(mut s) => {
                if images
                    .iter()
                    .any(|a: &Source| a.photo.digest == s.photo.digest)
                {
                    s.active = false;
                    s.error = "Ein identisches Foto ist bereits vorhanden.".into();
                }
                images.push(s)
            }
            Err(e) => errors.push(format!("Bild {} · {e}", i + 1)),
        }
        next.fetch_add(1, Ordering::Relaxed);
    }
    Ok(Output::Fields(images, errors, Origin::Measured))
}

#[derive(Default)]
pub(crate) struct Editor {
    pub(crate) open: bool,
    saved: Catalog,
    selected: usize,
    mode: Mode,
    name: String,
    manual_name: String,
    manual: Lens,
    spacing: f64,
    example: bool,
    images: Vec<Source>,
    index: usize,
    errors: Vec<String>,
    result: Option<Profile>,
    texture: Option<(String, TextureHandle)>,
    corners: Option<Vec<Point>>,
    note: String,
    bad: bool,
    tab: usize,
    depot: bool,
    picks: BTreeSet<(usize, usize)>,
    job: Option<Job>,
    changed: bool,
    confirm: bool,
}
impl Editor {
    #[cfg(test)]
    pub(crate) fn state(&self) -> String {
        format!(
            "geöffnet {}, {} Bilder, Auftrag {}, Hinweis {}",
            self.open,
            self.images.len(),
            self.busy(),
            self.note
        )
    }
    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub(crate) fn pending(&self) -> bool {
        self.open && (self.changed || self.busy())
    }
    fn say(&mut self, err: bool, n: impl Into<String>) {
        self.bad = err;
        self.note = n.into();
    }
    fn reset_result(&mut self) {
        self.result = None;
        self.changed = true;
        self.tab = 0;
        self.note.clear();
        self.confirm = false;
    }
    fn set(&mut self, images: Vec<Source>, errors: Vec<String>, origin: Origin) {
        self.reset_result();
        self.index = 0;
        self.texture = None;
        self.corners = None;
        self.images = images;
        self.example = origin == Origin::Example;
        self.errors = errors;
        if self.example {
            self.name = "Beispiel · 1280 × 960".into();
            self.spacing = 25.;
        } else if self.name.is_empty() || self.name.starts_with("Beispiel · ") {
            self.name = "Hauptkamera · 1×".into()
        }
        if !self.errors.is_empty() {
            self.say(
                true,
                format!(
                    "{} Dateien übersprungen. Einzelheiten unter „Bildsatz“.",
                    self.errors.len()
                ),
            );
        }
    }
    fn start(&mut self, c: &Context, t: Task) {
        if self.busy() {
            return;
        }
        let n = match &t {
            Task::Files(x) => x.len(),
            Task::Depot(_, v) => v.len(),
            Task::Example => 8,
            _ => 0,
        };
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicUsize::new(0));
        self.job = Some(Job {
            stop: stop.clone(),
            progress: progress.clone(),
            rx,
            n,
        });
        self.confirm = false;
        self.note.clear();
        let ctx = c.clone();
        let run = std::thread::Builder::new()
            .name("Kameraprofil".into())
            .spawn(move || {
                let v = match t {
                    Task::Example => {
                        bilder::examples(&stop).map(|p| Output::Fields(p, vec![], Origin::Example))
                    }
                    Task::Files(files) => load_set(files, &stop, &progress, |file| {
                        let name = file.file_name().unwrap_or_default().to_string_lossy();
                        Source::from_file(&file, &stop).map_err(|e| format!("{name} · {e}"))
                    }),
                    Task::Depot(path, photos) => {
                        load_set(photos, &stop, &progress, |(photo, hash)| {
                            bilder::from_depot(&path, &photo, &hash, &stop)
                                .map_err(|e| format!("{} · {e}", photo.name))
                        })
                    }
                    Task::Fit(photos, label, spacing, origin) => {
                        Profile::fit(&label, spacing, origin, &photos, &stop).map(Output::Report)
                    }
                };
                let _ = tx.send(v);
                ctx.request_repaint();
            });
        if run.is_err() {
            self.job = None;
            self.say(true, "Die lokale Bildprüfung konnte nicht starten.")
        }
    }
    fn poll(&mut self, c: &Context) {
        let Some(j) = self.job.as_ref() else { return };
        c.request_repaint_after(std::time::Duration::from_millis(70));
        let done = match j.rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Die Bildprüfung wurde unterbrochen.".into())
            }
        };
        let stopped = j.stop.load(Ordering::Relaxed);
        self.job = None;
        if stopped {
            self.say(false, "Gestoppt. Bisherige Eingaben bleiben erhalten.");
            return;
        }
        match done {
            Ok(Output::Fields(images, errors, origin)) => self.set(images, errors, origin),
            Ok(Output::Report(p)) => {
                self.tab = 1;
                self.result = Some(p);
                self.changed = true;
                self.say(
                    false,
                    "Bildkontrolle bestanden. Vor dem Übernehmen die Werte prüfen.",
                )
            }
            Err(e) => self.say(true, e),
        }
    }
    fn selected_photos(&self) -> Vec<Photo> {
        self.images
            .iter()
            .filter(|x| x.active && x.error.is_empty())
            .map(|x| x.photo.clone())
            .collect()
    }
    fn proposal(&self) -> Option<Profile> {
        match self.mode {
            Mode::Saved => self.saved.items.get(self.selected).cloned(),
            Mode::Manual => Some(Profile {
                label: self.manual_name.trim().into(),
                lens: self.manual,
                origin: Origin::Manual,
                spacing_mm: None,
                samples: vec![],
            }),
            Mode::Field => self.result.clone().map(|mut p| {
                p.label = self.name.trim().into();
                p
            }),
        }
    }
    fn consume_files(&mut self, c: &Context) {
        if let Some(paths) = rfd::FileDialog::new()
            .set_title("Aufnahmen des Messfelds")
            .add_filter("Fotos", &["jpg", "jpeg", "png", "heic"])
            .pick_files()
        {
            self.start(c, Task::Files(paths))
        }
    }
    fn write_board(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Zielordner für das Druckblatt")
            .pick_folder()
        else {
            return;
        };
        let files = vec![(
            "Messfeld.svg".into(),
            include_bytes!("../../Test/AUF-05/Messfeld.svg").to_vec(),
        )];
        match crate::ausgabe::save_folder(&folder, "Kamera-Messfeld", files) {
            Ok(_) => self.say(
                false,
                "Messfeld.svg gespeichert. A4 quer bei 100 % drucken und Punktabstand messen.",
            ),
            Err(e) => self.say(true, e),
        }
    }
    fn depot_view(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        let Some(path) = p.files.project_path() else {
            self.depot = false;
            return;
        };
        ui.label(bold("Fotos aus dem Projekt wählen", 16.));
        ui.label(txt("Nur Bilder desselben Messfelds, Geräts und Zooms. Der Inhalt wird über die gespeicherte Prüfsumme geprüft."));
        let mut selected = vec![];
        let mut total = 0;
        ScrollArea::vertical()
            .id_salt("Aufnahmen für Messfeld")
            .max_height((h - 148.).max(95.))
            .min_scrolled_height(85.)
            .show(ui, |ui| {
                for (i, s) in p.book.media.entries().iter().enumerate() {
                    ui.label(bold(format!("{} · R{}", s.data.name, s.data.revision), 14.));
                    for (j, m) in s.data.captures.iter().enumerate() {
                        if !matches!(m.ext.as_str(), "png" | "heic" | "jpg" | "jpeg") {
                            continue;
                        }
                        total += 1;
                        let mut on = self.picks.contains(&(i, j));
                        if ui
                            .add_enabled(
                                on || self.picks.len() < 24,
                                Checkbox::new(
                                    &mut on,
                                    format!("{} · {} KiB", m.name, m.bytes.div_ceil(1024)),
                                ),
                            )
                            .changed()
                        {
                            if on {
                                self.picks.insert((i, j));
                            } else {
                                self.picks.remove(&(i, j));
                            }
                        }
                        if on {
                            if let Some(hash) = s.hashes.get(&m.id) {
                                selected.push((m.clone(), hash.clone()))
                            }
                        }
                    }
                }
                if total == 0 {
                    ui.label("Keine JPEG-, PNG- oder HEIC-Aufnahmen hinterlegt.");
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Zurück zum Bildsatz").clicked() {
                self.depot = false
            }
            if ui
                .add_enabled(
                    !selected.is_empty(),
                    Button::new(format!("{} Fotos prüfen", selected.len())),
                )
                .clicked()
            {
                self.depot = false;
                self.start(ui.ctx(), Task::Depot(path.to_owned(), selected))
            }
        });
    }
}

fn number(v: f64, n: usize) -> String {
    format!("{v:.n$}").replace('.', ",")
}
fn parse(t: &str) -> Option<f64> {
    t.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
}
impl Editor {
    fn form(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32) {
        let wide = w >= 970.;
        ui.horizontal(|ui| {
            ui.label(crate::bereich::titel(ui.ctx(), "Kameraprofil"));
            ui.add_space(12.);
            let style = |s: &str| bold(s, 13.);
            if ui
                .selectable_label(self.mode == Mode::Field, style("Messfeld"))
                .clicked()
            {
                self.mode = Mode::Field;
                self.tab = 0
            }
            if ui
                .selectable_label(self.mode == Mode::Manual, style("Werte eingeben"))
                .clicked()
            {
                self.mode = Mode::Manual;
                self.tab = 0
            }
            if !self.saved.items.is_empty()
                && ui
                    .selectable_label(self.mode == Mode::Saved, style("Projektprofile"))
                    .clicked()
            {
                self.mode = Mode::Saved;
                self.tab = 0
            }
            if wide {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(txt("Aufmaß   /   Lokal auf diesem Gerät"));
                });
            }
        });
        ui.separator();
        if self.depot {
            self.depot_view(ui, p, h + 38.);
            return;
        }
        let field = self.mode == Mode::Field;
        if field {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Fotos wählen …")
                    .on_hover_text("Ersetzt die noch nicht übernommenen Messfeldbilder.")
                    .clicked()
                {
                    self.consume_files(ui.ctx())
                }
                if !p.book.media.entries().is_empty() && ui.button("Aus Aufnahmen").clicked() {
                    self.depot = true
                }
                let example = ui
                    .button("Beispiel laden")
                    .on_hover_text("Acht synthetische Fotos laden. Ersetzt den offenen Bildsatz.");
                if example.clicked() {
                    self.start(ui.ctx(), Task::Example)
                }
                if ui.button("Messfeld sichern …").clicked() {
                    self.write_board()
                }
            });
            ui.add_space(3.);
        }
        let side = wide || !field && w >= 600.;
        let height = if field { h } else { h + 34. };
        if side {
            let right = if field {
                375.
            } else {
                (w * 0.49).clamp(296., 445.)
            };
            let left = w - right - 20.;
            ui.horizontal_top(|ui| {
                ui.set_max_height(height);
                ui.allocate_ui_with_layout(
                    vec2(left, height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(left);
                        if field {
                            self.picture(ui, height)
                        } else {
                            self.options(ui, height)
                        }
                    },
                );
                let (divider, _) = ui.allocate_exact_size(vec2(1., height), Sense::hover());
                ui.painter().rect_filled(divider, 0, EDGE);
                ui.allocate_ui_with_layout(
                    vec2(right - 8., height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(right - 8.);
                        self.values_view(ui, height)
                    },
                );
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.tab, 0, if field { "Bildsatz" } else { "Eingabe" });
                ui.selectable_value(&mut self.tab, 1, "Profil und Kontrolle");
                if field && !self.images.is_empty() {
                    let a = self.images.iter().filter(|s| s.active).count();
                    ui.label(txt(format!("{a} von {} Bildern", self.images.len())));
                }
            });
            if self.tab == 1 {
                self.values_view(ui, height - 36.)
            } else if field {
                self.picture(ui, height - 36.)
            } else {
                self.options(ui, height - 36.)
            }
        }
    }
    fn foot(&mut self, ui: &mut Ui, close: &mut bool, apply: &mut Option<Profile>, w: f32) {
        if let Some(j) = self.job.as_ref() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(bold(
                    if j.n == 0 {
                        "Optik und Bildlagen werden berechnet …".into()
                    } else {
                        format!(
                            "Fotos lesen und prüfen · {} von {}",
                            j.progress.load(Ordering::Relaxed),
                            j.n
                        )
                    },
                    14.,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 127., "Stoppen", false).clicked() {
                        j.stop.store(true, Ordering::Relaxed)
                    }
                });
            });
            return;
        }
        if self.depot {
            return;
        }
        if self.confirm {
            ui.horizontal(|ui| {
                ui.label(bold("Eingaben verwerfen?", 14.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 118., "Verwerfen", true).clicked() {
                        *close = true
                    }
                    if button(ui, 140., "Weiter prüfen", false).clicked() {
                        self.confirm = false
                    }
                });
            });
            return;
        }
        let proposal = self.proposal();
        let same = proposal.is_some() && self.saved.current() == proposal.as_ref();
        let invalid = proposal
            .as_ref()
            .and_then(|a| self.saved.insert(a.clone()).err());
        let field = self.mode == Mode::Field;
        let need_preview = w < (if field { 970. } else { 600. }) && self.tab == 0;
        let photos = self
            .images
            .iter()
            .filter(|x| x.active && x.error.is_empty())
            .count();
        let ready = self.corners.is_none() && invalid.is_none() && !same;
        let info = if same {
            "Dieses Profil ist bereits aktiv."
        } else if let Some(e) = &invalid {
            e.as_str()
        } else if !self.note.is_empty() {
            &self.note
        } else if field && self.images.is_empty() {
            "Messfeld fotografieren oder mit dem Beispielsatz beginnen."
        } else if field && self.result.is_none() {
            "Bilder prüfen. Nur Fotos mit unveränderter Optik und Auflösung verwenden."
        } else {
            "Die Übernahme wechselt das aktive Profil. Die Zeichnung bleibt unverändert."
        };
        ui.add(
            Label::new(txt(info).color(
                if invalid.is_some() || self.bad && !self.note.is_empty() {
                    RED
                } else {
                    SUB
                },
            ))
            .truncate(),
        )
        .on_hover_text(info);
        ui.horizontal(|ui| {
            if button(ui, 148., "Zum Aufmaß", false).clicked() {
                if self.pending() {
                    self.confirm = true
                } else {
                    *close = true
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(a) = proposal {
                    let text = if need_preview {
                        "Werte prüfen"
                    } else if self.mode == Mode::Saved {
                        "Profil aktivieren"
                    } else {
                        "Profil übernehmen"
                    };
                    if ui
                        .add_enabled_ui(ready, |ui| button(ui, 184., text, true))
                        .inner
                        .clicked()
                    {
                        if need_preview {
                            self.tab = 1
                        } else {
                            *apply = Some(a)
                        }
                    }
                } else if field {
                    if ui
                        .add_enabled_ui(
                            (5..=24).contains(&photos) && self.corners.is_none(),
                            |ui| button(ui, 177., "Profil berechnen", true),
                        )
                        .inner
                        .on_disabled_hover_text("Fünf bis 24 Aufnahmen auswählen und Ecken prüfen.")
                        .clicked()
                    {
                        let origin = if self.example {
                            Origin::Example
                        } else {
                            Origin::Measured
                        };
                        self.start(
                            ui.ctx(),
                            Task::Fit(
                                self.selected_photos(),
                                self.name.clone(),
                                self.spacing,
                                origin,
                            ),
                        );
                    }
                }
            });
        });
    }
}
impl Plan {
    pub(crate) fn open_camera(&mut self) {
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Den laufenden Entwurf zuerst prüfen.", false);
            return;
        }
        let c = &self.book.cameras;
        self.camera = Editor {
            open: true,
            saved: c.clone(),
            selected: c.active,
            spacing: 25.,
            name: "Hauptkamera · 1×".into(),
            manual_name: "Objektiv · manuell".into(),
            mode: if c.is_empty() {
                Mode::Field
            } else {
                Mode::Saved
            },
            ..Editor::default()
        };
    }
    pub(crate) fn camera_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.camera);
        e.poll(c);
        let mut close = false;
        let mut apply = None;
        let modal = crate::bereich::show(c, eframe::egui::Id::new("Kameraprüfung"), |ui| {
            let w = crate::bereich::breite(c, 510.);
            let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Kameraprüfung"), 224., 150.);
            ui.set_width(w);
            ui.set_max_height(h + 180.);
            ui.add_enabled_ui(!e.busy() && !e.confirm, |ui| e.form(ui, self, w, h));
            ui.separator();
            e.foot(ui, &mut close, &mut apply, w)
        });
        if let Some(profile) = apply {
            match self.apply_camera(&e.saved, profile) {
                Ok(()) => {
                    self.note(
                        "Kameraprofil übernommen. Die Maße bleiben unverändert.",
                        true,
                    );
                    close = true
                }
                Err(err) => e.say(true, err),
            }
        }
        if !close && modal.should_close() && !e.busy() {
            if e.depot {
                e.depot = false
            } else if e.corners.take().is_none() {
                if e.pending() {
                    e.confirm = !e.confirm
                } else {
                    close = true
                }
            }
        }
        if close {
            self.open_survey()
        } else {
            self.camera = e
        }
    }
}
pub(crate) fn screen(p: &mut Plan, index: usize) -> Result<()> {
    p.survey = Default::default();
    p.open_camera();
    let e = &mut p.camera;
    if index == 17 || index == 18 {
        let stop = AtomicBool::new(false);
        e.set(bilder::examples(&stop)?, vec![], Origin::Example);
        e.index = 2;
        if index == 18 {
            e.result = Some(Profile::fit(
                &e.name,
                e.spacing,
                Origin::Example,
                &e.selected_photos(),
                &stop,
            )?);
            e.tab = 1;
        }
    } else if index == 19 {
        e.mode = Mode::Manual;
    }
    Ok(())
}
