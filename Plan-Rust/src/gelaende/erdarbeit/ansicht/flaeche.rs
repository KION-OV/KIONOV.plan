use super::*;
use crate::{
    app::{bold, txt, EDGE, INK, NAVY, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::*;
fn hint(ui: &mut Ui, w: f32, s: String, c: Color32) {
    ui.add_sized(
        vec2(w, 21.),
        Label::new(txt(&s).size(13.5).color(c)).truncate(),
    )
    .on_hover_text(s);
}
impl Pad {
    fn note(&self, ui: &mut Ui, w: f32) {
        let message = if self.failure {
            ("Projekt geändert. Die Bilanz neu öffnen.".into(), RED)
        } else if !self.error.is_empty() {
            (self.error.clone(), RED)
        } else if !self.invalid.is_empty() {
            (self.invalid.clone(), RED)
        } else if self.discard {
            ("Beim Verwerfen geht der Entwurf verloren.".into(), RED)
        } else if self.confirm.as_ref().is_some_and(|s| s.work.is_none()) {
            (
                "Nur den Entwurf und seine Bilanz entfernen. Der Bestand bleibt erhalten.".into(),
                RED,
            )
        } else if let Some((q, c)) =
            self.pinned
                .or(self.pointer)
                .zip(if self.proposal.is_some() && !self.previous {
                    self.proposal_image.as_ref().map(|(a, _)| a)
                } else {
                    self.calc.as_ref()
                })
        {
            let (a, b) = c.at(q);
            let z = |v: Option<f64>| v.map(bilanz::z).unwrap_or_else(|| "offen".into());
            let delta = match (a, b) {
                (Some(a), Some(b)) => format!("Δ {}", bilanz::z(b - a)),
                _ => "außerhalb".into(),
            };
            (
                format!(
                    "X {}   Y {}    ·    Bestand {}    →    Ziel {}    ·    {delta}",
                    bilanz::decimal(q.x, 3),
                    bilanz::decimal(q.y, 3),
                    z(a),
                    z(b)
                ),
                INK,
            )
        } else if !self.info.is_empty() {
            (self.info.clone(), TEAL)
        } else if self.calc.as_ref().is_some_and(|c| partial(c.result.totals)) {
            ("Grau markierte Flächen fehlen im Vergleich. Nur die Überdeckung fließt in die Mengen ein.".into(),RED)
        } else if self.ask {
            (
                "Die Berechnung verwendet nur diese Eingabe und das örtliche Gelände.".into(),
                SUB,
            )
        } else if self.confirm.is_some() {
            (
                "Übernahme als ein Schritt. Strg+Z stellt den vorherigen Stand wieder her.".into(),
                SUB,
            )
        } else if self.form.stock.is_none() {
            (
                "Aus lokalen Punkten mit Höhen oder einem Beispiel starten.".into(),
                SUB,
            )
        } else {
            ("Punkt anklicken, um das Höhenpaar zu halten. Rechtsklick löst die Markierung. Das Mausrad zoomt.".into(),SUB)
        };
        hint(ui, w - 4., message.0, message.1);
    }
    fn header(&mut self, ui: &mut Ui, narrow: bool) {
        ui.horizontal(|ui| {
            ui.set_height(31.);
            ui.label(bold("Abtrag und Auftrag", 20.).color(NAVY));
            if !narrow {
                ui.add_space(6.);
                ui.label(
                    txt(format!("Grundstück    /    Stand {}", self.revision))
                        .size(13.)
                        .color(SUB),
                );
            }
            if self.confirm.is_some() {
                ui.label(bold("Prüfung", 14.).color(TEAL));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if narrow {
                    ui.selectable_value(
                        &mut self.side,
                        true,
                        if self.ask {
                            "Auftrag"
                        } else if self.confirm.is_some() {
                            "Freigabe"
                        } else {
                            "Eingabe"
                        },
                    );
                    ui.selectable_value(&mut self.side, false, "Karte");
                } else if self.confirm.is_none() {
                    if !self.ask {
                        if ui
                            .add_enabled(
                                self.form.second.is_none() && self.form.stock.is_some(),
                                Button::new("Auftrag eingeben"),
                            )
                            .on_disabled_hover_text("Zuerst Bestand und Planum wählen.")
                            .clicked()
                        {
                            self.ask = true;
                            self.side = true;
                            self.info.clear();
                            self.error.clear()
                        }
                        if ui
                            .add_enabled(!self.reading, Button::new("Bestand öffnen …"))
                            .clicked()
                        {
                            self.pick(false)
                        }
                    } else {
                        ui.label(bold("Geländeauftrag", 15.).color(TEAL));
                    }
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            ui.set_height(30.);
            if self.proposal.is_some() {
                ui.selectable_value(&mut self.previous, true, "Bisher");
                ui.selectable_value(&mut self.previous, false, "Vorschlag");
                ui.label(txt(self.form.stage.text()).color(SUB).size(12.));
            } else {
                let enabled = self.form.stock.is_some() && self.confirm.is_none() && !self.ask;
                let prev = (self.form.stage, self.form.lines);
                ui.add_enabled_ui(enabled, |ui| {
                    for v in [Stage::Stock, Stage::Design, Stage::Earth] {
                        ui.selectable_value(&mut self.form.stage, v, v.text());
                    }
                    if !narrow {
                        ui.add_space(8.);
                        ui.checkbox(&mut self.form.lines, "Höhenlinien");
                    }
                });
                if prev != (self.form.stage, self.form.lines) {
                    self.recalc();
                    self.side = false
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Einpassen").clicked() {
                    self.fit();
                    self.side = false
                }
                if self.form.stock.is_none() && !self.ask {
                    if button(ui, 121., "Keil laden", true).clicked() {
                        if let Err(e) = self.example() {
                            self.error = e
                        }
                        self.side = false
                    }
                } else {
                    ui.checkbox(&mut self.show_edges, "Netz");
                    if !narrow {
                        ui.label(txt("Dreiecke und Bruchlinien").size(12.).color(SUB));
                    }
                }
            });
        });
    }
    fn decline(&mut self) {
        if self.reading {
            self.error = "Bitte das Diktat abschließen.".into()
        } else if self.confirm.is_some() {
            self.confirm = None;
            self.error.clear();
            self.side = false
        } else if self.ask {
            self.ask = false;
            self.proposal = None;
            self.proposal_image = None;
            self.task.clear();
            self.side = false;
            self.error.clear();
            self.info.clear()
        } else if self.pending() {
            self.discard = true
        } else {
            self.close = true
        }
    }
    fn footer(&mut self, ui: &mut Ui, p: &mut Plan, w: f32) {
        let mut check = false;
        let mut export = false;
        let mut del = false;
        ui.horizontal(|ui| {
            ui.set_height(38.);
            if self.discard {
                if ui.button("Weiterarbeiten").clicked() {
                    self.discard = false
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 181., "Entwurf verwerfen", true).clicked() {
                        self.close = true
                    }
                });
                return;
            }
            if self.confirm.is_some() {
                if button(ui, 124., "Korrigieren", false).clicked() {
                    self.decline();
                    return;
                }
                let remove = self.confirm.as_ref().is_some_and(|s| s.work.is_none());
                let gap = self
                    .confirm
                    .as_ref()
                    .and_then(|s| s.work.as_ref())
                    .is_some_and(|x| partial(x.totals));
                if gap {
                    ui.checkbox(
                        &mut self.accepted_gap,
                        if w < 800. {
                            "Rand geprüft"
                        } else {
                            "Fehlende Flächen geprüft"
                        },
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled_ui(!self.failure && (!gap || self.accepted_gap), |ui| {
                            button(
                                ui,
                                182.,
                                if remove {
                                    "Bilanz entfernen"
                                } else {
                                    "Gelände übernehmen"
                                },
                                true,
                            )
                        })
                        .inner
                        .clicked()
                    {
                        if let Err(e) = self.apply(p) {
                            self.error = e
                        }
                    }
                });
                return;
            }
            if self.ask {
                let offered = self.proposal.is_some();
                if ui
                    .add_enabled(!self.reading, Button::new("Abbrechen"))
                    .clicked()
                {
                    self.decline();
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if offered {
                        if button(ui, 151., "Als Planum", true).clicked() {
                            if let Err(e) = self.accept() {
                                self.error = e
                            }
                        }
                        if ui.button("Verwerfen").clicked() {
                            self.proposal = None;
                            self.proposal_image = None;
                            self.error.clear()
                        }
                    } else if ui
                        .add_enabled_ui(!self.reading, |ui| {
                            button(ui, 160., "Auftrag prüfen", true)
                        })
                        .inner
                        .clicked()
                    {
                        let s = self.task.clone();
                        if let Err(e) = self.order(&s) {
                            self.error = e
                        }
                    }
                });
                return;
            }
            if button(
                ui,
                102.,
                if self.pending() {
                    "Abbrechen"
                } else {
                    "Schließen"
                },
                false,
            )
            .clicked()
            {
                self.decline()
            }
            if self.base.work.is_some() && ui.button("Bilanz löschen …").clicked() {
                del = true
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ready = self.calc.is_some() && self.invalid.is_empty();
                if ui
                    .add_enabled_ui(ready && !self.failure, |ui| {
                        button(ui, 156., "Bilanz prüfen", true)
                    })
                    .inner
                    .clicked()
                {
                    check = true
                }
                if ui
                    .add_enabled(ready, Button::new("Ausgabe …"))
                    .on_hover_text("Mengen als CSV, Flächen mit Höhen als JSON oder Grafik als SVG")
                    .clicked()
                {
                    export = true
                }
            });
        });
        if check || del {
            if let Err(e) = self.prepare(p, del) {
                self.error = e
            }
        }
        if export {
            let out = (|| -> R<Option<String>> {
                let q = self.valid()?;
                let s = self.form.saved(&self.base, q)?;
                datei::export(self.form.stock()?, s.work.as_deref().unwrap(), q)
            })();
            match out {
                Ok(Some(s)) => {
                    self.error.clear();
                    self.info = s
                }
                Ok(None) => (),
                Err(m) => self.error = m,
            }
        }
    }
    fn chart(&mut self, ui: &mut Ui, w: f32, h: f32) {
        ui.set_width(w);
        ui.set_min_height(h);
        let start = ui.cursor().min.y;
        karte::banner(ui, w, self);
        let left = h - (ui.cursor().min.y - start) - 2.;
        karte::draw(ui, self, vec2(w - 2., left.max(87.)));
    }
    pub(super) fn show(&mut self, c: &Context, p: &mut Plan) {
        let m = crate::bereich::show(c, eframe::egui::Id::new("Standort · Mengen"), |ui| {
            let w = crate::bereich::breite(c, 551.);
            let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Standort · Mengen"), 212., 180.);
            let narrow = w < 913.;
            ui.set_width(w);
            self.header(ui, narrow);
            ui.separator();
            self.pointer = None;
            if narrow {
                ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
                    if self.side {
                        self.panel(ui, p, w, h, true)
                    } else {
                        self.chart(ui, w, h)
                    }
                });
            } else {
                let side = (w * 0.306).clamp(351., 412.);
                let field = w - side - 25.;
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(field, h),
                        Layout::top_down(Align::Min),
                        |ui| self.chart(ui, field, h),
                    );
                    let (r, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                    ui.painter().rect_filled(r, 0., EDGE);
                    ui.allocate_ui_with_layout(vec2(side, h), Layout::top_down(Align::Min), |ui| {
                        self.panel(ui, p, side, h, false)
                    });
                });
            }
            ui.separator();
            self.note(ui, w);
            self.footer(ui, p, w);
        });
        if m.should_close() && !self.close {
            if self.discard {
                self.discard = false
            } else {
                self.decline()
            }
        }
    }
}
