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
    ui.label(bold(s, 15.));
}
fn hint(ui: &mut Ui, s: impl Into<String>) {
    ui.label(txt(s).size(13.).color(SUB));
}
fn summary(ui: &mut Ui, m: &Measure) {
    match m {
        Measure::Trace(t) => {
            fact(ui, "Länge", format!("{} m", decimal(t.length, 5)), TEAL);
            hint(
                ui,
                "Offener Kurvenzug. Fläche und Volumen erfordern einen geschlossenen Rand.",
            );
        }
        Measure::Region(q) => {
            fact(
                ui,
                "Außenfläche",
                format!("{} m²", decimal(q.gross, 5)),
                INK,
            );
            fact(ui, "Abzug", format!("{} m²", decimal(q.deductions, 5)), INK);
            fact(
                ui,
                "Nettofläche",
                format!("{} m²", decimal(q.area, 5)),
                TEAL,
            );
            fact(ui, "Randlänge", format!("{} m", decimal(q.length, 5)), INK);
            fact(ui, "Schwerpunkt", format!("{} mm", xy(q.center)), INK);
        }
    }
}
fn source(ui: &mut Ui, o: &auftrag::Origin, g: Option<&Profile>) {
    let label = o
        .model
        .as_deref()
        .map(|m| format!("Lokale KI · {m}"))
        .unwrap_or_else(|| "Maßauftrag · lokal ausgewertet".into());
    title(ui, &label);
    hint(ui, &o.task);
    ui.label(txt(o.recipe.readable()).color(INK));
    if let Some(g) = g {
        if o.recipe.profile().as_ref().ok() != Some(g) {
            ui.label(bold("Geometrie danach von Hand geändert", 13.).color(TEAL));
        }
    }
}
fn inputs(ui: &mut Ui, d: &mut Coordinates, name: &str) -> bool {
    let mut go = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        let labelw = 80.;
        let span = ((ui.available_width() - labelw - 19.) / 2.).max(63.);
        ui.add_sized(
            vec2(labelw, 28.),
            Label::new(txt(name).size(13.)).truncate(),
        )
        .on_hover_text(name);
        let x = ui.add_sized(
            vec2(span, 28.),
            TextEdit::singleline(&mut d.x).hint_text("X"),
        );
        let y = ui.add_sized(
            vec2(span, 28.),
            TextEdit::singleline(&mut d.y).hint_text("Y"),
        );
        if ui.input(|k| k.key_pressed(Key::Enter)) {
            if x.lost_focus() {
                y.request_focus()
            }
            if y.lost_focus() {
                go = true
            }
        }
    });
    go
}
impl Pad {
    fn properties(&mut self, ui: &mut Ui, plan: &mut Plan) {
        let s = &self.state.sketch;
        if s.tool == Tool::Select {
            self.selection(ui)
        } else {
            title(ui, s.hint());
            hint(ui, format!("{}    ·    X und Y in mm", ring_name(s.ring)));
            let go = inputs(ui, &mut self.next, "Punkt");
            ui.horizontal(|ui| {
                if ui.button("Punkt setzen").clicked() || go {
                    match self.next.values() {
                        Ok(q) => {
                            if self.edit(|s| s.append(q)) {
                                self.next = Default::default()
                            }
                        }
                        Err(e) => self.error = e,
                    }
                }
                if ui.button("Rand schließen").clicked() {
                    self.edit(Sketch::close);
                }
            });
            if let Some(q) = self.state.sketch.current() {
                hint(ui, format!("Letzter Knoten  ·  {} mm", xy(q.end())))
            }
            if self.state.sketch.tool == Tool::Circle {
                hint(
                    ui,
                    "Mittelpunkt und einen beliebigen Punkt auf dem Kreis angeben.",
                )
            }
        }
        ui.separator();
        if self.state.sketch.geom.is_some() {
            match &self.result {
                Ok(m) => summary(ui, m),
                Err(e) if matches!(e.why, Problem::Open | Problem::Empty) => hint(
                    ui,
                    "Rand in Arbeit. Die Prüfung folgt nach dem letzten Punkt.",
                ),
                Err(e) => {
                    ui.label(txt(cause(*e)).color(RED));
                }
            }
            if self.state.sketch.ring > 0 && ui.button("Diese Öffnung entfernen").clicked() {
                self.edit(Sketch::remove_hole);
            }
            ui.separator();
        }
        ui.label(bold("Profilname", 13.));
        ui.add(TextEdit::singleline(&mut self.state.title).desired_width(ui.available_width()));
        let mut chosen = None;
        let ix = (0..plan.book.house.as_ref().map_or(1, |h| h.levels.len()))
            .find(|i| plan.book.identity.part("storey", i) == self.state.floor)
            .unwrap_or(self.level);
        ui.horizontal(|ui| {
            ui.label(txt("Geschoss"));
            egui::ComboBox::from_id_salt("Profilgeschoss")
                .width(151.)
                .selected_text(plan.book.level_name(ix))
                .show_ui(ui, |ui| {
                    for k in 0..plan.book.house.as_ref().map_or(1, |h| h.levels.len()) {
                        if ui
                            .selectable_label(k == ix, plan.book.level_name(k))
                            .clicked()
                        {
                            chosen = Some(k)
                        }
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label(txt(format!("UK {} mm", mm(self.state.z))).size(13.));
            if ui.button("Höhe ändern").clicked() {
                self.start_measure(true)
            }
        });
        if let Some(i) = chosen {
            let before = self.state.clone();
            if let Err(e) = self.guard() {
                self.error = e
            } else {
                self.state.floor = plan.book.identity.part("storey", i);
                self.remember(before)
            }
        }
        if self.narrow {
            ui.checkbox(&mut self.view.background, "Grundriss unterlegen");
        }
        if let Some(key) = self
            .key
            .clone()
            .filter(|_| !self.dirty() && self.state.sketch.current().is_some_and(Path::closed))
        {
            if ui
                .button("Körper hieraus erstellen")
                .on_hover_text("Profil und Unterkante in den neuen Körper übernehmen")
                .clicked()
            {
                match plan.form_from_profile(&key) {
                    Ok(_) => self.close = true,
                    Err(e) => self.error = e,
                }
            }
        }
        if self.narrow && ui.button("SVG / DXF …").clicked() {
            self.export()
        }
        if let Some(q) = self.state.source.as_ref() {
            ui.separator();
            source(ui, q, self.state.sketch.geom.as_ref())
        }
    }
    fn selection(&mut self, ui: &mut Ui) {
        let sk = &self.state.sketch;
        let Some(g) = sk.geom.as_ref() else {
            hint(ui, "Linie, Bogen, Spline oder Kreis wählen.");
            return;
        };
        let selected = sk.selected;
        let mut choose = None;
        let entry = |i: Index, e: Edge| {
            format!(
                "{}   ·   {} {}",
                ring_name(i.ring),
                skizze::edge_name(e),
                i.edge + 1
            )
        };
        let label = selected
            .and_then(|i| Some(entry(i, *g.get(i.ring)?.edges.get(i.edge)?)))
            .unwrap_or_else(|| "Kante auswählen".into());
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 78.).max(144.);
            egui::ComboBox::from_id_salt("Profilkante")
                .width(w)
                .truncate()
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for (j, a) in g.rings().enumerate() {
                        for (k, &e) in a.edges.iter().enumerate() {
                            let id = Index::new(j, k);
                            if ui
                                .selectable_label(Some(id) == selected, entry(id, e))
                                .clicked()
                            {
                                choose = Some(Some(id))
                            }
                        }
                    }
                });
            if let Some(i) = selected {
                if let Some(path) = g.get(i.ring).filter(|r| !r.edges.is_empty()) {
                    let n = path.edges.len();
                    for (t, k) in [("‹", (i.edge + n - 1) % n), ("›", (i.edge + 1) % n)] {
                        if ui.button(t).clicked() {
                            choose = Some(Some(Index::new(i.ring, k)))
                        }
                    }
                }
            }
        });
        if let Some(i) = choose {
            if let Err(m) = self.guard() {
                self.error = m
            } else {
                self.state.sketch.select(i);
                self.refresh()
            }
        }
        if let Some(ix) = self.state.sketch.selected {
            if let Some(q) = self
                .state
                .sketch
                .current()
                .and_then(|r| r.curve(ix.edge).ok())
            {
                fact(ui, "Kantenlänge", format!("{} mm", mm(q.length())), INK);
                if let Some(c) = q.circle() {
                    fact(ui, "Radius", format!("{} mm", mm(c.radius)), INK);
                    fact(
                        ui,
                        "Winkel",
                        format!("{}°", decimal(c.sweep.to_degrees(), 3)),
                        INK,
                    );
                }
            }
            self.edge_tools(ui);
            if self.trim.active {
                return;
            }
            hint(ui, "Knoten    ·    X und Y in mm");
            let mut enter = false;
            for (i, d) in self.fields.iter_mut().enumerate() {
                let name = d.handle.unwrap().label();
                enter |= ui.push_id(i, |ui| inputs(ui, d, name)).inner;
            }
            ui.horizontal(|ui| {
                let dirty = self.uncommitted();
                if ui
                    .add_enabled(dirty, Button::new("Maße anwenden"))
                    .clicked()
                    || enter
                {
                    match self.update(ix) {
                        Ok(()) => self.info = "Maße im Entwurf geändert.".into(),
                        Err(e) => self.error = e,
                    }
                }
                if dirty && ui.button("Zurücksetzen").clicked() {
                    self.refresh()
                }
                if !dirty
                    && ui
                        .button("Kante teilen")
                        .on_hover_text("Bei halbem Kurvenparameter in zwei exakte Kanten teilen")
                        .clicked()
                {
                    self.edit(Sketch::split);
                }
            });
        }
        if self.state.sketch.current().is_some_and(Path::closed)
            && ui.button("Letzte Kante öffnen").clicked()
        {
            self.edit(Sketch::reopen);
        }
    }
    pub(super) fn update(&mut self, ix: Index) -> R<()> {
        if self.expired {
            return Err("Die Zeichnung hat sich geändert.".into());
        }
        let mut edits = vec![];
        for q in &self.fields {
            if q.dirty() {
                edits.push((q.handle.unwrap(), q.values()?))
            }
        }
        edits.sort_by_key(|(h, _)| !matches!(h, Handle::Start | Handle::End));
        let before = self.state.clone();
        let mut sk = self.state.sketch.clone();
        for (h, q) in edits {
            sk.reposition(ix, h, q)?
        }
        self.state.sketch = sk;
        self.remember(before);
        Ok(())
    }
    fn review(&self, ui: &mut Ui, plan: &Plan, r: &Receipt) {
        title(
            ui,
            if r.after.is_none() {
                "Profil entfernen"
            } else if r.before.is_some() {
                "Änderung im Modell"
            } else {
                "Neue Konstruktion"
            },
        );
        if let Some(b) = &r.before {
            hint(
                ui,
                format!("Bisher auf {}", plan.book.level_name(self.level)),
            );
            ui.label(txt(b.report()).color(SUB));
        }
        if let Some(a) = &r.after {
            let floor = a
                .level(&plan.book)
                .map(|i| plan.book.level_name(i))
                .unwrap_or_default();
            ui.label(bold(format!("{}   ·   {floor}", a.title), 15.).color(TEAL));
            fact(ui, "UK ab Geschoss", format!("{} mm", mm(a.z)), INK);
            if r.before.as_ref().is_some_and(|b| b.z != a.z) {
                hint(ui,"Die Bezugshöhe schlägt die Unterkante für neue Körper vor. Bestehende Körper behalten ihre Lage.")
            }
            if let Some(m) = &r.result {
                summary(ui, m)
            }
            if let Some(q) = &a.source {
                ui.separator();
                source(ui, q, Some(&a.shape))
            }
            if !r.effects.is_empty() {
                ui.separator();
                title(ui, "Verknüpfte Körper");
                for line in &r.effects {
                    ui.label(txt(line).color(TEAL));
                }
            }
            let old = r.before.as_ref();
            ui.separator();
            title(ui, "Geänderte Kanten");
            let mut total = 0;
            let rings = (a.shape.holes.len() + 1).max(old.map_or(0, |f| 1 + f.shape.holes.len()));
            for i in 0..rings {
                let v = old.and_then(|q| q.shape.get(i));
                let n = a.shape.get(i);
                let len = v
                    .map_or(0, |q| q.edges.len())
                    .max(n.map_or(0, |q| q.edges.len()));
                for j in 0..len {
                    let edge = |q: Option<&Path>| {
                        q.and_then(|r| Some((r.begin(j.min(r.edges.len())), *r.edges.get(j)?)))
                    };
                    let x = edge(v);
                    let y = edge(n);
                    if x == y {
                        continue;
                    }
                    total += 1;
                    if total > 128 {
                        continue;
                    }
                    let line = |u: Option<(Point, Edge)>| match u {
                        None => "—".into(),
                        Some((q, e)) => {
                            let grip = match e {
                                Edge::Line { .. } => "".to_owned(),
                                Edge::Arc { through, .. } => format!(" über {}", xy(through)),
                                Edge::Cubic { first, last, .. } => {
                                    format!(" mit {} und {}", xy(first), xy(last))
                                }
                            };
                            format!(
                                "{} von {}{} nach {}",
                                skizze::edge_name(e),
                                xy(q),
                                grip,
                                xy(e.end())
                            )
                        }
                    };
                    ui.label(bold(format!("{}   ·   {}", ring_name(i), j + 1), 13.));
                    if x.is_some() {
                        hint(ui, line(x))
                    }
                    ui.label(txt(line(y)).size(13.).color(TEAL));
                }
            }
            if total > 128 {
                hint(ui,format!("Die Liste zeigt 128 von {total} Kanten. Die Zeichnung markiert das gesamte Profil."))
            }
            if total == 0 {
                hint(ui, "Die Kurvengeometrie bleibt gleich.")
            }
        } else {
            ui.label(bold("Die markierte Geometrie entfällt.", 14.).color(RED));
        }
    }
    fn order(&mut self, ui: &mut Ui, plan: &mut Plan) {
        let edge_command =
            self.state.sketch.selected.is_some() && self.state.sketch.tool == Tool::Select;
        let rotated = mass::detected(&self.text);
        title(
            ui,
            if edge_command && self.offer.is_none() {
                "Kante oder neue Kontur"
            } else if rotated {
                "Anbau mit Winkel und Höhe"
            } else {
                "Rechteck mit optionalem Schacht"
            },
        );
        hint(
            ui,
            if edge_command && self.offer.is_none() {
                "Befehl für die gewählte Kante eingeben oder neue Kontur als Variante anlegen."
            } else if rotated {
                "Die Einheiten stehen am Maß. Der Winkel läuft im Uhrzeigersinn, die Höhe zählt ab Geschoss."
            } else {
                "X und Y in Millimetern ab Projektursprung. Für ein gedrehtes Profil Anbau wählen."
            },
        );
        let enabled = !self.voice && self.job.is_none() && self.offer.is_none();
        if self.offer.is_none() {
            let area = TextEdit::multiline(&mut self.text)
                .desired_rows(4)
                .desired_width(ui.available_width())
                .hint_text(auftrag::EXAMPLE)
                .char_limit(1500);
            ui.add_enabled(enabled, area);
        }
        if let Some(job) = self.job.as_ref() {
            let seconds = job.start.elapsed().as_secs();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt(format!("Lokale KI · {seconds} s")));
                if ui.button("Auftrag stoppen").clicked() {
                    self.job = None;
                    self.info = "Späte Antworten werden verworfen.".into()
                }
            });
            return;
        }
        if let Some(o) = &self.offer {
            ui.separator();
            source(ui, o, None);
            if let Ok(q) = o.recipe.profile().and_then(|g| g.measure().map_err(cause)) {
                summary(ui, &Measure::Region(q))
            }
            hint(ui,"Prüfe besonders Breite und Tiefe, Vorzeichen und Bezugspunkt. Die Zuordnung von Zahlen kann falsch sein.");
            if self.state.sketch.geom.is_some() {
                ui.label(bold("Der Vorschlag ersetzt den aktuellen Entwurf.", 13.).color(RED));
            }
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(enabled, Button::new("Beispieltext"))
                .clicked()
            {
                self.text = auftrag::EXAMPLE.into()
            }
            if ui
                .add_enabled(enabled, Button::new("Anbau"))
                .on_hover_text(mass::EXAMPLE)
                .clicked()
            {
                self.text = mass::EXAMPLE.into()
            }
            if ui
                .add_enabled(
                    enabled && plan.dictation.is_none(),
                    Button::new(if self.voice {
                        "Hört zu …"
                    } else {
                        "Diktieren"
                    }),
                )
                .clicked()
            {
                plan.dictate(ui.ctx());
                self.voice = plan.dictation.is_some();
            }
        });
        if edge_command {
            if ui.button("Rundung").clicked() {
                self.text = "Ecke runden Radius 350 mm".into()
            }
            hint(
                ui,
                "An der Auswahl z. B. „Kante teilen bei 80 cm“ oder „Profil drehen um 15°“.",
            );
        }
        ui.separator();
        if ui
            .add_enabled(enabled, Button::new("Maßauftrag lesen"))
            .clicked()
        {
            if self.trim_order() {
                return;
            }
            self.error.clear();
            self.info.clear();
            match auftrag::direct(&self.text) {
                Ok(o) => {
                    self.offer = Some(o);
                    self.view.fit = true
                }
                Err(e) => self.error = e,
            }
        }
        hint(
            ui,
            "Das Beispiel lässt sich direkt ohne Sprachmodell auswerten.",
        );
        ui.separator();
        if ui
            .add_enabled(enabled && !rotated, Button::new("Mit lokaler KI planen"))
            .clicked()
        {
            self.run(plan, ui.ctx())
        }
        if rotated {
            hint(ui,"Den Anbau mit Maßauftrag lesen direkt prüfen. Für die freie Sprache zuerst ein Rechteck mit Schacht wählen.")
        } else {
            hint(ui,"Nur der Text geht an den lokalen Sprachdienst. Er ordnet Anfang, Abmessungen und Schacht zu. Maße und Flächen prüft der CAD-Kern.");
        }
        if ui
            .add_enabled(enabled, Button::new("Beispiel für freie Sprache"))
            .clicked()
        {
            self.text = auftrag::LIVE.into()
        }
    }
    fn measuring(&self, ui: &mut Ui, plan: &Plan) {
        let Some(s) = self.sheet.as_ref() else { return };
        title(
            ui,
            if s.draw {
                "Punkt im Projekt"
            } else {
                "Bezugshöhe"
            },
        );
        fact(ui, "Geschoss", plan.book.level_name(self.level), INK);
        fact(ui, "Bisherige UK", format!("{} mm", mm(self.state.z)), INK);
        if let Ok(z) = s.height(self.state.z) {
            if z != self.state.z {
                fact(ui, "Vorgesehene UK", format!("{} mm", mm(z)), TEAL)
            }
        } else {
            ui.label(txt("Höhe in mm, cm oder m angeben.").color(RED));
        }
        if s.draw {
            ui.separator();
            if let Ok(q) = s.target() {
                fact(ui, "X", format!("{} mm", mm(q.x)), TEAL);
                fact(ui, "Y", format!("{} mm", mm(q.y)), TEAL);
                if let Some(a) = fang::end(&self.state.sketch) {
                    let d = q - a;
                    fact(
                        ui,
                        "Vom letzten Punkt",
                        format!("{} mm", mm(d.length())),
                        INK,
                    );
                    fact(
                        ui,
                        "Zum Projekt-X",
                        format!("{}°", decimal(d.angle().to_degrees(), 5)),
                        INK,
                    );
                }
            } else {
                hint(ui,"Ergänze die beiden Maße in der Zeichnung. Blasse Hinweise sind keine festen Werte.");
            }
            ui.separator();
            if s.mode == mass::Mode::Absolute {
                hint(
                    ui,
                    "X wächst nach rechts, Y nach unten. Die Maße gelten ab Projektursprung.",
                )
            } else {
                title(ui, "Lokaler Bezug");
                fact(ui, "Ursprung", format!("{} mm", xy(s.at.origin())), INK);
                fact(
                    ui,
                    "X′ zum Projekt-X",
                    format!("{}°", decimal(s.at.axis().angle().to_degrees(), 5)),
                    INK,
                );
                hint(
                    ui,
                    "Winkel werden im Uhrzeigersinn gemessen. 100 gon entsprechen 90°.",
                )
            }
        }
        ui.separator();
        hint(ui,"Die Unterkante zählt ab der Geschossebene. Bereits übernommene Körper bleiben an ihrem Ort.")
    }
    pub(super) fn panel_content(&mut self, ui: &mut Ui, plan: &mut Plan) {
        if self.sheet.is_some() {
            self.measuring(ui, plan);
            return;
        }
        if let Some(r) = &self.check {
            self.review(ui, plan, r)
        } else if self.prompt {
            self.order(ui, plan)
        } else {
            self.properties(ui, plan)
        }
    }
}
