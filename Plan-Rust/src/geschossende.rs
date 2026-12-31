//! Das oberste Geschoss einschließlich seiner Platte und des zugehörigen
//! Treppenlaufs entfernen. Bis zur Bestätigung bleibt das Original unverändert.
use crate::{
    app::{bold, find, sem, txt, Plan, Tool, INK, PAPER, RED, SOFT, SUB, TEAL, WHITE},
    detail::Book,
    detail_ui::button,
    gebaeude::{elevation, House},
    kern::{Doc, Kind},
    platte,
};
use eframe::egui::*;
use std::collections::HashSet;

pub fn prepare(d: &Doc, b: &Book) -> Result<(Doc, Book), String> {
    let house = b.house.as_ref().ok_or("Das Gebäudemodell fehlt.")?;
    if house.levels.len() < 2 {
        return Err("Das Erdgeschoss bleibt erhalten.".into());
    }
    house.check(d)?;
    let ix = house.levels.len() - 1;
    let mut doc = d.clone();
    let mut book = b.clone();
    let h = book.house.as_mut().ok_or("Das Gebäudemodell fehlt.")?;
    // Das aktive Geschoss liegt ausschließlich in doc. Erst durch den
    // Wechsel wird die zu löschende Zeichnung im letzten Eintrag abgelegt.
    if h.active == ix {
        h.switch(&mut doc, ix - 1);
    }
    h.datum.truncate(ix)?;
    let removed = h.levels.pop().ok_or("Das Geschoss fehlt.")?;
    // Beim späteren Anfügen darf kein früheres Blatt auf dem neuen Geschoss liegen.
    book.skizzen.retain(|bild| bild.level < ix);
    let ids: HashSet<_> = removed.plan.items.iter().map(|i| i.id).collect();
    h.stairs.retain(|s| s.lower < ix - 1);
    // Ein früherer Lauf kann bereits wieder entfernt worden sein. Das
    // Protokoll darf nach erneutem Anlegen nicht dem neuen Geschosspaar folgen.
    h.stair_log.retain(|entry| {
        [&entry.original, &entry.proposed, &entry.applied]
            .into_iter()
            .flatten()
            .all(|s| s.lower < ix - 1)
    });
    book.history.retain(|n| {
        ![n.id, n.wall, n.source.id, n.source.wall]
            .iter()
            .any(|id| ids.contains(id))
    });
    // Das Dach bleibt als eigene Platte samt eigener Kontur erhalten.
    // Seine Höhe folgt automatisch dem neuen obersten Geschoss.
    h.check(&doc)?;
    book.sync(&doc);
    book.tech.validate()?;
    book.volumes.validate_levels(&book)?;
    crate::raumdaten::reconcile(d, b, &doc, &mut book);
    Ok((doc, book))
}

impl Plan {
    // Nur anbieten, wenn Rückgängig genau die hier beschriebene Löschung
    // aufhebt. Ein Ansichtswechsel zwischen den Geschossen spielt keine Rolle.
    pub(crate) fn restorable_floor(&self) -> Option<String> {
        let (old, settings) = self.back.last()?.previous_floor(self)?;
        let ix = self.book.house.as_ref()?.levels.len();
        let (doc, mut book) = prepare(&old, &settings).ok()?;
        crate::identitaet::reconcile(&old, &settings, &doc, &mut book);
        book.equivalent(&doc, &self.book, &self.doc)
            .then(|| settings.level_name(ix))
    }

    pub(crate) fn floor_change_ready(&self) -> Result<(), String> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err("Zuerst den Grundrissauftrag abschließen.".into());
        }
        if self.group_active() || self.offset.is_some() || self.series.open || self.drag.is_some() {
            return Err(
                "Im Grundriss zuerst die laufende Bearbeitung abschließen oder abbrechen.".into(),
            );
        }
        if self.bau.inputs.is_some() {
            return Err(
                "Zuerst die Eingaben zu Höhe und Platte übernehmen oder zurücksetzen.".into(),
            );
        }
        if self.tech.pending() {
            return Err("Unter Technik zuerst die Vorschau übernehmen oder verwerfen.".into());
        }
        Ok(())
    }

    fn removal_ready(&self, doc: &Doc, book: &Book) -> Result<(), String> {
        self.floor_change_ready()?;
        let ix = book
            .house
            .as_ref()
            .ok_or("Gebäudemodell fehlt.")?
            .levels
            .len();
        if self.st.job.is_some()
            || self.st.edit.as_ref().is_some_and(|e| {
                e.base.ix >= ix.saturating_sub(1) && (e.changed() || e.place || e.a.is_some())
            })
        {
            return Err("Unter Treppe zuerst den Entwurf für den betroffenen Lauf abschließen oder verwerfen.".into());
        }
        if self.out.fix.is_some() || self.out.package_open || self.out.job.is_some() {
            return Err("Bitte zuerst die laufende Bearbeitung unter Ausgabe abschließen.".into());
        }
        let affected =
            |id| self.book.level(id) == ix || self.book.reference(id) != book.reference(id);
        if let Some(id) = self
            .ng
            .queue
            .iter()
            .copied()
            .chain(self.ng.busy.iter().map(|w| w.id))
            .find(|&id| affected(id))
        {
            return Err(format!("Detailauftrag für Objekt {id} zuerst unter Detailaufträge abschließen oder abbrechen."));
        }
        if let Some((_, draft)) = self.ng.drafts.iter().find(|(id, v)| {
            affected(**id) || (v.fresh(&self.doc, &self.book) && !v.fresh(doc, book))
        }) {
            return Err(format!("Der Entwurf für {} verliert seinen Bezug. Unter Detailaufträge zuerst übernehmen oder verwerfen.",draft.base.title()));
        }
        Ok(())
    }

    pub fn confirm_floor_removal(&mut self) -> Result<(), String> {
        if !self.remove_floor {
            return Err("Das Löschen zuerst im Gebäudemodell bestätigen.".into());
        }
        let (doc, book) = prepare(&self.doc, &self.book)?;
        self.removal_ready(&doc, &book)?;
        let deleted = self
            .book
            .level_name(book.house.as_ref().unwrap().levels.len());
        let ix = book
            .house
            .as_ref()
            .ok_or("Gebäudemodell fehlt.")?
            .levels
            .len();
        self.try_commit_all(doc, book, false)?;
        if self.st.edit.as_ref().is_some_and(|e| e.base.ix >= ix - 1) {
            self.st.edit = None;
            self.st.error.clear();
        }
        self.campaign
            .chosen
            .retain(|&id| find(self.book.plan(&self.doc, id), id).is_some());
        if self.campaign.chosen.is_empty() {
            self.campaign.review = false;
        }
        if find(self.book.plan(&self.doc, self.ng.id), self.ng.id).is_none() {
            self.ng.id = 0;
        }
        self.tool(Tool::Select);
        self.select(None);
        self.section.cache = None;
        self.out.local = None;
        self.tech = Default::default();
        self.ng.agenda = false;
        self.height = self.current_height();
        self.fit = true;
        self.perspective = true;
        self.remove_floor = false;
        self.note(
            format!(
                "{} entfernt. Strg+Z stellt das Geschoss mit allen Verknüpfungen wieder her.",
                deleted
            ),
            false,
        );
        Ok(())
    }

    pub fn floor_removal_ui(&mut self, c: &Context) {
        if !self.remove_floor {
            return;
        }
        let Some(old) = self.book.house.as_ref().filter(|h| h.levels.len() > 1) else {
            self.remove_floor = false;
            return;
        };
        let ix = old.levels.len() - 1;
        let prepared = prepare(&self.doc, &self.book);
        let blocked = match &prepared {
            Ok((doc, book)) => self.removal_ready(doc, book).err(),
            Err(message) => Some(message.clone()),
        };
        let (mut apply, mut close) = (false, false);
        let panel = Frame::new().fill(WHITE).corner_radius(14).inner_margin(22);
        let modal=Modal::new(Id::new("oberstes_geschoss_entfernen")).frame(panel).show(c,|ui|{
            let width=(c.screen_rect().width()-90.).clamp(340.,554.);
            ui.set_width(width);
            ui.label(bold(format!("{} löschen?",old.name(ix)),22.));
            ui.label(txt(format!("Oberstes Geschoss   ·   Fertigfußboden {}   ·   Aktiv ist das {}",elevation(old.z(ix)),old.name(old.active))));
            ui.add_space(7.);
            if let Ok((_,next))=&prepared {
                if let Some(h)=&next.house {
                    diagram(ui,old,h);
                    ui.add_space(6.);
                    ui.label(bold("Das wird entfernt",15.));
                    ScrollArea::vertical().id_salt(("ebene_entfernen",ix))
                        .auto_shrink([false,true]).max_height((c.screen_rect().height()-390.).clamp(92.,328.))
                        .show(ui,|ui| affected_items(ui,&self.doc,&self.book,old,next,ix));
                    ui.separator();
                    ui.label(txt(format!("Die Dachkontur bleibt erhalten. Danach ist das {} aktiv. Strg+Z stellt alle entfernten Elemente gemeinsam wieder her.",h.name(h.active))));
                }
            }
            if let Some(msg)=&blocked {
                ui.add_space(3.);
                ui.label(bold(msg,13.).color(RED));
            }
            ui.add_space(8.);
            ui.horizontal(|ui|{
                close=button(ui,width*0.41,"Abbrechen",false).clicked();
                let remove=Button::new(bold(format!("{} löschen",old.name(ix)),13.).color(WHITE))
                    .fill(RED).stroke(Stroke::NONE).corner_radius(9);
                apply=ui.add_enabled_ui(blocked.is_none(),|ui|ui.add_sized(vec2(width*0.59-8.,34.),remove)).inner.clicked();
            });
        });
        if close || modal.should_close() {
            self.remove_floor = false;
        } else if apply {
            if let Err(message) = self.confirm_floor_removal() {
                self.note(message, true)
            }
        }
    }
}

fn diagram(ui: &mut Ui, old: &House, next: &House) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 87.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 6, PAPER);
    let y = r.bottom() - 13.;
    let k = 60. / old.top() as f32;
    for (building, side) in [(old, 0.), (next, 0.52)] {
        let x = r.left() + 14. + r.width() * side;
        let width = (r.width() * 0.13).min(63.);
        for (ix, f) in building.levels.iter().enumerate() {
            let base = y - k * building.z(ix) as f32;
            let removed = ix >= next.levels.len();
            let area =
                Rect::from_min_max(pos2(x, base - k * f.clear as f32), pos2(x + width, base));
            let (fill, stroke) = if removed {
                (Color32::from_rgb(255, 230, 224), RED)
            } else {
                (SOFT, TEAL)
            };
            p.rect(area, 1, fill, Stroke::new(1f32, stroke), StrokeKind::Inside);
        }
        let roof = y - k * building.top() as f32;
        p.line_segment(
            [pos2(x - 3., roof), pos2(x + width + 3., roof)],
            Stroke::new(2f32, SUB),
        );
        let label = pos2(x + width + 12., r.center().y);
        p.text(
            label - vec2(0., 11.),
            Align2::LEFT_CENTER,
            if side == 0. {
                "Dach bisher"
            } else {
                "Dach danach"
            },
            sem(12.),
            SUB,
        );
        p.text(
            label + vec2(0., 10.),
            Align2::LEFT_CENTER,
            elevation(building.top()),
            sem(16.),
            if side == 0. { INK } else { TEAL },
        );
    }
    p.arrow(
        r.center() - vec2(13., 0.),
        vec2(24., 0.),
        Stroke::new(1.4f32, SUB),
    );
}

fn row(ui: &mut Ui, label: &str, value: String) {
    ui.horizontal(|ui| {
        ui.label(bold(label, 13.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(txt(value));
        });
    });
}

fn affected_items(ui: &mut Ui, d: &Doc, b: &Book, h: &House, next: &Book, ix: usize) {
    let doc = h.doc(d, ix);
    let part = |kind| doc.items.iter().filter(|v| v.kind == kind).count();
    row(
        ui,
        &format!("{} Zeichnungsobjekte", doc.items.len()),
        format!(
            "{} Wände   ·   {} Türen   ·   {} Fenster",
            part(Kind::Wall),
            part(Kind::Door),
            part(Kind::Window)
        ),
    );
    row(
        ui,
        "Geschossdecke",
        format!(
            "{:.2} m² netto   ·   {:.2} m³",
            platte::flaeche(&h.levels[ix].plate.outline) - h.cut_area(ix),
            h.net_m3(ix)
        )
        .replace('.', ","),
    );
    for s in h.treppen_in(ix) {
        let hole = format!("{:.2} m²", s.area()).replace('.', ",");
        row(
            ui,
            &format!("{} ab {}", s.kennung().wort(), h.name(ix - 1)),
            format!("{} Steigungen   ·   Öffnung {hole}", s.rises),
        );
    }
    if part(Kind::Air) + part(Kind::Light) > 0 {
        row(
            ui,
            "Technik mit Zuordnungen",
            format!(
                "{} Leuchten   ·   {} Luftauslässe",
                part(Kind::Light),
                part(Kind::Air)
            ),
        );
    }
    let stamps = next.rooms.pending().saturating_sub(b.rooms.pending());
    if stamps > 0 {
        row(
            ui,
            "Raumbuch",
            format!("{stamps} Stempel bleiben zur Zuordnung erhalten"),
        );
    }
    let details = b.walls.len() + b.windows.len() - next.walls.len() - next.windows.len();
    let logs = b.history.len() - next.history.len() + h.stair_log.len()
        - next.house.as_ref().map_or(0, |h| h.stair_log.len());
    if details + logs > 0 {
        row(
            ui,
            "Anschlüsse und Verlauf",
            format!("{details} Details   ·   {logs} Einträge"),
        );
    }
    if !doc.items.is_empty() {
        CollapsingHeader::new(bold("Betroffene Objekte mit Kennung", 12.).color(TEAL))
            .id_salt(("objekte", ix))
            .show(ui, |ui| {
                for (kind, label) in [
                    (Kind::Wall, "Wände"),
                    (Kind::Door, "Türen"),
                    (Kind::Window, "Fenster"),
                    (Kind::Light, "Leuchten"),
                    (Kind::Air, "Luftauslässe"),
                    (Kind::Line, "Linien"),
                    (Kind::Circle, "Kreise"),
                    (Kind::Dim, "Maße"),
                ] {
                    let ids: Vec<_> = doc
                        .items
                        .iter()
                        .filter(|i| i.kind == kind)
                        .map(|p| format!("#{}", p.id))
                        .collect();
                    if !ids.is_empty() {
                        ui.label(txt(format!("{label}    {}", ids.join("   "))));
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        beispiel,
        detail::{Basis, Draft},
        technik::Systems,
        treppe::Stair,
    };

    fn building() -> Plan {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        p.book.tech = Systems::sample(&p.doc, &p.book);
        p.open_stair(0);
        p.st.edit.as_mut().unwrap().stair = Stair::sample();
        p.approve_stair().unwrap();
        p.tool(Tool::Select);
        p.perspective = true;
        p
    }

    #[test]
    fn active_top_removed_with_all_dependents_then_undo_and_redo() {
        let mut p = building();
        let ground = p.doc.clone();
        let base = Basis::read(&ground, 18).unwrap();
        p.book.store(&base, &p.book.spec(&base));
        assert!(p.switch_floor(1));
        let window = p
            .doc
            .items
            .iter()
            .find(|i| i.kind == Kind::Window)
            .unwrap()
            .id;
        let base = Basis::read(&p.doc, window).unwrap();
        let mut draft = Draft::new(&p.book, base);
        draft.spec.projection = 74.;
        let (doc, book) = draft.checked(&p.doc, &p.book).unwrap();
        p.commit_all(doc, book, false);
        assert!(!p.book.history.is_empty());
        let was = p.record();
        let count = p.back.len();
        assert!(p.confirm_floor_removal().is_err());
        assert_eq!(p.back.len(), count);
        p.remove_floor = true;
        p.confirm_floor_removal().unwrap();
        assert_eq!(p.doc, ground);
        assert_eq!(p.book.index(), 0);
        assert!(!p.remove_floor && p.st.edit.is_none());
        let h = p.book.house.as_ref().unwrap();
        assert_eq!(h.levels.len(), 1);
        assert!(h.stairs.is_empty() && h.stair_log.is_empty());
        assert_eq!(h.roof, was.book.house.as_ref().unwrap().roof);
        assert!(p.book.windows.contains_key(&18));
        assert!(!p.book.windows.contains_key(&window));
        assert!(p.book.history.is_empty());
        assert_eq!(p.book.tech, Systems::sample(&p.doc, &p.book));
        assert_eq!(p.back.len(), count + 1);
        assert_eq!(p.restorable_floor(), Some(crate::gebaeude::name(1)));
        let after = p.record();
        p.history(false);
        assert_eq!((p.doc.clone(), p.book.clone()), (was.doc, was.book));
        p.history(true);
        assert_eq!((p.doc, p.book), (after.doc, after.book));
    }

    #[test]
    fn inactive_and_empty_top_preserves_lower_stair_and_can_be_replaced() {
        let mut p = building();
        let previous = p.book.clone();
        let h = p.book.house.as_mut().unwrap();
        h.add(&p.doc, false).unwrap();
        assert_eq!(h.active, 0);
        p.remove_floor = true;
        p.confirm_floor_removal().unwrap();
        let h = p.book.house.as_ref().unwrap();
        assert_eq!(h.active, 0);
        assert_eq!(h.levels, previous.house.as_ref().unwrap().levels);
        assert_eq!(h.stairs, previous.house.as_ref().unwrap().stairs);
        assert_eq!(h.stair_log, previous.house.as_ref().unwrap().stair_log);
        assert_eq!(p.book.tech, previous.tech);
        p.create_building(Some(true)).unwrap();
        assert_eq!(p.book.index(), 2);
        assert!(!p.doc.items.is_empty());
        assert!(p.restorable_floor().is_none());
        p.book.house.as_ref().unwrap().check(&p.doc).unwrap();
    }

    #[test]
    fn only_ground_floor_and_missing_building_are_protected() {
        let d = beispiel::haus();
        let mut book = Book::default();
        assert!(prepare(&d, &book).is_err());
        book.house = Some(House::new(&d).unwrap());
        assert!(prepare(&d, &book).is_err());
        assert_eq!(book.house.unwrap().levels.len(), 1);
    }

    #[test]
    fn proposal_on_lower_floor_loses_stair_reference_and_blocks_deletion() {
        let mut p = building();
        let before = p.record();
        let count = p.back.len();
        let draft = Draft::new(&p.book, Basis::read(&p.doc, 18).unwrap());
        p.ng.drafts.insert(18, draft);
        p.remove_floor = true;
        assert!(p.confirm_floor_removal().unwrap_err().contains("Entwurf"));
        assert!(p.ng.drafts.contains_key(&18));
        p.ng.drafts.clear();
        p.bau.inputs = Some(crate::ebenen::Edit::from(p.book.house.as_ref().unwrap()));
        assert!(p.confirm_floor_removal().is_err());
        p.bau.inputs = None;
        p.start_group(&[1, 2]);
        p.remove_floor = true;
        assert!(p.confirm_floor_removal().unwrap_err().contains("Grundriss"));
        p.clear_group();
        p.st.edit.as_mut().unwrap().remove = true;
        assert!(p.confirm_floor_removal().unwrap_err().contains("Treppe"));
        assert_eq!(p.back.len(), count);
        assert_eq!((p.doc, p.book), (before.doc, before.book));
    }

    #[test]
    fn upper_queue_blocks_without_discarding_lower_drafts() {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        let draft = Draft::new(&p.book, Basis::read(&p.doc, 18).unwrap());
        p.ng.drafts.insert(18, draft);
        let upper = p.book.house.as_ref().unwrap().levels[1].plan.items[0].id;
        p.ng.queue.push_back(upper);
        p.remove_floor = true;
        assert!(p.confirm_floor_removal().is_err());
        assert_eq!(p.ng.queue.front(), Some(&upper));
        p.ng.clear_queue();
        p.confirm_floor_removal().unwrap();
        assert!(p.ng.drafts[&18].fresh(&p.doc, &p.book));
    }

    #[test]
    fn modal_clicks_cancel_then_confirm() {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.sample_house();
        let old = p.record();
        let time = std::cell::Cell::new(0.0);
        let frame = |p: &mut Plan, events| {
            time.set(time.get() + 1. / 30.);
            c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 680.))),
                    time: Some(time.get()),
                    events,
                    focused: true,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |_| {});
                    p.floor_removal_ui(ctx);
                },
            )
        };
        let click = |p: &mut Plan, label: &str| {
            // egui misst zuerst die Scrollfläche und zentriert den Dialog
            // erst im nächsten Layout mit seiner tatsächlichen Höhe.
            let center = |out: FullOutput| {
                out.shapes.iter().rev().find_map(|s| {
                    let Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    let center = t.pos + t.galley.size() * 0.5;
                    (t.galley.text() == label && s.clip_rect.contains(center)).then_some(center)
                })
            };
            let mut last = None;
            let mut stable = 0;
            for _ in 0..15 {
                let pos = center(frame(
                    p,
                    last.map(Event::PointerMoved).into_iter().collect(),
                ));
                if pos.is_some() && pos == last {
                    stable += 1;
                    if stable >= 3 {
                        break;
                    }
                } else {
                    stable = 0;
                }
                last = pos;
            }
            let pos = last.expect("Sichtbare Schaltfläche im Dialog");
            assert!(stable >= 3, "Position von {label} springt im Dialog");
            for pressed in [true, false] {
                frame(
                    p,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        p.remove_floor = true;
        click(&mut p, "Abbrechen");
        assert!(!p.remove_floor);
        assert_eq!(p.doc, old.doc);
        assert_eq!(p.book, old.book);
        p.remove_floor = true;
        click(&mut p, "1. OG löschen");
        assert!(!p.remove_floor);
        assert_eq!(p.book.house.as_ref().unwrap().levels.len(), 1);
        assert!(p.restorable_floor().is_some());
    }
}
