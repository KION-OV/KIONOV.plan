use super::*;
fn title(ui: &mut Ui, s: impl Into<String>) {
    ui.label(bold(s, 15.));
}
fn hint(ui: &mut Ui, s: impl Into<String>) {
    ui.label(txt(s).size(13.));
}
fn field(ui: &mut Ui, input: &mut Inputs, k: usize, label: &str) {
    ui.label(txt(label).size(12.5));
    let valid = input.read(k).is_ok();
    let w = ui.available_width();
    ui.add_sized(
        vec2(w, 31.),
        TextEdit::singleline(&mut input.fields[k])
            .char_limit(38)
            .text_color(if valid { INK } else { RED }),
    )
    .on_hover_text(if k == 0 {
        "Grad, gon oder rad. Positive Winkel drehen im Uhrzeigersinn."
    } else {
        "Ohne Einheit in mm. Auch cm und m möglich."
    });
}
fn pair(ui: &mut Ui, f: &mut Inputs, k: usize, a: &str, b: &str) {
    ui.columns(2, |cols| {
        field(&mut cols[0], f, k, a);
        field(&mut cols[1], f, k + 1, b);
    });
}
fn evidence(ui: &mut Ui, o: &Order) {
    ui.label(bold(o.model.as_deref().unwrap_or("Maßauftrag").to_owned(), 13.).color(TEAL));
    hint(ui, &o.task);
    for (k, v) in o.indices.iter().enumerate() {
        if *v == 0 {
            continue;
        }
        let label = ["Winkel", "X", "Y", "X2", "Y2", "ΔX", "ΔY", "Abstand"][k];
        if let Some(q) = o.measures.get(*v as usize - 1) {
            hint(ui, format!("{label} · Angabe {v} → {q}"));
        }
    }
}
fn outcome(ui: &mut Ui, v: &Preview) {
    ui.separator();
    title(ui, format!("{} Änderungen", v.next.len()));
    if !v.following.is_empty() {
        hint(ui, format!("{} weitere Objekte folgen.", v.following.len()));
    }
    for &id in &v.interrupted {
        ui.label(
            txt(format!("Anschluss an Wand #{id} bleibt am alten Ort."))
                .size(13.)
                .color(RED),
        );
    }
    for (&from, &to) in &v.copies {
        if v.next.get(&to).is_some_and(|q| !q.kind.is_opening()) {
            hint(ui, format!("#{from} → neue Kopie #{to}"))
        }
    }
    for &(id, before, after) in &v.hosts {
        let text = if before == after {
            format!("#{id} bleibt an Wand #{before}")
        } else {
            format!("#{id} · Wand #{before} → #{after}")
        };
        hint(
            ui,
            format!(
                "{text}{}",
                if v.fixed.contains(&id) {
                    " · Lage fest"
                } else {
                    ""
                }
            ),
        );
    }
}
impl Pad {
    fn measurements(&mut self, ui: &mut Ui, p: &Plan) {
        let first = self.b.first();
        let kind = self.input.mode;
        let f = &mut self.input;
        if kind >= 3 {
            title(ui, format!("{} · {}", desc(first), mm(len(first))));
            hint(ui, format!("A   {} m", location(first.a)));
            hint(ui, format!("B   {} m", location(first.b)));
        }
        match kind {
            0 | 1 => {
                title(
                    ui,
                    if kind == 0 {
                        "Drehpunkt"
                    } else {
                        "Punkt auf der Spiegelachse"
                    },
                );
                pair(ui, f, 1, "X · mm", "Y · mm");
                field(
                    ui,
                    f,
                    0,
                    if kind == 0 {
                        "Drehwinkel · °"
                    } else {
                        "Richtung der Achse · °"
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    for (t, q) in [
                        ("Punkt A", first.a),
                        ("Mitte", (first.a + first.b) * 0.5),
                        ("Punkt B", first.b),
                    ] {
                        if ui.button(t).clicked() {
                            f.point(1, q);
                            self.view.fit()
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (t, v) in if kind == 0 {
                        [("−90°", -90.), ("45°", 45.), ("90°", 90.), ("180°", 180.)]
                    } else {
                        [
                            ("Waagrecht", 0.),
                            ("Senkrecht", 90.),
                            ("45°", 45.),
                            ("135°", 135.),
                        ]
                    } {
                        if ui.button(t).clicked() {
                            f.set(0, v);
                            self.view.fit()
                        }
                    }
                });
                ui.checkbox(&mut f.copy, "Als Kopie anlegen");
                if f.copy {
                    hint(ui,"Die Kopie erhält neue Kennungen, Typen und Schichten. Messbelege und Bindungen verbleiben am Original.")
                } else if kind == 1 {
                    hint(ui, "Wandaußenseite und Bandpunkt werden mitgespiegelt.")
                }
            }
            2 => {
                title(ui, "Streckrahmen");
                pair(ui, f, 1, "X1 · mm", "Y1 · mm");
                pair(ui, f, 3, "X2 · mm", "Y2 · mm");
                ui.add_space(4.);
                title(ui, "Versatz");
                pair(ui, f, 5, "ΔX · mm", "ΔY · mm");
                hint(ui,"Öffnungen vollständig einschließen oder freilassen. Ihre Breiten bleiben erhalten.");
            }
            3 => {
                field(ui, f, 7, "Teilpunkt ab A · mm");
                ui.horizontal_wrapped(|ui| {
                    for (label, k) in [
                        ("Drittel", 1. / 3.),
                        ("Mitte", 0.5),
                        ("Zwei Drittel", 2. / 3.),
                    ] {
                        if ui.button(label).clicked() {
                            f.set(7, len(first) * k)
                        }
                    }
                });
                if let Ok(q) = f.read(7) {
                    if q > 0. && q < len(first) {
                        hint(ui, format!("Ab A bleibt #{} · {}", first.id, mm(q)));
                        hint(
                            ui,
                            format!(
                                "Zu B neu #{} · {}",
                                self.b.new_ids[&first.id],
                                mm(len(first) - q)
                            ),
                        );
                    }
                }
                if first.kind == Kind::Wall {
                    hint(ui,"Beide Stücke behalten Wandtyp und Schichten. Die bestehende Referenz zeigt auf Stück A.")
                }
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut f.start, true, "Ende A");
                    ui.selectable_value(&mut f.start, false, "Ende B");
                });
                field(ui, f, 7, "Mehrlänge · mm");
                hint(ui, "Negative Werte kürzen. Öffnungen bleiben am Ort.");
                if let Ok(m) = f.read(7) {
                    if len(first) + m > 0. {
                        hint(ui, format!("Neue Länge {}", mm(len(first) + m)))
                    }
                }
            }
        }
        if !f.copy && kind != 3 && self.b.sources.values().any(|i| i.kind == Kind::Wall) {
            ui.checkbox(&mut f.linked, "Direkte Anschlüsse mitführen");
        }
        if let Some(s) = &self.source {
            ui.separator();
            hint(ui, format!("Auftrag · {}", s.act.phrase()));
            if ui.button("Werte des Auftrags einsetzen").clicked() {
                f.adopt(s.act);
                self.view.fit()
            }
        }
        match &self.last_v {
            Ok(v) => outcome(ui, v),
            Err(e) => {
                ui.label(txt(e).size(13.).color(RED));
            }
        }
        if p.book.volumes.bodies.len() > 0 && self.b.sources.values().any(|i| i.kind == Kind::Wall)
        {
            hint(
                ui,
                "Freie Platten und Dachkonturen bleiben an ihrem bisherigen Ort.",
            );
        }
    }
    fn order(&mut self, ui: &mut Ui, p: &mut Plan) {
        if let Some(v) = &self.offer {
            title(ui, "Vorgeschlagene Lage");
            ui.label(bold(v.act.phrase(), 14.).color(TEAL));
            ui.separator();
            evidence(ui, v);
            if let Ok(q) = &self.last_v {
                outcome(ui, q)
            }
            return;
        }
        title(ui, "Was soll sich ändern?");
        ui.add_enabled(
            !self.voice && self.job.is_none(),
            TextEdit::multiline(&mut self.task)
                .desired_rows(5)
                .desired_width(ui.available_width() - 8.)
                .char_limit(1024)
                .hint_text("Zum Beispiel „Teilen bei 750 mm ab A“"),
        );
        if let Some(job) = &self.job {
            hint(
                ui,
                format!(
                    "Die lokale KI ordnet die Maße zu · {} s",
                    job.begin.elapsed().as_secs()
                ),
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.voice, Button::new("Beispieltext"))
                .clicked()
            {
                self.task = auftrag::EXAMPLE.into();
                self.error.clear()
            }
            if ui
                .add_enabled(
                    !self.voice && p.dictation.is_none(),
                    Button::new(if self.voice {
                        "Hört zu …"
                    } else {
                        "Diktieren"
                    }),
                )
                .clicked()
            {
                p.dictate(ui.ctx());
                self.voice = p.dictation.is_some();
            }
        });
        hint(ui,"Drehen, Spiegeln, Strecken, Teilen oder Verlängern. Werte mit Einheit eingeben. Die Auswahl bleibt fest.");
        ui.separator();
        title(ui, "Freier Auftrag");
        if ui
            .add_enabled(!self.voice, Button::new("Freies Beispiel"))
            .clicked()
        {
            self.task = auftrag::LIVE.into();
            self.error.clear()
        }
        hint(ui,"Das lokale Modell erhält nur diesen Text. Es ordnet die vorhandenen Maße zu. Die Geometrie rechnet der CAD-Kern.");
        if ui
            .add_enabled(!self.voice, Button::new("Lokale KI beauftragen"))
            .clicked()
        {
            if let Err(e) = self.local(p, ui.ctx()) {
                self.error = e
            }
        }
    }
    fn report(ui: &mut Ui, p: &Plan, r: &Receipt, source: Option<&Order>) {
        title(ui, "Übernahme prüfen");
        ui.label(bold(r.request.act.phrase(), 14.).color(TEAL));
        if let Some(s) = source {
            let original = s.act.phrase();
            if original != r.request.act.phrase() {
                hint(ui, format!("Zuvor vorgeschlagen · {original}"))
            }
            ui.collapsing("Auftrag und Maßzuordnung", |ui| evidence(ui, s));
        }
        if r.rooms {
            hint(
                ui,
                "Raumbezüge werden aktualisiert. Das Raumbuch bitte prüfen.",
            )
        }
        if r.network {
            hint(ui, "Verknüpfte Netzpunkte werden aktualisiert.")
        }
        if r.references {
            hint(ui, "Verweise auf Fachmodelle werden aktualisiert.")
        }
        if !p.book.volumes.bodies.is_empty()
            && r.preview.next.values().any(|i| i.kind == Kind::Wall)
        {
            hint(
                ui,
                "Platten und Dächer separat prüfen. Ihre Konturen ändern sich hier nicht.",
            );
        }
        outcome(ui, &r.preview);
        for (&id, i) in &r.preview.next {
            ui.separator();
            let from = r
                .preview
                .copies
                .iter()
                .find_map(|(&k, &v)| (id == v).then_some(k));
            let old = r
                .before
                .get(&id)
                .or_else(|| from.and_then(|k| find(&p.doc, k)));
            let caption = if let Some(source) = from {
                format!("{} · neu aus #{source}", desc(i))
            } else if r.preview.following.contains(&id) {
                format!("{} · folgt", desc(i))
            } else {
                desc(i)
            };
            ui.label(bold(caption, 14.));
            if let Some(k) = old {
                hint(
                    ui,
                    format!("Bisher  {} → {} m", location(k.a), location(k.b)),
                )
            }
            hint(
                ui,
                format!("Danach  {} → {} m", location(i.a), location(i.b)),
            );
            if !atom(i) {
                hint(
                    ui,
                    format!(
                        "{} {}",
                        if i.kind == Kind::Circle {
                            "Radius"
                        } else {
                            "Länge"
                        },
                        mm(len(i))
                    ),
                )
            }
            if i.kind == Kind::Wall {
                hint(
                    ui,
                    format!("Stärke {} · Höhe {}", mm(i.thick), mm(i.height)),
                )
            }
            if i.kind == Kind::Door {
                if let Some(k) = old {
                    hint(ui, format!("Offen bisher  {} m", location(k.leaf())))
                }
                hint(
                    ui,
                    format!("Band an A · offen bis {} m", location(i.leaf())),
                );
            }
        }
    }
    pub(super) fn panel(&mut self, ui: &mut Ui, p: &mut Plan, w: f32, h: f32) {
        ScrollArea::vertical()
            .id_salt((
                "umformen e",
                self.input.mode,
                self.asking,
                self.offer.is_some(),
                self.review.is_some(),
            ))
            .auto_shrink([false, false])
            .max_height(h)
            .show(ui, |ui| {
                ui.set_width((w - 18.).max(230.));
                ui.spacing_mut().item_spacing = vec2(6., 7.);
                if let Some(r) = &self.review {
                    Self::report(ui, p, r, self.source.as_ref())
                } else if self.asking {
                    self.order(ui, p)
                } else {
                    self.measurements(ui, p)
                }
            });
    }
}
