use super::*;
use crate::{
    detail::{Basis, Draft},
    kern::Op,
};
use std::process::Command;
struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("Test")
            .join(format!("Dateiprobe-{}", local_id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn plan(&self) -> Plan {
        let mut p = Plan::new(&Context::default());
        p.sample_workshop();
        p.enable_files(self.0.clone());
        assert!(p.files.store.is_some());
        p
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("Test");
        if self.0.parent() == Some(&dir)
            && self
                .0
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("Dateiprobe-K-")
        {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
fn edit(p: &mut Plan) {
    let mut b = p.book.clone();
    b.meta.revision.push('B');
    p.commit_all(p.doc.clone(), b, false);
}
#[test]
fn transition_guards_project_and_history() {
    let dir = Sandbox::new();
    let mut p = dir.plan();
    let path = dir.0.join("Plan.json");
    p.save_to(&path, "json").unwrap();
    edit(&mut p);
    p.request_empty();
    assert!(p.close_confirm && p.dirty() && !p.back.is_empty());
    let saved = p.book.clone();
    let broken = dir.0.join("fehler.json");
    fs::write(&broken, b"{}").unwrap();
    assert!(p.transition(Next::Open(broken), false).is_err());
    assert_eq!(p.book, saved);
    assert!(p.dirty());
    p.transition(Next::Open(path.clone()), false).unwrap();
    assert!(p.back.is_empty() && p.future.is_empty() && !p.dirty());
    assert_eq!(p.files.recent, Some(path.clone()));
    let mut q = dir.plan();
    assert_eq!(q.files.recent, Some(path.clone()));
    q.request_path(path.clone());
    edit(&mut q);
    q.save_to(&path, "json").unwrap();
    edit(&mut p);
    edit(&mut p);
    assert!(p.save_to(&path, "json").is_err());
    assert_eq!(detail::decode(&fs::read(path).unwrap()).unwrap().1, q.book);
}
#[test]
fn two_windows_keep_their_own_stands_and_restore_without_ai() {
    let dir = Sandbox::new();
    let mut p = dir.plan();
    edit(&mut p);
    let mut d = Draft::new(&p.book, Basis::read(&p.doc, 21).unwrap());
    d.spec.projection = 65.;
    d.edited = true;
    p.ng.drafts.insert(21, d);
    p.ng.queue.push_back(24);
    let (tx, rx) = std::sync::mpsc::channel();
    let mut original = Draft::new(&p.book, Basis::read(&p.doc, 20).unwrap());
    original.ai = true;
    original.request = "Überstand anpassen.".into();
    p.ng.busy = Some(crate::studio::Work {
        id: 20,
        start: Instant::now(),
        rx,
        original,
    });
    p.checkpoint().unwrap();
    let path = p.files.store.as_ref().unwrap().path.clone();
    let mut q = dir.plan();
    assert!(q.files.recovery.is_none());
    q.request_empty();
    assert!(q.doc.items.is_empty());
    drop(q);
    let expected = p.book.clone();
    drop(p);
    drop(tx);
    let mut q = dir.plan();
    assert_eq!(q.files.recovery.as_ref(), Some(&path));
    q.request_recovery();
    assert!(q.dirty());
    assert_eq!(q.book, expected);
    assert_eq!(q.ng.drafts[&21].spec.projection, 65.);
    assert!(q.ng.paused && q.ng.busy.is_none() && q.job.is_none() && q.server.is_none());
    assert!(q.ng.drafts[&20].error.contains("unterbrochen"));
    assert_eq!(q.ng.queue, [24]);
    let out = dir.0.join("Kopie.json");
    q.save_to(&out, "json").unwrap();
    assert_eq!(detail::decode(&fs::read(out).unwrap()).unwrap().1, expected);
    assert!(!path.exists());
    assert!(!q.dirty() && q.needs_decision());
}
#[test]
fn failure_child() {
    let Some(target) = std::env::var_os("PLAN_TESTZIEL").map(PathBuf::from) else {
        return;
    };
    let mut p = Plan::new(&Context::default());
    p.sample_workshop();
    edit(&mut p);
    if simulated("abbruch", &target) {
        p.enable_files(target.parent().unwrap().into());
        p.checkpoint().unwrap();
        let _ = p.save_to(&target, "json");
        panic!("Unterbrechung blieb aus")
    } else if simulated("voll", &target) {
        if target.extension().is_some_and(|e| e == "kplan") {
            p.transition(Next::Open(target.clone()), false).unwrap();
            edit(&mut p);
            assert!(p
                .save_to(&target, "kplan")
                .unwrap_err()
                .contains("Speicherplatz"));
            assert!(p.dirty());
            return;
        }
        assert!(p
            .save_to(&target, "json")
            .unwrap_err()
            .contains("Speicherplatz"));
    } else if simulated("paket", &target) {
        let files = crate::ausgabe::package(&p.doc, &p.book).unwrap();
        let _ = crate::ausgabe::save_folder(&target, "Plan", files);
        panic!("Abbruch im Paket blieb aus")
    }
}
fn child(kind: &str, path: &Path) -> i32 {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "dateien::tests::failure_child", "--nocapture"])
        .env("PLAN_FEHLERTEST", kind)
        .env("PLAN_TESTZIEL", path)
        .status()
        .unwrap()
        .code()
        .unwrap()
}
#[test]
fn interrupted_save_and_full_disk() {
    let dir = Sandbox::new();
    let path = dir.0.join("Projekt.json");
    let mut p = dir.plan();
    p.save_to(&path, "json").unwrap();
    let original = fs::read(&path).unwrap();
    assert_eq!(child("voll", &path), 0);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(child("abbruch", &path), 85);
    assert_eq!(fs::read(&path).unwrap(), original);
    let mut other = dir.plan();
    assert!(other.files.recovery.is_some());
    other.request_recovery();
    assert_eq!(other.book.meta.revision, "AB");
    assert!(other.dirty());
    assert_eq!(detail::decode(&original).unwrap().1.meta.revision, "A");
}
#[test]
fn broken_project_and_read_only_target() {
    let dir = Sandbox::new();
    let mut p = dir.plan();
    let path = dir.0.join("Projekt.json");
    p.save_to(&path, "json").unwrap();
    let data = fs::read(&path).unwrap();
    assert!(publish(&path, b"{", |b| detail::decode(b).map(|_| ())).is_err());
    assert_eq!(fs::read(&path).unwrap(), data);
    let original = fs::metadata(&path).unwrap().permissions();
    let mut perm = original.clone();
    perm.set_readonly(true);
    fs::set_permissions(&path, perm).unwrap();
    edit(&mut p);
    let result = p.save_to(&path, "json");
    fs::set_permissions(&path, original).unwrap();
    assert!(result.unwrap_err().contains("schreibgeschützt"));
    assert!(p.dirty());
    assert_eq!(fs::read(path).unwrap(), data);
}
#[test]
fn offline_drawing_correction_and_interrupted_export() {
    let dir = Sandbox::new();
    let mut p = dir.plan();
    let before = p.doc.clone();
    let id = before
        .items
        .iter()
        .find(|i| i.kind == crate::kern::Kind::Light)
        .unwrap()
        .id;
    let (tx, rx) = std::sync::mpsc::channel();
    p.job = Some(crate::app::Job {
        context: None,
        linked: true,
        rx,
        base: p.doc.clone(),
        request: "Lichtpunkt verschieben".into(),
        since: Instant::now(),
        source: Some(id),
    });
    drop(tx);
    p.poll(&Context::default());
    assert!(p.job.is_none() && p.server.is_none());
    assert_eq!(p.doc, before);
    assert!(p.execute(&[Op::Move {
        id,
        dx: 0.1,
        dy: 0.2
    }]));
    p.history(false);
    assert_eq!(p.doc, before);
    p.history(true);
    let old = crate::ausgabe::save_folder(
        &dir.0,
        "Plan",
        crate::ausgabe::package(&p.doc, &p.book).unwrap(),
    )
    .unwrap();
    let baseline = fs::read_dir(&old)
        .unwrap()
        .flatten()
        .map(|f| (f.path(), fs::read(f.path()).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(baseline.len(), 7);
    assert_eq!(child("paket", &dir.0), 86);
    assert!(!dir.0.join("Plan-01").exists());
    for (name, data) in baseline {
        assert_eq!(fs::read(name).unwrap(), data)
    }
    let new = crate::ausgabe::save_folder(
        &dir.0,
        "Plan",
        crate::ausgabe::package(&p.doc, &p.book).unwrap(),
    )
    .unwrap();
    assert_eq!(new.file_name().unwrap(), "Plan-01");
    assert_eq!(fs::read_dir(new).unwrap().count(), 7);
}
#[test]
fn schnittarchiv_kplan() {
    let dir = Sandbox::new();
    let mut p = dir.plan();
    let native = dir.0.join("Schnitte.kplan");
    p.request_hill();
    let stair = p.book.house.as_ref().unwrap().stair(1).unwrap().line();
    p.set_linked_axis(stair,Some(crate::querschnitt::Link::stair(&p.book,1)));
    p.store_line("Treppenhaus").unwrap();
    assert!(p.store_line(" treppenhaus ").is_err());
    assert!(p.store_line(" ").is_err());
    let mut bad = p.book.clone();
    bad.section_lines.insert("X".into(), crate::querschnitt::Axis::default());
    assert!(detail::decode(detail::encode(&p.doc,&bad).as_bytes()).is_err());
    let cross = crate::querschnitt::Axis::middle(&p.doc, false);
    p.set_axis(cross);
    p.store_line("Quer").unwrap();
    p.history(false);
    assert_eq!(p.book.section_lines.len(), 1);
    p.history(true);
    assert_eq!(p.book.section_lines.len(), 2);
    p.save_to(&native, "kplan").unwrap();
    let mut q = dir.plan();
    q.transition(Next::Open(native), false).unwrap();
    assert_eq!(q.book.section, Some(cross));
    assert_eq!(q.book.section_lines["Treppenhaus"], stair);
    assert_eq!(q.book.section_links["Treppenhaus"],crate::querschnitt::Link::stair(&q.book,1));
    let mut stale=q.book.clone();
    stale.section_lines.insert("Treppenhaus".into(),cross);
    assert!(detail::decode(detail::encode(&q.doc,&stale).as_bytes()).is_err());
    assert_eq!(q.book.section_lines["Quer"], cross);
    assert!(!q.dirty());
}
#[test]
fn kplan_oeffnen_import_export_und_konflikt_im_bedienablauf() {
    let dir = Sandbox::new();
    let mut p = dir.plan();
    let original = dir.0.join("Büro-Hof.json");
    let source = detail::encode(&p.doc, &p.book);
    fs::write(&original, &source).unwrap();
    p.transition(Next::Open(original.clone()), false).unwrap();
    assert!(p.files.revision().is_none());
    assert_eq!(p.files.imported.as_ref(), Some(&original));
    assert!(!p.save_target(&original, "json"));
    assert!(!p.save_target(&dir.0.join(".").join("Büro-Hof.json"), "json"));
    let native = dir.0.join("Neuer Plan.kplan");
    p.save_to(&native, "kplan").unwrap();
    assert_eq!(fs::read_to_string(&original).unwrap(), source);
    assert_eq!(p.files.revision().unwrap().number, 1);
    let mut q = dir.plan();
    q.transition(Next::Open(native.clone()), false).unwrap();
    assert_eq!(p.doc, q.doc);
    assert_eq!(p.book, q.book);
    assert_eq!(q.files.revision(), p.files.revision());
    assert!(!q.dirty());
    edit(&mut q);
    let copy = dir.0.join("Prüfstand.json");
    assert!(q.save_target(&copy, "json"));
    assert!(q.dirty());
    assert_eq!(q.files.revision().unwrap().number, 1);
    assert_eq!(detail::decode(&fs::read(&copy).unwrap()).unwrap().1, q.book);
    assert!(q.save("kplan"));
    assert_eq!(q.files.revision().unwrap().number, 2);
    assert!(!q.dirty());
    edit(&mut p);
    assert!(!p.save("kplan"));
    assert!(p.dirty());
    assert_eq!(p.files.revision().unwrap().number, 1);
    assert_eq!(p.files.recent, Some(native.clone()));
    assert_eq!(modellkern::load(&native).unwrap().1, q.book);
    assert!(p.notice.as_ref().unwrap().0.contains("Revisionskonflikt"));
    let bad = dir.0.join("unvollständig.kplan");
    fs::write(&bad, b"kaputt").unwrap();
    let before = (p.doc.clone(), p.book.clone(), p.back.len());
    assert!(p.transition(Next::Open(bad), false).is_err());
    assert_eq!((p.doc.clone(), p.book.clone(), p.back.len()), before);
    assert_eq!(p.files.revision().unwrap().number, 1);
    assert_eq!(fs::read_to_string(&original).unwrap(), source);
}
#[test]
fn kplan_schreibfehler_rollt_auf_den_letzten_gueltigen_stand_zurueck() {
    let dir = Sandbox::new();
    let mut p = dir.plan();
    let path = dir.0.join("Plan.kplan");
    p.save_to(&path, "kplan").unwrap();
    let before = modellkern::load(&path).unwrap();
    assert_eq!(child("voll", &path), 0);
    assert_eq!(modellkern::load(&path).unwrap(), before);
}
