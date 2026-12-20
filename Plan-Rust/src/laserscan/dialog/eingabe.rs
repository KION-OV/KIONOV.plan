use super::*;
fn edit(ui: &mut Ui, v: &mut f64) -> bool {
    ui.add_sized(
        [95., 22.],
        egui::DragValue::new(v)
            .speed(0.001)
            .min_decimals(3)
            .max_decimals(7)
            .range(-1e8..=1e8),
    )
    .changed()
}
impl Editor {
    fn csv_read(&mut self) {
        let Some(file) = rfd::FileDialog::new()
            .add_filter("Punktliste", &["csv", "txt"])
            .pick_file()
        else {
            return;
        };
        let load = || {
            use std::io::Read;
            let f = crate::aufnahme::depot::checked_file(&file)?;
            let mut s = String::new();
            f.take(262145)
                .read_to_string(&mut s)
                .map_err(|e| e.to_string())?;
            punktliste::parse(&s)
        };
        match load() {
            Ok(v) => {
                self.scene.ties = v;
                self.selected = 0;
                self.revise();
                self.notify(false, "Punktliste geladen. Zuordnung A und B prüfen.")
            }
            Err(e) => self.notify(true, e),
        }
    }
    pub(super) fn save_tables(&mut self, template: bool) {
        let write = || -> Result<bool> {
            let files = if template {
                vec![(
                    "Punktliste.csv".into(),
                    punktliste::csv(&passung::example()).into_bytes(),
                )]
            } else {
                punktliste::documents(&self.scene.record()?)?
            };
            if let Some(dir) = rfd::FileDialog::new().set_title("Zielordner").pick_folder() {
                crate::ausgabe::save_folder(
                    &dir,
                    if template {
                        "Punktvorlage"
                    } else {
                        "Einpassung"
                    },
                    files,
                )?;
                return Ok(true);
            }
            Ok(false)
        };
        match write() {
            Ok(true) => self.notify(
                false,
                if template {
                    "Punktliste mit Beispieldaten gespeichert. Durch eigene Messwerte ersetzen."
                } else {
                    "Prüfbericht gespeichert."
                },
            ),
            Err(e) => self.notify(true, e),
            _ => (),
        }
    }
    pub(super) fn points(&mut self, ui: &mut Ui, h: f32) {
        let mut focus = None;
        ui.horizontal(|ui| {
            if ui.button("CSV laden …").clicked() {
                self.csv_read()
            }
            if ui.button("Vorlage …").clicked() {
                self.save_tables(true)
            }
            if ui
                .add_enabled(self.scene.ties.len() < 256, Button::new("+ Punktpaar"))
                .clicked()
            {
                let k = (1..=257)
                    .find(|j| !self.scene.ties.iter().any(|m| m.id == format!("M{j}")))
                    .unwrap();
                self.selected = self.scene.ties.len();
                self.scene.ties.push(Mark {
                    id: format!("M{k}"),
                    role: Role::Anchor,
                    source: [0.; 3],
                    target: [0.; 3],
                });
                self.revise()
            }
            ui.label(txt("Alle Werte in Metern").size(12.).color(SUB))
        });
        let mut change = false;
        let mut delete = false;
        ui.horizontal_top(|ui|{
            ui.allocate_ui_with_layout(egui::vec2(152.,h-34.),Layout::top_down(Align::Min),|ui|{
                ui.set_width(152.);
                ScrollArea::vertical().id_salt("Zuordnungen").max_height(h-40.).show(ui,|ui|{
                    for (i,p) in self.scene.ties.iter().enumerate(){
                        let color=if p.role==Role::Check{TEAL}else{INK};
                        let err=self.scene.fit.as_ref().map(|f|p.mm(f.pose()));
                        let label=format!("{}  {}",p.id,err.map(|v|format!("{v:.1} mm")).unwrap_or_else(||if p.role==Role::Check{"Kontrolle".into()}else{"Pass".into()}));
                        if ui.selectable_label(i==self.selected,RichText::new(label).color(if err.is_some_and(|e|e>20.000001){RED}else{color})).clicked(){self.selected=i;}
                    }
                });
            });
            ui.vertical(|ui|{
                if self.scene.ties.is_empty(){
                    ui.label(bold("Gemeinsame Punkte festlegen",17.));
                    ui.label(txt("Wähle mindestens drei räumlich verteilte Stellen, die auf beiden Scans erkennbar sind. Für die Kontrolle zwei weitere Stellen separat erfassen."));
                    return
                }
                let index=self.selected.min(self.scene.ties.len()-1); self.selected=index;
                let mark=&mut self.scene.ties[index];
                let fit=&self.scene.fit;
                ScrollArea::vertical().id_salt("Koordinaten").max_height(h-40.).show(ui,|ui|{
                    ui.horizontal_wrapped(|ui|{
                        change|=ui.add(egui::TextEdit::singleline(&mut mark.id).desired_width(68.).char_limit(24)).changed();
                        change|=ui.selectable_value(&mut mark.role,Role::Anchor,"Passpunkt").clicked();
                        change|=ui.selectable_value(&mut mark.role,Role::Check,"Kontrolle").clicked();
                        delete=ui.button("Entfernen").clicked();
                    });
                    for (b,key,q)in [(false,"A · Bezug",&mut mark.target),(true,"B · Einpassen",&mut mark.source)]{
                        ui.add_space(6.);
                        ui.horizontal(|ui|{
                            ui.label(bold(key,14.));
                            if ui.button(format!("In {} wählen",if b{"B"}else{"A"})).clicked(){focus=Some(b)}
                        });
                        ui.horizontal_wrapped(|ui|{
                            ui.spacing_mut().item_spacing.x=3.;
                            for (i,n) in q.iter_mut().enumerate(){ui.label(["X","Y","Z"][i]);change|=edit(ui,n)}
                        });
                    }
                    ui.add_space(8.);
                    if let Some(report)=fit{
                        let [x,y,z]=mark.difference(report.pose()).map(|n|1000.*n);
                        let d=mark.mm(report.pose());
                        ui.label(bold(format!("Abstand {d:.2} mm"),15.).color(if d>20.000001{RED}else{TEAL}));
                        ui.label(txt(format!("B nach A   ΔX {x:.2}   ΔY {y:.2}   ΔZ {z:.2} mm")));
                    }
                    ui.label(txt(if mark.role==Role::Check{"Diese Messung prüft die Lage und bleibt aus der Berechnung heraus."}else{"Dieser Punkt bestimmt die Einpassung mit."}).color(SUB));
                });
            });
        });
        if let Some(b) = focus {
            self.page = Page::Model;
            self.details = false;
            self.view = View {
                visible: if b { Visible::Other } else { Visible::Base },
                pick: Some(b),
                raw: true,
                ..Default::default()
            }
        }
        if delete {
            self.scene.ties.remove(self.selected);
            self.selected = self.selected.saturating_sub(1)
        }
        if change || delete {
            self.revise()
        }
    }
    pub(super) fn frame(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        ScrollArea::vertical().id_salt("Scanbezug").max_height(h).show(ui,|ui|{
            ui.label(bold("Wo liegt der Bezugsscan A?",17.));
            ui.label(txt("Die Einpassung legt B auf A. Hier legst du fest, wo beide gemeinsam im Projekt liegen.").color(SUB));
            let original=self.scene.frame.clone();
            ui.add_space(12.);
            ui.horizontal_wrapped(|ui|{
                if ui.selectable_label(matches!(self.scene.frame,Frame::Station),"Eigener Ursprung").clicked(){self.scene.frame=Frame::Station}
                if ui.selectable_label(matches!(self.scene.frame,Frame::Local{..}),"Lokal einsetzen").clicked()&&!matches!(self.scene.frame,Frame::Local{..}){self.scene.frame=Frame::Local{at:[0.;3],angle:0.}}
                if ui.add_enabled(p.book.coordinates.is_some(),egui::SelectableLabel::new(matches!(self.scene.frame,Frame::Grid{..}),"Landeskoordinaten")).on_disabled_hover_text("Zuerst unter Grundstück → Vermessung den Bezug festlegen.").clicked(){
                    if let Some(g)=&p.book.coordinates{self.scene.frame=Frame::Grid{code:g.crs.clone(),height:g.height.clone(),placement:g.placement}}
                }
            });
            match &mut self.scene.frame{
                Frame::Station=>{ui.label(txt("Stationen untereinander prüfen. Die Lage zum Gebäudemodell bleibt offen."));}
                Frame::Local{at,angle}=>{
                    ui.label(txt("Stationsursprung als Projektkoordinate in Metern. X nach rechts, Y nach unten und Z nach oben."));
                    ui.horizontal_wrapped(|ui|{
                        for(i,n)in at.iter_mut().enumerate(){ui.label(["X","Y","Z"][i]);edit(ui,n);}
                        ui.label("Winkel");ui.add(egui::DragValue::new(angle).speed(0.1).suffix("°").range(-360. ..=360.));
                    });
                    ui.label(txt("Bei 0° zeigt Scan-X nach rechts und Scan-Y im Grundriss nach oben. Positive Winkel drehen gegen den Uhrzeigersinn.").color(SUB));
                }
                Frame::Grid{code,height,placement:a}=>{
                    ui.label(bold(format!("{code} · {height}"),14.));
                    ui.label(txt(format!("X = Ost · Y = Nord · Z = Höhe   Winkel {:.6}° · Maßstab XY {:.8}",a.angle,a.scale)));
                    ui.label(txt("Die Projektion und den Höhenbezug der Scandatei mit der Vermessung vergleichen."));}
            }
            if self.scene.frame!=original{self.dirty=true;self.note.clear()}
            if !self.scene.frame.current(p){ui.colored_label(RED,"Bezug geändert. Landeskoordinaten erneut zuweisen oder Ursprung lösen.");}
            if let Some(base)=&self.scene.base{
                let b=&base.scan.info;
                let q=std::array::from_fn(|j|(b.max[j]+b.min[j])*0.5);
                if let Some([x,y,z])=self.scene.frame.plan(q){ui.label(bold(format!("Mitte des Messbereichs im Plan · X {x:.3}   Y {y:.3}   Z {z:.3} m"),14.));}
            }
        });
    }
}
