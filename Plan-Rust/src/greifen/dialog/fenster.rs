use super::*;
fn primary(ui: &mut Ui, w: f32, title: &str, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| button(ui, w, title, true))
        .inner
        .clicked()
}
impl Pad {
    fn back(&mut self, p: &mut Plan) {
        if self.pending.take().is_some() {
            return;
        }
        self.previous = false;
        self.scroll_top = true;
        self.clear();
        if self.review.take().is_some() {
            self.side = false;
            return;
        }
        if self.remote.open() {
            let sent = self.remote.running();
            self.remote.cancel();
            self.info = if sent {
                "Übertragung beendet. Die Antwort wird verworfen."
            } else {
                "Freigabe verworfen. Nichts gesendet."
            }
            .into();
            return;
        }
        if self.job.take().is_some() {
            self.info = "Auftrag abgebrochen. Maße und Text bleiben erhalten.".into();
            return;
        }
        if self.offer.take().is_some() {
            self.side = true;
            return;
        }
        if self.voice {
            self.voice = false;
            p.dictation = None;
            self.info = "Diktat verworfen.".into();
            return;
        }
        if self.prompt {
            self.prompt = false;
            self.side = false;
            return;
        }
        if self.editing {
            self.fill(self.focus, false);
            return;
        }
        self.ask(p, Pending::Close)
    }
    fn header(&mut self, ui: &mut Ui, p: &mut Plan, w: f32) {
        let item = &self.basis.original;
        let id = item.id;
        let name = format!("{} #{}", typ(item), id);
        let full = format!("{name} · Wand #{}", item.host);
        let can = self.editable() && !self.editing;
        ui.horizontal(|ui| {
            ui.set_height(31.);
            ui.label(bold("Am Bauteil ändern", 17.));
            if can {
                let mut next = None;
                egui::ComboBox::from_id_salt("Öffnungen im Geschoss")
                    .width(if self.narrow { 164. } else { 239. })
                    .truncate()
                    .selected_text(if self.narrow { &name } else { &full })
                    .show_ui(ui, |ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.search)
                                .hint_text("Nummer oder Art suchen")
                                .desired_width(218.),
                        );
                        let s = self.search.trim().to_lowercase();
                        let matches = self
                            .catalogue
                            .iter()
                            .filter(|(_, name)| s.is_empty() || name.to_lowercase().contains(&s));
                        for (i, t) in matches.take(200) {
                            if ui.selectable_label(*i == id, t).clicked() {
                                next = Some(*i)
                            }
                        }
                        if self.catalogue.len() > 200 {
                            ui.label(
                                txt("Suche eingrenzen · bis zu 200 Treffer")
                                    .size(12.)
                                    .color(SUB),
                            );
                        }
                    });
                if let Some(n) = next.filter(|n| *n != id) {
                    self.ask(p, Pending::Select(n))
                }
            } else {
                ui.add(
                    Label::new(bold(if self.narrow { &name } else { &full }, 15.).color(TEAL))
                        .truncate(),
                );
            }
            if !self.narrow {
                ui.label(
                    txt(format!("{} · {}", self.basis.label, m(self.basis.z)))
                        .size(13.5)
                        .color(SUB),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.narrow {
                    if ui
                        .selectable_label(
                            self.side,
                            if self.review.is_some() {
                                "Prüfung"
                            } else if self.prompt {
                                "Auftrag"
                            } else {
                                "Maße"
                            },
                        )
                        .clicked()
                    {
                        self.side = true
                    }
                    if ui.selectable_label(!self.side, "Zeichnung").clicked() {
                        self.side = false
                    }
                } else if can {
                    if button(ui, 182., "Auftrag eingeben", false).clicked() {
                        self.open_prompt()
                    }
                    if w > 1090. {
                        ui.label(
                            txt(format!("Wandlänge {}", m(self.basis.length)))
                                .size(13.5)
                                .color(SUB),
                        );
                    }
                } else if self.review.is_some() || self.offer.is_some() {
                    self.comparison(ui)
                } else {
                    ui.label(
                        txt(if self.editing {
                            "Maß eingeben"
                        } else if self.remote.open() {
                            "Freigabe prüfen"
                        } else if self.prompt {
                            "Auftrag"
                        } else {
                            "Entwurf"
                        })
                        .size(14.)
                        .color(SUB),
                    );
                }
            });
        });
        if self.narrow && (self.review.is_some() || self.offer.is_some()) {
            ui.horizontal(|ui| {
                self.comparison(ui);
                ui.label(txt(&full).size(13.).color(SUB));
            });
        }
    }
    fn open_prompt(&mut self) {
        self.clear();
        self.prompt = true;
        self.side = true;
        self.scroll_top = true;
        self.previous = false;
    }
    fn comparison(&mut self, ui: &mut Ui) {
        let a = ui
            .selectable_value(&mut self.previous, false, "Vorschlag")
            .changed();
        let b = ui
            .selectable_value(&mut self.previous, true, "Bisher")
            .changed();
        if a || b {
            self.side = false
        }
    }
    fn numeric(&mut self, ui: &mut Ui, w: f32) {
        let label = self.focus.label(self.draft.station, self.door());
        let k = Id::new(("Direkt am Maß", self.basis.original.id, self.focus.index()));
        ui.label(bold(label, 14.));
        let mut response = TextEdit::singleline(&mut self.field)
            .desired_width((w - 407.).clamp(111., 218.))
            .char_limit(25)
            .id(k)
            .show(ui);
        if std::mem::take(&mut self.focus_next) {
            response.response.request_focus();
            let sel = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(self.field.chars().count()),
            );
            response.state.cursor.set_char_range(Some(sel));
            response.state.store(ui.ctx(), k);
            ui.ctx().request_repaint();
        }
        if response.response.changed() {
            self.clear()
        }
        let enter = response.response.lost_focus() && ui.input(|e| e.key_pressed(egui::Key::Enter));
        if w > 659. {
            ui.label(txt("mm, cm oder m").size(13.).color(SUB));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if primary(ui, 133., "Einsetzen", true) || enter {
                if let Err(e) = self.edit_value() {
                    self.error = e
                }
            } else if ui.button("Abbrechen").clicked() {
                self.fill(self.focus, false)
            }
        });
    }
    fn foot(&mut self, ui: &mut Ui, p: &mut Plan, w: f32) {
        let valid = self.basis.valid(self.draft.size);
        let can = self.current(p) && self.pending.is_none();
        let (msg, color) = if self.pending.is_some() {
            (
                "Aktuelle Eingaben verwerfen? Das Haus bleibt unverändert.",
                RED,
            )
        } else if !can {
            (
                "Modell oder Auswahl geändert. Öffnung erneut aufrufen.",
                RED,
            )
        } else if !self.error.is_empty() {
            (self.error.as_str(), RED)
        } else if let Err(e) = &valid {
            (e.as_str(), RED)
        } else if self.review.is_some() {
            (
                "Maße und Wandvolumen prüfen. Strg+Z nimmt die Änderung gemeinsam zurück.",
                TEAL,
            )
        } else if self.offer.is_some() {
            (
                "Der Auftrag ist ein Vorschlag. Im Entwurf kannst du alle Werte korrigieren.",
                TEAL,
            )
        } else if !self.info.is_empty() {
            (self.info.as_str(), TEAL)
        } else if self.editing {
            (
                "Einheit optional · ohne Einheit in mm · Eingabetaste zum Einsetzen",
                SUB,
            )
        } else if self.remote.open() {
            ("Nur nach einmaliger Freigabe über ChatGPT senden.", SUB)
        } else if self.prompt {
            ("Ziel, Breite, Lage und Höhen prüfen. Im Plan ändert sich erst nach der Freigabe etwas.",SUB)
        } else if self.view.mode == Mode::Space {
            (
                "Punkt ziehen oder Zahl anklicken · Ziehen dreht die Ansicht · Umschalt verschiebt",
                SUB,
            )
        } else {
            (
                "Punkt ziehen oder Zahl anklicken · Mausrad zum Zoomen · Doppelklick zum Einpassen",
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
            if let Some(q) = self.pending {
                if button(ui, 154., "Weiterarbeiten", false).clicked() {
                    self.pending = None
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 174., "Verwerfen", true).clicked() {
                        self.choose(p, q)
                    }
                });
                return;
            }
            if self.editing {
                self.numeric(ui, w);
                return;
            }
            if self.review.is_some() {
                if button(ui, 135., "Korrigieren", false).clicked() {
                    self.back(p)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(
                        ui,
                        218.,
                        if self.door() {
                            "Tür übernehmen"
                        } else {
                            "Fenster übernehmen"
                        },
                        can && !self.previous,
                    ) {
                        if let Err(e) = self.submit(p) {
                            self.error = e
                        }
                    }
                });
                return;
            }
            if self.prompt {
                let offer = self.offer.is_some();
                let sending = self.remote.open();
                let busy = self.remote.running() || self.job.is_some() || self.voice;
                if button(
                    ui,
                    146.,
                    if busy {
                        "Abbrechen"
                    } else if sending {
                        "Nicht senden"
                    } else if offer {
                        "Verwerfen"
                    } else {
                        "Zurück"
                    },
                    false,
                )
                .clicked()
                {
                    self.back(p);
                    return;
                }
                if sending || busy {
                    if self.narrow && !self.side && ui.button("Zum Auftrag").clicked() {
                        self.side = true
                    }
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(
                        ui,
                        186.,
                        if offer {
                            "In den Entwurf"
                        } else {
                            "Auftrag prüfen"
                        },
                        can && !self.previous,
                    ) {
                        let r = if offer { self.accept() } else { self.direct() };
                        if let Err(e) = r {
                            self.error = e
                        }
                    }
                });
                return;
            }
            if button(ui, 114., "Schließen", false).clicked() {
                self.ask(p, Pending::Close)
            }
            if self.narrow && ui.add_enabled(can, Button::new("Auftrag")).clicked() {
                self.open_prompt()
            }
            if ui.add_enabled(can, Button::new("Maß eingeben")).clicked() {
                self.fill(self.focus, true)
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(
                    ui,
                    166.,
                    "Maße prüfen",
                    can && valid.is_ok() && !self.draft.size.same(&self.basis.prior),
                ) {
                    if let Err(e) = self.prepare(p) {
                        self.error = e
                    }
                }
            });
        });
    }
    fn canvas(&mut self, ui: &mut Ui, w: f32, h: f32, p: &Plan) {
        let d = self.display();
        let can = self.editable() && !self.editing;
        let input = self.view.canvas(
            ui,
            w,
            h,
            p,
            &self.basis,
            d.size,
            d.station,
            d.hold,
            self.focus,
            can,
        );
        if can {
            if let Some(size) = input.size {
                self.draft.size = size
            }
            if let Some(a) = input.edit {
                self.fill(a, input.size.is_none());
                ui.ctx().request_repaint()
            }
        }
    }
    pub(super) fn show(&mut self, p: &mut Plan, c: &Context) {
        let r = Modal::new(Id::new("Öffnung greifen")).show(c, |ui| {
            let w = (c.screen_rect().width() - 60.).clamp(551., 1510.);
            self.narrow = w < 916.;
            let extra = if self.narrow && (self.review.is_some() || self.offer.is_some()) {
                28.
            } else {
                0.
            };
            let h = (c.screen_rect().height() - 212. - extra).clamp(154., 930.);
            ui.set_width(w);
            self.header(ui, p, w);
            ui.separator();
            if self.narrow {
                ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                    if self.side {
                        self.panel(ui, p, w, h)
                    } else {
                        self.canvas(ui, w, h, p)
                    }
                });
            } else {
                let side = (w * 0.302).clamp(349., 415.);
                let a = w - side - 25.;
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(a, h), Layout::top_down(Align::Min), |ui| {
                        self.canvas(ui, a, h, p)
                    });
                    let (r, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                    ui.painter().rect_filled(r, 0., EDGE);
                    ui.allocate_ui_with_layout(vec2(side, h), Layout::top_down(Align::Min), |ui| {
                        self.panel(ui, p, side, h)
                    });
                });
            }
            ui.separator();
            self.foot(ui, p, w);
        });
        if r.should_close() && !self.close {
            self.back(p)
        }
    }
}
