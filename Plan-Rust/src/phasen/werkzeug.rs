use super::*;
pub(super) enum Action {
    Draw(Tool),
    Remove(String, u64),
    Undo,
}
impl Plan {
    pub(super) fn phase_tools(
        &self,
        ui: &mut Ui,
        e: &mut Editor,
        live: &Baseline,
    ) -> Option<Action> {
        let mut op = None;
        if let Some((key, rev)) = &e.remove {
            let key = key.clone();
            let rev = *rev;
            ui.horizontal_wrapped(|ui| {
                if let Some((_, f, i)) = Index::new(live).items.get(key.as_str()).copied() {
                    let children = f
                        .doc
                        .items
                        .iter()
                        .filter(|v| v.host == i.id)
                        .map(|v| v.id.to_string())
                        .collect::<Vec<_>>();
                    ui.label(format!(
                        "{} {} entfernen{}",
                        name(i.kind),
                        i.id,
                        if children.is_empty() {
                            String::new()
                        } else {
                            format!(" · einschließlich Öffnungen {}", children.join(", "))
                        }
                    ));
                    if ui.button("Entfernen bestätigen").clicked() {
                        op = Some(Action::Remove(key, rev))
                    }
                }
                if ui.button("Abbrechen").clicked() {
                    e.remove = None;
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Umbau zeichnen").clicked() {
                    op = Some(Action::Draw(Tool::Select))
                }
                for (title, k) in [
                    ("+ Wand", Kind::Wall),
                    ("+ Tür", Kind::Door),
                    ("+ Fenster", Kind::Window),
                ] {
                    if ui.button(title).clicked() {
                        op = Some(Action::Draw(Tool::Draw(k)))
                    }
                }
                if let Some(key) = &e.selected {
                    if let Some((ix, _, v)) = Index::new(live).items.get(key.as_str()).copied() {
                        let old = Index::new(&self.book.phases);
                        let label = if !old.items.contains_key(key.as_str()) {
                            "Neue Planung löschen"
                        } else if v.kind.is_opening() {
                            "Öffnung schließen"
                        } else {
                            "Abbruch planen"
                        };
                        if ix == e.ix && ui.button(label).clicked() {
                            e.remove = Some((key.clone(), self.revision.epoch()));
                        }
                    }
                }
                if ui.button("Rückgängig").clicked() {
                    op = Some(Action::Undo)
                }
            });
        }
        op
    }
    pub(super) fn phase_action(&mut self, e: &mut Editor, op: Action) -> Result<bool, String> {
        self.floor_change_ready()?;
        if self.book.phases.is_empty() {
            return Err("Zuerst Bestand festhalten.".into());
        }
        if e.ix != self.book.index() && !self.switch_floor(e.ix) {
            return Err("Geschoss im Projekt nicht mehr vorhanden.".into());
        }
        match op {
            Action::Draw(t) => {
                self.tool(t);
                self.fit = true;
                self.note(
                    "Umbau · Gelb = Abbruch, Rot = Neubau. Vergleich unter Bestand und Umbau.",
                    false,
                );
                return Ok(true);
            }
            Action::Remove(key, rev) => {
                if rev != self.revision.epoch() || e.selected.as_ref() != Some(&key) {
                    return Err("Auswahl oder Planstand geändert. Erneut prüfen.".into());
                }
                let d = Baseline::read(&self.doc, &self.book);
                let (ix, _, v) = Index::new(&d)
                    .items
                    .get(key.as_str())
                    .copied()
                    .ok_or("Bauteil fehlt.")?;
                if ix != e.ix {
                    return Err("Geschosszuordnung prüfen.".into());
                }
                let next = kern::apply(&self.doc, &[kern::Op::Delete { id: v.id }])?;
                self.commit_drawing(next)?;
                e.note = format!(
                    "{} {} im Zielplan entfernt. Bestandsreferenz bleibt erhalten.",
                    name(v.kind),
                    v.id
                );
            }
            Action::Undo => {
                if !self.apply_step(false)? {
                    return Err("Keine Änderung zum Zurücknehmen.".into());
                }
                e.note = "Letzte Projektänderung zurückgenommen.".into();
                e.ix = self.book.index();
            }
        }
        e.stage = Some(if self.book.phases.is_empty() {
            Stock
        } else {
            Compare
        });
        e.selected = None;
        e.remove = None;
        Ok(false)
    }
    pub(crate) fn phase_overlay(&self, p: &Painter, d: &Doc, o: Pos2, s: f32) {
        if !self.phases.overlay || self.book.phases.is_empty() {
            return;
        }
        let live = Baseline::read(d, &self.book);
        let report = Report::compare(&self.book.phases, &live);
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * s;
        for v in report
            .shown(self.book.index(), Compare)
            .filter(|v| v.stage != Stock)
        {
            let i = &v.item;
            let line = [map(i.a), map(i.b)];
            let color = v.stage.color();
            if i.kind == Kind::Wall {
                p.line_segment(
                    line,
                    Stroke::new((i.thick as f32 * s * 0.68).max(2.), color),
                );
            } else if v.cut {
                p.extend(Shape::dashed_line(&line, Stroke::new(2_f32, color), 5., 4.));
            } else if i.kind.is_opening() {
                p.line_segment(line, Stroke::new(5_f32, color));
            } else {
                p.circle_filled(line[0], 4., color);
            }
        }
        for (stage, _, u) in report.balkonumrisse(self.book.index(), Compare).filter(|b| b.0 != Stock) {
            p.add(Shape::line(u.into_iter().map(map).collect(), Stroke::new(2.5_f32, stage.color())));
        }
    }
}
