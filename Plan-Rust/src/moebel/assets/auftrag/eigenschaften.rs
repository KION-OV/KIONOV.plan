//! Manuelle Bearbeitung der aktiven Möbelinstanz. Die Vorschau bleibt lokal,
//! bis die Parameter gemeinsam als ein rücknehmbarer Schritt gesetzt werden.
use super::*;
use crate::app::{bold, RED, TEAL, WHITE};
use eframe::egui::{Button, ScrollArea, Ui};

pub(super) struct Editor {
    source: Target,
    draft: Gallery,
    placement: stellplatz::Panel,
    place_open: bool,
    row: Option<(bool, u8)>,
    checked: Option<(u64, Piece, usize, u32, Option<String>)>,
}

impl Editor {
    pub(super) fn select_row(&mut self, t: &Target, row: Option<(bool, u8)>) -> bool {
        if self.source.piece != t.piece
            || self.source.room != t.room
            || self.source.column != t.column
        {
            return false;
        }
        if self.draft.piece != self.source.piece && self.draft.bay != t.column {
            return true;
        }
        self.row = row;
        self.draft.boards_open = false;
        if row.is_some() {
            self.place_open = false;
            self.draft.opened = true;
        }
        true
    }
    pub(super) fn for_row(source: Target, row: (bool, u8)) -> Self {
        let mut editor = Self::new(source);
        editor.row = Some(row);
        editor
    }
    pub(super) fn follow(&mut self, old: &Target, next: &Piece) {
        if self.source.piece == old.piece
            && self.source.column == old.column
            && self.source.room == old.room
            && self.draft.piece.centre == old.piece.centre
        {
            self.source.piece = next.clone();
            self.draft.piece.centre = next.centre;
            self.checked = None;
            self.draft.message.clear();
        }
    }
    fn new(source: Target) -> Self {
        let mut draft = Gallery::new(Some(source.piece.clone()), 0);
        draft.bay = source.column;
        draft.opened = source.piece.has_bays();
        draft.boards_open = plattenauftrag::language(&source.instruction).is_some()
            || plattenauftrag::back_language(&source.instruction).is_some();
        Self {
            place_open: !source.piece.has_bays(),
            row: None,
            source,
            draft,
            placement: Default::default(),
            checked: None,
        }
    }
    fn save(&self, p: &mut Plan) -> R<()> {
        self.source.valid(p)?;
        if !p.cabinet_editor_ready() {
            return Err(conflict(self.source.it));
        }
        self.source
            .store(p, self.draft.piece.clone(), self.draft.bay)
    }
    fn draw(&mut self, ui: &mut Ui, p: &mut Plan) {
        let active = p.cabinet_editor_ready();
        let g = &mut self.draft;
        let old = &self.source.piece;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(old.name(), 16.));
            ui.label(bold(&self.source.room, 12.).color(TEAL));
            if self.row.is_none() {
                g.plates_button(ui);
                if g.boards_open {
                    self.place_open = false
                }
            }
        });
        // In kleinen Fenstern die ersten drei Parameterzeilen erreichbar lassen.
        let available = ui.available_height();
        let height = (available * 0.32).min(available - 225.).clamp(72., 210.);
        g.view(ui, height);
        let dirty = g.piece != *old;
        let revision = p.revision.epoch();
        if self
            .checked
            .as_ref()
            .is_none_or(|(epoch, prev, bay, _, _)| {
                *epoch != revision || prev != &g.piece || *bay != g.bay
            })
        {
            let reach = if g.piece.has_bays() {
                g.piece.front_reach_mm(g.bay)
            } else {
                0
            };
            let issue = g
                .piece
                .asset
                .as_ref()
                .unwrap()
                .validate(&g.piece)
                .and_then(|_| self.source.check_position(p, &g.piece))
                .and_then(|_| p.cabinet_clearance(&g.piece, false))
                .err();
            self.checked = Some((revision, g.piece.clone(), g.bay, reach, issue));
        }
        let (_, _, _, reach, issue) = self.checked.as_ref().unwrap();
        let mut save = false;
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            if dirty {
                save = ui
                    .add_enabled(
                        active && issue.is_none(),
                        Button::new(bold("Übernehmen", 13.).color(WHITE)).fill(crate::app::HAUPT),
                    )
                    .clicked();
                reset = ui.button("Verwerfen").clicked();
            } else if let Some(b) = g.piece.asset.as_ref().unwrap().bays.get(g.bay) {
                let (s, d) = b.counts();
                ui.label(bold(format!("{s} Böden · {d} Schubladen"), 13.).color(TEAL));
            }
            if self.row.is_some() {
                if ui.button("Zur Spalte").clicked() {
                    self.row = None;
                }
            } else {
                if ui
                    .toggle_value(&mut self.place_open, "Stellplatz")
                    .on_hover_text("Position und Richtung im Raum bearbeiten")
                    .clicked()
                {
                    g.boards_open = false;
                }
            }
        });
        if let Some(msg) = issue {
            ui.colored_label(RED, msg);
        } else if *reach > 0 {
            ui.small(format!("Überstand beim Öffnen · {reach} mm"))
                .on_hover_text("Größte Tiefe vor der geschlossenen Front inklusive Griff. Andere Möbel bleiben geschlossen.");
        }
        if !g.message.is_empty() {
            ui.colored_label(RED, &g.message);
        }
        ui.separator();
        let prev = g.piece.clone();
        ScrollArea::vertical()
            .id_salt((
                "Schrank",
                &old.id,
                self.place_open,
                self.row.is_some(),
                g.boards_open,
            ))
            .show(ui, |ui| {
                ui.add_enabled_ui(active, |ui| {
                    if let Some(row) = &mut self.row {
                        let [w, d, h] = g.piece.size.map(|v| v * 1000.);
                        let a = g.piece.asset.as_mut().unwrap();
                        let (_, t, low, high) = a.inside(w, d, h);
                        einzelteile::edit(
                            ui,
                            &mut a.bays[g.bay],
                            d,
                            a.boards.shelf_depth(d, t),
                            &mut g.opened,
                            row,
                            reihen::Space{t,low,high,shelf:a.boards.shelf(t)},
                        );
                        if a.bays[g.bay].counts()==(0,0){self.row=None;}
                        return;
                    }
                    if self.place_open {
                        self.placement
                            .show(ui, p, old, &mut g.piece, issue.is_some());
                        ui.separator();
                    }
                    if g.boards_open {
                        if ui.add_enabled(!dirty && !p.has_preparation(), Button::new("Zuschnitt vorbereiten"))
                            .on_hover_text("Werkstattkopie des übernommenen Schranks lokal berechnen. Du kannst im Plan weiterarbeiten.")
                            .on_disabled_hover_text("Erst die Änderungen übernehmen oder die vorherige Kopie öffnen.")
                            .clicked() {
                            if let Err(e)=self.source.valid(p).and_then(|_|p.prepare_cabinet(old,&self.source.room,None,None,false,self.source.it)) {
                                g.message=e;
                            }
                            ui.ctx().request_repaint();
                        }
                        if platten::panel(ui, &mut g.piece) {
                            if let Err(e) = self
                                .source
                                .valid(p)
                                .and_then(|_| p.open_asset_copy(&g.piece, None, false))
                            {
                                g.message = e;
                            }
                        }
                        return;
                    }
                    parameter::edit(ui, &mut g.piece, &mut g.bay, &mut g.opened);
                    let Some(b) = g.piece.asset.as_ref().unwrap().bays.get(g.bay) else {
                        return;
                    };
                    let choices = [
                        (b.doors(), true, "Winkel maximieren"),
                        (b.adjustable_travel(), false, "Auszugsweg maximieren"),
                    ];
                    for (show, door, label) in choices {
                        if show && ui
                            .button(label)
                            .on_hover_text(
                                "Größten kollisionsfreien Planungswert bis 90° bzw. 90 % suchen",
                            )
                            .clicked()
                        {
                            match p.maximize_motion(&g.piece, g.bay, door, false) {
                                Ok(piece) => {
                                    g.piece = piece;
                                    g.opened = true;
                                    g.message.clear();
                                }
                                Err(reason) => g.message = reason,
                            }
                        }
                    }
                });
            });
        if g.piece != prev {
            g.message.clear();
            ui.ctx().request_repaint();
        }
        if reset {
            *self = Self::new(self.source.clone());
        } else if save {
            match self.save(p) {
                Ok(()) => {
                    if let Some(f) = &p.furnishing.cabinet.focus {
                        self.source = f.clone();
                    }
                    p.note("Möbel geändert", false);
                }
                Err(message) => self.draft.message = message,
            }
        } else if g.piece == *old && self.source.column != g.bay {
            self.source.column = g.bay;
            p.furnishing.cabinet.focus = Some(self.source.clone());
            ui.ctx().request_repaint();
        }
    }
}

impl Plan {
    // Größerer Winkel oder Auszug enthält den gesamten kürzeren Weg.
    // Bei jedem Versuch bleibt das restliche Modell unverändert.
    pub(super) fn maximize_motion(
        &self,
        piece: &Piece,
        column: usize,
        door: bool,
        it: bool,
    ) -> R<Piece> {
        self.with_cabinet_room(piece, it, |room, d, b| {
            let mut probe = piece.clone();
            let mut try_value = |n| -> R<()> {
                let bay = probe
                    .asset
                    .as_mut()
                    .and_then(|a| a.bays.get_mut(column))
                    .ok_or_else(|| error(it))?;
                if door && bay.doors() {
                    bay.angle = n;
                } else if !door && bay.adjustable_travel() {
                    bay.pull = n;
                } else {
                    return Err(error(it));
                }
                if let Some(hit) = room.opening_conflict(&probe, d, b, &b.volumes.furniture) {
                    return Err(hit.message(it));
                }
                Ok(())
            };
            let (mut lo, mut hi) = (10, 91);
            try_value(lo)?;
            while hi - lo > 1 {
                let mid = (hi + lo) / 2;
                if try_value(mid).is_ok() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            try_value(lo)?;
            Ok(probe)
        })
    }
    pub(super) fn cabinet_clearance(&self, piece: &Piece, it: bool) -> R<()> {
        self.with_cabinet_room(piece, it, |room, d, b| {
            if let Some(c) = room.opening_conflict(piece, d, b, &b.volumes.furniture) {
                return Err(c.message(it));
            }
            Ok(())
        })
    }
    pub(super) fn with_cabinet_room<T>(
        &self,
        piece: &Piece,
        it: bool,
        operation: impl FnOnce(&planung::Space, &Doc, &Book) -> R<T>,
    ) -> R<T> {
        let ix = piece.ix(&self.book).ok_or_else(|| conflict(it))?;
        let inspect = |d: &Doc, b: &Book| {
            let rooms = planung::spaces(d, b);
            let room = rooms
                .iter()
                .find(|r| r.contains(piece.centre) && (r.info.offset - piece.offset).abs() < 0.001)
                .ok_or_else(|| conflict(it))?;
            operation(room, d, b)
        };
        if ix == self.book.index() {
            return inspect(&self.doc, &self.book);
        }
        let (mut d, mut b) = (self.doc.clone(), self.book.clone());
        b.house
            .as_mut()
            .ok_or_else(|| conflict(it))?
            .switch(&mut d, ix);
        inspect(&d, &b)
    }
    pub(crate) fn cabinet_inspector(&mut self, ui: &mut Ui) -> bool {
        if self.cabinet_focus_name().is_none() {
            return false;
        }
        let m = &mut self.furnishing.cabinet;
        let f = m.focus.as_ref().unwrap();
        let mut editor = m
            .editor
            .take()
            .filter(|e| {
                e.source.piece == f.piece && e.source.column == f.column && e.source.room == f.room
            })
            .unwrap_or_else(|| Box::new(Editor::new(f.clone())));
        ui.push_id(("Möbel", &f.piece.id.clone()), |ui| editor.draw(ui, self));
        self.furnishing.cabinet.editor = Some(editor);
        true
    }
}

#[cfg(test)]
#[test]
fn schrank_wandregal_offener_entwurf_zieht_mit() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.furniture_demo()?;
    let Some(Task::Done(out)) = p.cabinet_task("Regal im EG Spalte zwei Maße?", false) else {
        panic!()
    };
    out?;
    let old = p.furnishing.cabinet.focus.clone().unwrap();
    let mut e = Box::new(Editor::new(old.clone()));
    e.draft.piece.asset.as_mut().unwrap().bays[1].fixed_mm = Some(480);
    e.draft.bay = 0;
    p.furnishing.cabinet.editor = Some(e);
    let mut moved = old.piece.clone();
    moved.centre = moved.centre + Pt::new(-0.07, 0.);
    let change = Reflow {
        moves: vec![(old.piece.clone(), moved.clone())],
        ..Default::default()
    };
    // Eine Vorschau allein ist kein Nachweis einer übernommenen Bewegung.
    p.follow_cabinet_positions(&change, false);
    assert_eq!(
        p.furnishing.cabinet.focus.as_ref().unwrap().piece,
        old.piece
    );
    change.apply(&mut p.book, false)?;
    p.follow_cabinet_positions(&change, false);
    let mem = &p.furnishing.cabinet;
    let e = mem.editor.as_ref().unwrap();
    assert_eq!(mem.focus.as_ref().unwrap().piece, moved);
    assert_eq!(e.source.piece, moved);
    assert_eq!(e.draft.piece.centre, moved.centre);
    assert_eq!(e.draft.bay, 0);
    assert_eq!(
        e.draft.piece.asset.as_ref().unwrap().bays[1].fixed_mm,
        Some(480)
    );
    assert_eq!(moved.asset.as_ref().unwrap().bays[1].fixed_mm, None);
    Ok(())
}

#[cfg(test)]
#[test]
fn schrank_stellplatz_griffe_und_auswahl() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    let before = p.book.volumes.furniture.clone();
    let t = p.furnishing.cabinet.focus.clone().unwrap();
    let mut e = Editor::new(t.clone());
    let bay = &mut e.draft.piece.asset.as_mut().unwrap().bays[t.column];
    bay.front = Front::Right;
    bay.grip = Some(Grip::Waagrecht);
    bay.grip_x = Some(23);
    e.save(&mut p)?;
    let manual = p.book.volumes.furniture.clone();
    p.undo_cabinet(false)?;
    for cmd in ["In dieser Spalte Anschlag rechts und Griff waagrecht und Griffposition 23 Prozent von links.",
                "In questa colonna cerniera a destra e maniglia orizzontale e posizione maniglia 23 % da sinistra."]{
        let Some(Task::Done(out))=p.cabinet_task(cmd,false) else{panic!()};
        out?;
        assert_eq!(manual,p.book.volumes.furniture);
        p.undo_cabinet(false)?;
    }
    let Some(Task::Done(Err(_))) =
        p.cabinet_task("In dieser Spalte Griffposition 97 % von links.", true)
    else {
        panic!()
    };
    assert_eq!(p.book.volumes.furniture, before);
    let f = before.iter().find(|f| f.name() == "Sessel Fjord").unwrap();
    p.select_cabinet_column(f.centre, false).unwrap();
    let mut e = Editor::new(p.furnishing.cabinet.focus.clone().unwrap());
    for width in [328., 246.] {
        let _ = c.run(Default::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(width);
                e.placement.show(ui, &p, f, &mut e.draft.piece, false);
                e.draw(ui, &mut p);
            });
        });
    }
    stellplatz::shift(&mut e.draft.piece, [-200, 0, 0]);
    e.save(&mut p)?;
    let manual = p.book.volumes.furniture.clone();
    p.undo_cabinet(false)?;
    let Some(Task::Done(out)) = p.cabinet_task("Auswahl 20 cm nach links", false) else {
        panic!()
    };
    out?;
    assert_eq!(manual, p.book.volumes.furniture);
    p.undo_cabinet(false)?;
    assert_eq!(before, p.book.volumes.furniture);
    Ok(())
}
#[cfg(test)]
#[test]
fn schrank_3d_manuell_und_sprachlich() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    let base = p.book.volumes.furniture.clone();
    let t = p.furnishing.cabinet.focus.clone().unwrap();
    assert_eq!(t.column, 1);
    let mut e = Editor::new(t.clone());
    let b = &mut e.draft.piece.asset.as_mut().unwrap().bays[1];
    b.divide(4);
    b.stack = Some(Stack {
        above: true,
        percent: 40,
        stops: Bay::new(Front::Drawers, 3).stops,
    });
    b.front = Front::Left;
    e.save(&mut p)?;
    let manual = p.book.volumes.furniture.clone();
    assert_ne!(base, manual);
    assert!(e.save(&mut p).is_err());
    p.undo_cabinet(false)?;
    assert_eq!(base, p.book.volumes.furniture);
    let Some(Task::Done(out))=p.cabinet_task("In dieser Spalte vier Regalböden und drei Schubladen oben Blockhöhe 40 % und Anschlag links",false) else{panic!()};
    out?;
    assert_eq!(manual, p.book.volumes.furniture);
    p.undo_cabinet(false)?;
    p.end_talk();
    p.pick_model_cabinet(Some(Pick::surface(&t.piece, t.piece.centre)));
    assert!(p.cabinet_focus_name().unwrap().ends_with("Spalte 2"));
    let mut shift = Editor::new(t);
    shift.draft.piece.asset.as_mut().unwrap().bays.remove(1);
    shift.draft.bay = 0;
    shift.save(&mut p)?;
    assert!(p.cabinet_focus_name().unwrap().ends_with("Spalte 1"));
    p.undo_cabinet(false)?;
    assert_eq!(base, p.book.volumes.furniture);
    Ok(())
}
