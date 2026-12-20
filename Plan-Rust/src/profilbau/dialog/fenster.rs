use super::*;
fn primary(ui: &mut Ui, w: f32, title: &str, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| button(ui, w, title, true))
        .inner
        .clicked()
}
impl Pad {
    pub(super) fn example_buttons(&mut self, ui: &mut Ui, plan: &Plan) {
        ui.horizontal_wrapped(|ui| {
            for (i, s) in ["Terrasse", "Sitzring", "Gartenkante"]
                .into_iter()
                .enumerate()
            {
                if ui.button(s).clicked() {
                    self.ask(plan, Pending::Example(i))
                }
            }
        });
    }
    fn headline(&mut self, ui: &mut Ui, plan: &Plan, w: f32) {
        let edit = self.review.is_none() && !self.prompt;
        ui.horizontal(|ui| {
            ui.set_height(32.);
            ui.label(bold(
                if self.narrow {
                    "Profilkörper"
                } else {
                    "Körper aus Profil"
                },
                20.,
            ));
            if !self.narrow {
                ui.label(txt(plan.book.level_name(self.level)).size(13.));
            }
            if edit {
                let name = self
                    .key
                    .as_ref()
                    .and_then(|k| plan.book.solids.0.get(k))
                    .map(|d| d.name.as_str())
                    .unwrap_or("Neuer Körper");
                let mut change = None;
                egui::ComboBox::from_id_salt("Profilkörper · Bestand")
                    .truncate()
                    .width(if self.narrow {
                        (w - 346.).clamp(112., 225.)
                    } else {
                        223.
                    })
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(self.key.is_none(), "Neuer Körper")
                            .clicked()
                        {
                            change = Some(Pending::New)
                        }
                        for (k, v) in plan
                            .book
                            .solids
                            .0
                            .iter()
                            .filter(|(_, v)| v.source(&self.profiles).is_ok())
                        {
                            if ui
                                .selectable_label(self.key.as_ref() == Some(k), &v.name)
                                .on_hover_text(v.report())
                                .clicked()
                            {
                                change = Some(Pending::Choose(k.clone()))
                            }
                        }
                    });
                if let Some(q) = change {
                    self.ask(plan, q)
                }
            } else if self.review.is_some() {
                ui.label(bold("Prüfung", 15.).color(TEAL));
            } else {
                ui.label(bold("Auftrag", 15.).color(TEAL));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.narrow {
                    ui.selectable_value(
                        &mut self.side,
                        true,
                        if self.review.is_some() {
                            "Freigabe"
                        } else if self.prompt {
                            "Auftrag"
                        } else {
                            "Maße"
                        },
                    );
                    ui.selectable_value(&mut self.side, false, "Ansicht");
                } else if edit {
                    if ui
                        .add_enabled(
                            !self.draft.base.sketch.is_empty(),
                            Button::new("Auftrag eingeben"),
                        )
                        .clicked()
                    {
                        self.prompt = true;
                        self.clear()
                    }
                    if ui.button("Profil zeichnen").clicked() {
                        self.ask(plan, Pending::Edit(None))
                    }
                } else {
                    ui.label(txt(format!("Stand {}   ·   Maße in mm", self.revision)).size(13.5));
                }
            });
        });
    }
    fn subheader(&mut self, ui: &mut Ui, plan: &Plan, w: f32) {
        ui.horizontal(|ui| {
            ui.set_height(28.);
            if self.offer.is_some()
                || self
                    .review
                    .as_ref()
                    .is_some_and(|q| q.before.is_some() && q.after.is_some())
            {
                let last = self.previous;
                ui.selectable_value(&mut self.previous, true, "Bisher");
                ui.selectable_value(&mut self.previous, false, "Vorschlag");
                if self.previous != last {
                    self.side = false
                }
                ui.label(txt("Ansicht automatisch eingepasst").size(12.5))
                    .on_hover_text("Die Kamera passt die Darstellung an die jeweilige Größe an.");
            } else if self.review.is_none() && !self.prompt {
                if !self.profiles.0.values().any(|d| d.shape.outside.closed()) && self.narrow {
                    if ui.button("Profil zeichnen").clicked() {
                        self.ask(plan, Pending::Edit(None))
                    }
                }
                if w > 628. {
                    ui.label(txt("Beispiele").size(13.));
                }
                for (i, s) in ["Terrasse", "Sitzring", "Gartenkante"]
                    .into_iter()
                    .enumerate()
                {
                    if ui.button(s).clicked() {
                        self.ask(plan, Pending::Example(i))
                    }
                }
                if self.narrow && !self.draft.base.sketch.is_empty() {
                    if ui.button("Auftrag").clicked() {
                        self.prompt = true;
                        self.side = true;
                        self.clear()
                    }
                }
                if w > 628. && ui.button("Verschneiden").clicked() {
                    self.ask(plan, Pending::Cut)
                }
                if w > 923. {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(txt(format!("Modellstand {}", self.revision)).size(13.));
                    });
                }
            } else {
                ui.add(
                    Label::new(bold(
                        if self.review.as_ref().is_some_and(|q| q.after.is_none()) {
                            "Körper entfernen".to_string()
                        } else {
                            format!(
                                "{} · {}",
                                self.draft.base.name,
                                label(self.draft.base.form.motion)
                            )
                        },
                        14.,
                    ))
                    .truncate(),
                );
            }
        });
    }
    fn message(&self, ui: &mut Ui, w: f32) {
        let (s, color) = if self.stale {
            ("Stand geändert. Bauteil neu öffnen.".into(), RED)
        } else if self.pending.is_some() {
            (
                "Ungesicherte Änderungen am Körper gehen beim Wechsel verloren.".into(),
                RED,
            )
        } else if !self.error.is_empty() {
            (self.error.clone(), RED)
        } else if self.offer.is_some() {
            (
                "Der Auftrag ändert erst nach der Prüfung das Projekt.".into(),
                TEAL,
            )
        } else if self.review.is_some() {
            (
                "Übernahme als ein Schritt. Strg+Z nimmt die Änderung zurück.".into(),
                SUB,
            )
        } else if self.prompt {
            ("Die Auswertung erfolgt lokal auf diesem PC.".into(), SUB)
        } else if self.draft.base.sketch.is_empty() {
            (
                "Ein vorhandenes Profil oder eines der drei Beispiele wählen.".into(),
                SUB,
            )
        } else if let Err(e) = self.view.status() {
            (e, RED)
        } else if !self.info.is_empty() {
            (self.info.clone(), TEAL)
        } else if self.view.mode == darstellung::Mode::Space {
            (
                "Ziehen zum Drehen · Umschalt zum Verschieben · Mausrad zum Zoomen".into(),
                SUB,
            )
        } else {
            (
                "Ziehen zum Verschieben · Mausrad zum Zoomen · Doppelklick zum Einpassen".into(),
                SUB,
            )
        };
        ui.add_sized(
            vec2(w - 5., 18.),
            Label::new(txt(&s).size(13.2).color(color)).truncate(),
        )
        .on_hover_text(&s);
    }
    fn back(&mut self, plan: &Plan) {
        if self.pending.is_some() {
            self.pending = None;
            return;
        }
        if self.review.is_some() {
            self.review = None;
            self.previous = false;
            self.clear();
            return;
        }
        if self.voice {
            self.error = "Bitte das Diktat abschließen.".into();
            return;
        }
        if self.job.is_some() {
            self.job = None;
            self.info = "Auftrag abgebrochen.".into();
            return;
        }
        if self.offer.is_some() {
            self.offer = None;
            self.clear();
            return;
        }
        if self.prompt {
            self.prompt = false;
            self.clear();
            return;
        }
        self.ask(plan, Pending::Close)
    }
    fn footer(&mut self, ui: &mut Ui, plan: &mut Plan) {
        let ready = !self.stale;
        ui.horizontal(|ui| {
            ui.set_height(34.);
            if self.pending.is_some() {
                if button(ui, 157., "Weiterarbeiten", false).clicked() {
                    self.pending = None
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, 179., "Entwurf verwerfen", true) {
                        if let Some(action) = self.pending.take() {
                            self.switch(plan, action)
                        }
                    }
                });
                return;
            }
            if let Some(q) = self.review.as_ref() {
                let remove = q.after.is_none();
                if button(ui, 123., "Korrigieren", false).clicked() {
                    self.back(plan)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(
                        ui,
                        197.,
                        if remove {
                            "Körper entfernen"
                        } else {
                            "Körper übernehmen"
                        },
                        ready,
                    ) {
                        if let Err(e) = self.submit(plan) {
                            self.error = e
                        }
                    }
                });
                return;
            }
            if self.prompt {
                let offered = self.offer.is_some();
                if ui
                    .add_enabled(
                        !self.voice,
                        Button::new(if self.job.is_some() {
                            "Abbrechen"
                        } else if offered {
                            "Verwerfen"
                        } else {
                            "Zurück"
                        }),
                    )
                    .clicked()
                {
                    self.back(plan);
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if offered {
                        if primary(ui, 168., "In den Entwurf", ready) {
                            if let Err(e) = self.accept() {
                                self.error = e
                            }
                        }
                    } else if self.job.is_none()
                        && primary(ui, 157., "Auftrag prüfen", ready && !self.voice)
                    {
                        if let Err(e) = self.direct() {
                            self.error = e
                        }
                    }
                });
                return;
            }
            if button(
                ui,
                109.,
                if self.dirty() {
                    "Abbrechen"
                } else {
                    "Schließen"
                },
                false,
            )
            .clicked()
            {
                self.back(plan)
            }
            if self.key.is_some() && ui.button("Entfernen …").clicked() {
                if let Err(e) = self.prepare(plan, true) {
                    self.error = e
                }
            }
            let valid = ready && self.view.status().is_ok();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, 151., "Körper prüfen", valid) {
                    if let Err(e) = self.prepare(plan, false) {
                        self.error = e
                    }
                }
                if ui
                    .add_enabled(valid, Button::new("Ausgabe …"))
                    .on_hover_text(
                        "3D als OBJ, Schnitt als SVG, Mengen als CSV oder Rechenweg als JSON",
                    )
                    .clicked()
                {
                    if let Err(e) = self.export(plan) {
                        self.error = e
                    }
                }
            });
        });
    }
    pub(super) fn show(&mut self, plan: &mut Plan, ctx: &Context) {
        let r = Modal::new(Id::new("Körper aus Profil")).show(ctx, |ui| {
            let w = (ctx.screen_rect().width() - 60.).clamp(551., 1510.);
            let h = (ctx.screen_rect().height() - 212.).clamp(176., 934.);
            self.narrow = w < 916.;
            ui.set_width(w);
            self.headline(ui, plan, w);
            ui.separator();
            self.subheader(ui, plan, w);
            ui.separator();
            let source = self.shown();
            self.view.update(ui, &source, &self.profiles);
            if self.narrow {
                ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                    if self.side {
                        self.panel(ui, plan, w, h)
                    } else {
                        self.view.canvas(ui, w, h, &source)
                    }
                });
            } else {
                let side = (w * 0.302).clamp(349., 412.);
                let a = w - side - 25.;
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(a, h), Layout::top_down(Align::Min), |ui| {
                        self.view.canvas(ui, a, h, &source)
                    });
                    let (r, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                    ui.painter().rect_filled(r, 0., EDGE);
                    ui.allocate_ui_with_layout(vec2(side, h), Layout::top_down(Align::Min), |ui| {
                        self.panel(ui, plan, side, h)
                    });
                });
            }
            ui.separator();
            self.message(ui, w);
            self.footer(ui, plan);
        });
        if r.should_close() && !self.close {
            self.back(plan)
        }
    }
}
