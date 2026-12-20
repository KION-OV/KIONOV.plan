use super::*;
use super::{
    eingabe::{Edit, Mode, Preview},
    status::{Reading, State},
    verlauf::Gauge,
};
use crate::{
    app::{bold, txt, INK, RED, SOFT, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::*;
mod lage;
mod werte;
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    id: u32,
    data: Vec<Basis>,
    focus: usize,
    detail: bool,
    log: bool,
    context: Vec<Item>,
    alternatives: Vec<(u32, String)>,
    edit: Option<Edit>,
    trial: Option<Preview>,
    note: String,
    bad: bool,
    discard: bool,
    origin: bool,
}
fn fine(ui: &mut Ui, msg: impl Into<String>) {
    ui.label(txt(msg).size(12.).color(SUB));
}
fn label(i: &Item) -> String {
    format!("{} #{}", crate::app::name(i.kind), i.id)
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open && self.edit.is_some()
    }
    fn new(p: &Plan, id: u32) -> R<Self> {
        let data = bericht::values(p, id)?;
        let plan = p.book.plan(&p.doc, id);
        let i = find(plan, id).ok_or(BAD)?;
        let host = if i.kind.is_opening() { i.host } else { id };
        let center = find(plan, host).unwrap_or(i);
        let mut related = vec![(center.id, label(center))];
        let mut context = vec![center.clone()];
        for x in &plan.items {
            if x.kind.is_opening() && x.host == host {
                related.push((x.id, label(x)));
                context.push(x.clone())
            } else if x.kind == Kind::Wall
                && x.id != host
                && context.len() < 180
                && [x.a, x.b]
                    .iter()
                    .any(|a| a.dist(center.a).min(a.dist(center.b)) < 0.7)
            {
                context.push(x.clone())
            }
        }
        Ok(Self {
            open: true,
            id,
            data,
            context,
            alternatives: related,
            ..Default::default()
        })
    }
    fn switch(&mut self, p: &Plan, id: u32) {
        let prev = self.origin;
        match Self::new(p, id) {
            Ok(mut other) => {
                other.origin = prev;
                *self = other
            }
            Err(err) => self.error(err),
        }
    }
    fn error(&mut self, err: String) {
        self.note = err;
        self.bad = true
    }
    fn current(&self) -> &Basis {
        &self.data[self.focus]
    }
    fn begin(&mut self, p: &Plan, m: Mode) {
        self.note.clear();
        self.edit = Some(Edit::new(self.current(), &p.book, m));
        self.discard = false;
        self.log = false;
        self.detail = true;
    }
    fn reset(&mut self) {
        self.edit = None;
        self.trial = None;
        self.note.clear();
        self.discard = false;
    }
    fn accept(&mut self, p: &mut Plan) -> R<()> {
        let proposal = self.trial.as_ref().ok_or(BAD)?;
        let n = proposal.entry.seq;
        let edits = proposal.changes.len();
        self.edit.as_ref().ok_or(BAD)?.commit(p, proposal)?;
        let q = self.focus;
        self.switch(p, self.id);
        self.focus = q;
        self.detail = true;
        self.note = if edits == 0 {
            format!("Beleg {n} im Entwurf ergänzt. Geometrie unverändert.")
        } else {
            format!("Beleg {n} ergänzt. {edits} Bauteile geändert.")
        };
        self.note += " Strg+Z im Plan nimmt den Schritt zurück.";
        self.bad = false;
        Ok(())
    }
    fn header(&mut self, ui: &mut Ui, p: &Plan, narrow: bool) {
        ui.horizontal(|ui| {
            ui.label(bold(
                if narrow {
                    "Quellen"
                } else {
                    "Quellen am Bauteil"
                },
                19.,
            ));
            if !narrow {
                ui.separator();
            }
            let mut selected = self.id;
            ui.add_enabled_ui(!self.pending() && self.alternatives.len() > 1, |ui| {
                ComboBox::from_id_salt("Aufmaßobjekt")
                    .width(134.)
                    .selected_text(
                        self.alternatives
                            .iter()
                            .find(|q| q.0 == self.id)
                            .map(|q| q.1.as_str())
                            .unwrap_or("Bauteil"),
                    )
                    .show_ui(ui, |ui| {
                        for (id, name) in &self.alternatives {
                            ui.selectable_value(&mut selected, *id, name);
                        }
                    });
            });
            if selected != self.id {
                self.switch(p, selected)
            }
            ui.add(
                Label::new(
                    txt(p.book.level_name(p.book.level(self.id)))
                        .color(INK)
                        .size(13.),
                )
                .truncate(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!self.pending(), Button::new("Verlauf").selected(self.log))
                    .clicked()
                {
                    self.log = !self.log;
                    self.detail = true;
                    self.note.clear()
                }
                if narrow
                    && self.detail
                    && ui
                        .add_enabled(!self.pending(), Button::new("Alle Werte"))
                        .clicked()
                {
                    self.detail = false;
                    self.log = false;
                    self.note.clear()
                }
            });
        });
        ui.separator();
    }
    fn body(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32) {
        let narrow = w < 805.;
        self.header(ui, p, narrow);
        let left = if narrow { w } else { (w * 0.52).max(434.) };
        ui.horizontal_top(|ui| {
            if !narrow || !self.detail {
                ui.allocate_ui_with_layout(vec2(left, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(left);
                    ui.set_height(h);
                    let a = (h - 286.).clamp(100., 214.);
                    if h >= 376. {
                        lage::draw(ui, &self.context, self.id, left, a, self.trial.as_ref());
                        ui.add_space(4.);
                    }
                    let remaining = ui.available_height();
                    self.table(ui, p, remaining);
                });
            }
            if !narrow || self.detail {
                let b = ui.available_width();
                ui.allocate_ui_with_layout(vec2(b, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(b);
                    ui.set_height(h);
                    ScrollArea::vertical()
                        .id_salt((
                            "Beleg",
                            self.id,
                            self.focus,
                            self.log,
                            self.pending(),
                            self.trial.is_some(),
                        ))
                        .max_height(h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 10.).max(60.));
                            ui.label(bold(
                                format!(
                                    "{}   ·   {}",
                                    self.current().name(),
                                    self.current().value.show()
                                ),
                                17.,
                            ));
                            ui.add_space(3.);
                            if let Some(q) = &self.trial {
                                werte::review(ui, q)
                            } else if let Some(form) = self.edit.as_mut() {
                                werte::edit(ui, form)
                            } else if self.log {
                                self.history(ui, p)
                            } else {
                                self.inspect(ui, p)
                            }
                        });
                });
            }
        });
    }
    fn foot(&mut self, ui: &mut Ui, p: &mut Plan, close: &mut bool) {
        ui.separator();
        let (msg, color) = if self.discard {
            ("Änderung und Beleg verwerfen?", RED)
        } else if !self.note.is_empty() {
            (self.note.as_str(), if self.bad { RED } else { TEAL })
        } else if self.trial.is_some() {
            (
                "Übernahme als ein Schritt. Die fachliche Freigabe bleibt separat.",
                SUB,
            )
        } else if self.pending() {
            (
                "Beleg und tatsächliche Änderungen vor der Übernahme prüfen.",
                SUB,
            )
        } else {
            (
                "Angaben gelten je Eigenschaft. Fertigungsmaße im Feldbuch gesondert prüfen.",
                SUB,
            )
        };
        ui.add(Label::new(txt(msg).color(color).size(12.5)).truncate())
            .on_hover_text(msg);
        ui.horizontal(|ui| {
            if self.pending() {
                if self.discard {
                    if button(ui, 130., "Ja, verwerfen", false).clicked() {
                        self.reset()
                    }
                    if ui.button("Weiterarbeiten").clicked() {
                        self.discard = false;
                    }
                } else {
                    if button(ui, 105., "Abbrechen", false).clicked() {
                        self.discard = true
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.trial.is_some() {
                            if button(ui, 179., "Beleg übernehmen", true).clicked() {
                                if let Err(e) = self.accept(p) {
                                    self.error(e)
                                }
                            } else if button(ui, 122., "Korrigieren", false).clicked() {
                                self.trial = None;
                                self.note.clear();
                            }
                        } else if button(ui, 155., "Beleg prüfen", true).clicked() {
                            match self.edit.as_ref().unwrap().preview(p) {
                                Ok(q) => {
                                    self.trial = Some(q);
                                    self.note.clear()
                                }
                                Err(e) => self.error(e),
                            }
                        }
                    });
                }
            } else {
                if button(
                    ui,
                    121.,
                    if self.origin {
                        "Zum Aufmaß"
                    } else {
                        "Zum Plan"
                    },
                    false,
                )
                .clicked()
                {
                    *close = true
                }
                if ui.button("Bericht …").clicked() {
                    if let Some(dir) = rfd::FileDialog::new()
                        .set_title("Eigenschaften und Einzelbelege als CSV und JSON")
                        .pick_folder()
                    {
                        match bericht::files(p, self.id).and_then(|files| {
                            crate::ausgabe::save_folder(
                                &dir,
                                &format!("Quellen-{}", self.id),
                                files,
                            )
                        }) {
                            Ok(path) => {
                                self.note = format!("Gespeichert in {}", path.display());
                                self.bad = false;
                            }
                            Err(e) => self.error(e),
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 141., "Beleg ergänzen", true).clicked() {
                        let mode = if self.current().field.allows_distance() {
                            Mode::Observe
                        } else {
                            Mode::Assume
                        };
                        self.begin(p, mode);
                    }
                    if Edit::eligible(self.current())
                        && button(ui, 153., "Maß übernehmen", false).clicked()
                    {
                        self.begin(p, Mode::Change)
                    }
                });
            }
        });
    }
}
impl Plan {
    pub(crate) fn open_sources(&mut self, id: Option<u32>) {
        if self.job.is_some()
            || self.proposal.is_some()
            || self.group_active()
            || self.bau.inputs.is_some()
        {
            self.note("Die laufende Bearbeitung zuerst abschließen.", false);
            return;
        }
        let id = id.or_else(|| {
            self.doc
                .items
                .iter()
                .find(|x| x.kind == Kind::Wall)
                .map(|i| i.id)
        });
        let Some(id) = id else {
            self.note(
                "Zuerst eine Wand, eine Öffnung oder eine Strecke wählen.",
                false,
            );
            return;
        };
        let e = match Editor::new(self, id) {
            Ok(q) => q,
            Err(e) => {
                self.note(e, false);
                return;
            }
        };
        let ix = self.book.level(id);
        if ix != self.book.index() && !self.switch_floor(ix) {
            return;
        }
        self.select(Some(id));
        self.sources = e;
    }
    pub(crate) fn sources_ui(&mut self, c: &Context) {
        let mut e = std::mem::take(&mut self.sources);
        let mut scan = false;
        let mut close = false;
        let modal = crate::bereich::show(c, eframe::egui::Id::new("Bauteilquellen"), |ui| {
            let w = crate::bereich::breite(c, 530.);
            let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Bauteilquellen"), 212., 171.);
            ui.set_width(w);
            let h = if self.book.stock.contains(&self.book, e.id) {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!e.pending(), Button::new("Mit Scan prüfen"))
                        .clicked()
                    {
                        scan = true
                    }
                    ui.label(
                        txt("Mit gemessener Fläche verknüpft · Aufbau offen")
                            .color(SUB)
                            .size(12.5),
                    );
                });
                ui.separator();
                h - 42.
            } else {
                h
            };
            ui.add_enabled_ui(!e.discard, |ui| e.body(ui, self, w, h));
            e.foot(ui, self, &mut close);
        });
        if scan {
            self.stock_check(c, e.id);
            return;
        }
        if !close && modal.should_close() {
            if e.pending() {
                e.discard = !e.discard
            } else {
                close = true
            }
        }
        if close {
            if find(&self.doc, e.id).is_some() {
                self.select(Some(e.id))
            }
            if e.origin {
                self.open_survey()
            }
        } else {
            self.sources = e
        }
    }
    pub(crate) fn sources_from_survey(&mut self, id: Option<u32>) {
        self.open_sources(id);
        if self.sources.open {
            self.sources.origin = true
        } else {
            self.open_survey()
        }
    }
}

pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    if k == 44 {
        p.bridges = Default::default();
        let (d, b) = crate::wohnhaus::project()?;
        p.show_residence(d, b);
        p.open_sources(Some(122));
        if !p.sources.open {
            return Err(BAD.into());
        }
    } else if k == 45 {
        let mut e = std::mem::take(&mut p.sources);
        e.focus = e
            .data
            .iter()
            .position(|q| q.field == Property::Core)
            .ok_or(BAD)?;
        e.begin(p, Mode::Assume);
        e.edit.as_mut().unwrap().note =
            "Übung · Mauerwerk unter dem Putz vermutet. Aufbau an der Laibung prüfen.".to_string();
        e.trial = Some(e.edit.as_ref().unwrap().preview(p)?);
        p.sources = e;
    } else if k == 46 {
        let mut e = std::mem::take(&mut p.sources);
        e.accept(p)?;
        e.begin(p, Mode::Confirm);
        e.edit.as_mut().unwrap().note =
            "Übung · Musteröffnung im EG, Blatt 5, Bild 03. Tragschicht aus Mauerwerk.".into();
        e.trial = Some(e.edit.as_ref().unwrap().preview(p)?);
        e.accept(p)?;
        e.log = true;
        p.sources = e;
    } else {
        let mut e = Editor::new(p, 122)?;
        e.begin(p, Mode::Change);
        e.trial = Some(e.edit.as_ref().unwrap().preview(p)?);
        p.sources = e;
    }
    Ok(())
}
