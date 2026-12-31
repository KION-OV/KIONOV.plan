//! Drawing and evidence panels for an open host model.
use crate::{
    klimahaus::{
        documents,
        static137::{Settings, application, review},
    },
    store,
    study::Study,
    ui::{pages::table, style::*},
};
use egui::{Rect, ScrollArea, Ui};

mod drawings;
mod photos;
mod static_view {
    use egui::Ui;
    use std::thread::JoinHandle;
    include!("../fach/job.rs");
}
#[derive(Default)]
pub(super) struct Plans {
    drawings: drawings::State,
    photos: [photos::Editor; 2],
    document: [usize; 2],
}
impl Plans {
    pub fn pending(&self) -> bool {
        self.photos.iter().any(photos::Editor::pending)
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        mut area: Rect,
        study: &Study,
        page: usize,
        pending: bool,
    ) -> Option<Settings> {
        let c = study.case();
        let l = study.lang;
        let mut settings = Settings::for_case(&study.project, c);
        let width = if area.width() < 1060. { 252. } else { 310. };
        let side = Rect::from_min_max(egui::pos2(area.right() - width, area.top()), area.max);
        area.max.x = side.left() - 10.;
        let mut tools = sub(ui, side, ("kh-tools", page, study.selected));
        let mut changed = None;
        if page == 38 {
            self.drawings.embedded = true;
            self.drawings.completed(ui, study, l);
            self.drawings.page(ui, area, study, l);
            ScrollArea::vertical()
                .id_salt("drawing-side")
                .show(&mut tools, |ui| {
                    changed = self.drawings.panel(ui, study, l, pending);
                });
        } else {
            let scope = review::scope(&study.project, c, &settings);
            let photos = &mut self.photos[study.selected];
            photos.page(ui, &mut area, c, &scope, &settings, l);
            if photos.display() {
                ScrollArea::vertical()
                    .id_salt("photo-side")
                    .show(&mut tools, |ui| {
                        if photos.side(ui, l, c, &scope, &mut settings) {
                            changed = Some(settings.clone());
                        }
                    });
            } else {
                let request = application::digest(&settings.application, &scope);
                let items = documents::checklist(l);
                let rows = items
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let key = format!("doc-{:02}", i + 1);
                        let expected = application::scope(&key, &scope, &request);
                        let state = match settings.audit.evidence.get(&key) {
                            Some(files) if files.iter().any(|d| d.scope != expected) => {
                                l.t("Stand prüfen", "Verificare revisione").to_owned()
                            }
                            Some(files) if !files.is_empty() => {
                                format!("{} · {}", files.len(), l.t("Zugeordnet", "Allegati"))
                            }
                            _ => t.state.into(),
                        };
                        vec![t.phase.to_string(), t.title.to_owned(), state]
                    })
                    .collect::<Vec<_>>();
                let selected = &mut self.document[study.selected];
                if let Some(i) = table(
                    ui,
                    area,
                    "kh-checklist",
                    &[
                        (l.t("Phase", "Fase"), 0.13),
                        (l.t("Unterlage", "Documento"), 0.54),
                        ("Status", 0.33),
                    ],
                    &rows,
                    Some(*selected),
                ) {
                    *selected = i;
                    if format!("doc-{:02}", i + 1) == review::photos::KEY {
                        photos.focus();
                    }
                }
                if let Some(item) = items.get(*selected) {
                    heading(&mut tools, item.title);
                    text(&mut tools, item.source);
                }
                if tools
                    .button(l.t("Baustellenfotos zuordnen", "Associa foto di cantiere"))
                    .clicked()
                {
                    photos.focus();
                }
            }
        }
        changed
    }
}
