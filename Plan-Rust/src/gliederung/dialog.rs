use super::*;
use crate::app::{bold, txt, RED, TEAL};
use crate::detail_ui::button;
use eframe::egui::*;

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    base: Structure,
    model: Structure,
    selected: Option<String>,
    targets: Targets,
    subject: String,
    candidate: String,
    title: String,
    notice: String,
    filter: String,
}
impl Editor {
    pub(crate) fn pending(&self) -> bool {
        self.open && self.base != self.model
    }
    fn choose(&mut self, id: Option<String>) {
        self.title = id
            .as_ref()
            .and_then(|k| self.model.nodes.get(k))
            .map(|n| n.title.clone())
            .unwrap_or_default();
        self.selected = id;
        self.candidate.clear();
        self.notice.clear();
    }
    fn left(&mut self, ui: &mut Ui, height: f32) {
        ui.label(bold("Gliederung", 15.));
        ui.add_space(4.);
        ScrollArea::vertical()
            .id_salt("orte")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if ui
                    .selectable_label(self.selected.is_none(), "Projekt")
                    .clicked()
                {
                    self.choose(None);
                }
                for (path, id) in self.model.rows() {
                    let active = self.selected.as_ref() == Some(&id);
                    let node = &self.model.nodes[&id];
                    let depth = match node.kind {
                        Kind::Parcel => 1,
                        Kind::Building => 2,
                        Kind::Wing => 3,
                        Kind::Zone => 4,
                    };
                    let selected = ui
                        .horizontal(|ui| {
                            ui.add_space(depth as f32 * 11.);
                            let t = RichText::new(&node.title).size(14.);
                            ui.add(
                                Button::new(if active { t.strong().color(TEAL) } else { t })
                                    .truncate()
                                    .selected(active)
                                    .frame(false),
                            )
                            .on_hover_text(path)
                            .clicked()
                        })
                        .inner;
                    if selected {
                        self.choose(Some(id));
                    }
                }
            });
    }
    fn right(&mut self, ui: &mut Ui, height: f32) {
        let id = self.selected.clone();
        let kind = id
            .as_deref()
            .and_then(|s| self.model.nodes.get(s))
            .map(|n| n.kind);
        let child = if id.is_none() {
            Some(Kind::Parcel)
        } else {
            kind.and_then(Kind::next)
        };
        let title = kind.map_or("Projekt", Kind::label);
        ui.label(bold(title, 15.));
        ui.add_space(4.);
        ScrollArea::vertical().id_salt(("ort",id.clone())).max_height(height).auto_shrink([false,false]).show(ui,|ui|{
            if let Some(key)=id.as_deref(){
                ui.label(txt(self.model.path(key)));
                ui.horizontal(|ui|{
                    let w=(ui.available_width()-122.).max(60.);
                    ui.add(TextEdit::singleline(&mut self.title).char_limit(48).desired_width(w));
                    if ui.button("Umbenennen").clicked(){
                        let before=self.model.nodes[key].title.clone();
                        self.model.nodes.get_mut(key).unwrap().title=self.title.trim().into();
                        match self.model.validate(){
                            Err(e)=>{self.model.nodes.get_mut(key).unwrap().title=before;self.notice=e;}
                            Ok(())=>self.notice.clear()
                        }
                    }
                });
            }
            if let Some(child)=child {
                ui.label(txt(format!("{} ergänzen",child.label())));
                ui.horizontal(|ui|{
                    ui.add(TextEdit::singleline(&mut self.candidate).hint_text("Name").char_limit(48).desired_width((ui.available_width()-116.).max(60.)));
                    if ui.button("Hinzufügen").clicked(){
                        match self.model.add(id.as_deref(),&self.candidate){
                            Ok(next)=>self.choose(Some(next)),Err(e)=>self.notice=e
                        }
                    }
                });
                if self.selected!=id{return;}
            }
            if let Some(key)=id.as_deref(){
                if kind!=Some(Kind::Parcel) {
                    ui.separator();
                    ui.label(bold("Direkte Zuordnungen",14.));
                    let target=self.targets.0.get(&self.subject).map_or("Auswahl".to_string(),Clone::clone);
                    ComboBox::from_id_salt("planbezug").width((ui.available_width()-12.).max(160.)).selected_text(target).show_ui(ui,|ui|{
                        ui.add(TextEdit::singleline(&mut self.filter).hint_text("Geschoss, Raum, Bauteil").desired_width(240.));
                        let filter=self.filter.to_lowercase();
                        for (k,v) in &self.targets.0 {
                            if !v.to_lowercase().contains(&filter) {continue;}
                            ui.selectable_value(&mut self.subject,k.clone(),v);
                        }
                    });
                    let dest=self.model.assignments.get(&self.subject);
                    if let Some(dest)=dest {ui.label(txt(format!("Bisher  ·  {}",self.model.path(dest))));}
                    if ui.add_enabled(self.targets.0.contains_key(&self.subject)&&dest.map(String::as_str)!=Some(key), Button::new("Hier zuordnen")).clicked(){
                        self.notice=self.model.link(&self.subject,key).err().unwrap_or_default();
                    }
                    ui.add_space(6.);
                    let mut remove=None;
                    for (k,_) in self.model.assignments.iter().filter(|(_,v)|v.as_str()==key){
                        ui.horizontal(|ui|{
                            if ui.small_button("Lösen").clicked(){remove=Some(k.clone());}
                            if let Some(v)=self.targets.0.get(k){
                                ui.label(txt(v));
                            }else{
                                ui.label(bold("Bezug prüfen",13.).color(RED)).on_hover_text(k);
                            }
                        });
                    }
                    if let Some(k)=remove {self.model.assignments.remove(&k);}
                }
                ui.add_space(8.);
                if ui.button("Bereich entfernen").clicked() {
                    let parent=self.model.nodes[key].parent.clone();
                    match self.model.remove(key){Ok(())=>self.choose(parent),Err(e)=>self.notice=e}
                }
            }else{
                ui.add_space(10.);
                ui.label(txt("Ordne Gebäude, Gebäudeteile und Zonen innerhalb eines gemeinsamen Höhenbezugs. Wähle vorher im Plan ein Bauteil, um es hier einzeln zuzuordnen."));
            }
        });
    }
    fn changes(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (k, n) in &self.model.nodes {
            if self.base.nodes.get(k) != Some(n) {
                lines.push(if self.base.nodes.contains_key(k) {
                    format!("{} → {}", self.base.path(k), self.model.path(k))
                } else {
                    format!("Neu · {}", self.model.path(k))
                });
            }
        }
        for k in self
            .base
            .nodes
            .keys()
            .filter(|k| !self.model.nodes.contains_key(*k))
        {
            lines.push(format!("Entfernt · {}", self.base.path(k)));
        }
        let keys: BTreeSet<_> = self
            .model
            .assignments
            .keys()
            .chain(self.base.assignments.keys())
            .collect();
        for key in keys {
            let from = self.base.assignments.get(key);
            let to = self.model.assignments.get(key);
            if from == to {
                continue;
            }
            let a = from.map_or("frei".into(), |v| self.base.path(v));
            let b = to.map_or("frei".into(), |v| self.model.path(v));
            lines.push(format!(
                "{}  ·  {a} → {b}",
                self.targets.0.get(key).unwrap_or(key)
            ));
        }
        lines
    }
}
impl Plan {
    pub(crate) fn open_structure(&mut self) {
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Den laufenden Auftrag zuerst prüfen.", false);
            return;
        }
        let targets = Targets::new(&self.doc, &self.book, self.sel);
        let subject = self
            .sel
            .map(|id| item_key(&self.book, id))
            .unwrap_or_else(|| level_key(&self.book, self.book.index()));
        let mut e = Editor {
            open: true,
            base: self.book.structure.clone(),
            model: self.book.structure.clone(),
            subject,
            targets,
            ..Default::default()
        };
        e.choose(
            e.model
                .assignments
                .get(&e.subject)
                .cloned()
                .or_else(|| e.model.rows().first().map(|r| r.1.clone())),
        );
        self.structure = e;
    }
    fn store_structure(&mut self, e: &Editor) -> Result<(), String> {
        if self.book.structure != e.base || self.proposal.is_some() || self.job.is_some() {
            return Err(
                "Der Planstand hat sich geändert. Die Gliederung bitte erneut öffnen.".into(),
            );
        }
        e.model.validate()?;
        let mut b = self.book.clone();
        b.structure = e.model.clone();
        self.try_commit_all(self.doc.clone(), b, false)
    }
    pub(crate) fn structure_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.structure);
        let mut close = false;
        let mut save = false;
        let modal=crate::bereich::show(c, eframe::egui::Id::new("Projektstruktur"),|ui|{
            ui.set_width(crate::bereich::breite(c, 530.));
            let height=crate::bereich::hoehe(c, eframe::egui::Id::new("Projektstruktur"), 252., 212.);
            ui.label(crate::bereich::titel(c, "Projektstruktur"));
            ui.label(txt("Geschosse und Räume zuordnen. Öffnungen folgen ihrer Wand, solange sie keinen eigenen Bezug haben."));
            ui.separator();
            ui.horizontal_top(|ui|{
                ui.set_max_height(height+34.);
                let width=ui.available_width();
                ui.allocate_ui_with_layout(vec2(width*0.36,height+26.),Layout::top_down(Align::Min),|ui|e.left(ui,height));
                let (rule,_)=ui.allocate_exact_size(vec2(1.,height+26.),Sense::hover());
                ui.painter().vline(rule.center().x,rule.y_range(),Stroke::new(1f32,Color32::from_rgb(218,228,234)));
                ui.allocate_ui_with_layout(vec2(ui.available_width(),height+26.),Layout::top_down(Align::Min),|ui|e.right(ui,height));
            });
            ui.separator();
            if !e.notice.is_empty(){ui.label(bold(&e.notice,13.).color(RED));}
            let changes=e.changes();
            ScrollArea::vertical().id_salt("Bereiche-Änderungen").max_height(54.).show(ui,|ui|{
                for s in &changes{ui.label(txt(s));}
            });
            ui.horizontal(|ui|{
                ui.label(txt(format!("{} Änderungen",changes.len())));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    save=ui.add_enabled_ui(!changes.is_empty(),|ui|button(ui,142.,"Übernehmen",true)).inner.clicked();
                    close=button(ui,118.,if changes.is_empty(){"Schließen"}else{"Verwerfen"},false).clicked();
                });
            });
        });
        if save {
            match self.store_structure(&e) {
                Ok(()) => close = true,
                Err(err) => e.notice = err,
            }
        }
        if !close && (!modal.should_close() || e.pending()) {
            self.structure = e;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zuordnung_ist_ein_pruefbarer_und_umkehrbarer_schritt() {
        let mut p = Plan::new(&Context::default());
        let (d, b) = crate::wohnhaus::project().unwrap();
        p.show_residence(d, b);
        p.select(Some(21));
        p.open_structure();
        let mut e = std::mem::take(&mut p.structure);
        let old = e.base.clone();
        let key = e
            .model
            .nodes
            .iter()
            .find(|(_, n)| n.title == "Wohnen")
            .unwrap()
            .0
            .clone();
        e.model.link(&e.subject, &key).unwrap();
        assert_eq!(e.changes().len(), 1);
        assert_eq!(p.book.structure, old);
        p.store_structure(&e).unwrap();
        assert!(p.book.object_path(&p.doc, 21).unwrap().ends_with("Wohnen"));
        assert!(p.store_structure(&e).is_err());
        p.history(false);
        assert_eq!(p.book.structure, old);
    }
}
