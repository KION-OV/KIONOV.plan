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
fn amount(ui: &mut Ui, q: Quantities) {
    fact(ui, "Volumen netto", mass(q.volume), TEAL);
    fact(ui, "Bruttovolumen", mass(q.gross), INK);
    fact(ui, "Aussparungen", mass(q.deduction), INK);
    fact(ui, "Querschnitt", area(q.section_area), INK);
    fact(ui, "Wirksamer Weg", meter(q.effective_length), INK);
}
fn names(ui: &mut Ui, v: &Body, map: &crate::profil::Registry) {
    let lookup = |key: &String| {
        map.0
            .get(key)
            .map(|d| d.title.clone())
            .unwrap_or("Fehlt".into())
    };
    fact(ui, "Bauteil", &v.name, INK);
    fact(ui, "Querschnitt", lookup(&v.sketch), INK);
    if let Some(k) = &v.guide {
        fact(ui, "Leitweg", lookup(k), INK)
    }
}
fn form(ui: &mut Ui, fm: Form) {
    let vals = eingabe::values(fm);
    for &(ix, name) in eingabe::parameters(eingabe::kind(fm)) {
        fact(
            ui,
            name,
            format!(
                "{} {}",
                f(vals[ix], 6),
                if matches!(ix, 5 | 6) { "°" } else { "mm" }
            ),
            INK,
        )
    }
}
fn change(ui: &mut Ui, was: Form, next: Form) {
    if eingabe::kind(was) != eingabe::kind(next) {
        hint(
            ui,
            format!("{} → {}", label(was.motion), label(next.motion)),
        );
        form(ui, next);
        return;
    }
    let a = eingabe::values(was);
    let b = eingabe::values(next);
    let mut any = false;
    for &(ix, k) in eingabe::parameters(eingabe::kind(next)) {
        if a[ix] != b[ix] {
            any = true;
            fact(
                ui,
                k,
                format!(
                    "{} → {} {}",
                    f(a[ix], 6),
                    f(b[ix], 6),
                    if matches!(ix, 5 | 6) { "°" } else { "mm" }
                ),
                TEAL,
            )
        }
    }
    if !any {
        hint(ui, "Die Maße bleiben gleich.")
    }
}
fn provenance(ui: &mut Ui, q: &auftrag::Origin, fm: Form) {
    title(
        ui,
        &q.model
            .as_ref()
            .map(|m| format!("Lokale KI · {m}"))
            .unwrap_or_else(|| "Maßauftrag".to_owned()),
    );
    hint(ui, &q.task);
    if q.request != fm {
        ui.label(bold("Von Hand korrigiert", 13.5).color(TEAL));
        change(ui, q.request, fm);
    }
}
impl Pad {
    fn choose_profile(&mut self, ui: &mut Ui, plan: &Plan, closed: bool) {
        let current = if closed {
            Some(self.draft.base.sketch.clone())
        } else {
            self.draft.base.guide.clone()
        };
        let text = current
            .as_ref()
            .and_then(|k| self.profiles.0.get(k))
            .map(|d| d.title.clone())
            .unwrap_or_else(|| {
                if closed {
                    "Profil wählen".into()
                } else {
                    "Leitweg wählen".into()
                }
            });
        let id = if closed { "Querschnitt" } else { "Leitweg" };
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 104.).max(125.);
            ui.add_sized(vec2(90., 26.), Label::new(txt(id).size(13.)).truncate());
            let mut next = None;
            egui::ComboBox::from_id_salt(("Profilkörper · Quelle", id))
                .width(width)
                .truncate()
                .selected_text(&text)
                .show_ui(ui, |ui| {
                    for (k, q) in self
                        .profiles
                        .0
                        .iter()
                        .filter(|(_, q)| q.shape.outside.closed() == closed)
                    {
                        if ui
                            .selectable_label(current.as_ref() == Some(k), &q.title)
                            .on_hover_text(q.report())
                            .clicked()
                        {
                            next = Some(k.clone())
                        }
                    }
                });
            if let Some(k) = next {
                if closed {
                    if self.key.is_none()
                        && current.as_ref() != Some(&k)
                        && self.draft.field[0] == Inputs::from(self.draft.base.clone()).field[0]
                    {
                        if let Some(d) = self.profiles.0.get(&k) {
                            self.draft.base.form.base = d.z;
                            self.draft.field[0] =
                                Inputs::from(self.draft.base.clone()).field[0].clone()
                        }
                    }
                    self.draft.base.sketch = k
                } else {
                    self.draft.base.guide = Some(k)
                }
                self.view.fit()
            }
        });
        if self.narrow && self.profiles.0.is_empty() {
            return;
        }
        if !closed && !self.profiles.0.values().any(|g| !g.shape.outside.closed()) {
            hint(
                ui,
                "Erst einen offenen Weg aus tangential verbundenen Linien und Bögen zeichnen.",
            );
            if ui.button("Leitweg zeichnen").clicked() {
                self.ask(plan, Pending::Edit(None))
            }
        }
    }
    fn inputs(&mut self, ui: &mut Ui, plan: &Plan) {
        if self.narrow {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !self.draft.base.sketch.is_empty(),
                        Button::new("Auftrag eingeben"),
                    )
                    .clicked()
                {
                    self.prompt = true;
                    self.clear()
                }
                if ui.button("Profil zeichnen").clicked() {
                    self.ask(plan, Pending::Edit(None))
                }
            });
        }
        if self.profiles.0.values().all(|d| !d.shape.outside.closed()) {
            title(ui, "Vom Profil zum Bauteil");
            hint(ui,"Zeichne eine geschlossene Außenkontur im aktuellen Geschoss. Ein Kreis im Inneren bleibt im Körper als Aussparung frei.");
            ui.separator();
            title(ui, "Mit Beispielen starten");
            hint(ui,"Probiere die Terrasse, den gedrehten Sitzring oder die gebogene Gartenkante aus. Die Zeichnungen entstehen erst bei der Übernahme.");
            self.example_buttons(ui, plan);
            return;
        }
        let before = self.draft.clone();
        title(ui, "Bauteil");
        ui.add(
            TextEdit::singleline(&mut self.draft.base.name)
                .desired_width(ui.available_width() - 6.)
                .char_limit(80)
                .hint_text("Name"),
        );
        ui.horizontal_wrapped(|ui| {
            for item in [Purpose::Custom, Purpose::Floor] {
                ui.selectable_value(&mut self.draft.base.purpose, item, item.label());
            }
        });
        if self
            .key
            .as_ref()
            .is_some_and(|k| plan.book.cuts.contains(k))
        {
            hint(ui,"Diese Ausgangsform gehört zu einer Verschneidung. Die Nettoform siehst du unter Körper verschneiden.")
        }
        self.choose_profile(ui, plan, true);
        if self.draft.mode() == 2 {
            self.choose_profile(ui, plan, false)
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(d) = plan.book.sketches.0.get(&self.draft.base.sketch) {
                if ui
                    .button("Profil bearbeiten")
                    .on_hover_text(d.report())
                    .clicked()
                {
                    self.ask(plan, Pending::Edit(Some(self.draft.base.sketch.clone())))
                }
            }
            if let Some(id) = self
                .draft
                .base
                .guide
                .clone()
                .filter(|key| plan.book.sketches.0.contains_key(key))
            {
                if ui.button("Weg bearbeiten").clicked() {
                    self.ask(plan, Pending::Edit(Some(id)))
                }
            }
        });
        ui.separator();
        title(ui, "Konstruktion");
        let mut mode = self.draft.mode();
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Extrusion", "Drehung", "Führung"].into_iter().enumerate() {
                ui.selectable_value(&mut mode, i, name);
            }
        });
        self.change(mode);
        for &(i, name) in eingabe::parameters(mode) {
            ui.push_id(("Maß am Körper", i), |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized(vec2(106., 26.), Label::new(txt(name).size(13.5)).truncate());
                    ui.add_sized(
                        vec2((ui.available_width() - 42.).max(65.), 27.),
                        TextEdit::singleline(&mut self.draft.field[i]).char_limit(24),
                    );
                    ui.label(txt(if matches!(i, 5 | 6) { "°" } else { "mm" }).size(13.));
                });
            });
        }
        if before != self.draft {
            self.clear();
            ui.ctx().request_repaint()
        }
        hint(ui,match mode{
 1=>"X und Y bestimmen die senkrechte Achse. Der Innenradius reicht bis zum linken Profilrand. Positive Winkel drehen im Grundriss im Uhrzeigersinn.",
 2=>"Die Profilmitte folgt dem Weg. Ein positiver Versatz führt zu dessen Seite −Y, wenn der Weg nach +X zeigt.",
 _=>"Die Unterkante bezieht sich auf das Geschoss. Der Versatz verschiebt nur den oberen Rand."
 });
        if let Some(v) = &self.draft.base.origin {
            ui.separator();
            provenance(ui, v, self.draft.build().map_or(v.request, |b| b.form))
        }
        if let Ok(q) = self.view.status() {
            ui.separator();
            title(ui, "Geometrie");
            amount(ui, q);
            fact(ui, "Unterkante", meter(q.z0), INK);
            fact(ui, "Oberkante", meter(q.z1), INK);
            if let Some(slice) = self.view.section() {
                match slice {
                    Ok(s) => fact(
                        ui,
                        &format!("Schnitt bei {}", meter(s.z)),
                        area(s.area),
                        TEAL,
                    ),
                    Err(e) => {
                        ui.label(txt(e).color(RED));
                    }
                }
            }
            ui.separator();
            title(ui, "Darstellung");
            ui.horizontal_wrapped(|ui| {
                for (i, t) in ["10 mm", "2 mm", "0,2 mm"].into_iter().enumerate() {
                    ui.selectable_value(&mut self.view.resolution, i, t);
                }
            });
            hint(ui,"Sehnenabweichung der Vorschau und der OBJ-Datei. Mengen und Schnitte folgen der Profilzeichnung.");
            if let Some((n, v)) = self.view.mesh() {
                fact(ui, "Dreiecke", n.to_string(), INK);
                fact(ui, "Netzvolumen", mass(v), SUB)
            }
        }
    }
    fn request_panel(&mut self, ui: &mut Ui, plan: &mut Plan) {
        if let Some(q) = &self.offer {
            title(ui, "Vorgeschlagene Änderung");
            hint(ui, &q.task);
            ui.separator();
            change(ui, q.original, q.request);
            if let Ok(body) = self.draft.build() {
                let mut next = body.clone();
                next.form = q.request;
                if let (Ok(a), Ok(b)) =
                    (body.geometry(&self.profiles), next.geometry(&self.profiles))
                {
                    ui.separator();
                    fact(ui, "Bisher", mass(a.quantities.volume), INK);
                    fact(ui, "Vorschlag", mass(b.quantities.volume), TEAL);
                    fact(
                        ui,
                        "Änderung",
                        mass(b.quantities.volume - a.quantities.volume),
                        INK,
                    )
                }
            }
            ui.separator();
            title(ui, "Quelle");
            hint(
                ui,
                q.model
                    .as_ref()
                    .map(|m| format!("Lokale KI · {m}"))
                    .unwrap_or_else(|| "Eindeutiger Maßauftrag · lokal ausgewertet".to_owned()),
            );
            hint(ui,"Das Profil bleibt erhalten. Du kannst jedes vorgeschlagene Maß im Entwurf korrigieren.");
            return;
        }
        title(ui, label(self.draft.base.form.motion));
        hint(
            ui,
            "Längen in mm und Winkel in Grad angeben. Nicht genannte Maße bleiben gleich.",
        );
        ui.add_enabled(
            !self.voice && self.job.is_none(),
            TextEdit::multiline(&mut self.task)
                .desired_rows(5)
                .desired_width(ui.available_width() - 7.)
                .char_limit(580)
                .hint_text(auftrag::example(self.draft.base.form.motion)),
        );
        if let Some(job) = &self.job {
            ui.spinner();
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
                self.task = auftrag::example(self.draft.base.form.motion).into();
                self.clear();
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
        ui.separator();
        title(ui, "Direkt prüfen");
        hint(ui, auftrag::example(self.draft.base.form.motion));
        ui.separator();
        title(ui, "Freier Auftrag");
        if self.draft.mode() == 0 && ui.button("Freies Beispiel").clicked() {
            self.task = auftrag::LIVE.into();
            self.clear()
        }
        hint(ui,"Die lokale KI erhält deinen Text und die nummerierten Maße. Der Rust-Kern prüft Zuordnung, Einheiten und Geometrie vor der Vorschau.");
        if ui
            .add_enabled(!self.voice, Button::new("Lokale KI beauftragen"))
            .clicked()
        {
            if let Err(e) = self.local(plan, ui.ctx()) {
                self.error = e
            }
        }
    }
    fn confirmation(&self, ui: &mut Ui) {
        let Some(q) = self.review.as_ref() else {
            return;
        };
        if !q.effects.is_empty() {
            title(ui, "Verknüpfte Ergebnisse");
            for v in &q.effects {
                hint(ui, v);
            }
            ui.separator();
        }
        if let Some(a) = &q.after {
            hint(ui, a.purpose.label());
            title(
                ui,
                if q.before.is_some() {
                    "Körper ändern"
                } else {
                    "Neuer Körper"
                },
            );
            names(ui, a, &self.profiles);
            ui.separator();
            if let Some(w) = &q.before {
                if w.sketch != a.sketch || w.guide != a.guide {
                    title(ui, "Bisherige Quellen");
                    names(ui, w, &self.profiles);
                    ui.separator();
                }
                change(ui, w.form, a.form)
            } else {
                title(ui, label(a.form.motion));
                form(ui, a.form)
            }
            if let Some(ac) = q.will {
                ui.separator();
                if let Some(old) = q.was {
                    fact(ui, "Volumen bisher", mass(old.volume), INK);
                    fact(ui, "Änderung", mass(ac.volume - old.volume), TEAL);
                }
                amount(ui, ac);
            }
            if !q.add.is_empty() {
                ui.separator();
                title(ui, "Neue Zeichnungen");
                for (_, d) in &q.add {
                    hint(ui, d.report())
                }
            }
            if let Some(v) = &a.origin {
                ui.separator();
                provenance(ui, v, a.form)
            }
        } else if let Some(v) = &q.before {
            title(ui, "Körper entfernen");
            names(ui, v, &self.profiles);
            if let Some(m) = q.was {
                fact(ui, "Entfall", mass(m.volume), RED)
            }
            hint(ui, "Querschnitt und Leitweg bleiben im Geschoss erhalten.");
        }
    }
    pub(super) fn panel(&mut self, ui: &mut Ui, plan: &mut Plan, w: f32, h: f32) {
        ui.set_width(w);
        ui.set_min_height(h);
        let token = (
            "Profilkörper",
            self.prompt,
            self.review.is_some(),
            self.offer.is_some(),
            self.draft.mode(),
            self.key.as_deref().unwrap_or("").to_owned(),
        );
        ScrollArea::vertical()
            .id_salt(token)
            .min_scrolled_height(80.)
            .max_height(h - 3.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width((w - 18.).max(252.));
                if self.review.is_some() {
                    self.confirmation(ui)
                } else if self.prompt {
                    self.request_panel(ui, plan)
                } else {
                    self.inputs(ui, plan)
                }
                ui.add_space(12.);
            });
    }
}
