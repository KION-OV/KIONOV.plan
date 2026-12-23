use super::*;
use crate::kern::Pt;
use crate::stuetze::Auftrag;

struct Ordner(PathBuf);
impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn projekt() -> (Ordner, PathBuf, Plan) {
    let dir = std::env::temp_dir().join(format!("Fachbedienung-{}", local_id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("Werkstatt.kplan");
    let mut p = Plan::new(&Context::default());
    p.sample_workshop();
    // Ein Schritt vorab gleicht abgeleitete Angaben des Beispiels ab. Danach
    // ändert eine Stütze nur noch das Tragwerk.
    plankopf(&mut p);
    p.save_to(&path, "kplan").unwrap();
    (Ordner(dir), path, p)
}
fn oeffnen(path: &Path) -> Plan {
    let mut p = Plan::new(&Context::default());
    p.transition(Next::Open(path.into()), false).unwrap();
    p
}
fn stuetze(p: &mut Plan) {
    Auftrag::Stuetzen {
        ebene: 0,
        typ: "S-STB30".into(),
        punkte: vec![Pt::new(-20., -20.)],
        drehung: 0.,
    }
    .ausfuehren(p)
    .unwrap();
}
fn plankopf(p: &mut Plan) {
    let mut b = p.book.clone();
    b.meta.revision.push('B');
    p.commit_all(p.doc.clone(), b, false);
}
#[test]
fn zwei_fenster_vom_schreibrecht_bis_zur_veroeffentlichung() {
    let (_dir, path, mut p) = projekt();
    p.fachmodelle_einrichten().unwrap();
    // Ohne Schreibrecht lässt sich die Datei nicht mehr überschreiben.
    plankopf(&mut p);
    assert!(p
        .save_to(&path, "kplan")
        .unwrap_err()
        .contains("Schreibrecht"));
    let mut p = oeffnen(&path);
    assert!(p.notice.as_ref().unwrap().0.contains("Freigegebener Stand"));
    p.fachmodell_uebernehmen(Fachmodell::Tragwerk, false)
        .unwrap();
    let mut q = oeffnen(&path);
    assert!(q
        .fachmodell_uebernehmen(Fachmodell::Tragwerk, false)
        .unwrap_err()
        .contains("abgewiesen"));
    assert!(q.files.fachmodell_text().is_none());
    q.fachmodell_uebernehmen(Fachmodell::Architektur, false)
        .unwrap();
    stuetze(&mut p);
    p.save_to(&path, "kplan").unwrap();
    assert!(!p.dirty());
    // Ein unveröffentlichter Stand trägt keine Dateirevision.
    assert!(p.files.revision().is_none());
    assert!(oeffnen(&path).book.tragwerk.is_empty());
    p.fachmodell_veroeffentlichen().unwrap();
    assert_eq!(p.files.revision().unwrap().number, 2);
    assert_eq!(oeffnen(&path).book.tragwerk, p.book.tragwerk);
    p.fachmodell_abgeben().unwrap();
    assert!(p.files.fach.zugriff.is_none());
    q.fachmodell_uebernehmen(Fachmodell::Tragwerk, false)
        .unwrap();
    assert_eq!(q.book.tragwerk, p.book.tragwerk);
}
#[test]
fn schritt_an_fremden_daten_wird_zurueckgenommen() {
    let (_dir, _path, mut p) = projekt();
    p.fachmodelle_einrichten().unwrap();
    p.fachmodell_uebernehmen(Fachmodell::Tragwerk, false)
        .unwrap();
    let vorher = p.book.clone();
    plankopf(&mut p);
    assert_ne!(p.book, vorher);
    p.fachmodell_waechter();
    assert_eq!(p.book, vorher);
    assert!(p.back.is_empty() && p.future.is_empty());
    assert!(p.notice.as_ref().unwrap().0.contains("Architektur"));
    stuetze(&mut p);
    p.fachmodell_waechter();
    assert!(!p.book.tragwerk.is_empty());
    assert_eq!(p.back.len(), 1);
}
#[test]
fn wechsel_nur_ohne_offene_aenderungen_und_kopie_loest_das_recht() {
    let (dir, path, mut p) = projekt();
    p.fachmodelle_einrichten().unwrap();
    p.fachmodell_uebernehmen(Fachmodell::Architektur, false)
        .unwrap();
    plankopf(&mut p);
    assert!(p.fachmodell_abgeben().is_err());
    assert!(p
        .fachmodell_uebernehmen(Fachmodell::Elektro, false)
        .is_err());
    let geaendert = p.book.clone();
    let kopie = dir.0.join("Kopie.kplan");
    p.save_to(&kopie, "kplan").unwrap();
    assert!(p.files.fach.zugriff.is_none());
    assert_eq!(modellkern::load(&kopie).unwrap().1, geaendert);
    assert_ne!(modellkern::load(&path).unwrap().1, geaendert);
    // Das Original ist wieder frei.
    let mut q = oeffnen(&path);
    q.fachmodell_uebernehmen(Fachmodell::Architektur, false)
        .unwrap();
    plankopf(&mut q);
    q.save_to(&path, "kplan").unwrap();
    q.fachmodell_verwerfen().unwrap();
    assert_eq!(q.book, modellkern::load(&path).unwrap().1);
}
