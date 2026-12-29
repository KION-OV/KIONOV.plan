use super::{
    eingriff::{Edit, Review},
    staende::{Role, R},
    *,
};
use crate::{
    detail_ui::button,
    raum::umbau::{self, View},
};
#[test]
fn akte_dialog() -> Result<(), String> {
    for size in [vec2(1024., 620.), vec2(1440., 900.)] {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.sample_phases();
        p.phases = Editor::default();
        p.save_state(Role::Survey, "Test", None)?;
        p.open_phases();
        for i in 0..6 {
            p.phases.studio.as_mut().unwrap().tab = i;
            let out = c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |c| p.phases_ui(c),
            );
            assert!(!out.shapes.is_empty());
            assert!(p.phases.open);
        }
    }
    Ok(())
}
#[derive(Default)]
pub(super) struct Studio {
    timing: bauzeit::Panel,
    view: View,
    cache: Option<(u32, u32, u64, View, TextureHandle)>,
    tab: usize,
    l: u32,
    r: u32,
    role: Role,
    source: String,
    note: String,
    reason: String,
    choice: usize,
    plan: Editor,
    confirm: bool,
    steps: Vec<(bool, Edit)>,
    review: Option<Box<Review>>,
    job: Option<auftrag::Job>,
    text: String,
}
fn pick(ui: &mut Ui, a: &Register, n: &mut u32, live: bool) {
    ComboBox::from_id_salt(("rev", live))
        .width(310.)
        .selected_text(a.state(*n).map_or(
            if live {
                "Aktueller Entwurf".into()
            } else {
                "Referenz wählen".into()
            },
            |s| s.title(),
        ))
        .show_ui(ui, |ui| {
            if live {
                ui.selectable_value(n, 0, "Aktueller Entwurf");
            }
            for s in &a.states {
                ui.selectable_value(n, s.revision, s.title());
            }
        });
}
fn value(ui: &mut Ui, s: &str, v: &mut f64) -> bool {
    ui.label(s);
    ui.add(DragValue::new(v).speed(0.01).fixed_decimals(3).suffix(" m"))
        .changed()
}
fn line(ui: &mut Ui, e: &mut Edit) -> bool {
    let id = match e {
        Edit::Cut(i, ..)
        | Edit::Open(i, ..)
        | Edit::Move(i, ..)
        | Edit::Replace(i, ..)
        | Edit::Wing(i, ..)
        | Edit::Keep(i) => i,
    };
    let changed = ui.add(DragValue::new(id).prefix("Nr. ")).changed();
    changed
        | match e {
            Edit::Cut(_, x, y) => value(ui, "Abbruch von", x) | value(ui, "bis", y),
            Edit::Move(_, x, y) => value(ui, "Versatz X", x) | value(ui, "Y", y),
            Edit::Replace(_, v) => value(ui, "Ersatz · Dicke", v),
            Edit::Open(_, x, w) => value(ui, "Türmitte", x) | value(ui, "Breite", w),
            Edit::Wing(_, y, w, t) => {
                value(ui, "Anbau ab", y) | value(ui, "Länge", w) | value(ui, "Tiefe", t)
            }
            Edit::Keep(_) => {
                ui.label("Bestand wiederherstellen");
                false
            }
        }
}
impl Studio {
    pub fn new(p: &Plan) -> Self {
        let l = p
            .book
            .renovation
            .as_ref()
            .map_or(0, |a| a.last(Role::Survey).max(1));
        Self {
            l,
            plan: Editor {
                ix: p.book.index(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
    pub fn show(&mut self, ui: &mut Ui, p: &mut Plan, h: f32) -> u8 {
        let mut mode = 0;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Umbauakte", 21.));
            ui.separator();
            for (i, t) in [
                "Modellstände",
                "Eingriffe",
                "3D und Fassaden",
                "Ausgabe",
                "Bauablauf",
                "Maßketten",
            ]
            .iter()
            .enumerate()
            {
                if ui.selectable_value(&mut self.tab, i, *t).changed() {
                    self.confirm = false;
                    self.note.clear();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, 100., "Schließen", false).clicked() {
                    mode = 2
                }
                if button(ui, 120., "Planwerkzeuge", false).clicked() {
                    mode = 1
                }
            });
        });
        ui.separator();
        ScrollArea::vertical()
            .id_salt(("akte", self.tab))
            .min_scrolled_height(h.clamp(320., 680.))
            .max_height(h.clamp(320., 680.))
            .show(ui, |ui| {
                let result = if self.tab == 4 {
                    self.plan.selected = None;
                    self.confirm = false;
                    self.timing.show(
                        ui,
                        p,
                        &mut self.l,
                        &mut self.r,
                        &mut self.tab,
                        &mut self.note,
                    )
                } else if self.tab == 1 {
                    self.actions(ui, p)
                } else {
                    self.archive(ui, p)
                };
                if let Err(e) = result {
                    self.note = e;
                }
                if !self.note.is_empty() {
                    ui.label(bold(&self.note, 15.));
                }
            });
        mode
    }
    fn archive(&mut self, ui: &mut Ui, p: &mut Plan) -> R<()> {
        let a = p.book.renovation.as_deref().cloned().unwrap_or_default();
        if self.tab == 0 {
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("role")
                    .selected_text(self.role.label())
                    .show_ui(ui, |ui| {
                        for role in Role::ALL {
                            ui.selectable_value(&mut self.role, role, role.label());
                        }
                    });
                ui.add(
                    TextEdit::singleline(&mut self.source)
                        .desired_width(260.)
                        .hint_text("Quelle · Plannummer und Datum")
                        .char_limit(96),
                );
                let save = button(ui, 170., "Stand festhalten", true).clicked();
                let import = button(ui, 168., "Aus .kplan lesen", false).clicked();
                if save || import {
                    let from = if import {
                        let Some(file) = rfd::FileDialog::new()
                            .add_filter("Modell", &["kplan"])
                            .pick_file()
                        else {
                            return Ok(());
                        };
                        Some(crate::modellkern::load(&file)?)
                    } else {
                        None
                    };
                    let rev = p.save_state(
                        self.role,
                        &self.source,
                        from.as_ref().map(|(d, b, _)| (d, b)),
                    )?;
                    if self.l == 0 {
                        self.l = rev
                    } else {
                        self.r = rev
                    }
                    self.source.clear();
                    self.note = format!("R{rev} abgelegt. Projekt mit Strg+S speichern.");
                }
                Ok::<(), String>(())
            })
            .inner?;
        }
        if a.states.is_empty() {
            ui.label("Zuerst den Genehmigungsplan oder das Aufmaß mit Quelle festhalten.");
            return Ok(());
        }
        let prev = (self.l, self.r);
        ui.horizontal_wrapped(|ui| {
            ui.label("Von");
            pick(ui, &a, &mut self.l, false);
            ui.label("nach");
            pick(ui, &a, &mut self.r, true);
            if a.last(Role::Permit) > 0
                && a.last(Role::Survey) > 0
                && ui.button("Plan ↔ Aufmaß").clicked()
            {
                self.l = a.last(Role::Permit);
                self.r = a.last(Role::Survey)
            }
        });
        if prev != (self.l, self.r) {
            self.confirm = false;
            self.plan.selected = None;
            self.reason.clear();
            self.note.clear();
        }
        let left = a.state(self.l)?;
        if let Some(line) = a.periods.iter().find_map(|v| v.note_for(self.l, self.r)) {
            ui.label(bold(line, 15.));
        }
        let old = left.base()?;
        let new = if self.r == 0 {
            Baseline::read(&p.doc, &p.book)
        } else {
            a.state(self.r)?.base()?
        };
        let before = left.model()?;
        let saved = if self.r == 0 {
            None
        } else {
            Some(a.state(self.r)?.model()?)
        };
        let after = saved.as_ref().map_or((&p.doc, &p.book), |(d, b)| (d, b));
        let q = Report::compare(&old, &new).with_outlines(&before.1, after.1);
        if self.tab == 5 {
            self.plan.ix = self.plan.ix.min(q.levels.saturating_sub(1));
            ui.horizontal_wrapped(|ui| {
                for n in 0..q.levels {
                    ui.selectable_value(&mut self.plan.ix, n, after.1.level_name(n));
                }
                ui.label("Ab Achsanfang · Wandstücke und Öffnungen Ö in Millimetern");
            });
            ui.columns(2, |cols| {
                for (col, base, label) in [(&old, "Ausgangslage"), (&new, "Ziel")]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (b, s))| (i, b, s))
                {
                    cols[col].label(bold(label, 17.));
                    if let Some(f) = base.0.get(self.plan.ix) {
                        massketten::list(&mut cols[col], &f.doc);
                    }
                }
            });
            return Ok(());
        }
        if self.tab == 3 {
            ui.label(bold("A3 · Umbauakte", 19.));
            ui.label("Je Geschoss Bestand, Gelb-Rot und Ziel mit Maßketten und Raumflächen. Gründungsplan bei vorhandenen Fundamenten. Dazu vier Fassaden, 3D, zwei Gebäudeschnitte sowie Mengen, Öffnungen und Entscheidungsprotokoll.");
            ui.label("Umbauakte.html offline öffnen und mit 100 % auf A3 quer drucken. Keine fachliche oder behördliche Freigabe.");
            if button(ui, 245., "Pläne und Listen sichern", true).clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let out = ausgabe::save_folder(
                        &dir,
                        "Umbauakte",
                        ausdruck::package(p, self.l, self.r)?,
                    )?;
                    self.note = format!("Gesichert in {}", out.display());
                }
            }
            return Ok(());
        }
        if self.tab == 2 {
            let axes = q.axes(&p.book);
            ui.horizontal_wrapped(|ui| {
                for (i, s) in umbau::NAMES.iter().enumerate() {
                    ui.selectable_value(&mut self.view.index, i, *s);
                }
                ui.checkbox(&mut self.view.land, "Gelände");
                if self.view.index == 0 {
                    ui.checkbox(&mut self.view.roof, "Dach");
                    ui.checkbox(&mut self.view.spread, "Geschosse trennen");
                }
                ui.add(Slider::new(&mut self.view.zoom, 0.6..=2.5).text("Zoom"));
            });
            let epoch = p.revision.epoch();
            if !matches!(&self.cache,Some((l,r,e,v,_))if (*l,*r,*e,*v)==(self.l,self.r,epoch,self.view))
            {
                let size = [1040, 480];
                let rgb = umbau::draw((&before.0, &before.1), after, axes, self.view, size);
                self.cache = Some((
                    self.l,
                    self.r,
                    epoch,
                    self.view,
                    ui.ctx().load_texture(
                        "Umbau",
                        ColorImage::from_rgb(size, &rgb),
                        TextureOptions::LINEAR,
                    ),
                ));
            }
            let height = (ui.ctx().screen_rect().height() - 130.).clamp(320., 680.);
            let w = ui
                .available_width()
                .min(1040.)
                .min((height - 145.).max(180.) * 1040. / 480.);
            let image = ui
                .vertical_centered(|ui| {
                    ui.add(
                        Image::new((
                            self.cache.as_ref().unwrap().4.id(),
                            vec2(w, w * 480. / 1040.),
                        ))
                        .sense(Sense::drag()),
                    )
                })
                .inner;
            if image.dragged() && self.view.index == 0 {
                let d = image.drag_delta();
                self.view.yaw += d.x * 0.012;
                self.view.pitch = (self.view.pitch + d.y * 0.01).clamp(0., 1.55);
                ui.ctx().request_repaint();
            }
            ui.label("Mit der Maus in 3D drehen   ·   Grau bis Schwarz bleibt   /   Gelb entfällt   /   Rot kommt hinzu   ·   Vergleich sichtbarer Flächen");
            return Ok(());
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Von als Bestand setzen").clicked() {
                p.state_base(self.l)?;
                self.note = format!("R{} ist jetzt die Referenz für Eingriffe.", self.l)
            }
            if ui.button("Von als Entwurf laden…").clicked() {
                self.confirm = true
            }
            for i in 0..q.levels {
                if ui
                    .selectable_value(&mut self.plan.ix, i, p.book.level_name(i))
                    .clicked()
                {
                    self.plan.selected = None;
                }
            }
            ui.label(txt(Compare.legend()));
            Ok::<(), String>(())
        })
        .inner?;
        if self.confirm {
            ui.label(format!(
                "{} ersetzt die Modellgeometrie. Der Entwurf wird vorher als Variante gesichert.",
                left.title()
            ));
            if ui.button("Entwurf ersetzen").clicked() {
                p.restore_state(self.l)?;
                self.confirm = false;
                self.r = 0;
                self.note = "Entwurf geladen.".into();
                return Ok(());
            }
            if ui.button("Abbrechen").clicked() {
                self.confirm = false
            }
        }
        self.plan.ix = self.plan.ix.min(q.levels.saturating_sub(1));
        ui.columns(2, |cols| {
            q.paint(&mut cols[0], &mut self.plan, Compare, 340.);
            let ui = &mut cols[1];
            ui.label(bold("Abweichungen im Geschoss", 16.));
            ScrollArea::vertical()
                .id_salt("abweichungen")
                .max_height(310.)
                .show(ui, |ui| {
                    let mut count = 0;
                    for v in q.lines(self.plan.ix, Compare) {
                        count += 1;
                        if ui
                            .selectable_label(
                                self.plan.selected.as_ref() == Some(&v.key),
                                RichText::new(format!(
                                    "{} · {}   {}",
                                    v.stage.title(),
                                    v.label(),
                                    v.amount()
                                ))
                                .color(if v.stage == Removed {
                                    Color32::from_rgb(145, 102, 0)
                                } else {
                                    RED
                                }),
                            )
                            .clicked()
                        {
                            self.plan.selected = Some(v.key.clone());
                            self.reason.clear();
                        }
                        if let Some(t) = a.decision(self.l, self.r, &v.key) {
                            ui.label(txt(t));
                        }
                    }
                    for (st, v) in &q.edges {
                        if *st != Stock && v.ix == self.plan.ix {
                            count += 1;
                            ui.label(format!("{} · {} · {:.2} m²", st.title(), v.label, v.area));
                        }
                    }
                    for z in q.balkonliste(self.plan.ix, Compare) {
                        count += 1;
                        ui.label(format!("{} · {} · {}", z.stage.title(), z.label(), z.amount()));
                    }
                    if q.balkone_offen.contains(&self.plan.ix) {
                        count += 1;
                        ui.label(txt(balkone::HINWEIS));
                    }
                    if count == 0 {
                        ui.label("Keine abweichenden Planobjekte.");
                    }
                });
        });
        if self.r != 0 && self.l != self.r {
            if let Some(key) = self
                .plan
                .selected
                .as_ref()
                .filter(|k| q.lines(self.plan.ix, Compare).any(|v| v.key == **k))
            {
                let labels = ["Nachmessen", "Übernehmen", "Beibehalten"];
                ui.horizontal_wrapped(|ui| {
                    for (i, s) in labels.iter().enumerate() {
                        ui.selectable_value(&mut self.choice, i, *s);
                    }
                    ui.add(
                        TextEdit::singleline(&mut self.reason)
                            .hint_text("Begründung")
                            .char_limit(96),
                    );
                    if ui.button("Entscheidung protokollieren").clicked() {
                        p.decide_state(self.l, self.r, key, labels[self.choice], &self.reason)?;
                        self.note = "Entscheidung festgehalten. Geometrie unverändert.".into();
                        self.reason.clear();
                    }
                    Ok::<(), String>(())
                })
                .inner?;
            } else {
                ui.label("Abweichung auswählen, um eine Entscheidung zu protokollieren.");
            }
        } else {
            ui.label("Für eine Entscheidung zwei gespeicherte Stände vergleichen.");
        }
        Ok(())
    }
    fn actions(&mut self, ui: &mut Ui, p: &mut Plan) -> R<()> {
        if p.book.phases.is_empty() {
            ui.label("Unter Modellstände zuerst eine Referenz als Bestand setzen.");
            return Ok(());
        }
        ui.label(bold(
            format!(
                "{}   ·   Bestand {}   ·   alle Maße in Metern",
                p.book.level_name(p.book.index()),
                p.book.phases.source()
            ),
            16.,
        ));
        if let Some(job) = &self.job {
            match job.rx.try_recv() {
                Ok(result) => {
                    let at = job.at.clone();
                    self.job = None;
                    if at != auftrag::stamp(p) {
                        return Err("Entwurf geändert. Auftrag erneut starten.".into());
                    }
                    self.steps.extend(result?.into_iter().map(|e| (true, e)));
                    self.review = None;
                    self.note = "Lokaler Vorschlag ergänzt. Nummern und Maße prüfen.".into();
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.job = None;
                    return Err("Lokaler Auftrag beendet.".into());
                }
                _ => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(200));
                    if ui.button("Lokale KI arbeitet · Abbrechen").clicked() {
                        self.job = None;
                    }
                }
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.text)
                        .char_limit(900)
                        .desired_width(470.)
                        .hint_text("z. B. Tür 12 um 120 cm nach Westen versetzen"),
                );
                if button(ui, 172., "Lokal vorschlagen", false).clicked() {
                    self.job = Some(auftrag::start(p, &self.text)?);
                    self.note.clear();
                }
                Ok::<(), String>(())
            })
            .inner?;
        }
        let wall = p
            .doc
            .items
            .iter()
            .find(|i| i.kind == Kind::Wall)
            .map_or(1, |i| i.id);
        ui.horizontal_wrapped(|ui| {
            for (s, e) in [
                ("+ Teilabbruch", Edit::Cut(wall, 1., 2.)),
                ("+ Versetzen", Edit::Move(wall, 0.1, 0.)),
                ("+ Ersetzen", Edit::Replace(wall, 0.25)),
                ("+ Tür", Edit::Open(wall, 2., 0.9)),
                ("+ Erhalten", Edit::Keep(wall)),
                ("+ Ostanbau", Edit::Wing(2, 5.3, 3.3, 3.)),
            ] {
                if ui.button(s).clicked() {
                    self.steps.push((true, e));
                    self.review = None;
                }
            }
        });
        ui.collapsing("Bauteilnummern · Anfang → Ende", |ui| {
            for v in &p.doc.items {
                ui.label(format!(
                    "{} {}   ({:.2}, {:.2}) → ({:.2}, {:.2})",
                    name(v.kind),
                    v.id,
                    v.a.x,
                    v.a.y,
                    v.b.x,
                    v.b.y
                ));
            }
        });
        let mut rm = None;
        for (i, (on, e)) in self.steps.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                if ui.checkbox(on, "").changed() | line(ui, e) {
                    self.review = None;
                    self.note.clear();
                }
                if ui.button("Verwerfen").clicked() {
                    rm = Some(i)
                }
            });
        }
        if let Some(i) = rm {
            self.note.clear();
            self.steps.remove(i);
            self.review = None;
        }
        if !self.steps.is_empty() && button(ui, 196., "Auswahl prüfen", true).clicked() {
            self.review = None;
            let selected: Vec<_> = self
                .steps
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, e)| e.clone())
                .collect();
            self.review = Some(Box::new(eingriff::preview(p, &selected)?));
            self.note.clear();
        }
        if let Some(r) = &self.review {
            for n in &r.notes {
                ui.label(bold(n, 15.));
            }
            let q = Report::compare(
                &Baseline::read(&p.doc, &p.book),
                &Baseline::read(&r.d, &r.b),
            )
            .with_outlines(&p.book, &r.b);
            let ix = p.book.index();
            self.plan.ix = ix;
            ui.columns(2, |cols| {
                q.paint(&mut cols[0], &mut self.plan, Compare, 245.);
                let ui = &mut cols[1];
                ui.label(Compare.legend());
                for v in q.lines(ix, Compare) {
                    ui.label(format!(
                        "{} · {} · {}",
                        v.stage.title(),
                        v.label(),
                        v.amount()
                    ));
                }
            });
            ui.label("Öffnungen und Eingriffe fachlich prüfen. Keine Tragwerksfreigabe.");
            if button(ui, 245., "Geprüfte Schritte anwenden", true).clicked() {
                self.review.take().unwrap().apply(p)?;
                self.steps.clear();
                self.note = "Entwurf geändert. Strg+Z im Plan nimmt den Eingriff zurück.".into();
            } else if ui.button("Vorschau verwerfen").clicked() {
                self.review = None;
            }
        }
        Ok(())
    }
}
