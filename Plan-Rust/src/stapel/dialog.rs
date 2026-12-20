use super::*;
use crate::{
    app::{bold, txt, INK, RED, SOFT, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::{self, Align, Context, Id, Label, Layout, Modal, ScrollArea, Ui};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Editor {
    request: Option<Request>,
    preview: Option<Change>,
    job: Option<Receiver<Result<Change>>>,
    problem: String,
}
impl Editor {
    pub(crate) fn open(&self) -> bool {
        self.request.is_some()
    }
    #[cfg(test)]
    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
    }
    fn begin(&mut self, c: &Context, p: &Plan) {
        let Some(r) = self.request.clone() else {
            return;
        };
        self.problem.clear();
        if let Err(e) = p.stack_ready() {
            self.problem = e;
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = c.clone();
        let d = p.doc.clone();
        let b = p.book.clone();
        let result = std::thread::Builder::new()
            .name("KIONOV Geschossprüfung".into())
            .spawn(move || {
                let _ = tx.send(prepare(d, b, &r));
                ctx.request_repaint();
            });
        if let Err(e) = result {
            self.problem = e.to_string();
            return;
        }
        self.job = Some(rx);
    }
    fn receive(&mut self, c: &Context) {
        if let Some(rx) = self.job.as_ref() {
            let result = match rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err("Die Prüfung wurde unterbrochen.".into())
                }
                Err(mpsc::TryRecvError::Empty) => {
                    c.request_repaint_after(Duration::from_millis(60));
                    return;
                }
            };
            self.job = None;
            match result {
                Ok(change) => self.preview = Some(change),
                Err(e) => self.problem = e,
            }
        }
    }
}
fn level_option(ui: &mut Ui, orig: &House, r: &mut Request) {
    let n = orig.levels.len();
    let mut mode = r.mode;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut mode, Insert, "Einfügen");
        ui.selectable_value(&mut mode, Move, "Verschieben");
        ui.selectable_value(&mut mode, Remove, "Löschen");
    });
    if r.mode != mode {
        r.mode = mode;
        r.destination = if mode == Move { (r.source + 1) % n } else { 0 };
    }
    ui.add_space(12.);
    ui.label(txt(if mode == Insert {
        "Plattenkontur und Aufbau aus"
    } else {
        "Geschoss"
    }));
    let before = r.source;
    egui::ComboBox::from_id_salt("Ausgangsgeschoss")
        .selected_text(levels(orig, r.source))
        .width(262.)
        .show_ui(ui, |ui| {
            for i in (0..n).rev() {
                ui.selectable_value(&mut r.source, i, levels(orig, i));
            }
        });
    if r.source != before {
        r.clear = orig.levels[r.source].clear;
        r.destination = if mode == Move {
            (r.source + 1) % n
        } else {
            r.destination.min(n)
        };
    }
    ui.add_space(10.);
    if mode != Remove {
        let choices: Vec<usize> = (0..n)
            .filter(|i| mode == Insert || *i != r.source)
            .collect();
        let label = |i: usize| match choices.get(i) {
            Some(k) => format!("{} · unter {}", i + 1, orig.name(*k)),
            None if !choices.is_empty() => {
                format!("{} · über {}", i + 1, orig.name(*choices.last().unwrap()))
            }
            _ => "Keine andere Position".into(),
        };
        r.destination = r.destination.min(choices.len());
        ui.label(txt("Position von unten"));
        egui::ComboBox::from_id_salt("Zielgeschoss")
            .selected_text(label(r.destination))
            .width(262.)
            .show_ui(ui, |ui| {
                for j in (0..=choices.len()).rev() {
                    ui.selectable_value(&mut r.destination, j, label(j));
                }
            });
    }
    match mode {
        Insert => {
            ui.add_space(10.);
            ui.label(txt("Name des neuen Geschosses"));
            ui.add(
                egui::TextEdit::singleline(&mut r.name)
                    .char_limit(24)
                    .desired_width(252.)
                    .hint_text("Automatisch aus Lage"),
            );
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.label(txt("Lichte Höhe"));
                ui.add(
                    egui::DragValue::new(&mut r.clear)
                        .suffix(" m")
                        .fixed_decimals(3)
                        .custom_formatter(|n, _| format!("{n:.3}").replace('.', ","))
                        .custom_parser(|s| {
                            s.trim()
                                .replace(',', ".")
                                .parse::<f64>()
                                .ok()
                                .filter(|n| n.is_finite())
                        })
                        .speed(0.005)
                        .range(0.5..=100.),
                );
            });
            ui.add_space(12.);
            ui.label(txt(
                "Ein leerer Grundriss mit eigener Platte. Das EG behält seine Höhe.",
            ));
        }
        Move => {
            ui.add_space(12.);
            ui.label(txt("Geschoss, Grundriss und zugehörige Platte wechseln die Position. Das EG bleibt der feste Höhenbezug."));
        }
        Remove => {
            ui.label(txt("Entfernt Grundriss und Platte nach Prüfung. Den Bezug zum EG und belegte Anschlüsse zuerst klären."));
        }
    }
}
fn view_table(ui: &mut Ui, rows: &[Row], h: f32) {
    ScrollArea::vertical()
        .id_salt("Höhenvergleich")
        .max_height(h)
        .auto_shrink([false, true])
        .show_rows(ui, 30., rows.len(), |ui, range| {
            for j in range {
                let row = &rows[j];
                let (r, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 30.),
                    egui::Sense::hover(),
                );
                let pen = ui.painter();
                if row.focus || response.hovered() {
                    pen.rect_filled(r, 4, SOFT);
                }
                let color = if row.focus { TEAL } else { INK };
                let text = |fraction: f32, value: &str, ink: egui::Color32| {
                    let at = r.left_center() + egui::vec2(fraction * r.width() + 6., 0.);
                    let cell = egui::Rect::from_min_max(
                        egui::pos2(at.x, r.top()),
                        egui::pos2((at.x + 0.33 * r.width() - 8.).min(r.right()), r.bottom()),
                    );
                    pen.with_clip_rect(cell).text(
                        at,
                        egui::Align2::LEFT_CENTER,
                        value,
                        egui::FontId::proportional(13.),
                        ink,
                    );
                };
                text(0., &row.before, if row.focus { color } else { SUB });
                text(0.35, &row.after, color);
                let dz = row.delta.map_or_else(
                    || "–".into(),
                    |v| {
                        if v.abs() < 1e-8 {
                            "±0 mm".into()
                        } else {
                            movement(v)
                        }
                    },
                );
                pen.text(
                    r.right_center() - egui::vec2(6., 0.),
                    egui::Align2::RIGHT_CENTER,
                    &dz,
                    egui::FontId::proportional(13.),
                    color,
                );
                response.on_hover_text(format!(
                    "{} → {} · {} · {} Zeichnungsobjekte",
                    row.before, row.after, dz, row.points
                ));
            }
        });
}
fn current_table(ui: &mut Ui, h: &House, r: &Request, space: f32) {
    let target = if r.mode == Remove {
        r.source
    } else {
        r.destination
    };
    let order = r
        .order(h)
        .unwrap_or_else(|_| (0..h.levels.len()).map(Some).collect());
    ui.horizontal(|ui| {
        ui.label(bold("Reihenfolge", 15.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(txt(format!("{} Ebenen", order.len())));
        });
    });
    ui.add_space(6.);
    ScrollArea::vertical()
        .id_salt("Planvorschau")
        .max_height(space)
        .auto_shrink([false, false])
        .show_rows(ui, 31., order.len(), |ui, range| {
            for offset in range {
                let at = order.len() - offset - 1;
                let source = order[at];
                let title = if let Some(i) = source {
                    h.name(i)
                } else if r.name.trim().is_empty() {
                    "Neues Geschoss".into()
                } else {
                    r.name.trim().to_owned()
                };
                let label = if source.is_none() {
                    "Neu"
                } else if Some(h.datum.ground) == source {
                    "EG-Bezug"
                } else if at == target && r.mode == Move {
                    "Versetzt"
                } else {
                    ""
                };
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 31.),
                    egui::Sense::hover(),
                );
                if source.is_none() || at == target && r.mode == Move {
                    ui.painter().rect_filled(rect, 4, SOFT);
                }
                let font = egui::FontId::proportional(13.);
                ui.painter().text(
                    rect.left_center() + egui::vec2(7., 0.),
                    egui::Align2::LEFT_CENTER,
                    format!("{:02}", at + 1),
                    font.clone(),
                    SUB,
                );
                let mut clip = rect;
                clip.max.x -= 72.;
                ui.painter().with_clip_rect(clip).text(
                    rect.left_center() + egui::vec2(41., 0.),
                    egui::Align2::LEFT_CENTER,
                    &title,
                    font.clone(),
                    INK,
                );
                ui.painter().text(
                    rect.right_center() - egui::vec2(7., 0.),
                    egui::Align2::RIGHT_CENTER,
                    label,
                    font,
                    TEAL,
                );
                response.on_hover_text(title);
            }
        });
}
impl Plan {
    pub(crate) fn edit_stack(&mut self) {
        if let Err(e) = self.stack_ready() {
            self.note(e, true);
            return;
        }
        if let Some(h) = self.book.house.as_ref() {
            self.bau.order = Editor {
                request: Some(Request::new(h)),
                ..Default::default()
            };
        }
    }
    pub(crate) fn stack_ui(&mut self, c: &Context) {
        let Some(h) = self.book.house.as_ref() else {
            self.bau.order = Editor::default();
            return;
        };
        let mut e = std::mem::take(&mut self.bau.order);
        e.receive(c);
        let (mut apply, mut close, mut preview, mut back) = (false, false, false, false);
        let response = Modal::new(Id::new("Geschosse anordnen")).show(c, |ui| {
            let w = (c.screen_rect().width() - 72.).clamp(520., 946.);
            let height = (c.screen_rect().height() - 190.).clamp(245., 590.);
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.label(bold("Geschosse anordnen", 21.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(txt(format!(
                        "{}  ·  {}",
                        h.name(h.datum.ground),
                        elevation(h.datum.offset)
                    )));
                });
            });
            ui.separator();
            if e.job.is_some() {
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(txt("Höhen, Anschlüsse und betroffene Pläne prüfen …"));
                });
                ui.add_space(12.);
                close = button(ui, 147., "Abbrechen", false).clicked();
            } else if let Some(change) = &e.preview {
                ui.add(
                    Label::new(bold(&change.title, 17.).color(if change.destructive {
                        RED
                    } else {
                        TEAL
                    }))
                    .truncate(),
                );
                ui.horizontal(|ui| {
                    ui.add_sized([w * 0.34, 24.], Label::new(txt("Bisher")));
                    ui.add_sized([w * 0.34, 24.], Label::new(txt("Nach Übernahme")));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(txt("Höhenänderung"));
                    });
                });
                view_table(ui, &change.rows, height * 0.48);
                ui.separator();
                ScrollArea::vertical()
                    .id_salt("Folgen")
                    .max_height((height * 0.52 - 48.).max(70.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for note in &change.notes {
                            ui.label(txt(note));
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    back = button(ui, 119., "Zurück", false).clicked();
                    close = button(ui, 126., "Verwerfen", false).clicked();
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if change.destructive {
                            apply = ui
                                .add_sized(
                                    [208., 34.],
                                    egui::Button::new(
                                        bold(&change.apply, 14.).color(egui::Color32::WHITE),
                                    )
                                    .fill(RED),
                                )
                                .clicked();
                        } else {
                            apply = button(ui, 229., &change.apply, true).clicked();
                        }
                    });
                });
            } else if let Some(r) = &mut e.request {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(280., height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(280.);
                            ScrollArea::vertical()
                                .id_salt("Geschossdaten")
                                .max_height(height)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    level_option(ui, h, r);
                                });
                        },
                    );
                    ui.add_space(14.);
                    ui.vertical(|ui| current_table(ui, h, r, height - 38.));
                });
                if !e.problem.is_empty() {
                    ui.add(Label::new(bold(&e.problem, 13.).color(RED)).wrap());
                }
                ui.separator();
                ui.horizontal(|ui| {
                    close = button(ui, 134., "Abbrechen", false).clicked();
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        preview = button(ui, 215., "Änderungen prüfen", true).clicked();
                    });
                });
            }
        });
        if response.should_close() || close {
            return;
        }
        if back {
            e.preview = None;
            e.problem.clear();
        }
        if preview {
            e.begin(c, self)
        }
        if apply {
            if let Some(change) = e.preview.take() {
                match self.finish_stack(change) {
                    Ok(()) => return,
                    Err(err) => e.problem = err,
                }
            }
        }
        self.bau.order = e;
    }
}
pub(crate) fn screen(p: &mut Plan, index: usize) -> Result<()> {
    if index == 13 {
        p.recordings = Default::default();
        p.survey = Default::default();
        let (d, b) = crate::wohnhaus::project()?;
        p.show_residence(d, b);
        p.edit_stack();
        let r = p
            .bau
            .order
            .request
            .as_mut()
            .ok_or("Einstieg Geschosse fehlt.")?;
        r.name = "Tiefkeller".into();
        r.clear = 2.45;
    } else {
        let r = p.bau.order.request.as_ref().ok_or("Entwurf fehlt.")?;
        let change = prepare(p.doc.clone(), p.book.clone(), r)?;
        p.bau.order.preview = Some(change);
    }
    Ok(())
}
