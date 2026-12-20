//! Ausgleich und Maßstab bleiben zwei getrennt korrigierbare Schritte.
use super::*;
use crate::aufmass::bildmass::{Purpose, Reading, ResultSet};
use aufmasskern::raumlage::Solution;

#[derive(Default)]
pub(super) struct Station {
    pub form: Reading,
    pub results: ResultSet,
    pub change: Option<usize>,
    stages: Option<Vec<super::super::spur::Stage>>,
    errors: Vec<(u32, usize, f64, f64)>,
}
fn de(x: f64, d: usize) -> String {
    format!("{x:.d$}").replace('.', ",")
}
fn diff(x: f64) -> String {
    format!("{x:+.1}").replace('.', ",")
}
fn number<'a>(x: &'a mut f64, lo: f64, hi: f64) -> egui::DragValue<'a> {
    egui::DragValue::new(x)
        .range(lo..=hi)
        .speed(0.5)
        .max_decimals(3)
        .custom_formatter(|n, _| {
            format!("{n:.3}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ",")
        })
        .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok())
}
impl Station {
    pub(super) fn comparison(&self, ui: &mut Ui) {
        let Some(stages) = self.stages.as_ref() else {
            return;
        };
        if stages.is_empty() {
            return;
        }
        ui.add_space(3.);
        egui::Grid::new("kontrollvergleich").num_columns(4).spacing(vec2(9.,4.)).show(ui,|ui|{
            for title in ["Stand","RMS px","Im Ziel","P95 mm"]{ui.label(txt(title).size(12.).color(SUB));}ui.end_row();
            let mut last=None::<(usize,Option<f64>)>;
            for stage in stages{
                ui.label(bold(stage.title,13.));
                ui.label(txt(de(stage.rms,3)).size(13.));
                if let Ok(v)=&stage.results{
                    let n=v.within;
                    let mark=if v.controls==0||v.scale.is_none(){SUB}else if n<v.controls{RED}else{TEAL};
                    ui.label(bold(if v.scale.is_some()&&v.controls>0{format!("{n}/{}",v.controls)}else{"–".into()},13.).color(mark));
                    let rise=last.is_some_and(|(m,p)|n<m||p.zip(stage.p95).is_some_and(|(a,b)|b>a+0.01));
                    let val=stage.p95.map(|e|de(e,1)).unwrap_or_else(||"–".into());
                    ui.label(bold(val,13.).color(if rise{RED}else{INK})).on_hover_text("Absolute Streckenfehler der Kontrollmaße. P95 bezeichnet den Wert, den mindestens 95 % der Fehler nicht überschreiten.");
                    last=Some((n,stage.p95));
                }else if let Err(e)=&stage.results{
                    ui.label(txt("offen").color(RED).size(13.)).on_hover_text(e);
                    ui.label("–");
                    last=None
                }
                ui.end_row();
            }
        });
        if let [.., a, b] = stages.as_slice() {
            if a.results
                .as_ref()
                .ok()
                .zip(b.results.as_ref().ok())
                .is_some_and(|(a, b)| a.within > b.within)
                || a.p95.zip(b.p95).is_some_and(|(a, b)| b > a + 0.01)
            {
                ui.label(txt("Die Maßkontrolle hat sich verschlechtert. Letzten Schritt prüfen oder lösen.").size(13.).color(RED));
            }
        }
        ui.add_space(3.);
    }
    pub(super) fn summary(&self, ui: &mut Ui) {
        let m = &self.results;
        let color = if m.scale.is_none() {
            SUB
        } else if m.controls == 0 || m.within < m.controls || m.rows.iter().any(|r| r.warning) {
            RED
        } else {
            TEAL
        };
        ui.label(bold(m.short(), 13.).color(color));
    }

    pub(super) fn initial(
        s: &Selection,
        r: &raum::Reconstruction,
        space: &raumtiefe::Space,
    ) -> Self {
        Self {
            results: r.metric(&space.flags).unwrap_or_default(),
            stages: s.stages().ok(),
            errors: r.model.errors(),
            ..Self::default()
        }
    }
    pub(super) fn mark(&mut self, ui: &mut Ui, space: &raumtiefe::Space) -> bool {
        let mut go = false;
        for i in 0..2 {
            let tag = if i == 0 { "A" } else { "B" };
            let idx = self.form.ends[i];
            let title = if idx == 0 {
                format!("{tag} setzen")
            } else {
                format!("{tag} · {idx}")
            };
            let good = space.flags[space.p].good() && self.form.ends[1 - i] != space.p + 1;
            if ui
                .add_enabled(good, Button::new(title))
                .on_hover_text(format!("Punkt {} als {tag} zuordnen", space.p + 1))
                .on_disabled_hover_text("Zwei verschiedene Punkte ohne Sichtwarnung wählen.")
                .clicked()
            {
                self.form.ends[i] = space.p + 1;
                go = self.form.ends.iter().all(|n| *n > 0);
            }
        }
        go
    }
    fn residuals(&self, ui: &mut Ui, m: &Solution, stat: &aufmasskern::raumlage::Adjustment) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                bold(
                    format!("RMS {} → {} px", de(stat.rms[0], 3), de(m.rms(), 3)),
                    15.,
                )
                .color(TEAL),
            );
            ui.label(
                txt(format!(
                    "{} Schritte · {} Punkte",
                    stat.rms.len() - 1,
                    m.points.len()
                ))
                .size(13.),
            );
        });
        let hint = if stat.stabilized {
            "Tiefe stabilisiert"
        } else {
            "Freier Ausgleich"
        };
        let threshold = stat
            .drift_limit
            .unwrap_or(if stat.version == 1 { 0.010 } else { 0.005 });
        ui.label(txt(format!("{hint} · Tiefenverschiebung {} % · Grenze ±{} %. Kontrollmaße separat prüfen.",de(stat.unconstrained_shift*100.,2),de(threshold*100.,2))).size(13.).color(if stat.stabilized{RED}else{SUB})).on_hover_text("Die Grenze hängt vom Bildfehler und den Schnittwinkeln der Sichtstrahlen vor dem Ausgleich ab. Die Verschiebung bezieht sich auf den freien Lauf.");
        egui::Grid::new("residuen")
            .num_columns(5)
            .spacing(vec2(12., 5.))
            .show(ui, |ui| {
                for col in ["Bild", "Punkte", "Vorher", "Nachher", "P95 jetzt"] {
                    ui.label(txt(col).size(12.).color(SUB));
                }
                ui.end_row();
                for ((n, k, b, _), (_, _, a, q)) in stat.before.iter().zip(&self.errors) {
                    ui.label(bold(n.to_string(), 13.));
                    ui.label(txt(k.to_string()).size(13.));
                    ui.label(txt(de(*b, 3)).size(13.));
                    ui.label(bold(de(*a, 3), 13.).color(if *a > *b + 1e-4 { RED } else { TEAL }));
                    ui.label(txt(de(*q, 3)).size(13.));
                    ui.end_row();
                }
            });
        ui.label(txt("Alle Werte in Pixeln. Rot markiert einen gestiegenen Bildfehler. Die Kameraoptik bleibt unverändert.").color(SUB).size(12.));
    }
    fn fields(&mut self, ui: &mut Ui, space: &mut raumtiefe::Space, m: &Solution) -> bool {
        let mut jump = false;
        ui.label(bold(
            if self.change.is_some() {
                "Beleg korrigieren"
            } else {
                "Eine Strecke belegen"
            },
            15.,
        ));
        ui.horizontal(|ui| {
            for i in 0..2 {
                let id = if i == 0 { "A" } else { "B" };
                let n = &mut self.form.ends[i];
                let label = if *n == 0 {
                    format!("{id} wählen")
                } else {
                    format!("{id} · {}", *n)
                };
                if ui
                    .button(label)
                    .on_hover_text("Punkt und Bildbelege in der Raumtiefe prüfen oder ersetzen")
                    .clicked()
                {
                    if *n > 0 && *n <= m.points.len() {
                        space.p = *n - 1;
                        space.eye = 0;
                    }
                    jump = true
                }
            }
            if self
                .form
                .ends
                .iter()
                .all(|n| *n > 0 && *n <= m.points.len())
            {
                let [a, b] = self.form.ends.map(|n| m.points[n - 1].xyz);
                let d = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
                let caption = if let Some(scale) = self.results.scale {
                    format!("{} mm im Modell", de(d * scale * 1000., 1))
                } else {
                    format!("{} relativ", de(d, 4))
                };
                ui.label(txt(caption).size(12.).color(SUB));
            }
        });
        egui::Grid::new("strecken")
            .num_columns(2)
            .spacing(vec2(10., 6.))
            .show(ui, |ui| {
                ui.label(txt("Rolle"));
                egui::ComboBox::from_id_salt("zuordnung")
                    .selected_text(self.form.purpose.label())
                    .width(150.)
                    .show_ui(ui, |ui| {
                        for p in [Purpose::Scale, Purpose::Building, Purpose::Detail] {
                            ui.selectable_value(&mut self.form.purpose, p, p.label());
                        }
                    });
                ui.end_row();
                ui.label(txt("Vor Ort"));
                if self.form.synthetic {
                    ui.label(txt("Synthetische Referenz").size(12.));
                } else {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.form.laser, true, "Laser");
                        ui.selectable_value(&mut self.form.laser, false, "Bandmaß");
                    });
                }
                ui.end_row();
                ui.label(txt("Länge in mm"));
                ui.add_sized(vec2(133., 25.), number(&mut self.form.mm, 0., 1e9));
                ui.end_row();
                ui.label(txt("Unsicherheit ± mm"));
                ui.add_sized(vec2(133., 25.), number(&mut self.form.sigma, 0.001, 1e5));
                ui.end_row();
            });
        ui.add(
            egui::TextEdit::singleline(&mut self.form.evidence)
                .hint_text("Eindeutiger Beleg, z. B. Bandmaß EG 3")
                .char_limit(96)
                .desired_width(ui.available_width() - 12.),
        );
        jump
    }
    fn list(&mut self, ui: &mut Ui, items: &[Reading]) -> Option<usize> {
        let mut remove = None;
        ui.label(bold("Maßbelege", 15.));
        self.summary(ui);
        if self.results.controls == 0 {
            ui.label(txt("Unabhängige Kontrolle fehlt.").color(RED).size(13.));
        }
        for (i, (r, row)) in items.iter().zip(&self.results.rows).enumerate() {
            ui.push_id(i, |ui| {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(bold(
                        format!("{} · {}–{}", r.purpose.label(), r.ends[0], r.ends[1]),
                        13.,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Lösen").clicked() {
                            remove = Some(i)
                        }
                        if ui.small_button("Ändern").clicked() {
                            self.change = Some(i);
                            self.form = r.clone();
                        }
                    });
                });
                ui.add(Label::new(txt(&r.evidence).color(SUB).size(12.)).truncate())
                    .on_hover_text(&r.evidence);
                if let Some(reason) = &row.sight {
                    ui.label(txt(format!("{reason} · Nachmessen")).size(13.).color(RED));
                }
                let error = row
                    .error
                    .map(|n| format!(" · {} mm", diff(n)))
                    .unwrap_or_default();
                let state = format!(
                    "{} ± {} mm{error} · {}",
                    de(r.mm, 1),
                    de(r.sigma, 1),
                    row.status
                );
                ui.label(
                    txt(state)
                        .color(if row.warning { RED } else { TEAL })
                        .size(13.),
                );
            });
        }
        remove
    }
}
enum Action {
    Back,
    Optimize(bool),
    Track(bool),
    Example,
    Remove(usize),
    Add,
}
impl Editor {
    pub(super) fn measures(&mut self, ui: &mut Ui, w: f32, h: f32) {
        if self.needs_check() {
            ui.label(txt(
                "Zuerst die Bildauswahl neu abgleichen oder zurücksetzen.",
            ));
            return;
        }
        let Some(batch) = self.batch.as_mut() else {
            return;
        };
        let example = batch.choice.example;
        let Some(r) = &mut batch.choice.depth else {
            self.page = Page::Depth;
            return;
        };
        let section = &mut self.station;
        let mut action = None;
        let settled = r.adjustment.is_some();
        let refined = r.tracking.is_some();
        let start = ui.cursor().min.y;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Zur Raumtiefe").clicked() {
                action = Some(Action::Back)
            }
            if !settled&&ui.button(if refined{"Spuren lösen"}else{"Spuren verfeinern"}).on_hover_text("Ab dem dritten Bild direkt mit der ersten Beobachtung vergleichen. Beide Richtungen müssen übereinstimmen.").clicked(){action=Some(Action::Track(refined))}
            if button(
                ui,
                if settled { 180. } else { 179. },
                if settled {
                    "Ausgleich lösen"
                } else {
                    "Jetzt ausgleichen"
                },
                !settled,
            )
            .clicked()
            {
                action = Some(Action::Optimize(settled))
            }
            if example && r.measures.is_empty() && ui.button("Testmaße laden").clicked() {
                action = Some(Action::Example)
            }
        });
        let mut draw = |ui: &mut Ui, part: bool| {
            ui.set_width(ui.available_width());
            if !part {
                if let Some(t) = &r.tracking {
                    ui.label(
                        txt(format!(
                            "{} Bildorte an {} Punkten verfeinert",
                            t.changes.len(),
                            t.count()
                        ))
                        .color(INK)
                        .size(13.),
                    );
                }
                section.comparison(ui);
                if let Some(stat) = &r.adjustment {
                    section.residuals(ui, &r.model, stat);
                } else {
                    ui.label(bold(
                        if refined {
                            "Verfeinerte Spuren"
                        } else {
                            "Ausgangslage"
                        },
                        16.,
                    ));
                    ui.label(txt(format!(
                        "{} Kameras · {} Punkte · RMS {} px",
                        r.model.poses.len(),
                        r.model.points.len(),
                        de(r.model.rms(), 3)
                    )));
                    ui.label(txt("Der Ausgleich verändert die Kameralage und die Punkte gemeinsam. Referenzlängen und Kontrollmaße bleiben außerhalb der Rechnung.").color(SUB));
                }
                ui.add_space(8.);
                if let Some(i) = section.list(ui, &r.measures) {
                    action = Some(Action::Remove(i))
                }
            } else {
                if section.fields(ui, &mut self.space, &r.model) {
                    action = Some(Action::Back)
                }
                ui.horizontal(|ui| {
                    if button(
                        ui,
                        156.,
                        if section.change.is_some() {
                            "Korrektur prüfen"
                        } else {
                            "Strecke prüfen"
                        },
                        true,
                    )
                    .clicked()
                    {
                        action = Some(Action::Add)
                    }
                    if ui.button("Zurücksetzen").clicked() {
                        section.form = Reading::default();
                        section.change = None;
                    }
                });
                ui.add_space(8.);
                ui.label(txt("A und B im Raumbild wählen. Eine unabhängige Kontrollstrecke darf nicht auch den Maßstab festlegen.").size(13.).color(SUB));
                ui.label(
                    txt("Die Übernahme aktualisiert das Feldbuch. Keine Fertigungsfreigabe.")
                        .size(13.)
                        .color(SUB),
                );
            }
        };
        let height = (h - (ui.cursor().min.y - start).max(38.) - 9.).max(95.);
        if w >= 756. {
            ui.columns(2, |cols| {
                for (i, col) in cols.iter_mut().enumerate() {
                    ScrollArea::vertical()
                        .id_salt(("ausgleich", i))
                        .max_height(height)
                        .show(col, |ui| draw(ui, i > 0));
                }
            });
        } else {
            ScrollArea::vertical()
                .id_salt("ausgleich-schmal")
                .max_height(height)
                .show(ui, |ui| {
                    draw(ui, false);
                    ui.separator();
                    draw(ui, true);
                });
        }
        let Some(action) = action else { return };
        let mut items = r.measures.clone();
        match action {
            Action::Back => {
                self.page = Page::Depth;
                return;
            }
            Action::Track(undo) => {
                let work = Work::Track(batch.clone(), undo);
                self.launch(ui.ctx(), work);
                return;
            }
            Action::Optimize(undo) => {
                let work = Work::Adjust(batch.clone(), undo);
                self.launch(ui.ctx(), work);
                return;
            }
            Action::Example => match super::super::massstab::demo(r) {
                Ok(rows) => items = rows,
                Err(e) => {
                    self.notify(true, e);
                    return;
                }
            },
            Action::Remove(i) => {
                items.remove(i);
            }
            Action::Add => {
                let mut a = self.station.form.clone();
                a.evidence = a.evidence.trim().to_owned();
                if let Some(i) = self.station.change {
                    items[i] = a
                } else {
                    items.push(a)
                }
            }
        }
        match r.replace(&self.space.flags, items) {
            Ok(v) => {
                self.station.results = v;
                self.station.stages = batch.choice.stages().ok();
                self.station.change = None;
                self.station.form = Reading::default();
                if self.station.results.scale.is_some() {
                    self.station.form.purpose = Purpose::Building;
                }
                self.dirty = true;
                self.notify(
                    false,
                    "Strecken im Entwurf aktualisiert. Vor der Übernahme die Abweichungen prüfen.",
                );
            }
            Err(e) => self.notify(true, e),
        }
    }
}
