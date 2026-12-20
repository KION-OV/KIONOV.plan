use super::*;
fn coordinate(v: &mut f64) -> egui::DragValue<'_> {
    egui::DragValue::new(v)
        .speed(0.001)
        .min_decimals(3)
        .max_decimals(8)
        .custom_formatter(|x, _| {
            de(x, 6)
                .trim_end_matches('0')
                .trim_end_matches(',')
                .to_owned()
        })
        .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok())
}
impl Editor {
    pub(super) fn nodes(&mut self, ui: &mut Ui, h: f32) {
        let Some(q) = &self.solution else { return };
        let ready = self.draft.available(&self.sets);
        let mut goto = None;
        let mut remove = None;
        let mut add = false;
        ui.horizontal(|ui| {
            if button(ui, 171., "Bereich hinzufügen", true).clicked() {
                add = true
            }
            note(ui, "Jede Aufnahme hat eigene Achsen.");
        });
        ScrollArea::vertical().id_salt("Aufnahmebereiche").max_height((h-45.).max(100.)).show(ui,|ui|{
            for (k,s)in self.draft.nodes.iter().enumerate(){
                ui.separator();
                ui.horizontal(|ui|{
                    ui.label(bold(format!("{:02}   {} Punkte",k,s.ties.len()),13.));
                    let tag=if !ready[k]{"Quelle prüfen"}else if q.locations[k].is_none(){"Ohne Lage"}else if s.relative{"Relativ"}else{"Metrisch"};
                    ui.label(txt(tag).size(12.).color(if !ready[k]||q.locations[k].is_none(){RED}else{TEAL}));
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if k>0&&ui.button("Entfernen").clicked(){self.cut=Some(k)}
                        if ui.button("Marken bearbeiten").clicked(){goto=Some(k)}
                    });
                });
                ui.label(bold(&s.label,15.));clip(ui,self.draft.bindings[k].display());
                if !ready[k]{note(ui,"Die alte Zuordnung bleibt lesbar. Den Bereich mit den aktuellen Belegen neu anlegen.");}
                if self.cut==Some(k){
                    ui.horizontal_wrapped(|ui|{
                        ui.colored_label(RED,"Diesen Bereich mit allen Zuordnungen entfernen?");
                        if ui.button("Ja, entfernen").clicked(){remove=Some(k)}
                        if ui.button("Behalten").clicked(){self.cut=None}
                    });
                }
            }
        });
        if let Some(k) = remove {
            match self.draft.drop_station(k) {
                Ok(()) => {
                    self.current = 0;
                    self.update(Page::Nodes)
                }
                Err(e) => self.message(true, e),
            }
        } else if let Some(k) = goto {
            self.current = k;
            self.idle(Page::Ties)
        } else if add {
            self.idle(Page::NewRoom)
        }
    }
    pub(super) fn new_node(&mut self, ui: &mut Ui, h: f32) {
        let mut save = false;
        ScrollArea::vertical().id_salt("BereichEingabe").max_height(h).show(ui,|ui|{
            let f=&mut self.form;
            ui.label(bold("Wo wurde die Aufnahme gemacht?",16.));
            ui.add(egui::TextEdit::singleline(&mut f.name).char_limit(64).hint_text("z. B. Treppenhaus · Erdgeschoss").desired_width(406.));
            ui.add_space(6.);
            ui.label(bold("Punktquelle",14.));
            let name=f.index.and_then(|k|self.sets.get(k)).map(|q|q.title.as_str()).unwrap_or("Manuell gemessene Punkte");
            egui::ComboBox::from_id_salt("QuelleUebergang").width(ui.available_width().min(406.)).selected_text(name).show_ui(ui,|ui|{
                ui.selectable_value(&mut f.index,None,"Manuell gemessene Punkte");
                for(i,src)in self.sets.iter().enumerate(){
                    let new=!self.draft.bindings.iter().any(|q|q.same(&src.binding));
                    ui.add_enabled_ui(new,|ui|ui.selectable_value(&mut f.index,Some(i),&src.title));
                }
            });
            if let Some(source)=f.index.and_then(|k|self.sets.get(k)){
                note(ui,source.binding.display());
                if source.relative{note(ui,"Aus der relativen Kamerabahn wird ein gemeinsamer Maßstab ermittelt. Die Beobachtungen bleiben an die Bildspuren gebunden.")}
                else{note(ui,"Die Aufnahme behält ihren Maßstab in Metern.")}
            }else{
                ui.label(bold("Beleg",14.));
                ui.add(egui::TextEdit::singleline(&mut f.source).char_limit(64).hint_text("Messprotokoll oder Kennung der Aufnahme").desired_width(406.));
                ui.horizontal(|ui|{
                    ui.selectable_value(&mut f.relative,false,"Meter");
                    ui.selectable_value(&mut f.relative,true,"Relative Kameraeinheiten");
                });
                if self.sets.is_empty(){note(ui,"Für automatisch gelesene Koordinaten zuerst eine Bildfolge mit Raumtiefe oder einen Laserscan in das Projekt übernehmen.")}
            }
            ui.add_space(7.);
            save=button(ui,168.,"Bereich anlegen",true).clicked();
        });
        if save {
            let f = &self.form;
            let (origin, relative) = if let Some(source) = f.index.and_then(|k| self.sets.get(k)) {
                (source.binding.clone(), source.relative)
            } else {
                (Binding::Note(f.source.trim().to_owned()), f.relative)
            };
            match self.draft.add(f.name.trim().to_owned(), origin, relative) {
                Ok(k) => {
                    self.current = k;
                    self.update(Page::Ties)
                }
                Err(e) => self.message(true, e),
            }
        }
    }
    pub(super) fn ties(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let mut add = false;
        let mut edit = None;
        let mut delete = None;
        let old = self.current;
        let ready = self.draft.available(&self.sets);
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("BereichMarken")
                .width((w * 0.52).min(388.))
                .selected_text(self.draft.nodes[self.current].label.clone())
                .show_ui(ui, |ui| {
                    for (k, s) in self.draft.nodes.iter().enumerate() {
                        ui.selectable_value(&mut self.current, k, &s.label);
                    }
                });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled_ui(ready[self.current], |ui| {
                        button(ui, 144., "Marke hinzufügen", true)
                    })
                    .inner
                    .clicked()
                {
                    add = true
                }
            });
        });
        if old != self.current {
            self.cut = None;
        }
        let s = &self.draft.nodes[self.current];
        clip(ui, self.draft.bindings[self.current].display());
        let unit = if s.relative { "rel." } else { "m" };
        ScrollArea::vertical().id_salt(("Markenliste",self.current)).max_height((h-62.).max(89.)).show(ui,|ui|{
            if s.ties.is_empty(){
                ui.add_space(5.);
                ui.label(txt("Für einen Übergang mindestens drei gleich bezeichnete Passpunkte eingeben. Geprüft wird an anderen Marken.").color(SUB));
            }
            for(i,t)in s.ties.iter().enumerate(){
                let [x,y,z]=t.at;
                ui.separator();
                ui.horizontal(|ui|{
                    ui.label(bold(&t.code,14.).color(if t.role==Role::Anchor{TEAL}else{INK}));
                    ui.label(txt(liste::role(t.role)).size(13.));
                    if let Some(n)=t.point{note(ui,format!("#{n}"))}
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if ui.button("Entfernen").clicked(){self.cut=Some(i)}
                        if ui.add_enabled(ready[self.current],Button::new("Bearbeiten")).clicked(){edit=Some(i)}
                    });
                });
                note(ui,format!("X {}   Y {}   Z {}   {unit}",de(x,5),de(y,5),de(z,5)));
                if self.current!=0{
                    if let Some([a,b,c])=self.solution.as_ref().and_then(|n|n.map(self.current,t.at)){
                        note(ui,format!("Im Projekt   {} / {} / {} m",de(a,4),de(b,4),de(c,4)));
                    }else{ui.label(txt("Noch ohne Projektbezug").size(12.).color(RED));}
                }
                if self.cut==Some(i){
                    ui.horizontal(|ui|{
                        ui.colored_label(RED,"Diese Marke lösen?");
                        if ui.button("Ja, lösen").clicked(){delete=Some(i)}
                        if ui.button("Behalten").clicked(){self.cut=None}
                    });
                }
            }
        });
        if let Some(i) = delete {
            self.draft.nodes[self.current].ties.remove(i);
            self.update(Page::Ties)
        } else if let Some(i) = edit {
            let p = s.ties[i].clone();
            self.edit(
                Form {
                    number: p.point.unwrap_or(1),
                    mark: p,
                    replace: Some(i),
                    ..Default::default()
                },
                Page::NewPoint,
            )
        } else if add {
            self.idle(Page::NewPoint);
        }
    }
    pub(super) fn new_tie(&mut self, ui: &mut Ui, c: &Context, p: &Plan, h: f32) {
        let k = self.current;
        let station = &self.draft.nodes[k];
        let binding = &self.draft.bindings[k];
        let source = self.sets.iter().find(|q| q.binding == *binding);
        let mut task = None;
        let mut save = false;
        let mut known = BTreeMap::new();
        for (i, s) in self.draft.nodes.iter().enumerate().filter(|(i, _)| *i != k) {
            for t in &s.ties {
                if !station.ties.iter().enumerate().any(|(j, b)| {
                    Some(j) != self.form.replace && t.code.eq_ignore_ascii_case(&b.code)
                }) {
                    known.entry(&t.code).or_insert((t.role, i));
                }
            }
        }
        ScrollArea::vertical().id_salt("MarkeEingeben").max_height(h).show(ui,|ui|{
            let f=&mut self.form;
            ui.label(bold(&station.label,16.));
            clip(ui,binding.display());
            ui.horizontal_wrapped(|ui|{
                ui.label(bold("Marke",14.));
                ui.add(egui::TextEdit::singleline(&mut f.mark.code).char_limit(40).hint_text("z. B. T01").desired_width(155.));
                if !known.is_empty(){
                    egui::ComboBox::from_id_salt("MarkeVerbinden").width(176.).selected_text("Andere Bereiche").show_ui(ui,|ui|{
                        for(&name,&(role,loc))in &known{
                            if ui.selectable_label(f.mark.code==*name,format!("{name} · {}",self.draft.nodes[loc].label)).clicked(){
                                f.mark.code=name.clone();f.mark.role=role;
                            }
                        }
                    });
                }
            });
            ui.horizontal(|ui|{
                ui.selectable_value(&mut f.mark.role,Role::Anchor,"Passpunkt");
                ui.selectable_value(&mut f.mark.role,Role::Check,"Kontrolle");
            });
            if f.mark.role==Role::Check{note(ui,"Unabhängige Kontrolle. Hat keinen Einfluss auf Drehung, Versatz oder Maßstab.");}
            if let Some(sensor)=source{
                ui.add_space(3.);
                ui.horizontal_wrapped(|ui|{
                    let laser=matches!(sensor.points,Points::Scan(_));
                    ui.label(bold(if laser{"Originalzeile"}else{"Raumpunkt"},14.));
                    if ui.add(egui::DragValue::new(&mut f.number).range(1..=2000000000u32)).changed(){f.mark.point=None;}
                    match &sensor.points{
                        Points::Photo(values)=>{
                            if let Some(&v)=values.get(&f.number){f.mark.point=Some(f.number);f.mark.at=v}
                            else{f.mark.point=None;}
                            if let Some((&n,_))=values.range(f.number.saturating_add(1)..).next(){
                                if ui.button("Nächster verfügbarer").clicked(){f.number=n;f.mark.point=None}
                            }
                        }
                        Points::Scan(v)=>{
                            if ui.button("Zeile aus Scan lesen").clicked(){task=Some(Task::Row(v.clone(),f.number))}
                        }
                    }
                });
                if let Some(id)=f.mark.point{
                    let [x,y,z]=f.mark.at;
                    note(ui,format!("#{id}   X {}   Y {}   Z {}   {}",de(x,6),de(y,6),de(z,6),if station.relative{"rel."}else{"m"}));
                }else{note(ui,match &sensor.points{
                    Points::Photo(_)=>"Gültige Nummer aus der Raumtiefe wählen. Bei Sichtwarnungen ist der Punkt gesperrt.",
                    Points::Scan(_)=>"Die Nummer des gewählten Punkts in der Punktwolke verwenden. Gelesen wird die Originalaufnahme.",
                });}
            }else{
                ui.label(bold(if station.relative{"Lokale Werte in Kameraeinheiten"}else{"Koordinaten in Metern"},14.));
                for (id,v)in ["X","Y","Z"].into_iter().zip(&mut f.mark.at){
                    ui.horizontal(|ui|{ui.label(txt(id));ui.add_sized([182.,25.],coordinate(v));});
                }
            }
            ui.add_space(7.);
            save=ui.add_enabled_ui(!binding.bound()||f.mark.point==Some(f.number),|ui|button(ui,184.,"Marke vormerken",true)).inner.clicked();
        });
        if let Some(work) = task {
            self.launch(c, p, work)
        }
        if save {
            let mut t = self.form.mark.clone();
            t.code = t.code.trim().to_ascii_uppercase();
            match self.draft.put(k, self.form.replace, t) {
                Ok(()) => self.update(Page::Ties),
                Err(e) => self.message(true, e),
            }
        }
    }
}
