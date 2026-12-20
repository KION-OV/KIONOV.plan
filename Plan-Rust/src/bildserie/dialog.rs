use super::*;
use crate::{
    app::{bold, txt, INK, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::{
    self, vec2, Align, Button, Color32, Context, Label, Layout, RichText, ScrollArea,
    TextureHandle, Ui,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
mod ansicht;
mod karte;
use super::oberflaeche::Surface;
use aufmasskern::dichte::Settings;
mod massstab;
mod raumtiefe;

#[derive(Default, Copy, Clone, PartialEq)]
enum Page {
    #[default]
    Compare,
    Choose,
    Setup,
    Depth,
    Measures,
    Dense,
    Archive,
    Inputs,
    Depot,
}
enum Work {
    Example,
    File(Vec<Input>, Clip),
    Change(Batch, BTreeSet<usize>),
    Geometry(Batch),
    Adjust(Batch, bool),
    Track(Batch, bool),
    Dense(Batch, Settings, bool, Option<Arc<Surface>>),
    Reopen(PathBuf, Library, Arc<Selection>),
    Apply(PathBuf, Library, Batch),
}
enum Outcome {
    Preview(Batch, bool),
    Adjusted(Batch),
    Dense(Arc<Surface>),
    Commit(Prepared, Selection),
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
    saved: History,
    batch: Option<Batch>,
    clip: Clip,
    page: Page,
    left: usize,
    point: Option<usize>,
    space: raumtiefe::Space,
    station: massstab::Station,
    heat: karte::Heat,
    texture: std::collections::BTreeMap<usize, TextureHandle>,
    active: usize,
    rejected: BTreeSet<usize>,
    depot: BTreeSet<usize>,
    job: Option<Job>,
    replacement: Option<Work>,
    note: String,
    bad: bool,
    dirty: bool,
    review: bool,
    discard: bool,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open
            && (self.job.is_some()
                || self.dirty
                || self.replacement.is_some()
                || self.needs_check())
    }
    fn needs_check(&self) -> bool {
        self.batch.as_ref().is_some_and(|b| {
            b.choice
                .frames
                .iter()
                .enumerate()
                .any(|(i, f)| self.rejected.contains(&i) != (f.reason == Some(Rejected::Manual)))
        })
    }
    #[cfg(test)]
    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
    }
    #[cfg(test)]
    pub(crate) fn inside(&self) -> Option<usize> {
        self.heat.data.as_ref().map(|d| d.record.interior)
    }
    #[cfg(test)]
    pub(crate) fn state(&self) -> String {
        self.note.clone()
    }
    fn notify(&mut self, bad: bool, s: impl Into<String>) {
        self.bad = bad;
        self.note = s.into()
    }
    fn start(&mut self, c: &Context, w: Work) {
        if self.job.is_some() {
            return;
        }
        if self.pending() && matches!(w, Work::Example | Work::File(..) | Work::Reopen(..)) {
            self.replacement = Some(w);
            return;
        }
        self.launch(c, w)
    }
    fn launch(&mut self, c: &Context, w: Work) {
        let message = match &w {
            Work::Example => "Beispiel abgleichen",
            Work::File(..) => "Bilder auswerten",
            Work::Change(..) => "Abgleich erneuern",
            Work::Geometry(..) => "Kamerabahn berechnen",
            Work::Dense(_, _, false, _) => "Tiefen berechnen",
            Work::Dense(_, _, true, _) => "Tiefen und Gegenprobe",
            Work::Adjust(_, false) => "Kameras und Punkte ausgleichen",
            Work::Adjust(_, true) => "Ausgangslage wiederherstellen",
            Work::Track(_, false) => "Bildspuren verfeinern",
            Work::Track(_, true) => "Frühere Bildpunkte wiederherstellen",
            Work::Reopen(..) => "Belege überprüfen",
            Work::Apply(..) => "Belege übernehmen",
        };
        let pr = Progress::default();
        let p = pr.clone();
        let (sender, receive) = mpsc::channel();
        let ctx = c.clone();
        let result = std::thread::Builder::new()
            .name("Plan · Bildserie".into())
            .spawn(move || {
                let task = move || -> Result<Outcome> {
                    let mut b = match w {
                        Work::Example => Batch::demo(&p)?,
                        Work::File(files, clip) => Batch::make(files, clip, false, &p)?,
                        Work::Dense(b, settings, verify, previous) => {
                            return Ok(Outcome::Dense(b.surface(
                                settings,
                                verify,
                                previous.as_deref(),
                                &p,
                            )?))
                        }
                        Work::Track(mut b, undo) => {
                            b.track(undo, &p)?;
                            return Ok(Outcome::Adjusted(b));
                        }
                        Work::Adjust(mut b, undo) => {
                            b.choice.revise(undo, &p)?;
                            return Ok(Outcome::Adjusted(b));
                        }
                        Work::Geometry(mut b) => {
                            b.choice.depth = Some(b.choice.compute(&p)?);
                            b
                        }
                        Work::Change(mut b, excluded) => {
                            b.connect(&excluded, &p)?;
                            b
                        }
                        Work::Reopen(path, library, item) => {
                            return Ok(Outcome::Preview(
                                Batch::reopen(&path, &library, &item, &p)?,
                                false,
                            ))
                        }
                        Work::Apply(path, library, b) => {
                            let prep =
                                lokal::prepare(&path, &library, &b.originals, "Bildfolge", &p)?;
                            return Ok(Outcome::Commit(prep, b.choice));
                        }
                    };
                    b.choice.links.shrink_to_fit();
                    Ok(Outcome::Preview(b, true))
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
        self.note.clear();
        c.request_repaint_after(Duration::from_millis(45));
    }
    fn set(&mut self, b: Batch, dirty: bool) {
        self.texture.clear();
        self.heat = karte::Heat::initial(&b.choice);
        self.point = None;
        self.left = 0;
        self.active = 0;
        self.depot.clear();
        self.clip = b.choice.clip.unwrap_or_default();
        self.rejected = b
            .choice
            .frames
            .iter()
            .enumerate()
            .filter_map(|(i, o)| (o.reason == Some(Rejected::Manual)).then_some(i))
            .collect();
        self.dirty = dirty;
        self.space = b
            .choice
            .depth
            .as_ref()
            .map(|r| raumtiefe::Space::from(&r.model))
            .unwrap_or_default();
        self.station = b
            .choice
            .depth
            .as_ref()
            .map(|r| massstab::Station::initial(&b.choice, r, &self.space))
            .unwrap_or_default();
        self.page = if b.choice.depth.is_some() {
            Page::Depth
        } else if b.choice.links.is_empty() {
            Page::Choose
        } else {
            Page::Compare
        };
        if b.choice.links.is_empty() {
            self.notify(
                true,
                "Keine verbundenen Ansichten. Belichtung, Bildfolge und Überlappung prüfen.",
            )
        } else if b.choice.more {
            self.notify(false,"Die ersten 60 Bilder im gewählten Zeitabschnitt sind sichtbar. Für den nächsten Abschnitt die Startzeit ändern.")
        } else {
            self.notify(false,if b.choice.depth.is_some(){"Mit „Zum Bildpaar“ die Zuordnung prüfen und bei Bedarf korrigieren."}else if b.choice.lens.is_none(){"Zuordnung in Bildpunkten. Für die spätere Rekonstruktion das Kameraprofil prüfen."}else{"Die Bildbewegung bestätigt noch keinen räumlichen Maßstab."})
        }
        self.batch = Some(b)
    }
    fn poll(&mut self, p: &mut Plan, c: &Context) -> bool {
        let Some(j) = self.job.as_ref() else {
            return false;
        };
        let result = match j.receive.try_recv() {
            Ok(v) => j.pr.check().and(v),
            Err(mpsc::TryRecvError::Disconnected) => Err("Bildprüfung unterbrochen.".into()),
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(60));
                return false;
            }
        };
        self.job = None;
        match result {
            Ok(Outcome::Preview(s, dirty)) => self.set(s, dirty),
            Ok(Outcome::Dense(d)) => {
                let result = self
                    .batch
                    .as_mut()
                    .ok_or_else(|| "Keine Bildfolge geöffnet.".to_owned())
                    .and_then(|b| b.attach(&d));
                match result {
                    Ok(changed) => {
                        self.dirty |= changed;
                        self.page = Page::Dense;
                        self.heat.install(d);
                        self.notify(false,if changed{"Tiefen sind abgeleitet. Unabhängige Kontrollmaße bleiben erforderlich."}else{"Bilder, Kameras und Tiefen stimmen mit dem gespeicherten Stand überein."});
                    }
                    Err(e) => self.notify(true, e),
                }
            }
            Ok(Outcome::Adjusted(s)) => {
                self.set(s, true);
                self.page = Page::Measures;
                self.notify(
                    false,
                    "Bildabweichungen, Maßbelege und offene Kontrollen vor der Übernahme prüfen.",
                );
            }
            Ok(Outcome::Commit(prep, s)) => match p.commit_images(&self.saved, s, prep) {
                Ok(()) => {
                    p.note(
                        "Bildfolge übernommen. Zum dauerhaften Sichern das Projekt speichern.",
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
    fn inputs(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        ScrollArea::vertical().max_height(h).show(ui,|ui|{
            ui.add_space(6.);
            ui.label(bold("Den gleichen Bereich aus mehreren Richtungen aufnehmen",17.));
            ui.label(txt("Wähle zwei bis 60 Fotos in Aufnahmereihenfolge oder einen Abschnitt aus einem Video. Der Abgleich erfolgt lokal.").color(SUB));
            ui.add_space(10.);
            ui.horizontal_wrapped(|ui|{
                if button(ui,172.,"Fotos oder Video …",true).clicked(){
                    if let Some(paths)=rfd::FileDialog::new().add_filter("Fotos und Videos",EXTS).pick_files(){
                        match paths.into_iter().map(Input::file).collect::<Result<Vec<_>>>(){
                            Ok(v)=>self.start(ui.ctx(),Work::File(v,self.clip)),Err(e)=>self.notify(true,e)
                        }
                    }
                }
                if ui.add_enabled(!p.book.media.is_empty()&&p.files.media_origin().is_some(),Button::new("Im Projekt wählen")).clicked(){self.page=Page::Depot}
            });
            ui.add_space(12.);
            ui.label(bold("Videoausschnitt",14.));
            ui.horizontal_wrapped(|ui|{
                ui.label("Ab");ui.add(egui::DragValue::new(&mut self.clip.start).speed(1.).suffix(" s").range(0..=86400));
                egui::ComboBox::from_id_salt("Bildrate").width(120.).selected_text(format!("{} Bilder/s",self.clip.fps)).show_ui(ui,|ui|{
                    for f in [1,2,5,10]{ui.selectable_value(&mut self.clip.fps,f,format!("{f} Bilder/s"));}
                });
                ui.label(txt(format!("max. {} s · bis zu 60 Bilder",60/self.clip.fps)).size(13.));
            });
            ui.label(txt("MP4 und MOV benötigen einen lokalen FFmpeg-Decoder. Keine Tonspur wird verarbeitet.").size(12.).color(SUB));
            ui.add_space(8.);
            ui.separator();ui.add_space(8.);
            ui.label(bold("Fassade mit Hauseingang",16.));
            ui.label(txt("Sechs Blickrichtungen, wiederkehrende Fenster, zwei Wiederholungen und ein unscharfes Bild."));
            ui.add_space(6.);
            if button(ui,167.,"Bildbeispiel laden",false).clicked(){self.start(ui.ctx(),Work::Example)}
        });
    }
    fn depot_view(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        let Some(path) = p.files.media_origin() else {
            self.page = Page::Inputs;
            return;
        };
        let list = Input::available(path, &p.book.media, EXTS);
        ui.horizontal(|ui| {
            if ui.button("Zur Dateiauswahl").clicked() {
                self.page = Page::Inputs
            }
            if ui
                .add_enabled(!self.depot.is_empty(), Button::new("Auswahl einlesen"))
                .clicked()
            {
                let files = self
                    .depot
                    .iter()
                    .filter_map(|i| list.get(*i).map(|p| p.1.clone()))
                    .collect();
                self.start(ui.ctx(), Work::File(files, self.clip));
            }
        });
        if list.is_empty() {
            ui.label(txt(
                "Im Projekt sind keine passenden Bilder oder Filme vorhanden.",
            ));
        }
        ScrollArea::vertical()
            .id_salt("Projektfotos")
            .max_height(h - 44.)
            .show(ui, |ui| {
                for (i, (place, f)) in list.iter().enumerate() {
                    let mut on = self.depot.contains(&i);
                    if ui
                        .checkbox(&mut on, format!("{} · {}", f.name, place))
                        .changed()
                    {
                        if on {
                            self.depot.insert(i);
                        } else {
                            self.depot.remove(&i);
                        }
                    }
                }
            });
    }
    fn archive(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        let Some(file) = p.files.media_origin() else {
            return;
        };
        let mut open = None;
        ScrollArea::vertical().max_height(h).show(ui, |ui| {
            for (i, s) in self.saved.0.iter().enumerate().rev() {
                let name = lokal::find(&p.book.media, &s.frames[0].file)
                    .map(|f| f.name.clone())
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    if ui.button("Öffnen").clicked() {
                        open = Some(s.clone())
                    }
                    ui.label(bold(
                        format!(
                            "{} · {} · {} Bilder · {} Zuordnungen",
                            i + 1,
                            name,
                            s.indices().len(),
                            s.active()
                        ),
                        14.,
                    ));
                });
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
    fn setup(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        let Some(b) = self.batch.as_mut() else { return };
        let s = &mut b.choice;
        ScrollArea::vertical().max_height(h).show(ui,|ui|{
            ui.label(bold("Optik und Auflösung",17.));
            ui.label(txt(s.profile.as_deref().unwrap_or("Kein Kameraprofil zugeordnet.")));
            for i in s.indices().into_iter().take(1){
                let [x,y]=s.frames[i].original;
                let [w,h]=s.frames[i].quality.size;
                ui.label(txt(format!("Erste Ansicht · {x} × {y} px   Abgleich · {w} × {h} px")).color(SUB));
            }
            ui.add_space(8.);
            if s.example{ui.label(txt("Das Profil mit 700 px Brennweite gehört ausschließlich zu diesem Beispiel."));return}
            if let Some(profile)=p.book.cameras.current(){
                ui.label(bold(format!("Aktives Profil · {}",profile.label),14.));
                let check=s.indices().iter().try_for_each(|&i|profile.usable(s.frames[i].original).map(|_|()));
                if let Err(e)=check{ui.colored_label(RED,e);}
                else if !s.links.is_empty()&&ui.button("Diesem Bildsatz zuweisen").clicked(){
                    self.heat=Default::default();s.depth=None;s.lens=Some(profile.lens);s.profile=Some(profile.label.clone());self.dirty=true;self.note.clear()
                }
            }else{ui.label(txt("Unter Aufmaß → Kameraprofil die Optik kalibrieren. Die Bildpaare können auch ohne bekanntes Profil verglichen werden."));}
            if s.lens.is_some()&&ui.button("Zuordnung lösen").clicked(){self.heat=Default::default();s.depth=None;s.lens=None;s.profile=None;self.dirty=true;}
            ui.add_space(12.);
            ui.label(txt("Nur Bilder desselben Objektivs, derselben Auflösung und desselben Zooms kombinieren. Stabilisierung und Beschnitt können die Optik verändern. Ein Kontrollmaß bleibt erforderlich.").color(SUB));
        });
    }
}
impl Editor {
    fn work(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32) {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Bildfolge", 20.));
            if self.batch.is_some() {
                ui.selectable_value(&mut self.page, Page::Compare, "Vergleich");
                if ui
                    .selectable_label(
                        matches!(self.page, Page::Depth | Page::Measures | Page::Dense),
                        "Raumtiefe",
                    )
                    .clicked()
                {
                    self.page = Page::Depth
                }
                ui.selectable_value(&mut self.page, Page::Choose, "Bilder");
                ui.selectable_value(&mut self.page, Page::Setup, "Optik");
                ui.selectable_value(&mut self.page, Page::Inputs, "Neu");
            }
            if !self.saved.is_empty() {
                ui.selectable_value(&mut self.page, Page::Archive, "Gespeichert");
            }
        });
        ui.separator();
        ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            ui.set_max_height(h);
            match self.page {
                Page::Inputs => self.inputs(ui, p, h),
                Page::Compare => self.compare_view(ui, w, h),
                Page::Choose => self.choose_view(ui, w, h),
                Page::Setup => self.setup(ui, p, h),
                Page::Depth => self.space_view(ui, w, h),
                Page::Dense => self.heat_view(ui, w, h),
                Page::Measures => self.measures(ui, w, h),
                Page::Archive => self.archive(ui, p, h),
                Page::Depot => self.depot_view(ui, p, h),
            }
        });
    }
    fn preview(&self, ui: &mut Ui, p: &Plan, h: f32) {
        let Some(b) = self.batch.as_ref() else { return };
        let s = &b.choice;
        let old = self.saved.0.iter().find(|x| {
            x.clip == s.clip
                && x.frames
                    .iter()
                    .map(|o| &o.file)
                    .eq(s.frames.iter().map(|o| &o.file))
        });
        ScrollArea::vertical().max_height(h).show(ui,|ui|{
            ui.label(bold("Bildfolge prüfen",20.));
            ui.label(txt(if old.is_some(){"Dieselbe Bildfolge wird mit den folgenden Zuordnungen aktualisiert."}else{"Eine neue Bildfolge wird mit dem Projekt verknüpft."}));
            let used=s.indices().len();
            let removed=s.links.iter().map(|l|l.removed.len()).sum::<usize>();
            ui.add_space(10.);
            let transitions=if s.links.len()==1{"1 Übergang".to_owned()}else{format!("{} Übergänge",s.links.len())};
            ui.label(bold(format!("{used} von {} Bildern · {transitions} · {} Punktpaare",s.frames.len(),s.active()),16.));
            if let Some(old)=old{ui.label(txt(format!("Bisher {} Bilder und {} Punktpaare",old.indices().len(),old.active())).color(SUB));}
            if let Some(r)=&s.depth{
                let m=&r.model;
                let good=self.space.flags.iter().filter(|v|v.good()).count();
                ui.label(bold(format!("Raumtiefe   {} Kameras · {} Punkte · {} ohne Warnung",m.poses.len(),m.points.len(),good),14.).color(TEAL));
                ui.label(txt(format!("{} Punkte mit Prüfhinweis · RMS {} px · Bezug {} …",m.points.len()-good,format!("{:.3}",m.rms()).replace('.',","),&r.source[..12])).size(13.));
                if let Some(log)=&r.adjustment{
                    ui.label(txt(format!("Ausgleich {} → {} px · {} Schritte{}",format!("{:.3}",log.rms[0]).replace('.',","),format!("{:.3}",m.rms()).replace('.',","),log.rms.len()-1,if log.stabilized{" · Tiefe stabilisiert"}else{""})).size(13.));
                }
                if let Some(t)=&r.tracking{ui.label(txt(format!("{} Bildorte an {} Punkten verfeinert",t.changes.len(),t.count())).size(13.));}
                self.station.comparison(ui);
                self.station.summary(ui);
                if let Some(record)=&r.surface{ui.label(bold(record.label(s),13.).color(TEAL));ui.label(txt("Raster, Ergebnisprüfsumme und Kamerabezug werden gesichert. Die Karte lässt sich aus den Originalen nachrechnen.").size(12.).color(SUB));}
                for (line,row) in r.measures.iter().zip(&self.station.results.rows){
                    let err=row.error.map(|n|format!(" · {n:+.1} mm").replace('.',",")).unwrap_or_default();
                    ui.label(txt(format!("{} · {}–{} · {} mm · {}{} · {}",line.purpose.label(),line.ends[0],line.ends[1],line.mm.to_string().replace('.',","),row.status,err,line.evidence)).color(if row.warning{RED}else{SUB}).size(13.));
                    if let Some(reason)=&row.sight{ui.label(txt(format!("{reason} · Endpunkte vor Ort prüfen.")).color(RED).size(12.));}
                }
            }
            if let Some(old)=old.and_then(|x|x.depth.as_ref()){
                let warning=if s.depth.is_none(){"Die bisherige Raumtiefe entfällt."}else{"Der bisherige Raumstand wird ersetzt."};
                if old.surface.is_some()&&old.surface.as_ref()!=s.depth.as_ref().and_then(|r|r.surface.as_ref()){ui.colored_label(RED,"Die bisherige Tiefenkarte wird ersetzt oder entfällt.");}
                for item in &old.measures{
                    if !s.depth.as_ref().is_some_and(|r|r.measures.contains(item)){
                        ui.label(txt(format!("Entfällt im Feldbuch · {} · {}–{} · {} mm",item.evidence,item.ends[0],item.ends[1],item.mm)).color(RED).size(13.));
                    }
                }
                ui.label(txt(format!("{warning} Bisher {} Kameras und {} Punkte.",old.model.poses.len(),old.model.points.len())).color(RED));
            }
            let dropped=if removed==1{"Ein Punktpaar manuell verworfen".to_owned()}else if removed==0{"Kein Punktpaar manuell verworfen".to_owned()}else{format!("{removed} Punktpaare manuell verworfen")};
            ui.label(txt(format!("{dropped}. Kameraprofil · {}",s.profile.as_deref().unwrap_or("offen"))));
            if s.more{ui.colored_label(RED,"Der Ausschnitt umfasst nur die ersten 60 Bilder ab der gewählten Startzeit.");}
            for (i,f)in s.frames.iter().enumerate(){
                if let Some(q)=f.reason{
                    let tag=f.time_ms.map(|n|format!("{:.1} s",n as f64/1000.)).unwrap_or_else(||b.originals[i].capture.name.clone());
                    ui.label(txt(format!("{:02} · {tag} · {}",i+1,q.label())).size(12.).color(SUB));
                }
            }
            for l in &s.links{
                let comment=if !l.removed.is_empty(){format!(" · verworfene Nr. {}{}",l.removed.iter().take(12).map(|i|(i+1).to_string()).collect::<Vec<_>>().join(", "),if l.removed.len()>12{" …"}else{""})}else{String::new()};
                ui.label(txt(format!("Bild {} → {}    {} aktive Paare{comment}",l.left+1,l.right+1,l.active())).size(13.));
            }
            let mut seen=BTreeSet::new();
            let bytes:u64=b.originals.iter().filter(|x|lokal::find(&p.book.media,&x.hash).is_none()&&seen.insert(&x.hash)).map(|x|x.capture.bytes).sum();
            ui.add_space(8.);
            ui.label(txt(format!("{} MiB neue Originaldateien im lokalen Datenordner. Die Originale umfassen auch ausgelassene Bilder und bei Video die gesamte Datei. Keine Änderung der Bauteile.",format!("{:.2}",bytes as f64/1048576.).replace('.',","))).color(SUB));
        });
    }
    fn foot(&mut self, ui: &mut Ui, p: &mut Plan, close: &mut bool) {
        if let Some(j) = self.job.as_ref() {
            let (n, d) = j.pr.counts();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(bold(j.message, 14.));
                if d > 0 {
                    ui.add(
                        egui::ProgressBar::new((n as f64 / d as f64).clamp(0., 1.) as f32)
                            .desired_width(140.)
                            .show_percentage(),
                    );
                }
                if ui.button("Stoppen").clicked() {
                    j.pr.stop()
                }
            });
            return;
        }
        if self.discard || self.replacement.is_some() {
            ui.horizontal(|ui| {
                ui.label(bold("Bildauswahl verwerfen?", 14.));
                if button(ui, 127., "Weiter prüfen", false).clicked() {
                    self.discard = false;
                    self.replacement = None;
                }
                if button(ui, 112., "Verwerfen", true).clicked() {
                    if let Some(w) = self.replacement.take() {
                        self.launch(ui.ctx(), w)
                    } else {
                        *close = true
                    }
                }
            });
            return;
        }
        let info = if self.note.is_empty() {
            "Originale und Bildpunkte bleiben lokal."
        } else {
            &self.note
        };
        ui.add(Label::new(txt(info).size(13.).color(if self.bad { RED } else { SUB })).truncate())
            .on_hover_text(info);
        ui.horizontal(|ui| {
            if self.review {
                if button(ui, 104., "Zur Auswahl", false).clicked() {
                    self.review = false;
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let action = if p.files.project_path().is_none() {
                        "Projekt speichern …"
                    } else {
                        "Bildfolge übernehmen"
                    };
                    if button(ui, 196., action, true).clicked() {
                        if let Some(path) = p.files.project_path() {
                            if let Some(b) = &self.batch {
                                self.start(
                                    ui.ctx(),
                                    Work::Apply(path.into(), p.book.media.clone(), b.clone()),
                                )
                            }
                        } else if p.save("kplan") {
                            self.notify(
                                false,
                                "Projekt gesichert. Jetzt kann die Bildfolge übernommen werden.",
                            )
                        }
                    }
                });
                return;
            }
            if button(ui, 112., "Zum Aufmaß", false).clicked() {
                if self.pending() {
                    self.discard = true
                } else {
                    *close = true
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let Some(b) = &self.batch else { return };
                if self.needs_check() {
                    if button(ui, 156., "Neu abgleichen", true).clicked() {
                        let w = Work::Change(b.clone(), self.rejected.clone());
                        self.launch(ui.ctx(), w)
                    }
                    if button(ui, 123., "Zurücksetzen", false).clicked() {
                        self.rejected = self
                            .batch
                            .as_ref()
                            .unwrap()
                            .choice
                            .frames
                            .iter()
                            .enumerate()
                            .filter_map(|(i, f)| (f.reason == Some(Rejected::Manual)).then_some(i))
                            .collect();
                        self.note.clear();
                    }
                } else if !b.choice.links.is_empty() {
                    let state = b.choice.validate(None);
                    if let Err(e) = &state {
                        self.note = e.clone();
                        self.bad = true
                    }
                    if ui
                        .add_enabled_ui(self.dirty && state.is_ok(), |ui| {
                            button(ui, 159., "Auswahl prüfen", true)
                        })
                        .inner
                        .clicked()
                    {
                        self.review = true;
                        self.notify(
                            false,
                            "Vor der Übernahme werden die Prüfsummen erneut verglichen.",
                        );
                        return;
                    }
                    if ui
                        .add_enabled_ui(state.is_ok(), |ui| button(ui, 111., "Bericht …", false))
                        .inner
                        .clicked()
                    {
                        let Some(dir) = rfd::FileDialog::new()
                            .set_title("Zielordner für die Bildprüfung")
                            .pick_folder()
                        else {
                            return;
                        };
                        let files = self
                            .batch
                            .as_ref()
                            .unwrap()
                            .files_with_map(self.heat.data.as_deref());
                        match files.and_then(|files| {
                            crate::ausgabe::save_folder(&dir, "Bildabgleich", files)
                        }) {
                            Ok(_) => self.notify(
                                false,
                                "Bilderliste, Zuordnungen und Bildfolge gespeichert.",
                            ),
                            Err(e) => self.notify(true, e),
                        }
                    }
                }
            });
        });
    }
}
impl Plan {
    pub(crate) fn open_images(&mut self, c: &Context) {
        let mut e = Editor {
            open: true,
            page: Page::Inputs,
            saved: self.book.images.clone(),
            ..Default::default()
        };
        if let (Some(path), Some(record)) = (self.files.media_origin(), self.book.images.0.last()) {
            e.start(
                c,
                Work::Reopen(path.into(), self.book.media.clone(), record.clone()),
            )
        }
        self.photos = e;
    }
    pub(crate) fn images_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.photos);
        let mut close = e.poll(self, c);
        if !close {
            let modal = crate::bereich::show(c, eframe::egui::Id::new("Bilder auf der Baustelle"), |ui| {
                let w = crate::bereich::breite(c, 530.);
                let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Bilder auf der Baustelle"), 212., 225.);
                ui.set_width(w);
                ui.set_max_height(h + 180.);
                ui.add_enabled_ui(
                    e.job.is_none() && !e.discard && e.replacement.is_none(),
                    |ui| {
                        if e.review {
                            e.preview(ui, self, h + 36.)
                        } else {
                            e.work(ui, self, w, h)
                        }
                    },
                );
                ui.separator();
                e.foot(ui, self, &mut close);
            });
            if modal.should_close() && !close && e.job.is_none() {
                if e.replacement.take().is_none() {
                    if e.review {
                        e.review = false
                    } else if e.page == Page::Depot {
                        e.page = Page::Inputs
                    } else if e.pending() {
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
            self.photos = e
        }
    }
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> Result<()> {
    if k == 40 {
        p.types = Default::default();
        p.photos = Editor {
            open: true,
            ..Default::default()
        };
        let pr = Progress::default();
        let mut b = Batch::demo(&pr)?;
        b.choice.depth = Some(b.choice.compute(&pr)?);
        b.track(false, &pr)?;
        b.choice.revise(false, &pr)?;
        let r = b.choice.depth.as_mut().unwrap();
        let demo = super::massstab::demo(r)?;
        r.replace(&r.model.visibility(), demo)?;
        let v = b.surface(Settings { pivot: 2, step: 4 }, true, None, &pr)?;
        b.attach(&v)?;
        p.photos.set(b, true);
        p.photos.heat.install(v);
        p.photos.page = Page::Dense;
        p.photos.notify(
            false,
            "Tiefen sind abgeleitet. Unabhängige Kontrollmaße bleiben erforderlich.",
        );
    } else if k == 41 {
        p.photos.heat.show_neighbor();
    } else if k == 34 {
        p.scans = Default::default();
        p.photos = Editor {
            open: true,
            ..Default::default()
        };
        let mut b = Batch::demo(&Progress::default())?;
        b.choice.depth = Some(b.choice.compute(&Progress::default())?);
        p.photos.set(b, true);
    } else if k == 36 {
        p.photos.review = false;
        let mut b = p.photos.batch.clone().ok_or("Bildfolge fehlt.")?;
        b.track(false, &Progress::default())?;
        b.choice.revise(false, &Progress::default())?;
        let r = b.choice.depth.as_mut().unwrap();
        let demo = super::massstab::demo(r)?;
        r.replace(&r.model.visibility(), demo)?;
        p.photos.set(b, true);
        p.photos.page = Page::Measures;
        p.photos.notify(
            false,
            "Bildabweichungen, Maßbelege und offene Kontrollen vor der Übernahme prüfen.",
        );
    } else if k == 37 {
        p.photos.review = true;
    } else if k == 35 {
        p.photos.review = true;
    } else if k == 28 {
        p.scans = Default::default();
        p.photos = Editor {
            open: true,
            page: Page::Inputs,
            ..Default::default()
        };
    } else if k == 29 {
        p.photos.set(Batch::demo(&Progress::default())?, true);
        p.photos.left = 2;
    } else if k == 30 {
        p.photos.page = Page::Choose;
        p.photos.active = 3;
    } else if k == 31 {
        p.photos.review = true;
        if let Some(b) = p.photos.batch.as_mut() {
            b.choice.links[0].removed.insert(2);
        }
    }
    Ok(())
}
