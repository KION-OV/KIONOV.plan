//! The analysis assignments are a separate layer of the building model.
//! They never silently redraw a wall or change room areas.
use super::{Model, Plan};
use crate::library::{
    components::*,
    picker::{Finish, Picker},
};
use eframe::egui::Context;
impl Model {
    pub(super) fn inventory(&self) -> Inventory {
        crate::component_inventory!(self, |op: &super::huelle::Opening| op.kind
            == crate::kern::Kind::Window)
    }
    pub(super) fn thermal_inputs(&self) -> [bool; 8] {
        let mut use_default = [false; 8];
        for f in self.faces.iter().filter(|f| f.to.is_none()) {
            if f.opaque > 0. && self.parts.get(&wall(f.wall, true)).is_none() {
                use_default[..4].fill(true);
            }
            for o in &f.openings {
                let glass = o.kind == crate::kern::Kind::Window;
                let id = if glass { window(o.id) } else { door(o.id) };
                if self.parts.get(&id).is_none() {
                    use_default[if glass { 4 } else { 5 }] = true
                }
            }
        }
        for d in self
            .horizontal
            .iter()
            .filter(|d| !d.junction && d.to.is_none())
        {
            if self
                .parts
                .get(&deck(&self.zones[d.from].id, None, d.top))
                .is_none()
            {
                use_default[if d.top { 7 } else { 6 }] = true
            }
        }
        use_default
    }
    pub(super) fn check_inputs(&self, s: &super::Settings, k: usize) -> Check<()> {
        if k != 0 || self.parts.is_empty() {
            return s.check(k, true);
        }
        self.assigned_u()?;
        s.check(0, false)?;
        let g = &s.groups[0];
        for (i, needed) in self.thermal_inputs().iter().enumerate() {
            if *needed
                && (g.source.trim().is_empty()
                    || g.version.trim().is_empty()
                    || g.values.get(i).and_then(|v| v.number).is_none())
            {
                return Err(format!(
                    "Hülle · {} mit Quelle und Version ergänzen.",
                    super::DATA[0].1[i].0
                ));
            }
        }
        Ok(())
    }
    pub(super) fn assigned_u(&self) -> Check<std::collections::BTreeMap<String, f64>> {
        let mut values = std::collections::BTreeMap::new();
        if self.parts.is_empty() {
            return Ok(values);
        }
        let inv = self.inventory();
        self.parts.check_geometry(&inv)?;
        let missing = self.parts.missing_walls(&inv);
        if !missing.is_empty() {
            return Err(format!(
                "{} Außenwände ohne Aufbau · Bauteilbibliothek öffnen.",
                missing.len()
            ));
        }
        for (k, id) in &self.parts.assignments {
            values.insert(k.clone(), self.parts.products[id].u(&inv.0[k])?);
        }
        Ok(values)
    }
}
impl Plan {
    pub(crate) fn open_parts(&mut self) {
        if self.proposal.is_some() {
            self.note("Bitte zuerst den Zeichenvorschlag abschließen.", true);
            return;
        }
        let m = Model::from_plan(&self.doc, &self.book);
        let inv = m.inventory();
        let selected = self.sel.and_then(|id| {
            [window(id), door(id), wall(id, true), wall(id, false)]
                .into_iter()
                .find(|k| inv.0.contains_key(k))
        });
        self.part_dialog = Some((
            m.fingerprint,
            Picker::new(inv, m.parts, selected.as_deref(), false, false),
        ));
    }
    pub(crate) fn parts_ui(&mut self, ctx: &Context) {
        let Some((hash, mut dialog)) = self.part_dialog.take() else {
            return;
        };
        match dialog.show(ctx) {
            Some(Finish::Apply) => {
                let model = Model::from_plan(&self.doc, &self.book);
                let result = (|| -> Check<()> {
                    if hash != model.fingerprint {
                        return Err("Planstand geändert. Bibliothek neu öffnen.".into());
                    }
                    dialog.draft.check_geometry(&model.inventory())?;
                    let mut book = self.book.clone();
                    book.physics = Some(dialog.draft.clone());
                    self.try_commit_all(self.doc.clone(), book, false)?;
                    if self.book.physics.as_ref() != Some(&dialog.draft) {
                        return Err("Änderung nicht übernommen.".into());
                    }
                    Ok(())
                })();
                match result {
                    Ok(()) => {
                        self.note(
                            "Bauphysik zugeordnet. Plan speichern, um die Studie zu aktualisieren.",
                            false,
                        );
                        return;
                    }
                    Err(e) => dialog.error = e,
                }
            }
            Some(Finish::Close) => return,
            None => {}
        }
        self.part_dialog = Some((hash, dialog))
    }
}
