//! Schnitte direkt am Anschluss wählen, ohne das Zeichenfenster neu einzuteilen.
use super::*;
use crate::querschnitt::Link;

impl Plan {
    pub(crate) fn section_wall(&self) -> Option<&Item> {
        let id = match self.sel {
            Some(id) => id,
            None => match self.book.section_links.get("")? {
                Link::Element { id, .. } | Link::Anschluss { id, .. } => *id,
                _ => return None,
            },
        };
        let item=find(&self.doc,id)?;
        let wall=if item.kind.is_opening() {find(&self.doc,item.host)?}else{item};
        (wall.kind==Kind::Wall).then_some(wall)
    }

    fn set_port_cut(&mut self, wall: &Item, id: Option<u32>) -> Result<(), String> {
        if self.proposal.is_some()
            || self.drag.is_some()
            || self.section.panes.placing()
            || self.anchor.is_some()
            || self.group_active()
        {
            return Err("Laufenden Zeichenschritt zuerst beenden.".into());
        }
        let selection = self.sel;
        self.section_through(wall, id);
        self.select(selection);
        match (self.book.section_links.get(""), id) {
            (Some(Link::Element { id, .. }), None) if *id == wall.id => Ok(()),
            (Some(Link::Anschluss { id, point, .. }), Some(p)) if *id == wall.id && p == *point => {
                Ok(())
            }
            _ => Err("Schnittbezug konnte nicht übernommen werden.".into()),
        }
    }

    pub(crate) fn connection_command(&mut self, service: &str) -> Result<String, String> {
        let wall = self
            .section_wall()
            .cloned()
            .ok_or("Wand mit Anschluss auswählen.")?;
        let ports = self
            .book
            .network
            .sections_on_wall(wall.id, self.book.index());
        let mut matches = ports
            .iter()
            .filter(|(id, _)| self.book.network.section_service(*id) == Some(service));
        let (id, name) = matches
            .next()
            .ok_or("Kein passender Anschluss an dieser Wand.")?;
        if matches.next().is_some() {
            return Err("Mehrere Anschlüsse. Im Menü Anschlüsse die Nummer wählen.".into());
        }
        self.set_port_cut(&wall, Some(*id))?;
        Ok(format!("Schnitt A–A · {name} · Wand #{}", wall.id))
    }

    pub(super) fn connection_sections(&mut self, ui: &mut Ui) {
        if ui.available_width() < 44. {
            return;
        }
        let Some(wall) = self.section_wall().cloned() else {
            return;
        };
        let ports = self
            .book
            .network
            .sections_on_wall(wall.id, self.book.index());
        if ports.is_empty() && !(self.book.walls.get(&wall.id).is_some_and(|s|s.partition()) &&
            self.doc.items.iter().any(|o|o.kind==Kind::Door && o.host==wall.id)) {
            return;
        }
        let current = match self.book.section_links.get("") {
            Some(Link::Anschluss { id, point, .. }) if *id == wall.id => Some(Some(*point)),
            Some(Link::Element { id, .. }) if *id == wall.id => Some(None),
            _ => None,
        };
        let active = ports.iter().find(|(id, _)| current == Some(Some(*id)));
        let title = if ui.available_width() < 125. {
            "A–A"
        } else {
            active.map_or("Anschlüsse", |(_, s)| s.as_str())
        };
        let trouble = ports
            .iter()
            .filter_map(|(id, _)| self.book.network.module_problem(*id, &self.book))
            .collect::<Vec<_>>();
        let caption = if trouble.is_empty() {
            RichText::new(title)
        } else {
            RichText::new(format!("! {title}")).color(RED)
        };
        ui.menu_button(caption, |ui| {
            self.threshold_menu(ui,&wall);
            self.interior_window_menu(ui,&wall);
            if self.book.network.appliance_for(wall.id,self.book.index()).is_some(){
                ui.menu_button("Kühlschrank",|ui|{
                    for (label,cut) in [("Steckdose planen oder nachführen",false),("Schnitt durch Steckdose",true)]{
                        if ui.button(label).clicked(){
                            match self.fridge_command(cut){
                                Ok(msg)=>self.note(msg,false),
                                Err(e)=>self.note(e,true),
                            }
                            ui.close_menu();
                        }
                    }
                });
                ui.menu_button("Küchentür",|ui|{
                    ui.small("Zeile anpassen · Kühlschrank umstellen");
                    ui.small("Spülenanschlüsse nachführen · Sturz unbemessen");
                    for width in [900,850,800] {
                        if ui.button(format!("Tür {width} × 2100 mm einsetzen")).clicked(){
                            match self.kitchen_door(width){
                                Ok(msg)=>self.note(msg,false),
                                Err(e)=>self.note(e,true),
                            }
                            ui.close_menu();
                        }
                    }
                });
            }
            let list = std::iter::once((None, "Wandmitte"))
                .chain(ports.iter().map(|(id, s)| (Some(*id), s.as_str())));
            for (id, label) in list {
                let issue = id.and_then(|key| self.book.network.module_problem(key, &self.book));
                let text = if issue.is_some() {
                    RichText::new(format!("! {label}")).color(RED)
                } else {
                    RichText::new(label)
                };
                let mut row = ui.selectable_label(current == Some(id), text);
                if let Some(reason) = issue {
                    row = row.on_hover_text(reason);
                }
                if row.clicked() {
                    if let Err(e) = self.set_port_cut(&wall, id) {
                        self.note(e, true);
                    }
                    ui.close_menu();
                }
            }
        })
        .response
        .on_hover_text(if trouble.is_empty() {
            format!("Schnitt durch Anschlüsse an Wand #{}", wall.id)
        } else {
            trouble.join("\n")
        });
    }
}
