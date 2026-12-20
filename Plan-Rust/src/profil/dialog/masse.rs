//! Feste Maßzeile. Eingaben beziehen sich genau auf die beim Öffnen
//! gewählte Lage und werden ausschließlich auf Bestätigung übernommen.
use super::super::{fang, mass::Mode};
use super::*;
use geometriekern::konstruktion::Frame;
pub(in crate::profil) struct Sheet {
    pub at: Frame,
    pub draw: bool,
    pub mode: Mode,
    pub input: [String; 2],
    pub z: String,
    tip: [String; 2],
    focus: bool,
    from: Option<Point>,
}
impl Sheet {
    pub fn target(&self) -> R<Point> {
        mass::point(self.at, self.mode, [&self.input[0], &self.input[1]])
    }
    pub(super) fn height(&self, current: f64) -> R<f64> {
        if self.z.trim().is_empty() {
            Ok(current)
        } else {
            mass::height(mass::length(&self.z)?)
        }
    }
    fn change_mode(&mut self, mode: Mode) {
        if mode == self.mode {
            return;
        }
        self.input = Default::default();
        self.mode = mode;
        self.focus = true;
        self.tip = self
            .from
            .map(|q| mass::describe(self.at, mode, q))
            .unwrap_or_default()
    }
    fn row(&mut self, ui: &mut Ui, w: f32, z: f64) -> (bool, bool) {
        let mut go = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            ui.set_height(31.);
            if self.draw {
                let mut mode = self.mode;
                egui::ComboBox::from_id_salt("Maßform")
                    .width(112.)
                    .selected_text(self.mode.caption())
                    .show_ui(ui, |ui| {
                        for k in [Mode::Absolute, Mode::Relative, Mode::Polar] {
                            ui.selectable_value(&mut mode, k, k.caption());
                        }
                    });
                self.change_mode(mode);
                for (i, key) in self.mode.labels().iter().enumerate() {
                    ui.label(bold(*key, 13.).color(SUB));
                    let field = ui.add_sized(
                        vec2(((w - 375.) / 3.).clamp(51., 147.), 26.),
                        TextEdit::singleline(&mut self.input[i])
                            .id_salt(("Konturpunkt", i))
                            .char_limit(48)
                            .hint_text(&self.tip[i]),
                    );
                    if i == 0 && self.focus {
                        field.request_focus();
                        self.focus = false
                    }
                    go |= field.lost_focus() && ui.input(|s| s.key_pressed(Key::Enter));
                }
            } else {
                ui.label(bold("Bezugshöhe", 13.));
            }
            ui.label(txt("UK").size(13.).color(SUB))
                .on_hover_text("Unterkante ab Geschoss. Bei neuen Körpern als Vorgabe benutzt.");
            let field = ui.add_sized(
                vec2(
                    if self.draw {
                        ((w - 375.) / 3.).clamp(51., 114.)
                    } else {
                        125.
                    },
                    26.,
                ),
                TextEdit::singleline(&mut self.z)
                    .id_salt("Höhe der Kontur")
                    .char_limit(48)
                    .hint_text(mm(z)),
            );
            if !self.draw && self.focus {
                field.request_focus();
                self.focus = false
            }
            go |= field.lost_focus() && ui.input(|s| s.key_pressed(Key::Enter));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button("Abbrechen")
                    .on_hover_text("Maßzeile schließen · Esc")
                    .clicked()
                {
                    cancel = true
                }
                if button(ui, 68., if self.draw { "Setzen" } else { "Ändern" }, true).clicked() {
                    go = true
                }
            });
        });
        (go, cancel)
    }
}
impl Pad {
    pub(in crate::profil) fn start_measure(&mut self, only_z: bool) {
        if let Err(e) = self.guard() {
            self.error = e;
            return;
        }
        if !only_z && self.state.sketch.tool == Tool::Select {
            self.error =
                "Für einen neuen Punkt zuerst Linie, Bogen, Spline oder Kreis wählen.".into();
            return;
        }
        self.side = false;
        self.prompt = false;
        self.aim.armed = false;
        self.error.clear();
        self.info.clear();
        let at = fang::base(&self.state.sketch, self.aim.pin);
        let from = self.aim.active.map(|c| c.at);
        let mode = if fang::end(&self.state.sketch).is_some() || self.aim.pin.is_some() {
            self.last_mode
        } else {
            Mode::Absolute
        };
        let tip = from
            .map(|q| mass::describe(at, mode, q))
            .unwrap_or_default();
        self.sheet = Some(Sheet {
            at,
            draw: !only_z,
            mode,
            input: Default::default(),
            z: String::new(),
            tip,
            from,
            focus: true,
        })
    }
    pub(in crate::profil) fn finish_measure(&mut self) -> R<()> {
        let s = self.sheet.as_ref().ok_or("Erst die Maßzeile öffnen.")?;
        let z = s.height(self.state.z)?;
        let mut draft = self.state.clone();
        draft.z = z;
        if s.draw {
            let target = s.target()?;
            draft.sketch.append(target)?;
        } else if s.z.is_empty() {
            return Err("Bezugshöhe eingeben oder abbrechen.".into());
        }
        let current = self.sheet.take().unwrap();
        if let Err(e) = self.guard() {
            self.sheet = Some(current);
            return Err(e);
        }
        if current.draw
            && !(fang::end(&self.state.sketch).is_none() && current.mode == Mode::Absolute)
        {
            self.last_mode = current.mode
        }
        let old = std::mem::replace(&mut self.state, draft);
        self.remember(old);
        self.aim.active = None;
        Ok(())
    }
    pub(in crate::profil) fn sheet_row(&mut self, ui: &mut Ui, w: f32) {
        let Some(sheet) = &mut self.sheet else { return };
        let (go, cancel) = sheet.row(ui, w, self.state.z);
        let msg = if !sheet.draw {
            "UK ab Geschoss · bestehende Körper bleiben in ihrer Lage.".into()
        } else {
            let start = sheet.at.origin();
            let t = if sheet.mode == Mode::Absolute {
                "Ab Projektursprung · X nach rechts, Y nach unten".to_string()
            } else {
                format!(
                    "Ab {} mm   ·   X′ {}°",
                    xy(start),
                    decimal(sheet.at.axis().angle().to_degrees(), 5)
                )
            };
            format!("{t}   ·   mm, cm, m   ·   Winkel im Uhrzeigersinn")
        };
        ui.add_sized(
            vec2(w - 5., 17.),
            Label::new(txt(&msg).size(12.5).color(SUB)).truncate(),
        )
        .on_hover_text(msg);
        if cancel {
            self.cancel_measure()
        } else if go {
            if let Err(e) = self.finish_measure() {
                self.error = e
            }
        }
    }
    pub(super) fn cancel_measure(&mut self) {
        self.sheet = None;
        self.error.clear();
        self.info.clear()
    }
    pub(super) fn aids(&mut self, ui: &mut Ui) {
        let ok = self.sheet.is_none() && !self.expired;
        if ui
            .add_enabled(ok, Button::new("Maße am Punkt"))
            .on_hover_text("X und Y, Versatz oder Länge und Winkel eingeben · M")
            .clicked()
        {
            self.start_measure(self.state.sketch.tool == Tool::Select)
        }
        ui.add_enabled_ui(ok, |ui| {
            ui.menu_button(
                if self.aim.pin.is_some() {
                    "Bezug aktiv"
                } else {
                    "Bezug"
                },
                |ui| {
                    ui.set_min_width(220.);
                    if ui.button("Bezugspunkt setzen    F").clicked() {
                        self.aim.armed = true;
                        self.aim.tangent = false;
                        ui.close_menu()
                    }
                    if ui.button("Achsen an Kante legen    R").clicked() {
                        self.aim.armed = true;
                        self.aim.tangent = true;
                        ui.close_menu()
                    }
                    if let Some(q) = fang::end(&self.state.sketch) {
                        if ui.button("Letzten Punkt festhalten").clicked() {
                            self.aim.pin = Some(
                                fang::base(&self.state.sketch, self.aim.pin)
                                    .through(q)
                                    .unwrap(),
                            );
                            ui.close_menu()
                        }
                    }
                    if let Some(pin) = self.aim.pin {
                        ui.separator();
                        ui.label(
                            txt(format!(
                                "{} mm · {}°",
                                xy(pin.origin()),
                                decimal(pin.axis().angle().to_degrees(), 4)
                            ))
                            .color(SUB),
                        );
                        ui.horizontal(|ui| {
                            let t = ui.add(
                                TextEdit::singleline(&mut self.direction)
                                    .char_limit(48)
                                    .hint_text("Grad")
                                    .desired_width(100.),
                            );
                            if ui.button("Ausrichten").clicked()
                                || t.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                            {
                                match mass::angle(&self.direction) {
                                    Ok(a) => {
                                        self.aim.pin = Some(
                                            Frame::new(pin.origin(), Point::polar(a)).unwrap(),
                                        );
                                        self.direction.clear();
                                        self.error.clear();
                                        ui.close_menu()
                                    }
                                    Err(e) => self.error = e,
                                }
                            }
                        });
                    }
                    if self.aim.pin.is_some() || self.aim.armed {
                        if ui.button("Bezug lösen").clicked() {
                            self.aim.reset();
                            self.direction.clear();
                            self.info.clear();
                            ui.close_menu()
                        }
                    }
                    ui.separator();
                    for t in [
                        "Umschalt hält die nächstliegende Achse.",
                        "Tab wechselt den Fangpunkt.",
                        "Alt setzt den Fang aus.",
                    ] {
                        ui.label(txt(t).size(12.5).color(SUB));
                    }
                },
            );
        });
    }
}
