use super::*;
fn primary(ui: &mut Ui, w: f32, title: &str, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| button(ui, w, title, true))
        .inner
        .clicked()
}
impl Picker {
    pub(super) fn show(&mut self, p: &Plan, c: &Context) -> (bool, bool) {
        let mut close = false;
        let mut ok = false;
        let r = Modal::new(Id::new("Umformen · Auswahl")).show(c, |ui| {
            ui.set_width((c.screen_rect().width() - 60.).clamp(355., 590.));
            ui.label(bold("Was möchtest du umformen?", 19.));
            ui.label(txt("Eine Wand nimmt ihre Fenster und Türen mit."));
            ui.add(
                TextEdit::singleline(&mut self.query)
                    .desired_width(ui.available_width() - 10.)
                    .hint_text("Nummer oder Bauteil"),
            );
            ui.horizontal(|ui| {
                ui.set_height(30.);
                if [4, 121, 122, 123, 124, 125, 126, 127]
                    .iter()
                    .all(|&id| find(&p.doc, id).is_some())
                    && find(&p.doc, 127).is_some_and(|i| i.host == 4 && i.kind == Kind::Door)
                {
                    let on = [4, 121, 122, 123].iter().all(|id| self.ids.contains(id));
                    let quick = ui.add_sized(
                        vec2(163., 28.),
                        Button::new("Wände im Anbau").fill(if on {
                            crate::app::SOFT
                        } else {
                            WHITE
                        }),
                    );
                    if quick.clicked() {
                        self.ids = [4, 121, 122, 123].into_iter().collect();
                        self.query.clear();
                    }
                }
                if ui
                    .add_enabled(!self.ids.is_empty(), Button::new("Auswahl leeren"))
                    .clicked()
                {
                    self.ids.clear()
                }
            });
            let low = self.query.trim().to_lowercase();
            let list = p
                .doc
                .items
                .iter()
                .filter(|i| low.is_empty() || desc(i).to_lowercase().contains(&low))
                .collect::<Vec<_>>();
            ui.separator();
            ScrollArea::vertical()
                .id_salt("Umformen · verfügbare Bauteile")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .max_height((c.screen_rect().height() - 272.).clamp(125., 459.))
                .show_rows(ui, 30., list.len(), |ui, range| {
                    for x in range {
                        let i = list[x];
                        let mut on = self.ids.contains(&i.id);
                        let label = if i.kind.is_opening() {
                            format!("{} · Wand #{} · {}", desc(i), i.host, mm(len(i)))
                        } else if atom(i) {
                            format!("{} · {} m", desc(i), location(i.a))
                        } else {
                            format!("{} · {}", desc(i), mm(len(i)))
                        };
                        if ui
                            .add_sized(
                                vec2(ui.available_width(), 30.),
                                egui::Checkbox::new(&mut on, label),
                            )
                            .changed()
                        {
                            if on {
                                self.ids.insert(i.id);
                            } else {
                                self.ids.remove(&i.id);
                            }
                        }
                    }
                });
            ui.separator();
            if !self.error.is_empty() {
                ui.label(txt(&self.error).color(RED));
            }
            ui.horizontal(|ui| {
                if button(ui, 104., "Schließen", false).clicked() {
                    close = true;
                }
                ui.label(txt(format!("{} gewählt", self.ids.len())));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ok = primary(ui, 128., "Weiter", !self.ids.is_empty())
                });
            });
        });
        (ok, close || r.should_close())
    }
}
impl Pad {
    fn header(&mut self, ui: &mut Ui, p: &Plan, w: f32) {
        let editing = self.review.is_none() && !self.asking;
        ui.horizontal(|ui| {
            ui.set_height(32.);
            ui.label(bold("Umformen", 20.));
            let title = if self.b.roots.len() == 1 {
                desc(self.b.first())
            } else {
                format!("{} Objekte", self.b.ids.len())
            };
            ui.label(
                txt(if w >= 750. {
                    format!(
                        "{} · {title} · Stand {}",
                        p.book.level_name(p.book.index()),
                        p.revision.current()
                    )
                } else {
                    title
                })
                .size(13.),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.narrow {
                    ui.selectable_value(
                        &mut self.side,
                        true,
                        if self.review.is_some() {
                            "Freigabe"
                        } else if self.asking {
                            "Auftrag"
                        } else {
                            "Maße"
                        },
                    );
                    ui.selectable_value(&mut self.side, false, "Zeichnung");
                }
                if editing
                    && ui
                        .button(if self.narrow {
                            "Auftrag"
                        } else {
                            "Auftrag eingeben"
                        })
                        .clicked()
                {
                    self.asking = true;
                    self.side = true;
                    self.error.clear();
                    self.view.previous = false;
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.set_height(28.);
            if editing {
                let linear = self.b.roots.len() == 1
                    && matches!(self.b.first().kind, Kind::Wall | Kind::Line);
                for (k, name) in eingabe::NAMES.iter().enumerate() {
                    let active = self.input.mode == k;
                    let btn = Button::new(bold(*name, 13.).color(if active { TEAL } else { NAVY }))
                        .stroke(egui::Stroke::NONE)
                        .fill(if active { crate::app::SOFT } else { WHITE })
                        .corner_radius(9);
                    if ui
                        .add_enabled(k < 3 || linear, btn)
                        .on_disabled_hover_text("Eine einzelne Wand oder Linie wählen.")
                        .clicked()
                    {
                        self.mode(k)
                    }
                }
            } else if self.offer.is_some() || self.review.is_some() {
                if ui
                    .selectable_value(&mut self.view.previous, true, "Bisher")
                    .clicked()
                {
                    self.side = false
                }
                if ui
                    .selectable_value(&mut self.view.previous, false, "Vorschlag")
                    .clicked()
                {
                    self.side = false
                }
                ui.label(
                    bold(
                        if self.offer.is_some() {
                            "Maße zugeordnet"
                        } else {
                            "Änderung prüfen"
                        },
                        14.,
                    )
                    .color(TEAL),
                );
            } else {
                ui.label(bold("Auftrag für die Auswahl", 15.));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Einpassen").clicked() {
                    self.view.fit();
                    self.side = false
                }
            });
        });
    }
    fn foot(&mut self, ui: &mut Ui, p: &mut Plan, w: f32) {
        let (msg, color) =
            if self.discard {
                ("Änderung verwerfen? Das Modell bleibt wie bisher.", RED)
            } else if self.stale {
                ("Der Plan hat sich geändert. Umformen neu starten.", RED)
            } else if !self.error.is_empty() {
                (self.error.as_str(), RED)
            } else if self.review.is_some() {
                (
                    "Übernahme als ein Schritt. Strg+Z macht ihn rückgängig.",
                    TEAL,
                )
            } else if self.asking && self.offer.is_none() {
                ("Nur der Auftragstext wird lokal verarbeitet.", SUB)
            } else if let Err(e) = &self.last_v {
                (e.as_str(), RED)
            } else if self.offer.is_some() {
                (
                    "Der Entwurf ist korrigierbar. Der Plan bleibt bis zur Übernahme unverändert.",
                    TEAL,
                )
            } else if self.narrow && self.side {
                (
                    "Eingaben in mm oder mit Einheit. Einpassen zeigt die Lage.",
                    SUB,
                )
            } else {
                (match self.input.mode{
                0=>"Klick setzt den Drehpunkt · Ziehen dreht · Umschalt verschiebt die Ansicht",
                1=>"Klick setzt einen Achspunkt · Ziehen richtet aus · Rad zoomt",
                2=>"Rahmen aufziehen · Innen ziehen für Versatz · Griffe ändern die Ecken",
                3=>"In der Zeichnung den Teilpunkt setzen · Alt setzt ohne Fang",
                _=>"Mit Klick das gewählte Ende festlegen · Negative Längen kürzen",
            },SUB)
            };
        ui.add_sized(
            vec2(w - 5., 18.),
            Label::new(txt(msg).size(13.).color(color)).truncate(),
        )
        .on_hover_text(msg);
        ui.horizontal(|ui| {
            ui.set_height(35.);
            if self.discard {
                if button(ui, 155., "Weiterarbeiten", false).clicked() {
                    self.discard = false
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, 190., "Entwurf verwerfen", true) {
                        self.close = true
                    }
                });
                return;
            }
            let back = if self.job.is_some() {
                "Abbrechen"
            } else if self.offer.is_some() {
                "Verwerfen"
            } else if self.review.is_some() {
                "Korrigieren"
            } else if self.asking {
                "Zurück"
            } else if self.pending() {
                "Abbrechen"
            } else {
                "Schließen"
            };
            if button(ui, 130., back, false).clicked() {
                self.back();
                return;
            }
            if self.editing() && self.input != self.base && ui.button("Zurücksetzen").clicked() {
                self.input = self.base.clone();
                self.source = None;
                self.error.clear();
                self.view.fit()
            }
            let ready = !self.stale && !self.voice;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let result = if self.review.is_some() {
                    if primary(ui, 206., "Änderung übernehmen", ready) {
                        self.commit(p)
                    } else {
                        Ok(())
                    }
                } else if self.offer.is_some() {
                    if primary(ui, 174., "In den Entwurf", ready) {
                        self.accept()
                    } else {
                        Ok(())
                    }
                } else if self.asking {
                    if self.job.is_none() && primary(ui, 157., "Auftrag prüfen", ready) {
                        self.direct()
                    } else {
                        Ok(())
                    }
                } else if primary(ui, 167., "Änderung prüfen", ready && self.last_v.is_ok()) {
                    self.prepare(p)
                } else {
                    Ok(())
                };
                if let Err(e) = result {
                    self.error = e
                }
            });
        });
    }
    fn drawing(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32) {
        let edit = self.editing();
        let v = self
            .review
            .as_ref()
            .map(|q| &q.preview)
            .or_else(|| self.last_v.as_ref().ok());
        if edit {
            self.view
                .draw(ui, w, h, p, &self.b, &mut self.input, v, true)
        } else {
            let mut shown = self.fields();
            self.view.draw(ui, w, h, p, &self.b, &mut shown, v, false)
        }
    }
    pub(super) fn show(&mut self, p: &mut Plan, c: &Context) {
        let r = Modal::new(Id::new("Umformen")).show(c, |ui| {
            let w = (c.screen_rect().width() - 60.).clamp(551., 1510.);
            let h = (c.screen_rect().height() - 212.).clamp(170., 930.);
            ui.set_width(w);
            self.narrow = w < 916.;
            let old = self.input.clone();
            self.header(ui, p, w);
            ui.separator();
            let req = self.fields().request();
            if self.last != req.as_ref().ok().copied() || req.is_err() {
                self.last = req.as_ref().ok().copied();
                self.last_v = req.and_then(|q| self.b.preview(p, q));
            }
            if self.narrow {
                ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                    if self.side {
                        self.panel(ui, p, w, h)
                    } else {
                        self.drawing(ui, p, w, h)
                    }
                });
            } else {
                let side = (w * 0.302).clamp(349., 415.);
                let a = w - side - 25.;
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(a, h), Layout::top_down(Align::Min), |ui| {
                        self.drawing(ui, p, a, h)
                    });
                    let (r, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                    ui.painter().rect_filled(r, 0., EDGE);
                    ui.allocate_ui_with_layout(vec2(side, h), Layout::top_down(Align::Min), |ui| {
                        self.panel(ui, p, side, h)
                    });
                });
            }
            if self.input != old {
                self.error.clear();
                c.request_repaint()
            }
            ui.separator();
            self.foot(ui, p, w);
        });
        if r.should_close() && !self.close {
            self.back()
        }
    }
}
