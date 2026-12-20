use super::*;
fn ink(ui: &mut Ui, msg: impl Into<String>, color: Color32) {
    ui.label(txt(msg).size(13.5).color(color));
}
fn panel(ui: &mut Ui, w: f32, h: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(w, h), Layout::top_down(Align::Min), |ui| {
        ui.set_width(w);
        ui.set_height(h);
        add(ui)
    });
}
impl Editor {
    fn paint(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let Some(src) = self.original.as_ref() else {
            self.before(ui, w, h);
            return;
        };
        let draw = self.state == Page::Area;
        let rgb = if draw {
            &src.preview
        } else {
            &self.clip.as_ref().unwrap().data
        };
        if self.tex.as_ref().is_none_or(|(a, _)| *a != draw) {
            let im =
                ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
            self.tex = Some((
                draw,
                ui.ctx()
                    .load_texture("Bildprüfung", im, TextureOptions::LINEAR),
            ));
        }
        let tex = &self.tex.as_ref().unwrap().1;
        let size = [src.rgb.width(), src.rgb.height()];
        let (r, resp) = ui.allocate_exact_size(
            vec2(w, h),
            if draw { Sense::drag() } else { Sense::hover() },
        );
        let p = ui.painter_at(r);
        p.rect_filled(r, 5, Color32::from_rgb(234, 239, 243));
        let ext = tex.size_vec2();
        let k = ((w - 22.) / ext.x).min((h - 24.) / ext.y);
        let b = Rect::from_center_size(r.center(), ext * k);
        p.image(
            tex.id(),
            b,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        if draw && self.job.is_none() {
            #[cfg(test)]
            ui.ctx()
                .data_mut(|ctx| ctx.insert_temp(Id::new("Bildbefund lokal"), b));
            let uv = |x: Pos2| {
                let v = (x - b.min) / b.size();
                [v.x, v.y]
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair)
            }
            if resp.drag_started() {
                self.start = ui
                    .input(|i| i.pointer.press_origin())
                    .filter(|x| b.contains(*x))
                    .map(uv);
            }
            if let Some((a, x)) = self.start.zip(resp.interact_pointer_pos()) {
                if resp.dragged() || resp.drag_stopped() {
                    self.selection = Some(Bounds::from_uv(a, uv(x), size));
                    self.info.clear();
                    self.issue.clear();
                }
            }
            if resp.drag_stopped() {
                self.start = None
            }
            if let Some(Bounds([x, y, s, t])) = self.selection {
                #[cfg(test)]
                ui.ctx()
                    .data_mut(|ctx| ctx.insert_temp(Id::new("Bildbefund Auswahl"), [x, y, s, t]));
                let map = |x: u32, y: u32| {
                    b.min + b.size() * vec2(x as f32 / size[0] as f32, y as f32 / size[1] as f32)
                };
                let a = Rect::from_min_max(map(x, y), map(x + s, y + t));
                for outside in [
                    Rect::from_min_max(b.min, pos2(b.max.x, a.min.y)),
                    Rect::from_min_max(pos2(b.min.x, a.max.y), b.max),
                    Rect::from_min_max(pos2(b.min.x, a.min.y), a.left_bottom()),
                    Rect::from_min_max(a.right_top(), pos2(b.max.x, a.max.y)),
                ] {
                    p.rect_filled(outside, 0, Color32::from_rgba_unmultiplied(14, 24, 44, 154));
                }
                let cyan = Color32::from_rgb(67, 213, 230);
                p.rect_stroke(
                    a,
                    1,
                    Stroke::new(3_f32, Color32::from_rgb(12, 48, 64)),
                    StrokeKind::Outside,
                );
                p.rect_stroke(a, 1, Stroke::new(2_f32, cyan), StrokeKind::Outside);
                for c in [a.min, a.right_top(), a.left_bottom(), a.max] {
                    p.rect_filled(Rect::from_center_size(c, vec2(7., 7.)), 1, cyan);
                }
            }
        }
        if src.example && draw {
            let label = Rect::from_min_size(r.min + vec2(12., 12.), vec2(123., 23.));
            p.rect_filled(label, 3, INK);
            p.text(
                label.center(),
                Align2::CENTER_CENTER,
                "Beispiel · lokal",
                FontId::proportional(12.5),
                Color32::WHITE,
            );
        }
    }
    fn before(&self, ui: &mut Ui, w: f32, h: f32) {
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 5, Color32::from_rgb(242, 246, 249));
        let [_, width, sill, height] = self.target.mm;
        let k =
            ((w - 120.) / width.max(200) as f32).min((h - 88.) / (sill + height).max(200) as f32);
        let base = pos2(r.center().x, r.bottom() - 40.);
        let tw = width as f32 * k;
        let a = Rect::from_min_size(
            base - vec2(tw / 2., (height + sill) as f32 * k),
            vec2(tw, height as f32 * k),
        );
        p.rect_filled(a, 0, Color32::WHITE);
        p.rect_stroke(a, 0, Stroke::new(2_f32, TEAL), StrokeKind::Inside);
        p.line_segment(
            [
                base - vec2(tw / 2. + 28., 0.),
                base + vec2(tw / 2. + 28., 0.),
            ],
            Stroke::new(1.5_f32, INK),
        );
        p.text(
            a.center_top() - vec2(0., 12.),
            Align2::CENTER_BOTTOM,
            format!("{width} mm"),
            FontId::proportional(14.),
            INK,
        );
        p.text(
            a.center(),
            Align2::CENTER_CENTER,
            "Lücke",
            FontId::proportional(13.),
            TEAL,
        );
        p.text(
            base + vec2(0., 9.),
            Align2::CENTER_TOP,
            format!("Brüstung {sill} mm"),
            FontId::proportional(13.),
            INK,
        );
    }
    fn image_select(&mut self, ui: &mut Ui) {
        ui.label(bold("Bild lokal öffnen", 16.));
        ink(ui,"Wähle die Aufnahme, auf der diese Stelle der Wand zu sehen ist. Ziehe einen Rahmen um die Öffnung und den Anschluss.",SUB);
        if button(ui, 172., "Foto wählen …", false).clicked() {
            self.launch(ui.ctx(), "Aufnahme öffnen", |stop| {
                let path = rfd::FileDialog::new()
                    .set_title("Aufnahme der Wand")
                    .add_filter("Foto", &["jpg", "jpeg", "png", "heic"])
                    .pick_file()
                    .ok_or("Kein Bild gewählt.")?;
                Original::read(&path, stop).map(Asset::Image)
            })
        }
        if ui.button("Fensterbeispiel").clicked() {
            match probe::sample() {
                Ok(v) => self.image(v),
                Err(e) => self.issue = e,
            }
        }
        if let Some(b) = self.prior.as_ref() {
            ui.separator();
            ui.label(bold("Bisherige Entscheidung", 14.));
            ink(ui, b.note(&self.initial), INK);
            ink(ui, b.crop(), SUB);
        }
        if let Some(ref o) = self.original {
            ui.separator();
            ink(
                ui,
                format!("Aufnahme   {} × {} px", o.rgb.width(), o.rgb.height()),
                SUB,
            );
            if let Some(Bounds([x, y, w, h])) = self.selection {
                ink(ui, format!("Auswahl    {w} × {h} px ab {x}, {y}"), TEAL);
                if ui.button("Rahmen entfernen").clicked() {
                    self.selection = None;
                    self.info.clear();
                    self.issue.clear()
                }
            }
        }
    }
    fn inspect(&mut self, ui: &mut Ui, p: &mut Plan, e: &mut Edit) {
        let c = self.clip.as_ref().unwrap();
        ui.label(bold("Ausschnitt prüfen", 16.));
        let [w, h] = c.trace.transmitted;
        ink(
            ui,
            format!("{w} × {h} px    ·    PNG    ·    ohne Metadaten"),
            SUB,
        );
        if c.trace.sample {
            ink(ui, "Synthetisches Fensterbeispiel", TEAL)
        }
        ink(ui, c.hints.summary(), INK);
        ui.separator();
        if ui.button("Kanten auswerten").clicked() {
            self.suggest(Reply::local(&c.hints, self.target.mm[2]), Method::Edges);
            return;
        }
        ink(ui, "Form und Brüstung direkt auf diesem PC prüfen.", SUB);
        if ui
            .add_enabled(
                crate::lokal::available(),
                Button::new("Lokale KI beauftragen"),
            )
            .clicked()
        {
            let (target, h, server) = (self.target.clone(), c.hints.clone(), p.server.clone());
            self.launch(
                ui.ctx(),
                "Lokale KI wertet Kanten und Maße aus",
                move |stop| {
                    let (r, m, b) = lokal::run(server, &target, &h, stop)?;
                    Ok(Asset::Local(r, m, b))
                },
            );
            return;
        }
        ink(
            ui,
            "Dem lokalen Modell nur Kantenwerte und Maße geben. Es sieht keine Bildpixel.",
            SUB,
        );
        ui.separator();
        if ui.button("ChatGPT-Freigabe prüfen").clicked() {
            if let Err(m) = self.prepare(p, e) {
                self.issue = m
            }
            return;
        }
        ink(ui,"Erst nach Prüfung und Bestätigung senden. ChatGPT kann Kontingent oder zusätzlich aktivierte Credits verbrauchen.",SUB);
    }
    fn consent(&mut self, ui: &mut Ui) {
        let t = self.ticket.as_ref().unwrap();
        let (name, model, slug) = t.profile();
        ui.label(bold("An ChatGPT übermitteln", 16.));
        ink(ui, format!("{model}  ·  {name}"), INK);
        ink(ui, slug, SUB);
        ui.separator();
        let (rules, task) = t.details();
        ink(ui, task, INK);
        ui.collapsing("Vollständige Anweisung", |ui| ink(ui, rules, SUB));
        let c = self.clip.as_ref().unwrap();
        let [w, h] = c.trace.transmitted;
        ink(ui,format!("Nur der gezeigte Ausschnitt ({w} × {h} px), die Maße und die Anweisung gehen an OpenAI. Die Originaldatei bleibt lokal."),INK);
        ink(
            ui,
            "ChatGPT-Plan und ggf. aktivierte Credits. Keine automatische Wiederholung.",
            SUB,
        );
    }
    fn outcome(&mut self, ui: &mut Ui) {
        let v = self.proposal.as_ref().unwrap();
        let q = &v.response;
        ui.label(bold(
            format!("Vorschlag   {}", q.klasse.label().label()),
            17.,
        ));
        ink(ui, v.method.name(), SUB);
        ink(ui, &q.hinweis, INK);
        ui.label(bold("Noch zu prüfen", 13.));
        ink(ui, &q.pruefen, SUB);
        if q.klasse == Form::Door && self.target.mm[2] > 0 {
            ink(
                ui,
                "Eine Tür widerspricht der erfassten Brüstung. Vor Ort prüfen.",
                RED,
            )
        }
        ui.separator();
        ui.label(bold("Als Entwurf übernehmen", 14.));
        ui.horizontal_wrapped(|ui| {
            for a in [Class::Window, Class::Door, Class::Blocked, Class::Open] {
                ui.selectable_value(&mut self.choice, a, a.label());
            }
        });
        let from = self.target.prior.label();
        let to = self.choice.label();
        if from == to {
            ink(ui, format!("{to} bleibt · Bildbeleg hinzufügen"), TEAL)
        } else {
            ink(ui, format!("{from}  →  {to}"), TEAL);
        }
        let [_, width, sill, height] = self.target.mm;
        let [s, h] = self.target.dims(self.choice);
        if self.choice.kind().is_some() {
            ink(
                ui,
                if s == sill && h == height {
                    format!("Maße unverändert · {width} × {height} mm · Brüstung {sill} mm")
                } else {
                    format!(
                        "Breite {width} mm  ·  Höhe {height} → {h} mm\nBrüstung {sill} → {s} mm"
                    )
                },
                if s != sill { RED } else { INK },
            );
        } else {
            ink(ui, "Diese Stelle bleibt im Wandkörper geschlossen.", INK)
        }
        ink(
            ui,
            "Erst die Wandvorschau übernimmt die Änderung ins Modell.",
            SUB,
        );
    }
}
impl Editor {
    fn actions(&mut self, ui: &mut Ui, p: &mut Plan, e: &mut Edit) {
        if self.flight.is_some() || self.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                if let Some(q) = &self.job {
                    ui.label(bold(
                        format!("{}    {} s", q.name, q.started.elapsed().as_secs()),
                        14.,
                    ));
                } else {
                    ui.label(bold("ChatGPT prüft den Ausschnitt …", 15.));
                }
            });
            return;
        }
        match self.state {
            Page::Area => self.image_select(ui),
            Page::Review => self.inspect(ui, p, e),
            Page::Send => self.consent(ui),
            Page::Result => self.outcome(ui),
        }
    }
    pub(in crate::laserscan::modell) fn show(
        &mut self,
        ui: &mut Ui,
        w: f32,
        h: f32,
        p: &mut Plan,
        e: &mut Edit,
    ) -> bool {
        if let Err(m) = self.poll(p, e) {
            self.issue = m
        }
        let narrow = w < 861.;
        let screen = self.state;
        let [i, j, k] = self.target.place;
        ui.horizontal(|ui| {
            ui.label(bold("Bildprüfung", 19.));
            if !narrow {
                ui.separator();
            }
            ui.label(
                txt(format!(
                    "Bereich {}   ·   Wand {}   ·   Lücke {}",
                    i + 1,
                    j + 1,
                    k + 1
                ))
                .size(13.5)
                .color(SUB),
            );
            if narrow && self.original.is_some() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.selectable_value(&mut self.pane, true, "Prüfen");
                    ui.selectable_value(&mut self.pane, false, "Bild");
                });
            }
        });
        ink(
            ui,
            format!(
                "{}   ·   {}",
                self.target.prior.label(),
                self.target.coordinates()
            ),
            INK,
        );
        ui.separator();
        let size = (h - 14.).max(176.);
        let width = (0.355 * w).clamp(332., 420.);
        let both = !narrow;
        let actions = both || self.original.is_none() || self.pane;
        let body = if both { width } else { w };
        ui.horizontal_top(|ui| {
            if both || !actions {
                let a = if both { w - body - 14. } else { w };
                panel(ui, a, size, |ui| self.paint(ui, a, size));
            }
            if actions {
                let b = body.min(ui.available_width());
                panel(ui, b, size, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("Bildausschnitt", screen as u8))
                        .auto_shrink([false, false])
                        .max_height(size)
                        .show(ui, |ui| {
                            ui.set_width((b - 16.).max(170.));
                            self.actions(ui, p, e)
                        });
                });
            }
        });
        if self.state != screen {
            self.pane = narrow && matches!(self.state, Page::Result | Page::Send);
            ui.ctx().request_repaint();
            return false;
        }
        let busy = self.flight.is_some() || self.job.is_some();
        if busy {
            ui.ctx().request_repaint_after(Duration::from_millis(160));
        }
        ui.separator();
        let note = if !self.issue.is_empty() {
            (&self.issue, RED)
        } else {
            (&self.info, SUB)
        };
        if !note.0.is_empty() {
            ink(ui, note.0, note.1)
        } else if !busy {
            match self.state{
                Page::Area=>ink(ui,if self.original.is_some(){"Rahmen im Foto aufziehen. Menschen und private Details aussparen."}else{"Die Zuordnung zum Messort prüfst du selbst."},SUB),
                Page::Review=>ink(ui,"Der gezeigte Ausschnitt bleibt bis zur ausdrücklichen Freigabe auf diesem Gerät.",SUB),
                Page::Send=>{ui.checkbox(&mut self.approved,"Dieses Bild, die gezeigten Maße und die Anweisung einmalig freigeben.");},
                Page::Result=>{
                    let [s,h]=self.target.dims(self.choice);
                    let a=if self.choice.kind().is_some(){format!("   ·   Höhe {h} mm   ·   Brüstung {s} mm")}else{"   ·   ohne Öffnung".into()};
                    if self.choice==self.target.prior{ink(ui,format!("{} bleibt   ·   Neuer Bildbeleg",self.choice.label()),TEAL)}else{ink(ui,format!("{} → {}{a}",self.target.prior.label(),self.choice.label()),TEAL)}
                }
            }
        }
        let mut close = false;
        ui.horizontal(|ui| {
            if ui.button("Zur Wand").clicked() {
                self.reset();
                close = true;
                return;
            }
            if busy {
                if ui.button("Abbrechen").clicked() {
                    self.abort()
                }
                return;
            }
            if self.state != Page::Area {
                let label = match self.state {
                    Page::Review => "Anderer Ausschnitt",
                    Page::Result => "Vorschlag verwerfen",
                    _ => "Freigabe zurückziehen",
                };
                if ui.button(label).clicked() {
                    self.back();
                    return;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                match self.state {
                    Page::Area => {
                        if self.original.is_some() {
                            if narrow && self.pane {
                                if button(ui, 171., "Im Foto wählen", true).clicked() {
                                    self.pane = false
                                }
                            } else if ui
                                .add_enabled_ui(self.selection.is_some(), |ui| {
                                    button(ui, 163., "Ausschnitt prüfen", true)
                                })
                                .inner
                                .clicked()
                            {
                                let source = self.original.clone().unwrap();
                                let area = self.selection.unwrap();
                                self.launch(ui.ctx(), "Ausschnitt berechnen", move |_| {
                                    source.crop(area).map(Asset::Crop)
                                })
                            }
                        }
                    }
                    Page::Review => {
                        if narrow
                            && !self.pane
                            && button(ui, 175., "Prüfart wählen", true).clicked()
                        {
                            self.pane = true
                        }
                    }
                    Page::Send => {
                        if narrow && !self.pane {
                            if ui.button("Auftrag prüfen").clicked() {
                                self.pane = true
                            }
                        } else if ui
                            .add_enabled_ui(self.approved, |ui| {
                                button(ui, 154., "Jetzt senden", true)
                            })
                            .inner
                            .clicked()
                        {
                            if let Err(msg) = self.transfer(p, e, ui.ctx()) {
                                self.ticket = None;
                                self.state = Page::Review;
                                self.approved = false;
                                self.issue = msg
                            }
                        }
                    }
                    Page::Result => {
                        if narrow && !self.pane {
                            if ui.button("Vorschlag prüfen").clicked() {
                                self.pane = true
                            }
                        } else if button(ui, 166., "In den Entwurf", true).clicked() {
                            match self.apply(p, e) {
                                Ok(()) => close = true,
                                Err(msg) => self.issue = msg,
                            }
                        }
                    }
                }
            });
        });
        close
    }
}
