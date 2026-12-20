//! Innenfenster in einer eingerichteten, geschichteten Küchenwand.
use super::*;
use crate::{kern::Op, netze::Crossings, schichten};

impl Plan {
    fn kitchen_windows(&self, w: &Item) -> Vec<(Item, [u16; 5])> {
        let Some(s) = self.book.walls.get(&w.id) else {
            return vec![];
        };
        let mm = |x: f64| (x * 1000.).round() as u16;
        self.doc
            .items
            .iter()
            .filter(|o| o.kind == Kind::Window && o.host == w.id)
            .filter_map(|o| {
                let [h, b] = s.opening_lintel(o)?;
                Some((
                    o.clone(),
                    [mm(o.a.dist(o.b)), mm(o.height), mm(o.sill), h, b],
                ))
            })
            .collect()
    }
    pub(crate) fn window_command(&mut self, line: &str) -> Result<String, String> {
        let wall = self.section_wall().ok_or("Küchenwand auswählen.")?;
        let all = self.kitchen_windows(wall);
        let (o, mut dims) = match all.as_slice() {
            [one] => one.clone(),
            _ => all
                .iter()
                .find(|(o, _)| Some(o.id) == self.sel)
                .cloned()
                .ok_or("Ein Innenfenster mit Sturz auswählen.")?,
        };
        if line == "schnitt durch das innenfenster" {
            if self.drag.is_some()
                || self.proposal.is_some()
                || self.anchor.is_some()
                || self.group_active()
                || self.section.panes.placing()
            {
                return Err("Laufenden Zeichenschritt zuerst beenden.".into());
            }
            self.section_at(&o);
            if !matches!(self.book.section_links.get(""),Some(crate::querschnitt::Link::Element{id,..}) if *id==o.id)
            {
                return Err("Schnittbezug konnte nicht übernommen werden.".into());
            }
            return Ok(format!("Schnitt A–A · Innenfenster #{}", o.id));
        }
        let (index, number) = ["breite", "höhe", "brüstung", "sturzhöhe", "auflager"]
            .iter()
            .enumerate()
            .find_map(|(i, name)| {
                line.strip_prefix(&format!("innenfenster {name} "))
                    .map(|n| (i, n))
            })
            .ok_or("Zum Beispiel „Innenfenster Breite 80 cm“.")?;
        let (value, scale) = if let Some(n) = number.strip_suffix("mm") {
            (n, 1)
        } else if let Some(n) = number.strip_suffix("cm") {
            (n, 10)
        } else {
            return Err("Maß in mm oder cm angeben.".into());
        };
        dims[index] = value
            .trim()
            .parse::<u16>()
            .ok()
            .and_then(|v| v.checked_mul(scale))
            .filter(|v| *v > 0 && *v <= 6000)
            .ok_or("Ganze Millimeter oder Zentimeter bis 6 m angeben.")?;
        self.window_change(dims, Some(o))
    }
    pub(super) fn interior_window_menu(&mut self, ui: &mut Ui, w: &Item) {
        if self
            .book
            .network
            .appliance_for(w.id, self.book.index())
            .is_none()
        {
            return;
        }
        ui.menu_button("Innenfenster", |ui| {
            let all = self.kitchen_windows(w);
            let current = all
                .iter()
                .find(|(o, _)| Some(o.id) == self.sel)
                .or_else(|| all.first());
            let mut selected = current.map(|(o, _)| o.id);
            if all.len() > 1 {
                for (o, _) in &all {
                    if ui
                        .selectable_label(selected == Some(o.id), format!("Fenster #{}", o.id))
                        .clicked()
                    {
                        self.select(Some(o.id));
                        selected = Some(o.id);
                    }
                }
            }
            let old = all.iter().find(|(o, _)| Some(o.id) == selected);
            let initial = old.map_or([900, 800, 1250, 200, 150], |(_, dims)| *dims);
            let key = ui.make_persistent_id((
                "Innenfenster",
                w.id,
                selected,
                initial,
                self.revision.epoch(),
            ));
            let mut dims = ui.data(|d| d.get_temp::<[u16; 5]>(key)).unwrap_or(initial);
            for (dim, title) in dims.iter_mut().zip([
                "Breite",
                "Höhe",
                "Brüstung ab FFB",
                "Sturzhöhe",
                "Auflager je Seite",
            ]) {
                ui.horizontal(|ui| {
                    ui.add(DragValue::new(dim).range(1..=6000).suffix(" mm"));
                    ui.label(title);
                });
            }
            ui.data_mut(|d| d.insert_temp(key, dims));
            ui.small("Entwurf über der Arbeitsplatte · Tragfähigkeit ungeprüft");
            if let Some((o, _)) = old {
                if ui
                    .button(format!("Schnitt durch Fenster #{}", o.id))
                    .clicked()
                {
                    self.select(Some(o.id));
                    if let Err(e) = self.window_command("schnitt durch das innenfenster") {
                        self.note(e, true);
                    }
                    ui.close_menu();
                }
            }
            if ui
                .add_enabled(
                    old.is_none() || initial != dims,
                    Button::new(if old.is_some() {
                        "Fenster ändern"
                    } else {
                        "Fenster einsetzen"
                    }),
                )
                .clicked()
            {
                match self.window_change(dims, old.map(|(o, _)| o.clone())) {
                    Ok(msg) => {
                        ui.data_mut(|d| d.remove::<[u16; 5]>(key));
                        self.note(msg, false);
                        ui.close_menu();
                    }
                    Err(e) => self.note(e, true),
                }
            }
        });
    }

    pub(crate) fn interior_window(&mut self, dims: [u16; 5]) -> Result<String, String> {
        self.window_change(dims, None)
    }

    fn window_change(
        &mut self,
        [width, height, sill, header, bearing]: [u16; 5],
        old: Option<Item>,
    ) -> Result<String, String> {
        if self.proposal.is_some()
            || self.drag.is_some()
            || self.group_active()
            || self.anchor.is_some()
            || self.section.panes.placing()
        {
            return Err("Laufenden Zeichenschritt zuerst beenden.".into());
        }
        let wall = self.section_wall().ok_or("Küchenwand auswählen.")?.clone();
        let ix = self.book.index();
        let id = wall.id;
        let key = self
            .book
            .network
            .appliance_for(id, ix)
            .ok_or("Küchenzeile zuerst an einer eindeutigen Steckdose ausrichten.")?;
        let row = self
            .book
            .volumes
            .furniture
            .iter()
            .find(|f| f.id == key && f.ix(&self.book) == Some(ix))
            .ok_or("Küchenzeile fehlt.")?;
        let (at, u, half, _, _) = row
            .installation_zone(true)
            .ok_or("Gerätenische nicht eindeutig.")?;
        let mut spec = self
            .book
            .walls
            .get(&id)
            .filter(|s| s.partition() && self.book.types.typed_wall(id).is_none())
            .ok_or("Freie mehrschichtige Innenwand auswählen.")?
            .clone();
        for (port, _) in self.book.network.sections_on_wall(id, ix) {
            if let Some(reason) = self.book.network.module_problem(port, &self.book) {
                return Err(reason);
            }
        }
        let mm = |x: u16| f64::from(x) * 0.001;
        if mm(sill) < row.offset + row.size[2] + 0.03 {
            return Err("Brüstung mindestens 30 mm über der Arbeitsplatte vorsehen.".into());
        }
        if mm(sill) + mm(height) + mm(header) > wall.height + 1e-8 {
            return Err("Sturz reicht über den Wandkopf.".into());
        }
        if let Some(existing) = old.as_ref().and_then(|o| self.book.windows.get(&o.id)) {
            spec = existing.clone();
        } else {
            spec.frame = 70.;
            spec.recess = (spec.total() - spec.frame) * 0.5;
            spec.gap = 10.;
            spec.glass = 24.;
            spec.overlap = 0.;
        }
        spec.dimensions(
            (wall.height * 1000.) as f32,
            Some((f32::from(width), f32::from(height))),
        )?;
        // Beginn am Ende der Gerätenische, längs der Zeile. Nicht still auf die andere Seite wechseln.
        let middle = old
            .as_ref()
            .map_or_else(|| at + u * (half + mm(width) * 0.5), |o| (o.a + o.b) * 0.5);
        if !row.along_worktop(middle, mm(width) * 0.5) {
            return Err("Fenster ragt über das Ende der Küchenzeile hinaus.".into());
        }
        let existing = old.as_ref().map(|o| o.id);
        let mut window = if let Some(mut item) = old {
            let delta = (item.b - item.a) * (mm(width) * 0.5 / item.a.dist(item.b));
            item.a = middle - delta;
            item.b = middle + delta;
            item
        } else {
            crate::kern::opening(&self.doc, id, middle, Kind::Window, mm(width))?
        };
        window.sill = mm(sill);
        window.height = mm(height);
        let op = if existing.is_some() {
            Op::Set { item: window }
        } else {
            Op::Add { item: window }
        };
        let draft = crate::anschluss::apply(&self.doc, &[op], self.linked)?;
        let d = self.checked_plan(draft)?;
        let added = d
            .items
            .iter()
            .find(|o| {
                o.kind == Kind::Window
                    && o.host == id
                    && existing.map_or_else(|| find(&self.doc, o.id).is_none(), |key| key == o.id)
            })
            .ok_or("Fensterkennung nicht eindeutig.")?;
        let no = added.id;
        let mut b = self.book.clone();
        b.sync(&d);
        b.windows.insert(no, spec);
        b.walls
            .get_mut(&id)
            .ok_or("Wandaufbau fehlt.")?
            .set_door_lintel(no, Some([header, bearing]));
        b.walls[&id].range()?;
        let openings = d
            .items
            .iter()
            .filter(|o| o.host == id && o.kind.is_opening())
            .collect::<Vec<_>>();
        let parts = schichten::stuerze(&d, &b, &wall, &openings);
        if openings.iter().any(|o| {
            b.walls[&id].opening_lintel(o).is_some() && !parts.iter().any(|t| t.tuer == Some(o.id))
        }) {
            return Err("Auflager oder Nachbaröffnung lässt keinen vollständigen Sturz zu.".into());
        }
        let part = parts
            .iter()
            .find(|t| t.tuer == Some(no))
            .ok_or("Kein Sturzbereich.")?;
        if schichten::rahmen_an(&wall, &b, added).is_none() {
            return Err("Rahmen passt nicht in den Wandaufbau.".into());
        }
        for (label, hits) in [
            ("Fenster", Crossings::scan(&b, &wall, &[added])),
            ("Sturz", Crossings::lintel(&b, &wall, part)),
        ] {
            if hits.count > 0 || hits.unresolved > 0 {
                return Err(format!(
                    "{label} · {} Leitungstreffer, {} ungeklärt. Trasse prüfen.",
                    hits.count, hits.unresolved
                ));
            }
        }
        let report=format!("Innenfenster #{no} · {width} × {height} mm · Brüstung {sill} mm · Sturz {:.0} × {header} mm · beidseitig {bearing} mm Auflager · {:.4} m³ · unbemessen",
            part.polygon[0].dist(part.polygon[1])*1000.,part.volumen());
        self.commit_floor_drawing(d, b, ix, Some((id, false)))?;
        Ok(report)
    }
}
