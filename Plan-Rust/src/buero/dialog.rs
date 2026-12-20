use super::*;
fn button(ui: &mut Ui, caption: &str, main: bool) -> Response {
    let b = Button::new(bold(caption, 13.).color(if main { WHITE } else { INK }))
        .fill(if main { crate::app::HAUPT } else { PAPER })
        .min_size(vec2(68., 31.))
        .corner_radius(9);
    ui.add(b)
}
fn line(ui: &mut Ui, label: &str, v: &mut String, n: usize) {
    ui.label(txt(label));
    ui.add(TextEdit::singleline(v).char_limit(n).desired_width(210.));
    ui.end_row();
}
fn options(ui: &mut Ui, title: &str, index: &mut usize, list: &[&str]) {
    ui.label(txt(title));
    ui.horizontal(|ui| {
        for (i, &item) in list.iter().enumerate() {
            ui.selectable_value(index, i, item);
        }
    });
    ui.end_row();
}
impl Editor {
    fn import(&mut self, path: &std::path::Path) -> Result<(), String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(8193).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        let t = Template::read(&bytes)?;
        self.draft.transfer(&t, false);
        self.imported = Some(t);
        self.msg.clear();
        Ok(())
    }
    fn export(&self, path: &std::path::Path) -> Result<(), String> {
        self.draft.validate()?;
        let t = Template::from(&self.draft);
        let bytes = serde_json::to_vec_pretty(&t).map_err(|e| e.to_string())?;
        crate::dateien::publish(path, &bytes, |written| {
            if Template::read(written)? == t {
                Ok(())
            } else {
                Err("Vorlage stimmt nicht überein.".into())
            }
        })
    }
    fn fields(&mut self, ui: &mut Ui) {
        let it = self.it;
        let t = |de: &'static str, ita: &'static str| if it { ita } else { de };
        if let Some(i) = self.source {
            ui.label(bold(regeln::title(i, it), 17.));
            ui.label(
                txt(t(
                    "Regelhinweis · unbestätigter Quellenentwurf",
                    "Nota tecnica · bozza della fonte da verificare",
                ))
                .color(TEAL),
            );
            ui.add_space(10.);
            self.draft.office.references[i].form(ui, it);
            ui.add_space(11.);
            ui.label(txt(t("Die Angaben werden als Notiz gespeichert. Quelle, Lizenz, Prüffälle und Zuständigkeit sind durch eine örtliche Fachperson zu klären.",
            "Dati salvati come appunti. Un tecnico locale deve verificare fonte, licenza, casi di prova e responsabilità.")));
            return;
        }
        let d = &mut self.draft;
        let m = &mut d.meta;
        let o = &mut d.office;
        ui.label(bold(t("Projektprofil", "Profilo del progetto"), 16.));
        Grid::new("office-input")
            .spacing(vec2(14., 6.))
            .show(ui, |ui| {
                line(ui, t("Land", "Paese"), &mut o.country, 40);
                line(ui, t("Region", "Territorio"), &mut o.region, 64);
                options(ui, t("Ausgabe", "Lingua tavole"), &mut m.lang, &LANG);
                options(ui, t("Zielmaße", "Unità obiettivi"), &mut o.unit, &UNITS);
            });
        ui.add_space(9.);
        ui.label(bold(t("Planstempel", "Cartiglio"), 16.));
        Grid::new("office-stamp")
            .spacing(vec2(14., 6.))
            .show(ui, |ui| {
                line(ui, t("Bearbeitung", "Autore"), &mut m.author, 24);
                line(ui, t("Plannummer", "Tavola"), &mut m.code, 18);
                line(ui, t("Index", "Indice"), &mut m.revision, 7);
                options(ui, t("Format", "Formato"), &mut m.format, &SIZES);
                let mut k = SCALES.iter().position(|&s| s == m.scale).unwrap_or(1);
                options(
                    ui,
                    t("Maßstab", "Scala"),
                    &mut k,
                    &["1:20", "1:50", "1:100", "1:200"],
                );
                m.scale = SCALES[k];
            });
        ui.add_space(9.);
        ui.label(bold(t("Eigene Mindestwerte", "Minimi del progetto"), 16.));
        Grid::new("office-goals")
            .spacing(vec2(12., 6.))
            .show(ui, |ui| {
                for (i, n) in [&mut m.door_mm, &mut m.sill_mm].into_iter().enumerate() {
                    ui.label(txt(regeln::title(i, it)));
                    o.edit_length(ui, n);
                    ui.end_row();
                }
            });
        ui.label(txt(t(
            "0 schaltet den Vergleich aus. Modell und IFC bleiben in m.",
            "0 disattiva il confronto. Modello e IFC restano in m.",
        )));
        if let Some(temp) = &self.imported {
            if (temp.door_mm, temp.sill_mm) != (m.door_mm, m.sill_mm) {
                ui.label(txt(format!(
                    "{}   {} / {}",
                    t("Ziele der Vorlage", "Obiettivi modello"),
                    o.length(temp.door_mm as f64),
                    o.length(temp.sill_mm as f64)
                )));
                if ui
                    .button(t(
                        "Auch diese Ziele vorschlagen",
                        "Proponi anche questi valori",
                    ))
                    .clicked()
                {
                    m.door_mm = temp.door_mm;
                    m.sill_mm = temp.sill_mm;
                }
            }
        }
        ui.add_space(7.);
        ui.separator();
        if ui
            .button(t("Als Bürovorlage speichern …", "Salva modello locale …"))
            .on_hover_text(t(
                "Nur Region, Einheit, Sprache, Kürzel, Format, Maßstab und Ziele",
                "Solo regione, unità, lingua, autore, formato, scala e obiettivi",
            ))
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("KIONOV.profil", &["json"])
                .set_file_name("Studio.kionov-profil.json")
                .save_file()
            {
                self.msg = match self.export(&path) {
                    Ok(()) => t("Bürovorlage gespeichert.", "Modello salvato.").into(),
                    Err(e) => e,
                };
            }
        }
    }
    fn review(&self, ui: &mut Ui, p: &Plan) {
        let it = self.it;
        let t = |de: &'static str, ita: &'static str| if it { ita } else { de };
        let m = &self.draft.meta;
        ui.label(bold(t("Vorschau", "Anteprima"), 16.).color(TEAL));
        Frame::new()
            .fill(PAPER)
            .corner_radius(9)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_min_width((ui.available_width() - 2.).max(20.));
                ui.label(bold(
                    format!(
                        "{}   /   {}     ·     {}     ·     {}   1:{}",
                        m.code, m.revision, LANG[m.lang], SIZES[m.format], m.scale
                    ),
                    15.,
                ));
                ui.label(txt(format!("{}     ·     {}", m.project, m.author)));
            });
        let lines = self.start.differences(&self.draft, it);
        if lines.is_empty() {
            ui.label(txt(t("Unveränderter Projektstand", "Progetto invariato")));
        }
        for s in lines {
            ui.label(txt(s).color(TEAL));
        }
        ui.add_space(7.);
        ui.separator();
        ui.label(bold(
            t("Projektziele · alle Ebenen", "Obiettivi · tutti i piani"),
            15.,
        ));
        for i in 0..2 {
            regeln::summary(ui, &p.doc, &p.book, &self.draft, i, it);
        }
        ui.separator();
        ui.label(bold(
            t("Regelhinweise · nicht prüfbar", "Regole · non verificabili"),
            14.,
        ));
        if let Some(i) = self.source {
            let n = self.draft.office.references[i].missing();
            ui.label(txt(if it {
                format!("Campi aperti: {n} · conferma tecnica mancante")
            } else {
                format!("{n} Felder offen · fachliche Bestätigung fehlt")
            }));
        }
        ui.label(txt(t(
            "Quellen und Prüffälle sind offen. Ein formeller Nachweis liegt nicht vor.",
            "Fonti e casi da verificare. Nessuna attestazione formale.",
        )));
    }
}
impl Plan {
    pub fn office_ui(&mut self, c: &Context) {
        if !self.office.open {
            return;
        }
        let mut e = std::mem::take(&mut self.office);
        let it = e.it;
        let t = |de: &'static str, ita: &'static str| if it { ita } else { de };
        let Vec2 { x: w, y: h } = crate::bereich::innen(c, eframe::egui::Id::new("buero-dialog"), vec2(750., 458.));
        let mut close = false;
        let mut apply = false;
        let mut keep = true;
        let resp = crate::bereich::show(c, eframe::egui::Id::new("buero-dialog"), |ui| {
                ui.set_width(w);
                ui.horizontal(|ui| {
                    ui.label(bold(t("Bürovorlagen", "Modelli di studio"), 22.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.selectable_value(&mut e.it, true, "IT");
                        ui.selectable_value(&mut e.it, false, "DE");
                        ui.label(txt(t("Dialog", "Interfaccia")));
                    });
                });
                ui.separator();
                if e.confirm {
                    ui.label(bold(
                        t(
                            "Diese Änderungen übernehmen?",
                            "Applicare queste modifiche?",
                        ),
                        17.,
                    ));
                    ScrollArea::vertical()
                        .id_salt("office-check")
                        .max_height(h - 140.)
                        .auto_shrink([false, false])
                        .show(ui, |ui| e.review(ui, self));
                } else {
                    ui.horizontal(|ui| {
                        for (italian, name) in [(false, "Südtirol · DE"), (true, "Alto Adige · IT")]
                        {
                            if button(ui, name, false).clicked() {
                                e.draft.regional(italian);
                                e.imported = None;
                                e.source = None;
                                e.msg.clear();
                            }
                        }
                        if button(ui, t("Vorlage öffnen …", "Apri modello …"), false).clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("KIONOV.profil", &["json"])
                                .pick_file()
                            {
                                e.source = None;
                                if let Err(err) = e.import(&path) {
                                    e.msg = err
                                }
                            }
                        }
                        if ui.button(t("Zurücksetzen", "Ripristina")).clicked() {
                            e.draft = e.start.clone();
                            e.imported = None;
                            e.msg.clear();
                            e.discard = false;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut e.source,
                            None,
                            t("Profil und Ziele", "Profilo e obiettivi"),
                        );
                        ui.selectable_value(
                            &mut e.source,
                            Some(0),
                            t("Quelle · Tür", "Fonte · Porta"),
                        );
                        ui.selectable_value(
                            &mut e.source,
                            Some(1),
                            t("Quelle · Brüstung", "Fonte · Davanzale"),
                        );
                    });
                    ui.separator();
                    ui.columns(2, |cols| {
                        ScrollArea::vertical()
                            .max_height(h - 179.)
                            .auto_shrink([false, false])
                            .id_salt("office-fields")
                            .show(&mut cols[0], |ui| e.fields(ui));
                        ScrollArea::vertical()
                            .max_height(h - 179.)
                            .auto_shrink([false, false])
                            .id_salt("office-preview")
                            .show(&mut cols[1], |ui| e.review(ui, self));
                    });
                }
                ui.separator();
                let valid = e.draft.validate();
                ui.horizontal(|ui| {
                    if e.confirm {
                        if button(ui, t("Korrigieren", "Correggi"), false).clicked() {
                            e.confirm = false
                        }
                    } else if button(ui, t("Schließen", "Chiudi"), false).clicked() {
                        close = true
                    }
                    if e.discard {
                        if ui.button(t("Verwerfen", "Scarta")).clicked() {
                            keep = false;
                        }
                        if ui.button(t("Weiterarbeiten", "Continua")).clicked() {
                            e.discard = false;
                        }
                    } else {
                        let text = valid
                            .as_ref()
                            .err()
                            .map_or_else(|| e.msg.as_str(), |v| v.as_str());
                        ui.add_sized(
                            vec2(w - 330., 25.),
                            Label::new(txt(text).color(if valid.is_ok() { TEAL } else { RED }))
                                .truncate(),
                        )
                        .on_hover_text(text);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(valid.is_ok() && e.pending(), |ui| {
                                button(
                                    ui,
                                    if e.confirm {
                                        t("Übernehmen", "Applica")
                                    } else {
                                        t("Änderungen prüfen", "Verifica modifiche")
                                    },
                                    true,
                                )
                            })
                            .inner
                            .clicked()
                        {
                            if e.confirm {
                                apply = true
                            } else {
                                e.confirm = true;
                                e.discard = false;
                            }
                        }
                    });
                });
            });
        if apply {
            match e.apply(self) {
                Ok(()) => keep = false,
                Err(err) => e.msg = err,
            }
        } else if close || resp.should_close() {
            if e.confirm {
                e.confirm = false;
            } else if e.pending() {
                e.discard = true
            } else {
                keep = false
            }
        }
        if keep {
            self.office = e;
        }
    }
}
