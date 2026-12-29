#[cfg(test)]
mod tests {
    use super::*;
    fn desk() -> Plan {
        let mut p = Plan::new(&Context::default());
        p.sample_workshop();
        p.open_campaign();
        p
    }
    #[test]
    fn approval_across_floors_and_shared_wall_is_atomic() {
        let mut p = desk();
        let old = p.book.clone();
        let plan = p.doc.clone();
        p.campaign.chosen = [21, 22, 57, 58].into_iter().collect();
        p.stage_group(false).unwrap();
        assert_eq!(p.book, old);
        p.take_group().unwrap();
        assert_eq!(p.book.history.len(), 4);
        assert_eq!(p.book.index(), 0);
        assert!(p
            .book
            .windows
            .values()
            .all(|v| v.projection == 60. && v.slope == 6.));
        assert_eq!(p.doc, plan);
        let s = crate::detail::encode(&p.doc, &p.book);
        let (_, read) = crate::detail::decode(s.as_bytes()).unwrap();
        assert_eq!(read, p.book);
        p.history(false);
        assert_eq!(p.book, old);
    }
    #[test]
    fn stale_upper_floor_prevents_partial_release() {
        let mut p = desk();
        p.campaign.chosen = [21, 57].into_iter().collect();
        p.stage_group(false).unwrap();
        p.book.house.as_mut().unwrap().levels[1]
            .plan
            .items
            .iter_mut()
            .find(|i| i.id == 57)
            .unwrap()
            .sill += 0.1;
        let old = p.book.clone();
        assert!(p.take_group().is_err());
        assert_eq!(old, p.book);
        assert_eq!(p.ng.drafts.len(), 2);
    }
    #[test]
    fn queue_tracks_background_floor_and_respects_user_drafts() {
        let mut p = desk();
        p.ng.auto = true;
        let mut b = p.book.clone();
        let h = b.house.as_mut().unwrap();
        h.levels[1]
            .plan
            .items
            .iter_mut()
            .find(|i| i.id == 57)
            .unwrap()
            .sill += 0.1;
        p.commit_all(p.doc.clone(), b, true);
        assert_eq!(p.ng.queue, [57]);
        p.ng.clear_queue();
        p.campaign.chosen = [57].into_iter().collect();
        p.stage_group(false).unwrap();
        p.campaign.chosen = [21, 57].into_iter().collect();
        assert!(p.stage_group(true).is_err());
        assert!(p.ng.queue.is_empty());
    }
    #[test]
    fn batch_skips_no_incompatible_shared_changes() {
        let mut p = desk();
        p.campaign.chosen = [21, 22].into_iter().collect();
        p.stage_group(false).unwrap();
        p.ng.drafts.get_mut(&22).unwrap().spec.impact += 5.;
        assert!(p.take_group().is_err());
        assert!(p.book.history.is_empty());
    }
}
use crate::{
    anschlussdetail::{merke, Bearbeiten, Gruppenwahl},
    anschlussserie as serie,
    app::*,
    detail::{Basis, Book, Draft},
    detail_ui::button,
    detailauftrag::Durch,
    kern::{Doc, Kind},
};
use eframe::egui::*;
use std::collections::BTreeSet;

// Eine Fenstergruppe über mehrere Geschosse. Vorschläge leben im gemeinsamen
// Detailstudio. Alle Prüfungen laufen vor dem einzigen Eintrag im Undo-Verlauf.
pub struct Campaign {
    pub open: bool,
    pub chosen: BTreeSet<u32>,
    pub text: String,
    pub projection: f32,
    pub slope: f32,
    pub message: String,
    pub review: bool,
    pub template: Option<u32>,
    pub expanded: Option<u32>,
    pub all_cuts: bool,
    pub gap: f32,
    pub overlap: f32,
    pub recess: f32,
    /// DET-06: Entscheidung je Gruppe und Vorschläge zu Dämmung und Abdichtung.
    pub(crate) gruppen: Gruppenwahl,
    /// Dämmung und Abdichtung des Vorlagefensters mit vorschlagen.
    pub(crate) angaben: bool,
}
impl Default for Campaign {
    fn default() -> Self {
        Self{open:false,chosen:Default::default(),projection:60.,slope:6.,review:false,message:String::new(),template:None,expanded:None,all_cuts:false,gap:12.,overlap:28.,recess:155.,gruppen:Default::default(),angaben:false,text:"Plane die Fensterbank mit 60 mm Überstand und 6° Neigung. Passe die Montagefuge und die Überdämmung an die jeweilige Laibung und den Sturz an. Behalte Rahmentiefe und Verglasung bei.".into()}
    }
}
fn windows(d: &Doc, b: &Book) -> Vec<(usize, u32, u32, f64, f64)> {
    let mut list = Vec::new();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let floor = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
        list.extend(
            floor
                .items
                .iter()
                .filter(|i| i.kind == Kind::Window)
                .map(|i| (ix, i.id, i.host, i.a.dist(i.b), i.sill)),
        );
    }
    list
}
pub(crate) fn checked_group(d: &Doc, b: &Book, drafts: &[Draft]) -> Result<(Doc, Book), String> {
    if drafts.is_empty() {
        return Err("Fenster zur Übernahme markieren.".into());
    }
    for v in drafts {
        if !v.base.window() || !v.fresh(d, b) {
            return Err(format!(
                "{} hat sich geändert. Vorschlag neu erstellen.",
                v.base.title()
            ));
        }
        if serie::gemeinsam(v) {
            return Err(format!(
                "{} ändert auch Wand oder Platte. Bitte einzeln im Detail prüfen.",
                v.base.title()
            ));
        }
        if (v.spec.total() - v.base.thickness).abs() > 0.05 {
            return Err(format!(
                "{} hat einen unpassenden Wandaufbau. Bitte einzeln prüfen.",
                v.base.title()
            ));
        }
        if !v.error.is_empty() {
            return Err(v.error.clone());
        }
        v.spec.validate(&v.base)?;
    }
    let (mut plan, mut book) = (d.clone(), b.clone());
    let original = book.index();
    for v in drafts {
        let ix = book.level(v.base.id);
        if let Some(h) = book.house.as_mut() {
            h.switch(&mut plan, ix);
        }
        // Nur frühere Fenster derselben freigegebenen Gruppe dürfen den
        // Detail-Cache ändern. Geteilte Parameter sind oben ausgeschlossen.
        let mut pr = v.clone();
        if book.spec(&pr.base) != pr.was {
            return Err("Die Gruppe enthält widersprüchliche Änderungen.".into());
        }
        pr.cache = book.relevant(&pr.base);
        (plan, book) = pr.checked(&plan, &book)?;
    }
    if let Some(h) = book.house.as_mut() {
        h.switch(&mut plan, original);
        h.check(&plan)?
    }
    Ok((plan, book))
}
impl Plan {
    pub fn sample_workshop(&mut self) {
        self.sample_stair();
        self.tool(Tool::Select);
        self.select(Some(21));
        self.fit = true;
        self.book.tech = crate::technik::Systems::sample(&self.doc, &self.book);
        self.sample_rooms();
        *self.saved_book = self.book.clone();
        self.ng.agenda = false;
    }
    pub fn track_details(&mut self, next: &Doc, book: &Book) {
        // Vergleiche je Ebene, damit ein Wechsel der aktiven Ansicht keine
        // fremden Elemente als neu gezeichnet erscheinen lässt.
        if self.book.index() == book.index() {
            self.ng.changed(&self.doc, next);
        }
        if let (Some(a), Some(b)) = (&self.book.house, &book.house) {
            for ix in 0..a.levels.len().min(b.levels.len()) {
                if ix == a.active && ix == b.active {
                    continue;
                }
                let old = a.doc(&self.doc, ix);
                let new = b.doc(next, ix);
                if old != new {
                    self.ng.changed(old, new)
                }
            }
        }
        self.ng.trim_tickets();
        self.auftraege_einplanen(next, book); // DET-01
        if self.ng.auto {
            let mut scheduled = Vec::new();
            for &id in &self.ng.queue {
                if self.ng.briefs.contains_key(&id) {
                    continue;
                }
                if let Some(b) = Basis::read(book.plan(next, id), id) {
                    let mut d = Draft::new(book, b);
                    d.ai = true;
                    d.request =
                        crate::studio::automatic_request(d.base.window(), book.level(id)).into();
                    if d.base.window() {
                        let preset = serie::Vorlage::neu(next, book, self.campaign.template);
                        d.request = serie::auftrag(
                            book,
                            &d,
                            &preset,
                            Some(self.book.plan(&self.doc, id)),
                            &d.request,
                        );
                    }
                    self.ng.briefs.insert(id, d);
                    scheduled.push(id);
                }
            }
            self.ng.assign_groups(&scheduled, true);
        }
    }
    pub fn open_campaign(&mut self) {
        if self
            .campaign
            .template
            .is_some_and(|id| !self.book.windows.contains_key(&id))
        {
            self.campaign.template = None;
        }
        self.campaign.open = true;
        self.campaign.message.clear();
        let list = windows(&self.doc, &self.book);
        self.campaign
            .chosen
            .retain(|id| list.iter().any(|e| e.1 == *id));
        if self.campaign.chosen.is_empty() {
            if let Some(a) = self
                .sel
                .and_then(|id| list.iter().find(|e| e.1 == id))
                .or_else(|| list.first())
            {
                self.campaign.chosen.extend(
                    list.iter()
                        .filter(|e| (e.3 - a.3).abs() < 1e-6 && (e.4 - a.4).abs() < 1e-6)
                        .map(|e| e.1),
                );
            }
        }
        self.campaign.review = self.campaign.chosen.iter().any(|id| {
            self.ng.drafts.contains_key(id)
                || self.ng.queue.contains(id)
                || self.ng.busy.as_ref().is_some_and(|j| j.id == *id)
        });
    }
    pub fn stage_group(&mut self, ai: bool) -> Result<(), String> {
        if self.campaign.chosen.is_empty() {
            return Err("Mindestens ein Fenster markieren.".into());
        }
        let request = self.campaign.text.trim();
        if ai && request.is_empty() {
            return Err("Beschreibe die gewünschte Änderung.".into());
        }
        let preset = self.vorlage();
        let mut tasks = Vec::new();
        for &id in &self.campaign.chosen {
            if self.ng.drafts.contains_key(&id)
                || self.ng.queue.contains(&id)
                || self.ng.busy.as_ref().is_some_and(|w| w.id == id)
            {
                return Err(format!(
                    "F-{id:02} hat bereits einen offenen Auftrag. Unter Prüfung ansehen."
                ));
            }
            let b = Basis::read(self.book.plan(&self.doc, id), id)
                .filter(|b| b.window())
                .ok_or("Das Fenster wurde entfernt.")?;
            let mut draft = Draft::new(&self.book, b);
            if (draft.was.total() - draft.base.thickness).abs() > 0.05 {
                return Err(format!(
                    "F-{id:02} benötigt zuerst einen passenden Wandaufbau."
                ));
            }
            draft.ai = ai;
            if ai {
                draft.request = serie::auftrag(&self.book, &draft, &preset, None, request);
            } else {
                draft.spec.projection = self.campaign.projection;
                draft.spec.slope = self.campaign.slope;
                let ausnahme = preset.ausnahme(&draft.was);
                if self.campaign.all_cuts {
                    draft.spec.gap = self.campaign.gap;
                    draft.spec.overlap = self.campaign.overlap;
                    if !ausnahme {
                        draft.spec.recess = self.campaign.recess;
                    }
                }
                draft.spec.validate(&draft.base)?;
                draft.edited = true;
                draft.request = format!("D01 / D02 / D03   ·   Vergleich mit {}", preset.name);
                draft.reason = if ausnahme {"Abweichender Wandaufbau. Die vorhandene Rahmenlage bleibt erhalten."}else if self.campaign.all_cuts{"Direkteingabe für Fensterbank, Laibung und Sturz."}else{"Direkteingabe der Fensterbankmaße. Laibung und Sturz behalten ihre bisherigen Maße."}.into();
                draft.check = "Wie schließen Laibungsputz und Überdämmung an die Fensterbank und den Sturz an?".into();
            }
            tasks.push((id, draft));
        }
        let ids: Vec<_> = tasks.iter().map(|(id, _)| *id).collect();
        self.ng.assign_groups(&ids, false);
        let vorlage = self.campaign.template.filter(|_| self.campaign.angaben && !ai);
        self.campaign.gruppen.beginnen(&self.book, &ids, vorlage);
        for (id, v) in tasks {
            if ai {
                self.ng.queue.push_back(id);
                self.ng.briefs.insert(id, v);
            } else {
                self.ng.drafts.insert(id, v);
            }
        }
        self.ng.last = std::time::Instant::now();
        self.campaign.expanded = ids.first().copied();
        self.campaign.review = true;
        self.campaign.message.clear();
        Ok(())
    }
    pub fn take_group(&mut self) -> Result<(), String> {
        // DET-06: Ist über Gruppen entschieden, gilt nur diese Auswahl.
        if self.campaign.gruppen.noetig(&self.campaign.chosen) {
            return self.serie_freigeben(Durch::Hand);
        }
        let drafts = self
            .campaign
            .chosen
            .iter()
            .map(|id| {
                self.ng
                    .drafts
                    .get(id)
                    .cloned()
                    .ok_or_else(|| format!("F-{id:02} ist noch nicht zur Prüfung bereit."))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let (d, b) = checked_group(&self.doc, &self.book, &drafts)?;
        self.try_commit_all(d, b, false)?;
        for id in &self.campaign.chosen {
            self.ng.forget(*id);
        }
        self.campaign.open = false;
        self.campaign.review = false;
        self.note(
            format!(
                "{} Fensterdetails übernommen. Strg+Z nimmt die Gruppe zurück.",
                drafts.len()
            ),
            false,
        );
        Ok(())
    }
    pub fn campaign_dialog(&mut self, c: &Context) {
        self.campaign.gruppen.aufraeumen(&self.ng.drafts);
        let mut candidates = windows(&self.doc, &self.book);
        let mut bearbeiten = None;
        let mut close = false;
        let mut edit = None;
        let mut cut = None;
        let mut remove = None;
        let mut restart = None;
        let resp = Modal::new(Id::new("fensterdetails"))
            .frame(Frame::new().fill(WHITE).inner_margin(19).corner_radius(14))
            .show(c, |ui| {
                let gruppen=if self.campaign.review{self.seriengruppen_hoehe(c.screen_rect().height())}else{0.};
                let reserve=if self.campaign.review{274.+gruppen}else if self.campaign.all_cuts{440.}else{405.};
                let h = (c.screen_rect().height() - reserve).clamp(142., 610.);
                let width = (c.screen_rect().width() - 110.).clamp(740., 1000.);
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(bold("Fensterdetails", 21.));
                    ui.label(txt(format!(
                        "{} markiert   ·   {} in der Warteliste",
                        self.campaign.chosen.len(),
                        self.ng.queue.len()
                    )));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.selectable_value(&mut self.campaign.review, true, "Prüfung");
                        ui.selectable_value(&mut self.campaign.review, false, "Auftrag");
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Alle Fenster").clicked() {
                        self.campaign.chosen = candidates.iter().map(|v| v.1).collect();
                    }
                    if ui.button("Aktives Geschoss").clicked() {
                        self.campaign.chosen = candidates
                            .iter()
                            .filter(|v| v.0 == self.book.index())
                            .map(|v| v.1)
                            .collect();
                    }
                    if ui.button("Offene Vorschläge").clicked() {
                        self.campaign.chosen = candidates
                            .iter()
                            .filter(|v| self.ng.drafts.contains_key(&v.1))
                            .map(|v| v.1)
                            .collect();
                        self.campaign.review = true;
                    }
                    if self.campaign.review && ui.button("Nur prüfbare").on_hover_text("Alle fertigen Fenster ohne Konflikt markieren. Gemeinsame Änderungen bleiben zur Einzelprüfung offen.").clicked(){
                        self.campaign.chosen=self.ng.drafts.iter().filter(|(_,d)|serie::bereit(&self.doc,&self.book,d)).map(|(&id,_)|id).collect();
                        self.campaign.message.clear();
                    }
                    if ui.button("Auswahl leeren").clicked() {
                        self.campaign.chosen.clear();
                    }
                    if let Some(job) = &self.ng.busy {
                        ui.spinner();
                        ui.label(
                            bold(
                                format!(
                                    "Lokale KI    F-{:02}   ·   {} s",
                                    job.id,
                                    job.start.elapsed().as_secs()
                                ),
                                13.,
                            )
                            .color(TEAL),
                        );
                    }
                    if !self.ng.queue.is_empty() {
                        if ui
                            .button(if self.ng.paused {
                                "Warteliste starten"
                            } else {
                                "Pausieren"
                            })
                            .clicked()
                        {
                            self.ng.paused = !self.ng.paused;
                            self.ng.single = None;
                            c.request_repaint();
                        }
                    }
                });
                let mut preset=self.vorlage();
                ui.horizontal(|ui|{
                    ui.label(txt("Vergleich"));
                    ComboBox::from_id_salt("detailserie-vorlage").width(151.).selected_text(&preset.name).show_ui(ui,|ui|{
                        ui.selectable_value(&mut self.campaign.template,None,"Standard · 360 mm");
                        for &id in self.book.windows.keys(){
                            let s=serie::Vorlage::neu(&self.doc,&self.book,Some(id));
                            if s.id.is_some() {
                                ui.selectable_value(&mut self.campaign.template,Some(id),s.name);
                            }
                        }
                    });
                    preset=self.vorlage();
                    let mut normal=BTreeSet::new();
                    let mut special=BTreeSet::new();
                    let mut verschoben=BTreeSet::new();
                    for &(_,id,_,_,_) in &candidates{
                        let Some(b)=Basis::read(self.book.plan(&self.doc,id),id)else{continue};
                        let spec=self.book.spec(&b);
                        if preset.ausnahme(&spec){special.insert(id);}else{normal.insert(id);}
                        if self.book.history.iter().any(|n|n.id==id) &&
                            !serie::verschoben(&self.book,&Draft::new(&self.book,b),None).is_empty() {
                            verschoben.insert(id);
                        }
                    }
                    for (title,set) in [("Wie Vorlage",normal),("Andere Wand",special),("Lage geändert",verschoben)]{
                        let caption=format!("{title} · {}",set.len());
                        if ui.add_enabled(!set.is_empty(),Button::new(caption)).on_hover_text("Nur diese Fenster markieren").clicked(){
                            self.campaign.chosen=set;
                            self.campaign.message.clear();
                        }
                    }
                });
                ui.add_space(5.);
                if self.campaign.review {
                    candidates.sort_by_key(|row| self.ng.group_of(row.1));
                }
                ScrollArea::vertical()
                    .id_salt(("serie", self.campaign.review))
                    .max_height(h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if candidates.is_empty() {
                            ui.label(txt("Zeichne zuerst ein Fenster in eine Wand."));
                        }
                        let mut last_group = 0;
                        for &(ix, id, wall, wide, sill) in &candidates {
                            let mut selected = self.campaign.chosen.contains(&id);
                            let pending = self.ng.queue.contains(&id)
                                || self.ng.busy.as_ref().is_some_and(|j| j.id == id);
                            let draft = self.ng.drafts.get(&id);
                            if self.campaign.review && !selected && draft.is_none() && !pending {
                                continue;
                            }
                            let group = self.ng.group_of(id);
                            if self.campaign.review && group > 0 && group != last_group {
                                last_group = group;
                                let ids: Vec<_> = candidates
                                    .iter()
                                    .map(|r| r.1)
                                    .filter(|id| self.ng.group_of(*id) == group)
                                    .collect();
                                let ready = ids
                                    .iter()
                                    .filter(|id| {
                                        self.ng.drafts.get(*id).is_some_and(|d| {
                                            d.error.is_empty() && d.fresh(&self.doc, &self.book)
                                        })
                                    })
                                    .count();
                                ui.horizontal(|ui| {
                                    ui.label(
                                        bold(
                                            format!(
                                                "Gruppe {group}   ·   {ready} von {} zur Prüfung",
                                                ids.len()
                                            ),
                                            13.,
                                        )
                                        .color(TEAL),
                                    );
                                    if ui.button("Nur diese Gruppe markieren").clicked() {
                                        self.campaign.chosen = ids.into_iter().collect();
                                        self.campaign.message.clear();
                                    }
                                });
                            }
                            let status = self.job_label(id);
                            Frame::new()
                                .inner_margin(7)
                                .fill(if selected { SOFT } else { PAPER })
                                .corner_radius(9)
                                .show(ui, |ui| {
                                    ui.set_width(width - 31.);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .checkbox(
                                                &mut selected,
                                                bold(
                                                    format!(
                                                        "{}   /   F-{id:02}",
                                                        self.book.level_name(ix)
                                                    ),
                                                    14.,
                                                ),
                                            )
                                            .changed()
                                        {
                                            if selected {
                                                self.campaign.chosen.insert(id);
                                            } else {
                                                self.campaign.chosen.remove(&id);
                                            }
                                            self.campaign.message.clear();
                                        }
                                        ui.label(txt(format!(
                                            "W-{wall:02}   ·   Breite {:.0} mm    BRH {:.0} mm",
                                            wide * 1000.,
                                            sill * 1000.
                                        )));
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if draft.is_some() {
                                                    if self.campaign.review {
                                                        let showing=self.campaign.expanded==Some(id);
                                                        if ui.selectable_label(showing,"D01–D03").on_hover_text("Drei Schnitte und Feldvergleich anzeigen").clicked(){
                                                            self.campaign.expanded=(!showing).then_some(id);
                                                        }
                                                    }
                                                    if ui.button("Verwerfen").clicked() {
                                                        remove = Some(id)
                                                    }
                                                    if ui.button("Im Detail ändern").clicked() {
                                                        edit = Some(id)
                                                    }
                                                    ui.label(bold(status, 12.).color(TEAL));
                                                } else if pending {
                                                    if self.ng.queue.contains(&id)
                                                        && ui.button("Zurückziehen").clicked()
                                                    {
                                                        remove = Some(id);
                                                    }
                                                    ui.label(txt(status));
                                                } else {
                                                    ui.label(txt("Bestand"));
                                                }
                                            },
                                        );
                                    });
                                    if let Some(b)=Basis::read(self.book.plan(&self.doc,id),id){
                                        let spec=self.book.spec(&b);
                                        let info=preset.eintrag(&spec);
                                        let mut label=txt(info);
                                        if preset.ausnahme(&spec){label=label.color(TEAL).strong();}
                                        ui.label(label);
                                        if self.book.history.iter().any(|n|n.id==id){
                                            let delta=serie::verschoben(&self.book,&Draft::new(&self.book,b),None);
                                            if !delta.is_empty(){ui.label(bold(format!("Seit dem letzten Detail   ·   {delta}"),12.).color(TEAL));}
                                        }
                                    }
                                    if self.campaign.review {
                                        if let Some(v) = draft {
                                            if !v.fresh(&self.doc, &self.book) {
                                                ui.label(
                                                    txt("Konflikt. Fenster, Wand oder Geschoss wurden geändert. Dieser Entwurf bleibt offen.")
                                                        .color(RED),
                                                );
                                            } else if !v.error.is_empty() {
                                                ui.label(txt(&v.error).color(RED));
                                            } else {
                                                if serie::gemeinsam(v) {
                                                    ui.label(bold(format!("W-{:02} oder Geschossplatte gemeinsam geändert. Nur im Einzelanschluss freigeben.",v.base.wall),12.).color(RED));
                                                }
                                                if self.campaign.expanded==Some(id) && v.spec.validate(&v.base).is_ok(){
                                                    if let Some(which)=serie::vergleich(ui,&self.campaign.gruppen.ergebnis(&self.ng.drafts,&self.campaign.chosen,v),&preset,&self.book) {
                                                        edit=Some(id);
                                                        cut=Some(which);
                                                    }
                                                }
                                                ui.label(
                                                    bold(v.changes().join("     ·     "), 13.)
                                                        .color(TEAL),
                                                );
                                                ui.label(txt(&v.reason));
                                                ui.label(txt(format!("Prüfpunkt   {}", v.check)));
                                                if v.ai {
                                                    ui.label(txt(&v.request));
                                                }
                                            }
                                            if !v.error.is_empty()
                                                || !v.fresh(&self.doc, &self.book)
                                            {
                                                if ui
                                                    .button(if v.edited || !v.ai {
                                                        "Eigene Änderungen neu prüfen"
                                                    } else {
                                                        "Auftrag neu starten"
                                                    })
                                                    .clicked()
                                                {
                                                    restart = Some(id);
                                                }
                                            }
                                        }
                                    }
                                });
                        }
                    });
                ui.add_space(6.);
                if !self.campaign.message.is_empty() {
                    ui.label(txt(&self.campaign.message).color(RED));
                }
                if self.campaign.review {
                    bearbeiten = self.seriengruppen(ui, gruppen);
                }
                if !self.campaign.review {
                    ui.separator();
                    ui.horizontal(|ui|{
                        ui.label(bold("Direkt vorgeben", 14.));
                        ui.checkbox(&mut self.campaign.all_cuts,"Laibung und Sturz anpassen");
                        if ui.button("Maße aus Vorlage lesen").clicked(){
                            self.campaign.all_cuts=true;
                            self.campaign.projection=preset.spec.projection;
                            self.campaign.slope=preset.spec.slope;
                            self.campaign.gap=preset.spec.gap;
                            self.campaign.overlap=preset.spec.overlap;
                            self.campaign.recess=preset.spec.recess;
                        }
                        let vorlage=self.campaign.template.is_some_and(|id|self.book.anschlussdetails.zu(id).is_some());
                        ui.add_enabled(vorlage,Checkbox::new(&mut self.campaign.angaben,"Dämmung und Abdichtung der Vorlage"))
                            .on_disabled_hover_text("Unter „Vergleich“ ein Fenster mit ausgearbeitetem Anschluss wählen.");
                    });
                    if self.campaign.all_cuts{
                        ui.horizontal_wrapped(|ui|{
                            ui.label(txt("Fuge"));
                            ui.add(DragValue::new(&mut self.campaign.gap).range(5.0..=30.0).suffix(" mm"));
                            ui.label(txt("Überdämmung"));
                            ui.add(DragValue::new(&mut self.campaign.overlap).range(0.0..=55.0).suffix(" mm"));
                            ui.label(txt("Einrückung"));
                            ui.add(DragValue::new(&mut self.campaign.recess).range(20.0..=600.0).suffix(" mm"));
                            ui.label(txt("Bei anderem Wandaufbau bleibt die Rahmenlage erhalten."));
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label(txt("Überstand"));
                        ui.add(
                            DragValue::new(&mut self.campaign.projection)
                                .range(20.0..=100.0)
                                .suffix(" mm"),
                        );
                        ui.label(txt("Neigung"));
                        ui.add(
                            DragValue::new(&mut self.campaign.slope)
                                .range(1.0..=12.0)
                                .speed(0.1)
                                .suffix("°"),
                        );
                        if button(ui, 172., "Maße vorprüfen", false).clicked() {
                            if let Err(s) = self.stage_group(false) {
                                self.campaign.message = s
                            }
                        }
                    });
                    ui.label(bold("Auftrag an die lokale KI", 14.));
                    ui.add(
                        TextEdit::multiline(&mut self.campaign.text)
                            .char_limit(1200)
                            .desired_rows(2)
                            .desired_width(width - 20.),
                    );
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if button(ui, 120., "Schließen", false).clicked() {
                        close = true;
                    }
                    ui.label(txt(if self.campaign.review {
                        "Nur die markierten Details werden gemeinsam übernommen."
                    } else {
                        "Die KI bearbeitet die Fenster nacheinander, während du weiterzeichnest."
                    }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.campaign.review {
                            let knopf = button(ui, 210., "Auswahl übernehmen", true);
                            if merke(knopf, "Auswahl übernehmen").clicked() {
                                if let Err(s) = self.take_group() {
                                    self.campaign.message = s
                                }
                            }
                        } else if button(ui, 210., "KI-Serie vorbereiten", true).clicked() {
                            if let Err(s) = self.stage_group(true) {
                                self.campaign.message = s
                            }
                        }
                    });
                });
            });
        if let Some(id) = remove {
            self.ng.forget(id);
            self.campaign.chosen.remove(&id);
        }
        if let Some(id) = restart {
            self.campaign.message = self.restart_detail(id).err().unwrap_or_default();
            c.request_repaint();
        }
        if close || resp.should_close() {
            self.campaign.open = false;
        }
        match bearbeiten {
            Some(Bearbeiten::Masse(id, schnitt)) => (edit, cut) = (Some(id), Some(schnitt)),
            Some(Bearbeiten::Angaben(id)) => self.serienangaben_oeffnen(id),
            None => {}
        }
        if let Some(id) = edit {
            self.campaign.open = false;
            self.open_detail(id);
            if let Some(cut) = cut.filter(|_| self.ng.open && self.ng.id == id) {
                self.ng.view(cut)
            }
        }
    }
}
