use super::werte::{diffs, dims, hint, title, traits};
use super::*;
impl Pad {
    pub(super) fn reload(&mut self) -> R<()> {
        self.versions = None;
        let s = self
            .shelf
            .as_ref()
            .ok_or("Kein lokaler Büroordner. Die Projektstände bleiben eingebettet.")?;
        let mut v = s.all(None)?;
        v.sort_by(|a, b| {
            a.name()
                .cmp(b.name())
                .then_with(|| b.revision().cmp(&a.revision()))
        });
        self.versions = Some(v);
        Ok(())
    }
    fn switch_to(&mut self, d: Draft) {
        self.basis = d.clone();
        self.draft = d;
        self.shown = self
            .focus
            .filter(|id| self.draft.selected.contains_key(id))
            .or_else(|| self.draft.selected.keys().next().copied());
        self.task.clear();
        self.search.clear();
        self.goto(Page::Profile);
        self.info =
            "Entwurf geöffnet. Projekt und Büro bleiben bis zur Freigabe unverändert.".into();
    }
    fn ask_switch(&mut self, d: Draft) {
        if self.dirty() {
            self.pending = Some(Pending::Switch(Box::new(d)));
            self.side = true;
            self.top = true
        } else {
            self.switch_to(d)
        }
    }
    pub(in crate::typen::familie) fn request_save(&mut self) -> R<()> {
        if !self.editable() {
            return Err("Entwurf vor dem Sichern prüfen.".into());
        }
        let shelf = self.shelf.as_ref().ok_or("Kein Büroordner.")?;
        let v = shelf.review(&self.draft.release()?)?;
        if v.same {
            return Err("Dieser Stand ist bereits gesichert.".into());
        }
        self.side = true;
        self.top = true;
        self.pending = Some(Pending::Publish(v));
        self.clear();
        Ok(())
    }
    pub(in crate::typen::familie) fn approve(&mut self) -> R<()> {
        match self.pending.take() {
            None => return Err("Keine ausstehende Bestätigung.".into()),
            Some(Pending::Close) => self.close = true,
            Some(Pending::Switch(d)) => self.switch_to(*d),
            Some(Pending::Publish(v)) => {
                if self.stale || self.draft.release()? != v.release {
                    return Err("Geänderter Entwurf. Das Büro bleibt unverändert.".into());
                }
                let name = v.release.title();
                let _written = self
                    .shelf
                    .as_ref()
                    .ok_or("Büroordner fehlt.")?
                    .publish(&v)?;
                self.draft.base = Some(v.release);
                // Gesicherte Parameter verlieren ihren Entwurfsstatus. Die
                // noch nicht bestätigte Fensterwahl bleibt projektbezogen.
                self.basis.base = self.draft.base.clone();
                self.basis.config = self.draft.config.clone();
                self.basis.note = self.draft.note.clone();
                self.goto(Page::Library);
                self.info = format!("{name} im Büro gesichert. Änderungen im Haus separat prüfen.");
                self.reload()?;
            }
        }
        Ok(())
    }
    pub(super) fn library(&mut self, ui: &mut Ui, p: &Plan) {
        let mut next = None;
        let mut choose = |ui: &mut Ui, v: &Release, tag: &str| {
            let x = ui.selectable_label(self.draft.base.as_ref() == Some(v), bold(v.title(), 13.5));
            hint(
                ui,
                format!(
                    "{} · {} · {}",
                    tag,
                    &v.series()[..8],
                    dims(v.entry.config.dims())
                ),
            );
            if x.clicked() {
                next = Some(v.clone())
            }
        };
        title(ui, "Im Haus eingebettet");
        let mut count = 0;
        for v in p
            .book
            .types
            .definitions
            .values()
            .filter_map(|t| t.family.as_ref())
        {
            choose(ui, v, "Projekt");
            count += 1;
        }
        if count == 0 {
            hint(ui, "Das Haus enthält noch keine eigene Fensterfamilie.")
        }
        ui.add_space(5.);
        ui.separator();
        title(ui, "Bürovorlagen auf diesem PC");
        let mut refresh = false;
        let mut import = false;
        if let Some(s) = &self.shelf {
            ui.label(txt(s.root.display().to_string()).color(SUB).size(12.));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if self.versions.is_some() {
                        "Aktualisieren"
                    } else {
                        "Vorlagen anzeigen"
                    })
                    .clicked()
                {
                    refresh = true
                }
                if ui.button("Datei öffnen …").clicked() {
                    import = true
                }
            });
            if let Some(list) = &self.versions {
                if list.is_empty() {
                    hint(ui, "Noch keine lokalen Vorlagen.")
                }
                for v in list {
                    let tag = if let Some((_, project)) = p
                        .book
                        .types
                        .definitions
                        .iter()
                        .filter_map(|(n, d)| Some((n, d.family.as_ref()?)))
                        .find(|(_, q)| q.series() == v.series())
                    {
                        if project == v {
                            "Auch im Haus"
                        } else if v.admits(project).is_ok() {
                            "Neuer Stand"
                        } else if project.admits(v).is_ok() {
                            "Älterer Stand"
                        } else {
                            "Versionskonflikt"
                        }
                    } else {
                        "Nur im Büro"
                    };
                    ui.push_id(&v.digest, |ui| choose(ui, v, tag));
                }
            }
        } else {
            hint(
                ui,
                "Büroordner nicht eingerichtet. Die eingebetteten Werte bleiben nutzbar.",
            );
        }
        if refresh {
            self.clear();
            if let Err(e) = self.reload() {
                self.error = e
            }
        }
        if import {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("KIONOV · Fensterfamilie", &["kfenster"])
                .pick_file()
            {
                match self.shelf.as_ref().unwrap().import_copy(&path) {
                    Ok(q) => next = Some(q),
                    Err(e) => self.error = e,
                }
            }
        }
        if let Some(v) = next {
            match Draft::use_release(p, &v, self.focus) {
                Ok(d) => self.ask_switch(d),
                Err(e) => self.error = e,
            }
        }
        ui.separator();
        if ui.button("Neue Familie").clicked() {
            self.ask_switch(Draft::new(p, self.focus))
        }
        if ui.button("Als neue Variante").clicked() {
            let mut d = Draft::new(p, self.focus);
            d.config = self.draft.config.clone();
            d.selected = self.draft.selected.clone();
            d.config.name = format!(
                "{} · Variante",
                d.config
                    .name
                    .chars()
                    .take(29)
                    .collect::<String>()
                    .trim_end()
            );
            self.ask_switch(d)
        }
        hint(ui,"Eine Variante erhält eine eigene Kennung. Im Projekt kannst du einzelne Fenster der neuen Variante zuweisen.");
    }
    pub(super) fn consent(&self, ui: &mut Ui) {
        match &self.pending {
            Some(Pending::Close) => {
                title(ui, "Fensterentwurf verwerfen?");
                hint(
                    ui,
                    "Übrig bleiben die bisherige Planung und die bereits gesicherten Bürovorlagen.",
                );
            }
            Some(Pending::Switch(d)) => {
                title(ui, "Ungesicherte Änderungen verwerfen?");
                hint(ui, format!("Nächster Entwurf · {}", d.config.name));
                hint(
                    ui,
                    "Öffnungen und gespeicherte Vorlagen bleiben unverändert.",
                );
            }
            Some(Pending::Publish(v)) => {
                title(ui, "Bürovorlage prüfen");
                ui.label(bold(v.release.title(), 15.).color(TEAL));
                hint(ui, v.path.display().to_string());
                if let Some(old) = &v.previous {
                    hint(ui, format!("Bisher · {}", old.title()));
                    diffs(ui, &old.entry.config, &v.release.entry.config)
                } else {
                    traits(ui, &v.release.entry.config)
                }
                title(ui, "Ablage");
                hint(ui,"Neue, eigenständige Datei. Andere Projekte behalten ihre eingebettete Version. Keine Projektmaße oder Auftragstexte werden in der Vorlage gesichert.");
                hint(ui, format!("SHA-256 · {}", v.release.digest));
            }
            None => (),
        }
    }
    pub(super) fn review(&mut self, ui: &mut Ui) {
        let Some(r) = &self.receipt else { return };
        title(ui, format!("{} Fenster prüfen", r.rows.len()));
        ui.label(bold(r.release.title(), 15.).color(TEAL));
        if let Some(old) = &r.previous {
            diffs(ui, &old.entry.config, &r.release.entry.config)
        } else {
            traits(ui, &r.release.entry.config)
        }
        if let Some(o) = &r.order {
            ui.separator();
            title(ui, o.source.as_deref().unwrap_or("Auftrag"));
            hint(ui, o.explain());
            if r.release.entry.config != o.config {
                title(ui, "Manuell korrigiert");
                diffs(ui, &o.config, &r.release.entry.config);
            }
        }
        ui.separator();
        hint(
            ui,
            format!(
                "Änderung der Öffnungsfläche {:+.3} m² · Wandvolumen {:+.3} m³",
                r.delta_area, r.delta_volume
            )
            .replace('.', ","),
        );
        if !r.removed.is_empty() {
            title(ui, "Aus der bisherigen Familie lösen");
            hint(ui, "Rohmaße bleiben. Die automatische Teilung wird aktiv.");
            for chunk in r.removed.chunks(8) {
                ui.label(
                    txt(chunk
                        .iter()
                        .map(|n| format!("#{n}"))
                        .collect::<Vec<_>>()
                        .join(", "))
                    .color(RED)
                    .size(13.),
                );
            }
        }
        for change in &r.rows {
            ui.separator();
            let title = format!("{} · #{}   Wand #{}", change.floor, change.id, change.wall);
            if ui
                .selectable_label(self.shown == Some(change.id), bold(title, 13.5))
                .clicked()
            {
                self.shown = Some(change.id);
                if self.narrow {
                    self.side = false
                }
            }
            hint(
                ui,
                format!(
                    "Bisher · {}",
                    change.prior_title.as_deref().unwrap_or("ohne Typ")
                ),
            );
            hint(ui, dims(change.prior));
            ui.label(bold(dims(change.next), 13.).color(TEAL));
            let x = change.result;
            hint(
                ui,
                format!(
                    "{} · Fuge {} · {:.3} m² Glas",
                    change.mode.label(),
                    mm_fmt(change.gap_mm),
                    x.glass_area()
                )
                .replace('.', ","),
            );
            hint(
                ui,
                format!(
                    "A {} · B {} · Höhe {}",
                    metres(x.left),
                    metres(x.right),
                    metres(x.height)
                ),
            );
        }
        ui.collapsing("Prüfsumme der Vorlage", |ui| hint(ui, &r.release.digest));
    }
}
