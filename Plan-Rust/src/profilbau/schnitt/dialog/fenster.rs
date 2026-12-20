use super::*;
fn primary(ui: &mut Ui, w: f32, title: &str, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| button(ui, w, title, true))
        .inner
        .clicked()
}
impl Pad {
    fn back(&mut self, plan: &Plan) {
        if self.pending.take().is_some() {
            return;
        }
        if self.review.take().is_some() {
            self.clear();
            self.view.stage = Stage::Result;
            return;
        }
        if self.remote.open() {
            let sent = self.remote.running();
            self.remote.cancel();
            self.clear();
            self.info = if sent {
                "Auswertung beendet. Die Antwort wird verworfen."
            } else {
                "Freigabe verworfen. Nichts gesendet."
            }
            .into();
            return;
        }
        if self.job.take().is_some() {
            self.clear();
            self.info = "Auftrag abgebrochen. Die Eingaben bleiben erhalten.".into();
            return;
        }
        if self.offer.take().is_some() {
            self.clear();
            self.side = true;
            return;
        }
        if self.prompt && !self.voice {
            self.prompt = false;
            self.clear();
            return;
        }
        self.ask(plan, Pending::Close)
    }
    fn header(&mut self, ui: &mut Ui, p: &Plan, w: f32) {
        let edit = self.review.is_none() && !self.prompt;
        ui.horizontal(|ui| {
            ui.set_height(32.);
            ui.label(bold(
                if self.narrow {
                    "Verschneiden"
                } else {
                    "Körper verschneiden"
                },
                20.,
            ));
            if edit {
                let selected = p
                    .book
                    .cuts
                    .0
                    .get(&self.key)
                    .map(|q| q.name.as_str())
                    .unwrap_or(if self.seed.solids.is_empty() {
                        "Neue Verknüpfung"
                    } else {
                        "Beispiel · Decken"
                    });
                let mut next = None;
                egui::ComboBox::from_id_salt("Aufbau · Verknüpfungen")
                    .width((w - 393.).clamp(115., 276.))
                    .truncate()
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                !p.book.cuts.0.contains_key(&self.key)
                                    && self.seed.solids.is_empty(),
                                "Neue Verknüpfung",
                            )
                            .clicked()
                        {
                            next = Some(Pending::New)
                        }
                        for (id, q) in &p.book.cuts.0 {
                            if ui
                                .selectable_label(id == &self.key, &q.name)
                                .on_hover_text(q.report())
                                .clicked()
                            {
                                next = Some(Pending::Choose(id.clone()))
                            }
                        }
                    });
                if let Some(q) = next {
                    self.ask(p, q)
                }
            } else {
                ui.label(
                    bold(
                        if self.review.is_some() {
                            "Freigabe"
                        } else {
                            "Auftrag"
                        },
                        15.,
                    )
                    .color(TEAL),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.narrow {
                    ui.selectable_value(
                        &mut self.side,
                        true,
                        if self.review.is_some() {
                            "Prüfung"
                        } else if self.prompt {
                            "Auftrag"
                        } else {
                            "Maße"
                        },
                    );
                    ui.selectable_value(&mut self.side, false, "Ansicht");
                } else {
                    ui.label(
                        txt(format!("Stand {} · Maße in mm", self.revision))
                            .size(13.5)
                            .color(SUB),
                    );
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.set_height(28.);
            if edit {
                if ui
                    .button("Zwei Decken")
                    .on_hover_text("Schrägen Schacht und zwei Geschossdecken als Entwurf anlegen")
                    .clicked()
                {
                    self.ask(p, Pending::Example)
                }
                if ui.button("Profilkörper").clicked() {
                    self.ask(p, Pending::Former)
                }
                if ui
                    .add_enabled(
                        !self.draft.q.tool.is_empty() && !self.draft.q.targets.is_empty(),
                        Button::new(if self.narrow {
                            "Auftrag"
                        } else {
                            "Auftrag eingeben"
                        }),
                    )
                    .clicked()
                {
                    self.prompt = true;
                    self.side = true;
                    self.view.shift = false;
                    self.clear()
                }
                if !self.narrow {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Ok(q) = self.view.result() {
                            ui.label(bold(&format!("{} netto", mass(q.volume())), 15.).color(TEAL));
                        }
                    });
                }
            } else if self.offer.is_some()
                || self
                    .review
                    .as_ref()
                    .is_some_and(|x| x.before.is_some() && x.after.is_some())
            {
                let changed = ui
                    .selectable_value(&mut self.previous, true, "Bisher")
                    .changed()
                    | ui.selectable_value(&mut self.previous, false, "Vorschlag")
                        .changed();
                if changed {
                    self.side = false;
                    self.view.stage = Stage::Result
                }
                ui.add(Label::new(txt(&self.draft.q.name).size(14.)).truncate());
            } else {
                ui.add(
                    Label::new(bold(
                        if self.review.as_ref().is_some_and(|q| q.after.is_none()) {
                            "Verknüpfung lösen"
                        } else {
                            self.draft.q.name.as_str()
                        },
                        14.,
                    ))
                    .truncate(),
                );
            }
        });
    }
    fn foot(&mut self, ui: &mut Ui, p: &mut Plan, w: f32) {
        let issue = self
            .shown()
            .and_then(|v| self.view.result()?.require_material(v.operation));
        let can = self.current(p);
        let empty = self.draft.q.tool.is_empty();
        let (msg, color) = if self.pending.is_some() {
            ("Entwurf verwerfen? Das Modell bleibt unverändert.", RED)
        } else if !can {
            ("Modell geändert. Verknüpfung erneut öffnen.", RED)
        } else if !self.error.is_empty() {
            (self.error.as_str(), RED)
        } else if self.review.is_some() {
            (
                "Die Übernahme ist ein gemeinsamer Schritt. Strg+Z macht ihn rückgängig.",
                TEAL,
            )
        } else if self.offer.is_some() {
            (
                "Eingaben vergleichen, korrigieren oder verwerfen. Der Entwurf bleibt lokal.",
                TEAL,
            )
        } else if self.remote.open() {
            (
                if self.remote.running() {
                    "Die Übertragung läuft. Abbrechen verwirft die Antwort."
                } else {
                    "Noch keine Übertragung. Den Auftrag unter Freigabe prüfen."
                },
                TEAL,
            )
        } else if self.job.is_some() {
            (
                "Die lokale KI ordnet die Maße zu. Die Ansicht bleibt beweglich.",
                TEAL,
            )
        } else if empty {
            (
                "Werkzeug und Ziele wählen oder das Beispiel „Zwei Decken“ öffnen.",
                SUB,
            )
        } else if let Err(e) = &issue {
            (e.as_str(), RED)
        } else if !self.info.is_empty() {
            (self.info.as_str(), TEAL)
        } else if self.prompt {
            (
                "Der Auftrag bleibt auf diesem PC. Vor der Übernahme die Maße kontrollieren.",
                SUB,
            )
        } else if self.view.mode == Mode::Space {
            (
                "Ziehen zum Drehen · Umschalt zum Verschieben · Doppelklick zum Einpassen",
                SUB,
            )
        } else if self.view.shift {
            (
                "Ziehen verschiebt das Werkzeug im Entwurf · Umschalt verschiebt die Ansicht",
                TEAL,
            )
        } else {
            (
                "Petrol zeigt das Material · Orange zeigt das Werkzeug · Mausrad zum Zoomen",
                SUB,
            )
        };
        ui.add_sized(
            vec2(w - 5., 18.),
            Label::new(txt(msg).size(13.3).color(color)).truncate(),
        )
        .on_hover_text(msg);
        ui.horizontal(|ui| {
            ui.set_height(34.);
            if self.pending.is_some() {
                if button(ui, 157., "Weiterarbeiten", false).clicked() {
                    self.pending = None
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, 183., "Entwurf verwerfen", true) {
                        if let Some(q) = self.pending.take() {
                            self.switch(p, q)
                        }
                    }
                });
            } else if let Some(q) = &self.review {
                let remove = q.after.is_none();
                if button(ui, 128., "Korrigieren", false).clicked() {
                    self.back(p)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(
                        ui,
                        211.,
                        if remove {
                            "Verknüpfung lösen"
                        } else {
                            "Form übernehmen"
                        },
                        can && !self.previous,
                    ) {
                        if let Err(e) = self.submit(p) {
                            self.error = e
                        }
                    }
                });
            } else if self.prompt {
                let offered = self.offer.is_some();
                if self.remote.open() {
                    if button(
                        ui,
                        180.,
                        if self.remote.running() {
                            "Abbrechen"
                        } else {
                            "Nicht senden"
                        },
                        false,
                    )
                    .clicked()
                    {
                        self.back(p)
                    }
                    if self.narrow && !self.side && ui.button("Zur Freigabe").clicked() {
                        self.side = true;
                    }
                    return;
                }
                let running = self.job.is_some();
                if ui
                    .add_enabled(
                        !self.voice,
                        Button::new(if running {
                            "Abbrechen"
                        } else if offered {
                            "Verwerfen"
                        } else {
                            "Zurück"
                        }),
                    )
                    .clicked()
                {
                    self.back(p)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(
                        ui,
                        185.,
                        if offered {
                            "In den Entwurf"
                        } else {
                            "Auftrag prüfen"
                        },
                        can && !self.voice && !running && !self.previous,
                    ) {
                        let r = if offered {
                            self.accept()
                        } else {
                            self.direct()
                        };
                        if let Err(e) = r {
                            self.error = e
                        }
                    }
                });
            } else {
                if button(ui, 114., "Schließen", false).clicked() {
                    self.ask(p, Pending::Close)
                }
                if ui
                    .add_enabled(can && issue.is_ok(), Button::new("Ausgeben …"))
                    .clicked()
                {
                    if let Err(e) = self.export(p) {
                        self.error = e
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, 172., "Form prüfen", can && issue.is_ok()) {
                        if let Err(e) = self.prepare(p, false) {
                            self.error = e
                        }
                    }
                });
            }
        });
    }
    fn canvas(&mut self, ui: &mut Ui, w: f32, h: f32, input: &R<Link>) {
        if self.book.solids.0.len() < 2 {
            ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Center), |ui| {
                ui.add_space((h * 0.25).min(118.));
                ui.label(bold("Durchbruch in zwei Decken", 19.));
                ui.label(
                    txt("Eine Werkzeugform steuert beide Aussparungen.")
                        .size(14.)
                        .color(SUB),
                );
                ui.add_space(10.);
                ui.label(
                    txt("Oben „Zwei Decken“ wählen oder eigene Profile anlegen.")
                        .size(13.5)
                        .color(SUB),
                );
            });
            return;
        }
        let edit = !self.prompt && self.pending.is_none() && self.review.is_none() && !self.stale;
        if let Some(d) = self.view.canvas(ui, w, h, input, edit) {
            self.draft.delta = Inputs::numbers(d)
        }
    }
    pub(super) fn show(&mut self, p: &mut Plan, c: &Context) {
        let r = Modal::new(Id::new("Körper verschneiden")).show(c, |ui| {
            let w = (c.screen_rect().width() - 60.).clamp(551., 1510.);
            let h = (c.screen_rect().height() - 212.).clamp(170., 930.);
            self.narrow = w < 916.;
            ui.set_width(w);
            self.header(ui, p, w);
            ui.separator();
            let old = self.draft.clone();
            let input = self.shown();
            self.view.update(c, &self.book, &input);
            if self.narrow {
                ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                    if self.side {
                        self.panel(ui, p, w, h)
                    } else {
                        self.canvas(ui, w, h, &input)
                    }
                });
            } else {
                let side = (w * 0.302).clamp(349., 415.);
                let a = w - side - 25.;
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(a, h), Layout::top_down(Align::Min), |ui| {
                        self.canvas(ui, a, h, &input)
                    });
                    let (r, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                    ui.painter().rect_filled(r, 0., EDGE);
                    ui.allocate_ui_with_layout(vec2(side, h), Layout::top_down(Align::Min), |ui| {
                        self.panel(ui, p, side, h)
                    });
                });
            }
            if self.draft != old {
                self.info.clear();
                self.error.clear();
                c.request_repaint()
            }
            ui.separator();
            self.foot(ui, p, w);
        });
        if r.should_close() && !self.close {
            self.back(p)
        }
    }
}
