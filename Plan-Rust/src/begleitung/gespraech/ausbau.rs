//! Eine geprüfte Wandgruppe kann auch im inaktiven Geschoss geändert werden.
use super::*;
use crate::detail::{Book, Note};

pub(super) struct Delta {
    pub(super) furniture: crate::moebel::Reflow,
    pub(super) order: u64,
    pub(super) local: bool,
    before: Target,
    after: Target,
    created: Vec<u32>,
    note: Option<Note>,
    pub(super) report: Option<fach::Report>,
}
impl Delta {
    pub(super) fn finding(&self,it:bool)->Befund {
        let t=&self.after;
        let mut text=if it {"Parete aggiornata."} else {"Wand aktualisiert."}.to_owned();
        if t.spec.partition() {
            let mm=t.spec.core;
            text.push_str(&if it {format!(" Nucleo {mm:.0} millimetri.")}
                else {format!(" Kern {mm:.0} Millimeter.")});
            if self.before.spec.inside != t.spec.inside || self.before.spec.outside != t.spec.outside {
                let mm=t.spec.inside;
                text.push_str(&if it {format!(" Intonaco {mm:.0} millimetri per lato.")}
                    else {format!(" Beidseitig {mm:.0} Millimeter Putz.")});
            }
        }
        if t.foot==Some(crate::platte::boden::Foot::Tragabsicht) {
            text.push_str(if it {" Prevista come portante."} else {" Tragend geplant."});
        }
        if let Some(door)=oeffnung::resolve(&t.base.members,self.wall(),t.opening,Kind::Door) {
            let mm=door.a.dist(door.b)*1000.;
            let centered=t.base.members.iter().find(|i|i.id==self.wall()).is_some_and(|w|
                ((door.a+door.b)*0.5).dist((w.a+w.b)*0.5)<0.0005);
            let label=match (it,centered) {
                (true,true)=>"Porta centrale", (true,false)=>"Porta",
                (false,true)=>"Mittige Türöffnung", (false,false)=>"Türöffnung",
            };
            text.push_str(&if it {format!(" {label} {mm:.0} millimetri.")} else {format!(" {label} {mm:.0} Millimeter.")});
        }
        if let Some(report)=&self.report {
            text.push(' ');
            text.push_str(&report.finding(it));
        } else {
            text.push_str(if it {" Portata non verificata."} else {" Tragfähigkeit ungeprüft."});
        }
        text.push_str(&self.furniture.spoken(it));
        Befund(text)
    }

    // Nur den tatsächlich übernommenen Stand vorlesen. Die lokale Rückmeldung
    // ist kein Teil des an das Sprachmodell gesendeten Gesprächsverlaufs.
    pub(super) fn readback(&self, it: bool) -> String {
        use crate::platte::boden::Foot;
        let t = &self.after;
        let id = self.wall();
        let mut text = if it { format!("Parete {id}.") } else { format!("Wand {id}.") };
        if t.spec.partition() {
            let mm = t.spec.core;
            text.push_str(&if it { format!(" Nucleo di {mm:.0} millimetri.") }
                else { format!(" Kern {mm:.0} Millimeter.") });
        }
        if let Some(door) = oeffnung::resolve(&t.base.members,id,t.opening,Kind::Door) {
            let mm = door.a.dist(door.b) * 1000.;
            text.push_str(&if it { format!(" Porta di {mm:.0} millimetri.") }
                else { format!(" Türöffnung {mm:.0} Millimeter.") });
        }
        if self.before.foot == Some(Foot::Tragabsicht) && t.foot != self.before.foot {
            text.push_str(if it { " Destinazione portante rimossa." } else { " Tragabsicht aufgehoben." });
        }
        text.push_str(match (t.foot, it) {
            (Some(Foot::Tragabsicht), true) => " Prevista come portante sul solaio grezzo.",
            (Some(Foot::Tragabsicht), false) => " Tragend geplant auf Rohdecke.",
            (Some(Foot::Estrich), true) => " Sul massetto.",
            (Some(Foot::Estrich), false) => " Auf Estrich.",
            (Some(Foot::Rohdecke), true) => " Sul solaio grezzo.",
            (Some(Foot::Rohdecke), false) => " Auf Rohdecke.",
            (None, true) => " Appoggio presunto sul solaio grezzo.",
            (None, false) => " Rohdecke angenommen.",
        });
        if self.report.as_ref().is_some_and(|r| r.warning) {
            text.push_str(if it { " Verificare i raccordi della parete." } else { " Wandanschluss prüfen." });
        }
        if let Some(report) = &self.report {
            text.push_str(&report.lintel_voice(it));
            text.push_str(&report.header_voice(it));
            text.push_str(report.requests.note(it));
            text.push_str(&report.network_voice(it));
        }
        text.push_str(&self.furniture.spoken(it));
        text.push_str(if it { " Portata non verificata." } else { " Tragfähigkeit ungeprüft." });
        text
    }

    pub(super) fn wall(&self) -> u32 {
        self.before.base.wall
    }
}

fn wall(t: &Target) -> R<Item> {
    t.base
        .members
        .iter()
        .find(|i| i.id == t.base.wall)
        .cloned()
        .ok_or("Bezugswand fehlt.".into())
}
pub(super) fn write_floor(doc: &mut Doc, book: &mut Book, ix: usize, mut next: Doc) -> R<()> {
    if let Some(h) = book.house.as_mut() {
        let current = h.active;
        h.switch(doc, ix);
        h.unique(&mut next);
        *doc = next;
        h.switch(doc, current);
        h.check(doc)?;
    } else if ix == 0 {
        *doc = next
    } else {
        return Err("Geschoss fehlt.".into());
    }
    Ok(())
}
impl Plan {
    pub(super) fn execute_package(
        &mut self,
        base: &Target,
        a: &Action,
        w: ResultWall,
    ) -> R<String> {
        self.execute_wall(base,a,w,self.live.talk.local)
    }
    pub(super) fn execute_wall(&mut self,base:&Target,a:&Action,mut w:ResultWall,local:bool)->R<String>{
        let id = base.base.wall;
        let ix = self.book.level(id);
        let spec = w.spec.as_ref().unwrap_or(&base.spec);
        if a.ziegel && !spec.gemauerte_innenwand() {
            return Err("Für Ziegel bitte den Innenwandaufbau angeben.".into());
        }
        let mut book = self.book.clone();
        if let Some(s) = w.spec.as_ref() {
            book.store(&base.base, s);
        }
        let mut changes = vec![w.summary.clone()];
        if a.bis_uk_decke {
            let height = crate::schichten::target_height(&self.doc, &book, &w.item)?;
            if let Some(s) = w.spec.as_ref().or(base.stored.as_ref()) {
                s.dimensions((height * 1000.) as f32, None)?;
            }
            changes.push(format!(
                "Bis UK Decke · {:.0} → {:.0} mm",
                w.item.height * 1000.,
                height * 1000.
            ));
            w.item.height = height;
        }
        let plan = self.book.plan(&self.doc, id);
        // Unveränderte Nachbaröffnungen nicht erneut auf eine schräge Achse projizieren.
        let mut next = if w.item == wall(base)? {
            plan.clone()
        } else {
            crate::kern::apply(
                plan,
                &[Op::Set {
                    item: w.item.clone(),
                }],
            )?
        };
        let mut doc = self.doc.clone();
        if let Some(windows) = &a.fenster_neu {
            if a.tuer_mm.is_some()
                || a.tuer_aendern.is_some()
                || a.fenster_aendern.is_some()
                || a.spiegeln
            {
                return Err(
                    "Neue Fenster separat von Tür, Öffnungsänderung oder Achsumkehr anlegen."
                        .into(),
                );
            }
            next = windows.insert(&next, &w.item)?;
        }
        if a.tuer_lage.is_some() && (a.tuer_mm.is_none() || a.spiegeln) {
            return Err("Türlage mit neuer Tür und unveränderter Achsrichtung angeben.".into());
        }
        if let Some(mm) = a.tuer_mm {
            if base.opening.is_some()
                || base.base.members.iter().any(|i| i.kind == Kind::Door)
                || !(500..=2400).contains(&mm)
            {
                return Err(
                    "Vorhandene Tür oder ungültige Öffnungsbreite. Gruppe unverändert.".into(),
                );
            }
            let length = w.item.a.dist(w.item.b);
            let width = f64::from(mm) / 1000.;
            let along = match &a.tuer_lage {
                Some(pos) => pos.center(length, width, None)?,
                None => length / 2.,
            };
            let center = w.item.a + (w.item.b - w.item.a) * (along / length);
            let door = crate::kern::opening(&next, id, center, Kind::Door, mm as f64 / 1000.)?;
            next = crate::kern::apply(&next, &[Op::Add { item: door }])?;
            changes.push(format!("Tür · Öffnung {mm} × 2100 mm · Laibung ab Start {:.0} mm · ab Ende {:.0} mm · Anschlag prüfen",
                (along-width/2.)*1000., (length-along-width/2.)*1000.));
        }
        let correction = match (&a.tuer_aendern, &a.fenster_aendern) {
            (Some(_), Some(_)) => return Err("Bitte nur eine Öffnung je Schritt ändern.".into()),
            (Some(edit), None) => Some((edit, Kind::Door)),
            (None, Some(edit)) => Some((edit, Kind::Window)),
            _ => None,
        };
        if let Some((edit, kind)) = correction {
            if a.tuer_mm.is_some() || a.spiegeln {
                return Err(
                    "Öffnungsänderung separat von Neuanlage und Achsumkehr ausführen.".into(),
                );
            }
            let (updated, summary) = edit.apply(&next, &book, &w.item, base.opening, kind)?;
            next = updated;
            changes.push(summary);
        }
        if a.ziegel {
            changes.push("Ziegelmauerwerk vorgesehen · Produkt offen".into())
        }
        use crate::platte::boden::{self, Foot};
        let mut requested_foot = None;
        if a.tragabsicht_aufheben {
            if a.tragend || base.foot != Some(Foot::Tragabsicht) {
                return Err("Tragabsicht fehlt oder Auftrag widersprüchlich. Wandgruppe unverändert.".into());
            }
            changes.push("Tragabsicht aufgehoben · Lastabtrag weiterhin ungeprüft".into());
        }
        if a.auf_estrich.is_some() || a.tragend || a.tragabsicht_aufheben {
            let bearing = a.tragend || (base.foot == Some(Foot::Tragabsicht) && !a.tragabsicht_aufheben);
            let screed = a.auf_estrich.unwrap_or(base.foot == Some(Foot::Estrich));
            if bearing && screed {
                return Err(
                    "Konflikt zwischen Tragabsicht und Estrich. Wandgruppe unverändert.".into(),
                );
            }
            let foot = if bearing {
                Foot::Tragabsicht
            } else if screed {
                Foot::Estrich
            } else {
                Foot::Rohdecke
            };
            changes.push(format!("Wandfuß · {}", foot.label()));
            requested_foot = Some(foot);
        }
        if a.tragend {
            changes.push("Tragend vorgesehen · Lastabtrag und Auflager ungeprüft".into())
        }
        // Geschossübergreifend eindeutige Kennungen vor Detailprüfung und Bericht vergeben.
        let added = next
            .items
            .len()
            .checked_sub(plan.items.len())
            .ok_or("Ungültige Objektzahl.")?;
        write_floor(&mut doc, &mut book, ix, next)?;
        let mut furniture = crate::moebel::follow(&self.doc, &self.book, &doc, &book, ix);
        if self.furnishing.freeze {
            furniture.hold();
        }
        if !furniture.blocked.is_empty() {
            return Err(format!("Stellplatz prüfen · Keine Änderung. {}", furniture.obstacles()));
        }
        if !furniture.moves.is_empty() {
            furniture.apply(&mut book, false)?;
            changes.push(furniture.summary(false));
            changes.push(furniture.describe());
        }
        let saved = book.plan(&doc, id);
        let created: Vec<_> = saved
            .items
            .iter()
            .filter(|i| {
                i.host == id
                    && i.kind.is_opening()
                    && !base.base.members.iter().any(|old| old.id == i.id)
            })
            .map(|i| i.id)
            .collect();
        if created.len() != added {
            return Err("Neue Öffnungen konnten nicht zugeordnet werden.".into());
        }
        if a.fenster_neu.is_some() {
            changes.push(format!("{} Fenster angelegt", created.len()));
        }
        let detail_changes = if let Some(detail) = &a.fensterdetail {
            if a.tuer_mm.is_some() || a.tuer_aendern.is_some() || a.spiegeln {
                return Err("Fensteranschluss separat von Tür und Achsumkehr bearbeiten.".into());
            }
            detail.apply(&mut book, &w.item, spec, base, &created)?
        } else {
            Vec::new()
        };
        let mut openings = book
            .plan(&doc, id)
            .items
            .iter()
            .filter(|i| i.host == id && i.kind.is_opening())
            .collect::<Vec<_>>();
        let mut frames = detail_changes;
        for opening in &openings {
            if !base.base.members.contains(opening) {
                oeffnung::check_binding(&book, opening)?;
            }
            if opening.kind == Kind::Window {
                let mut detail = spec.clone();
                if let Some(stored) = book.windows.get(&opening.id) {
                    detail.window_from(stored);
                }
                detail.dimensions(
                    (w.item.height * 1000.) as f32,
                    Some((
                        (opening.a.dist(opening.b) * 1000.) as f32,
                        (opening.height * 1000.) as f32,
                    )),
                )?;
                let Some(frame) = crate::schichten::rahmen_an(&w.item, &book, opening) else {
                    if a.fensterdetail.is_some()
                        && book.windows.get(&opening.id) != self.book.windows.get(&opening.id)
                    {
                        return Err("Fensterdetail passt nicht zum modellierten Wandaufbau.".into());
                    }
                    frames.push(format!(
                        "Fenster #{} · Rahmengeometrie offen · Wandaufbau prüfen",
                        opening.id
                    ));
                    continue;
                };
                let joint = frame.fuge * 1000.;
                // DET-05: Fugen je Kante, der Aufsatzkasten zählt oben mit.
                let (oben, unten) = (frame.oben * 1000., frame.unten * 1000.);
                let fugen = if (oben - joint).abs() < 0.05 && (unten - joint).abs() < 0.05 {
                    format!("Montagefuge {joint:.1} mm umlaufend")
                } else {
                    format!("Abstand zum Rohbau seitlich {joint:.1}, oben {oben:.1}, unten {unten:.1} mm")
                };
                frames.push(format!("Fenster #{} · Rahmen außen {:.1} × {:.1} mm · {fugen} · Rahmentiefe {:.1} mm · Einrückung {:.1} mm · Modellmaß",
                    opening.id,opening.a.dist(opening.b)*1000.-2.*joint,opening.height*1000.-oben-unten,
                    frame.halb*2000.,detail.recess));
            }
        }
        let report = if a.anschluss
            || requested_foot.is_some()
            || !created.is_empty()
            || correction.is_some()
            || a.fensterdetail.is_some()
            || a.material
            || a.ziegel
            || (!openings.is_empty() && w.item != wall(base)?)
        {
            let mut report = fach::Report::run(&book, base, &w.item, spec, &mut openings)?;
            report.layers(book.plan(&doc,id),&book,&w.item,&openings,requested_foot.or(base.foot));
            report.requests.capture(&doc,&book,id);
            if a.lintel.is_some_and(|(id,_)| !id.is_some_and(|door| report.has_lintel(door))) {
                return Err("Kein Platz für diesen Sturzbereich. Wand unverändert.".into());
            }
            report.base_contact(base, &w.item, requested_foot.or(base.foot));
            report.lines.extend(frames);
            if report.network.checked + report.network.unresolved > 0 {
                changes.push(report.collision_status(false));
                changes.extend(report.network.hits.iter().map(|h| h.label(false)));
                changes.extend(report.header_hits.hits.iter().map(|h| h.label(false)));
            }
            changes.extend(report.lines.iter().cloned());
            if !report.requests.note(false).is_empty() {
                changes.push(report.requests.note(false).trim().to_owned());
            }
            Some(report)
        } else {
            None
        };
        changes.retain(|s| !s.is_empty());
        if let Some(foot) = requested_foot {
            boden::set(&doc, &mut book, id, Some(foot))?;
        }
        let mut note = None;
        if a.anschluss
            || a.tragend
            || a.ziegel
            || a.auf_estrich.is_some()
            || !created.is_empty()
            || report.is_some()
            || a.material
        {
            let n = Note {
                origin: vec![],
                suggested: None,
                index: book.history.last().map_or(1, |n| n.index.saturating_add(1)),
                id,
                wall: id,
                changes: changes.clone(),
                request: if local { "Lokaler Wandbefehl" } else { "Wandgruppe im KI-Gespräch" }.into(),
                reason: "Planungsabsicht und geometrische Prüfung".into(),
                check: "Tragfähigkeit und konstruktive Details fachlich prüfen.".into(),
                ai: !local,
                edited: false,
                source: base.base.clone(),
                after: spec.clone(),
            };
            book.history.push(n.clone());
            note = Some(n);
            if book.history.len() > 250 {
                book.history.remove(0);
            }
        }
        let changed = doc != self.doc || book != self.book;
        if changed {
            self.try_commit_all(doc, book, false)?;
            self.show_reflow(furniture.clone());
            let focus = match created.as_slice() {
                [only] if a.fenster_neu.is_some() => *only,
                _ if a.fenster_neu.is_some() => id,
                _ => base.selection(),
            };
            let after = Target::read(self, focus)?;
            self.live.target = Some(after.clone());
            let stack = &mut self.live.talk.undo;
            if stack.len() >= 32 {
                stack.remove(0);
            }
            stack.push(Delta {
                furniture,
                order: self.revision.epoch(),
                local,
                before: base.clone(),
                after,
                created,
                note,
                report,
            });
        }
        Ok(format!(
            " · #{} {} · {}",
            id,
            if changed { "geändert" } else { "unverändert" },
            changes.join(" · ")
        ))
    }

    pub(super) fn undo_package(&mut self) -> R<()> {
        if self.live.talk.slab.is_some() {
            return self.undo_slab();
        }
        let t = &self.live.talk;
        if self.cabinet_step().is_some_and(|(order,_)|
            self.kitchen_step().is_none_or(|(o,_)|o<order) &&
            t.joints.last().is_none_or(|j|j.order<order) &&
            t.above.last().is_none_or(|(o,_)|*o<order) &&
            t.routes.last().is_none_or(|r|r.order<order) &&
            t.undo.last().is_none_or(|d|d.order<order)) {
            let reply=self.undo_cabinet(t.italian)?;
            let t=&mut self.live.talk;
            t.route_reply=Some(reply.clone());
            t.note(reply);
            return Ok(());
        }
        if self.kitchen_step().is_some_and(|(order,_)|
            t.joints.last().is_none_or(|j|j.order<order) &&
            t.above.last().is_none_or(|(o,_)|*o<order) &&
            t.routes.last().is_none_or(|r|r.order<order) &&
            t.undo.last().is_none_or(|d|d.order<order)) {
            let reply=self.undo_kitchen(t.italian)?;
            let t=&mut self.live.talk;
            t.route_reply=Some(kueche::readback(&reply));
            t.note(reply);
            return Ok(());
        }
        if t.joint_last() { return self.undo_joint(); }
        if t.above.last().is_some_and(|(order,_)| t.routes.last().is_none_or(|r|r.order < *order)
            && t.undo.last().is_none_or(|s|s.order < *order)) {
            return self.edit_above(platte::Above::Undo);
        }
        if t.routes.last().is_some_and(|r| t.undo.last().is_none_or(|s|s.order<r.order)) {
            return self.undo_route(None);
        }
        let id = t.undo.last().ok_or("Keine Agentenänderung.")?.wall();
        self.undo_wall_step(id)
    }

    pub(crate) fn track_cabinet_edit(&mut self, old: &crate::moebel::Piece, new: &crate::moebel::Piece) {
        crate::moebel::schrank::update_shifts(
            old, new, self.live.talk.undo.iter_mut().rev().map(|d| &mut d.furniture),
        );
    }

    pub(super) fn undo_wall_step(&mut self, wall_id: u32) -> R<()> {
        let stack = &self.live.talk.undo;
        let index = stack.iter().rposition(|step| step.wall() == wall_id)
            .ok_or_else(|| format!("Wand #{wall_id} · Keine Agentenänderung."))?;
        let step = &stack[index];
        let local = step.local;
        let id = step.wall();
        let current = self.live.target.clone();
        let selection = current
            .as_ref()
            .filter(|t| t.base.wall == id && !step.created.contains(&t.selection()))
            .map_or_else(|| step.before.selection(), Target::selection);
        if self.proposal.is_some()
            || self.job.is_some()
            || self.live.talk.job.is_some()
            || Target::read(self, step.after.selection())? != step.after
        {
            return Err(
                "Konflikt · Wandgruppe geändert oder in Bearbeitung. Keine Rücknahme.".into(),
            );
        }
        let mut book = self.book.clone();
        let mut doc = self.doc.clone();
        let mut ops = vec![];
        for &opening in &step.created {
            if book.types.label(opening).is_some() {
                return Err("Öffnung inzwischen typgebunden. Keine Rücknahme.".into());
            }
            book.windows.remove(&opening);
            ops.push(Op::Delete { id: opening })
        }
        ops.push(Op::Set {
            item: wall(&step.before)?,
        });
        // Wand und Tür gemeinsam prüfen, auch wenn beide Höhen geändert wurden.
        for prior in step
            .before
            .base
            .members
            .iter()
            .filter(|i| i.kind.is_opening())
        {
            if !step.after.base.members.contains(prior) {
                oeffnung::check_binding(&book, prior)?;
                ops.push(Op::Set {
                    item: prior.clone(),
                });
            }
        }
        let mut restored = crate::kern::apply(book.plan(&doc, id), &ops)?;
        // Exakte Originalpunkte erhalten, auch bei schrägen Wandachsen.
        for prior in step
            .before
            .base
            .members
            .iter()
            .filter(|i| i.kind.is_opening())
        {
            let item = restored
                .items
                .iter_mut()
                .find(|i| i.id == prior.id)
                .ok_or("Öffnung fehlt. Keine Rücknahme.")?;
            if item != prior {
                oeffnung::check_binding(&book, prior)?;
                *item = prior.clone();
            }
        }
        crate::kern::validate(&restored)?;
        // Eine reine Anschlussänderung hat keine geänderten Öffnungspunkte.
        for item in step
            .before
            .base
            .members
            .iter()
            .filter(|i| i.kind == Kind::Window)
        {
            let prior = step
                .before
                .window_specs
                .iter()
                .find(|(id, _)| *id == item.id)
                .map(|(_, s)| s);
            if book.windows.get(&item.id) != prior {
                oeffnung::check_binding(&book, item)?;
                if let Some(spec) = prior {
                    book.windows.insert(item.id, spec.clone());
                } else {
                    book.windows.remove(&item.id);
                }
            }
        }
        if let Some(s) = &step.before.stored {
            book.walls.insert(id, s.clone());
        } else {
            book.walls.remove(&id);
        }
        if let Some(note) = &step.note {
            let pos = book
                .history
                .iter()
                .position(|n| n == note)
                .ok_or("Detailvermerk geändert. Keine Rücknahme.")?;
            book.history.remove(pos);
        }
        let ix = book.level(id);
        write_floor(&mut doc, &mut book, ix, restored)?;
        crate::platte::boden::set(&doc, &mut book, id, step.before.foot)?;
        step.furniture.restore(&doc, &mut book, ix)?;
        self.try_commit_all(doc, book, false)?;
        self.live.target = match current {
            Some(t) if t.base.wall != id => Some(t),
            Some(_) => Some(Target::read(self, selection)?),
            None => None,
        };
        let reverted = self.live.talk.undo.remove(index);
        self.follow_cabinet_positions(&reverted.furniture, true);
        if self.live.target.as_ref().is_some_and(|t| t.base.wall == id) {
            self.live.talk.clear_dialog();
        }
        self.live
            .talk
            .note(if local { format!("Wand #{id} · Lokalen Schritt zurückgenommen") } else { format!("Wand #{id} · Letzten KI-Schritt zurückgenommen") });
        Ok(())
    }
}
