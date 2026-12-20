use super::*;
fn fact(ui: &mut Ui, name: &str, v: impl Into<String>, ink: Color32) {
    let text = v.into();
    ui.horizontal(|ui| {
        ui.label(txt(name).size(13.5).color(SUB));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(bold(&text, 14.).color(ink)).truncate())
                .on_hover_text(&text);
        });
    });
}
fn title(ui: &mut Ui, s: &str) {
    ui.label(bold(s, 15.).color(NAVY));
}
fn hint(ui: &mut Ui, s: impl Into<String>) {
    ui.label(txt(s).size(13.3).color(SUB));
}
fn op(ui: &mut Ui, o: &Order) {
    title(ui, o.model.as_deref().unwrap_or("Maßauftrag"));
    hint(ui, &o.task);
    ui.label(bold(&o.describe(), 14.).color(TEAL));
    for v in o.explain() {
        hint(ui, v)
    }
}
fn result(ui: &mut Ui, g: &ResultSet, old: Option<&ResultSet>) {
    let before: f64 = g
        .targets
        .iter()
        .map(|q| {
            old.and_then(|b| b.targets.iter().find(|r| q.id == r.id))
                .map_or(q.original, |v| v.material)
        })
        .sum();
    let delta = g.volume() - before;
    fact(ui, "Ziele vorher", mass(before), INK);
    fact(ui, "Ziele nachher", mass(g.volume()), TEAL);
    fact(ui, "Änderung", mass(delta), INK);
    for v in &g.targets {
        ui.add_space(4.);
        title(ui, &format!("{} · {}", v.floor, v.name));
        let current = old.and_then(|b| b.targets.iter().find(|r| v.id == r.id));
        let from = current.map_or(v.original, |b| b.material);
        hint(
            ui,
            format!(
                "{} → {} · Änderung {}",
                mass(from),
                mass(v.material),
                mass(v.material - from)
            ),
        );
        if current.is_some_and(|s| s.result != v.result) && (v.material - from).abs() < 1e-10 {
            ui.label(
                txt("Geometrie geändert · gleiche Menge")
                    .size(13.5)
                    .color(TEAL),
            );
        }
        fact(ui, "Überschneidung", mass(v.overlap), INK);
        fact(ui, "Oberfläche", area(v.result.area), INK);
        if v.result.shells != 1 {
            fact(ui, "Getrennte Hüllen", v.result.shells.to_string(), RED)
        }
        hint(
            ui,
            format!("{} · {} Flächenstücke", v.id, v.result.faces.len()),
        );
    }
    ui.separator();
    title(ui, &format!("Werkzeug · {}", g.tool_name));
    hint(
        ui,
        format!(
            "{} · keine zusätzliche Materialposition",
            mass(g.tool_volume)
        ),
    );
    hint(ui, &g.tool);
    if let Some(q) = g.tracked {
        ui.separator();
        title(ui, "Gemerkte Kante");
        hint(ui, edge_name(q.key));
        fact(ui, "Länge", meter(length(&q)), TEAL);
        hint(ui, format!("A · {}", vector(q.start)));
        hint(ui, format!("B · {}", vector(q.end)));
    }
}
impl Pad {
    fn catalogue(&self) -> Vec<(String, String, usize, String)> {
        let mut rows = self
            .book
            .solids
            .0
            .iter()
            .filter_map(|(id, v)| {
                if self
                    .book
                    .cuts
                    .0
                    .iter()
                    .any(|(k, link)| k != &self.key && link.bodies().any(|i| i == id))
                {
                    return None;
                }
                let i = v.source(&self.book.sketches).ok()?.level(&self.book)?;
                let label = format!("{} · {}", self.book.level_name(i), v.name);
                Some((id.clone(), label, i, v.report()))
            })
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| a.2.cmp(&b.2).then(a.1.cmp(&b.1)));
        rows
    }
    fn pick(&mut self, ui: &mut Ui, plan: &Plan) {
        let rows = self.catalogue();
        if rows.len() < 2 {
            title(ui, "Zwei Ausgangskörper");
            hint(ui,"Ein Ziel nimmt die Änderung auf. Ein zweiter Körper gibt die Werkzeugform an. Beide brauchen eine Extrusion mit geraden Profilkanten.");
            if ui.button("Körper aus Profil").clicked() {
                self.ask(plan, Pending::Former)
            }
            hint(
                ui,
                "Bereits benutzte Körper findest du unter ihrer Verknüpfung.",
            );
            return;
        }
        title(ui, "Werkzeug");
        let text = rows
            .iter()
            .find(|r| r.0 == self.draft.q.tool)
            .map(|r| r.1.as_str())
            .unwrap_or("Werkzeug wählen");
        egui::ComboBox::from_id_salt("Schnittwerkzeug")
            .width(ui.available_width() - 2.)
            .truncate()
            .selected_text(text)
            .show_ui(ui, |ui| {
                for (id, name, _, desc) in &rows {
                    if ui
                        .selectable_label(id == &self.draft.q.tool, name)
                        .on_hover_text(format!("{desc}\n{id}"))
                        .clicked()
                    {
                        self.draft.q.tool = id.clone();
                        self.draft.q.targets.retain(|v| v != id);
                    }
                }
            });
        ui.add_space(3.);
        title(ui, "Ziele");
        if rows.len() > 7 {
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Geschoss, Name oder Kennung")
                    .desired_width(ui.available_width() - 8.),
            );
        }
        let query = self.search.to_lowercase();
        let show = |ui: &mut Ui| {
            for (id, name, _, desc) in &rows {
                if *id == self.draft.q.tool
                    || !query.is_empty()
                        && !name.to_lowercase().contains(&query)
                        && !id.to_lowercase().contains(&query)
                {
                    continue;
                }
                let mut selected = self.draft.q.targets.contains(id);
                if ui
                    .checkbox(&mut selected, name)
                    .on_hover_text(format!("{desc}\n{id}"))
                    .changed()
                {
                    if selected {
                        self.draft.q.targets.push(id.clone())
                    } else {
                        self.draft.q.targets.retain(|s| s != id)
                    }
                }
            }
        };
        ScrollArea::vertical()
            .id_salt("Schnitt · Ziele")
            .max_height(122.)
            .auto_shrink([false, true])
            .show(ui, show);
        if self.draft.q.targets.len() > 2 {
            hint(ui, format!("{} gewählt", self.draft.q.targets.len()))
        }
    }
    fn edges(&mut self, ui: &mut Ui) {
        let marked = self.draft.q.reference.clone();
        if let Some(v) = marked {
            title(ui, "Gemerkte Kante");
            hint(ui, edge_name(v.key));
            if let Ok(q) = self.view.result() {
                if let Some(seg) = q.tracked {
                    fact(ui, "Länge", meter(length(&seg)), TEAL);
                    hint(ui, format!("A · {}", vector(seg.start)));
                    hint(ui, format!("B · {}", vector(seg.end)));
                }
            }
            if ui.button("Bezug lösen").clicked() {
                self.draft.q.reference = None;
                self.view.edge = None;
                self.active_edge = None;
                self.clear()
            }
            return;
        }
        let Ok(res) = self.view.result() else { return };
        let Some(row) = res.targets.get(self.view.index) else {
            return;
        };
        let mut list = row.result.edges.clone();
        if list.is_empty() {
            return;
        }
        list.sort_by_key(|s| {
            let hit = s.key.pair.iter().any(|r| r.tool)
                && s.key
                    .pair
                    .iter()
                    .any(|r| !r.tool && r.surface == Surface::Top);
            (!hit, s.key)
        });
        let Some(mut item) = list
            .iter()
            .find(|s| self.active_edge == Some(s.key))
            .copied()
            .or_else(|| list.first().copied())
        else {
            return;
        };
        title(ui, "Kantenbezug");
        hint(ui, format!("{} · {}", row.floor, row.name));
        egui::ComboBox::from_id_salt("Schnittkante")
            .width(ui.available_width() - 2.)
            .truncate()
            .selected_text(edge_name(item.key))
            .show_ui(ui, |ui| {
                for s in &list {
                    if ui
                        .selectable_label(item.key == s.key, edge_name(s.key))
                        .on_hover_text(format!("{} · {}", meter(length(s)), vector(s.start)))
                        .clicked()
                    {
                        item = *s;
                        self.active_edge = Some(item.key);
                        self.view.edge = Some(item);
                        self.view.stage = Stage::Result
                    }
                }
            });
        fact(ui, "Länge", meter(length(&item)), TEAL);
        ui.horizontal_wrapped(|ui| {
            if ui.button("In 3D zeigen").clicked() {
                self.view.edge = Some(item);
                self.view.stage = Stage::Result;
                self.view.mode = Mode::Space;
                self.side = false;
            }
            if ui.button("Kante merken").clicked() {
                if let Err(e) = self.target_edge(item.key) {
                    self.error = e
                }
            }
        });
    }
    fn edit(&mut self, ui: &mut Ui, plan: &Plan) {
        title(ui, "Verfahren");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            for k in [
                Operation::Difference,
                Operation::Union,
                Operation::Intersection,
            ] {
                ui.selectable_value(&mut self.draft.q.operation, k, caption(k));
            }
        });
        ui.add_space(5.);
        self.pick(ui, plan);
        if self.draft.q.tool.is_empty() && self.draft.q.targets.is_empty() {
            return;
        }
        ui.separator();
        title(ui, "Werkzeugversatz in mm");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            let w = ((ui.available_width() - 74.) / 3.).clamp(55., 126.);
            for (n, key) in ["X", "Y", "Z"].into_iter().enumerate() {
                ui.label(txt(key).size(13.).color(SUB));
                ui.add(
                    TextEdit::singleline(&mut self.draft.delta[n])
                        .id_salt(("Verschneidung", key))
                        .desired_width(w - 8.)
                        .char_limit(20),
                );
            }
        });
        hint(
            ui,
            "Ab dem Quellprofil · X rechts, Y nach unten, Z nach oben",
        );
        if let Some(q) = &self.draft.q.origin {
            let phrase = format!("Ursprünglicher Auftrag · {}", q.describe());
            ui.label(txt(phrase).size(13.).color(TEAL));
        }
        ui.separator();
        title(ui, "Material");
        match self.view.result() {
            Ok(g) => {
                fact(ui, "Ausgangsform", mass(g.original()), INK);
                fact(ui, "Ergebnis", mass(g.volume()), TEAL);
                fact(ui, "Änderung", mass(g.volume() - g.original()), INK);
                if let Err(e) = g.require_material(self.draft.q.operation) {
                    ui.colored_label(RED, e);
                }
                for (i, q) in g.targets.iter().enumerate() {
                    if ui
                        .selectable_label(
                            i == self.view.index,
                            format!("{} · {} · {}", q.floor, q.name, mass(q.material)),
                        )
                        .on_hover_text(q.report())
                        .clicked()
                    {
                        self.view.index = i;
                        self.view.edge = None;
                        self.active_edge = None;
                        self.view.fraction = 0.5;
                        ui.ctx().request_repaint();
                        break;
                    }
                }
            }
            Err(e) => {
                ui.colored_label(RED, e);
            }
        }
        ui.separator();
        self.edges(ui);
        ui.separator();
        title(ui, "Bezeichnung");
        ui.add(
            TextEdit::singleline(&mut self.draft.q.name)
                .char_limit(80)
                .desired_width(ui.available_width() - 8.),
        );
        if self.book.cuts.0.contains_key(&self.key) {
            ui.add_space(7.);
            if ui.button("Verknüpfung lösen …").clicked() {
                if let Err(e) = self.prepare(plan, true) {
                    self.error = e
                }
            }
        }
    }

    fn prompt(&mut self, ui: &mut Ui, plan: &mut Plan) {
        if let Some(q) = &self.offer {
            op(ui, q);
            ui.separator();
            title(ui, "Ergebnis des Auftrags");
            match self.proposed().and_then(|v| v.calculate(&self.book)) {
                Ok(g) => {
                    let old = self
                        .draft
                        .build()
                        .and_then(|v| v.calculate(&self.book))
                        .ok();
                    result(ui, &g, old.as_ref())
                }
                Err(e) => {
                    ui.colored_label(RED, e);
                }
            }
            return;
        }
        if self.remote.open() {
            let data = self.packet(plan);
            if let Err(e) = self.remote.show(ui, &plan.konto, data) {
                self.error = e;
                self.remote.cancel()
            }
            return;
        }
        title(ui, "Lage und Verfahren");
        hint(ui,"Markierte Ziele und Werkzeug bleiben erhalten. Alle Versatzwerte beziehen sich auf die ursprüngliche Werkzeuglage.");
        ui.add_enabled(
            !self.voice && self.job.is_none(),
            TextEdit::multiline(&mut self.task)
                .desired_rows(5)
                .desired_width(ui.available_width() - 7.)
                .char_limit(580)
                .hint_text(eingabe::EXAMPLE),
        );
        if let Some(job) = &self.job {
            ui.spinner();
            hint(
                ui,
                format!("Lokale Zuordnung · {} s", job.begin.elapsed().as_secs()),
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.voice, Button::new("Beispieltext"))
                .clicked()
            {
                self.task = eingabe::EXAMPLE.into();
                self.clear()
            }
            if ui
                .add_enabled(
                    !self.voice && plan.dictation.is_none(),
                    Button::new(if self.voice {
                        "Hört zu …"
                    } else {
                        "Diktieren"
                    }),
                )
                .clicked()
            {
                plan.dictate(ui.ctx());
                self.voice = plan.dictation.is_some()
            }
        });
        hint(
            ui,
            "Mit X, Y und Z vor dem Wert direkt prüfen. Fehlende Achsen bleiben unverändert.",
        );
        ui.separator();
        title(ui, "Freier Auftrag");
        hint(ui,"Die lokale KI ordnet drei Maße in mm den Achsen zu. Sie erhält nur Auftrag und Maßangaben.");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.voice, Button::new("Freies Beispiel"))
                .clicked()
            {
                self.task = eingabe::LIVE.into();
                self.clear()
            }
            if ui
                .add_enabled(!self.voice, Button::new("Lokale KI beauftragen"))
                .clicked()
            {
                if let Err(e) = self.local(plan, ui.ctx()) {
                    self.error = e
                }
            }
            if ui
                .add_enabled(
                    !self.voice && self.job.is_none(),
                    Button::new("ChatGPT-Freigabe prüfen"),
                )
                .clicked()
            {
                self.clear();
                let data = self.packet(plan);
                if let Err(e) = data.and_then(|q| self.remote.stage(&plan.konto, q)) {
                    self.error = e
                }
            }
        });
    }
    fn review(&self, ui: &mut Ui, r: &Receipt) {
        if let (Some(q), Some(g)) = (&r.after, &r.result) {
            title(ui, &q.name);
            if let Some(a) = &r.before {
                hint(ui, format!("Bisher · {}", a.report()))
            }
            if let Some(o) = &q.origin {
                ui.separator();
                op(ui, o);
                if o.operation != q.operation || o.offset != q.offset {
                    ui.label(bold("Manuell korrigiert", 14.).color(TEAL));
                }
            }
            hint(
                ui,
                format!(
                    "Zur Übernahme · {} · Δ {}",
                    caption(q.operation),
                    vector(q.offset)
                ),
            );
            if !r.add.solids.is_empty() {
                hint(
                    ui,
                    format!(
                        "Zusätzlich anlegen · {} Körper und {} Profile",
                        r.add.solids.len(),
                        r.add.sketches.len()
                    ),
                );
            }
            if let Some(a) = &r.before {
                for id in a.bodies().filter(|s| !q.bodies().any(|k| k == *s)) {
                    if let Ok(v) = part(&self.book, id) {
                        hint(ui, format!("Wieder als eigene Form · {}", v.name))
                    }
                }
            }
            ui.separator();
            result(ui, g, r.old.as_ref());
        } else if let Some(q) = &r.old {
            title(ui, "Verknüpfung lösen");
            hint(ui,"Alle Ausgangskörper werden wieder einzeln in ihrer ursprünglichen Lage sichtbar. Die Profilzeichnungen bleiben erhalten.");
            for v in &q.targets {
                hint(
                    ui,
                    format!("{} · {} → {}", v.name, mass(v.material), mass(v.original)),
                )
            }
            title(ui, "Wieder einzeln");
            hint(ui, format!("{} · {}", q.tool_name, mass(q.tool_volume)));
            if q.tracked.is_some() {
                hint(ui, "Der Bezug auf die Schnittkante entfällt.")
            }
        }
        ui.separator();
        hint(ui, format!("Stand {} · {}", self.revision, r.key));
    }
    pub(super) fn panel(&mut self, ui: &mut Ui, plan: &mut Plan, w: f32, h: f32) {
        ui.set_width(w);
        ScrollArea::vertical()
            .id_salt((
                "Schnitt",
                self.review.is_some(),
                self.prompt,
                self.offer.is_some(),
                self.remote.open(),
                &self.key,
            ))
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width((ui.available_width() - 9.).max(122.));
                if let Some(q) = &self.review {
                    self.review(ui, q)
                } else if self.prompt {
                    self.prompt(ui, plan)
                } else {
                    self.edit(ui, plan)
                }
                if !self.error.is_empty() {
                    ui.colored_label(RED, &self.error);
                }
                ui.add_space(13.);
            });
    }
}
