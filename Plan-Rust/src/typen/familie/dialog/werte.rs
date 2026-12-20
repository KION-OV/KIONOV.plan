use super::*;
pub(super) fn hint(ui: &mut Ui, t: impl Into<String>) {
    ui.label(txt(t.into()).size(12.5).color(SUB));
}
pub(super) fn title(ui: &mut Ui, t: impl Into<String>) {
    ui.add_space(3.);
    ui.label(bold(t.into(), 15.).color(INK));
}
fn number(ui: &mut Ui, n: &mut u32, w: f32, start: u32, end: u32, unit: &str) {
    ui.add_sized(
        vec2(w, 27.),
        DragValue::new(n).speed(1.).range(start..=end).suffix(unit),
    );
}
fn value(ui: &mut Ui, title: &str, v: &mut u32, min: u32, max: u32) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.add_sized(
            vec2((w - 143.).max(122.), 27.),
            Label::new(txt(title).size(13.5)),
        );
        number(ui, v, 108., min, max, " mm")
    });
}
fn stat(ui: &mut Ui, k: &str, v: String) {
    ui.horizontal(|ui| {
        ui.label(txt(k).size(13.).color(SUB));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(bold(v, 13.));
        });
    });
}
pub(super) fn traits(ui: &mut Ui, c: &Config) {
    stat(ui, "Rahmen / Stulp", format!("{} / {} mm", c.frame, c.post));
    stat(
        ui,
        "Links",
        format!("{} %", super::super::super::fmt(c.share as f64 / 10.)),
    );
    stat(ui, "Gehflügel", c.primary.caption().into());
    let [a, b, z] = c.size;
    stat(ui, "Vorgabe", format!("{a} × {b} mm"));
    stat(ui, "Brüstung", format!("{z} mm"));
}
pub(super) fn dims(s: [f64; 3]) -> String {
    let [x, y, z] = s.map(super::super::super::fmt);
    format!("{x} × {y} · BRH {z} mm")
}
pub(super) fn diffs(ui: &mut Ui, a: &Config, b: &Config) {
    if a == b {
        hint(ui, "Parameter unverändert.");
        return;
    }
    let mut list = Vec::new();
    if a.name != b.name {
        list.push(("Name".to_owned(), a.name.clone(), b.name.clone()))
    }
    let show = |v: &Config| {
        [
            format!("{} mm", v.frame),
            format!("{} mm", v.post),
            format!("{} %", super::super::super::fmt(v.share as f64 / 10.)),
            v.primary.caption().to_owned(),
            dims(v.dims()),
            dims(v.low.map(f64::from)),
            dims(v.high.map(f64::from)),
            format!("{} × {} mm", v.minimum[0], v.minimum[1]),
        ]
    };
    for ((x, y), key) in show(a).into_iter().zip(show(b)).zip([
        "Rahmen",
        "Stulp",
        "Glas links",
        "Gehflügel",
        "Typmaß",
        "Untergrenze",
        "Obergrenze",
        "Glaslichte",
    ]) {
        if x != y {
            list.push((key.to_owned(), x, y))
        }
    }
    for (key, x, y) in list {
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(key).size(13.).color(SUB));
            ui.label(txt(format!("{x}  →")).size(13.));
            ui.label(bold(y, 13.).color(TEAL));
        });
    }
}
impl Pad {
    pub(super) fn profile(&mut self, ui: &mut Ui) {
        let cfg = &mut self.draft.config;
        title(ui, "Zweiflügeliges Fenster");
        ui.add(
            TextEdit::singleline(&mut cfg.name)
                .desired_width(f32::INFINITY)
                .char_limit(40)
                .hint_text("Name im Büro"),
        );
        ui.add_space(6.);
        value(ui, "Rahmenansicht", &mut cfg.frame, 20, 300);
        value(ui, "Stulp in der Mitte", &mut cfg.post, 20, 450);
        let mut v = cfg.share as f64 * 0.1;
        ui.horizontal(|ui| {
            let w = ui.available_width();
            ui.add_sized(
                vec2((w - 143.).max(122.), 27.),
                Label::new(txt("Glasbreite links").size(13.5)),
            );
            if ui
                .add_sized(
                    vec2(108., 27.),
                    DragValue::new(&mut v)
                        .custom_formatter(|n, _| format!("{n:.1}").replace('.', ","))
                        .custom_parser(|t| {
                            t.trim()
                                .trim_end_matches('%')
                                .trim()
                                .replace(',', ".")
                                .parse::<f64>()
                                .ok()
                                .filter(|n| n.is_finite())
                        })
                        .fixed_decimals(1)
                        .speed(0.1)
                        .range(10.0..=90.0)
                        .suffix(" %"),
                )
                .changed()
            {
                cfg.share = (v * 10.).round() as u32
            }
        });
        ui.horizontal(|ui| {
            ui.set_height(27.);
            ui.label(txt("Gehflügel").size(13.5));
            ui.selectable_value(&mut cfg.primary, Leaf::Left, "A · Links");
            ui.selectable_value(&mut cfg.primary, Leaf::Right, "B · Rechts");
        });
        hint(ui,"Ansicht von A nach B. Der Stulp lässt sich im Bild ziehen. Doppelklick teilt die Glasbreiten gleich.");
        ui.separator();
        title(ui, "Rohbauöffnung · Typmaß");
        for (i, key) in ["Breite", "Höhe", "Brüstung"].into_iter().enumerate() {
            value(
                ui,
                key,
                &mut cfg.size[i],
                if i == 2 { 0 } else { 250 },
                15000,
            );
        }
        if let Some(q) = &self.draft.note {
            ui.separator();
            title(ui, "Übernommener Auftrag");
            hint(ui, q.explain());
            if &q.config != cfg {
                title(ui, "Manuelle Korrektur");
                diffs(ui, &q.config, cfg)
            }
        }
        if let Err(e) = cfg.validate() {
            ui.label(txt(e).size(13.).color(RED));
        }
    }
    pub(super) fn bounds(&mut self, ui: &mut Ui) {
        let cfg = &mut self.draft.config;
        title(ui, "Zulässige Maße dieser Vorlage");
        hint(
            ui,
            "Untergrenze, Typmaß und Obergrenze in mm. Eigene Entwurfswerte des Büros.",
        );
        ui.add_space(5.);
        for (i, key) in ["Breite", "Höhe", "Brüstung"].into_iter().enumerate() {
            let start = if i == 2 { 0 } else { 250 };
            ui.label(bold(key, 13.5));
            ui.horizontal(|ui| {
                let cell = ((ui.available_width() - 30.) / 3.).clamp(72., 108.);
                number(ui, &mut cfg.low[i], cell, start, 15000, "");
                number(ui, &mut cfg.size[i], cell, start, 15000, "");
                number(ui, &mut cfg.high[i], cell, start, 15000, "");
            });
        }
        ui.separator();
        title(ui, "Kleinste Glaslichte je Flügel");
        value(ui, "Breite", &mut cfg.minimum[0], 25, 5000);
        value(ui, "Höhe", &mut cfg.minimum[1], 25, 5000);
        match cfg.validate(){
            Ok(())=>hint(ui,"Die Vorgaben sind schlüssig. Die Montagefuge prüft der Plan für jedes gewählte Fenster."),
            Err(e)=>{ui.label(txt(e).size(13.).color(RED));}
        }
    }
    pub(super) fn list(&mut self, ui: &mut Ui) {
        title(
            ui,
            format!(
                "{} von {} Fenstern",
                self.draft.selected.len(),
                self.catalogue.len()
            ),
        );
        if self.catalogue.is_empty() {
            hint(ui,"Im Haus fehlt noch ein Fenster. Die Vorlage kann bereits im Büro gesichert werden.");
            return;
        }
        ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Nummer, Geschoss oder Familie")
                .desired_width(f32::INFINITY),
        );
        let query = self.search.trim().to_lowercase();
        let indices: Vec<_> = self
            .catalogue
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                query.is_empty()
                    || format!(
                        "{} #{} {}",
                        r.floor,
                        r.id,
                        r.latest.as_ref().map_or("", |t| t.1.as_str())
                    )
                    .to_lowercase()
                    .contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        ui.horizontal_wrapped(|ui| {
            if !indices.is_empty()
                && indices.len() <= 4096
                && ui.button("Treffer aufnehmen").clicked()
            {
                for &k in &indices {
                    let q = &self.catalogue[k];
                    self.draft.selected.entry(q.id).or_insert(Mode::Keep);
                }
            }
            if ui.button("Treffer lösen").clicked() {
                for &k in &indices {
                    self.draft.selected.remove(&self.catalogue[k].id);
                }
            }
        });
        hint(ui,"Eigene Maße bleiben fest. „Typ mit Ausnahmen“ behält lokale Abweichungen. „Alle Typmaße“ ersetzt alle drei Maße.");
        let mut shown = self.shown;
        if indices.len() > 180 {
            hint(
                ui,
                "Erste 180 Treffer. Für weitere Fenster die Suche eingrenzen.",
            )
        }
        for &idx in indices.iter().take(180) {
            let q = &self.catalogue[idx];
            ui.push_id(q.id, |ui| {
                ui.separator();
                let mut selected = self.draft.selected.contains_key(&q.id);
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut selected, "").changed() {
                        if selected {
                            self.draft.selected.insert(q.id, Mode::Keep);
                            shown = Some(q.id);
                        } else {
                            self.draft.selected.remove(&q.id);
                            if shown == Some(q.id) {
                                shown = None
                            }
                        }
                    }
                    if ui
                        .selectable_label(
                            shown == Some(q.id),
                            format!("{} · #{}   Wand #{}", q.floor, q.id, q.wall),
                        )
                        .clicked()
                    {
                        self.draft.selected.entry(q.id).or_insert(Mode::Keep);
                        shown = Some(q.id);
                    }
                });
                if let Some((series, r)) = &q.latest {
                    if series == &self.draft.token && !selected {
                        ui.label(txt("Wird aus der Familie gelöst.").color(RED).size(13.));
                    }
                    hint(ui, r.clone());
                }
                hint(ui, dims(q.own));
                if let Some(mode) = self.draft.selected.get_mut(&q.id) {
                    egui::ComboBox::from_id_salt("Maßbezug")
                        .width(208.)
                        .selected_text(mode.label())
                        .show_ui(ui, |ui| {
                            for m in Mode::ALL {
                                if ui.selectable_value(mode, m, m.label()).changed() {
                                    shown = Some(q.id)
                                }
                            }
                        });
                    let size = q.dimensions(&self.draft.config, *mode);
                    if let Err(e) = q
                        .gap
                        .ok_or("Montagefuge fehlt.".to_string())
                        .and_then(|gap| self.draft.config.layout(size, gap))
                    {
                        ui.label(txt(e).size(12.5).color(RED));
                    }
                }
            });
        }
        self.shown = shown
            .filter(|id| self.draft.selected.contains_key(id))
            .or_else(|| self.draft.selected.keys().next().copied());
    }
    pub(super) fn agent(&mut self, ui: &mut Ui, p: &mut Plan) {
        if self.remote.open() {
            let data = self.packet(p);
            if let Err(e) = self.remote.show(ui, &p.konto, data) {
                self.error = e;
                self.remote.cancel()
            }
            return;
        }
        if let Some(o) = &self.offer {
            title(ui, "Vorschlag für die Vorlage");
            hint(ui, o.source.as_deref().unwrap_or("Direkte Zuordnung"));
            ui.label(txt(o.task.clone()).size(13.5));
            ui.separator();
            diffs(ui, &o.prior, &o.config);
            title(ui, "Zuordnung");
            hint(ui, o.explain());
            hint(
                ui,
                "Die Übernahme ändert den Entwurf. Die Zuordnung zum Projekt prüfst du separat.",
            );
            return;
        }
        if let Some(j) = &self.job {
            title(ui, "Maßangaben zuordnen");
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt(format!(
                    "Lokales Modell · {} s",
                    j.begin.elapsed().as_secs()
                )));
            });
            hint(ui, "Der Plan bleibt während der Prüfung unverändert.");
            return;
        }
        title(ui, "Auftrag für die Teilung");
        if ui
            .add_enabled(
                !self.voice,
                TextEdit::multiline(&mut self.task)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY)
                    .hint_text(auftrag::EXAMPLE),
            )
            .changed()
        {
            self.clear()
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.voice, Button::new("Beispiel"))
                .clicked()
            {
                self.task = auftrag::EXAMPLE.into();
                self.clear()
            }
            if ui
                .add_enabled(!self.voice, Button::new("Freier Text"))
                .clicked()
            {
                self.task = auftrag::LIVE.into();
                self.clear()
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
                self.voice = p.dictation.is_some()
            }
        });
        ui.separator();
        hint(ui,"Die KI ordnet Zahlen aus dem Auftrag zu. Der lokale Kern prüft Einheit, Wertebereiche und tatsächliche Glaslichte.");
        ui.add_enabled_ui(!self.voice, |ui| {
            if button(ui, 187., "Lokale KI beauftragen", true).clicked() {
                if let Err(e) = self.local(p, ui.ctx()) {
                    self.error = e
                }
            }
            if self.job.is_none() && button(ui, 206., "ChatGPT-Freigabe prüfen", false).clicked() {
                self.clear();
                if let Err(e) = self.packet(p).and_then(|d| self.remote.stage(&p.konto, d)) {
                    self.error = e
                }
            }
            if self.job.is_none() && button(ui, 155., "Direkt zuordnen", false).clicked() {
                if let Err(e) = Order::direct(&self.task, self.draft.config.clone())
                    .and_then(|q| self.receive(q))
                {
                    self.error = e
                }
            }
        });
    }
}
