//! Eine Prüfung in der Belegansicht dient der Vorschau. Vor einer fachlichen
//! Übernahme liest der Hintergrundauftrag die Originalbytes erneut. Ändert sich
//! in der Zwischenzeit der Bezug, gibt es weder Teilfreigabe noch Teilbericht.
use super::*;
use crate::{
    ausgabe::{self, Meta},
    detail::Book,
    kern::Doc,
};
pub(crate) enum Action {
    Measurements(PathBuf),
    Control(Box<crate::aufmass::kontrollstand::Request>),
    Approve,
    Package(PathBuf),
    Sheets(PathBuf),
}
pub(super) struct Pending {
    action: Action,
    doc: Doc,
    book: Book,
    preview: Option<Meta>,
    suggested: Option<Meta>,
    brief: String,
}

impl Pending {
    fn new(p: &Plan, action: Action) -> Self {
        Self {
            action,
            doc: p.doc.clone(),
            book: p.book.clone(),
            preview: p.out.preview.clone(),
            suggested: p.out.suggested.clone(),
            brief: p.out.brief.clone(),
        }
    }
    fn current(&self, p: &Plan) -> bool {
        p.doc == self.doc
            && p.book == self.book
            && match self.action {
                Action::Approve => {
                    p.out.open
                        && p.out.preview == self.preview
                        && p.out.suggested == self.suggested
                        && p.out.brief == self.brief
                        && p.out.job.is_none()
                }
                Action::Package(_) => p.out.open && p.export_ready().is_ok(),
                Action::Sheets(_) => p.sheets.open && p.sheets.review_prepared(),
                Action::Measurements(_) => p.survey.open && !p.survey.pending(),
                Action::Control(_) => p.inspections.open,
            }
    }
}
impl Action {
    fn title(&self) -> &'static str {
        match self {
            Self::Approve => "Planstand übernehmen",
            Self::Measurements(_) => "Messbericht speichern",
            Self::Control(q) => q.operation(),
            Self::Package(_) => "Ausgabepaket speichern",
            Self::Sheets(_) => "Ausgabestand im Planbuch freigeben",
        }
    }
    fn run(&self, p: &mut Plan) -> Result<String> {
        p.require_evidence()?;
        match self {
            Self::Approve => {
                p.approve_output()?;
                Ok("Planstand übernommen. Strg+S sichert die Zeichnung.".into())
            }
            Self::Sheets(parent) => p.write_reviewed_sheets(parent),
            Self::Package(parent) => {
                p.export_ready()?;
                let files = ausgabe::package(&p.doc, &p.book)?;
                let n = files.len();
                let folder = ausgabe::save_folder(parent, &p.book.meta.stem(), files)?;
                p.out.last_folder = folder.display().to_string();
                Ok(format!(
                    "{n} Dateien gespeichert   ·   {}",
                    folder.display()
                ))
            }
            Self::Control(q) => q.run(p),
            Self::Measurements(parent) => {
                let files = vec![(
                    "Messungen.csv".into(),
                    p.book.survey.report_csv(&p.doc, &p.book),
                )];
                let dir = ausgabe::save_folder(parent, "Aufmass", files)?;
                Ok(format!("Gesichert in {}", dir.display()))
            }
        }
    }
    fn report(self, p: &mut Plan, result: Result<String>) {
        let failed = result.is_err();
        let text = result.unwrap_or_else(|e| e);
        if matches!(self, Self::Measurements(_)) {
            p.survey.evidence_result(text)
        } else if matches!(self, Self::Control(_)) {
            p.check_feedback(text, failed)
        } else if matches!(self, Self::Sheets(_)) {
            p.sheets.finish_review(text)
        } else {
            p.out.error = if failed { text.clone() } else { String::new() };
            p.note(text, failed);
        }
    }
}
impl Plan {
    /// Ohne Medien kann direkt gespeichert werden. Mit Medien erhält der Nutzer
    /// einen Fortschrittsdialog. Der Zielordner wurde bereits bewusst gewählt.
    pub(crate) fn checked_release(
        &mut self,
        c: &Context,
        action: Action,
    ) -> Result<Option<String>> {
        if self.book.media.is_empty() {
            return action.run(self).map(Some);
        }
        if self.recordings.open || self.recordings.job.is_some() {
            return Err("Es läuft bereits eine Prüfung der Aufnahmen.".into());
        }
        let mut state = std::mem::take(&mut self.recordings);
        state.audit(self, c);
        let result = if state.job.is_some() {
            state.release = Some(Box::new(Pending::new(self, action)));
            state.open = true;
            c.request_repaint();
            Ok(None)
        } else {
            Err(state.note.clone())
        };
        self.recordings = state;
        result
    }
    pub(super) fn check_release_ui(&mut self, c: &Context) {
        let mut state = std::mem::take(&mut self.recordings);
        let task = state.release.take().expect("Laufende Belegprüfung");
        let mut cancel = false;
        let result = state.receive(self, c);
        if let Some(job) = state.job.as_ref() {
            let (done, total) = job.work.counts();
            let response = Modal::new(Id::new("Belege vor der Ausgabe")).show(c, |ui| {
                ui.set_width((c.screen_rect().width() - 72.).clamp(310., 510.));
                ui.label(bold(task.action.title(), 20.));
                ui.separator();
                ui.label(txt(
                    "Die Originaldateien werden vor der Übernahme erneut geprüft.",
                ));
                ui.add_space(8.);
                if total != 0 {
                    ui.add(
                        egui::ProgressBar::new((done.min(total) as f64 / total as f64) as f32)
                            .show_percentage(),
                    );
                    ui.label(txt(format!("{} von {}", mib(done.min(total)), mib(total))));
                } else {
                    ui.spinner();
                }
                ui.add_space(8.);
                cancel = button(ui, 148., "Abbrechen", false).clicked();
            });
            if cancel || response.should_close() {
                job.work.stop()
            }
            state.release = Some(task);
            self.recordings = state;
            return;
        }
        state.open = false;
        self.recordings = state;
        let completion = result.and_then(|_| {
            if !task.current(self) {
                return Err(
                    "Der Plan oder der Auftrag hat sich geändert. Bitte erneut prüfen.".into(),
                );
            }
            task.action.run(self)
        });
        task.action.report(self, completion);
        c.request_repaint()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Instant};
    fn sample() -> (Context, Plan, PathBuf, PathBuf) {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let dir = std::env::temp_dir().join(format!("pruefung-{}", ausgabe::uid()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("Haus.kplan");
        let (doc, mut b) = crate::wohnhaus::project().unwrap();
        b.media = super::super::probe::photo_sample(&file).unwrap();
        let entry = &b.media.entries()[0];
        let f = &entry.data.captures[0];
        let proof = depot::path(&file, &entry.hashes[&f.id]).unwrap();
        p.show_residence(doc, b);
        p.save_to(&file, "kplan").unwrap();
        (c, p, dir, proof)
    }
    fn settle(c: &Context, p: &mut Plan) {
        let start = Instant::now();
        while p.recordings.open {
            let _ = c.run(Default::default(), |c| p.recordings_ui(c));
            assert!(start.elapsed().as_secs() < 15);
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    fn start(c: &Context, p: &mut Plan, action: Action) {
        assert_eq!(p.checked_release(c, action).unwrap(), None);
        assert!(p.recordings.pending());
        assert!(p.recordings.release.is_some());
    }
    #[test]
    fn masskontrolle_laesst_sich_nur_nach_pruefung_der_originale_bestaetigen() {
        let (c, mut p, dir, file) = sample();
        p.open_checks(Some("WH-125"));
        let original = fs::read(&file).unwrap();
        let mut broken = original.clone();
        broken[100] ^= 1;
        fs::write(&file, broken).unwrap();
        let request = crate::aufmass::kontrollstand::probe::example_detail(&p).unwrap();
        start(&c, &mut p, Action::Control(Box::new(request.clone())));
        settle(&c, &mut p);
        assert!(p.book.inspections.is_empty() && p.inspections.open);
        fs::write(&file, original).unwrap();
        start(&c, &mut p, Action::Control(Box::new(request)));
        settle(&c, &mut p);
        assert!(!p.book.inspections.is_empty() && p.inspections.open);
        drop(p);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn gleicher_zeitstempel_schuetzt_veraenderte_bytes_nicht_vor_der_pruefung() {
        let (c, mut p, dir, proof) = sample();
        p.open_survey();
        start(&c, &mut p, Action::Measurements(dir.clone()));
        settle(&c, &mut p);
        assert!(p.require_evidence().is_ok());
        assert!(dir.join("Aufmass/Messungen.csv").is_file());
        let original = fs::read(&proof).unwrap();
        let time = fs::metadata(&proof).unwrap().modified().unwrap();
        let mut broken = original.clone();
        broken[100] ^= 1;
        fs::write(&proof, broken).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&proof)
            .unwrap()
            .set_modified(time)
            .unwrap();
        let before = p.book.clone();
        let n = fs::read_dir(&dir).unwrap().count();
        start(&c, &mut p, Action::Measurements(dir.clone()));
        settle(&c, &mut p);
        assert!(p.require_evidence().is_err());
        assert_eq!(n, fs::read_dir(&dir).unwrap().count());
        p.survey = Default::default();
        p.open_output(0);
        let mut next = p.book.meta.clone();
        next.revision = "B".into();
        p.out.preview = Some(next.clone());
        start(&c, &mut p, Action::Approve);
        settle(&c, &mut p);
        assert_eq!(p.book, before);
        assert!(p.out.preview.is_some() && !p.out.error.is_empty());
        fs::write(&proof, original).unwrap();
        start(&c, &mut p, Action::Approve);
        settle(&c, &mut p);
        assert_eq!(p.book.meta, next);
        assert!(p.out.preview.is_none());
        let m = p.book.clone();
        fs::remove_file(proof).unwrap();
        start(&c, &mut p, Action::Package(dir.clone()));
        settle(&c, &mut p);
        assert_eq!(n, fs::read_dir(&dir).unwrap().count());
        assert_eq!(p.book, m);
        assert!(p.out.last_folder.is_empty());
        drop(p);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn abbruch_und_geaenderter_index_lassen_keine_fremde_freigabe_zu() {
        let (c, mut p, dir, _) = sample();
        p.open_output(0);
        let book = p.book.clone();
        let mut preview = p.book.meta.clone();
        preview.revision = "B".into();
        p.out.preview = Some(preview);
        start(&c, &mut p, Action::Approve);
        p.recordings.job.as_ref().unwrap().work.stop();
        settle(&c, &mut p);
        assert_eq!(book, p.book);
        assert!(p.out.preview.is_some());
        start(&c, &mut p, Action::Approve);
        p.out.preview.as_mut().unwrap().revision = "C".into();
        settle(&c, &mut p);
        assert_eq!(book, p.book);
        assert!(p.out.error.contains("geändert"));
        p.out.discard();
        start(&c, &mut p, Action::Package(dir.clone()));
        settle(&c, &mut p);
        assert!(Path::new(&p.out.last_folder).is_dir(), "{}", p.out.error);
        let folder = Path::new(&p.out.last_folder);
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(folder.join("Manifest.json")).unwrap()).unwrap();
        let exported = manifest["files"].as_array().unwrap();
        assert_eq!(fs::read_dir(folder).unwrap().count(), exported.len() + 1);
        assert!(folder.join("Projektstruktur.csv").is_file());
        assert!(folder.join(format!("{}.ifc", p.book.meta.stem())).is_file());
        assert!(folder.join(format!("{}.pdf", p.book.meta.stem())).is_file());
        for item in exported {
            let bytes = fs::metadata(folder.join(item["name"].as_str().unwrap()))
                .unwrap()
                .len();
            assert!(bytes > 0);
            assert_eq!(item["bytes"].as_u64().unwrap(), bytes);
        }
        drop(p);
        fs::remove_dir_all(dir).unwrap();
    }
}
