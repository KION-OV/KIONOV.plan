use super::*;
use planung::varianten::Comparison;
impl Plan {
    pub(crate) fn optimise_furniture(&mut self, c: &Context, request: LayoutRequest) {
        if self.furnishing.agent.is_some() {
            return;
        }
        match LayoutJob::start(self, None, 60, c) {
            Ok(job) => {
                self.furnishing.agent = Some((job, request));
                self.note(
                    if request.it {
                        "Confronto dei percorsi…"
                    } else {
                        "Laufwege werden verglichen …"
                    },
                    false,
                );
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn poll_furniture(&mut self) {
        if let Some((job, request)) = self.furnishing.agent.take() {
            match job.poll() {
                Ok(None) => self.furnishing.agent = Some((job, request)),
                Ok(Some(v)) => match v.optimise(self, request) {
                    Ok(msg) => self.note(msg, false),
                    Err(e) => self.note(e, true),
                },
                Err(e) => self.note(e, true),
            }
        }
    }
}
impl Panel {
    pub(super) fn calculate(&mut self, p: &Plan, c: &Context) {
        self.width = self.width.max(60);
        self.compare = None;
        match LayoutJob::start(p, self.scope.clone(), self.width, c) {
            Ok(job) => {
                self.pending = Some(job);
                self.notify(Ok("Laufwege werden verglichen …".into()))
            }
            Err(e) => self.notify(Err(e)),
        }
    }
    pub(super) fn poll(&mut self, p: &Plan) {
        if let Some(job) = self.pending.take() {
            match job.poll() {
                Ok(None) => self.pending = Some(job),
                Ok(Some(result)) => {
                    self.report = format!(
                        "{} Anordnungen geprüft · Markierte Ziele im Plan kontrollieren",
                        result.trials
                    );
                    self.compare = Some(result);
                }
                Err(e) => self.notify(Err(e)),
            }
        }
        if self.compare.as_ref().is_some_and(|v| !v.current(p)) {
            self.compare = None;
            self.notify(Err("Modell geändert. Varianten neu berechnen.".into()));
        }
    }
    pub(super) fn compare_bar(&mut self, ui: &mut Ui, p: &mut Plan) {
        let mut close = ui.input(|i| i.key_pressed(Key::Escape));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Zurück zum Plan").clicked() {
                close = true;
            }
            let Some(v) = &mut self.compare else {
                ui.spinner();
                ui.label(txt("Stellplätze und Wege"));
                return;
            };
            let mut width = self.width;
            ComboBox::from_id_salt("m_width")
                .width(120.)
                .selected_text(format!("Wege · {width} cm"))
                .show_ui(ui, |ui| {
                    for n in [60, 70, 80, 90, 100, 120] {
                        ui.selectable_value(&mut width, n, format!("{n} cm"));
                    }
                });
            if width != self.width {
                self.width = width;
                self.calculate(p, ui.ctx());
                return;
            }
            for i in 0..v.choices.len() {
                if ui
                    .selectable_label(
                        v.selected == i,
                        if i == 0 {
                            "Aktuell".into()
                        } else if v.choices[i].resized > 0 {
                            "Kompakt".into()
                        } else {
                            format!("Variante {i}")
                        },
                    )
                    .clicked()
                {
                    v.select(i)
                }
            }
            if v.choices.len() > 1
                && ui
                    .add_enabled(
                        v.selected != 0,
                        Button::new(
                            RichText::new(if v.choices[v.selected].resized > 0 {
                                "Mit neuen Maßen übernehmen"
                            } else {
                                "Übernehmen"
                            })
                            .color(WHITE),
                        )
                        .fill(crate::app::HAUPT),
                    )
                    .clicked()
            {
                let result = v.apply(p, v.selected, false);
                self.compare = None;
                self.notify(result);
            }
        });
        if close {
            self.pending = None;
            self.compare = None;
            self.report.clear();
        }
    }
}
pub(super) fn details(ui: &mut Ui, v: &mut Comparison) {
    ui.label(bold("Laufwege", 16.));
    let pick = &v.choices[v.selected];
    let now = &pick.paths;
    let old = &v.choices[0].paths;
    if pick.resized > 0 {
        ui.label(bold(format!("{} neue Maße", pick.resized), 13.).color(TEAL));
        for (a, b) in v.choices[0]
            .items
            .iter()
            .zip(&pick.items)
            .filter(|(a, b)| a.size != b.size)
        {
            let dims = |[w, d, h]: [f64; 3]| {
                format!("{:.0} × {:.0} × {:.0}", w * 100., d * 100., h * 100.)
            };
            ui.label(txt(format!(
                "{} · cm\n{} → {}",
                b.name(),
                dims(a.size),
                dims(b.size)
            )));
        }
        ui.separator();
    }
    let side = |u: &mut Ui, label: &str, value: String| {
        u.label(txt(label));
        u.label(bold(value, 14.));
    };
    side(
        ui,
        "Offene Ziele",
        format!("{} → {}", old.blocked.len(), now.blocked.len()),
    );
    side(
        ui,
        "Erreichbare Fläche",
        format!("{:.1} → {:.1} m²", old.area(), now.area()),
    );
    side(
        ui,
        "Summe der Wege",
        format!("{:.1} → {:.1} m", old.length, now.length),
    );
    ui.label(txt(format!("{} cm · {} Türzugänge", v.width, now.doors)))
        .on_hover_text(
            "Ab erster erreichbarer Tür je Raum. Die Summe enthält nur erreichbare Ziele.",
        );
    if v.choices.len() == 1 {
        ui.label(txt("Keine andere passende Anordnung gefunden."));
    }
    if !now.blocked.is_empty() {
        ui.separator();
        ui.label(bold("Zugang prüfen", 13.).color(RED));
        for (_, label) in &now.blocked {
            ui.label(txt(label));
        }
    }
    if pick.changes > 0 {
        ui.separator();
        ui.label(bold(format!("{} Möbel geändert", pick.changes), 13.));
        for (f, g) in v.choices[0]
            .items
            .iter()
            .zip(&pick.items)
            .filter(|(a, b)| a != b)
        {
            ui.label(txt(format!(
                "{} · {:.0} cm",
                g.name(),
                100. * g.centre.dist(f.centre)
            )))
            .on_hover_text(format!(
                "X {:.2} → {:.2} m\nY {:.2} → {:.2} m\n{:.0}° → {:.0}°",
                f.centre.x,
                g.centre.x,
                f.centre.y,
                g.centre.y,
                f.angle.to_degrees(),
                g.angle.to_degrees()
            ));
        }
    }
}
pub(super) fn draw(p: &Painter, v: &Comparison, pos: impl Fn(Pt) -> Pos2) {
    let pick = &v.choices[v.selected];
    for points in &pick.paths.lines {
        let pts = points.iter().copied().map(&pos).collect::<Vec<_>>();
        p.add(Shape::line(pts.clone(), Stroke::new(1.7_f32, TEAL)));
        if let Some(start) = pts.first() {
            p.circle_filled(*start, 2.7, TEAL);
        }
    }
    for (f, g) in v.choices[0]
        .items
        .iter()
        .zip(&pick.items)
        .filter(|(a, b)| a != b)
    {
        p.add(Shape::closed_line(
            f.ring().map(&pos).to_vec(),
            Stroke::new(1_f32, SUB.gamma_multiply(0.55)),
        ));
        p.add(Shape::closed_line(
            g.ring().map(&pos).to_vec(),
            Stroke::new(2_f32, TEAL),
        ));
    }
    for (q, _) in &pick.paths.blocked {
        let centre = pos(*q);
        p.circle_filled(centre, 8., RED);
        p.text(
            centre,
            Align2::CENTER_CENTER,
            "!",
            crate::app::sem(12.),
            WHITE,
        );
    }
}
