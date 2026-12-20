use super::*;
fn primary(ui: &mut Ui, w: f32, title: &str, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| button(ui, w, title, true))
        .inner
        .clicked()
}
impl Pad {
    fn back(&mut self, p: &mut Plan) {
        self.clear();
        self.previous = false;
        self.top = true;
        if self.pending.take().is_some() {
            return;
        }
        if self.receipt.take().is_some() {
            self.side = false;
            return;
        }
        if self.remote.open() {
            let sent = self.remote.running();
            self.remote.cancel();
            self.info = if sent {
                "Übertragung beendet. Antwort wird verworfen."
            } else {
                "Nicht gesendet."
            }
            .into();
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
            self.side = true;
            return;
        }
        if self.dirty() {
            self.side = true;
            self.pending = Some(Pending::Close)
        } else {
            self.close = true
        }
    }
    fn header(&mut self, ui: &mut Ui, p: &mut Plan, w: f32) {
        let actions = self.pending.is_none() && !self.locked();
        ui.horizontal(|ui| {
            ui.set_height(31.);
            ui.label(bold("Fensterfamilien", 17.));
            if let Some(q) = &self.draft.base {
                ui.label(bold(format!("V{}", q.revision()), 13.).color(TEAL));
            } else {
                ui.label(txt("Neu").size(13.).color(TEAL));
            }
            if !self.narrow {
                ui.add_sized(
                    vec2((w - 694.).clamp(170., 314.), 26.),
                    Label::new(txt(&self.draft.config.name).size(14.).color(SUB)).truncate(),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.pending.is_none()
                    && !self.locked()
                    && button(ui, 95., "Schließen", false).clicked()
                {
                    self.back(p)
                }
                if self.narrow
                    && self.pending.is_none()
                    && button(
                        ui,
                        97.,
                        if self.side { "Ansicht" } else { "Einstellen" },
                        false,
                    )
                    .clicked()
                {
                    self.side = !self.side
                }
                if !self.narrow && actions {
                    ui.label(
                        txt(format!("{} gewählt", self.draft.selected.len()))
                            .size(13.)
                            .color(SUB),
                    );
                }
            });
        });
        ui.separator();
        if actions {
            ui.horizontal_wrapped(|ui| {
                for (page, name) in [
                    (Page::Profile, "Profil"),
                    (Page::Bounds, "Grenzmaße"),
                    (Page::List, "Fenster"),
                    (Page::Library, "Büro"),
                    (Page::Agent, "KI-Auftrag"),
                ] {
                    if ui
                        .selectable_label(self.page == page, bold(name, 13.))
                        .clicked()
                    {
                        self.goto(page)
                    }
                }
            });
        } else {
            let state = if self.receipt.is_some() {
                "Freigabe im Projekt"
            } else if self.pending.is_some() {
                "Entscheidung prüfen"
            } else if self.remote.open() {
                "Konto und Datenübermittlung"
            } else if self.offer.is_some() {
                "Maßzuordnung prüfen"
            } else {
                "Auftrag für die Fensterteilung"
            };
            ui.horizontal(|ui| {
                ui.set_height(27.);
                ui.label(bold(state, 14.).color(TEAL));
            });
        }
        ui.add_space(5.);
    }
    fn foot(&mut self, ui: &mut Ui, p: &mut Plan, w: f32) {
        let changed = self.draft.selected.len();
        let fallback = match self.page {
            Page::Library => "Büro und Haus getrennt sichern.".to_owned(),
            Page::Agent if self.job.is_some() || self.remote.running() => {
                "Die KI ordnet die Maße zu.".to_owned()
            }
            Page::Agent if self.offer.is_none() => {
                "Auftrag prüfen und Zuordnung wählen.".to_owned()
            }
            _ if changed == 0 => "Fenster wählen oder Vorlage im Büro sichern.".into(),
            _ => format!("{changed} gewählt · im Haus noch unverändert"),
        };
        let (msg, color) = if !self.error.is_empty() {
            (self.error.clone(), RED)
        } else if !self.info.is_empty() {
            (self.info.clone(), TEAL)
        } else {
            (fallback, SUB)
        };
        let prompt = !self.error.is_empty()
            || self.offer.is_some()
            || self.receipt.is_some()
            || self.pending.is_some();
        let note = |ui: &mut Ui, max: f32| {
            ui.add_sized(
                vec2(max, 22.),
                Label::new(txt(msg.clone()).color(color).size(13.)).truncate(),
            )
            .on_hover_text(&msg);
        };
        if self.narrow && prompt {
            ui.horizontal(|ui| {
                note(ui, w - 2.);
            });
        }
        ui.horizontal(|ui| {
            ui.set_height(35.);
            if !self.narrow || !prompt {
                let used = if self.pending.is_some() || self.locked() {
                    369.
                } else if self.page == Page::Library {
                    371.
                } else {
                    211.
                };
                if w > used + 145. {
                    note(ui, w - used - 18.)
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(ref pending) = self.pending {
                    let publish = matches!(pending, Pending::Publish(_));
                    let name = match pending {
                        Pending::Publish(_) => "Neuen Stand sichern",
                        Pending::Switch(_) => "Verwerfen und öffnen",
                        Pending::Close => "Entwurf verwerfen",
                    };
                    if primary(ui, 192., name, !publish || !self.stale) {
                        if let Err(e) = self.approve() {
                            self.error = e
                        }
                    }
                    if button(ui, 100., "Zurück", false).clicked() {
                        self.back(p)
                    }
                } else if self.receipt.is_some() {
                    if primary(
                        ui,
                        187.,
                        "Ins Haus übernehmen",
                        !self.stale && !self.previous,
                    ) {
                        if let Err(e) = self.apply(p) {
                            self.error = e
                        }
                    }
                    if button(ui, 120., "Bearbeiten", false).clicked() {
                        self.back(p)
                    }
                } else if self.offer.is_some() {
                    if primary(ui, 180., "In den Entwurf", !self.stale && !self.previous) {
                        if let Err(e) = self.accept() {
                            self.error = e
                        }
                    }
                    if button(ui, 115., "Verwerfen", false).clicked() {
                        self.back(p)
                    }
                } else if self.remote.open() || self.job.is_some() || self.voice {
                    if button(ui, 125., "Abbrechen", false).clicked() {
                        self.back(p)
                    }
                } else {
                    if primary(
                        ui,
                        178.,
                        if changed > 0 {
                            "Änderungen prüfen"
                        } else {
                            "Fenster wählen"
                        },
                        !self.stale,
                    ) {
                        if changed == 0 {
                            self.goto(Page::List)
                        } else if let Err(e) = self.examine(p) {
                            self.error = e
                        }
                    }
                    if self.page == Page::Library
                        && ui
                            .add_enabled_ui(self.editable() && self.shelf.is_some(), |ui| {
                                button(ui, 152., "Im Büro sichern", false)
                            })
                            .inner
                            .clicked()
                    {
                        if let Err(e) = self.request_save() {
                            self.error = e
                        }
                    }
                }
            });
        });
    }
    fn panel(&mut self, ui: &mut Ui, w: f32, h: f32, p: &mut Plan) {
        let mut scroll = ScrollArea::vertical()
            .id_salt("Fensterfamiliendetails")
            .auto_shrink([false, false])
            .max_height(h);
        if std::mem::take(&mut self.top) {
            scroll = scroll.vertical_scroll_offset(0.)
        }
        scroll.show(ui, |ui| {
            ui.set_width((w - 19.).max(260.));
            if self.pending.is_some() {
                self.consent(ui)
            } else if self.receipt.is_some() {
                self.review(ui)
            } else {
                ui.add_enabled_ui(!self.stale, |ui| match self.page {
                    Page::Profile => self.profile(ui),
                    Page::Bounds => self.bounds(ui),
                    Page::List => self.list(ui),
                    Page::Library => self.library(ui, p),
                    Page::Agent => self.agent(ui, p),
                });
            }
            if !self.error.is_empty() {
                ui.add_space(8.);
                ui.label(txt(&self.error).color(RED).size(13.));
            }
            ui.add_space(14.);
        });
    }
    pub(super) fn show(&mut self, p: &mut Plan, c: &Context) {
        let r = Modal::new(Id::new("Fensterfamilie bearbeiten")).show(c, |ui| {
            let w = (c.screen_rect().width() - 60.).clamp(531., 1510.);
            self.narrow = w < 939.;
            let h = (c.screen_rect().height() - if self.narrow { 227. } else { 199. })
                .clamp(156., 896.);
            ui.set_width(w);
            self.header(ui, p, w);
            let layout = Layout::top_down(Align::Min);
            if self.narrow {
                ui.allocate_ui_with_layout(vec2(w, h), layout, |ui| {
                    if self.side {
                        self.panel(ui, w, h, p)
                    } else {
                        self.canvas(ui, w, h)
                    }
                });
            } else {
                let side = (w * 0.326).clamp(365., 422.);
                let a = w - side - 25.;
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(a, h), layout, |ui| self.canvas(ui, a, h));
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
        if r.should_close() && !self.close {
            self.back(p)
        }
    }
}
