//! Der Benutzer speichert nur den übernommenen Stand. Eine getrennte, lokale
//! Arbeitskopie kann zusätzlich angehaltene Detailaufträge enthalten.
use crate::{
    app::{bold, txt, Plan, RED, TEAL},
    auftraege::Snapshot,
    detail::{self, Book},
    kern::Doc,
    modellkern::{self, Revision},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
const MAX: u64 = 256 * 1024 * 1024;
type Res<T> = Result<T, String>;
fn read(path: &Path, limit: u64) -> Res<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("{} · {e}", path.display()))?;
    if bytes.len() as u64 > limit {
        return Err(format!("Datei größer als {} MiB.", limit / (1024 * 1024)));
    }
    Ok(bytes)
}
fn local_id() -> String {
    crate::ausgabe::uid()
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
// Der temporäre Name liegt im selben Ordner. Das Ziel bleibt bis zum
// erfolgreichen Austausch unangetastet, auch bei einem Schreibfehler.
pub(crate) fn publish(path: &Path, bytes: &[u8], verify: impl FnOnce(&[u8]) -> Res<()>) -> Res<()> {
    let parent = path.parent().ok_or("Das Ziel hat keinen Ordner.")?;
    if let Ok(m) = path.symlink_metadata() {
        if !m.is_file() || m.is_symlink() || m.permissions().readonly() {
            return Err("Das Ziel ist schreibgeschützt oder keine reguläre Datei. Bitte unter einem neuen Namen sichern.".into());
        }
    }
    let stage = parent.join(format!(".kionov-{}.tmp", local_id()));
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&stage)
        .map_err(|e| format!("Zwischendatei konnte nicht angelegt werden. {e}"))?;
    let temp = Stage(stage);
    #[cfg(test)]
    if simulated("voll", path) {
        f.write_all(&bytes[..bytes.len() / 2]).unwrap();
        return Err("Testlauf · Speicherplatz erschöpft.".into());
    }
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| format!("Schreiben fehlgeschlagen. {e}"))?;
    drop(f);
    let actual = read(&temp.0, bytes.len() as u64)?;
    if actual != bytes {
        return Err("Die geschriebene Datei ist unvollständig.".into());
    }
    verify(&actual)?;
    #[cfg(test)]
    if simulated("abbruch", path) {
        std::process::exit(85)
    }
    fs::rename(&temp.0, path).map_err(|e| {
        format!("Die Datei konnte nicht ersetzt werden. Die bisherige Fassung bleibt erhalten. {e}")
    })?;
    Ok(())
}
#[cfg(test)]
pub(crate) fn simulated(action: &str, path: &Path) -> bool {
    std::env::var("PLAN_FEHLERTEST").is_ok_and(|s| s == action)
        && std::env::var_os("PLAN_TESTZIEL").is_some_and(|p| path == Path::new(&p))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recovery {
    version: u32,
    title: String,
    project: String,
    tasks: Snapshot,
}
impl Recovery {
    fn unpack(bytes: &[u8]) -> Res<(Doc, Book, String, Snapshot)> {
        let r: Self =
            serde_json::from_slice(bytes).map_err(|e| format!("Unlesbare Sicherung. {e}"))?;
        if r.version != 1 || r.project.len() as u64 > MAX {
            return Err("Dieses Sicherungsformat wird nicht unterstützt.".into());
        }
        let (d, b) = detail::decode(r.project.as_bytes())?;
        Ok((d, b, r.title, r.tasks))
    }
}
use crate::referenzgebaeude::LISTE; // BIM-20
enum Next {
    Empty,
    Concept,
    Handskizze,
    Example,
    Campus,
    Residence,
    Reference(usize), // BIM-20
    Hill,
    Open(PathBuf),
    Recover(PathBuf),
    Quit,
}
impl Next {
    fn label(&self) -> String {
        match self {
            Next::Empty => "Leeres Blatt öffnen".into(),
            Next::Concept => "Neues Gebäude entwerfen".into(),
            Next::Handskizze => "Neue Handskizze öffnen".into(),
            Next::Example => "Beispiel öffnen".into(),
            Next::Campus => "Büropark öffnen".into(),
            Next::Residence => "Wohnhaus mit Anbau öffnen".into(),
            Next::Hill => "Wohnhaus am Hang öffnen".into(),
            Next::Reference(ix) => format!("{} öffnen", LISTE[*ix].name),
            Next::Open(path) => format!("{} öffnen", name(path)),
            Next::Recover(_) => "Arbeitsstand wiederherstellen".into(),
            Next::Quit => "CAD NG schließen".into(),
        }
    }
}
fn name(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
#[derive(Default)]
pub struct Files {
    opening: Option<crate::raum::einstieg::Open>,
    completed: Option<crate::raum::einstieg::Timing>,
    return_to_entry: bool,
    composer: crate::raum::einstieg::Composer,
    pub recent: Option<PathBuf>,
    pub recovery: Option<PathBuf>,
    pub restored: bool,
    location: Option<(PathBuf, Vec<u8>)>,
    native: Option<(PathBuf, Revision)>,
    session: Option<modellkern::Session>,
    fach: fachmodelle::Buehne, // KOD-02
    imported: Option<PathBuf>,
    pending: Option<Next>,
    store: Option<Store>,
    last_failure: Option<String>,
    last_check: Option<Instant>,
    recovered_from: Option<PathBuf>,
    cached: Option<Vec<u8>>,
}
struct Store {
    root: PathBuf,
    path: PathBuf,
    // Die Sperre verhindert, dass ein zweites Fenster einen laufenden
    // Bearbeitungsstand als abgebrochene Sitzung anbietet.
    lock: Option<File>,
}
pub(crate) fn lock(path: &Path) -> std::io::Result<File> {
    let mut opt = OpenOptions::new();
    opt.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opt.share_mode(0);
    }
    let f = opt.open(path)?;
    #[cfg(not(windows))]
    f.try_lock().map_err(std::io::Error::from)?;
    Ok(f)
}
impl Drop for Store {
    fn drop(&mut self) {
        self.lock.take();
        let _ = fs::remove_file(self.path.with_extension("lock"));
    }
}
impl Store {
    fn new(root: PathBuf) -> Res<Self> {
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let path = root.join(format!("Sitzung-{}.stand", local_id()));
        let lock = lock(&path.with_extension("lock")).map_err(|e| e.to_string())?;
        Ok(Self {
            root,
            path,
            lock: Some(lock),
        })
    }
    fn latest(&self) -> Option<PathBuf> {
        let mut candidates = fs::read_dir(&self.root)
            .ok()?
            .flatten()
            .filter_map(|v| {
                let p = v.path();
                if p == self.path
                    || !p.file_name()?.to_str()?.starts_with("Sitzung-")
                    || p.extension()? != "stand"
                    || !v.file_type().ok()?.is_file()
                {
                    return None;
                }
                Some((v.metadata().ok()?.modified().ok()?, p))
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|a, b| b.cmp(a));
        candidates.into_iter().find_map(|(_, p)| {
            let _guard = lock(&p.with_extension("lock")).ok()?;
            Recovery::unpack(&read(&p, MAX * 3).ok()?).ok()?;
            Some(p)
        })
    }
}
impl Files {
    pub(crate) fn project_path(&self) -> Option<&Path> {
        self.native.as_ref().map(|(p, _)| p.as_path())
    }
    pub(crate) fn window_root(&self) -> Option<PathBuf> {
        self.store.as_ref().map(|s| s.root.join("Fensterfamilien"))
    }
    pub(crate) fn scan_root(&self) -> Option<PathBuf> {
        self.store.as_ref().map(|s| s.root.join("Scans"))
    }
    pub(crate) fn media_origin(&self) -> Option<&Path> {
        self.project_path().or(self.imported.as_deref())
    }
    pub(crate) fn encoded_objects(&self) -> Option<usize> {
        self.session.as_ref().map(|s| s.encoded)
    }
    pub(crate) fn io_stats(&self) -> Option<(bool, usize)> {
        self.session.as_ref().map(|s| (s.reused, s.rows_read))
    }
    pub(crate) fn revision_fuer_inhalt(&self, inhalt: &str) -> Option<&Revision> {
        let basis = self.session.as_ref()?.revision_fuer_inhalt(inhalt)?;
        self.revision().filter(|r| *r == basis)
    }
    pub fn revision(&self) -> Option<&Revision> {
        // KOD-02: Ein unveröffentlichter Arbeitsstand steht in keiner Dateirevision.
        if self.fach.unveroeffentlicht() {
            return None;
        }
        self.native.as_ref().map(|(_, r)| r)
    }
    pub fn reset_project(&mut self) {
        self.opening = None;
        self.composer.reset();
        self.completed = None;
        self.return_to_entry = false;
        self.location = None;
        self.native = None;
        self.session = None;
        self.fach.loesen();
        self.imported = None;
        self.restored = false;
        self.last_check = None;
    }
    fn remember(&mut self, path: &Path) -> Res<()> {
        self.recent = Some(path.into());
        if let Some(s) = &self.store {
            let data = serde_json::to_vec(path).map_err(|e| e.to_string())?;
            publish(&s.root.join("zuletzt.json"), &data, |_| Ok(()))?;
        }
        Ok(())
    }
    fn clear_stand(&mut self) {
        if let Some(store) = &self.store {
            if self.cached.is_some() {
                let _ = fs::remove_file(&store.path);
            }
            if let Some(path) = self.recovered_from.take() {
                if path.parent() == Some(&store.root)
                    && path.extension().is_some_and(|v| v == "stand")
                {
                    let _ = fs::remove_file(path);
                }
                self.recovery = store.latest();
            }
        }
        self.cached = None;
    }
    fn keep_stand(&mut self) -> Res<()> {
        if let Some(s) = &self.store {
            let copy = Store::new(s.root.clone())?;
            self.store = Some(copy);
            self.recovery = self.store.as_ref().and_then(|v| v.latest());
            self.cached = None;
            self.recovered_from = None;
        }
        Ok(())
    }
}
impl Plan {
    pub fn enable_files(&mut self, root: PathBuf) {
        match Store::new(root) {
            Ok(s) => {
                self.files.recovery = s.latest();
                self.workspace.restore(s.root.clone());
                self.mitrechnung.wiederherstellen(s.root.clone()); // LIVE-01
                self.agentenlauf.wiederherstellen(&s.root); // KI-15
                self.files.recent = read(&s.root.join("zuletzt.json"), 65536)
                    .ok()
                    .and_then(|v| serde_json::from_slice::<PathBuf>(&v).ok());
                self.files.store = Some(s);
            }
            Err(e) => {
                self.files.last_failure =
                    Some(format!("Automatische Sicherung nicht verfügbar. {e}"))
            }
        }
    }
    pub(crate) fn checkpoint(&mut self) -> Res<()> {
        let Some(s) = &self.files.store else {
            return Err("Kein lokaler Sicherungsordner.".into());
        };
        let tasks = Snapshot::capture(self);
        if !self.dirty() && tasks.is_empty() {
            self.files.clear_stand();
            return Ok(());
        }
        let backup = Recovery {
            version: 1,
            title: self.title.clone(),
            project: detail::encode(&self.doc, &self.book),
            tasks,
        };
        let data = serde_json::to_vec(&backup).map_err(|e| e.to_string())?;
        if self.files.cached.as_ref() == Some(&data) && s.path.is_file() {
            return Ok(());
        }
        if data.len() as u64 > MAX * 3 {
            return Err("Arbeitsstand ist zu groß für die lokale Sicherung.".into());
        }
        publish(&s.path, &data, |v| Recovery::unpack(v).map(|_| ()))?;
        self.files.cached = Some(data);
        // Eine eingelesene Kopie erst ablösen, wenn ihr Nachfolger sicher vorliegt.
        if let Some(previous) = self.files.recovered_from.take() {
            if previous.parent() == Some(&s.root)
                && previous != s.path
                && previous.extension().is_some_and(|v| v == "stand")
            {
                let _ = fs::remove_file(previous);
            }
            self.files.recovery = s.latest();
        }
        Ok(())
    }
    pub(crate) fn unsaved_tools(&self) -> bool {
        self.tech.pending()
            || self.series.open
            || self.offset.is_some()
            || self.group.previewing()
            || self.join.open
            || self.rooms.pending()
            || self.part_dialog.is_some()
            || self.types.open
            || self.constraints.open
            || self.field.pending()
            || self.voice.pending()
            || self.analysis.pending()
            || self.office.pending()
            || self.regeln.pending() // EUR-03
            || self.entwaesserung.pending() // REG-01
            || self.dachrand.pending() // BIM-13
            || self.gruendach.pending() // BIM-23
            || self.flachdach.pending() // BIM-25
            || self.solar.pending() // BIM-22
            || self.dacheinbau.pending() // BIM-24
            || self.vorbau.pending() // BIM-38
            || self.dachsicherheit.pending() // BIM-26
            || self.tragwerksumbau.pending() // STR-09
            || self.stabmodell.pending() // STR-02, STR-05
            || self.hausgruppe.pending() // BIM-40
            || self.uebergabe.pending() // PLN-12, KOD-07
            || self.erschliessung.pending() // BIM-16
            || self.raumtypen.pending() // BIM-35
            || self.halle.pending() // BIM-42
            || self.balkone.pending() // BIM-32
            || self.aussenleitungen.pending() // LAND-10
            || self.kollision.pending() // KOD-05
            || self.papierplan.pending() // ENT-04
            || self.textentwurf.pending() // KI-08
            || self.keller.pending() // BIM-37
            || self.schornstein.pending() // BIM-37
            || self.fussbodenheizung.pending() // HEI-03
            || self.wandformen.pending() // BIM-46
            || self.costs.pending()
            || self.site.pending()
            || self.grading.pending()
            || self.land_tools.as_ref().is_some_and(|e| e.pending())
            || self.survey_frame.pending()
            || self.structure.pending()
            || self.bau.order.open()
            || self.survey.pending()
            || self.camera.pending()
            || self.scans.pending()
            || self.photos.pending()
            || self.bridges.pending()
            || self.sources.pending()
            || self.inspections.pending()
            || self.recordings.pending()
            || self.sheets.pending()
            || self.network.pending()
            || self.elektro.pending()
            || self.luft.pending()
            || self.trinkwasser.pending() // SAN-01
            || self.heizlast.pending()
            || self.abwasser.pending() // SAN-04
            || self.strangschema.pending() // SAN-06
            || self.volumes.pending()
            || self.footing.pending()
            || self.profiler.pending()
            || self.former.pending()
            || self.reshape.pending()
            || self.cutter.pending()
            || self.blender.pending() // CAD-12
            || self.grips.pending()
            || self.families.pending()
            || self.studio.pending()
            || self.journal.editing_moves()
            || self.phases.pending()
            || self.references.pending()
            || self.bcf.pending()
            || self.out.job.is_some()
            || self.out.preview.is_some()
            || self.proposal.is_some()
            || self.job.is_some()
            || self.bau.inputs.is_some()
            || self.st.job.is_some()
            || self.st.edit.as_ref().is_some_and(|e| e.changed())
    }
    fn needs_decision(&self) -> bool {
        self.dirty()
            || self.unsaved_tools()
            || self.tragwerk.eingaben() // STR-12
            || !Snapshot::capture(self).is_empty()
    }
    pub(crate) fn request_sketch(&mut self) {
        self.request(Next::Handskizze)
    }
    pub(crate) fn request_concept(&mut self) {
        self.request(Next::Concept)
    }
    pub fn request_empty(&mut self) {
        self.request(Next::Empty)
    }
    pub(crate) fn discard_for_demo(&mut self) {
        assert!(std::env::args().any(|a| a == "--alltag"));
        self.transition(Next::Empty, false).unwrap();
    }
    pub(crate) fn request_hill(&mut self) {
        self.request(Next::Hill)
    }
    pub(crate) fn request_reference(&mut self, ix: usize) {
        self.request(Next::Reference(ix))
    }
    pub fn request_residence(&mut self) {
        self.request(Next::Residence)
    }
    pub fn request_example(&mut self) {
        self.request(Next::Example)
    }
    pub fn request_campus(&mut self) {
        self.request(Next::Campus)
    }
    pub fn request_path(&mut self, path: PathBuf) {
        self.request(Next::Open(path))
    }
    pub fn request_recovery(&mut self) {
        if let Some(path) = &self.files.recovery {
            self.request(Next::Recover(path.clone()))
        }
    }
    fn request(&mut self, to: Next) {
        if self.files.pending.is_some() || self.files.opening.is_some() {
            return;
        }
        self.files.return_to_entry = self.entry.open;
        self.entry.open = false;
        if self.needs_decision() {
            self.close_confirm = true;
            self.files.pending = Some(to);
        } else if let Err(e) = self.transition(to, false) {
            self.note(e, true)
        }
    }
    fn transition(&mut self, to: Next, keep: bool) -> Res<()> {
        if let (Next::Open(path), Some(store)) = (&to, &self.files.store) {
            if crate::raum::einstieg::large(path) {
                let pending = crate::raum::einstieg::Open::begin(
                    &store.root,
                    path,
                    keep,
                    !self.view.renderer.cpu_requested(),
                )?;
                self.files.opening = Some(pending);
                self.files.completed = None;
                return Ok(());
            }
        }
        self.transition_ready(to, keep, None)
    }
    fn transition_ready(
        &mut self,
        to: Next,
        keep: bool,
        ready: Option<modellkern::Loaded>,
    ) -> Res<()> {
        // Erst das neue Dokument vollständig lesen. Bei Fehler bleibt alles
        // einschließlich Rücknahme, offener Entwürfe und Arbeitskopie verfügbar.
        let mut opened = None;
        let mut buffer = None;
        let mut recovered = None;
        let mut campus = None;
        let mut serie = None;
        match &to {
            Next::Campus => campus = Some(crate::messung::campus::example()?),
            Next::Hill => campus = Some(crate::gelaende::erdarbeit::hanghaus::project()?),
            Next::Residence => campus = Some(crate::baukoerper::giebelprobe::demo()?),
            Next::Reference(ix) => serie = Some(crate::referenzgebaeude::bauen(&LISTE[*ix])?),
            Next::Open(path) => {
                if path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("kplan"))
                {
                    let (d, b, r, s) = match ready {
                        Some(v) => v,
                        None => modellkern::load_active(path)?,
                    };
                    buffer = s;
                    opened = Some((d, b, None, Some(r)));
                } else {
                    let data = read(path, MAX)?;
                    let ((d, b), old) = detail::decode_project(&data)?;
                    opened = Some((d, b, (!old).then_some(data), None));
                }
            }
            Next::Recover(path) => {
                recovered = Some(Recovery::unpack(&read(path, MAX * 3)?)?);
            }
            _ => {}
        }
        if keep {
            self.checkpoint()?;
            self.files.keep_stand()?;
        } else {
            self.files.clear_stand();
        }
        self.proposal = None;
        self.swap = false;
        self.close_confirm = false;
        self.files.pending = None;
        let open_render=self.start_render && matches!(to, Next::Residence|Next::Open(_));
        self.start_render=false;
        match to {
            Next::Empty => {
                self.replace(Doc::default(), "Unbenannt");
                // UX-05: Typliste beim ersten Wandzug nicht leer.
                self.leer_typen();
            }
            Next::Handskizze => {
                self.replace(Doc::default(), "Unbenannt");
                self.handskizze_oeffnen();
            }
            Next::Concept => {
                self.replace(Doc::default(), "Unbenannt");
                self.open_concept();
            }
            Next::Campus => {
                let (d, b) = campus.unwrap();
                self.load_project(d, b, "Büropark");
                self.note("Büropark · 8 Geschosse. Wähle eine Öffnung und zoome zum Bearbeiten in den Grundriss.",false)
            }
            Next::Hill => {
                let (d, b) = campus.unwrap();
                self.show_hill(d, b);
            }
            Next::Residence => {
                let (d, b) = campus.unwrap();
                self.show_residence(d, b);
            }
            Next::Reference(ix) => self.show_reference(&LISTE[ix], serie.unwrap()),
            Next::Example => {
                self.sample_workshop();
                // UX-05: Beispielwände folgen Grundtypen statt „Ohne Typ“.
                self.beispiel_typen();
                self.back.clear();
                self.future.clear();
            }
            Next::Open(path) => {
                let (d, b, data, revision) = opened.unwrap();
                self.load_project(d, b, &name(&path));
                if let Some(rev) = revision {
                    self.note(
                        format!("Projekt geöffnet · Dateirevision {}", rev.number),
                        false,
                    );
                    self.files.native = Some((path.clone(), rev));
                    self.files.session = buffer;
                } else {
                    self.files.imported = Some(path.clone());
                    self.files.location = data.map(|data| (path.clone(), data));
                    self.note("JSON-Projekt importiert. Speichern legt eine neue .kplan-Datei an. Die Quelle bleibt erhalten.",false);
                }
                if std::mem::take(&mut self.start_fachansicht) {
                    self.fachansicht_oeffnen()
                }
                if !self.book.media.is_empty() {
                    self.note(format!("Projekt geöffnet · {} Aufnahmestände. Belege vor der Verwendung unter Aufmaß → Aufnahmen prüfen.",self.book.media.len()),false);
                }
                if let Err(e) = self.files.remember(&path) {
                    self.note(
                        format!("Projekt geöffnet. Pfad nicht vorgemerkt. {e}"),
                        true,
                    )
                }
                self.fachmodelle_hinweis();
            }
            Next::Recover(path) => {
                let (d, b, title, tasks) = recovered.unwrap();
                self.load_project(d, b, &title);
                self.files.restored = true;
                self.files.recovered_from = Some(path);
                self.files.recovery = None;
                tasks.restore(self);
                if self.notice.is_none() {
                    if self.book.media.is_empty() {
                        self.note("Arbeitsstand wiederhergestellt. Bitte separat speichern und offene Detailaufträge prüfen.",false);
                    } else {
                        self.note("Arbeitsstand wiederhergestellt. Als neues Projekt speichern und Belege unter Aufmaß aus der ursprünglichen .kaufnahme-Datei wiederherstellen.",false);
                    }
                }
            }
            Next::Quit => {
                self.allow_exit = true;
            }
        }
        if open_render{
            self.perspective=true;
            self.bau.gap=0.; self.bau.cap=true;
            self.view.overview(); self.view.yaw=0.56; self.view.pitch=0.36;
            self.open_studio("");
            self.studio.landscape();
        }
        Ok(())
    }
    pub fn open(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("KIONOV.plan und frühere Projekte", &["kplan", "json"])
            .add_filter("KIONOV.plan", &["kplan"])
            .add_filter("Projekt importieren", &["json"])
            .pick_file()
        {
            self.request_path(path)
        }
    }
    pub fn save(&mut self, ext: &str) -> bool {
        if matches!(ext, "kplan" | "json") {
            if let Some((path, _)) = self.files.native.clone() {
                return self.save_target(&path, "kplan");
            }
            return self.save_as("kplan");
        }
        self.save_as(ext)
    }
    pub fn save_as(&mut self, ext: &str) -> bool {
        let title = if self.files.restored {
            format!("{}-Wiederhergestellt", self.title)
        } else {
            self.title.clone()
        };
        let Some(path) = rfd::FileDialog::new()
            .add_filter(ext, &[ext])
            .set_file_name(format!("{title}.{ext}"))
            .save_file()
        else {
            return false;
        };
        self.save_target(&path, ext)
    }
    fn importdatei(&self, path: &Path) -> bool {
        self.files.imported.as_ref().is_some_and(|source| {
            source == path
                || matches!((source.canonicalize(),path.canonicalize()),(Ok(a),Ok(b)) if a==b)
        })
    }
    /// IFC-13: Eine Ausgabe überschreibt weder Projekt noch Importdatei.
    pub(crate) fn ausgabeziel_pruefen(&self, path: &Path) -> Res<()> {
        if self.importdatei(path) {
            return Err("Die Importdatei bleibt unverändert. Bitte einen neuen Namen wählen.".into());
        }
        let projekt = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("kplan") || e.eq_ignore_ascii_case("json"));
        if projekt || self.files.native.as_ref().is_some_and(|(p, _)| p == path) {
            return Err(
                "Die Projektdatei bleibt erhalten. Bitte einen eigenen Exportnamen wählen.".into(),
            );
        }
        Ok(())
    }
    fn save_target(&mut self, path: &Path, ext: &str) -> bool {
        if self.importdatei(path) {
            self.note(
                "Die Importdatei bleibt unverändert. Bitte einen neuen Namen wählen.",
                true,
            );
            return false;
        }
        if ext == "json" {
            let result = self.export_json(path);
            return match result {
                Ok(()) => {
                    self.note(
                        if self.book.media.is_empty() {
                            format!("JSON-Kopie exportiert · {}", path.display())
                        } else {
                            format!(
                                "JSON mit Metadaten ohne Originalmedien · {}",
                                path.display()
                            )
                        },
                        false,
                    );
                    true
                }
                Err(e) => {
                    self.note(e, true);
                    false
                }
            };
        }
        // STR-13: Eingaben im Tragwerk gehen als ein Schritt mit.
        let tragwerk = match ext {
            "kplan" => self.tragwerk_sichern(),
            _ => Ok(()),
        };
        if let Err(e) = self.save_to(path, ext) {
            self.note(e, true);
            return false;
        }
        if let Err(e) = tragwerk {
            self.note(
                format!("Projekt gespeichert, aber ohne die offenen Eingaben im Tragwerk. {e}"),
                true,
            );
            return false;
        }
        let info =
            if ext == "kplan" && (self.unsaved_tools() || !Snapshot::capture(self).is_empty()) {
                "Nur Modell gespeichert. Entwürfe bleiben getrennt."
            } else {
                "Gespeichert"
            };
        let revision = self
            .files
            .revision()
            .filter(|_| ext == "kplan")
            .map_or(String::new(), |r| format!(" · Dateirevision {}", r.number));
        self.note(format!("{info}{revision}   {}", path.display()), false);
        if let Some(text) = self.files.fach.meldung.take() {
            self.note(text, false);
        }
        true
    }
    fn export_json(&self, path: &Path) -> Res<()> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            return Err("Für den JSON-Export bitte die Endung .json verwenden.".into());
        }
        let data = detail::encode(&self.doc, &self.book);
        if data.len() as u64 > MAX {
            return Err("Die JSON-Kopie überschreitet 256 MiB.".into());
        }
        publish(path, data.as_bytes(), |bytes| {
            let (d, b) = detail::decode(bytes)?;
            if d != self.doc || b != self.book {
                return Err("Die JSON-Kopie stimmt nicht mit dem Modell überein.".into());
            }
            Ok(())
        })
    }
    pub(crate) fn save_to(&mut self, path: &Path, ext: &str) -> Res<()> {
        if ext == "kplan" {
            if let Some(ergebnis) = self.fachmodell_speichern(path) {
                return ergebnis;
            }
            let expected = self
                .files
                .native
                .as_ref()
                .filter(|(p, _)| p == path)
                .map(|(_, r)| r);
            if expected.is_none() && !self.book.media.is_empty() {
                if path.try_exists().map_err(|e| e.to_string())? {
                    return Err(
                        "Das Ziel ist belegt. Für die Kopie einen neuen Namen wählen.".into(),
                    );
                }
                if let Some(from) = self.files.media_origin() {
                    crate::aufnahme::depot::copy(
                        from,
                        path,
                        &self.book.media,
                        &Default::default(),
                    )?;
                }
            }
            let r = modellkern::save_active(
                path,
                &self.doc,
                &self.book,
                expected,
                &mut self.files.session,
            )?;
            self.files.native = Some((path.into(), r.revision));
            self.files.fach.loesen();
            self.files.location = None;
            self.saved_project(path);
            self.prepare_large();
            return Ok(());
        }
        if self.files.native.as_ref().is_some_and(|(p, _)| p == path)
            || path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("kplan"))
        {
            return Err(
                "Die Projektdatei bleibt erhalten. Bitte einen eigenen Exportnamen wählen.".into(),
            );
        }
        let data = match ext {
            "json" => detail::encode(&self.doc, &self.book),
            _ => return Err("Dateiformat unbekannt.".into()),
        };
        if data.len() as u64 > MAX && ext == "json" {
            return Err("Projekt größer als 256 MiB.".into());
        }
        if let Some((current, prev)) = &self.files.location {
            if current == path && (ext != "json" || read(path, MAX).as_ref() != Ok(prev)) {
                return Err("Die Datei wurde außerhalb dieses Fensters verändert oder entfernt. Bitte mit Strg+Umschalt+S eine Kopie sichern.".into());
            }
        }
        publish(path, data.as_bytes(), |bytes| {
            if ext == "json" {
                let (d, b) = detail::decode(bytes)?;
                if d != self.doc || b != self.book {
                    return Err(
                        "Die Datei stimmt nach dem Lesen nicht mit dem Modell überein.".into(),
                    );
                }
            }
            Ok(())
        })?;
        if ext == "json" {
            self.files.native = None;
            self.files.session = None;
            self.files.location = Some((path.into(), data.into_bytes()));
            self.saved_project(path);
        }
        Ok(())
    }
    fn saved_project(&mut self, path: &Path) {
        self.files.restored = false;
        self.saved = self.doc.clone();
        *self.saved_book = self.book.clone();
        self.status_dirty.set(None);
        self.title = name(path);
        if let Err(e) = self.files.remember(path) {
            self.files.last_failure = Some(format!("Pfad nicht vorgemerkt. {e}"))
        }
        if self.files.store.is_some() {
            if let Err(e) = self.checkpoint() {
                self.files.last_failure = Some(e);
            }
        }
    }

    /// Wechsel erst nach der vollständigen Revisions- und Inhaltsprüfung.
    /// Bis dahin werden weder der alte Verlauf noch seine Sicherung angefasst.
    pub(crate) fn opening_ui(&mut self, c: &Context) -> bool {
        let Some(mut pending) = self.files.opening.take() else {
            return false;
        };
        let result = pending.poll(c, self);
        if pending.cancel {
            self.note(
                "Öffnen abgebrochen. Der bisherige Projektstand bleibt erhalten.",
                false,
            );
            if self.files.return_to_entry {
                self.open_entry()
            }
            self.files.return_to_entry = false;
            return true;
        }
        let Some(result) = result else {
            self.files.opening = Some(pending);
            return true;
        };
        let start = Next::Open(pending.path.clone());
        let return_to_entry = self.files.return_to_entry;
        self.files.return_to_entry = false;
        match result.and_then(|complete| self.transition_ready(start, pending.keep, Some(complete)))
        {
            Ok(()) => {
                pending.install(self, c);
                if pending.timing.disk && !pending.renew {
                    let mut composer = std::mem::take(&mut self.files.composer);
                    pending.restore_pose(&mut composer, self);
                    self.files.composer = composer;
                } else {
                    self.prepare_large()
                }
                self.files.completed = Some(pending.timing.clone());
            }
            Err(err) => {
                if return_to_entry {
                    self.open_entry()
                }
                self.note(err, true);
            }
        }
        c.request_repaint();
        false
    }
    fn prepare_large(&mut self) {
        if let (Some(s), Some((path, revision))) = (&self.files.store, &self.files.native) {
            let mut composer = std::mem::take(&mut self.files.composer);
            composer.queue(self, &s.root, path, revision);
            self.files.composer = composer;
        }
    }
    pub(crate) fn saved_scene(&self) -> (bool, Option<usize>, Option<&str>) {
        let s = &self.files.composer;
        (s.producing(), s.bytes, s.warning.as_deref())
    }
    pub(crate) fn opening_timing(&self) -> Option<crate::raum::einstieg::Timing> {
        self.files
            .opening
            .as_ref()
            .map(|j| j.timing.clone())
            .or_else(|| self.files.completed.clone())
    }
    pub(crate) fn reading_file(&self) -> bool {
        self.files.opening.is_some()
    }
    fn check_preparation(&mut self, c: &Context) {
        if let (Some(s), Some((path, revision))) = (&self.files.store, &self.files.native) {
            let mut composer = std::mem::take(&mut self.files.composer);
            composer.poll(c, self, &s.root, path, revision);
            self.files.composer = composer;
        }
    }
    pub(crate) fn file_ui(&mut self, c: &Context) {
        self.fachmodell_waechter();
        self.fachmodelle_ui(c);
        self.check_preparation(c);
        let interval = Duration::from_secs(5);
        if self.files.store.is_some() && !self.allow_exit {
            if self
                .files
                .last_check
                .is_none_or(|t| t.elapsed() >= interval)
            {
                self.files.last_check = Some(Instant::now());
                self.files.last_failure = self.checkpoint().err();
            }
            c.request_repaint_after(interval);
        }
        if let Some(err) = self.files.last_failure.as_ref() {
            Area::new(Id::new("Sicherungsfehler"))
                .anchor(Align2::CENTER_TOP, [0., 62.])
                .order(Order::Foreground)
                .show(c, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_max_width(580.);
                        ui.label(bold(format!("Lokale Sicherung prüfen · {err}"), 13.).color(RED));
                    });
                });
        }
        if c.input(|i| i.viewport().close_requested()) && !self.allow_exit {
            if self.needs_decision() || self.close_confirm {
                c.send_viewport_cmd(ViewportCommand::CancelClose);
                if !self.close_confirm {
                    self.request(Next::Quit)
                }
            } else {
                self.files.clear_stand();
            }
        }
        if !self.close_confirm {
            return;
        }
        let Some(next) = self.files.pending.as_ref() else {
            self.close_confirm = false;
            return;
        };
        let tasks = !Snapshot::capture(self).is_empty();
        let other = self.unsaved_tools();
        let mut choice = None;
        let modal=Modal::new(Id::new("projektwechsel")).frame(Frame::window(&c.style()).inner_margin(22)).show(c,|ui|{
            ui.set_width(492.);
            ui.label(bold(next.label(),20.));
            ui.add_space(6.);
            ui.label(bold(&self.title,15.).color(TEAL));
            ui.label(if self.dirty(){"Das Modell enthält ungespeicherte Änderungen."}else{"Das übernommene Modell ist unverändert."});
            if tasks{ui.label("Der lokale Arbeitsstand bewahrt offene Detailaufträge. Die Projektdatei enthält nur das übernommene Modell.");}
            if other{ui.label(txt("Andere offene Vorschauen werden beim Wechsel verworfen. Um sie zuerst zu prüfen, wähle Weiterarbeiten.").color(RED));}
            // STR-13: Speichern und Behalten nehmen diese Eingaben mit.
            let tragwerk=self.tragwerk.eingaben();
            if tragwerk{ui.label(txt("Im Tragwerk gibt es ungesicherte Eingaben. Beim Speichern kommen sie in die Projektdatei, beim Verwerfen gehen sie verloren.").color(RED));}
            ui.add_space(5.);
            if self.files.store.is_some() && (self.dirty()||tasks||tragwerk) && ui.add_sized([492.,34.],Button::new("Arbeitsstand lokal behalten und fortfahren")).clicked(){choice=Some(3)}
            ui.horizontal(|ui|{
                if ui.button("Weiterarbeiten").clicked(){choice=Some(0)}
                if ui.button(RichText::new("Verwerfen").color(RED)).clicked(){choice=Some(1)}
                if ui.button(if tasks{"Nur Modell speichern"}else{"Modell speichern"}).clicked(){choice=Some(2)}
            });
        });
        if modal.should_close() {
            choice = Some(0)
        }
        if let Some(value) = choice {
            if value == 2 && !self.save("kplan") {
                return;
            }
            // STR-13: Der lokale Arbeitsstand enthält nur das Projekt.
            if value == 3 {
                if let Err(e) = self.tragwerk_sichern() {
                    self.note(e, true);
                    return;
                }
            }
            self.close_confirm = false;
            let to = self.files.pending.take().unwrap();
            if value == 0 {
                return;
            }
            if let Err(e) = self.transition(to, value == 3) {
                self.note(e, true);
            } else if self.allow_exit {
                c.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}
mod fachmodelle;
#[cfg(test)]
mod tests;
