use super::{dialog, Line, Plan, Sheet, EXAMPLE, LIMIT};
use crate::{
    app::{bold, txt, INK, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::*;

fn position(n: f64) -> String {
    let s = format!("{:.3}", n * 1000.);
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn help(ui: &mut Ui, s: impl Into<String>, color: Color32) {
    let label = s.into();
    ui.add_sized(
        vec2((ui.available_width() - 5.).max(40.), 21.),
        Label::new(txt(&label).size(13.5).color(color)).truncate(),
    )
    .on_hover_text(label);
}
impl Sheet {
    fn prompt(&mut self, ui: &mut Ui, p: &mut Plan) {
        let enabled = !self.voice;
        ui.horizontal(|ui| {
            let fields = TextEdit::singleline(&mut self.text)
                .hint_text("Fenster 125 um 125 mm zum Wandende")
                .desired_width((ui.available_width() - 244.).max(135.));
            if ui.add_enabled(enabled, fields).changed() {
                self.ask_replace = None;
                self.error.clear()
            }
            if ui
                .add_enabled(
                    p.dictation.is_none(),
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
            if ui
                .add_enabled(enabled, Button::new("Zeilen einsetzen"))
                .clicked()
            {
                self.read_order()
            }
        });
        if self.ask_replace.is_some() {
            ui.horizontal(|ui| {
                ui.label(txt("Bisherige Zeilen ersetzen?"));
                if ui.button("Ersetzen").clicked() {
                    let (msg, rows) = self.ask_replace.take().unwrap();
                    self.parsed = Some(msg);
                    self.rows = rows;
                    self.expanded = false;
                    self.picked = 0
                }
                if ui.button("Behalten").clicked() {
                    self.ask_replace = None
                }
            });
        } else {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(enabled, Button::new("Beispieltext"))
                    .clicked()
                {
                    self.text = EXAMPLE.into();
                    self.ask_replace = None
                }
                ui.label(
                    txt("Nummer, Maß und Richtung. Die Auswertung bleibt lokal.")
                        .color(SUB)
                        .size(12.5),
                );
            });
        }
    }
    fn edit(&mut self, ui: &mut Ui, w: f32, h: f32, p: &mut Plan) {
        let start = ui.cursor().min.y;
        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.expanded, "Auftrag eingeben")
                .clicked()
            {
                self.expanded = !self.expanded;
                self.ask_replace = None
            }
            if ui
                .add_enabled(self.rows.len() < LIMIT, Button::new("Weitere Öffnung"))
                .clicked()
            {
                self.rows.push(Line::new(None));
                self.picked = self.rows.len() - 1;
                self.error.clear()
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let count = self.rows.iter().filter(|r| r.take).count();
                ui.label(txt(format!("{count} ausgewählt")).size(13.));
            });
        });
        if self.expanded {
            self.prompt(ui, p)
        } else if let Some(s) = self.parsed.as_deref() {
            help(ui, format!("Eingabe    ·    {s}"), SUB)
        }
        help(
            ui,
            "Plus zum Wandende, Minus zum Wandanfang. Die Lage ist das Achsmaß ab Wandanfang.",
            SUB,
        );
        let picked = self.picked.min(self.rows.len() - 1);
        let list_h = (h - (ui.cursor().min.y - start) - 78.).max(88.);
        let width = (w - 19.).max(435.);
        let secondary = if width > 740. { 165. } else { 120. };
        let labelw = width - 35. - 83. - secondary - 111. - 54.;
        ui.separator();
        ui.horizontal(|ui| {
            ui.add_space(28.);
            for (s, k) in [
                ("Nummer", 83.),
                ("Bauteil", labelw),
                ("Versatz mm", 111.),
                ("Achse mm", secondary),
            ] {
                ui.add_sized(vec2(k, 19.), Label::new(bold(s, 13.)).truncate());
            }
        });
        let mut drop = None;
        ScrollArea::vertical()
            .id_salt("Öffnungsauftrag")
            .max_height(list_h)
            .min_scrolled_height(58.)
            .auto_shrink([false, false])
            .show_rows(ui, 38., self.rows.len(), |ui, range| {
                for n in range {
                    let line = &mut self.rows[n];
                    ui.push_id(n, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(38.);
                            if ui.checkbox(&mut line.take, "").changed() {
                                self.picked = n;
                                self.error.clear()
                            }
                            let key = ui.add_sized(
                                vec2(79., 29.),
                                TextEdit::singleline(&mut line.id).hint_text("#"),
                            );
                            if key.has_focus() || key.changed() {
                                self.picked = n;
                                self.error.clear()
                            }
                            let slot = line.key().and_then(|k| self.base.items.get(&k));
                            let title = slot
                                .map(|s| {
                                    let name = crate::app::name(s.item.kind);
                                    format!(
                                        "{} · {name} · W{}",
                                        self.base.book.level_name(s.floor),
                                        s.item.host
                                    )
                                })
                                .unwrap_or_else(|| "Öffnung wählen".into());
                            ComboBox::from_id_salt(("Öffnung", n))
                                .selected_text(title)
                                .width(labelw)
                                .truncate()
                                .show_ui(ui, |ui| {
                                    let query = line.id.trim().trim_start_matches('#');
                                    let mut count = 0;
                                    let mut choose = None;
                                    for (&id, slot) in self
                                        .base
                                        .items
                                        .iter()
                                        .filter(|(id, _)| {
                                            query.is_empty() || id.to_string().contains(query)
                                        })
                                        .take(151)
                                    {
                                        count += 1;
                                        if count > 150 {
                                            ui.label(txt("Nummer eingeben, um zu filtern."));
                                            break;
                                        }
                                        let name = format!(
                                            "#{id}   ·   {}   ·   {}   ·   Wand #{}",
                                            self.base.book.level_name(slot.floor),
                                            crate::app::name(slot.item.kind),
                                            slot.item.host
                                        );
                                        if ui
                                            .selectable_label(line.key() == Some(id), name)
                                            .clicked()
                                        {
                                            choose = Some(id)
                                        }
                                    }
                                    if count == 0 {
                                        ui.label(txt("Nummer korrigieren oder leeren."));
                                    }
                                    if let Some(id) = choose {
                                        line.id = id.to_string();
                                        self.picked = n;
                                        self.error.clear()
                                    }
                                });
                            let shift = ui.add_sized(
                                vec2(107., 29.),
                                TextEdit::singleline(&mut line.number).hint_text("± mm"),
                            );
                            if shift.has_focus() || shift.changed() {
                                self.picked = n;
                                self.error.clear()
                            }
                            let summary =
                                if let Some(s) = line.key().and_then(|k| self.base.items.get(&k)) {
                                    let target = line
                                        .amount()
                                        .ok()
                                        .filter(|_| line.take)
                                        .map(|d| position(s.center + d))
                                        .unwrap_or_else(|| "–".into());
                                    format!("{} → {target}", position(s.center))
                                } else {
                                    "–".into()
                                };
                            ui.add_sized(
                                vec2(secondary, 25.),
                                Label::new(txt(&summary).size(13.).color(if line.take {
                                    TEAL
                                } else {
                                    SUB
                                }))
                                .truncate(),
                            )
                            .on_hover_text(summary);
                            if ui
                                .small_button("×")
                                .on_hover_text("Zeile entfernen")
                                .clicked()
                            {
                                drop = Some(n)
                            }
                        });
                    });
                }
            });
        if let Some(i) = drop {
            self.rows.remove(i);
            if self.rows.is_empty() {
                self.rows.push(Line::new(None))
            };
            self.picked = i.min(self.rows.len() - 1);
            self.error.clear()
        }
        let row = &self.rows[picked.min(self.rows.len() - 1)];
        if let Some(s) = row.key().and_then(|n| self.base.items.get(&n)) {
            let w = s.item.a.dist(s.item.b);
            help(
                ui,
                format!(
                    "#{}   ·   Breite {} mm   ·   Brüstung {} mm   ·   Bis Wandgrenzen {} bis +{} mm",
                    s.item.id,
                    position(w),
                    position(s.item.sill),
                    position(w / 2. - s.center),
                    position(s.length - s.center - w / 2.)
                ),
                INK,
            )
        } else {
            help(
                ui,
                "Bauteilnummer eingeben oder in der Liste auswählen.",
                SUB,
            )
        }
    }
    pub(in crate::journal) fn show(
        &mut self,
        c: &Context,
        p: &mut Plan,
        editor: &mut dialog::Editor,
    ) -> bool {
        self.poll(p, c);
        let mut leave = false;
        let mut commit = false;
        let modal=Modal::new(Id::new("Öffnungen versetzen")).show(c,|ui|{
            let w=(c.screen_rect().width()-72.).clamp(514.,1020.);
            let h=(c.screen_rect().height()-229.).clamp(209.,500.);
            ui.set_width(w);
            ui.horizontal(|ui|{
                ui.label(bold("Öffnungen versetzen",20.));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    ui.label(bold(if self.review.is_some(){"Vorschau"}else{"Entwurf"},14.).color(TEAL));
                    ui.label(txt(format!("Stand {}",self.base.revision)));
                });
            });
            ui.separator();
            ui.allocate_ui_with_layout(vec2(w,h),Layout::top_down(Align::Min),|ui|{
                ui.set_width(w);ui.set_min_height(h);
                if let Some(r)=&self.review{
                    editor.describe(ui,&r.step,h)
                }else if self.check.is_some(){
                    ui.horizontal(|ui|{ui.spinner();ui.label(txt("Geometrie, Wandbezug und Abhängigkeiten prüfen …"));});
                }else{self.edit(ui,w,h,p)}
            });
            ui.separator();
            if !self.error.is_empty(){help(ui,&self.error,RED)}
            else if let Some(r)=&self.review{
                help(ui,format!("{} Bauteile in {} Geschossen gemeinsam ändern. Strg+Z nimmt den gesamten Schritt zurück.",r.step.row_count(),r.step.levels.len()),INK)
            }else if self.check.is_some(){help(ui,"Der Plan bleibt bis zur Übernahme unverändert.",SUB)}
            else{help(ui,"Nur markierte Zeilen gehen in die Prüfung. Abhängige Änderungen erscheinen in der Vorschau.",SUB)}
            ui.horizontal(|ui|{
                if button(ui,110.,"Abbrechen",false).clicked(){leave=true}
                if self.review.is_some(){
                    if ui.button("Korrigieren").clicked(){self.review=None;editor.forget();self.error.clear()}
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if button(ui,188.,"Gemeinsam übernehmen",true).clicked(){commit=true}
                    });
                }else if self.check.is_none(){
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if ui.add_enabled_ui(!self.voice&&self.ask_replace.is_none(),|ui|button(ui,172.,"Versatz prüfen",true)).inner.clicked(){
                            if let Err(m)=self.begin(c,p){self.error=m}
                        }
                    });
                }
            });
        });
        if commit && !leave {
            if let Some(r) = self.review.take() {
                match r.apply(&self.base, p, &self.rows) {
                    Ok(n) => {
                        p.note(format!("Versatz übernommen. {n} Bauteile in einem Schritt. Strg+Z nimmt ihn zurück."),false);
                        return false;
                    }
                    Err(m) => {
                        self.error = m;
                        editor.forget()
                    }
                }
            }
        }
        if leave || modal.should_close() {
            if self.voice {
                p.dictation = None
            }
            return false;
        }
        true
    }
}
