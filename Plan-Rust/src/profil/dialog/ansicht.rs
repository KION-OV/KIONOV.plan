use super::*;
fn short(ui: &mut Ui, width: f32, text: impl Into<String>, ink: Color32) {
    let t = text.into();
    ui.add_sized(
        vec2(width.max(45.), 20.),
        Label::new(txt(&t).size(13.5).color(ink)).truncate(),
    )
    .on_hover_text(t);
}
impl Pad {
    fn header(&mut self, ui: &mut Ui, plan: &Plan, w: f32) {
        let readonly =
            self.sheet.is_some() || self.check.is_some() || self.job.is_some() || self.voice;
        ui.horizontal(|ui| {
            ui.set_height(32.);
            ui.label(bold(
                if self.narrow {
                    "Profile"
                } else {
                    "Profile zeichnen"
                },
                20.,
            ));
            ui.label(txt(plan.book.level_name(self.level)).size(13.).color(SUB));
            if !readonly {
                let title = if self.key.is_some() {
                    self.state.title.clone()
                } else {
                    "Neues Profil".into()
                };
                let mut next = None;
                egui::ComboBox::from_id_salt("Profilstand")
                    .width(if self.narrow { 146. } else { 202. })
                    .truncate()
                    .selected_text(title)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(self.key.is_none(), "Neues Profil")
                            .clicked()
                        {
                            next = Some(Pending::New)
                        }
                        for (id, m) in plan
                            .book
                            .sketches
                            .0
                            .iter()
                            .filter(|(_, m)| m.level(&plan.book) == Some(self.level))
                        {
                            let label = format!(
                                "{} · {}",
                                m.title,
                                if m.shape.outside.closed() {
                                    "Profil"
                                } else {
                                    "Kurvenzug"
                                }
                            );
                            if ui
                                .selectable_label(Some(id) == self.key.as_ref(), label)
                                .clicked()
                            {
                                next = Some(Pending::Choose(id.clone()))
                            }
                        }
                    });
                if let Some(q) = next {
                    self.ask(plan, q)
                }
            } else if self.check.is_some() {
                ui.label(bold("Vorschau", 15.).color(TEAL));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.narrow && self.sheet.is_none() {
                    ui.selectable_value(
                        &mut self.side,
                        true,
                        if self.check.is_some() {
                            "Prüfung"
                        } else if self.prompt {
                            "Details"
                        } else {
                            "Maße"
                        },
                    );
                    ui.selectable_value(&mut self.side, false, "Zeichnung");
                } else {
                    ui.label(
                        txt(format!("Stand {}   ·   Maße in mm", self.revision))
                            .size(13.)
                            .color(SUB),
                    );
                }
                if !readonly {
                    if ui
                        .button(if w < 765. { "Nische" } else { "Beispielnische" })
                        .on_hover_text("Nische mit Kreisbogen, Spline und runder Aussparung laden")
                        .clicked()
                    {
                        self.ask(plan, Pending::Example)
                    }
                    if w > 860. && ui.button("Neu").clicked() {
                        self.ask(plan, Pending::New)
                    }
                }
            });
        });
        ui.separator();
    }
    fn tools(&mut self, ui: &mut Ui, w: f32) {
        let drawing = self.sheet.is_none() && self.check.is_none() && !self.expired;
        ui.horizontal(|ui| {
            ui.set_height(34.);
            ui.spacing_mut().item_spacing.x = if w < 800. { 3. } else { 6. };
            if self.sheet.is_some() {
                ui.label(bold("Maße am Punkt", 15.).color(TEAL));
                ui.add_space(9.);
                ui.label(txt("Enter zum Setzen   ·   Esc zum Abbrechen").size(13.));
            } else if self.offer.is_some() || self.job.is_some() {
                ui.label(
                    bold(
                        if self.offer.is_some() {
                            "Vorschlag prüfen"
                        } else {
                            "Entwurf wird vorbereitet"
                        },
                        15.,
                    )
                    .color(TEAL),
                );
            } else if drawing {
                for tool in [
                    Tool::Select,
                    Tool::Line,
                    Tool::Arc,
                    Tool::Cubic,
                    Tool::Circle,
                ] {
                    let selected = self.state.sketch.tool == tool && !self.prompt;
                    if ui.selectable_label(selected, tool.name()).clicked() {
                        if self.job.is_none() && self.offer.is_none() {
                            self.prompt = false;
                            if self.edit(|v| v.choose(tool)) {
                                self.side = false
                            }
                        } else {
                            self.error = "Zuerst den Vorschlag prüfen oder verwerfen.".into()
                        }
                    }
                }
                if !self.prompt {
                    if ui
                        .button("+ Öffnung")
                        .on_hover_text("Eine Innenkontur als Abzug zeichnen")
                        .clicked()
                    {
                        if self.edit(Sketch::add_hole) {
                            self.side = false
                        }
                    }
                    if w >= 910. {
                        if ui
                            .button("Schließen")
                            .on_hover_text("Letzte Kante zum Startpunkt")
                            .clicked()
                        {
                            self.edit(Sketch::close);
                        }
                    }
                    if ui
                        .add_enabled(!self.back.is_empty(), Button::new("Zurück"))
                        .on_hover_text("Einen Arbeitsschritt zurück · Strg+Z")
                        .clicked()
                    {
                        self.step(false)
                    }
                    if w >= 885.
                        && ui
                            .add_enabled(!self.future.is_empty(), Button::new("Vor"))
                            .on_hover_text("Schritt wiederholen · Strg+Y")
                            .clicked()
                    {
                        self.step(true)
                    }
                }
            } else {
                let s = if self.check.as_ref().is_some_and(|r| r.after.is_none()) {
                    "Profil entfernen"
                } else if self.key.is_some() {
                    "Profil ändern"
                } else {
                    "Neue Geometrie"
                };
                ui.label(bold(s, 15.));
                ui.label(txt(&self.state.title).color(SUB));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if drawing
                    && self.offer.is_none()
                    && self.job.is_none()
                    && ui
                        .add_enabled(
                            self.job.is_none() && self.offer.is_none(),
                            egui::SelectableLabel::new(self.prompt, "Auftrag"),
                        )
                        .clicked()
                {
                    self.prompt = !self.prompt;
                    self.side = self.prompt
                }
                if ui.button("Einpassen").clicked() {
                    self.view.fit = true
                }
                if w > 990. {
                    ui.checkbox(&mut self.view.background, "Plan");
                }
            });
        });
    }
    fn note(&self, ui: &mut Ui, w: f32) {
        let (s, c) = if self.expired {
            ("Zeichnung geändert. Den Stand erneut öffnen.".into(), RED)
        } else if !self.error.is_empty() {
            (self.error.clone(), RED)
        } else if let Some(sheet) = self.sheet.as_ref() {
            if !sheet.draw {
                (
                    "Bezugshöhe der Zeichnung ändern · vorhandene Körper bleiben unverändert"
                        .into(),
                    SUB,
                )
            } else if let Ok(point) = sheet.target() {
                (
                    format!(
                        "Neuer Punkt   ·   X {} mm   ·   Y {} mm",
                        mm(point.x),
                        mm(point.y)
                    ),
                    TEAL,
                )
            } else {
                (
                    "Längen ohne Einheit werden in Millimetern gelesen.".into(),
                    SUB,
                )
            }
        } else if !self.info.is_empty() {
            (self.info.clone(), TEAL)
        } else if self.check.is_some() {
            (
                "Erst die Übernahme ändert den Plan. Strg+Z nimmt den Schritt zurück.".into(),
                SUB,
            )
        } else if self.prompt {
            (
                "Der Auftrag bleibt lokal. Die Vorschau lässt sich von Hand ändern.".into(),
                SUB,
            )
        } else if self.state.sketch.geom.is_none() {
            (
                "Mausrad zum Zoomen, mittlere Maustaste zum Verschieben. Alt zeichnet ohne Fang."
                    .into(),
                SUB,
            )
        } else {
            match &self.result {
                Ok(m) => (m.summary(), TEAL),
                Err(e) if e.why == Problem::Empty || !self.state.sketch.pending.is_empty() => {
                    (self.state.sketch.hint().into(), SUB)
                }
                Err(e) => (cause(*e), RED),
            }
        };
        if self.pointer.is_empty() || w < 790. || !self.error.is_empty() || c == RED {
            short(ui, w - 6., s, c)
        } else {
            ui.horizontal(|ui| {
                short(ui, w - 362., s, c);
                short(ui, 334., self.pointer.clone(), SUB)
            });
        }
    }
    fn footer(&mut self, ui: &mut Ui, plan: &mut Plan) {
        if self.sheet.is_some() {
            return;
        }
        let mut accept = false;
        let mut review = false;
        let mut erase = false;
        ui.horizontal(|ui| {
            if self.replace.is_some() {
                ui.label(bold("Entwurf verwerfen?", 14.));
                if ui.button("Weiterzeichnen").clicked() {
                    self.replace = None
                }
                if ui.button("Verwerfen").clicked() {
                    let event = self.replace.take().unwrap();
                    self.switch(plan, event)
                }
                return;
            }
            if self.offer.is_some() && self.prompt {
                if button(ui, 104., "Abbrechen", false).clicked() {
                    self.ask(plan, Pending::Discard)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 148., "Als Entwurf", true).clicked() {
                        if let Err(m) = self.accept_offer() {
                            self.error = m
                        }
                    }
                    if ui.button("Verwerfen").clicked() {
                        self.offer = None;
                        self.view.fit = true
                    }
                });
                return;
            }
            if button(ui, 104., "Abbrechen", false).clicked() {
                self.ask(plan, Pending::Discard)
            }
            if let Some(r) = &self.check {
                let delete = r.after.is_none();
                if ui.button("Korrigieren").clicked() {
                    self.check = None;
                    self.error.clear();
                    self.side = false;
                    self.view.fit = true
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let caption = if delete {
                        "Profil entfernen"
                    } else if self
                        .state
                        .sketch
                        .geom
                        .as_ref()
                        .is_some_and(|g| g.outside.closed())
                    {
                        "Profil übernehmen"
                    } else {
                        "Linien übernehmen"
                    };
                    if ui
                        .add_enabled_ui(!self.expired, |ui| button(ui, 174., caption, true))
                        .inner
                        .clicked()
                    {
                        accept = true
                    }
                });
            } else {
                if !self.prompt && !self.trim.active {
                    if self.key.is_some() && ui.button("Entfernen …").clicked() {
                        erase = true
                    }
                    if !self.narrow
                        && ui
                            .button("SVG / DXF …")
                            .on_hover_text("Den aktuellen Entwurf als exakte Kurven ausgeben")
                            .clicked()
                    {
                        self.export()
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.prompt {
                        if ui
                            .add_enabled(
                                self.offer.is_none() && self.job.is_none() && !self.voice,
                                Button::new("Zur Zeichnung"),
                            )
                            .clicked()
                        {
                            self.prompt = false;
                            self.side = false
                        }
                    } else if self.trim.active {
                        if ui
                            .add_enabled_ui(
                                !self.expired
                                    && self.preview_trim().is_ok()
                                    && !self.fields_dirty(),
                                |ui| button(ui, 182., "Im Entwurf anwenden", true),
                            )
                            .inner
                            .clicked()
                        {
                            if let Err(m) = self.apply_trim() {
                                self.error = m
                            }
                        }
                    } else {
                        if ui
                            .add_enabled_ui(!self.expired, |ui| {
                                button(ui, 151., "Änderung prüfen", true)
                            })
                            .inner
                            .clicked()
                        {
                            review = true
                        }
                        if self.narrow && self.state.sketch.tool != Tool::Select {
                            if ui
                                .button("Schließen")
                                .on_hover_text("Zurück zum Startpunkt")
                                .clicked()
                            {
                                self.edit(Sketch::close);
                            }
                        }
                    }
                });
            }
        });
        if accept {
            if let Some(r) = self.check.as_ref() {
                match r.apply(plan) {
                    Ok(()) => {
                        let label = r
                            .after
                            .as_ref()
                            .map(Drawing::report)
                            .unwrap_or_else(|| "Profil entfernt".into());
                        self.close = true;
                        plan.note(format!("{label}. Strg+Z nimmt die Änderung zurück."), false)
                    }
                    Err(e) => self.error = e,
                }
            }
        } else if review || erase {
            if let Err(m) = self.prepare(plan, erase) {
                self.error = m
            }
        }
    }
    fn keys(&mut self, c: &Context) {
        if self.sheet.is_some() || self.aim.armed {
            if c.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
                if self.sheet.is_some() {
                    self.cancel_measure()
                } else {
                    self.aim.armed = false;
                    self.aim.tangent = false;
                    self.info.clear()
                }
            }
            return;
        }
        if c.wants_keyboard_input() || self.check.is_some() || self.prompt || self.replace.is_some()
        {
            return;
        }
        let (undo, redo, fit) = c.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, Key::Z),
                i.consume_key(egui::Modifiers::COMMAND, Key::Y),
                i.consume_key(egui::Modifiers::NONE, Key::Home),
            )
        });
        if undo {
            self.step(false)
        } else if redo {
            self.step(true)
        } else if fit {
            self.view.fit = true
        }
    }
    fn surface(&mut self, ui: &mut Ui, plan: &Plan, w: f32, h: f32) {
        let v = ui.cursor().min.y;
        ui.horizontal(|ui| {
            ui.set_height(29.);
            let desc = if self.check.is_some() {
                "Prüfansicht"
            } else if self.prompt {
                "Vorschau"
            } else {
                self.state.sketch.hint()
            };
            let room = if self.check.is_none() && !self.prompt {
                if self.sheet.is_none() {
                    self.aids(ui)
                }
                (w - 440.).max(60.)
            } else {
                (w - 190.).max(85.)
            };
            if self.aim.armed {
                short(
                    ui,
                    room,
                    if self.aim.tangent {
                        "Kante antippen"
                    } else {
                        "Bezug setzen"
                    },
                    TEAL,
                )
            } else if self.sheet.is_some() {
                short(
                    ui,
                    (w - 225.).max(115.),
                    if self.sheet.as_ref().is_some_and(|s| !s.draw) {
                        "Neue Höhe ab Geschoss"
                    } else if self.sheet.as_ref().is_some_and(|s| s.target().is_ok()) {
                        "Vorschau · Maße prüfen"
                    } else {
                        "Zur Vorschau beide Werte eingeben"
                    },
                    INK,
                )
            } else if room > 104. {
                short(ui, room, desc, INK)
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.check.is_none() && !self.prompt {
                    egui::ComboBox::from_id_salt("Profilraster")
                        .width(97.)
                        .selected_text(if self.view.grid > 0. {
                            format!("{} mm", mm(self.view.grid))
                        } else {
                            "Ohne Raster".into()
                        })
                        .show_ui(ui, |ui| {
                            for (d, s) in [
                                (0., "Ohne Raster"),
                                (0.001, "1 mm"),
                                (0.01, "10 mm"),
                                (0.05, "50 mm"),
                                (0.1, "100 mm"),
                                (0.25, "250 mm"),
                                (0.5, "500 mm"),
                            ] {
                                ui.selectable_value(&mut self.view.grid, d, s);
                            }
                        });
                    ui.checkbox(&mut self.view.snap, "Fang");
                } else {
                    ui.checkbox(&mut self.view.background, "Grundriss");
                }
            });
        });
        if self.sheet.is_some() {
            self.sheet_row(ui, w)
        }
        let height = (h - (ui.cursor().min.y - v) - 2.).max(103.);
        crate::profil::zeichnung::zeiger::draw(ui, self, plan, vec2(w - 2., height));
    }
    fn panel(&mut self, ui: &mut Ui, plan: &mut Plan, w: f32, h: f32) {
        ui.set_width(w);
        ui.set_min_height(h);
        let tag = if self.check.is_some() {
            "Freigabe"
        } else if self.prompt {
            "Profilauftrag"
        } else {
            "Profilwerte"
        };
        ScrollArea::vertical()
            .id_salt(tag)
            .max_height(h - 3.)
            .min_scrolled_height(80.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width((w - 19.).max(225.));
                self.panel_content(ui, plan);
                ui.add_space(12.);
            });
    }
    pub(super) fn show(&mut self, c: &Context, plan: &mut Plan) {
        self.keys(c);
        let modal = Modal::new(Id::new("Freie Profile")).show(c, |ui| {
            let w = (c.screen_rect().width() - 60.).clamp(552., 1510.);
            let h = (c.screen_rect().height() - if self.sheet.is_some() { 188. } else { 224. })
                .clamp(180., 920.);
            self.narrow = w < 893.;
            ui.set_width(w);
            self.header(ui, plan, w);
            self.tools(ui, w);
            ui.separator();
            if self.narrow {
                ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_min_height(h);
                    ui.set_width(w);
                    if self.side {
                        self.panel(ui, plan, w, h)
                    } else {
                        self.surface(ui, plan, w, h)
                    }
                });
            } else {
                let side = (w * 0.302).clamp(341., 411.);
                let field = w - side - 25.;
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(field, h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(field);
                            ui.set_min_height(h);
                            self.surface(ui, plan, field, h)
                        },
                    );
                    let (r, _) = ui.allocate_exact_size(vec2(1., h), egui::Sense::hover());
                    ui.painter().rect_filled(r, 0., EDGE);
                    ui.allocate_ui_with_layout(vec2(side, h), Layout::top_down(Align::Min), |ui| {
                        self.panel(ui, plan, side, h)
                    });
                });
            }
            ui.separator();
            self.note(ui, w);
            self.footer(ui, plan);
        });
        if modal.should_close() && !self.close {
            if self.sheet.is_some() {
                self.cancel_measure();
                return;
            }
            if self.aim.armed {
                self.aim.armed = false;
                self.aim.tangent = false;
                return;
            }
            if self.replace.is_some() {
                self.replace = None
            } else if self.check.is_some() {
                self.check = None;
                self.side = false
            } else if self.drag.is_none() {
                self.ask(plan, Pending::Discard)
            }
        }
    }
}
