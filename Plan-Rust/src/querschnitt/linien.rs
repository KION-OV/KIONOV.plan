//! Benannte Modellachsen. Profil und Zeichnung entstehen aus der aktuellen Revision.
use super::*;
use eframe::egui::{ScrollArea, TextEdit, Ui};
use std::mem::swap;

pub(crate) fn validate_lines(book: &Book) -> Result<(), String> {
    let mut names = std::collections::BTreeSet::new();
    for (name, axis) in &book.section_lines {
        if name.trim().is_empty()
            || name.trim() != name
            || name.chars().count() > 48
            || name.chars().any(char::is_control)
            || !axis.valid()
        {
            return Err("Name und Lage der Schnittlinie prüfen.".into());
        }
        if !names.insert(name.to_lowercase()) {
            return Err("Name bereits vergeben.".into());
        }
    }
    Ok(())
}

pub(crate) struct Comparison {
    pub(crate) name: String,
    pub(crate) state: Box<Section>,
}

#[cfg(test)]
impl Plan {
    pub(crate) fn compare_test(&self) -> (f32, Drawing) {
        let state = &self.section.compare.as_ref().unwrap().state;
        (state.zoom, state.drawing.as_ref().unwrap().1.clone())
    }
}
impl Comparison {
    fn exchange(&mut self, active: &mut Section) {
        let other = &mut self.state;
        swap(&mut active.zoom, &mut other.zoom);
        swap(&mut active.pan, &mut other.pan);
        swap(&mut active.lifting, &mut other.lifting);
        swap(&mut active.cache, &mut other.cache);
        swap(&mut active.drawing, &mut other.drawing);
    }
}

enum Action {
    Store,
    Show(String),
    Compare(String),
    Remove(String),
    Detach,
}

impl Plan {
    pub(crate) fn store_line(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if self
            .book
            .section_lines
            .keys()
            .any(|k| k.to_lowercase() == name.to_lowercase())
        {
            return Err("Name bereits vergeben.".into());
        }
        let axis = self.axis();
        let mut book = self.book.clone();
        book.section_lines.insert(name.to_owned(), axis);
        if let Some(link) = self.book.section_links.get("") {
            book.section_links.insert(name.to_owned(), link.clone());
        }
        validate_lines(&book)?;
        self.try_commit_all(self.doc.clone(), book, false)
    }
    fn line_action(&mut self, action: Action) -> Result<(), String> {
        if self.proposal.is_some()
            || self.job.is_some()
            || self.drag.is_some()
            || self.anchor.is_some()
            || self.section.panes.placing()
            || self.plate_draft_dirty()
        {
            return Err("Bearbeitung zuerst abschließen.".into());
        }
        match action {
            Action::Store => {
                let name = self.section.line_name.clone();
                self.store_line(&name)?;
                self.section.line_name.clear();
            }
            Action::Detach => self.set_axis(self.axis()),
            Action::Remove(name) => {
                let mut book = self.book.clone();
                book.section_lines.remove(&name);
                book.section_links.remove(&name);
                self.try_commit_all(self.doc.clone(), book, false)?;
            }
            Action::Show(name) => {
                self.set_linked_axis(
                    self.book.section_lines[&name],
                    self.book.section_links.get(&name).cloned(),
                );
                if self.comparison_axis() == self.book.section {
                    self.section.compare = None;
                }
            }
            Action::Compare(name) => {
                self.compare_view();
                self.section.compare = Some(Comparison {
                    name,
                    state: Box::default(),
                });
            }
        }
        Ok(())
    }
    pub(crate) fn section_library(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        let current = self.axis();
        ui.menu_button("Schnitte", |ui| {
            ui.set_min_width(262.);
            ui.set_max_width(360.);
            if let Some(link) = self.book.section_links.get("") {
                ui.horizontal(|ui| {
                    ui.label(link.caption());
                    if ui
                        .small_button("Lösen")
                        .on_hover_text("A–A an dieser Position festhalten")
                        .clicked()
                    {
                        chosen = Some(Action::Detach);
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.section.line_name)
                        .desired_width(163.)
                        .char_limit(48)
                        .hint_text("Name für A–A"),
                );
                if ui
                    .add_enabled(
                        !self.section.line_name.trim().is_empty(),
                        eframe::egui::Button::new("Merken"),
                    )
                    .clicked()
                {
                    chosen = Some(Action::Store);
                }
            });
            if !self.book.section_lines.is_empty() {
                ui.separator();
            }
            ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                for (name, &axis) in &self.book.section_lines {
                    ui.push_id(name, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    axis == current,
                                    self.book.section_links.get(name).map_or_else(
                                        || name.clone(),
                                        |link| format!("{name} · {}", link.caption()),
                                    ),
                                )
                                .on_hover_text("Als A–A öffnen")
                                .clicked()
                            {
                                chosen = Some(Action::Show(name.clone()));
                            }
                            if ui
                                .small_button("Als B–B")
                                .on_hover_text("Beide Schnitte vergleichen")
                                .clicked()
                            {
                                chosen = Some(Action::Compare(name.clone()));
                            }
                            if ui
                                .small_button("×")
                                .on_hover_text("Gespeicherte Schnittlinie entfernen")
                                .clicked()
                            {
                                chosen = Some(Action::Remove(name.clone()));
                            }
                        });
                    });
                }
            });
            if chosen.is_some() {
                ui.close_menu();
            }
        });
        if let Some(action) = chosen {
            if let Err(e) = self.line_action(action) {
                self.note(e, true);
            }
        }
    }
    pub(crate) fn comparison_axis(&self) -> Option<Axis> {
        let b = self.section.compare.as_ref()?;
        self.book.section_lines.get(&b.name).copied()
    }
    pub(crate) fn comparison_canvas(&mut self, ui: &mut Ui) {
        let Some(mut view) = self.section.compare.take() else {
            return;
        };
        let Some(&axis) = self.book.section_lines.get(&view.name) else {
            return;
        };
        let mut close = false;
        ui.horizontal(|u| {
            u.set_height(30.);
            u.add_space(6.);
            u.strong("B–B");
            if u.small_button("Fit").clicked() {
                view.state.fit();
            }
            close = u
                .small_button("×")
                .on_hover_text("Vergleich schließen")
                .clicked();
            let title = self.book.section_links.get(&view.name).map_or_else(
                || view.name.clone(),
                |link| format!("{} · {}", view.name, link.caption()),
            );
            u.add(eframe::egui::Label::new(title).truncate());
        });
        if close {
            ui.ctx().request_repaint();
            return;
        }
        view.exchange(&mut self.section);
        let profile = self.profile_at(axis);
        self.section_canvas(ui, &profile);
        view.exchange(&mut self.section);
        self.section.compare = Some(view);
    }
}
