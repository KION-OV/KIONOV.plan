//! Wandkopf am aktiven Geschoss. Kein künstlicher Füllkörper im Schnitt.
use super::*;

use crate::schichten::target_height;
impl Plan {
    pub(crate) fn set_lintel(&mut self, door:u32, value:Option<[u16;2]>) -> Result<(),String> {
        let id=find(&self.doc,door).filter(|o|o.kind.is_opening()).ok_or("Öffnung fehlt.")?.host;
        if self.job.is_some() || self.proposal.is_some() || self.book.types.typed_wall(id).is_some() {
            return Err("Laufenden Auftrag oder Typbindung prüfen.".into());
        }
        let wall=find(&self.doc,id).filter(|q|q.kind==Kind::Wall).ok_or("Wand fehlt.")?;
        let basis=crate::detail::Basis::read(&self.doc,id).ok_or("Wand fehlt.")?;
        let mut book=self.book.clone();
        let mut spec=book.spec(&basis);
        spec.set_door_lintel(door,value);
        spec.range()?;
        book.store(&basis,&spec);
        let openings=self.doc.items.iter().filter(|v|v.kind.is_opening() && v.host==id).collect::<Vec<_>>();
        if value.is_some() && !crate::schichten::stuerze(&self.doc,&book,wall,&openings).iter().any(|t|t.tuer==Some(door)) {
            return Err("Platz, Wandaufbau und Abstand zur nächsten Öffnung prüfen.".into());
        }
        self.try_commit_all(self.doc.clone(),book,false)
    }

    pub(crate) fn set_foot(
        &mut self,
        id: u32,
        choice: Option<crate::platte::boden::Foot>,
    ) -> Result<(), String> {
        if self.job.is_some()
            || self.proposal.is_some()
            || !find(&self.doc, id).is_some_and(|w| w.kind == Kind::Wall)
        {
            return Err("Aktive Wand und laufende Aufträge prüfen.".into());
        }
        let old = self.book.feet.get(&id).copied();
        if old == choice {
            return Ok(());
        }
        let mut b = self.book.clone();
        crate::platte::boden::set(&self.doc, &mut b, id, choice)?;
        self.try_commit_all(self.doc.clone(), b, false)
    }
    pub(crate) fn connect_top(&mut self, id: u32) -> Result<(), String> {
        if self.job.is_some() || self.proposal.is_some() || self.book.types.typed_wall(id).is_some()
        {
            return Err("Laufenden Auftrag oder Typbindung prüfen.".into());
        }
        let mut item = find(&self.doc, id).cloned().ok_or("Wand fehlt.")?;
        let height = target_height(&self.doc, &self.book, &item)?;
        if (height - item.height).abs() < 1e-7 {
            return Ok(());
        }
        item.height = height;
        let doc = crate::anschluss::apply(&self.doc, &[Op::Set { item }], self.linked)?;
        self.try_commit_all(doc, self.book.clone(), true)
    }
    pub(crate) fn section_at(&mut self, item: &Item) {
        self.section_through(item,None);
    }
    pub(crate) fn section_through(&mut self,item:&Item,point:Option<u32>){
        use crate::querschnitt::Link;
        let link = crate::querschnitt::Link::item(&self.doc, &self.book, item);
        let link=match (link,point) {
            (Link::Element{id,key,radius},Some(point))=>Link::Anschluss{
                id,key,radius:radius+item.a.dist(item.b)*0.5+item.thick,point
            },
            (link,_)=>link
        };
        let Some(axis) = link.axis(&self.doc, &self.book) else {return};
        self.set_linked_axis(axis,Some(link));
        if self.book.section == Some(axis) {
            self.select(Some(item.id));
            self.perspective = false;
            if !self.section.panes.section_visible(){
                self.split_view(None, self.section.panes.horizontal);
            }
            self.section.show_line=true;
        }
    }
    pub(crate) fn model_actions(&mut self, ui: &mut Ui) {
        let Some(item) = self.sel.and_then(|id| find(&self.doc, id)).cloned() else {
            return;
        };
        ui.horizontal(|ui| {
            let ports=self.book.network.sections_on_wall(item.id,self.book.index());
            if !ports.is_empty(){
                ui.menu_button("Querschnitt",|ui|{
                    if ui.button("Wandmitte").clicked(){
                        self.section_at(&item);
                        ui.close_menu();
                    }
                    for (id,label) in ports{
                        if ui.button(label).clicked(){
                            self.section_through(&item,Some(id));
                            ui.close_menu();
                        }
                    }
                });
            } else if ui
                .button("Querschnitt")
                .on_hover_text("A–A senkrecht durch die Mitte des Bauteils legen")
                .clicked()
            {
                self.section_at(&item)
            }
            if item.kind != Kind::Door
                && ui
                    .button("Aufbau")
                    .on_hover_text("Schichten und Anschlüsse · D")
                    .clicked()
            {
                self.detail_link()
            }
            if item.kind == Kind::Wall && self.book.network.wall_sockets(item.id, self.book.index()).next().is_some()
                && ui.button("Küche ausrichten").on_hover_text("Vorhandene Küchenzeile mit Gerätenische an der Steckdose ausrichten").clicked() {
                match self.align_kitchen(item.id) {
                    Ok(text) => self.note(text, false),
                    Err(reason) => self.note(reason, true),
                }
            }
            if item.kind == Kind::Wall && self.sink_at(item.id).is_ok()
                && ui.button("Spüle anschließen").on_hover_text("Entwurf mit je einem freien Übergabepunkt für Trinkwasser und Abwasser").clicked() {
                match self.connect_sink(item.id) {
                    Ok(text) => self.note(text, false),
                    Err(reason) => self.note(reason, true),
                }
            }
            if item.kind==Kind::Door || (item.kind==Kind::Window && self.book.walls.get(&item.host).is_some_and(|s|s.partition())) {
                let old=self.book.walls.get(&item.host).and_then(|s|s.opening_lintel(&item));
                ui.menu_button("Sturz",|ui| {
                    let key=ui.make_persistent_id(("sturz",item.id,self.revision.epoch()));
                    let mut mm=ui.data(|d| d.get_temp::<[u16;2]>(key)).or(old).unwrap_or([200,150]);
                    ui.strong("Sturzbereich · Entwurf");
                    for (n,title) in mm.iter_mut().zip(["Höhe","Auflager je Seite"]) {
                        ui.horizontal(|ui|{
                            ui.label(title);
                            ui.add(DragValue::new(n).range(1..=65535).suffix(" mm"));
                        });
                    }
                    ui.data_mut(|d|d.insert_temp(key,mm));
                    ui.small("Tragfähigkeit ungeprüft");
                    let change=if ui.button("Übernehmen").clicked() {Some(Some(mm))}
                        else if old.is_some() && ui.button("Entfernen").clicked() {Some(None)}
                        else {None};
                    if let Some(value)=change {
                        if let Err(e)=self.set_lintel(item.id,value) {self.note(e,true);}
                        ui.close_menu();
                    }
                });
            }
            if !self.perspective {
                ui.menu_button("Mehr", |ui| {
                    if item.kind.is_opening() && ui.button("Bauteilserie · B").clicked() {
                        ui.close_menu();
                        self.open_series(item.id);
                    }
                    if item.kind == Kind::Wall {
                        if ui.button("Versatz · O").clicked() {
                            ui.close_menu();
                            self.open_offset();
                        }
                        if ui.button("Trimmen und verbinden · Z").clicked() {
                            ui.close_menu();
                            self.open_join();
                        }
                    }
                    if ui.button("Detailserie · J").clicked() {
                        ui.close_menu();
                        self.open_campaign();
                    }
                });
            }
        });
        if item.kind == Kind::Wall {
            if self.book.house.is_some() {
                use crate::platte::boden::Foot;
                let old = self.book.feet.get(&item.id).copied();
                let mut next = old;
                ui.horizontal(|ui| {
                    ui.label("Wandfuß").on_hover_text(
                        "Tragend ist eine Planungsabsicht. Lastabtrag und Auflager sind ungeprüft.",
                    );
                    ComboBox::from_id_salt(("Aufstand", item.id))
                        .selected_text(old.map_or("Rohdecke · Auto", Foot::label))
                        .width(176.)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut next, None, "Rohdecke · Auto");
                            for foot in [Foot::Rohdecke, Foot::Estrich, Foot::Tragabsicht] {
                                ui.add_enabled_ui(
                                    !(old == Some(Foot::Tragabsicht) && foot == Foot::Estrich),
                                    |ui| {
                                        ui.selectable_value(&mut next, Some(foot), foot.label());
                                    },
                                )
                                .response
                                .on_disabled_hover_text(
                                    "Zuerst die Tragabsicht über Rohdecke aufheben.",
                                );
                            }
                        });
                });
                if next != old {
                    if let Err(e) = self.set_foot(item.id, next) {
                        self.note(e, true)
                    }
                }
                match target_height(&self.doc, &self.book, &item) {
                    Ok(z) if (z - item.height).abs() < 1e-7 => {
                        ui.colored_label(TEAL, "Wandkopf an UK Decke")
                            .on_hover_text(
                                "Geometrisch bündig. Kein Auflager- oder Tragfähigkeitsnachweis.",
                            );
                    }
                    Ok(z) => {
                        if ui
                            .button(format!(
                                "Bis UK Decke · {:+.0} mm",
                                (z - item.height) * 1000.
                            ))
                            .on_hover_text("Wandhöhe im Modell anpassen · Strg+Z zurück")
                            .clicked()
                        {
                            if let Err(e) = self.connect_top(item.id) {
                                self.note(e, true)
                            }
                        }
                    }
                    Err(e) => {
                        ui.colored_label(SUB, "Deckenrand prüfen").on_hover_text(e);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wandfuss_aufstand_und_verlauf() {
        use crate::platte::boden::Foot;
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        assert!(p.set_foot(1, Some(Foot::Estrich)).is_err());
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1., 1.5));
        p.place(Pt::new(5., 1.5));
        let id = p.doc.items.last().unwrap().id;
        p.set_foot(id, Some(Foot::Estrich)).unwrap();
        assert_eq!(p.book.feet[&id], Foot::Estrich);
        p.history(false);
        assert!(!p.book.feet.contains_key(&id));
        p.history(true);
        assert_eq!(p.book.feet[&id], Foot::Estrich);
    }
    #[test]
    fn aussenwand_erreicht_passenden_deckenrand() {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        let mut wall = find(&p.doc, 1).unwrap().clone();
        let height = wall.height;
        assert!(crate::schichten::passender_rand(&p.doc, &p.book, &wall));
        let mut changed = p.book.clone();
        let mut spec = crate::detail::Spec::for_wall(360.);
        spec.core += 10.;
        spec.insulation -= 10.;
        changed.walls.insert(1, spec);
        assert!(target_height(&p.doc, &changed, &wall).is_err());
        wall.height -= 0.12;
        let next =
            crate::anschluss::apply(&p.doc, &[Op::Set { item: wall.clone() }], p.linked).unwrap();
        p.try_commit_all(next, p.book.clone(), false).unwrap();
        p.connect_top(wall.id).unwrap();
        assert_eq!(find(&p.doc, wall.id).unwrap().height, height);
        p.history(false);
        assert_eq!(find(&p.doc, wall.id).unwrap(), &wall);
    }
    #[test]
    fn wall_head_tracks_geometry_and_undo() {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        let wall = p
            .doc
            .items
            .iter()
            .find(|i| i.kind == Kind::Wall && i.thick < 0.165 && target_height(&p.doc, &p.book, i).is_ok())
            .unwrap()
            .clone();
        let mut short = wall.clone();
        short.height -= 0.1;
        let next = crate::anschluss::apply(&p.doc, &[Op::Set { item: short }], p.linked).unwrap();
        p.try_commit_all(next, p.book.clone(), false).unwrap();
        let before = p.doc.clone();
        p.connect_top(wall.id).unwrap();
        assert_eq!(find(&p.doc, wall.id).unwrap().height, wall.height);
        let mut copy = p.book.house.clone().unwrap();
        let mut d = p.doc.clone();
        copy.resize(&mut d, 0, wall.height + 0.15).unwrap();
        assert_eq!(find(&d, wall.id).unwrap().height, wall.height + 0.15);
        p.history(false);
        assert_eq!(p.doc, before);
        p.section_at(&wall);
        assert!(p.section.panes.section_visible());
        assert!(p.profile().parts.iter().any(|part| part.wall == wall.id));
        let mut outside = wall.clone();
        outside.a = Pt::new(-100., -100.);
        assert!(target_height(&p.doc, &p.book, &outside).is_err());
    }
}
