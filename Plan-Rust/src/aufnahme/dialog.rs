use super::{
    depot::{self, Check, Progress},
    transfer::{self, Preview, Receipt},
    *,
};
use crate::{
    app::{bold, txt, Plan, INK, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::{self, Align, Context, Id, Label, Layout, Modal, RichText, ScrollArea, Ui};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use zeroize::Zeroizing;
mod freigabe;
pub(crate) mod probe;
pub(crate) use freigabe::Action as ReleaseAction;

#[derive(Default)]
pub(crate) struct Panel {
    pub open: bool,
    file: Option<PathBuf>,
    password: Zeroizing<String>,
    preview: Option<Preview>,
    pub(super) index: usize,
    tab: usize,
    pick: usize,
    filter: String,
    target: String,
    job: Option<Job>,
    release: Option<Box<freigabe::Pending>>,
    verified: Option<Proof>,
    image: Option<(String, egui::TextureHandle)>,
    note: String,
    problem: bool,
    focused: bool,
}
struct Proof {
    project: PathBuf,
    media: Library,
    check: Check,
}
struct Job {
    work: Progress,
    title: &'static str,
    received: Receiver<Result<Event>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.work.stop();
    }
}
enum Event {
    Preview(Box<Preview>),
    Files(PathBuf, Box<Receipt>),
    Audit(Proof),
    Image(String, egui::ColorImage),
    Copy,
}
fn count(n: usize, single: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { single } else { many })
}
fn mib(n: u64) -> String {
    if n < 1024 * 1024 {
        format!("{:.1} KiB", n as f64 / 1024.)
    } else {
        format!("{:.2} MiB", n as f64 / 1048576.)
    }
    .replace('.', ",")
}
fn state(f: &Capture) -> &'static str {
    if f.source == Source::Recovered {
        "Unterbrochen · Wiedergabe prüfen"
    } else if f.sharpness.is_some_and(|s| s < 45.) {
        "Wenig Kontur · Bild prüfen"
    } else {
        match f.source {
            Source::Camera => "Kamera",
            Source::File => "Datei",
            Source::Picker => "Systemkamera",
            Source::Recovered => "Wiederhergestellt",
        }
    }
}
fn read_image(proj: &Path, f: &Capture, hash: &str, pr: &Progress) -> Result<egui::ColorImage> {
    if !matches!(f.ext.as_str(), "jpg" | "jpeg" | "png" | "heic") {
        return Err("Vorschau derzeit für JPEG, HEIC und PNG.".into());
    }
    if f.bytes > 64 * 1024 * 1024 {
        return Err(
            "Die Einzelbildvorschau ist auf 64 MiB begrenzt. Das Original bleibt im Depot.".into(),
        );
    }
    pr.start(f.bytes);
    let mut blob = Vec::with_capacity(f.bytes as usize);
    depot::read_into(proj, f, hash, pr, |b| {
        blob.extend_from_slice(b);
        Ok(())
    })?;
    pr.check()?;
    let image = crate::kamera::bilder::decode(blob, &std::sync::atomic::AtomicBool::new(false))?;
    pr.check()?;
    let pic = if image.width() > 1200 || image.height() > 900 {
        image.thumbnail(1200, 900)
    } else {
        image
    };
    let rgba = pic.into_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}
impl Panel {
    pub fn pending(&self) -> bool {
        self.open && (self.job.is_some() || self.preview.is_some() || self.file.is_some())
    }
    fn checked<'a>(&'a self, p: &Plan) -> Option<&'a Proof> {
        self.verified.as_ref().filter(|v| {
            Some(v.project.as_path()) == p.files.media_origin() && v.media == p.book.media
        })
    }
    pub fn verified(&self, p: &Plan, h: &str) -> bool {
        self.checked(p)
            .is_some_and(|v| v.check.unchanged(&v.project, h))
    }
    fn reset_detail(&mut self) {
        self.pick = 0;
        self.filter.clear();
        self.image = None;
    }
    fn cancel_import(&mut self) {
        self.preview = None;
        self.password = Zeroizing::default();
        self.file = None;
        self.focused = false;
        self.note.clear();
        self.problem = false;
        self.reset_detail();
    }
    fn status(&mut self, v: impl Into<String>, error: bool) {
        self.note = v.into();
        self.problem = error
    }
    fn launch(
        &mut self,
        ctx: &Context,
        title: &'static str,
        run: impl FnOnce(&Progress) -> Result<Event> + Send + 'static,
    ) {
        if self.job.is_some() {
            return;
        }
        let (send, received) = mpsc::channel();
        let work = Progress::default();
        let p = work.clone();
        let c = ctx.clone();
        self.note.clear();
        let worker = std::thread::Builder::new()
            .name("KIONOV Aufmaß".into())
            .spawn(move || {
                let value = run(&p);
                let _ = send.send(value);
                c.request_repaint();
            });
        if let Err(e) = worker {
            self.status(format!("Prüfung konnte nicht starten. {e}"), true);
            return;
        }
        self.job = Some(Job {
            work,
            title,
            received,
        })
    }
    fn audit(&mut self, p: &Plan, c: &Context) {
        let Some(project) = p.files.media_origin().map(Path::to_owned) else {
            self.status("Das Projekt zuerst als KPLAN speichern.", true);
            return;
        };
        self.verified = None;
        let media = p.book.media.clone();
        self.launch(c, "Belege im Projektordner prüfen", move |pr| {
            let check = depot::audit(&project, &media, pr)?;
            Ok(Event::Audit(Proof {
                project,
                media,
                check,
            }))
        })
    }
    fn receive(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        let Some(job) = self.job.as_ref() else {
            return Ok(());
        };
        let incoming = match job.received.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Der Lesevorgang wurde unterbrochen.".into())
            }
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(70));
                return Ok(());
            }
        };
        let job = self.job.take().unwrap();
        job.work.check()?;
        match incoming? {
            Event::Preview(v) => {
                self.preview = Some(*v);
                self.tab = 0;
                self.reset_detail();
                self.status("Vorschau · im Modell ist noch nichts geändert.", false)
            }
            Event::Files(path, r) => {
                self.cancel_import();
                if p.files.project_path() != Some(path.as_path()) {
                    return Err("Das Zielprojekt hat sich geändert. Erneut öffnen.".into());
                }
                let ix = p.apply_receipt(*r)?;
                self.index = ix;
                self.tab = 0;
                self.reset_detail();
                self.audit(p, c);
            }
            Event::Audit(v) => {
                if p.files.media_origin() != Some(v.project.as_path()) || v.media != p.book.media {
                    return Err("Projekt seit der Prüfung geändert. Erneut prüfen.".into());
                }
                self.status(v.check.report(), !v.check.clear());
                self.verified = Some(v)
            }
            Event::Image(hash, img) => {
                self.image = Some((
                    hash,
                    c.load_texture("Beleg im Aufmaß", img, egui::TextureOptions::LINEAR),
                ))
            }
            Event::Copy => self.status(
                "Originaldatei geprüft und als eigene Kopie gesichert.",
                false,
            ),
        }
        Ok(())
    }
    fn unlock(&mut self, ui: &mut Ui) {
        let Some(path) = self.file.clone() else {
            return;
        };
        ui.add_space(8.);
        ui.label(bold("Verschlüsselte Aufnahme öffnen", 19.));
        ui.label(txt(path.file_name().unwrap_or_default().to_string_lossy()));
        ui.add_space(12.);
        ui.label(txt("Kennwort der Sicherung"));
        let field = ui.add(
            egui::TextEdit::singleline(&mut *self.password)
                .password(true)
                .desired_width(390.)
                .char_limit(1024),
        );
        if !self.focused {
            field.request_focus();
            self.focused = true
        }
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(10.);
        ui.horizontal(|ui| {
            if button(ui, 127., "Abbrechen", false).clicked() {
                self.cancel_import();
                return;
            }
            if button(ui, 169., "Vorschau öffnen", true).clicked() || enter {
                let password = std::mem::take(&mut self.password);
                self.launch(ui.ctx(), "Aufnahme entschlüsseln", move |pr| {
                    transfer::preview(&path, password, pr)
                        .map(Box::new)
                        .map(Event::Preview)
                })
            }
        });
        ui.add_space(8.);
        ui.label(txt("Die Vorschau liest die verschlüsselte Inhaltsliste. Erst die Übernahme prüft die Originaldateien und legt sie lokal ab."));
    }
    fn overview(&mut self, ui: &mut Ui, data: &Manifest, trial: bool) {
        ui.horizontal_wrapped(|ui| {
            if trial {
                ui.add(Label::new(bold(&data.name, 17.)).truncate());
            }
            ui.label(txt(format!(
                "{}{}    ·    {}    ·    {}    ·    {}",
                if trial {
                    format!("R{}    ·    ", data.revision)
                } else {
                    String::new()
                },
                count(data.areas.len(), "Ort", "Orte"),
                count(data.captures.len(), "Beleg", "Belege"),
                count(data.controls.len(), "Maß", "Maße"),
                mib(data.total())
            )));
        });
        ui.add_space(4.);
        ui.horizontal(|ui| {
            for (i, k) in ["Orte", "Dateien", "Maße"].iter().enumerate() {
                if ui.selectable_label(self.tab == i, *k).clicked() {
                    self.tab = i;
                    self.reset_detail()
                }
            }
            let w = (ui.available_width() - 8.).clamp(115., 260.);
            let filter = ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Suchen")
                    .desired_width(w),
            );
            if filter.changed() {
                self.pick = 0;
                self.image = None
            }
        });
        if trial {
            ui.label(txt("Übernahme ergänzt den Aufnahmestand. Zuordnungen zu Bauteilen erfolgen anschließend einzeln."));
        }
        ui.separator();
    }
    fn areas(&mut self, ui: &mut Ui, data: &Manifest, h: f32) {
        let query = normal(&self.filter);
        let mut counts = BTreeMap::<&str, (usize, BTreeSet<&str>, usize)>::new();
        for f in &data.captures {
            let r = counts.entry(&f.area).or_default();
            r.0 += 1;
            if f.side != Side::Unknown {
                r.1.insert(f.side.label());
            }
        }
        for m in &data.controls {
            counts.entry(&m.area).or_default().2 += 1
        }
        ScrollArea::vertical()
            .id_salt("Ortsliste")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut shown = 0;
                for a in &data.areas {
                    let mut label = data.place(&a.id);
                    if let Some(t) = &a.to {
                        label.push_str("   →   ");
                        label.push_str(&data.place(t))
                    }
                    if !query.is_empty() && !label.to_lowercase().contains(&query) {
                        continue;
                    }
                    let (n, d, m) = counts
                        .get(a.id.as_str())
                        .map(|r| (r.0, r.1.len(), r.2))
                        .unwrap_or_default();
                    if ui
                        .add(Label::new(bold(label, 14.).color(INK)).truncate())
                        .hovered()
                    {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Default)
                    }
                    ui.label(txt(format!(
                        "{}    ·    {}    ·    {d} von 6 Seiten mit Beleg",
                        count(n, "Datei", "Dateien"),
                        count(m, "Maß", "Maße")
                    )));
                    ui.separator();
                    shown += 1;
                }
                if shown == 0 {
                    ui.label(txt("Keine passenden Orte."));
                }
            });
    }
    fn split(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        data: &Manifest,
        study: Option<&Study>,
        h: f32,
        bind: &mut Option<(usize, u32)>,
    ) {
        let query = normal(&self.filter);
        let is_files = self.tab == 1;
        let count = if is_files {
            data.captures.len()
        } else {
            data.controls.len()
        };
        let rows: Vec<_> = (0..count)
            .filter(|&i| {
                if query.is_empty() {
                    return true;
                }
                let (name, place) = if is_files {
                    let f = &data.captures[i];
                    (format!("{} {}", f.name, f.side.label()), &f.area)
                } else {
                    let m = &data.controls[i];
                    (
                        format!("{} {} {} {}", m.a, m.b, m.evidence, m.role.label()),
                        &m.area,
                    )
                };
                name.to_lowercase().contains(&query)
                    || data.place(place).to_lowercase().contains(&query)
            })
            .collect();
        if rows.is_empty() {
            ui.label(txt(if is_files {
                "Keine passenden Dateien."
            } else {
                "Keine passenden Maße."
            }));
            return;
        }
        if !rows.contains(&self.pick) {
            self.pick = rows[0];
            self.image = None;
        }
        let width = (ui.available_width() * 0.38).floor();
        ui.horizontal_top(|ui| {
            ui.set_max_height(h);
            ui.allocate_ui_with_layout(egui::vec2(width, h), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical()
                    .max_height(h)
                    .id_salt(("Belegliste", self.tab, self.index))
                    .auto_shrink([false, false])
                    .show_rows(ui, 45., rows.len(), |ui, range| {
                        for j in range {
                            let i = rows[j];
                            let title = if is_files {
                                let f = &data.captures[i];
                                format!("{}\n{}  ·  {}", f.name, f.side.label(), mib(f.bytes))
                            } else {
                                let m = &data.controls[i];
                                format!("{} – {}\n{:.2} mm  ·  {}", m.a, m.b, m.mm, m.role.label())
                                    .replace('.', ",")
                            };
                            let response = ui
                                .allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), 45.),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        let sel = self.pick == i;
                                        let bg = if sel {
                                            egui::Color32::from_rgb(223, 245, 247)
                                        } else {
                                            egui::Color32::from_rgb(246, 249, 251)
                                        };
                                        let (r, response) = ui.allocate_exact_size(
                                            egui::vec2(ui.available_width(), 45.),
                                            egui::Sense::click(),
                                        );
                                        ui.painter().rect_filled(
                                            r,
                                            5.,
                                            if response.hovered() {
                                                egui::Color32::from_rgb(225, 237, 242)
                                            } else {
                                                bg
                                            },
                                        );
                                        if sel {
                                            ui.painter().vline(
                                                r.left() + 1.,
                                                r.y_range(),
                                                egui::Stroke::new(2_f32, TEAL),
                                            );
                                        }
                                        let mut info = ui.new_child(
                                            egui::UiBuilder::new()
                                                .max_rect(r.shrink2(egui::vec2(9., 3.)))
                                                .layout(Layout::top_down(Align::Min)),
                                        );
                                        info.set_clip_rect(r.intersect(ui.clip_rect()));
                                        info.spacing_mut().item_spacing.y = 0.;
                                        let (top, bottom) =
                                            title.split_once('\n').unwrap_or((&title, ""));
                                        info.add(
                                            Label::new(bold(top, 14.).color(if sel {
                                                TEAL
                                            } else {
                                                INK
                                            }))
                                            .truncate()
                                            .sense(egui::Sense::hover()),
                                        );
                                        info.add(
                                            Label::new(RichText::new(bottom).size(12.).color(SUB))
                                                .truncate()
                                                .sense(egui::Sense::hover()),
                                        );
                                        response
                                    },
                                )
                                .inner;
                            if response.on_hover_text(&title).clicked() {
                                self.pick = i;
                                self.image = None
                            }
                        }
                    });
            });
            let (rule, _) = ui.allocate_exact_size(egui::vec2(1., h), egui::Sense::hover());
            ui.painter().vline(
                rule.center().x,
                rule.y_range(),
                egui::Stroke::new(1_f32, egui::Color32::from_rgb(216, 225, 233)),
            );
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), h),
                Layout::top_down(Align::Min),
                |ui| {
                    ScrollArea::vertical()
                        .max_height(h)
                        .id_salt(("Belegdetail", self.index, self.tab, self.pick))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if is_files {
                                self.file_detail(ui, p, data, study, h)
                            } else {
                                self.dimension(ui, p, data, study, bind)
                            }
                        });
                },
            );
        });
    }
    fn file_detail(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        data: &Manifest,
        study: Option<&Study>,
        h: f32,
    ) {
        let f = &data.captures[self.pick];
        ui.add(Label::new(bold(&f.name, 16.)).wrap());
        ui.label(txt(format!(
            "{}    ·    {}",
            data.place(&f.area),
            f.side.label()
        )));
        ui.label(txt(format!(
            "{}    ·    {}    ·    {}",
            f.ext.to_uppercase(),
            mib(f.bytes),
            state(f)
        )));
        if f.width > 0 {
            ui.label(txt(format!(
                "{} × {} px    ·    {} Sensorwerte",
                f.width,
                f.height,
                f.motion.len()
            )));
        }
        if let Some(q) = f.sharpness {
            ui.label(txt(format!("Konturwert   {q:.1}").replace('.', ",")));
        }
        let Some(s) = study else {
            ui.label(txt("Die Datei wird nach der Übernahme verfügbar."));
            return;
        };
        let hash = &s.hashes[&f.id];
        if !self.verified(p, hash) {
            let err = self
                .checked(p)
                .and_then(|v| v.check.results.get(hash))
                .and_then(|v| v.as_ref().err())
                .cloned();
            ui.label(bold("Beleg gesperrt", 14.).color(RED));
            ui.label(txt(err.as_deref().unwrap_or(
                "Der Beleg fehlt, ist geändert oder wurde noch nicht geprüft.",
            )));
            return;
        }
        let Some(project) = p.files.project_path().map(Path::to_owned) else {
            return;
        };
        ui.separator();
        let image = matches!(f.ext.as_str(), "jpg" | "jpeg" | "png" | "heic");
        if let Some((_, tex)) = self.image.as_ref().filter(|(k, _)| k == hash) {
            let size = tex.size_vec2();
            let factor = (ui.available_width() / size.x)
                .min((h - 195.).clamp(95., 255.) / size.y)
                .min(1.);
            ui.image((tex.id(), size * factor));
        }
        ui.horizontal_wrapped(|ui| {
            if image && ui.button("Bild anzeigen").clicked() {
                let path = project.clone();
                let file = f.clone();
                let h = hash.clone();
                self.launch(ui.ctx(), "Bildinhalt prüfen", move |pr| {
                    let img = read_image(&path, &file, &h, pr)?;
                    Ok(Event::Image(h, img))
                });
            }
            if ui.button("Original sichern …").clicked() {
                if let Some(dest) = rfd::FileDialog::new()
                    .set_title("Original in eine neue lokale Datei kopieren")
                    .set_file_name(format!("Beleg-{}.{}", &f.id[..10], f.ext))
                    .save_file()
                {
                    let h = hash.clone();
                    let file = f.clone();
                    self.launch(ui.ctx(), "Originaldatei prüfen und kopieren", move |pr| {
                        depot::copy_one(&project, &file, &h, &dest, pr)?;
                        Ok(Event::Copy)
                    })
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("SHA-256").size(11.).color(SUB));
            if ui
                .small_button("Kopieren")
                .on_hover_text("Vollständige Prüfsumme kopieren")
                .clicked()
            {
                ui.ctx().copy_text(hash.to_string());
            }
        });
        let digest = hash
            .as_bytes()
            .chunks(16)
            .map(String::from_utf8_lossy)
            .collect::<Vec<_>>()
            .join("  ");
        ui.add(Label::new(RichText::new(digest).color(SUB).monospace().size(11.)).wrap());
    }
    fn dimension(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        data: &Manifest,
        study: Option<&Study>,
        bind: &mut Option<(usize, u32)>,
    ) {
        let m = &data.controls[self.pick];
        ui.label(bold(format!("{} – {}", m.a, m.b), 16.));
        ui.label(txt(format!(
            "{}    ·    {}",
            data.place(&m.area),
            m.role.label()
        )));
        ui.label(bold(
            format!("{:.2} mm    ±    {:.2} mm", m.mm, m.sigma).replace('.', ","),
            18.,
        ));
        ui.label(txt(&m.evidence));
        if let Some(id) = &m.image {
            if let Some(f) = data.captures.iter().find(|f| &f.id == id) {
                ui.label(txt(format!("Beleg   {}", f.name)));
            }
        }
        let Some(s) = study else { return };
        if let Some(id) = &m.image {
            if !self.verified(p, &s.hashes[id]) {
                ui.label(bold("Beleg vor der Zuordnung prüfen.", 14.).color(RED));
                return;
            }
        }
        if let Some(id) = p.book.survey.linked_measure(s, m) {
            ui.label(bold("Bereits im Feldbuch", 14.).color(TEAL));
            ui.label(RichText::new(id).size(11.).color(SUB));
            return;
        }
        if m.role == Role::Scale {
            ui.label(txt(
                "Nur für die Rekonstruktion. Das CAD-Modell ist bereits metrisch.",
            ));
            return;
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(txt("Bauteil-ID"));
            ui.add(
                egui::TextEdit::singleline(&mut self.target)
                    .desired_width(86.)
                    .char_limit(11)
                    .hint_text("#124"),
            );
        });
        let Some(id) = self
            .target
            .trim()
            .trim_start_matches('#')
            .parse::<u32>()
            .ok()
        else {
            ui.label(txt(
                "Wand, Öffnung, Linie oder Maßlinie im Plan auswählen oder ihre Nummer eingeben.",
            ));
            return;
        };
        let Some(item) = crate::app::find(p.book.plan(&p.doc, id), id) else {
            ui.label(txt("Bauteil im aktuellen Projekt nicht vorhanden."));
            return;
        };
        let length = item.a.dist(item.b) * 1000.;
        let place = p.book.level_name(p.book.level(id));
        ui.label(bold(
            format!("{} #{id}    ·    {place}", crate::app::name(item.kind)),
            15.,
        ));
        ui.label(txt(format!(
            "Plan {:.2} mm    ·    Differenz {:+.2} mm",
            length,
            length - m.mm
        )
        .replace('.', ",")));
        if let Err(e) = p.book.survey.bind_measure(p, s, m, id) {
            ui.label(bold(e, 13.).color(RED));
            return;
        }
        ui.label(txt(
            "Eine neue Messung im Feldbuch. Die Geometrie bleibt unverändert.",
        ));
        if m.role == Role::Fabrication {
            ui.label(bold("Fertigungsmaß separat vor Ort prüfen.", 13.).color(RED));
        }
        if button(ui, 215., "Dem Bauteil zuordnen", true).clicked() {
            *bind = Some((self.pick, id))
        }
    }
    fn show(&mut self, c: &Context, p: &mut Plan) -> bool {
        let mut close = false;
        let mut bind = None;
        let mut back = false;
        if let Err(e) = self.receive(p, c) {
            self.status(e, true)
        }
        let response=crate::bereich::show(c, eframe::egui::Id::new("Lokale Aufnahmeprojekte"),|ui|{
            let w=crate::bereich::breite(c, 530.);
            let reserved=if self.preview.is_some(){350.}else{298.};
            let h=crate::bereich::hoehe(c, eframe::egui::Id::new("Lokale Aufnahmeprojekte"), reserved, 146.);
            ui.set_width(w);
            let busy=self.job.is_some();
            let importing=self.file.is_some()||self.preview.is_some();
            ui.horizontal(|ui|{
                ui.label(crate::bereich::titel(c, "Aufnahmen"));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if !busy&&!importing{
                        if button(ui,165.,"Sicherung öffnen …",true).clicked(){
                            if p.files.project_path().is_some()||p.save("kplan"){
                                if let Some(path)=rfd::FileDialog::new().add_filter("Lokale Aufnahmen",&["kaufnahme"]).pick_file(){
                                    self.cancel_import();self.file=Some(path)
                                }
                            }else{self.status("Das Modell zuerst als KPLAN speichern.",true)}
                        }
                        if !p.book.media.is_empty()&&ui.button("Belege prüfen").clicked(){self.audit(p,c)}
                    }
                });
            });
            ui.separator();
            if let Some(job)=&self.job{
                let (done,total)=job.work.counts();
                ui.add_space(16.);
                ui.label(bold(job.title,16.));
                if total>0{
                    ui.add(egui::ProgressBar::new((done as f64/total as f64).min(1.)as f32).show_percentage());
                    ui.label(txt(format!("{} von {}",mib(done.min(total)),mib(total))));
                }else{ui.spinner();}
                ui.add_space(12.);
                if button(ui,158.,"Abbrechen",false).clicked(){job.work.stop()}
            }else if self.file.is_some()&&self.preview.is_none(){self.unlock(ui)}
            else if self.preview.is_some(){
                // Vorübergehend herausnehmen, damit die Navigation unabhängig von der Quelle ist.
                let v=self.preview.take().unwrap();
                self.overview(ui,&v.data,true);
                if self.tab==0{self.areas(ui,&v.data,h)}
                else{self.split(ui,p,&v.data,None,h,&mut bind)}
                let existing=p.book.media.matching(&v.data);
                let changed=existing.is_some_and(|i|p.book.media.entries()[i].data!=v.data);
                ui.separator();
                ui.label(txt(if changed{"Diese Revision ist mit anderem Inhalt vorhanden. Das Original bleibt erhalten."}
                    else if existing.is_some(){"Dieser Stand ist schon vorhanden. Fehlende Originale können wiederhergestellt werden."}
                    else{"Originale werden lokal im Ordner neben dem Modell unverschlüsselt abgelegt. Danach das Modell speichern."}));
                let mut go=false;let mut cancel=false;
                ui.horizontal(|ui|{
                    cancel=button(ui,137.,"Verwerfen",false).clicked();
                    go=ui.add_enabled_ui(!changed,|ui|button(ui,220.,if existing.is_some(){"Originale prüfen"}else{"Belege übernehmen"},true)).inner.clicked();
                });
                if cancel{self.cancel_import()}
                else if go{
                    if let Some(path)=p.files.project_path().map(Path::to_owned){
                        self.launch(c,"Originale entschlüsseln und prüfen",move|pr|{
                            let prepared=v.stage(&path,pr)?;Ok(Event::Files(path,Box::new(prepared)))
                        });
                    }else{self.status("Kein Zielprojekt gespeichert.",true)}
                }else{self.preview=Some(v)}
            }else if p.book.media.is_empty(){
                ui.add_space(14.);
                ui.label(bold("Vom Telefon ins Gebäudemodell",18.));
                ui.add_space(8.);
                ui.label(txt("1    In der mobilen Erfassung unter Übergabe die verschlüsselte Sicherung erstellen."));
                ui.label(txt("2    Die Datei mit der Endung .kaufnahme lokal auf diesen Rechner kopieren."));
                ui.label(txt("3    Sicherung öffnen, Orte und Maße prüfen und die Belege übernehmen."));
                ui.add_space(12.);
                ui.label(txt("Belege werden vor einer Bauteilzuordnung überprüft. Es werden keine Aufnahmen versendet."));
                if p.files.project_path().is_none(){
                    ui.add_space(12.);
                    ui.label(bold("Vor dem Import das Projekt als KPLAN speichern.",14.).color(TEAL));
                }
                ui.add_space(22.);
            }else{
                self.index=self.index.min(p.book.media.len()-1);
                if p.book.media.len()>1{
                    let current=&p.book.media.entries()[self.index].data;
                    let old=self.index;
                    egui::ComboBox::from_id_salt("Aufnahmestand").width(w.min(430.)).selected_text(format!("{} · R{}",current.name,current.revision)).show_ui(ui,|ui|{
                        for(i,s)in p.book.media.entries().iter().enumerate(){ui.selectable_value(&mut self.index,i,format!("{} · R{}",s.data.name,s.data.revision));}
                    });
                    if old!=self.index{self.reset_detail()}
                }else{
                    let data=&p.book.media.entries()[0].data;
                    ui.add(Label::new(bold(format!("{} · R{}",data.name,data.revision),16.)).truncate());
                }
                let s=&p.book.media.entries()[self.index];
                self.overview(ui,&s.data,false);
                if self.tab==0{self.areas(ui,&s.data,h)}else{self.split(ui,p,&s.data,Some(s),h,&mut bind)}
            }
            if !self.note.is_empty(){
                ui.add(Label::new(bold(&self.note,13.).color(if self.problem{RED}else{TEAL})).truncate()).on_hover_text(&self.note);
            }
            if self.job.is_none()&&self.file.is_none()&&self.preview.is_none(){
                ui.separator();
                ui.horizontal(|ui|{
                    back=button(ui,141.,"Zum Feldbuch",false).clicked();
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        close=button(ui,124.,"Schließen",false).clicked();
                    });
                });
            }
        });
        if let Some((ix, id)) = bind {
            match self.bind(p, ix, id) {
                Ok(()) => self.status(
                    format!("Eine Messung für #{id} im Feldbuch ergänzt. Projekt speichern."),
                    false,
                ),
                Err(e) => self.status(e, true),
            }
        }
        if response.should_close() {
            if let Some(j) = self.job.as_ref() {
                j.work.stop()
            } else if self.preview.is_some() || self.file.is_some() {
                self.cancel_import()
            } else {
                close = true
            }
        }
        if close || back {
            self.open = false;
            self.cancel_import();
        }
        back
    }
    fn bind(&self, p: &mut Plan, ix: usize, id: u32) -> Result<()> {
        let s = p
            .book
            .media
            .entries()
            .get(self.index)
            .ok_or("Aufnahmestand fehlt.")?;
        let m = s.data.controls.get(ix).ok_or("Maß fehlt.")?;
        if m.image
            .as_ref()
            .is_some_and(|u| !self.verified(p, &s.hashes[u]))
        {
            return Err("Der Originalbeleg fehlt oder ist ungeprüft.".into());
        }
        let mut b = p.book.clone();
        b.survey = b.survey.bind_measure(p, s, m, id)?;
        p.try_commit_all(p.doc.clone(), b, false)
    }
}
impl Plan {
    pub(crate) fn require_evidence(&self) -> Result<()> {
        if self.book.media.is_empty() {
            return Ok(());
        }
        let v = self
            .recordings
            .checked(self)
            .ok_or("Originale vor der Freigabe über Aufmaß → Aufnahmen prüfen.")?;
        if !v.check.current(&v.project) {
            return Err("Beleg fehlt oder wurde verändert. Belege vor der Freigabe unter Aufmaß → Aufnahmen erneut prüfen.".into());
        }
        Ok(())
    }
    pub(crate) fn open_recordings(&mut self, c: &Context) {
        let mut r = std::mem::take(&mut self.recordings);
        r.open = true;
        r.target = self.sel.map(|id| id.to_string()).unwrap_or_default();
        r.reset_detail();
        if !self.book.media.is_empty() {
            r.audit(self, c)
        }
        self.recordings = r;
    }
    pub(crate) fn recordings_ui(&mut self, c: &Context) {
        if self.recordings.release.is_some() {
            self.check_release_ui(c);
            return;
        }
        let mut state = std::mem::take(&mut self.recordings);
        let back = state.show(c, self);
        self.recordings = state;
        if back {
            self.open_survey();
        }
    }
    pub(crate) fn apply_receipt(&mut self, r: Receipt) -> Result<usize> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err("Vor der Übernahme den laufenden Entwurf prüfen.".into());
        }
        let (media, ix) = self.book.media.with(r.entry)?;
        let mut next = self.book.clone();
        next.media = media;
        next.survey.validate_media(&next.media)?;
        r.stage.publish()?;
        if next.media != self.book.media {
            self.try_commit_all(self.doc.clone(), next, false)?;
        }
        Ok(ix)
    }
}
