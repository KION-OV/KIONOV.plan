use super::*;
use crate::detail_ui::button;
use ansicht::{tint, visible, AMBER};
fn triple(ui: &mut Ui, v: &mut V) {
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 18.) / 3.;
        for (i, n) in v.iter_mut().enumerate() {
            ui.add_sized(
                vec2(w, 23.),
                DragValue::new(n)
                    .prefix(["X ", "Y ", "Z "][i])
                    .speed(0.005)
                    .range(-999_999_999.0..=999_999_999.)
                    .max_decimals(5),
            );
        }
    });
}
fn residual(ui: &mut Ui, a: &Alignment, tol: f64) {
    if !a.registered {
        ui.label(txt("Punktabgleich offen"));
        return;
    }
    for (i, label) in [(1, "P2"), (2, "Kontrollpunkt")] {
        let mm = a.residual(i) * 1000.;
        ui.label(
            bold(format!("{label}   {:.2} mm", mm).replace('.', ","), 12.).color(if mm > tol {
                AMBER
            } else {
                TEAL
            }),
        );
    }
}
impl Editor {
    fn file_name(&self, i: usize) -> String {
        if let Some(s) = &self.settings.sources[i] {
            let path = Path::new(&s.path);
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        } else if i == 0 {
            "Eigenes Modell".into()
        } else {
            "IFC wählen".into()
        }
    }
    fn overview(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 9.) / 2.;
            for i in 0..2 {
                let info = self.models[i].as_ref().map_or_else(
                    || " · nicht geladen".to_string(),
                    |m| format!(" · {} · {}", m.unit, m.records.len()),
                );
                let label = format!(
                    "{}   {}{}",
                    if i == 0 { "A" } else { "B" },
                    self.file_name(i),
                    info
                );
                let selected = self.slot == i && self.tab == 0;
                let button = Button::new(bold(label, 12.).color(if selected { TEAL } else { INK }))
                    .fill(if selected { SOFT } else { PAPER })
                    .stroke(Stroke::new(1f32, EDGE))
                    .truncate();
                if ui.add_sized(vec2(width, 30.), button).clicked() {
                    self.slot = i;
                    self.tab = 0;
                }
            }
        });
    }
    fn files(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.slot, 0, "Quelle A");
            ui.selectable_value(&mut self.slot, 1, "Quelle B");
        });
        let i = self.slot;
        if !self.demo {
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                ui.horizontal(|ui| {
                    if ui.button("IFC wählen …").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("IFC", &["ifc"])
                            .pick_file()
                        {
                            self.load(i, path.to_string_lossy().to_string())
                        }
                    }
                    if i == 0 && ui.button("Eigenes Modell").clicked() {
                        self.own();
                    }
                    if self.settings.sources[i].is_some() && ui.button("Lösen").clicked() {
                        self.settings.sources[i] = None;
                        self.models[i] = None;
                        self.refresh();
                        if i == 0 {
                            self.own()
                        }
                    }
                });
            });
        }
        let tol = self.settings.tolerance_mm;
        let Some(src) = self.settings.sources[i].as_mut() else {
            ui.label(txt(if i==0{"Das eigene Projekt ist der feste Bezug. Alternativ eine lokale IFC-Datei wählen."}else{"Eine zweite IFC-Datei auswählen. Ihre Lage kann mit zwei Punktpaaren bestimmt werden."}));
            return;
        };
        ui.add(Label::new(txt(&src.path)).truncate())
            .on_hover_text(&src.path);
        ui.label(txt(format!(
            "{}    ·    SHA-256   {}…",
            src.unit,
            &src.fingerprint[..12]
        )))
        .on_hover_text(&src.fingerprint);
        if self.models[i].is_none() {
            ui.label(
                txt("Verweis gespeichert. Für den Vergleich die lokale Datei erneut auswählen.")
                    .color(AMBER),
            );
            if ui.button("Gespeicherte Datei laden").clicked() {
                let path = src.path.clone();
                self.load(i, path);
            }
            return;
        }
        let a = &mut src.alignment;
        ui.separator();
        ui.label(bold("Projektnullpunkt · m", 13.));
        triple(ui, &mut a.origin);
        ui.horizontal(|ui| {
            ui.label(txt("Drehung zu Nord"));
            ui.add(
                DragValue::new(&mut a.north_deg)
                    .speed(0.05)
                    .range(-360.0..=360.)
                    .max_decimals(5)
                    .suffix("°"),
            );
        });
        ui.label(txt("X nach Osten, Y nach Norden, Z als Höhenversatz. Positive Winkel drehen gegen den Uhrzeigersinn."));
        ui.horizontal(|ui| residual(ui, a, tol));
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("P1 + P2 ausrichten").clicked() {
                self.error = a.register().err().unwrap_or_default();
            }
            if ui.small_button("Zurücksetzen").clicked() {
                *a = Alignment::default()
            }
        });
        ui.label(txt("Alle Punkte in Metern. P1 bestimmt die Höhe, P2 die Richtung. Der Kontrollpunkt bleibt unabhängig."));
        for k in 0..3 {
            let label = ["P1", "P2", "Kontrolle"][k];
            ui.label(bold(format!("{label}   ·   Datei"), 12.));
            triple(ui, &mut a.local[k]);
            ui.label(txt(format!("{label}   ·   Projekt")));
            triple(ui, &mut a.project[k]);
        }
    }
    fn results(&mut self, ui: &mut Ui) {
        if self.rows.is_empty() {
            ui.label(txt("Für einen Vergleich beide Quellen laden."));
            if ui.button("Quellen wählen").clicked() {
                self.tab = 0;
            }
            return;
        }
        let filter = self.view.filter;
        ui.horizontal_wrapped(|ui| {
            for (f, title) in [
                (0, "Alle"),
                (MODIFIED, "Geändert"),
                (NEW, "Neu"),
                (GONE, "Entfallen"),
                (LOCATION, "Lage"),
                (FORM, "Form"),
                (TYPE, "Typ"),
                (PROPS, "Werte"),
            ] {
                let count = self.rows.iter().filter(|r| visible(r.flags, f)).count();
                ui.selectable_value(&mut self.view.filter, f, format!("{title} {count}"));
            }
        });
        if filter != self.view.filter {
            self.view.solo = false;
            self.selection = self
                .rows
                .iter()
                .find(|r| visible(r.flags, self.view.filter))
                .map_or_else(String::new, |r| r.guid.clone());
        }
        ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Name oder GlobalId suchen")
                .desired_width(f32::INFINITY),
        );
        let needle = self.search.trim().to_lowercase();
        let matching = self
            .rows
            .iter()
            .filter(|r| {
                visible(r.flags, self.view.filter)
                    && (needle.is_empty()
                        || r.name.to_lowercase().contains(&needle)
                        || r.guid.to_lowercase().contains(&needle))
            })
            .collect::<Vec<_>>();
        let available = ui.available_width() - 4.;
        ScrollArea::vertical()
            .id_salt("treffer")
            .max_height(139.)
            .show_rows(ui, 23., matching.len(), |ui, range| {
                for row in &matching[range] {
                    ui.horizontal(|ui| {
                        let on = self.selection == row.guid;
                        if ui
                            .add_sized(
                                vec2(available * 0.47, 23.),
                                Button::new(bold(&row.name, 12.))
                                    .fill(if on { SOFT } else { WHITE })
                                    .truncate(),
                            )
                            .on_hover_text(&row.guid)
                            .clicked()
                        {
                            self.selection = row.guid.clone();
                        }
                        ui.add(
                            Label::new(bold(row.status(), 11.5).color(tint(row.flags))).truncate(),
                        )
                        .on_hover_text(row.status());
                    });
                }
            });
        ui.separator();
        if let Some(r) = self.rows.iter().find(|r| r.guid == self.selection) {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.view.solo, "Isolieren");
                ui.add(Label::new(bold(&r.name, 13.)).truncate());
            });
            ui.label(RichText::new(&r.guid).monospace().size(12.).color(SUB));
            if r.flags & LOCATION != 0 {
                ui.label(
                    bold(
                        format!("Versatz   {:.2} mm", norm(r.delta) * 1000.).replace('.', ","),
                        16.,
                    )
                    .color(AMBER),
                );
            }
            for line in &r.info {
                ui.label(txt(line));
            }
            if r.flags == 0 {
                ui.label(txt("Keine Änderung innerhalb der gewählten Prüfung."));
            }
            if r.flags & NEW != 0 {
                ui.label(txt("Nur in Quelle B."));
            }
            if r.flags & GONE != 0 {
                ui.label(txt("Nur in Quelle A."));
            }
        }
    }
    fn props(&mut self, ui: &mut Ui) {
        ui.label(bold("Vereinbarte Einzelwerte", 14.));
        ui.label(txt("Direkte Eigenschaften und Typzuordnungen. Längen folgen der Toleranz. Produktnamen werden nicht als Geometrie verglichen."));
        let names = self
            .models
            .iter()
            .flatten()
            .flat_map(|m| m.records.values())
            .flat_map(|r| r.attrs.keys())
            .chain(self.settings.properties.iter())
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        for name in names {
            let mut active = self.settings.properties.contains(&name);
            if ui.checkbox(&mut active, &name).changed() {
                if active && self.settings.properties.len() < 32 {
                    self.settings.properties.push(name)
                } else {
                    self.settings.properties.retain(|n| n != &name);
                }
            }
        }
        ui.separator();
        for (i, m) in self.models.iter().enumerate() {
            if let Some(m) = m {
                ui.label(bold(
                    format!(
                        "Quelle {} · {} Hinweise",
                        if i == 0 { "A" } else { "B" },
                        m.warnings.len()
                    ),
                    12.,
                ));
                for msg in &m.warnings {
                    ui.label(txt(msg).color(AMBER));
                }
            }
        }
    }
    fn reset(&mut self) {
        let Some((_, b)) = &self.base else { return };
        self.settings = b.references.clone();
        self.models = [None, None];
        self.demo = false;
        self.error.clear();
        self.hint.clear();
        self.tab = 0;
        self.refresh();
        if self.settings.sources[0].is_none() {
            self.own()
        }
    }
    pub(super) fn body(&mut self, ui: &mut Ui, size: Vec2, close: &mut bool, save: &mut bool) {
        let before = (
            self.settings.sources.clone(),
            self.settings.tolerance_mm,
            self.settings.properties.clone(),
        );
        ui.set_width(size.x);
        ui.spacing_mut().item_spacing = vec2(6., 5.);
        ui.horizontal(|ui| {
            ui.label(crate::bereich::titel(ui.ctx(), "IFC-Referenzen"));
            ui.label(txt(if self.demo {
                "Synthetisches Beispiel"
            } else {
                "Abgleich und Übernahme"
            }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Schließen").clicked() {
                    *close = true
                }
                if self.demo {
                    if ui.button("Zum Projekt").clicked() {
                        self.reset()
                    }
                } else if ui
                    .add_enabled(!self.pending(), Button::new("Beispiel"))
                    .clicked()
                {
                    if let Err(why) = self.sample() {
                        self.error = why;
                    }
                }
                ui.add(
                    DragValue::new(&mut self.settings.tolerance_mm)
                        .range(0.01..=500.)
                        .speed(0.05)
                        .suffix(" mm"),
                );
                ui.label(txt("Toleranz"));
            });
        });
        ui.separator();
        let body_height = size.y - 95.;
        let (r, _) = ui.allocate_exact_size(vec2(size.x, body_height), Sense::hover());
        let side = Rect::from_min_max(pos2(r.right() - if size.x < 740. { 292. } else { 334. }, r.top()), r.max);
        let area = Rect::from_min_max(r.min, pos2(side.left() - 16., r.bottom()));
        let mut opts = ui.new_child(UiBuilder::new().id_salt("einstellung").max_rect(side));
        opts.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.tab, 0, "Verorten");
            ui.selectable_value(&mut self.tab, 1, "Vergleich");
            ui.selectable_value(&mut self.tab, 2, "Prüfumfang");
            ui.selectable_value(&mut self.tab, 3, "Wand");
            ui.selectable_value(&mut self.tab, 4, "BCF");
            ui.selectable_value(&mut self.tab, 5, "IDS");
            ui.selectable_value(&mut self.tab, 6, "Bauteile"); // IFC-10
        });
        ScrollArea::vertical()
            .id_salt(("optionen", self.tab))
            .max_height(body_height - 54.)
            .show(&mut opts, |ui| {
                ui.spacing_mut().item_spacing = vec2(5., 5.);
                match self.tab {
                    0 => {
                        self.files(ui);
                        self.achsen_ui(ui); // BIM-33
                    }
                    1 => self.results(ui),
                    3 => self.transfer_ui(ui),
                    4 => self.bcf_ui(ui),
                    5 => self.ids_ui(ui),
                    6 => self.fach_ui(ui),
                    _ => self.props(ui),
                }
            });
        if before.0 != self.settings.sources
            || before.1 != self.settings.tolerance_mm
            || before.2 != self.settings.properties
        {
            self.refresh();
        }
        let mut left = ui.new_child(UiBuilder::new().id_salt("ansicht").max_rect(area));
        self.overview(&mut left);
        self.model_ui(&mut left, body_height - 37.);
        if self
            .transfer
            .as_ref()
            .is_some_and(|q| q.guid != self.selection || q.slot != self.slot || self.tab != 3)
        {
            self.transfer = None;
        }
        ui.separator();
        let warnings = self
            .models
            .iter()
            .flatten()
            .map(|m| m.warnings.len())
            .sum::<usize>();
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2(size.x - 315., 38.),
                Layout::top_down(Align::Min),
                |ui| {
                    if self.job.is_some() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(txt("Lokale Prüfung …"));
                            if ui.small_button("Abbrechen").clicked() {
                                self.job = None;
                            }
                        });
                    } else if self.discard {
                        ui.label(bold("Änderungen an den Referenzen verwerfen?", 13.).color(RED));
                    } else if !self.error.is_empty() {
                        ui.add(Label::new(bold(&self.error, 12.).color(RED)).truncate())
                            .on_hover_text(&self.error);
                    } else if let Some(q)=&self.transfer {
                        ui.label(bold(if q.keep{"Lokale Ausnahme vorgemerkt"}else{"Wand mit Öffnungen vorgemerkt"},13.).color(TEAL));
                        ui.label(txt("Die Übernahme ändert den Grundriss und ist als Gruppe rückgängig zu machen."));
                    } else if self.fachwahl.auftrag().is_some() {
                        ui.label(bold(format!("{} Bauteile vorgemerkt", self.fachwahl.wahl.len()), 13.).color(TEAL));
                        ui.label(txt("Alles zusammen ist ein Schritt und lässt sich zurücknehmen."));
                    } else if !self.hint.is_empty() {
                        ui.label(txt(&self.hint).color(AMBER));
                    } else if warnings > 0 {
                        ui.label(
                            bold(format!("{warnings} Hinweise unter Prüfumfang"), 13.).color(AMBER),
                        );
                    } else if self.demo {
                        ui.label(
                            bold(
                                "Zwei Ursprünge · m und mm · unabhängiger Kontrollpunkt",
                                12.5,
                            )
                            .color(TEAL),
                        );
                    } else {
                        ui.label(txt(
                            "Dateien bleiben lokal. Das Projekt speichert Verweise und Prüfdaten.",
                        ));
                    }
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.discard {
                    if button(ui, 139., "Verwerfen", true).clicked() {
                        *close = true;
                    }
                    if button(ui, 141., "Weiter prüfen", false).clicked() {
                        self.discard = false;
                    }
                } else {
                    if ui
                        .add_enabled_ui(self.pending() && self.job.is_none()&&!self.issue.pending(), |ui| {
                            button(ui, 156., if self.transfer.is_some(){"Gruppe bestätigen"}else{"Übernehmen"}, true)
                        })
                        .inner
                        .clicked()
                    {
                        *save = true;
                    }
                    if button(
                        ui,
                        116.,
                        if self.pending() {
                            "Verwerfen"
                        } else {
                            "Fertig"
                        },
                        false,
                    )
                    .clicked()
                    {
                        *close = true;
                    }
                }
            });
        });
    }
}
