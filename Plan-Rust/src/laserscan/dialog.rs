use super::*;
use crate::{
    app::{bold, txt, INK, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::{
    self, Align, Button, Context, Label, Layout, RichText, ScrollArea, Ui,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
mod ansicht;
mod eingabe;
use super::modell::dialog::{Route as RoomRoute, Session as RoomSession};
use ansicht::{View, Visible};

#[derive(Default, Copy, Clone, PartialEq)]
enum Page {
    #[default]
    Model,
    Points,
    Frame,
    Archive,
}
enum Work {
    Example,
    Corner,
    Apartment,
    File(Input, bool, Unit),
    Fit,
    Reopen(PathBuf, Library, Record),
    Apply(PathBuf, Library, Record),
}
enum Outcome {
    Preview(Scene, bool),
    Commit(Prepared, Record),
}
struct Job {
    pr: Progress,
    receive: Receiver<Result<Outcome>>,
    message: &'static str,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.pr.stop()
    }
}
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    saved: Register,
    scene: Scene,
    page: Page,
    view: View,
    cloud: Option<wolken::Viewer>,
    room: Option<Box<RoomSession>>,
    selected: usize,
    unit: [Unit; 2],
    depot: Option<bool>,
    job: Option<Job>,
    note: String,
    bad: bool,
    dirty: bool,
    details: bool,
    review: bool,
    discard: bool,
    replacement: Option<Work>,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open
            && (self.job.is_some()
                || self.cloud.as_ref().is_some_and(|v| v.loading())
                || self.room.as_ref().is_some_and(|v| v.pending())
                || self.dirty)
    }
    #[cfg(test)]
    pub(crate) fn editing(&self) -> bool {
        self.room.is_some()
    }
    #[cfg(test)]
    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
            || self.cloud.as_ref().is_some_and(|v| v.loading())
            || self.room.as_ref().is_some_and(|v| v.busy())
    }
    #[cfg(test)]
    pub(crate) fn has_surfaces(&self) -> bool {
        self.cloud.as_ref().is_some_and(|v| v.faces())
    }
    #[cfg(test)]
    pub(crate) fn has_cloud(&self) -> bool {
        self.cloud.as_ref().is_some_and(|v| v.ready())
    }
    #[cfg(test)]
    pub(crate) fn state(&self) -> String {
        if let Some(v) = &self.room {
            return v.state();
        }
        self.cloud
            .as_ref()
            .map(|v| v.status())
            .unwrap_or_else(|| self.note.clone())
    }
    fn notify(&mut self, bad: bool, s: impl Into<String>) {
        self.bad = bad;
        self.note = s.into()
    }
    fn revise(&mut self) {
        self.scene.fit = None;
        self.review = false;
        self.dirty = true;
        self.view.raw = false;
        self.note.clear()
    }
    fn start(&mut self, c: &Context, w: Work) {
        if self.job.is_some() {
            return;
        }
        if self.dirty
            && match &w {
                Work::Example | Work::Corner | Work::Apartment | Work::Reopen(..) => true,
                Work::File(_, second, _) => !*second || self.scene.other.is_some(),
                _ => false,
            }
        {
            self.replacement = Some(w);
            return;
        }
        self.launch(c, w)
    }
    fn launch(&mut self, c: &Context, w: Work) {
        let message = match &w {
            Work::Example => "Beispiel aufbauen",
            Work::Corner => "Schrägen Bestandsraum aufbauen",
            Work::Apartment => "Wohnung mit Nische aufbauen",
            Work::File(..) => "Scan prüfen",
            Work::Fit => "Stationen einpassen",
            Work::Reopen(..) => "Originale prüfen",
            Work::Apply(..) => "Originale übernehmen",
        };
        let pr = Progress::default();
        let p = pr.clone();
        let mut s = self.scene.clone();
        let (sender, receive) = mpsc::channel();
        let ctx = c.clone();
        let result = std::thread::Builder::new()
            .name("Plan · Laserscan".into())
            .spawn(move || {
                let task = move || -> Result<Outcome> {
                    match w {
                        Work::Example => s = Scene::sample(&p)?,
                        Work::Corner => s = befund::example(&p)?,
                        Work::Apartment => s = befund::apartment(&p)?,
                        Work::File(f, second, unit) => {
                            let item = Loaded::get(f, unit, &p)?;
                            if second {
                                if s.base
                                    .as_ref()
                                    .is_some_and(|v| v.scan.hash == item.scan.hash)
                                {
                                    return Err("B muss eine andere Aufnahme sein als A.".into());
                                }
                                s.other = Some(item);
                                s.fit = None;
                                s.ties.clear()
                            } else {
                                s = Scene {
                                    base: Some(item),
                                    refine: true,
                                    ..Default::default()
                                }
                            }
                        }
                        Work::Fit => s.fit(&p)?,
                        Work::Reopen(path, library, item) => {
                            return Ok(Outcome::Preview(
                                Scene::reopen(&path, &library, &item, &p)?,
                                false,
                            ))
                        }
                        Work::Apply(path, library, record) => {
                            let prep =
                                lokal::prepare(&path, &library, &s.originals(), "Laserscans", &p)?;
                            return Ok(Outcome::Commit(prep, record));
                        }
                    }
                    Ok(Outcome::Preview(s, true))
                };
                let _ = sender.send(task());
                ctx.request_repaint();
            });
        if let Err(e) = result {
            self.notify(true, e.to_string());
            return;
        }
        self.job = Some(Job {
            pr,
            receive,
            message,
        });
        self.review = false;
        self.depot = None;
        self.note.clear();
        c.request_repaint_after(Duration::from_millis(45));
    }
    fn poll(&mut self, p: &mut Plan, c: &Context) -> bool {
        let Some(j) = self.job.as_ref() else {
            return false;
        };
        let result = match j.receive.try_recv() {
            Ok(v) => j.pr.check().and(v),
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Der Scan konnte nicht verarbeitet werden.".into())
            }
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(64));
                return false;
            }
        };
        self.job = None;
        match result {
            Ok(Outcome::Preview(s, dirty)) => {
                self.scene = s;
                self.view = View::default();
                self.selected = 0;
                for (i, a) in [self.scene.base.as_ref(), self.scene.other.as_ref()]
                    .iter()
                    .enumerate()
                {
                    if let Some(a) = a {
                        self.unit[i] = a.scan.info.unit
                    }
                }
                self.page = Page::Model;
                self.dirty = dirty;
                self.details = false;
                if self.scene.other.is_some() && self.scene.fit.is_none() {
                    self.notify(false,if self.scene.ties.is_empty(){"Mindestens drei Passpunkte setzen oder die Punktliste laden."}else{"Beispiel · Fünf Passpunkte bestimmen die Lage. Drei weitere Punkte prüfen sie."})
                } else if let Some(f) = &self.scene.fit {
                    self.notify(f.issue().is_some(),f.issue().unwrap_or_else(||"Kontrollen innerhalb 20 mm. Die Aussage gilt für die geprüften Punkte.".into()))
                } else {
                    self.notify(
                        false,
                        "Einheit und Ausrichtung von A prüfen. B ist optional.",
                    )
                }
            }
            Ok(Outcome::Commit(stage, item)) => match p.commit_scans(&self.saved, item, stage) {
                Ok(()) => {
                    p.note(
                        "Scanstand übernommen. Zum dauerhaften Sichern das Projekt speichern.",
                        true,
                    );
                    return true;
                }
                Err(e) => self.notify(true, e),
            },
            Err(e) => self.notify(true, e),
        }
        false
    }
    fn choose(&mut self, ui: &mut Ui, p: &Plan, second: bool) {
        let key = if second { "B" } else { "A" };
        let mut unit = self.unit[second as usize];
        ui.horizontal(|ui| {
            ui.label(bold(key, 15.).color(if second {
                egui::Color32::from_rgb(170, 76, 15)
            } else {
                TEAL
            }));
            egui::ComboBox::from_id_salt(("Einheit", key))
                .width(56.)
                .selected_text(unit.label())
                .show_ui(ui, |ui| {
                    for k in [Unit::Metre, Unit::Millimetre, Unit::Centimetre, Unit::Foot] {
                        ui.selectable_value(&mut unit, k, k.label());
                    }
                })
                .response
                .on_hover_text("Einheit für die nächste Datei festlegen. E57 liegt in Metern vor.");
            if ui.button(format!("{key} öffnen …")).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Punktwolken", EXTS)
                    .pick_file()
                {
                    match Input::file(path) {
                        Ok(input) => {
                            let u = if input.ext == "e57" {
                                Unit::Metre
                            } else {
                                unit
                            };
                            self.start(ui.ctx(), Work::File(input, second, u))
                        }
                        Err(e) => self.notify(true, e),
                    }
                }
            }
            if ui
                .add_enabled(!p.book.media.is_empty(), Button::new("Depot"))
                .on_hover_text("Eine bereits aufgenommene Datei öffnen")
                .clicked()
            {
                self.depot = Some(second);
            }
        });
        self.unit[second as usize] = unit;
        let item = if second {
            &self.scene.other
        } else {
            &self.scene.base
        };
        if let Some(s) = item {
            let a = &s.scan.info;
            ui.add(Label::new(bold(&s.original.capture.name, 13.)).truncate())
                .on_hover_text(&s.scan.hash);
            let d = std::array::from_fn::<_, 3, _>(|i| a.max[i] - a.min[i]);
            ui.label(
                txt(format!(
                    "{} Punkte · {} · {}\n{:.2} × {:.2} × {:.2} m",
                    a.points,
                    a.format.ext().to_uppercase(),
                    a.unit.label(),
                    d[0],
                    d[1],
                    d[2]
                ))
                .size(12.)
                .color(SUB),
            );
        }
    }
    fn depot_view(&mut self, ui: &mut Ui, p: &Plan, h: f32, second: bool) {
        ui.horizontal(|ui| {
            if ui.button("Zurück").clicked() {
                self.depot = None;
            }
            ui.label(bold("Scans im Projekt", 16.))
        });
        let Some(path) = p.files.media_origin() else {
            return;
        };
        let entries = Input::available(path, &p.book.media, EXTS);
        if entries.is_empty() {
            ui.label(txt(
                "Keine E57-, LAS-, LAZ-, PLY- oder XYZ-Datei im Projekt.",
            ));
        }
        ScrollArea::vertical().max_height(h - 36.).show(ui, |ui| {
            for (place, input) in entries {
                ui.label(txt(place).color(SUB));
                if ui.button(&input.name).clicked() {
                    let u = if input.ext == "e57" {
                        Unit::Metre
                    } else {
                        self.unit[second as usize]
                    };
                    self.start(ui.ctx(), Work::File(input, second, u));
                    break;
                }
            }
        });
    }
    fn info(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        ScrollArea::vertical().id_salt("Stationen").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
            self.choose(ui,p,false);
            if self.scene.base.is_some(){ui.separator();self.choose(ui,p,true);}
            if self.scene.other.is_some(){
                ui.separator();
                let mut refine=self.scene.refine;
                if ui.checkbox(&mut refine,"Lage verfeinern").on_hover_text("Nach der Einpassung anhand gemeinsamer Messpunkte in kleinen Schritten nachführen.").changed(){self.scene.refine=refine;self.revise()}
                if let Some(f)=&self.scene.fit{
                    let a=f.anchors();let b=f.checks();let last=f.sweeps.last().unwrap();
                    ui.label(bold(format!("{} Passpunkte · RMS {:.2} mm",a.n,a.rms_mm),13.));
                    let str=if b.n>0{format!("{} Kontrollen · max. {:.2} mm",b.n,b.max_mm)}else{"Kontrollpunkte fehlen".into()};
                    ui.label(bold(str,13.).color(if b.outside>0||b.n<2{RED}else{TEAL}));
                    ui.label(txt(format!("{} Paare bis 100 mm · {:.1} %\nRMS der Auswahl {:.2} mm · Schritte {}",last.matched,f.coverage()*100.,last.rms_mm,f.sweeps.len()-1)).size(12.).color(SUB));
                    let [x,y,z]=f.pose().offset;
                    ui.label(txt(format!("B nach A · {:.4}° um Z\nΔ  {x:.4} / {y:.4} / {z:.4} m",f.pose().yaw())).size(12.));
                }else{ui.label(txt(format!("{} Punktpaare",self.scene.ties.len())));}
                if ui.button("Punktpaare bearbeiten").clicked(){self.page=Page::Points;}
            }
        });
    }
    fn archive(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        ui.label(bold("Gespeicherte Stationen", 16.));
        if self.saved.is_empty() {
            ui.label(txt("Noch kein Scanstand übernommen."));
            return;
        }
        let Some(file) = p.files.media_origin() else {
            return;
        };
        let mut open = None;
        ScrollArea::vertical().max_height(h - 40.).show(ui, |ui| {
            for (ix, n) in RoomSession::entries(p) {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!self.dirty, Button::new("Scanvergleich"))
                        .on_disabled_hover_text("Zuerst den neuen Scan sichern oder verwerfen.")
                        .clicked()
                    {
                        self.room = RoomSession::open(ui.ctx(), p, ix, None)
                    }
                    ui.label(bold(n, 14.));
                });
                ui.separator();
            }
            for item in self.saved.0.iter().rev() {
                let name = item
                    .sources()
                    .filter_map(|s| lokal::find(&p.book.media, &s.hash).map(|v| v.name.clone()))
                    .collect::<Vec<_>>()
                    .join("  +  ");
                ui.horizontal(|ui| {
                    if ui.button("Öffnen").clicked() {
                        open = Some(item.clone())
                    }
                    ui.label(bold(name, 14.));
                });
                if !item.frame.current(p) {
                    ui.colored_label(RED, "Vermessungsbezug geändert. Lage erneut prüfen.");
                }
                if let Some(e) = item.issue() {
                    ui.colored_label(RED, e);
                }
                ui.separator();
            }
        });
        if let Some(item) = open {
            self.start(
                ui.ctx(),
                Work::Reopen(file.into(), p.book.media.clone(), item),
            )
        }
    }
}
impl Editor {
    fn heading(&mut self, ui: &mut Ui, p: &Plan, w: f32) {
        let loaded = self.scene.base.is_some();
        let other = self.scene.other.is_some();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Laserscans", 20.));
            if loaded {
                ui.selectable_value(&mut self.page, Page::Model, "Ansicht");
                if ui.button("Punktwolke").clicked() {
                    self.cloud = Some(wolken::Viewer::start(
                        &self.scene,
                        false,
                        p.files.scan_root(),
                        ui.ctx(),
                        false,
                    ))
                }
            }
            if other {
                ui.selectable_value(&mut self.page, Page::Points, "Punktpaare");
            }
            if loaded {
                ui.selectable_value(&mut self.page, Page::Frame, "Lage");
            }
            if !self.saved.is_empty() {
                ui.selectable_value(&mut self.page, Page::Archive, "Gespeichert");
            }
            if w > 720. && loaded && ui.button("Beispiel laden").clicked() {
                self.start(ui.ctx(), Work::Example)
            }
        });
    }
    fn content(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32) {
        if let Some(b) = self.depot {
            self.depot_view(ui, p, h, b);
            return;
        }
        match self.page {
            Page::Archive => self.archive(ui, p, h),
            Page::Points => self.points(ui, h),
            Page::Frame => self.frame(ui, p, h),
            Page::Model if self.scene.base.is_none() => {
                ScrollArea::vertical().max_height(h).show(ui,|ui|{
                    ui.add_space(8.);
                    ui.label(bold("Mit einem Bezugsscan beginnen",19.));
                    ui.label(txt("Wähle die Einheit und lade einen Scan. Anschließend kannst du einen zweiten Standort mit gemeinsamen Punkten einpassen."));
                    ui.add_space(12.);
                    self.choose(ui,p,false);
                    ui.label(txt("E57 in Metern · LAS, LAZ, PLY oder XYZ in der gewählten Einheit").color(SUB));
                    ui.add_space(20.);
                    ui.separator();
                    ui.add_space(10.);
                    ui.label(bold("Drei Scans zum Ausprobieren",16.));
                    ui.label(txt("Zwei Standorte einpassen, eine schiefe Ecke messen oder aus einer Wohnung mit Nische Wände, Öffnungen und Platten ableiten."));
                    ui.add_space(6.);
                    ui.horizontal_wrapped(|ui|{
                    if button(ui,157.,"Beispiel laden",true).clicked(){self.start(ui.ctx(),Work::Example)}
                    if button(ui,182.,"Schräger Eckraum",false).clicked(){self.start(ui.ctx(),Work::Corner)}
                    if button(ui,177.,"Wohnung mit Nische",false).clicked(){self.start(ui.ctx(),Work::Apartment)}
                    });
                });
            }
            Page::Model => {
                let side = if w >= 850. { 292. } else { 0. };
                if side > 0. {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(w - side - 14., h),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(w - side - 14.);
                                self.plot(ui, w - side - 14., h)
                            },
                        );
                        ui.vertical(|ui| {
                            ui.set_width(side);
                            self.info(ui, p, h);
                        });
                    });
                } else if self.details {
                    if ui.button("Zur Ansicht").clicked() {
                        self.details = false
                    }
                    self.info(ui, p, h - 32.)
                } else {
                    ui.horizontal(|ui| {
                        if ui
                            .button(if self.scene.other.is_some() {
                                "Stationen und Werte"
                            } else {
                                "Zweite Station öffnen"
                            })
                            .clicked()
                        {
                            self.details = true
                        }
                        if let Some(f) = &self.scene.fit {
                            let b = f.checks();
                            ui.label(txt(format!("{} Kontrollen · max. {:.2} mm", b.n, b.max_mm)));
                        }
                    });
                    self.plot(ui, w, h - 32.);
                }
            }
        }
    }
    fn preview(&mut self, ui: &mut Ui, p: &Plan, h: f32, item: &Record) {
        ScrollArea::vertical().max_height(h).show(ui,|ui|{
            ui.label(bold("Scanstand prüfen",20.));
            let old=self.saved.0.iter().find(|r|r.matches(item));
            ui.label(txt(if old.is_some(){"Die geänderte Zuordnung ersetzt den ausgewählten Scanstand."}else{"Der Scanstand wird dem Projekt hinzugefügt."}));
            for (i,s)in self.scene.base.iter().chain(self.scene.other.iter()).enumerate(){
                ui.add_space(8.);
                ui.label(bold(format!("{}   {} · {} Punkte · {}",if i==0{"A"}else{"B"},s.original.capture.name,s.scan.info.points,s.scan.info.unit.label()),14.));
                ui.add(Label::new(txt(format!("SHA-256   {}",s.scan.hash)).size(12.).color(SUB)).truncate()).on_hover_text(&s.scan.hash);
            }
            ui.add_space(8.);
            ui.label(bold(match &item.frame{Frame::Station=>"Kein Lagebezug zum Gebäude".to_string(),Frame::Local{at,angle}=>format!("Lokaler Ursprung   {:.3} / {:.3} / {:.3} m · {angle:.3}°",at[0],at[1],at[2]),Frame::Grid{code,height,..}=>format!("Vermessung   {code} · {height}")},14.));
            if let Some(pair)=&item.pair{
                let f=&pair.fit;
                let [x,y,z]=f.pose().offset;
                let c=f.checks();
                ui.label(txt(format!("B → A   ΔX {x:.4}   ΔY {y:.4}   ΔZ {z:.4} m · {:.4}° um Z",f.pose().yaw())));
                if let Some(old)=old{let [x,y,z]=old.pose().offset;ui.label(txt(format!("Bisher   ΔX {x:.4}   ΔY {y:.4}   ΔZ {z:.4} m")).color(SUB));}
                ui.label(txt(format!("{} Passpunkte · {} Kontrollen · {} über 20 mm",f.anchors().n,c.n,c.outside)));
                if let Some(e)=f.issue(){ui.colored_label(RED,format!("{e} Der Stand bleibt ungeprüft."));}
                for m in &f.marks{ui.label(txt(format!("{}   {}   {:.2} mm",m.id,if m.role==Role::Anchor{"Passpunkt"}else{"Kontrolle"},m.mm(f.pose()))).size(12.));}
            }
            ui.add_space(8.);
            let bytes=self.scene.originals().iter().filter(|x|lokal::find(&p.book.media,&x.hash).is_none()).map(|x|x.capture.bytes).sum::<u64>();
            ui.label(txt(format!("Neue Belege im lokalen Datenordner · {:.2} MiB. Bestehende Bauteile bleiben unverändert. Strg+Z löst die Verknüpfung. Die Originale bleiben erhalten.",bytes as f64/1048576.)).color(SUB));
        });
    }
    fn footer(&mut self, ui: &mut Ui, p: &mut Plan, w: f32, close: &mut bool) {
        if let Some(j) = self.job.as_ref() {
            let (n, d) = j.pr.counts();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(bold(j.message, 14.));
                if d > 0 {
                    ui.add(
                        egui::ProgressBar::new((n as f64 / d as f64).clamp(0., 1.) as f32)
                            .desired_width(165.)
                            .show_percentage(),
                    );
                }
                if ui.button("Stoppen").clicked() {
                    j.pr.stop()
                }
            });
            return;
        }
        if self.replacement.is_some() {
            ui.horizontal(|ui| {
                ui.label(bold("Vorschau ersetzen?", 14.));
                if button(ui, 120., "Behalten", false).clicked() {
                    self.replacement = None
                }
                if button(ui, 142., "Neu einlesen", true).clicked() {
                    if let Some(work) = self.replacement.take() {
                        self.launch(ui.ctx(), work)
                    }
                }
            });
            return;
        }
        if self.discard {
            ui.horizontal(|ui| {
                ui.label(bold("Eingaben verwerfen?", 14.));
                if button(ui, 130., "Weiter prüfen", false).clicked() {
                    self.discard = false
                }
                if button(ui, 115., "Verwerfen", true).clicked() {
                    *close = true
                }
            });
            return;
        }
        let info = if self.note.is_empty() {
            "Die Prüfung verarbeitet ausschließlich lokale Daten."
        } else {
            &self.note
        };
        ui.add(Label::new(txt(info).size(13.).color(if self.bad { RED } else { SUB })).truncate())
            .on_hover_text(info);
        ui.horizontal(|ui| {
            if self.depot.is_some() {
                return;
            }
            if self.review {
                if button(ui, 105., "Zurück", false).clicked() {
                    self.review = false;
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Ok(rec) = self.scene.record() {
                        let action = if p.files.project_path().is_none() {
                            "Projekt speichern …"
                        } else if rec.issue().is_some() {
                            "Ungeprüft ablegen"
                        } else {
                            "Scanstand übernehmen"
                        };
                        if button(ui, 196., action, true).clicked() {
                            if let Some(path) = p.files.project_path() {
                                self.start(
                                    ui.ctx(),
                                    Work::Apply(path.into(), p.book.media.clone(), rec),
                                )
                            } else if p.save("kplan") {
                                self.notify(
                                    false,
                                    "Projekt gesichert. Die Übernahme fügt die Scanbelege hinzu.",
                                )
                            }
                        }
                    }
                });
                return;
            }
            if button(ui, 113., "Zum Aufmaß", false).clicked() {
                if self.dirty {
                    self.discard = true
                } else {
                    *close = true
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.scene.base.is_none() {
                    return;
                }
                if self.scene.other.is_some() && self.scene.fit.is_none() {
                    if button(ui, 130., "Einpassen", true).clicked() {
                        self.start(ui.ctx(), Work::Fit)
                    }
                } else {
                    let ok = self.scene.frame.current(p) && self.dirty;
                    if ui
                        .add_enabled_ui(ok, |ui| button(ui, 154., "Stand prüfen", true))
                        .inner
                        .clicked()
                    {
                        self.review = true;
                        self.notify(
                            false,
                            "Die Originale werden vor dem Speichern erneut geprüft.",
                        )
                    }
                    if button(ui, if w > 650. { 122. } else { 96. }, "Bericht …", false).clicked()
                    {
                        self.save_tables(false)
                    }
                }
            });
        });
    }
}
impl Plan {
    pub(crate) fn stock_check(&mut self, c: &Context, id: u32) {
        let rec = RoomSession::open(c, self, 0, Some(id));
        if let Some(r) = rec {
            *self.scans = Editor {
                open: true,
                saved: self.book.scans.clone(),
                room: Some(r),
                ..Default::default()
            };
        } else {
            self.note("Kein Scanbeleg an diesem Bauteil.", true)
        }
    }
    pub(crate) fn open_scans(&mut self, c: &Context) {
        let mut e = Editor {
            open: true,
            saved: self.book.scans.clone(),
            ..Default::default()
        };
        if let (Some(path), Some(record)) = (self.files.media_origin(), self.book.scans.0.last()) {
            e.start(
                c,
                Work::Reopen(path.into(), self.book.media.clone(), record.clone()),
            )
        }
        *self.scans = e;
    }
    pub(crate) fn scans_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.scans);
        let mut close = e.poll(self, c);
        let mut route = RoomRoute::Stay;
        if !close {
            let modal = crate::bereich::show(c, eframe::egui::Id::new("Scanprüfung"), |ui| {
                let w = crate::bereich::breite(c, 515.);
                let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Scanprüfung"), 212., 212.);
                ui.set_width(w);
                ui.set_max_height(h + 180.);
                if let Some(room) = e.room.as_mut() {
                    route = room.show(ui, w, h, self, &e.scene);
                    return;
                }
                if let Some(viewer) = e.cloud.as_mut() {
                    if viewer.show(ui, w, h, &e.scene, self) {
                        e.cloud = None;
                    } else {
                        // AUF-15
                        if let Some(v) = viewer.take_vorgang() {
                            let r = v.ausfuehren(self);
                            viewer.melden(r);
                        }
                        e.room = viewer.take_room(c, &e.scene);
                    }
                    return;
                }
                ui.add_enabled_ui(
                    e.job.is_none() && !e.discard && e.replacement.is_none(),
                    |ui| {
                        if e.review {
                            if let Ok(rec) = e.scene.record() {
                                e.preview(ui, self, h + 36., &rec)
                            } else {
                                e.review = false
                            }
                        } else {
                            e.heading(ui, self, w);
                            ui.separator();
                            ui.allocate_ui_with_layout(
                                egui::vec2(w, h),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_width(w);
                                    ui.set_max_height(h);
                                    e.content(ui, self, w, h)
                                },
                            );
                        }
                    },
                );
                ui.separator();
                e.footer(ui, self, w, &mut close);
            });
            if modal.should_close() && !close && e.job.is_none() {
                if let Some(room) = e.room.as_mut() {
                    route = room.escape();
                } else if e.cloud.take().is_none()
                    && e.replacement.take().is_none()
                    && e.depot.take().is_none()
                {
                    if e.review {
                        e.review = false
                    } else if e.dirty {
                        e.discard = !e.discard
                    } else {
                        close = true
                    }
                }
            }
        }
        match route {
            RoomRoute::Stay => {}
            RoomRoute::Back => e.room = None,
            RoomRoute::BackTo(id) => {
                self.open_sources(Some(id));
                return;
            }
            RoomRoute::Show(id) => {
                let ix = self.book.level(id);
                if ix == self.book.index() || self.switch_floor(ix) {
                    self.select(Some(id));
                    if self.perspective {
                        self.aim_selection()
                    } else if let Some(i) = crate::app::find(&self.doc, id) {
                        self.fit = false;
                        self.center = (i.a + i.b) * 0.5;
                        self.scale = self.scale.clamp(28., 100.);
                    }
                }
                return;
            }
        }
        if close {
            self.open_survey()
        } else {
            self.scans = e
        }
    }
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> Result<()> {
    if k >= 56 {
        if k == 56 || k == 65 {
            let (d, b) = crate::wohnhaus::project()?;
            p.show_residence(d, b);
            p.perspective = false;
            let scene = befund::apartment(&Progress::default())?;
            let mut room = Some(RoomSession::sample(&scene, p)?);
            if k == 65 {
                room.as_mut().unwrap().screen(&scene, p, k)?;
            }
            *p.scans = Editor {
                open: true,
                scene,
                room,
                dirty: true,
                ..Default::default()
            };
        } else {
            let mut s = std::mem::take(&mut p.scans);
            s.room
                .as_mut()
                .ok_or("Raum fehlt.")?
                .screen(&s.scene, p, k)?;
            p.scans = s;
        }
        return Ok(());
    }
    if k == 33 {
        let scene = befund::example(&Progress::default())?;
        let cloud = Some(wolken::corner_sample(&scene, &Context::default())?);
        *p.scans = Editor {
            open: true,
            scene,
            cloud,
            dirty: true,
            ..Default::default()
        };
        return Ok(());
    }
    if k == 32 {
        p.photos = Default::default();
        let scene = Scene::sample(&Progress::default())?;
        let cloud = Some(wolken::room_sample(&scene, &Context::default())?);
        *p.scans = Editor {
            open: true,
            scene,
            cloud,
            dirty: true,
            ..Default::default()
        };
        return Ok(());
    }
    if k == 24 {
        p.survey_frame = Default::default();
        *p.scans = Editor {
            open: true,
            scene: Scene::sample(&Progress::default())?,
            dirty: true,
            ..Default::default()
        };
    } else if k == 25 {
        p.scans.scene.fit(&Progress::default())?
    } else if k == 26 {
        p.scans.page = Page::Points;
        p.scans.selected = 5;
    } else {
        p.scans.review = true;
    }
    Ok(())
}
