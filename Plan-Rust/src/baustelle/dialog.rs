use super::*;
const OCHRE: Color32 = Color32::from_rgb(157, 77, 16);
const CLOUD: Color32 = Color32::from_rgb(255, 244, 227);
fn note(ui: &mut Ui, msg: &str, warning: bool) {
    Frame::new()
        .fill(if warning { CLOUD } else { crate::app::SOFT })
        .corner_radius(9)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold(msg, 13.).color(if warning { OCHRE } else { TEAL }));
        });
}
fn plans(ui: &mut Ui, index: &Index, page: Option<&str>) {
    ui.label(bold(
        format!("Ausgabe {:02}   ·   {}", index.number, index.date),
        17.,
    ));
    ui.label(txt(format!("{}    ·    {}", index.code, index.label)));
    ui.add_space(10.);
    ui.label(bold("Planindex", 14.));
    for (i, p) in index.pages.iter().enumerate() {
        let selected = page == Some(p.nr.as_str());
        Frame::new()
            .fill(if selected { crate::app::SOFT } else { PAPER })
            .corner_radius(9)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add_sized(
                        vec2(48., 20.),
                        Label::new(bold(&p.nr, 13.).color(TEAL)).truncate(),
                    )
                    .on_hover_text(&p.nr);
                    let label = Label::new(txt(&p.name).color(INK)).truncate();
                    ui.add_sized(vec2((ui.available_width() - 58.).max(40.), 20.), label)
                        .on_hover_text(format!("PDF-Seite {} · {}", i + 1, p.name));
                    ui.add(Label::new(bold(&p.index, 14.)).truncate())
                        .on_hover_text(&p.index);
                });
            });
    }
    ui.add_space(8.);
    ui.label(txt(format!(
        "{} offene Prüfpunkte im Ausgabestand",
        index.points.len()
    )));
    ui.label(txt(format!("PDF    {}…", &index.pdf[..16])))
        .on_hover_text(&index.pdf);
    ui.label(txt(format!("Manifest    {}…", &index.manifest[..16])))
        .on_hover_text(&index.manifest);
}
fn details(ui: &mut Ui, index: &Index, point: &Point) {
    let label = if point.key.starts_with("BCF/") {
        "BCF"
    } else {
        "Projektziel"
    };
    ui.label(
        txt(format!(
            "{label}    ·    {}",
            point.page.as_deref().unwrap_or("Blattbezug offen")
        ))
        .color(TEAL),
    );
    ui.label(bold(&point.title, 16.));
    if !point.note.is_empty() {
        ui.label(txt(&point.note).color(INK));
    }
    if point.objects.is_empty() {
        ui.label(txt("Kein Bauteilbezug angegeben.").color(OCHRE));
    }
    for id in &point.objects {
        ui.label(txt(format!("Bauteil    {id}")));
    }
    ui.label(txt(format!("Prüfpunkt    {}", point.key)));
    if index.bcf.is_some() && label == "BCF" {
        ui.label(txt("Im Paket unter Pruefpunkte.bcfzip"));
    }
}
fn entry(ui: &mut Ui, r: &Reply, idx: &Index, current: Option<&Index>, stale: Option<&str>) {
    let reference = format!(
        "Ausgabe {:02}  ·  {}  ·  Index {}",
        r.number, r.page, r.index
    );
    if let Some(reason) = stale {
        let now = current
            .and_then(|i| {
                i.pages
                    .iter()
                    .find(|p| p.nr == r.page)
                    .map(|p| format!("Ausgabe {:02}  ·  {}  ·  Index {}", i.number, p.nr, p.index))
            })
            .unwrap_or_else(|| "Aktuellen Planstand prüfen".into());
        note(
            ui,
            &format!("{reason}\nRückmeldung    {reference}\nAktuell                {now}"),
            true,
        );
    } else {
        note(ui, &format!("Zuordnung geprüft    ·    {reference}"), false)
    }
    ui.add_space(6.);
    ui.label(
        txt(format!(
            "{}    ·    {}    ·    {}",
            r.category.title(),
            r.date,
            r.author
        ))
        .color(TEAL),
    );
    ui.label(bold(&r.title, 19.));
    ui.label(txt(&r.place));
    ui.label(&r.text);
    if !r.owner.is_empty() || !r.due.is_empty() {
        ui.label(txt(format!(
            "Zuständig    {}       Frist    {}",
            if r.owner.is_empty() {
                "offen"
            } else {
                &r.owner
            },
            if r.due.is_empty() { "offen" } else { &r.due }
        )));
    }
    if let Some(p) = idx.points.iter().find(|p| Some(&p.key) == r.point.as_ref()) {
        ui.separator();
        ui.label(txt("Bezug im ursprünglichen Ausgabestand"));
        ui.label(bold(&p.title, 14.));
        if let Some(id) = &r.object {
            ui.label(txt(format!("Bauteil    {id}")));
        }
        ui.label(txt(&p.key)).on_hover_text(&p.note);
    }
    ui.collapsing("Prüfsummen und Rückmeldungskennung", |ui| {
        ui.label(txt(&r.id));
        ui.label(txt(&r.package));
        ui.label(txt(&r.manifest));
        ui.label(txt(&r.pdf));
    });
}
enum Action {
    None,
    Module(fachmodule::Command),
    OpenBook,
    Prepare,
    Save,
    Read,
    Admit,
    Cancel,
    Close,
}
impl Editor {
    fn present(&mut self, ui: &mut Ui, d: &Doc, b: &Book, w: f32, h: f32) -> Action {
        let mut action = Action::None;
        let register = &b.field;
        let current = self
            .prepared
            .as_ref()
            .map(|p| &p.index)
            .or_else(|| register.deliveries.last());
        ui.horizontal(|ui| {
            ui.label(crate::bereich::titel(ui.ctx(), "Baustelle"));
            ui.separator();
            ui.selectable_value(&mut self.tab, 0, "Übergabepaket");
            ui.selectable_value(
                &mut self.tab,
                1,
                if self.incoming.is_some() {
                    "Eingang  ·  1"
                } else {
                    "Eingang"
                },
            );
            ui.selectable_value(
                &mut self.tab,
                2,
                format!("Journal  ·  {}", register.replies.len()),
            );
            ui.selectable_value(&mut self.tab, 3, "Fachmodule");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(txt(format!("{}    ·    lokal", b.meta.code)));
            });
        });
        ui.separator();
        if self.tab == 3 && !self.confirm_close {
            let command = self.module.show(ui, d, b, h);
            if !self.error.is_empty() {
                ui.label(txt(&self.error).color(RED));
            } else {
                ui.label(txt(&self.message).color(SUB));
            }
            if ui.button("Schließen").clicked() {
                return Action::Close;
            }
            return command.map(Action::Module).unwrap_or(Action::None);
        }
        let sidebar = (w * 0.36).clamp(290., 412.);
        ui.horizontal(|ui|{
            ui.allocate_ui_with_layout(vec2(sidebar,h),Layout::top_down(Align::Min),|ui|{
                ScrollArea::vertical().id_salt("bau.links").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                    if self.tab==2{
                        ui.label(bold("Erfasste Rückmeldungen",15.));
                        if register.replies.is_empty(){ui.label(txt("Noch keine Einträge."));}
                        for (i,r) in register.replies.iter().enumerate().rev(){
                            let title=format!("{} · {} / {}   ·   {}\n{}",r.category.title(),r.page,r.index,r.date,r.title);
                            ui.selectable_value(&mut self.selected,i,title);
                            ui.separator();
                        }
                    }else if let Some(index)=current{
                        let page=self.incoming.as_ref().filter(|_|self.tab==1).map(|r|r.page.as_str());
                        plans(ui,index,page);
                        if let Some(reason)=index.stale(d,b){note(ui,reason,true)}
                    }else{
                        ui.label(bold("Ausgabestand",16.));
                        if let Some((n,date,sha))=b.sheets.site_last(){
                            ui.label(txt(format!("Ausgabe {n:02} · {date}")));
                            ui.label(txt(format!("Manifest    {}…",&sha[..16])));
                            ui.add_space(6.);
                            for (nr,name,index) in b.sheets.site_pages(){
                                ui.label(txt(format!("{nr}  ·  {name}  ·  {index}")));
                            }
                        }else{ui.label(txt("Noch keine Ausgabe im Planbuch."));}
                    }
                });
            });
            ui.separator();
            ui.allocate_ui_with_layout(vec2(w-sidebar-28.,h),Layout::top_down(Align::Min),|ui|{
                ScrollArea::vertical().id_salt(("bau.rechts",self.tab)).max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                    if self.tab==0{
                        if let Some(out)=&self.prepared{
                            note(ui,"Planbuch und Manifest geprüft. Das PDF wird unverändert ausgegeben.",false);
                            ui.label(txt("Start.html enthält Planindex und Offline-Formular. Projektdatei und lokale Quellpfade bleiben im Büro."));
                            ui.add_space(8.);
                            if !out.index.points.is_empty(){
                                self.point=self.point.min(out.index.points.len()-1);
                                ui.label(bold("Offene Prüfpunkte",15.));
                                ComboBox::from_id_salt("bau.punkt").width(ui.available_width()-10.).selected_text(&out.index.points[self.point].title).show_ui(ui,|ui|{
                                    for (i,p) in out.index.points.iter().enumerate(){ui.selectable_value(&mut self.point,i,&p.title);}
                                });
                                details(ui,&out.index,&out.index.points[self.point]);
                            }
                            ui.collapsing("Dateien im Paket",|ui|{for (name,bytes) in &out.files{ui.label(txt(format!("{name}    ·    {} KiB",bytes.len().div_ceil(1024))));}});
                        }else{
                            ui.label(bold("Planstand für die Baustelle vorbereiten",18.));
                            ui.label(txt("Im Planbuch die gewünschte Ausgabe sichern. Anschließend den zugehörigen lokalen Ordner mit Manifest.json auswählen."));
                            ui.add_space(12.);
                            ui.label(bold("01    Ausgabe prüfen",14.));
                            ui.label(txt("Die Prüfsummen im Projekt sichern die Zuordnung zum unveränderten PDF."));
                            ui.label(bold("02    Lokales Paket erstellen",14.));
                            ui.label(txt("Das Paket enthält das PDF, den Planindex, offene Prüfpunkte und ein Offline-Formular. Anschließend das Projekt mit Übergaberegister speichern."));
                            ui.label(bold("03    Rückmeldungen einlesen",14.));
                            ui.label(txt("Die Baustelle öffnet Start.html und sichert Bautagebuch, Protokoll oder Mangel als JSON-Datei. Eingehende Dateien vor der Übernahme prüfen."));
                        }
                    }else{
                        let r=if self.tab==1{self.incoming.as_ref()}else{register.replies.get(self.selected)};
                        if let Some(r)=r{
                            if let Ok(index)=register.source(r){
                                let stale=index.stale(d,b);
                                let latest=current.filter(|idx|b.sheets.site_last().is_some_and(|(_,_,key)|key==idx.manifest));
                                entry(ui,r,index,latest,stale);
                                if self.tab==1&&stale.is_some(){
                                    ui.checkbox(&mut self.historical,"Nur der früheren Zeichnung zuordnen");
                                }
                            }
                        }else{
                            ui.label(bold("Rückmeldung vom Bau einlesen",18.));
                            ui.label(txt("In Start.html einen Eintrag sichern. Dann hier die lokale Datei Rueckmeldung-…json wählen. Das Journal ändert weder Zeichnung noch BCF-Status."));
                        }
                    }
                });
            });
        });
        ui.separator();
        let msg = if !self.error.is_empty() {
            self.error.as_str()
        } else if !self.message.is_empty() {
            self.message.as_str()
        } else {
            "Es werden keine Daten übertragen. Ausführungsfreigabe gesondert klären."
        };
        ui.add(
            Label::new(txt(msg).color(if self.error.is_empty() { SUB } else { RED })).truncate(),
        )
        .on_hover_text(msg);
        ui.horizontal(|ui| {
            if self.confirm_close {
                ui.label(txt("Offenen Eingang verwerfen?").color(OCHRE));
                if ui.button("Weiter prüfen").clicked() {
                    self.confirm_close = false;
                }
                if ui.button("Verwerfen und schließen").clicked() {
                    action = Action::Cancel
                }
                return;
            }
            if self.tab == 0 {
                if button(ui, 164., "Ausgabe prüfen", false).clicked() {
                    action = Action::Prepare
                }
                if ui
                    .add_enabled_ui(!self.pending(), |ui| {
                        button(ui, 148., "Zum Planbuch", false)
                    })
                    .inner
                    .clicked()
                {
                    action = Action::OpenBook
                }
            } else if self.incoming.is_none() {
                if button(ui, 202., "Rückmeldung einlesen", false).clicked() {
                    action = Action::Read
                }
            } else if self.tab == 1 && button(ui, 140., "Zurückweisen", false).clicked() {
                self.incoming = None;
                self.historical = false;
                self.message = "Rückmeldung verworfen. Projekt unverändert.".into();
                self.error.clear();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, 108., "Schließen", false).clicked() {
                    action = Action::Close
                }
                if self.tab == 0 {
                    let ok = self
                        .prepared
                        .as_ref()
                        .is_some_and(|p| p.index.stale(d, b).is_none());
                    if ui
                        .add_enabled_ui(ok, |ui| button(ui, 160., "Paket sichern", true))
                        .inner
                        .clicked()
                    {
                        action = Action::Save
                    }
                } else if self.tab == 1 {
                    if let Some(r) = &self.incoming {
                        let ok = self.historical
                            || register
                                .source(r)
                                .is_ok_and(|idx| idx.stale(d, b).is_none());
                        if ui
                            .add_enabled_ui(ok, |ui| {
                                button(ui, 187., "Ins Journal aufnehmen", true)
                            })
                            .inner
                            .clicked()
                        {
                            action = Action::Admit
                        }
                    }
                }
            });
        });
        action
    }
    pub(super) fn receive(&mut self, bytes: &[u8], b: &Book) -> Result<(), String> {
        if self.pending() {
            return Err("Eingang zuerst abschließen.".into());
        }
        let r = paket::reply(bytes)?;
        b.field.review(&r, &b.meta.uid)?;
        self.incoming = Some(r);
        self.historical = false;
        self.tab = 1;
        self.message = "Kennungen geprüft. Inhalt vor der Übernahme fachlich prüfen.".into();
        Ok(())
    }
    /// STR-01 · Sprung zum Bauteil oder Angabe aus der Liste für STRUCT.
    fn tragangabe(
        &mut self,
        w: crate::tragangaben::Wunsch,
        p: &mut Plan,
    ) -> Result<(), String> {
        use crate::tragangaben::Wunsch;
        match w {
            Wunsch::Uebernehmen(a) => {
                let text = a.ausfuehren(p)?;
                self.message = format!("{text}. Vor dem Auftrag speichern.");
                self.module.tragangaben.uebernommen();
            }
            Wunsch::Zeigen(_) if self.pending() => {
                return Err("Vor dem Sprung den offenen Eingang abschließen.".into())
            }
            Wunsch::Zeigen(key) => {
                p.tragangabe_zeigen(&key)?;
                self.open = false;
                self.weiter = true;
            }
        }
        Ok(())
    }
    fn process(&mut self, action: Action, p: &mut Plan) -> Result<bool, String> {
        if matches!(action, Action::None) {
            return Ok(false);
        }
        self.error.clear();
        self.message.clear();
        match action {
            // STR-01: Tragangaben brauchen kein Auftragsregister.
            Action::Module(fachmodule::Command::Tragangabe(w)) => self.tragangabe(w, p)?,
            Action::Module(command) => self.message = self.module.process(command, p)?,
            Action::Prepare => {
                if p.book.sheets.site_last().is_none() {
                    return Err("Im Planbuch zuerst eine Ausgabe erstellen.".into());
                }
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Letzte Planbuchausgabe wählen")
                    .pick_folder()
                {
                    self.prepared = None;
                    self.prepared = Some(Prepared::read(&dir, &p.doc, &p.book)?);
                    self.point = 0;
                }
            }
            Action::Read => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Rückmeldung wählen")
                    .add_filter("Rückmeldung", &["json"])
                    .pick_file()
                {
                    self.receive(&paket::limited(&path, 64 * 1024)?, &p.book)?;
                }
            }
            Action::Admit => {
                let r = self.incoming.as_ref().ok_or("Keine Rückmeldung gewählt.")?;
                p.accept_field(r, self.historical)?;
                self.selected = p.book.field.replies.len() - 1;
                self.incoming = None;
                self.historical = false;
                self.tab = 2;
                self.message="Eintrag im Journal übernommen. Plan und BCF-Status unverändert. Projekt speichern.".into()
            }
            Action::Save => {
                let prepared = self
                    .prepared
                    .as_ref()
                    .ok_or("Zuerst die Planbuchausgabe prüfen.")?;
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Lokaler Zielordner für das Baustellenpaket")
                    .pick_folder()
                {
                    self.message = prepared.save(p, &dir)?
                }
            }
            Action::OpenBook => {
                p.open_sheets();
                return Ok(true);
            }
            Action::Cancel => return Ok(true),
            Action::Close => {
                if !self.pending() {
                    return Ok(true);
                }
                self.confirm_close = true
            }
            Action::None => {}
        }
        Ok(false)
    }
}
impl Plan {
    pub fn field_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.field);
        let w = crate::bereich::breite(c, 676.);
        let h = crate::bereich::hoehe(c, eframe::egui::Id::new("bau.dialog"), 224., 260.);
        let modal = crate::bereich::show(c, eframe::egui::Id::new("bau.dialog"), |ui| {
                ui.set_width(w);
                e.present(ui, &self.doc, &self.book, w, h)
            });
        let close = modal.should_close();
        match e.process(if close { Action::Close } else { modal.inner }, self) {
            Ok(true) => return,
            Ok(false) => {}
            Err(reason) => e.error = reason,
        }
        self.field = e;
    }
}
