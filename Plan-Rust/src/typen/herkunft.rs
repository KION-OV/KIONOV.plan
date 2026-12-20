//! Ein einzelner Entwurf kann die Vorlage einer gemeinsamen Änderung sein.
//! Der Entwurf bleibt bis zur Übernahme in der Detailprüfung erhalten.
use super::*;
use crate::detail::Draft;

fn wall_code(id: u32) -> String {
    format!("W-{id:02}")
}
fn exact(a: &Draft, b: &Draft) -> bool {
    a.base == b.base
        && a.was == b.was
        && a.spec == b.spec
        && a.ai == b.ai
        && a.edited == b.edited
        && a.request == b.request
        && a.reason == b.reason
        && a.check == b.check
        && a.suggested == b.suggested
        && a.error == b.error
}
impl Edit {
    pub(super) fn from_detail(d: &Doc, b: &Book, proposal: &Draft) -> Result<Self, String> {
        if proposal.base.window()
            || proposal.plate_order.is_some()
            || proposal.base.wall != proposal.base.id
        {
            return Err("Für den Typ ein Wanddetail wählen.".into());
        }
        let id = proposal.base.id;
        let selected = b.types.links.get(&id);
        if selected.is_some_and(|l| l.local & 1 != 0) {
            return Err("Die Wand hat eine eigene Dicke oder einen eigenen Aufbau. Für eine gemeinsame Änderung zuerst eine Wand ohne diese Ausnahme wählen.".into());
        }
        let a = Assembly::from_spec(&proposal.spec);
        let mut same = proposal.was.clone();
        a.write(&mut same);
        if same != proposal.spec || same == proposal.was {
            return Err("Für den gemeinsamen Typ nur Wandlagen, Baustoff oder Fensterlage ändern. Boden und Sockel separat prüfen.".into());
        }
        proposal.checked(d, b)?;
        let mut e = Edit::start(d, b, Kind::Wall, selected.map(|s| s.source), Some(id));
        if e.def.assembly.is_none() {
            e.bind_assembly(&proposal.was)
        }
        e.def.mm[0] = a.mm();
        e.def.assembly = Some(a);
        e.detail = Some(Box::new(proposal.clone()));
        Ok(e)
    }
    pub(super) fn link_note(&self, d: &Doc, b: &Book, out: &mut Book) -> Result<(), String> {
        let Some(brief) = &self.detail else {
            return Ok(());
        };
        let id = brief.base.id;
        let Some(a) = self
            .def
            .assembly
            .as_ref()
            .filter(|_| !self.remove && self.def.kind == Kind::Wall)
        else {
            return Err(
                "Den vorgeschlagenen Aufbau im Typ belassen oder zum Detail zurückkehren.".into(),
            );
        };
        if !self
            .rows
            .iter()
            .any(|r| r.item.id == id && r.selected && r.local & 1 == 0)
        {
            return Err(format!(
                "Die Ausgangswand {} muss den Aufbau des Typs erhalten.",
                wall_code(id)
            ));
        }
        let mut accepted = (**brief).clone();
        a.write(&mut accepted.spec);
        if Assembly::from_spec(&accepted.was) == *a {
            return Err("Gegenüber dem Ausgangsdetail hat sich kein Aufbau geändert.".into());
        }
        accepted.edited |= accepted.spec != brief.spec;
        let (_, mut result) = accepted.checked(d, b)?;
        let Some(mut note) = result.history.pop() else {
            return Err("Nachweis des Entwurfs fehlt.".into());
        };
        let members = self
            .rows
            .iter()
            .filter(|r| r.selected && r.local & 1 == 0)
            .map(|r| wall_code(r.item.id))
            .collect::<Vec<_>>();
        note.origin.insert(
            0,
            format!(
                "Typ W-T{:02} · {} · Ausgangswand {}",
                self.id,
                self.def.name,
                wall_code(id)
            ),
        );
        for group in members.chunks(24) {
            note.origin.push(group.join(", "))
        }
        note.changes.insert(
            0,
            format!(
                "Gemeinsamer Aufbau · {} · {} {}",
                self.def.name,
                members.len(),
                if members.len() == 1 { "Wand" } else { "Wände" }
            ),
        );
        out.history.push(note);
        if out.history.len() > 250 {
            out.history.remove(0);
        }
        Ok(())
    }
    pub(super) fn detail_line(&self, ui: &mut Ui) {
        let Some(d) = &self.detail else { return };
        let label = if d.ai {
            "KI-Vorschlag"
        } else {
            "Manueller Entwurf"
        };
        let mut spec = d.spec.clone();
        if let Some(a) = &self.def.assembly {
            a.write(&mut spec)
        }
        let changed = spec != d.spec || d.edited;
        let title = format!(
            "{label} · {}{}",
            wall_code(d.base.id),
            if changed { " · korrigiert" } else { "" }
        );
        ui.label(bold(&title, 13.).color(TEAL));
        let caption = |s: &Spec| format!("{} · {} mm", s.core_name(), fmt(s.total() as f64));
        ui.label(txt(format!("{} → {}", caption(&d.was), caption(&spec))).size(13.));
        if !d.check.is_empty() {
            ui.label(txt(&d.check).size(12.).color(SUB));
        }
        ui.collapsing("Auftrag und Änderungen", |ui| {
            if !d.request.is_empty() {
                ui.label(txt(&d.request).size(13.));
            }
            if !d.reason.is_empty() {
                ui.label(txt(&d.reason).size(13.));
            }
            for change in d.was.changes(&spec) {
                ui.label(bold(change, 12.));
            }
            if let Some(before) = d.suggested.as_ref().filter(|v| **v != spec) {
                ui.label(bold("Korrekturen am Vorschlag", 12.).color(TEAL));
                for change in before.changes(&spec) {
                    ui.label(txt(change).size(12.));
                }
            }
        });
        ui.separator();
    }
}
impl Plan {
    pub(crate) fn detail_as_type(&mut self, id: u32) -> Result<(), String> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err("Den Grundrissauftrag zuerst abschließen.".into());
        }
        if self.ng.busy.as_ref().is_some_and(|w| w.id == id) || self.ng.queue.contains(&id) {
            return Err("Die Detailbearbeitung läuft noch.".into());
        }
        let draft = self.ng.drafts.get(&id).ok_or("Das Wanddetail fehlt.")?;
        let edit = Edit::from_detail(&self.doc, &self.book, draft)?;
        self.types.dialog(Some(edit));
        self.ng.open = false;
        Ok(())
    }
    pub(super) fn draft_current(&self) -> Result<Option<u32>, String> {
        let Some(d) = self.types.edit.as_ref().and_then(|e| e.detail.as_ref()) else {
            return Ok(None);
        };
        let id = d.base.id;
        if self.job.is_some()
            || self.ng.busy.as_ref().is_some_and(|w| w.id == id)
            || self.ng.queue.contains(&id)
            || !self.ng.drafts.get(&id).is_some_and(|s| exact(s, d))
            || !d.fresh(&self.doc, &self.book)
        {
            return Err("Der Auftrag oder der Bezug zur Ausgangswand hat sich geändert. Zum Detail zurückkehren.".into());
        }
        Ok(Some(id))
    }
    pub(super) fn accept_kind(&mut self, mut trial: Preview) -> Result<(), String> {
        let origin = self.draft_current()?;
        if let Some(e) = self.types.edit.as_ref() {
            if let Some(d) = e.detail.as_ref() {
                let ids = e
                    .rows
                    .iter()
                    .filter(|r| r.selected && r.local & 1 == 0)
                    .map(|r| r.item.id)
                    .collect();
                crate::aufmass::belege::details(
                    &self.doc,
                    &self.book,
                    d,
                    &trial.doc,
                    &mut trial.book,
                    Some(ids),
                )?;
            }
        }
        let mut shift = trial.changes.shift;
        if self.furnishing.freeze {
            shift.hold();
        }
        shift.apply(&mut trial.book, false)?;
        self.try_commit_all(trial.doc, trial.book, true)?;
        self.show_reflow(shift);
        self.types.dialog(None);
        if let Some(id) = origin {
            self.ng.forget(id);
            self.open_detail(id);
            self.ng.tab = 2;
        }
        self.out.local = None;
        self.out.last_folder.clear();
        Ok(())
    }
    pub(super) fn leave_type(&mut self) {
        let source = self
            .types
            .edit
            .as_ref()
            .and_then(|e| e.detail.as_ref())
            .map(|d| d.base.id);
        self.types.dialog(None);
        if let Some(id) = source {
            self.open_detail(id);
        }
    }
}
