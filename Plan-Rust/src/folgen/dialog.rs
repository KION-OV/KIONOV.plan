use super::berechnung::{Analysis, Pair};
use super::*;
use crate::{
    app::{bold, txt, INK, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::*;
mod bild;
mod werte;
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    work: Option<Box<Review>>,
    pub(crate) hint: Option<(u32, bool)>,
}
struct Review {
    report: Analysis,
    row: usize,
    focus: Option<u32>,
    tab: u8,
    detail: bool,
    confirm: Option<bool>,
    note: String,
    bad: bool,
    show: Option<Drawing>,
}
fn n(x: f64, d: usize) -> String {
    let x = if x.abs() < 0.5 * 10f64.powi(-(d as i32)) {
        0.
    } else {
        x
    };
    format!("{x:.d$}").replace('.', ",")
}
fn mm(x: f64) -> String {
    let full = n(x * 1000., 2);
    full.trim_end_matches('0').trim_end_matches(',').to_string()
}
impl Review {
    fn start(p: &Plan, scope: Scope, focus: Option<u32>) -> R<Self> {
        let report = Analysis::scan(&p.doc, &p.book, scope)?;
        if report.rows.is_empty() {
            return Err("In diesem Bereich gibt es noch keine Wand.".into());
        }
        let row = Scope::active(&p.doc, &p.book, focus)
            .and_then(|id| report.rows.iter().position(|q| q.shown().id() == id))
            .unwrap_or(0);
        let mut a = Self {
            report,
            row,
            focus,
            tab: 0,
            detail: false,
            confirm: None,
            note: String::new(),
            bad: false,
            show: None,
        };
        a.pick(row, focus);
        Ok(a)
    }
    fn pick(&mut self, row: usize, focus: Option<u32>) {
        self.row = row;
        let current = &self.report.rows[row];
        let holes = &current.shown().shape.holes;
        self.focus = focus
            .filter(|id| holes.iter().any(|o| o.item.id == *id))
            .or_else(|| current.change.openings.first().copied())
            .or_else(|| holes.first().map(|o| o.item.id));
    }
    fn reload(&mut self, p: &Plan, scope: Scope, keep: bool) {
        let w = self.report.rows[self.row].shown();
        let fallback = self.focus.unwrap_or(w.id());
        match Self::start(p, scope, Some(fallback)) {
            Ok(mut a) => {
                if !keep && !a.report.rows[a.row].dirty() && a.report.dirty() > 0 {
                    a.pick(0, None)
                }
                a.tab = self.tab;
                a.detail = self.detail;
                *self = a;
            }
            Err(e) => {
                self.bad = true;
                self.note = e;
            }
        }
    }
    fn header(&mut self, ui: &mut Ui, p: &Plan, narrow: bool) {
        let s = &self.report.rows[self.row];
        let mut next = self.report.scope.clone();
        ui.horizontal(|ui| {
            ui.label(bold("Änderungsfolgen", if narrow { 17. } else { 19. }));
            let label = match &next {
                Scope::Project => "Projekt",
                Scope::Level(_) => "Geschoss",
                Scope::Wing(_) => "Gebäudeteil",
                Scope::Wall(_) => "Einzelne Wand",
            };
            ComboBox::from_id_salt("Wandumfang")
                .width(134.)
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut next, Scope::Wall(s.key.clone()), "Einzelne Wand");
                    if let Some((id, _)) = &s.shown().at.group {
                        ui.selectable_value(&mut next, Scope::Wing(id.clone()), "Gebäudeteil");
                    }
                    ui.selectable_value(
                        &mut next,
                        Scope::Level(s.shown().at.storey.clone()),
                        "Geschoss",
                    );
                    ui.selectable_value(&mut next, Scope::Project, "Projekt");
                });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if narrow {
                    ui.selectable_value(&mut self.detail, true, "Werte");
                    ui.selectable_value(&mut self.detail, false, "Übersicht");
                } else {
                    ui.label(txt(format!(
                        "{} zu prüfen   ·   {} neu berechnet   ·   {} wiederverwendet",
                        self.report.dirty(),
                        self.report.calculated(),
                        self.report.reused()
                    )));
                }
            });
        });
        if next != self.report.scope {
            self.reload(p, next, false);
        }
        ui.separator();
    }
    fn overview(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let r = &self.report.rows[self.row];
        let plot = if self.report.rows.len() == 1 {
            (h - 66.).clamp(125., 350.)
        } else {
            (h * 0.52).clamp(126., 288.)
        };
        if h >= 270. {
            bild::draw(ui, r, w - 5., plot, &mut self.focus);
        }
        let s = r.shown();
        let delta = match (r.old(), &r.current) {
            (Some(a), Some(b)) if (b.net - a.net).abs() > 1e-8 => {
                format!("Δ {} m²", n(b.net - a.net, 4))
            }
            (Some(_), Some(_)) => "Netto gleich".into(),
            (Some(_), None) => "Wand entfernt".into(),
            _ => "Erstprüfung".into(),
        };
        ui.horizontal(|ui| {
            ui.label(bold(format!("{} m² netto", n(s.net, 4)), 15.).color(TEAL));
            ui.label(txt(delta));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(txt(format!("{} Wände", self.report.rows.len())));
            });
        });
        if self.report.rows.len() == 1 {
            ui.label(txt(format!(
                "{}   ·   Wand #{}    ·    {}",
                s.at.name,
                s.id(),
                r.title()
            )));
            if !s.shape.holes.is_empty() {
                ui.label(txt("Eine Öffnung anklicken, um ihre Maße zu vergleichen."));
            }
            return;
        }
        let mut choose = None;
        ScrollArea::vertical()
            .id_salt("BetroffeneWände")
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .show_rows(ui, 27., self.report.rows.len(), |ui, range| {
                for i in range {
                    let item = &self.report.rows[i];
                    let a = item.shown();
                    let (r, resp) = ui
                        .allocate_exact_size(vec2(ui.available_width() - 8., 27.), Sense::click());
                    let pa = ui.painter_at(r);
                    if resp.hovered() || i == self.row {
                        pa.rect_filled(r, 2., crate::app::SOFT);
                    }
                    if i == self.row {
                        pa.rect_filled(Rect::from_min_size(r.min, vec2(3., 27.)), 2., TEAL);
                    }
                    let text = |fraction: f32, value: String, color: Color32| {
                        pa.text(
                            pos2(r.left() + 9. + fraction * r.width(), r.center().y),
                            Align2::LEFT_CENTER,
                            value,
                            crate::app::sem(12.),
                            color,
                        );
                    };
                    text(0., format!("#{}", a.id()), INK);
                    let name = if a.at.name.chars().count() > 9 {
                        format!("{}…", a.at.name.chars().take(8).collect::<String>())
                    } else {
                        a.at.name.clone()
                    };
                    text(0.18, name, SUB);
                    text(
                        0.38,
                        item.title().into(),
                        if item.dirty() { TEAL } else { SUB },
                    );
                    pa.text(
                        r.right_center() - vec2(8., 0.),
                        Align2::RIGHT_CENTER,
                        format!("{} m²", n(a.net, 3)),
                        FontId::proportional(12.),
                        INK,
                    );
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        choose = Some(i)
                    }
                }
            });
        if let Some(q) = choose {
            self.pick(q, None)
        }
    }
    fn body(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32) {
        let narrow = w < 861.;
        self.header(ui, p, narrow);
        let left = if narrow { w } else { (w * 0.51).max(447.) };
        ui.horizontal_top(|ui| {
            if !narrow || !self.detail {
                ui.allocate_ui_with_layout(vec2(left, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(left);
                    ui.set_height(h);
                    self.overview(ui, left, h);
                });
            }
            if !narrow || self.detail {
                let b = ui.available_width();
                ui.allocate_ui_with_layout(vec2(b, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(b);
                    ui.set_height(h);
                    werte::detail(
                        ui,
                        &self.report.rows[self.row],
                        &mut self.tab,
                        &mut self.focus,
                        &mut self.show,
                    );
                });
            }
        });
        ui.separator();
    }
    fn foot(&mut self, ui: &mut Ui, p: &mut Plan, w: f32, close: &mut bool) {
        let a = &self.report;
        let row = &a.rows[self.row];
        if let Some(all) = self.confirm {
            let count = if all { a.dirty() } else { 1 };
            let text = if all {
                format!("{count} geänderte Wandstände im gewählten Bereich")
            } else {
                format!("den Stand der Wand #{} ({})", row.shown().id(), row.title())
            };
            ui.label(txt(format!("{} übernehmen? Der bisherige Vergleichsstand wird ersetzt. Keine Planfreigabe.",first(&text))).color(INK));
            let mut ok = false;
            ui.horizontal(|ui| {
                if button(ui, 126., "Abbrechen", false).clicked() {
                    self.confirm = None;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ok = button(ui, 187., "Stand bestätigen", true).clicked();
                });
            });
            if ok {
                self.confirm = None;
                match a.apply(p, if all { None } else { Some(&row.key) }) {
                    Ok(n) => {
                        let scope = a.scope.clone();
                        if row.current.is_none() && n == a.rows.len() {
                            *close = true;
                            p.note("Entfernte Wandstände aus dem Vergleich genommen.", false);
                            return;
                        }
                        self.reload(p, scope, true);
                        self.bad = false;
                        self.note=format!("Bestätigte Wandstände    {n}   ·   Strg+Z im Plan nimmt den Schritt zurück.");
                    }
                    Err(e) => {
                        self.note = e;
                        self.bad = true;
                    }
                }
            }
        } else {
            let height = 23.;
            let info = if self.note.is_empty() && w >= 861. {
                "Interner Vergleich. Eine Bestätigung ändert weder die Zeichnung noch freigegebene Planblätter.".to_owned()
            } else if self.note.is_empty() {
                format!("{} zu prüfen    ·    {} neu berechnet    ·    {} wiederverwendet    ·    Interner Vergleich",a.dirty(),a.calculated(),a.reused())
            } else {
                self.note.clone()
            };
            ui.add_sized(
                vec2(w - 5., height),
                Label::new(txt(&info).color(if self.bad { RED } else { SUB })).truncate(),
            )
            .on_hover_text(info);
            ui.horizontal(|ui| {
                if button(ui, 100., "Zum Plan", false).clicked() {
                    *close = true;
                }
                if ui.button("Bericht …").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Vergleich der gewählten Wände als CSV und JSON")
                        .pick_folder()
                    {
                        match bericht::files(a)
                            .and_then(|v| crate::ausgabe::save_folder(&path, "Aenderungsfolgen", v))
                        {
                            Ok(v) => {
                                self.note = format!("Gespeichert in {}", v.display());
                                self.bad = false;
                            }
                            Err(e) => {
                                self.note = e;
                                self.bad = true;
                            }
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if a.rows.len() > 1
                        && a.dirty() > 0
                        && button(ui, 134., "Bereich prüfen", true).clicked()
                    {
                        self.confirm = Some(true);
                    }
                    if row.dirty() && button(ui, 127., "Wand prüfen", a.rows.len() == 1).clicked()
                    {
                        self.confirm = Some(false);
                    }
                });
            });
        }
    }
}
fn first(t: &str) -> String {
    let mut chars = t.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}
impl Plan {
    pub(crate) fn impact_label(&mut self, id: u32) -> &'static str {
        let dirty = if self.book.results.is_empty() {
            false
        } else if let Some((_, flag)) = self.impact.hint.filter(|t| t.0 == id) {
            flag
        } else {
            let found = Scope::active(&self.doc, &self.book, Some(id)).is_some_and(|host| {
                let k = key(&self.book, host);
                self.book.results.get(&k).is_some()
                    && Analysis::scan(&self.doc, &self.book, Scope::Wall(k))
                        .is_ok_and(|r| r.dirty() > 0)
            });
            self.impact.hint = Some((id, found));
            found
        };
        if dirty {
            "Änderungsfolgen prüfen"
        } else {
            "Änderungsfolgen"
        }
    }
    pub(crate) fn open_impact(&mut self) {
        if self.proposal.is_some()
            || self.group_active()
            || self.bau.inputs.is_some()
            || self
                .edit
                .as_ref()
                .is_some_and(|i| find(&self.doc, i.id) != Some(i))
        {
            self.note("Bitte zuerst die aktuelle Bearbeitung abschließen.", false);
            return;
        }
        let scope = Scope::active(&self.doc, &self.book, self.sel)
            .map(|id| Scope::Wall(key(&self.book, id)))
            .unwrap_or_else(|| Scope::Level(self.book.identity.part("storey", self.book.index())));
        match Review::start(self, scope, self.sel) {
            Ok(m) => {
                self.impact = Editor {
                    open: true,
                    work: Some(Box::new(m)),
                    hint: None,
                };
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn impact_ui(&mut self, c: &Context) {
        let Some(mut view) = self.impact.work.take() else {
            self.impact.open = false;
            return;
        };
        let mut close = false;
        let modal = Modal::new(Id::new("Änderungsfolgen")).show(c, |ui| {
            let w = (c.screen_rect().width() - 72.).clamp(520., 1130.);
            let h = (c.screen_rect().height() - 219.).clamp(136., 565.);
            ui.set_width(w);
            ui.add_enabled_ui(view.confirm.is_none(), |ui| view.body(ui, self, w, h));
            view.foot(ui, self, w, &mut close);
        });
        if modal.should_close() {
            if view.confirm.is_some() {
                view.confirm = None
            } else {
                close = true
            }
        }
        if let Some(v) = view.show.take() {
            self.impact = Default::default();
            self.inspect_view(&v);
        } else if close {
            self.impact = Default::default();
        } else {
            self.impact.work = Some(view);
        }
    }
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> R<()> {
    if k == 48 {
        p.sources = Default::default();
        probe::initial(p, false)?;
        probe::all(p)?.apply(p, None)?;
        probe::move_manual(p)?;
        p.perspective = false;
    }
    if k == 49 {
        probe::edit(p, 125, |i| i.b.y += 0.20)?;
    }
    if k == 51 {
        probe::edit(p, 122, |i| i.thick = 0.36)?;
    }
    let mut view = Review::start(p, Scope::Project, Some(125))?;
    view.detail = k == 49 || k == 50;
    view.tab = match k {
        49 => 1,
        50 => 2,
        _ => 0,
    };
    p.impact = Editor {
        open: true,
        work: Some(Box::new(view)),
        hint: None,
    };
    Ok(())
}
