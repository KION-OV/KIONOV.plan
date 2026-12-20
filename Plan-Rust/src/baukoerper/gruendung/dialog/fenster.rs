use super::*;
fn primary(ui: &mut Ui, w: f32, title: &str, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| button(ui, w, title, true))
        .inner
        .clicked()
}
impl Pad {
    pub(super) fn tool_hint(&self) -> &'static str {
        match (self.tool, self.first.is_some()) {
            (Tool::Move, _) => {
                "Fundament wählen und Griffe ziehen. Mausrad zoomt, Mitteltaste verschiebt."
            }
            (Tool::Tie, _) => "Wand im gewählten Geschoss anklicken. Die Achse bleibt verknüpft.",
            (Tool::Pad, _) => {
                "Mittelpunkt setzen. Länge, Breite und Richtung unter Maße bearbeiten."
            }
            (Tool::Plate, false) => "Erste Ecke der neuen Platte setzen.",
            (Tool::Plate, true) => "Gegenüberliegende Ecke der Platte setzen.",
            (Tool::Strip, false) => "Punkt A setzen. Mit Umschalt rechtwinklig zeichnen.",
            (Tool::Strip, true) => "Punkt B setzen. Strg schaltet den Fang vorübergehend aus.",
            (Tool::Axis, false) => "Schnitt A–A beginnen. Der Plan speichert beide Punkte.",
            (Tool::Axis, true) => "Zweiten Schnittpunkt setzen.",
        }
    }
    fn back(&mut self, p: &mut Plan) {
        self.clear();
        self.previous = false;
        self.top = true;
        if std::mem::take(&mut self.pending) {
            return;
        }
        if self.first.take().is_some() {
            return;
        }
        if self.receipt.take().is_some() {
            return;
        }
        if self.remote.open() {
            self.info = if self.remote.running() {
                "Übertragung beendet. Antwort wird verworfen."
            } else {
                "Nicht gesendet."
            }
            .into();
            self.remote.cancel();
            return;
        }
        if self.job.take().is_some() {
            self.info = "Auftrag abgebrochen.".into();
            return;
        }
        if self.voice {
            self.voice = false;
            p.dictation = None;
            return;
        }
        if self.offer.take().is_some() {
            self.info = "Vorschlag verworfen.".into();
            return;
        }
        if self.tool != Tool::Move {
            self.reset_touch();
            return;
        }
        if self.dirty() {
            self.side = true;
            self.pending = true
        } else {
            self.close = true
        }
    }
    fn header(&mut self, ui: &mut Ui, p: &mut Plan) {
        let actions = self.editable();
        ui.horizontal(|ui| {
            ui.set_height(31.);
            ui.label(bold("Gründung", 17.));
            if !self.narrow {
                ui.label(txt(p.book.meta.project.clone()).size(13.).color(SUB))
                    .on_hover_text("Projekt");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.pending
                    && !self.locked()
                    && self.receipt.is_none()
                    && self.offer.is_none()
                    && button(ui, 98., "Schließen", false).clicked()
                {
                    self.reset_touch();
                    self.back(p)
                }
                if self.narrow
                    && !self.pending
                    && button(
                        ui,
                        98.,
                        if self.side { "Ansicht" } else { "Eingabe" },
                        false,
                    )
                    .clicked()
                {
                    self.side = !self.side
                }
                if actions {
                    if ui
                        .add_enabled(!self.redo.is_empty(), Button::new("Wiederholen"))
                        .clicked()
                    {
                        self.restore(p, true)
                    }
                    if ui
                        .add_enabled(!self.undo.is_empty(), Button::new("Zurück"))
                        .clicked()
                    {
                        self.restore(p, false)
                    }
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.set_height(29.);
            if actions && (!self.narrow || !self.side) {
                for (v, t) in [
                    (View::Plan, "Grundriss"),
                    (View::Section, "Schnitt A–A"),
                    (View::Long, "Längsschnitt"),
                    (View::Sheet, "Blatt"),
                ] {
                    let ok = v == View::Plan
                        || !self.draft.data.is_empty()
                            && (v != View::Long || self.selected.is_some());
                    if ui
                        .add_enabled_ui(ok, |ui| ui.selectable_label(v == self.view, bold(t, 13.)))
                        .inner
                        .clicked()
                    {
                        self.view = v;
                        self.reset_touch();
                        self.side = false;
                    }
                }
                if self.view == View::Plan && ui.button("Einpassen").clicked() {
                    self.reset_camera()
                }
            }
            if actions && (!self.narrow || self.side) {
                ui.with_layout(
                    if self.narrow {
                        Layout::left_to_right(Align::Center)
                    } else {
                        Layout::right_to_left(Align::Center)
                    },
                    |ui| {
                        let mut tabs = [
                            (Page::Draw, "Zeichnen"),
                            (Page::Measures, "Maße"),
                            (Page::Agent, "KI-Auftrag"),
                        ];
                        if !self.narrow {
                            tabs.reverse()
                        }
                        for (tab, name) in tabs {
                            if ui
                                .selectable_label(self.page == tab, bold(name, 13.))
                                .clicked()
                            {
                                self.page = tab;
                                self.top = true;
                                self.reset_touch();
                                self.clear();
                            }
                        }
                    },
                );
            }
            if self.offer.is_some() || self.receipt.is_some() {
                ui.label(
                    bold(
                        if self.offer.is_some() {
                            "Vorschlag"
                        } else {
                            "Änderungen prüfen"
                        },
                        14.,
                    )
                    .color(TEAL),
                );
                ui.selectable_value(&mut self.previous, true, "Bisher");
                ui.selectable_value(&mut self.previous, false, "Vorschau");
                if !self.narrow {
                    ui.separator();
                    ui.selectable_value(&mut self.view, View::Plan, "Grundriss");
                    ui.selectable_value(&mut self.view, View::Section, "Schnitt A–A");
                    if self.selected.is_some() {
                        ui.selectable_value(&mut self.view, View::Long, "Längsschnitt");
                    }
                    ui.selectable_value(&mut self.view, View::Sheet, "Blatt");
                }
            } else if self.locked() {
                ui.label(
                    bold(
                        if self.remote.open() {
                            "Konto und Daten"
                        } else {
                            "Auftrag"
                        },
                        14.,
                    )
                    .color(TEAL),
                );
            } else if self.pending {
                ui.label(bold("Entwurf schließen", 14.));
            }
        });
    }
    fn export(&mut self, p: &Plan, pdf: bool) -> R<()> {
        p.export_ready()?;
        if self.dirty() || !self.draft.matches(p) {
            return Err("Entwurf zuerst übernehmen.".into());
        }
        let b = &p.book;
        let s = &b.volumes.footings;
        let (ext, bytes) = if pdf {
            ("pdf", s.pdf(b, &b.meta)?)
        } else {
            ("csv", s.schedule(b, &b.meta)?)
        };
        let path = rfd::FileDialog::new()
            .set_title("Gründung sichern")
            .add_filter("Gründung", &[ext])
            .set_file_name(format!("Gruendung.{}", ext))
            .save_file();
        if let Some(mut f) = path {
            if f.extension().is_none() {
                f.set_extension(ext);
            }
            if !f
                .extension()
                .and_then(|v| v.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case(ext))
            {
                return Err(format!("Zieldatei mit der Endung .{ext} wählen."));
            }
            crate::dateien::publish(&f, &bytes, |_| Ok(()))?;
            self.clear();
            self.info = format!("Gründung als {} gesichert.", ext.to_uppercase());
        }
        Ok(())
    }
    fn foot(&mut self, ui: &mut Ui, p: &mut Plan, w: f32) {
        let comparing = self.offer.is_some() || self.receipt.is_some() || self.pending;
        let s = &self.draft.data;
        let summary = if self.pending {
            "Ungesicherte Änderungen".into()
        } else if self.stale {
            "Planstand geändert".into()
        } else if self.previous {
            "Bisheriger Stand".into()
        } else if self.offer.is_some() {
            "Maße vor Übernahme prüfen".into()
        } else if self.job.is_some() {
            "Lokales Modell arbeitet …".into()
        } else if self.dirty() {
            "Entwurf · im Haus unverändert".into()
        } else {
            format!("{} Fundamente · {} Platten", s.items.len(), s.bases.len())
        };
        let message = if !self.error.is_empty() {
            self.error.clone()
        } else if !self.info.is_empty() {
            self.info.clone()
        } else {
            summary
        };
        let reserved = if comparing {
            343.
        } else if !self.dirty() && !s.is_empty() {
            375.
        } else {
            213.
        };
        ui.horizontal(|ui| {
            ui.set_height(35.);
            ui.add_sized(
                vec2((w - reserved).max(134.), 29.),
                Label::new(txt(&message).size(13.).color(if self.error.is_empty() {
                    SUB
                } else {
                    RED
                }))
                .truncate(),
            )
            .on_hover_text(message);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.pending {
                    if button(ui, 172., "Weiterarbeiten", true).clicked() {
                        self.pending = false
                    }
                    if button(ui, 123., "Verwerfen", false).clicked() {
                        self.close = true
                    }
                } else if self.locked() {
                    if button(ui, 122., "Abbrechen", false).clicked() {
                        self.back(p)
                    }
                } else if self.offer.is_some() {
                    if primary(ui, 167., "In den Entwurf", !self.stale && !self.previous) {
                        if let Err(e) = self.accept() {
                            self.error = e
                        }
                    }
                    if button(ui, 125., "Ablehnen", false).clicked() {
                        self.back(p)
                    }
                } else if let Some(review) = &self.receipt {
                    if primary(
                        ui,
                        189.,
                        "Ins Haus übernehmen",
                        !self.stale && !self.previous,
                    ) {
                        match review.apply(p, &self.draft) {
                            Err(e) => self.error = e,
                            Ok(()) => {
                                self.close = true;
                                p.note(
                                    "Gründung übernommen. Mit Strg+Z gemeinsam zurücknehmen.",
                                    false,
                                )
                            }
                        }
                    }
                    if button(ui, 112., "Bearbeiten", false).clicked() {
                        self.back(p)
                    }
                } else if !self.dirty() && !self.draft.data.is_empty() {
                    for (pdf, t) in [(true, "PDF sichern …"), (false, "Liste sichern …")] {
                        if primary(ui, 144., t, !self.stale) {
                            if let Err(e) = self.export(p, pdf) {
                                self.error = e
                            }
                        }
                    }
                } else if primary(
                    ui,
                    183.,
                    "Änderungen prüfen",
                    self.dirty() && self.editable(),
                ) {
                    if let Err(e) = self.review(p) {
                        self.error = e;
                        self.side = true
                    }
                }
            });
        });
    }
    fn panel(&mut self, ui: &mut Ui, w: f32, h: f32, p: &mut Plan) {
        let mut scroll = ScrollArea::vertical()
            .id_salt("Fundamente")
            .auto_shrink([false, false])
            .max_height(h);
        if std::mem::take(&mut self.top) {
            scroll = scroll.vertical_scroll_offset(0.)
        }
        scroll.show(ui,|ui|{
            ui.set_width((w-19.).max(260.));
            if self.pending{
                title(ui,"Entwurf verwerfen?");
                hint(ui,"Der Projektstand bleibt erhalten. Die noch nicht übernommenen Angaben gehen beim Verwerfen verloren.");
            }else if self.receipt.is_some(){self.check_list(ui,p)}
            else{ui.add_enabled_ui(!self.stale,|ui|match self.page{
                Page::Draw=>self.draw_menu(ui,p),
                Page::Measures=>self.measures(ui,p),
                Page::Agent=>self.agent(ui,p)
            });}
            if !self.error.is_empty(){ui.add_space(6.);ui.label(txt(&self.error).color(RED).size(13.));}
            ui.add_space(14.);
        });
    }
    pub(super) fn show(&mut self, p: &mut Plan, c: &Context) {
        let r = Modal::new(Id::new("Gründung bearbeiten")).show(c, |ui| {
            let w = (c.screen_rect().width() - 60.).clamp(531., 1510.);
            self.narrow = w < 939.;
            let h = (c.screen_rect().height() - if self.narrow { 227. } else { 199. })
                .clamp(156., 896.);
            ui.set_width(w);
            self.header(ui, p);
            if self.last.is_none() {
                self.last = Some(self.save())
            }
            let layout = Layout::top_down(Align::Min);
            if self.narrow {
                ui.allocate_ui_with_layout(vec2(w, h), layout, |ui| {
                    if self.side {
                        self.panel(ui, w, h, p)
                    } else {
                        self.canvas(p, ui, w, h)
                    }
                });
            } else {
                let side = (w * 0.326).clamp(365., 422.);
                let a = w - side - 25.;
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(a, h), layout, |ui| self.canvas(p, ui, a, h));
                    let (r, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                    ui.painter().rect_filled(r, 0., EDGE);
                    ui.allocate_ui_with_layout(vec2(side, h), layout, |ui| {
                        self.panel(ui, side, h, p)
                    });
                });
            }
            ui.separator();
            self.foot(ui, p, w)
        });
        let held = c.input(|i| i.pointer.primary_down()) || c.wants_keyboard_input();
        self.record(held);
        if r.should_close() && !self.close {
            self.back(p)
        }
    }
}
