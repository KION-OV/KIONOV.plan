use super::*;
use crate::{
    app::{bold, sem, txt, INK, RED, SOFT, SUB, TEAL},
    detail_ui::button,
    kern::{Kind, Pt},
};
use eframe::egui::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    task: Option<Box<super::versatz::Sheet>>,
    redo: bool,
    number: usize,
    detail: bool,
    loaded: Option<[u64; 2]>,
    rows: Vec<Row>,
    fields: Vec<(String, String)>,
    error: String,
}
#[derive(Default)]
struct Row {
    level: usize,
    pair: [Option<usize>; 2],
}
fn kind(k: Kind) -> &'static str {
    crate::app::name(k)
}
fn mm(v: f64) -> String {
    let n = if v.abs() < 0.000005 { 0. } else { v * 1000. };
    format!("{n:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn point(p: Pt) -> String {
    format!("{} / {}", mm(p.x), mm(p.y))
}
fn desc(old: Option<&Item>, now: Option<&Item>) -> String {
    let line = |v: &Item| format!("A  {}    ·    B  {}", point(v.a), point(v.b));
    match (old, now) {
        (Some(a), Some(b)) => {
            let mut rows = vec![];
            let delta = b.a - a.a;
            if (a.a != b.a || a.b != b.b) && (b.b - a.b).dist(delta) < 1e-8 {
                let v = if delta.x.abs() < 1e-8 {
                    format!("Y    {}  →  {}", mm(a.a.y), mm(b.a.y))
                } else if delta.y.abs() < 1e-8 {
                    format!("X    {}  →  {}", mm(a.a.x), mm(b.a.x))
                } else {
                    format!("A    {}  →  {}", point(a.a), point(b.a))
                };
                rows.push(format!(
                    "{v}     ·     Versatz {} mm",
                    mm(delta.x.hypot(delta.y))
                ));
            } else {
                if a.a != b.a {
                    rows.push(format!("A    {}  →  {}", point(a.a), point(b.a)))
                }
                if a.b != b.b {
                    rows.push(format!("B    {}  →  {}", point(a.b), point(b.b)))
                }
            }
            for (name, x, y) in [
                (
                    if a.kind.is_opening() {
                        "Breite"
                    } else {
                        "Länge"
                    },
                    a.a.dist(a.b),
                    b.a.dist(b.b),
                ),
                ("Höhe", a.height, b.height),
                ("Brüstung", a.sill, b.sill),
                ("Dicke", a.thick, b.thick),
            ] {
                if (x - y).abs() > 1e-9 {
                    rows.push(format!("{name}    {}  →  {} mm", mm(x), mm(y)))
                }
            }
            if a.back_swing != b.back_swing {
                rows.push("Öffnungsrichtung am Bandpunkt gewechselt".into())
            }
            if a.host != b.host {
                rows.push(format!("Wand    #{}  →  #{}", a.host, b.host))
            }
            if a.kind != b.kind {
                rows.push(format!("Art    {}  →  {}", kind(a.kind), kind(b.kind)))
            }
            if rows.is_empty() {
                rows.push("Reihenfolge oder Kennung geändert".into())
            }
            rows.join("    ·    ")
        }
        (Some(x), None) => format!("Entfernt    ·    {}", line(x)),
        (None, Some(x)) => format!("Neu    ·    {}", line(x)),
        _ => String::new(),
    }
}
fn draw_pair(ui: &mut Ui, a: &Item, b: &Item) {
    if a.a == b.a && a.b == b.b {
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 4., 82.), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 5., Color32::from_rgb(243, 247, 250));
    let delta = b.a - a.a;
    let u = if a.a.dist(a.b) > 1e-8 {
        (a.b - a.a) * (1. / a.a.dist(a.b))
    } else {
        Pt::new(1., 0.)
    };
    let scalar = |v: Pt| {
        let v = v - a.a;
        v.x * u.x + v.y * u.y
    };
    let xs = [0., scalar(a.b), scalar(b.a), scalar(b.b)];
    let lo = xs.into_iter().fold(0., f64::min);
    let hi = xs.into_iter().fold(0., f64::max);
    if hi - lo < 1e-7 {
        return;
    }
    let start = r.left() + 86.;
    let right = r.right() - 25.;
    let px = |v: f64| start + (right - start) * ((v - lo) / (hi - lo)) as f32;
    for (name, offset, first, last, color) in [
        ("Vorher", 25., xs[0], xs[1], SUB),
        ("Danach", 58., xs[2], xs[3], TEAL),
    ] {
        let y = r.top() + offset;
        p.text(
            pos2(r.left() + 11., y),
            Align2::LEFT_CENTER,
            name,
            sem(12.),
            color,
        );
        p.line_segment(
            [pos2(start - 10., y), pos2(right + 10., y)],
            Stroke::new(1.0_f32, Color32::from_rgb(187, 203, 212)),
        );
        p.line_segment(
            [pos2(px(first), y), pos2(px(last), y)],
            Stroke::new(4.0_f32, color),
        );
        for x in [px(first), px(last)] {
            p.line_segment(
                [pos2(x, y - 7.), pos2(x, y + 7.)],
                Stroke::new(2.0_f32, color),
            );
        }
    }
    for k in 0..2 {
        p.line_segment(
            [
                pos2(px(xs[k]), r.top() + 31.),
                pos2(px(xs[k + 2]), r.top() + 52.),
            ],
            Stroke::new(1.0_f32, TEAL),
        );
    }
    if delta.x.hypot(delta.y) > 1e-8 {
        p.text(
            pos2((start + right) * 0.5, r.center().y),
            Align2::CENTER_CENTER,
            format!("Versatz   {} mm", mm(delta.x.hypot(delta.y))),
            sem(12.),
            INK,
        );
    }
}
impl Editor {
    fn select<'a>(&self, p: &'a Plan) -> Option<&'a Step> {
        let stack = if self.redo { &p.future } else { &p.back };
        stack.iter().rev().nth(self.number)
    }
    fn fill(&mut self, s: &Step) {
        if self.loaded == Some(s.revisions) {
            return;
        }
        self.loaded = Some(s.revisions);
        self.rows.clear();
        self.fields = s.meta.details();
        for (k, l) in s.levels.iter().enumerate() {
            let mut common = BTreeMap::new();
            for (i, v) in l.changes[0].iter().enumerate() {
                common.insert(v.token.as_str(), self.rows.len());
                self.rows.push(Row {
                    level: k,
                    pair: [Some(i), None],
                })
            }
            for (i, v) in l.changes[1].iter().enumerate() {
                if let Some(&j) = common.get(v.token.as_str()) {
                    self.rows[j].pair[1] = Some(i)
                } else {
                    self.rows.push(Row {
                        level: k,
                        pair: [None, Some(i)],
                    })
                }
            }
        }
    }
    fn list(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        let n = p.back.len() + p.future.len();
        if n == 0 {
            ui.label(txt("Seit dem Öffnen wurde noch nichts geändert."));
            return;
        }
        ScrollArea::vertical()
            .id_salt("Schritte")
            .max_height(h)
            .auto_shrink([false, false])
            .show_rows(ui, 51., n, |ui, r| {
                for j in r {
                    let redo = j >= p.back.len();
                    let pos = if redo { j - p.back.len() } else { j };
                    let s = if redo {
                        p.future.iter().rev().nth(pos)
                    } else {
                        p.back.iter().rev().nth(pos)
                    }
                    .unwrap();
                    let current = self.redo == redo && self.number == pos;
                    let (r, response) = ui
                        .allocate_exact_size(vec2(ui.available_width() - 6., 51.), Sense::click());
                    let pen = ui.painter_at(r);
                    if current || response.hovered() {
                        pen.rect_filled(r, 4., SOFT);
                    }
                    if current {
                        pen.rect_filled(Rect::from_min_size(r.min, vec2(3., r.height())), 3., TEAL);
                    }
                    let x = r.left() + 12.;
                    let tag = if redo {
                        "Zurückgenommen"
                    } else if pos == 0 {
                        "Zuletzt geändert"
                    } else {
                        "Angewandt"
                    };
                    pen.text(
                        pos2(x, r.top() + 13.),
                        Align2::LEFT_CENTER,
                        format!(
                            "{}    ·    {tag}{}",
                            s.revisions[1],
                            if s.agent.is_some() { "    ·    Agent" } else { "" }
                        ),
                        sem(12.),
                        if current { TEAL } else { SUB },
                    );
                    let count = s.row_count();
                    let label = match count {
                        0 => s
                            .meta
                            .labels()
                            .first()
                            .copied()
                            .unwrap_or("Projektdaten")
                            .into(),
                        1 => "Ein Bauteil".to_string(),
                        _ => format!(
                            "{count} Bauteile    ·    {} {}",
                            s.levels.len(),
                            if s.levels.len() == 1 {
                                "Geschoss"
                            } else {
                                "Geschosse"
                            }
                        ),
                    };
                    pen.text(
                        pos2(x, r.top() + 34.),
                        Align2::LEFT_CENTER,
                        label,
                        sem(14.),
                        INK,
                    );
                    if response.clicked() {
                        self.redo = redo;
                        self.number = pos;
                        self.detail = true;
                        self.error.clear()
                    }
                }
            });
    }
    fn details(&mut self, ui: &mut Ui, p: &Plan, h: f32) {
        let Some(s) = self.select(p) else {
            ui.label(txt(
                "Nach der ersten Übernahme stehen hier die geänderten Felder.",
            ));
            return;
        };
        self.describe(ui, s, h)
    }
    pub(super) fn forget(&mut self) {
        self.loaded = None;
        self.fields.clear();
        self.rows.clear()
    }
    pub(super) fn describe(&mut self, ui: &mut Ui, s: &Step, h: f32) {
        self.fill(s);
        let y = ui.cursor().min.y;
        ui.horizontal(|ui| {
            ui.label(bold(
                format!("Stand {}  →  {}", s.revisions[0], s.revisions[1]),
                16.,
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(txt("Maße in mm   ·   X / Y"));
            });
        });
        if h > 253. {
            if let Some(row) = self.rows.first() {
                let v = &s.levels[row.level];
                if let [Some(a), Some(b)] = row.pair {
                    let a = &v.changes[0][a].part;
                    let b = &v.changes[1][b].part;
                    if a.a.dist(a.b) > 1e-7
                        && a.kind.is_opening()
                        && a.host == b.host
                        && ((a.b.x - a.a.x) * (b.a.y - a.a.y) - (a.b.y - a.a.y) * (b.a.x - a.a.x))
                            .abs()
                            < 1e-8
                    {
                        let text = format!(
                            "{}    ·    {} #{}    ·    Lage auf der Wandachse",
                            v.name[0],
                            kind(a.kind),
                            a.id
                        );
                        ui.label(txt(text));
                        draw_pair(ui, a, b)
                    }
                }
            }
        }
        let labels = s.meta.labels();
        if !labels.is_empty() {
            let msg = labels.join("  ·  ");
            ui.add_sized(
                vec2(ui.available_width(), 21.),
                Label::new(txt(&msg).color(TEAL)).truncate(),
            )
            .on_hover_text(msg);
        }
        ui.separator();
        let left = (h - (ui.cursor().min.y - y) - 2.).max(60.);
        if self.rows.is_empty() && self.fields.is_empty() {
            ui.label(txt("Die Zeichnungsgeometrie ist unverändert."));
        } else {
            ScrollArea::vertical()
                .id_salt(("Schrittdaten", s.revisions))
                .max_height(left)
                .auto_shrink([false, false])
                .show_rows(ui, 61., self.rows.len() + self.fields.len(), |ui, range| {
                    for ix in range {
                        if ix >= self.rows.len() {
                            let (title, body) = &self.fields[ix - self.rows.len()];
                            let (area, response) = ui.allocate_exact_size(
                                vec2(ui.available_width() - 5., 61.),
                                Sense::hover(),
                            );
                            let p = ui.painter_at(area);
                            let trim = |s: &str| {
                                let n = ((area.width() - 15.) / 8.2).max(16.) as usize;
                                let text = s.replace(['\r', '\n'], " ");
                                if text.chars().count() > n {
                                    text.chars().take(n).collect::<String>() + "…"
                                } else {
                                    text
                                }
                            };
                            p.text(
                                area.left_top() + vec2(4., 15.),
                                Align2::LEFT_CENTER,
                                trim(title),
                                sem(13.),
                                INK,
                            );
                            p.text(
                                area.left_top() + vec2(4., 38.),
                                Align2::LEFT_CENTER,
                                trim(body),
                                sem(13.),
                                TEAL,
                            );
                            p.line_segment(
                                [area.left_bottom(), area.right_bottom()],
                                Stroke::new(1.0_f32, Color32::from_gray(230)),
                            );
                            response.on_hover_text(format!("{title}\n{body}"));
                            continue;
                        }
                        let r = &self.rows[ix];
                        let v = &s.levels[r.level];
                        let a = r.pair[0].map(|i| &v.changes[0][i].part);
                        let b = r.pair[1].map(|i| &v.changes[1][i].part);
                        let id = b.or(a).unwrap();
                        let key = if let Some(i) = r.pair[1] {
                            &v.changes[1][i].token
                        } else {
                            &v.changes[0][r.pair[0].unwrap()].token
                        };
                        let title = format!(
                            "{}   ·   {} #{}{}",
                            v.name[usize::from(b.is_some())],
                            kind(id.kind),
                            id.id,
                            if id.host == 0 {
                                String::new()
                            } else {
                                format!("   ·   Wand #{}", id.host)
                            }
                        );
                        let value = desc(a, b);
                        let (area, response) = ui.allocate_exact_size(
                            vec2(ui.available_width() - 5., 61.),
                            Sense::hover(),
                        );
                        let painter = ui.painter_at(area);
                        painter.text(
                            area.left_top() + vec2(4., 15.),
                            Align2::LEFT_CENTER,
                            title,
                            sem(13.),
                            INK,
                        );
                        let mut short = value.clone();
                        let limit = ((area.width() - 15.) / 8.2).max(16.) as usize;
                        if value.chars().count() > limit {
                            short = value.chars().take(limit).collect::<String>() + "…";
                        }
                        painter.text(
                            area.left_top() + vec2(4., 38.),
                            Align2::LEFT_CENTER,
                            short,
                            sem(13.),
                            TEAL,
                        );
                        painter.line_segment(
                            [area.left_bottom(), area.right_bottom()],
                            Stroke::new(1.0_f32, Color32::from_gray(230)),
                        );
                        response.on_hover_text(format!("{value}\nKennung   {key}"));
                    }
                });
        }
    }
}
impl Editor {
    pub(crate) fn editing_moves(&self) -> bool {
        self.open && self.task.is_some()
    }
    pub(crate) fn dictating(&self) -> bool {
        self.task.as_ref().is_some_and(|t| t.voice)
    }
    pub(crate) fn transcript(&mut self, r: Result<String, String>) {
        if let Some(t) = &mut self.task {
            t.voice_received(r)
        }
    }
    #[cfg(test)]
    pub(crate) fn checking(&self) -> bool {
        self.task.as_ref().is_some_and(|t| t.is_busy())
    }
}
impl Plan {
    pub(crate) fn open_moves(&mut self, input: &str) {
        self.open_journal();
        if !self.journal.open {
            return;
        }
        match super::versatz::Sheet::open(self, input) {
            Ok(m) => self.journal.task = Some(Box::new(m)),
            Err(e) => {
                self.journal = Default::default();
                self.note(e, true)
            }
        }
    }
    pub(crate) fn open_journal(&mut self) {
        if self.proposal.is_some()
            || self.drag.is_some()
            || self.bau.inputs.is_some()
            || self.group_active()
            || self
                .edit
                .as_ref()
                .is_some_and(|i| crate::app::find(&self.doc, i.id) != Some(i))
        {
            self.note("Bitte zuerst die aktuelle Bearbeitung abschließen.", false);
            return;
        }
        self.journal = Editor {
            open: true,
            redo: self.back.is_empty() && !self.future.is_empty(),
            ..Default::default()
        };
    }
    pub(crate) fn journal_ui(&mut self, c: &Context) {
        let mut v = std::mem::take(&mut self.journal);
        if let Some(mut q) = v.task.take() {
            if q.show(c, self, &mut v) {
                v.task = Some(q);
                self.journal = v
            }
            return;
        }
        let mut moves = false;
        let mut close = false;
        let mut change = false;
        let modal = crate::bereich::show(c, eframe::egui::Id::new("Änderungsverlauf"), |ui| {
            let w = crate::bereich::breite(c, 495.);
            let h = crate::bereich::hoehe(c, eframe::egui::Id::new("Änderungsverlauf"), 238., 159.);
            let wide = w >= 778.;
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.label(crate::bereich::titel(c, "Änderungsverlauf"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(bold(format!("Stand {}", self.revision.current()), 14.).color(TEAL));
                    ui.label(txt("Diese Sitzung"));
                });
            });
            ui.separator();
            if wide {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(255., h), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(255.);
                        ui.set_min_height(h);
                        v.list(ui, self, h)
                    });
                    let (sep, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                    ui.painter().rect_filled(sep, 0, Color32::from_gray(224));
                    ui.allocate_ui_with_layout(
                        vec2(w - 285., h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(w - 285.);
                            ui.set_min_height(h);
                            v.details(ui, self, h)
                        },
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut v.detail, false, "Schritte");
                    ui.selectable_value(&mut v.detail, true, "Änderungen");
                });
                ui.allocate_ui(vec2(w, h - 31.), |ui| {
                    ui.set_min_height(h - 31.);
                    if v.detail {
                        v.details(ui, self, h - 31.)
                    } else {
                        v.list(ui, self, h - 31.)
                    }
                });
            }
            ui.separator();
            let message = if !v.error.is_empty() {
                v.error.clone()
            } else if v.number > 0 {
                "Zuerst den letzten Schritt zurücknehmen oder wiederholen.".into()
            } else {
                format!(
                    "{} angewandt   ·   {} zurückgenommen   ·   Bis zu 100 Schritte je Sitzung",
                    self.back.len(),
                    self.future.len()
                )
            };
            ui.add_sized(
                vec2(w - 6., 22.),
                Label::new(txt(&message).color(if v.error.is_empty() { SUB } else { RED }))
                    .truncate(),
            )
            .on_hover_text(message);
            ui.horizontal(|ui| {
                if button(ui, 107., "Zum Plan", false).clicked() {
                    close = true
                }
                if ui.button("Öffnungen versetzen").clicked() {
                    moves = true
                }
                if (wide || v.detail) && v.select(self).is_some() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(v.number == 0 && self.proposal.is_none(), |ui| {
                            let title = if v.redo {
                                "Schritt wiederholen"
                            } else {
                                "Schritt zurücknehmen"
                            };
                            if button(ui, 191., title, true).clicked() {
                                change = true
                            }
                        })
                    });
                }
            });
        });
        if moves {
            self.open_moves("");
            return;
        }
        if change && v.number == 0 {
            let before = self.revision.current();
            self.history(v.redo);
            if self.revision.current() != before {
                v.redo = !v.redo;
                v.error.clear()
            } else {
                v.error = "Stand geändert. Der Schritt konnte nicht ausgeführt werden.".into()
            }
        }
        if !(close || modal.should_close()) {
            self.journal = v
        }
    }
}
pub(crate) fn screen(p: &mut Plan, k: usize) -> Result<(), String> {
    match k {
        63 => {
            let (d, b) = crate::wohnhaus::project()?;
            p.show_residence(d, b);
            p.perspective = false;
            super::probe::windows(p, 0.175)?;
            p.open_journal();
            p.journal.detail = true
        }
        69 | 70 => {
            let (d, b) = crate::wohnhaus::project()?;
            p.show_residence(d, b);
            p.perspective = false;
            p.open_journal();
            p.journal.task = Some(Box::new(super::versatz::Sheet::exercise(p, k == 70)?));
        }
        64 => {
            p.history(false);
            p.open_journal();
            p.journal.detail = true
        }
        _ => {}
    }
    Ok(())
}
