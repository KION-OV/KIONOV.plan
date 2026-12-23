use super::*;
fn fact(ui: &mut Ui, name: &str, v: impl Into<String>, ink: Color32) {
    let text = v.into();
    ui.horizontal(|ui| {
        ui.label(txt(name).size(13.5).color(SUB));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(bold(&text, 14.).color(ink)).truncate())
                .on_hover_text(&text);
        });
    });
}
fn title(ui: &mut Ui, s: &str) {
    ui.label(bold(s, 15.).color(NAVY));
}
fn hint(ui: &mut Ui, s: impl Into<String>) {
    ui.label(txt(s).size(13.3).color(SUB));
}
fn delta(ui: &mut Ui, name: &str, a: f64, b: f64) {
    let different = (a - b).abs() > 1e-8;
    let v = if different {
        format!("{} → {}", mm(a), mm(b))
    } else {
        format!("{} · bleibt", mm(a))
    };
    fact(ui, name, v, if different { TEAL } else { INK });
}
fn op(ui: &mut Ui, q: &Order) {
    title(ui, q.source.as_deref().unwrap_or("Direkte Eingabe"));
    ui.label(txt(&q.task).size(14.).color(INK));
    if let Ok(list) = q.explain() {
        for s in list {
            hint(ui, s)
        }
    }
    hint(
        ui,
        format!("{} · {}", q.station.caption(), q.hold.caption()),
    );
}
impl Pad {
    fn dimensions(&self, ui: &mut Ui, before: Size, after: Size, station: Station) {
        for a in [Axis::Width, Axis::Lower, Axis::Upper, Axis::Along] {
            delta(
                ui,
                a.label(station, self.door()),
                before.get(a, station),
                after.get(a, station),
            );
        }
        delta(ui, "Höhe", before.height, after.height);
    }
    fn detail(&self, ui: &mut Ui, s: Size) {
        let b = &self.basis;
        fact(ui, "Abstand zu A", mm(s.left), INK);
        fact(ui, "Abstand zu B", mm(b.length - s.right()), INK);
        fact(ui, "Über der Öffnung", mm(b.wall.height - s.head()), INK);
        fact(ui, "Unterkante im Haus", m(s.sill + b.z), INK);
        fact(ui, "Oberkante im Haus", m(s.head() + b.z), INK);
        if b.gap > 0. {
            fact(ui, "Fuge je Seite", mm(b.gap), INK);
            fact(ui, "Rahmenbreite außen", mm(s.width - 2. * b.gap), INK);
            fact(ui, "Rahmenhöhe außen", mm(s.height - b.gaps[0] - b.gaps[1]), INK);
            fact(ui, "Rahmentiefe", mm(b.frame * 2.), INK);
            fact(
                ui,
                "Abstand zur Außenkante",
                mm(b.recess + b.wall.thick * 0.5 - b.frame),
                INK,
            );
        }
    }
    fn edits(&mut self, ui: &mut Ui, p: &Plan) {
        let form = self.editable() && !self.editing;
        title(ui, "Rohbauöffnung");
        ui.add_space(3.);
        let door = self.door();
        let d = self.draft;
        ui.add_enabled_ui(form, |ui| {
            for a in Axis::ALL {
                let active = self.focus == a;
                let v = self.current_value(a);
                let changed = (v - self.basis.prior.get(a, d.station)).abs() > 1e-8;
                ui.horizontal(|ui| {
                    let color = if changed || active { TEAL } else { INK };
                    if ui
                        .selectable_label(
                            active,
                            txt(a.label(d.station, door)).size(14.).color(color),
                        )
                        .clicked()
                    {
                        self.fill(a, true)
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_sized(vec2(150., 28.), Button::new(bold(mm(v), 14.).color(color)))
                            .clicked()
                        {
                            self.fill(a, true)
                        }
                    });
                });
            }
        });
        fact(ui, "Öffnungshöhe", mm(d.size.height), INK);
        ui.separator();
        ui.add_enabled_ui(form, |ui| {
            ui.label(
                txt("Beim Ändern der Breite festhalten")
                    .size(13.5)
                    .color(SUB),
            );
            ui.horizontal(|ui| {
                for q in Station::ALL {
                    if ui
                        .selectable_value(&mut self.draft.station, q, q.caption())
                        .changed()
                    {
                        self.fill(Axis::Along, false)
                    }
                }
            });
            ui.label(
                txt(if door {
                    "Beim Ändern der Schwelle"
                } else {
                    "Beim Ändern der Brüstung"
                })
                .size(13.5)
                .color(SUB),
            );
            ui.horizontal(|ui| {
                for q in [Hold::Height, Hold::Head] {
                    if ui
                        .selectable_value(&mut self.draft.hold, q, q.caption())
                        .changed()
                    {
                        self.fill(Axis::Lower, false)
                    }
                }
            });
        });
        ui.separator();
        if self.basis.valid(self.draft.size).is_ok() {
            let s = d.size;
            let area = s.area() - self.basis.prior.area();
            fact(
                ui,
                "Öffnungsfläche",
                format!("{} m²", pretty(s.area())),
                INK,
            );
            if area.abs() > 1e-9 {
                fact(
                    ui,
                    "Änderung",
                    format!("{}{} m²", if area > 0. { "+" } else { "" }, pretty(area)),
                    TEAL,
                )
            }
            ui.collapsing("Abstände und Hausbezug", |ui| self.detail(ui, s));
            if let Some(q) = &self.source {
                ui.collapsing("Quelle und Korrekturen", |ui| {
                    op(ui, q);
                    if !q.size.same(&s) {
                        self.dimensions(ui, q.size, s, d.station)
                    }
                });
            }
            if let Some(name) = p.book.types.label(self.basis.original.id) {
                hint(ui, name)
            }
            if let Some(gpu) = self.view.hardware() {
                hint(
                    ui,
                    if gpu {
                        "3D · Grafikkarte"
                    } else {
                        "3D · Prozessor"
                    },
                );
            }
        }
        ui.add_enabled_ui(form, |ui| {
            if ui.button("Ausgangsmaße").clicked() {
                self.reset()
            }
        });
    }
    fn prompt(&mut self, ui: &mut Ui, plan: &mut Plan) {
        if let Some(q) = &self.offer {
            op(ui, q);
            ui.separator();
            title(ui, "Vorgeschlagene Maße");
            self.dimensions(ui, self.draft.size, q.size, q.station);
            ui.collapsing("Abstände prüfen", |ui| self.detail(ui, q.size));
            return;
        }
        if self.remote.open() {
            let data = self.packet(plan);
            if let Err(e) = self.remote.show(ui, &plan.konto, data) {
                self.error = e;
                self.remote.cancel()
            }
            return;
        }
        title(ui, "Auftrag für die Auswahl");
        let door = self.door();
        hint(
            ui,
            "Absolute Maße in mm, cm oder m. Nur diese Öffnung wird vorbereitet.",
        );
        ui.add_enabled(
            !self.voice && self.job.is_none(),
            TextEdit::multiline(&mut self.task)
                .desired_rows(4)
                .desired_width(ui.available_width() - 7.)
                .char_limit(580)
                .hint_text(if door {
                    "Tür Breite 1000 mm, Höhe 2100 mm, Anfang fest"
                } else {
                    auftrag::EXAMPLE
                }),
        );
        if let Some(job) = &self.job {
            ui.spinner();
            hint(
                ui,
                format!("Lokale Zuordnung · {} s", job.begin.elapsed().as_secs()),
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.voice, Button::new("Beispieltext"))
                .clicked()
            {
                self.task = if door {
                    "Tür Breite 1000 mm, Höhe 2100 mm, Anfang fest"
                } else {
                    auftrag::EXAMPLE
                }
                .into();
                self.clear()
            }
            if ui
                .add_enabled(
                    !self.voice && plan.dictation.is_none(),
                    Button::new(if self.voice {
                        "Hört zu …"
                    } else {
                        "Diktieren"
                    }),
                )
                .clicked()
            {
                plan.dictate(ui.ctx());
                self.voice = plan.dictation.is_some()
            }
        });
        hint(ui, "Eindeutige Maßnamen kannst du direkt prüfen.");
        ui.separator();
        title(ui, "Freier Auftrag");
        hint(
            ui,
            "KI ordnet die Maßangaben zu. Der Plan prüft Lage und Geometrie auf diesem PC.",
        );
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(!self.voice,Button::new("Freies Beispiel")).clicked(){
                self.task=if door{"Setze bitte die waagrechte Öffnungsweite auf 105 cm und die Höhe auf 2,10 m. Halte die Mitte."}else{auftrag::LIVE}.into();
                self.clear()
            }
            if ui.add_enabled(!self.voice,Button::new("Lokale KI beauftragen")).clicked(){
                if let Err(e)=self.local(plan,ui.ctx()){self.error=e}
            }
            if ui.add_enabled(!self.voice&&self.job.is_none(),Button::new("ChatGPT-Freigabe prüfen")).clicked(){
                self.clear();
                if let Err(e)=self.packet(plan).and_then(|q|self.remote.stage(&plan.konto,q)){self.error=e}
            }
        });
    }
    fn approve(&self, ui: &mut Ui, q: &Receipt) {
        let b = &q.basis;
        let d = &q.change;
        title(
            ui,
            if self.door() {
                "Tür ändern"
            } else {
                "Fenster ändern"
            },
        );
        hint(
            ui,
            format!("{} · Wand #{} · Stand {}", b.label, b.wall.id, b.revision),
        );
        self.dimensions(ui, b.prior, d.size, q.station);
        ui.separator();
        title(ui, "Folgen an der Wand");
        fact(
            ui,
            "Fläche",
            format!("{} → {} m²", pretty(b.prior.area()), pretty(d.area)),
            TEAL,
        );
        fact(
            ui,
            "Wandvolumen",
            format!(
                "{}{} m³",
                if d.delta > 0. { "+" } else { "" },
                pretty(d.delta)
            ),
            TEAL,
        );
        ui.collapsing("Schichten im Einzelnen", |ui| {
            for b in &d.after {
                let before = d.before.iter().find(|a| {
                    a.material == b.material
                        && a.edge_band == b.edge_band
                        && a.thickness_mm == b.thickness_mm
                });
                let old = before
                    .map(|v| pretty(v.volume))
                    .unwrap_or_else(|| "–".into());
                hint(
                    ui,
                    format!("{} · {} mm", b.material, pretty(b.thickness_mm)),
                );
                ui.label(txt(format!("{old} → {} m³", pretty(b.volume))).size(14.));
            }
        });
        self.detail(ui, d.size);
        if let Some(t) = &q.label {
            hint(ui, t)
        }
        ui.separator();
        if let Some(o) = &q.order {
            op(ui, o);
            if !o.size.same(&d.size) {
                title(ui, "Von Hand korrigiert");
                self.dimensions(ui, o.size, d.size, q.station);
            }
        } else {
            hint(ui, "Von Hand bearbeitet")
        }
        hint(
            ui,
            "Sturz, Tragfähigkeit, Einbau und Absturzsicherung bleiben fachlich zu prüfen.",
        );
        ui.collapsing("Kennung des Bauteils", |ui| hint(ui, &b.stable));
    }
    pub(super) fn panel(&mut self, ui: &mut Ui, p: &mut Plan, w: f32, h: f32) {
        ui.set_width(w);
        let mut scroll = ScrollArea::vertical()
            .id_salt((
                "Griff",
                self.review.is_some(),
                self.prompt,
                self.offer.is_some(),
                self.remote.open(),
                self.basis.original.id,
            ))
            .max_height(h)
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll_top) {
            scroll = scroll.vertical_scroll_offset(0.)
        }
        scroll.show(ui, |ui| {
            ui.set_width((ui.available_width() - 9.).max(122.));
            if let Some(q) = &self.review {
                self.approve(ui, q)
            } else if self.prompt {
                self.prompt(ui, p)
            } else {
                self.edits(ui, p)
            }
            if !self.error.is_empty() {
                ui.colored_label(RED, &self.error);
            }
            ui.add_space(13.);
        });
    }
}
