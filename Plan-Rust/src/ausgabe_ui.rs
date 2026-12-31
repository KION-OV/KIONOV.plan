//! Ausgabe im Zeichenprogramm. Voransicht, Freigabe und Schreiben bleiben getrennt.
use crate::{
    app::*,
    ausgabe::{self, Meta, LANG, SCALES, SIZES},
    ausgabe_ki::BRIEF,
    bedienung::key,
    detail_ui::button,
    ifc_check,
    ifc_schema::{bericht, inhalt::auslassungen, Schema},
    mengen, planblatt, prueflauf,
    symbol::icon,
};
use eframe::egui::*;
use std::collections::BTreeSet;

fn field(ui: &mut Ui, title: &str, text: &mut String, width: f32, len: usize) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 4.;
        ui.label(txt(title));
        ui.add_sized(
            vec2(width, 27.),
            TextEdit::singleline(text)
                .char_limit(len)
                .font(sem(13.))
                .text_color(INK)
                .margin(Margin::symmetric(7, 5)),
        );
    });
}
fn choices(ui: &mut Ui, label: &str, values: &[&str], ix: &mut usize) {
    ui.label(txt(label));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        let w = (ui.available_width() + 4.) / values.len() as f32 - 4.;
        for (i, s) in values.iter().enumerate() {
            let active = i == *ix;
            if ui
                .add_sized(
                    [w, 30.],
                    Button::new(bold(*s, 13.).color(if active { TEAL } else { INK }))
                        .fill(if active { SOFT } else { PAPER })
                        .stroke(Stroke::new(1f32, if active { TEAL } else { EDGE }))
                        .corner_radius(9),
                )
                .clicked()
            {
                *ix = i
            }
        }
    });
}
fn metrics(ui: &mut Ui, stats: [(String, String); 3]) {
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
        for (i, (t, v)) in stats.into_iter().enumerate() {
            ui.allocate_ui_with_layout(vec2(w, 49.), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                ui.add(Label::new(txt(&t)).truncate()).on_hover_text(t);
                ui.label(bold(v, 19.).color(if i == 0 { TEAL } else { INK }));
            });
        }
    });
}
fn rows(ui: &mut Ui, id: usize, t: &mengen::Table, search: &str) {
    let filter = search.trim().to_lowercase();
    let data = t
        .rows
        .iter()
        .filter(|row| filter.is_empty() || row.iter().any(|s| s.to_lowercase().contains(&filter)))
        .collect::<Vec<_>>();
    let n = t.columns.len();
    let mut widths = vec![0.; n];
    for (j, head) in t.columns.iter().enumerate() {
        let chars = data
            .iter()
            .map(|r| r[j].chars().count())
            .max()
            .unwrap_or(0)
            .max(head.chars().count() + 1);
        widths[j] = (chars as f32 * 7.5 + 17.).clamp(72., 214.);
    }
    let extra = ((ui.available_width() - 15. - widths.iter().sum::<f32>()) / n as f32).max(0.);
    for w in &mut widths {
        *w += extra;
    }
    let width = widths.iter().sum::<f32>();
    ScrollArea::both()
        .id_salt(("listen", id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            let draw = |ui: &mut Ui, cols: &[String], index: usize| {
                let (r, _) = ui.allocate_exact_size(vec2(width, 32.), Sense::hover());
                if !ui.is_rect_visible(r) {
                    return;
                }
                let hover = ui.rect_contains_pointer(r);
                let bg = if index == 0 {
                    NAVY
                } else if hover {
                    SOFT
                } else if index % 2 == 1 {
                    WHITE
                } else {
                    PAPER
                };
                ui.painter().rect_filled(r, 0, bg);
                let mut x = r.left();
                for (j, (s, &w)) in cols.iter().zip(&widths).enumerate() {
                    let cell = Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height()));
                    let ink = if index == 0 {
                        WHITE
                    } else if j == 1 {
                        TEAL
                    } else {
                        INK
                    };
                    let font = if index == 0 || j == 1 {
                        sem(12.)
                    } else {
                        FontId::proportional(13.)
                    };
                    let numeric = index != 0
                        && j >= 2
                        && s.chars()
                            .next()
                            .is_some_and(|c| c.is_ascii_digit() || c == '-');
                    let (p, a) = if numeric {
                        (cell.right_center() - vec2(10., 0.), Align2::RIGHT_CENTER)
                    } else {
                        (cell.left_center() + vec2(10., 0.), Align2::LEFT_CENTER)
                    };
                    let bounds = ui
                        .painter()
                        .with_clip_rect(cell.shrink(4.).intersect(ui.clip_rect()))
                        .text(p, a, s, font, ink);
                    if bounds.width() > w - 14. {
                        ui.interact(cell, ui.id().with((index, j)), Sense::hover())
                            .on_hover_text(s);
                    }
                    x += w;
                }
            };
            draw(ui, &t.columns, 0);
            if data.is_empty() {
                ui.add_space(16.);
                ui.label(txt("Keine passenden Einträge."));
            }
            for (i, r) in data.iter().enumerate() {
                draw(ui, r, i + 1)
            }
        });
}
impl Plan {
    pub(crate) fn export_ready(&self) -> Result<(), String> {
        if self.out.preview.is_some() || self.out.job.is_some() {
            return Err("Bitte zuerst den Entwurf übernehmen oder verwerfen.".into());
        }
        self.book.meta.validate()
    }
    fn save_output(&mut self, what: usize) -> Result<(), String> {
        self.export_ready()?;
        let m = &self.book.meta;
        let (tag, ext, data) = match what {
            0 => (
                self.book.level_name(self.book.index()),
                "pdf",
                planblatt::pdf(&self.doc, &self.book, m)?,
            ),
            1..=3 => {
                let u = &self.out.haeuser.umfang; // BIM-40
                let ts = crate::hausgruppe::mengen::tabellen(&self.doc, &self.book, m, u);
                (
                    ["Rooms", "Quantities", "Openings"][what - 1].to_owned() + &u.dateizusatz(&self.book),
                    "csv",
                    mengen::csv(&ts[what - 1], m).into_bytes(),
                )
            }
            4 => (
                "Pruefung".into(),
                "txt",
                prueflauf::protokoll(&self.doc, &self.book, m).into_bytes(),
            ),
            5 => (
                "Modell".into(),
                "ifc",
                ifc_check::checked(&self.doc, &self.book, m)?.0.into_bytes(),
            ),
            // IFC-09: IFC4.3 und der Begleitbericht zu beiden Schemata.
            8 => (
                "Modell-IFC43".into(),
                "ifc",
                ifc_check::checked_schema(&self.doc, &self.book, m, Schema::Ifc4x3)?
                    .0
                    .into_bytes(),
            ),
            9 => (
                "IFC-Bericht".into(),
                "md",
                bericht::export(&self.doc, &self.book, m).into_bytes(),
            ),
            7 => {
                let u = &self.out.haeuser.umfang; // BIM-40
                let t = crate::hausgruppe::mengen::materialien(&self.doc, &self.book, m, u).0;
                ("Layers".to_owned() + &u.dateizusatz(&self.book), "csv", mengen::csv(&t, m).into_bytes())
            }
            // BIM-40: ein einzelnes Haus als IFC4.
            10 => {
                let u = &self.out.haeuser.umfang;
                let crate::hausgruppe::mengen::Umfang::Haus(k) = u else {
                    return Err("Zuerst ein Haus wählen.".into());
                };
                let ifc = crate::ifc::write_house(&self.doc, &self.book, m, Schema::Ifc4, k)?;
                ("Modell".to_owned() + &u.dateizusatz(&self.book), "ifc", ifc.into_bytes())
            }
            _ => (
                "Alle".into(),
                "pdf",
                planblatt::pdf_all(&self.doc, &self.book, m)?,
            ),
        };
        let Some(p) = rfd::FileDialog::new()
            .add_filter(ext.to_uppercase(), &[ext])
            .set_file_name(format!("{}-{tag}.{ext}", m.stem()))
            .save_file()
        else {
            return Ok(());
        };
        crate::dateien::publish(&p, &data, |_| Ok(()))?;
        self.note(format!("Gespeichert   {}", p.display()), false);
        Ok(())
    }
    fn save_button(&mut self, ui: &mut Ui, w: f32, title: &str, what: usize) {
        let enabled = self.export_ready().is_ok();
        if ui
            .add_enabled_ui(enabled, |ui| button(ui, w, title, false))
            .inner
            .on_disabled_hover_text("Zuerst den Planstand prüfen und übernehmen.")
            .clicked()
        {
            if let Err(e) = self.save_output(what) {
                self.note(e, true)
            }
        }
    }
    fn load_reference(&mut self) -> Result<(), String> {
        use std::io::Read;
        let Some(p) = rfd::FileDialog::new()
            .add_filter("IFC-STEP", &["ifc"])
            .pick_file()
        else {
            return Ok(());
        };
        let f = std::fs::File::open(&p).map_err(|e| e.to_string())?;
        if f.metadata().map_err(|e| e.to_string())?.len() > 64 * 1024 * 1024 {
            return Err("Referenzen sind bis 64 MiB möglich.".into());
        }
        let mut bytes = Vec::new();
        f.take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let other = ifc_check::read(&bytes)?;
        self.ifc_view.load(bytes);
        self.ifc_space = true;
        self.out.other = Some((
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
            other,
        ));
        Ok(())
    }
    /// IFC-09 · Modellinhalte, die der Export vereinfacht oder auslässt.
    fn ifc_omissions(&mut self, ui: &mut Ui) {
        CollapsingHeader::new(bold("Nicht vollständig übertragen", 13.))
            .id_salt("ifc-auslassungen")
            .default_open(false)
            .show(ui, |ui| {
                for s in Schema::ALLE {
                    let liste = auslassungen(&self.doc, &self.book, s);
                    ui.label(bold(format!("{} · {}", s.titel(), liste.len()), 13.));
                    if liste.is_empty() {
                        ui.label(txt("Keine bekannte Auslassung."));
                    }
                    for a in liste {
                        ui.label(txt(a.text()).color(SUB));
                    }
                }
                self.save_button(ui, 131., "Bericht speichern", 9);
            });
    }
    fn show_ifc(&mut self, ui: &mut Ui, m: &Meta) {
        ui.horizontal(|ui| {
            ui.label(bold("IFC-Abgleich", 19.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.save_button(ui, 121., "IFC4 speichern", 5);
                self.save_button(ui, 131., "IFC4.3 speichern", 8);
                if button(ui, 144., "Referenz öffnen …", true).clicked() {
                    if let Err(e) = self.load_reference() {
                        self.note(e, true)
                    }
                }
                if self.out.other.is_some() && button(ui, 88., "Entfernen", false).clicked() {
                    self.out.other = None;
                    self.ifc_view = Default::default();
                    self.ifc_space = false;
                }
            })
        });
        if self.out.other.is_some() {
            ui.horizontal(|ui| {
                if key(ui, 122., 30., "", "3D-Referenz", self.ifc_space, false).clicked() {
                    self.ifc_space = true;
                }
                if key(ui, 118., 30., "", "ID-Vergleich", !self.ifc_space, false).clicked() {
                    self.ifc_space = false;
                }
                ui.add(Label::new(txt(&self.out.other.as_ref().unwrap().0)).truncate());
            });
            if self.ifc_space {
                self.reference_ui(ui);
                return;
            }
        } else if ui.link("Aktuelles Modell als IFC-Referenz laden").clicked() {
            match ifc_check::checked(&self.doc, &self.book, &self.book.meta) {
                Ok((s, inv)) => {
                    self.out.other = Some(("Aktuelles Modell · Momentaufnahme".into(), inv));
                    self.ifc_view.load(s.into_bytes());
                    self.ifc_space = true;
                }
                Err(s) => self.note(s, true),
            }
        }
        // BIM-40: getrennte Ausgabe je Haus.
        if self.hausauswahl(ui) {
            self.save_button(ui, 190., "Gewähltes Haus als IFC4", 10);
        }
        self.ifc_omissions(ui);
        ui.label(txt("Verglichen werden Objektkennungen und Stückzahlen. Geometrie und Eigenschaften können trotz gleicher ID abweichen."));
        ui.add_space(12.);
        if !self
            .out
            .local
            .as_ref()
            .is_some_and(|(d, b, meta, _)| d == &self.doc && b == &self.book && meta == m)
        {
            let test = ifc_check::checked(&self.doc, &self.book, m).map(|p| p.1);
            self.out.local = Some((self.doc.clone(), self.book.clone(), m.clone(), test));
        }
        let current = match &self.out.local.as_ref().unwrap().3 {
            Ok(v) => v,
            Err(s) => {
                ui.label(txt(s).color(RED));
                return;
            }
        };
        let other = self.out.other.as_ref();
        if let Some((filename, v)) = other {
            let (a, b, c) = ifc_check::compare(current, v);
            metrics(
                ui,
                [
                    ("Gleiche ID und Klasse".into(), a.to_string()),
                    ("Nur im Modell".into(), b.to_string()),
                    ("Nur in Referenz".into(), c.to_string()),
                ],
            );
            let conflict = ifc_check::conflicts(current, v);
            if conflict > 0 {
                ui.label(bold(format!("{conflict} Kennungen mit anderer IFC-Klasse. Diese Produkte sind auf beiden Seiten als abweichend gezählt."),13.).color(RED));
            }
            ui.label(bold(
                format!("{filename}   ·   {}   ·   {} STEP-Einträge", v.schema, v.n),
                13.,
            ));
            for msg in &v.warnings {
                ui.label(txt(msg).color(RED));
            }
        } else {
            metrics(
                ui,
                [
                    ("Schema".into(), current.schema.clone()),
                    (
                        "Produkte mit GlobalId".into(),
                        current.objects.len().to_string(),
                    ),
                    ("STEP-Einträge".into(), current.n.to_string()),
                ],
            );
            ui.label(txt("Eine lokale IFC-Datei bis 64 MiB als Referenz wählen. Das Modell bleibt unverändert."));
        }
        ui.add_space(10.);
        let mut keys = current.kinds.keys().collect::<BTreeSet<_>>();
        let mut t = mengen::Table {
            columns: vec!["IFC-Klasse".into(), "Modell".into()],
            ..Default::default()
        };
        if let Some((_, v)) = other {
            keys.extend(v.kinds.keys());
            t.columns.extend(["Referenz".into(), "Differenz".into()]);
        }
        for k in keys {
            let a = *current.kinds.get(k).unwrap_or(&0);
            let mut row = vec![k.clone(), a.to_string()];
            if let Some((_, v)) = other {
                let b = *v.kinds.get(k).unwrap_or(&0);
                row.extend([b.to_string(), format!("{:+}", a as isize - b as isize)])
            }
            t.rows.push(row)
        }
        rows(ui, 5, &t, "");
    }
    fn output_panel(&mut self, ui: &mut Ui) {
        let mut m = self.out.current(&self.book);
        let width = ui.available_width();
        let delta = width - 9.;
        ui.spacing_mut().item_spacing = vec2(9., 6.);
        ui.horizontal(|ui| {
            ui.label(bold("Planstand", 19.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    bold(
                        if self.out.suggested.is_some() {
                            "KI-Vorschlag"
                        } else if m != self.book.meta {
                            "Vorschau"
                        } else {
                            "Entwurf"
                        },
                        12.,
                    )
                    .color(TEAL),
                );
            });
        });
        ui.add_space(3.);
        field(ui, "Projekt", &mut m.project, width, 54);
        ui.horizontal(|ui| {
            field(ui, "Plannummer", &mut m.code, delta * 0.68, 18);
            field(ui, "Index", &mut m.revision, delta * 0.32, 7)
        });
        ui.horizontal(|ui| {
            field(ui, "Bearbeitung", &mut m.author, delta * 0.54, 24);
            field(ui, "Datum", &mut m.date, delta * 0.46, 10)
        });
        ui.add_space(2.);
        choices(ui, "Sprache für Plan und Listen", &LANG, &mut m.lang);
        choices(ui, "Blattformat   ·   Querformat", &SIZES, &mut m.format);
        let mut ix = SCALES.iter().position(|v| *v == m.scale).unwrap_or(1);
        choices(ui, "Maßstab", &["1:20", "1:50", "1:100", "1:200"], &mut ix);
        m.scale = SCALES[ix];
        if self.out.tab == 4 {
            ui.add_space(6.);
            ui.separator();
            ui.label(bold("Projektziele", 15.));
            for (s, val) in [
                ("Türrohöffnung", &mut m.door_mm),
                ("Brüstung", &mut m.sill_mm),
            ] {
                ui.horizontal(|ui| {
                    ui.label(txt(s));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.book.office.edit_length(ui, val);
                    });
                });
            }
            ui.label(txt(
                "Eigene Mindestwerte. Mit 0 wird das jeweilige Ziel ausgeschaltet.",
            ));
        }
        if self.out.tab == 5 {
            ui.separator();
            ui.label(bold("Projektkennung", 14.));
            ui.label(txt(&m.uid));
            if ui.button("Objektkennungen · Format 1").clicked() {
                self.identity_open = true;
            }
            if ui
                .button("Eigene IFC-Kennungen erzeugen")
                .on_hover_text(
                    "Für ein unabhängiges Projekt. Dadurch ändern sich sämtliche IFC-Kennungen.",
                )
                .clicked()
            {
                m.uid = ausgabe::uid();
            }
            ui.label(txt(
                "Nur für ein neues Projekt ändern. Bei Folgeausgaben dieselbe Kennung behalten.",
            ));
        }
        ui.add_space(5.);
        ui.separator();
        ui.add_space(2.);
        let changed = m != self.book.meta;
        if self.out.current(&self.book) != m {
            self.out.error.clear();
        }
        if changed || self.out.suggested.is_some() {
            self.out.preview = Some(m.clone());
            ui.label(bold(
                if self.out.suggested.is_some() {
                    "Vorschlag prüfen"
                } else {
                    "Änderungen prüfen"
                },
                15.,
            ));
            if let Some(s) = &self.out.suggested {
                ui.label(txt(&self.out.brief));
                if m != *s {
                    ui.label(bold("Von Hand korrigiert", 12.).color(TEAL));
                    for line in s.changes(&m) {
                        ui.label(txt(line));
                    }
                }
            }
            for line in self.book.meta.changes(&m) {
                ui.label(bold(line, 13.).color(TEAL));
            }
            if !changed {
                ui.label(txt("Der aktuelle Planstand bleibt unverändert."));
            }
            let valid = m.validate();
            if let Err(e) = &valid {
                ui.label(txt(e).color(RED));
            }
            let stale = self.out.stale(&self.doc, &self.book);
            if stale {
                ui.label(
                    txt("Der Modellstand hat sich geändert. Bitte verwerfen und neu vorbereiten.")
                        .color(RED),
                );
            }
            ui.horizontal(|ui| {
                if button(ui, delta * 0.42, "Verwerfen", false).clicked() {
                    self.out.discard();
                }
                if ui
                    .add_enabled_ui(
                        changed && !stale && valid.is_ok() && self.out.job.is_none(),
                        |ui| button(ui, delta * 0.58, "Übernehmen", true),
                    )
                    .inner
                    .clicked()
                {
                    match self
                        .checked_release(ui.ctx(), crate::aufnahme::dialog::ReleaseAction::Approve)
                    {
                        Ok(Some(note)) => self.note(note, false),
                        Ok(None) => self.out.error.clear(),
                        Err(s) => self.out.error = s,
                    }
                }
            });
        } else {
            self.out.preview = None;
            ui.label(bold("Ausgabepaket", 15.));
            let floors = self.book.house.as_ref().map_or(1, |h| h.levels.len());
            ui.label(txt(format!(
                "{floors} PDF-Blatt{}   ·   IFC4-Modell",
                if floors == 1 { "" } else { "er" }
            )));
            ui.label(txt("3 CSV-Listen   ·   Prüfprotokoll   ·   Manifest"));
            if !self.out.last_folder.is_empty() {
                ui.label(
                    txt(format!("Zuletzt gespeichert in {}", self.out.last_folder)).color(TEAL),
                );
            }
        }
        if !self.out.error.is_empty() {
            ui.label(txt(&self.out.error).color(RED));
        }
        if !self.book.releases.is_empty() {
            ui.separator();
            ui.collapsing(
                format!("Übernommene Änderungen ({})", self.book.releases.len()),
                |ui| {
                    for change in self.book.releases.iter().rev() {
                        ui.label(bold(
                            format!(
                                "{}   ·   Index {}",
                                change.result.code, change.result.revision
                            ),
                            13.,
                        ));
                        if let Some(s) = &change.suggested {
                            ui.label(txt(&change.request));
                            ui.label(txt(format!(
                                "KI   ·   {}   {}   {}   1:{}",
                                s.revision, LANG[s.lang], SIZES[s.format], s.scale
                            )));
                        }
                        for d in change.prior.changes(&change.result) {
                            ui.label(txt(d));
                        }
                        ui.separator();
                    }
                },
            );
        }
    }
    fn output_bar(&mut self, c: &Context) {
        TopBottomPanel::bottom("output_agent")
            .exact_height(65.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(19, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(24., 30.), Sense::hover());
                    icon(ui.painter(), r.center(), "ai", TEAL);
                    ui.label(bold("Lokale KI", 14.).color(TEAL));
                    ui.add_space(9.);
                    if let Some(task) = &self.out.job {
                        ui.spinner();
                        ui.label(bold(
                            format!(
                                "Planstand wird vorbereitet   ·   {} s",
                                task.when.elapsed().as_secs()
                            ),
                            14.,
                        ));
                        ui.label(txt("Du kannst weiterzeichnen."));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(ui, 110., "Abbrechen", false).clicked() {
                                self.cancel_output()
                            }
                        });
                    } else if self.out.suggested.is_some() {
                        ui.label(bold("Planblätter vorbereitet", 14.));
                        ui.label(txt(
                            "Änderungen rechts prüfen. Bisher wurde keine Datei geschrieben.",
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(ui, 147., "Vorschlag verwerfen", false).clicked() {
                                self.out.discard();
                            }
                        });
                    } else {
                        let listening = self.dictation.is_some();
                        let width = (ui.available_width() - 355.).max(230.);
                        let r = ui.add_sized(
                            vec2(width, 36.),
                            TextEdit::singleline(&mut self.out.text)
                                .hint_text("Index, Sprache, Papier und Maßstab …")
                                .char_limit(640)
                                .font(FontId::proportional(14.))
                                .margin(Margin::symmetric(12, 9)),
                        );
                        let go = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if ui
                            .add_enabled_ui(!listening, |ui| {
                                button(
                                    ui,
                                    77.,
                                    if listening { "Hört zu …" } else { "Diktat" },
                                    false,
                                )
                            })
                            .inner
                            .clicked()
                        {
                            self.out.voice = true;
                            self.out.text.clear();
                            self.dictate(c)
                        }
                        if button(ui, 78., "Beispiel", false).clicked() {
                            self.out.text = BRIEF.into();
                        }
                        if ui
                            .add_enabled_ui(!listening, |ui| {
                                button(ui, 171., "Ausgabe vorbereiten", true)
                            })
                            .inner
                            .clicked()
                            || go && !listening
                        {
                            if let Err(s) = self.start_output(c) {
                                self.out.error = s
                            }
                        }
                    }
                });
            });
    }
    fn sheet(&mut self, ui: &mut Ui, m: &Meta) {
        ui.horizontal(|ui| {
            if self.book.house.is_some() {
                self.level_picker(ui);
            } else {
                ui.label(bold("Grundriss", 14.));
            }
            ui.add_space(6.);
            for (s, v) in [("minus", 0.8), ("fit", 0.), ("plus", 1.25)] {
                if key(ui, 30., 30., s, "", false, false)
                    .on_hover_text(match s {
                        "minus" => "Verkleinern",
                        "plus" => "Vergrößern",
                        _ => "Einpassen",
                    })
                    .clicked()
                {
                    self.out.zoom = (self.out.zoom * v).clamp(1., 4.);
                }
            }
            ui.label(txt(format!("{:.0} %", self.out.zoom * 100.)));
            if ui.button("Planbuch …").clicked() {
                self.open_sheets();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.save_button(ui, 139., "PDF alle Geschosse", 6);
                self.save_button(ui, 111., "PDF Einzelblatt", 0);
            });
        });
        ui.add_space(10.);
        if let Err(msg) = planblatt::fits(&self.doc, &self.book, m) {
            ui.add_space(36.);
            ui.vertical_centered(|ui| {
                ui.label(bold("Blatt prüfen", 19.));
                ui.label(txt(msg).color(RED));
                for s in SCALES {
                    let mut fit = m.clone();
                    fit.scale = s;
                    if planblatt::fits(&self.doc, &self.book, &fit).is_ok() {
                        if button(ui, 190., &format!("Mit 1:{s} einpassen"), true).clicked() {
                            self.out.preview = Some(fit);
                        }
                        break;
                    }
                }
            });
            return;
        }
        let size = ui.available_size();
        let zoom = self.out.zoom;
        ScrollArea::both()
            .id_salt("paper_zoom")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(size * zoom, Sense::hover());
                let _ = planblatt::paint(ui.painter(), r.shrink(4.), &self.doc, &self.book, m);
            });
    }
    fn output_checks(&mut self, ui: &mut Ui, m: &Meta, list: &[prueflauf::Issue]) {
        ui.horizontal(|ui| {
            ui.label(bold("Prüfliste", 20.));
            ui.label(txt(format!("{} Hinweise", list.len())));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.save_button(ui, 156., "Protokoll speichern", 4)
            });
        });
        ui.add_space(5.);
        let goal = |n: u32| {
            if n == 0 {
                "aus".to_string()
            } else {
                format!("≥ {n} mm")
            }
        };
        ui.label(
            bold(
                format!(
                    "Türrohöffnung   {}         Brüstung   {}",
                    goal(m.door_mm),
                    goal(m.sill_mm)
                ),
                14.,
            )
            .color(TEAL),
        );
        ui.label(txt(
            "Es gelten die Projektziele rechts. Die Prüfung deckt keine Bauvorschriften ab.",
        ));
        self.stromlauf_melden(ui); // ELT-09
        ui.add_space(9.);
        if list.is_empty() {
            ui.label(bold(
                if m.door_mm == 0 && m.sill_mm == 0 {
                    "Beide Prüfungen sind ausgeschaltet."
                } else {
                    "Keine Unterschreitungen gefunden."
                },
                14.,
            ));
            return;
        }
        ScrollArea::vertical().id_salt("issues").show(ui, |ui| {
            for i in list {
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(13)
                    .stroke(Stroke::new(1f32, EDGE))
                    .corner_radius(9)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(bold(self.book.level_name(i.ix), 13.).color(TEAL));
                            ui.label(bold(&i.title, 15.));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add_enabled_ui(self.export_ready().is_ok(), |ui| {
                                        button(ui, 104., "Anpassen …", true)
                                    })
                                    .inner
                                    .on_disabled_hover_text(
                                        "Zuerst den Planstand rechts übernehmen oder verwerfen.",
                                    )
                                    .clicked()
                                {
                                    let door = find(self.book.plan(&self.doc, i.id), i.id)
                                        .is_some_and(|it| it.kind == crate::kern::Kind::Door);
                                    self.out.fix =
                                        Some((i.clone(), if door { m.door_mm } else { m.sill_mm }));
                                }
                                if button(ui, 116., "Im Plan zeigen", false).clicked() {
                                    self.tool(Tool::Select);
                                    if self.book.house.is_some() {
                                        self.switch_floor(i.ix);
                                    }
                                    self.select(Some(i.id));
                                    self.fit = true;
                                }
                                ui.label(txt(format!("Ziel   {}", i.target)));
                                ui.label(bold(&i.actual, 14.).color(RED));
                            });
                        });
                        ui.label(txt(&i.why));
                    });
                ui.add_space(3.);
            }
        });
    }
    fn output_list(&mut self, ui: &mut Ui, m: &Meta) {
        let tab = self.out.tab;
        // BIM-40: ein Haus oder alle, neu gerechnet nur nach Änderungen.
        self.hausauswahl(ui);
        let revision = [self.revision.epoch(), self.revision.current()];
        let (table, stats) = self.out.haeuser.lesen(revision, &self.doc, &self.book, m, tab);
        let t = &table;
        ui.horizontal(|ui| {
            ui.label(bold(&t.title, 19.));
            ui.label(txt(format!("{} Zeilen", t.rows.len())));
            if tab == 1 && button(ui, 108., "Raumbuch", false).clicked() {
                self.open_rooms();
            }
            // PLN-08
            if matches!(tab, 1 | 3) && button(ui, 150., "Je Bauzustand", false).clicked() {
                self.listen_oeffnen();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.save_button(ui, 136., "CSV vollständig", if tab == 6 { 7 } else { tab });
                ui.add_sized(
                    vec2(165., 29.),
                    TextEdit::singleline(&mut self.out.filter)
                        .hint_text("Zeilen filtern …")
                        .margin(Margin::symmetric(8, 5)),
                );
            });
        });
        ui.add_space(12.);
        metrics(ui, stats);
        ui.label(txt(&t.info));
        ui.add_space(9.);
        rows(ui, tab, t, &self.out.filter)
    }
    fn package_dialog(&mut self, c: &Context, count: usize) {
        let mut save = false;
        let response=Modal::new(Id::new("ausgabepaket")).show(c,|ui|{
            ui.set_width(427.);
            ui.label(bold("Ausgabepaket speichern",20.));ui.add_space(6.);
            let m=&self.book.meta;
            ui.label(bold(format!("{}    ·    {}    ·    Index {}",m.project,m.code,m.revision),15.).color(TEAL));
            ui.label(txt(format!("{}   ·   {}   ·   1:{}   ·   {}   ·   {}",LANG[m.lang],SIZES[m.format],m.scale,m.date,m.author)));
            ui.separator();
            let haeuser=self.book.hausgruppe.haeuser.len(); // BIM-40
            ui.label(bold(if haeuser==0{"7 Dateien in einem neuen Ordner"}else{"Dateien in einem neuen Ordner"},14.));
            if haeuser>0{ui.label(format!("Modell und Listen gemeinsam und für jedes der {haeuser} Häuser, dazu die Haustrennwände"));}
            ui.label("PDF mit allen Geschossen und IFC4-Modell");
            ui.label("Raum-, Mengen- und Öffnungsliste als CSV");
            ui.label("Deutsches Prüfprotokoll und Manifest als JSON");
            ui.add_space(6.);
            ui.label(txt(format!("{count} Hinweise zu den Projektzielen. Nur übernommene Änderungen werden ausgegeben. Die Pläne sind als Entwurf gekennzeichnet.")));
            ui.add_space(8.);
            ui.horizontal(|ui|{
                if button(ui,145.,"Abbrechen",false).clicked(){self.out.package_open=false;}
                if button(ui,266.,"Speicherort wählen …",true).clicked(){save=true;}
            });
        });
        if response.should_close() || save {
            self.out.package_open = false;
        }
        if save {
            let Some(folder) = rfd::FileDialog::new()
                .set_title("Zielordner für das neue Ausgabepaket")
                .pick_folder()
            else {
                return;
            };
            let result = self.export_ready().and_then(|_| {
                self.checked_release(c, crate::aufnahme::dialog::ReleaseAction::Package(folder))
            });
            match result {
                Ok(Some(note)) => self.note(note, false),
                Ok(None) => self.out.error.clear(),
                Err(s) => self.note(s, true),
            }
        }
    }
    pub fn output_ui(&mut self, c: &Context) {
        let m = self.out.current(&self.book);
        let issues = prueflauf::issues(&self.doc, &self.book, &m);
        TopBottomPanel::top("output_tabs")
            .exact_height(50.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(15, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    for (i, (t, w)) in [
                        ("Planblatt", 90.),
                        ("Räume", 73.),
                        ("Mengen", 84.),
                        ("Öffnungen", 99.),
                        (&*format!("Prüfliste   {}", issues.len()), 113.),
                        ("IFC-Abgleich", 119.),
                        ("Schichten", 92.),
                    ]
                    .iter()
                    .enumerate()
                    {
                        if key(ui, *w, 33., "", t, self.out.tab == i, false).clicked() {
                            self.out.tab = i;
                            self.out.filter.clear();
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(self.export_ready().is_ok(), |ui| {
                                button(ui, 163., "Paket speichern …", true)
                            })
                            .inner
                            .on_disabled_hover_text(
                                "Zuerst die Änderungen übernehmen oder verwerfen.",
                            )
                            .clicked()
                        {
                            self.out.package_open = true;
                        }
                        if ui.available_width() > 163. {
                            ui.label(txt(format!(
                                "{}   /   {}   ·   {}",
                                m.code, m.revision, LANG[m.lang]
                            )));
                        }
                    });
                });
            });
        self.output_bar(c);
        SidePanel::right("output_data")
            .resizable(false)
            .exact_width(if c.screen_rect().width() < 1200. {
                303.
            } else {
                333.
            })
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(17, 15))
                    .stroke(Stroke::new(1f32, EDGE)),
            )
            .show(c, |ui| {
                ScrollArea::vertical()
                    .id_salt("output_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width() - 6.);
                        self.output_panel(ui)
                    });
            });
        let m = self.out.current(&self.book);
        let paper = self.out.tab == 0;
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(if paper {
                        Color32::from_rgb(227, 234, 240)
                    } else {
                        PAPER
                    })
                    .inner_margin(Margin::symmetric(19, 14)),
            )
            .show(c, |ui| {
                self.area = ui.max_rect();
                match self.out.tab {
                    0 => self.sheet(ui, &m),
                    4 => self.output_checks(ui, &m, &issues),
                    5 => self.show_ifc(ui, &m),
                    _ => self.output_list(ui, &m),
                }
            });
        if self.out.package_open {
            self.package_dialog(c, issues.len());
        }
        if self.out.fix.is_some() {
            self.opening_dialog(c);
        }
    }
}
