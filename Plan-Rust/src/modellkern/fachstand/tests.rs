use super::super::{load, load_active, save, save_active};
use super::*;
use crate::kern::{self, Item, Kind, Pt};
use crate::stuetze::{Auftrag, Hoehen};
use std::{fs, path::PathBuf, process::Command};

pub(super) struct Ordner(PathBuf);
impl Ordner {
    pub(super) fn neu() -> Self {
        let dir = std::env::temp_dir().join(format!("Fachmodelle-{}", crate::ausgabe::uid()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    pub(super) fn pfad(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    /// Projekt mit eingerichteten Fachmodellen.
    fn projekt(&self) -> (PathBuf, Doc, Book) {
        let path = self.pfad("Gemeinsam.kplan");
        let (d, b) = wand();
        let r = save(&path, &d, &b, None).unwrap();
        einrichten(&path, &r.revision).unwrap();
        (path, d, b)
    }
}
impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(super) fn wand() -> (Doc, Book) {
    let w = Item {
        id: 1,
        kind: Kind::Wall,
        a: Pt::new(1., 2.),
        b: Pt::new(7., 10.),
        thick: 0.25,
        ..Default::default()
    };
    let mut doc = Doc { items: vec![w] };
    let mut fenster = kern::opening(&doc, 1, Pt::new(4., 6.), Kind::Window, 2.).unwrap();
    fenster.id = 2;
    doc.items.push(fenster);
    (doc, Book::default())
}
pub(super) fn stuetze(b: &Book, x: f64) -> Book {
    let mut b = b.clone();
    let auftrag = Auftrag::Stuetzen {
        ebene: 0,
        typ: "S-STB30".into(),
        punkte: vec![Pt::new(x, 0.)],
        drehung: 0.,
    };
    b.tragwerk = auftrag.anwenden(&b.tragwerk, &Hoehen::aus(&b)).unwrap().0;
    b
}
/// Verlängert die Wand am Anfang um einen Meter. Das Fenster bleibt stehen.
fn laenger(d: &Doc) -> Doc {
    let mut d = d.clone();
    d.items[0].a = Pt::new(0.4, 1.2);
    d
}
pub(super) fn holen(path: &Path, fach: Fachmodell) -> Geladen {
    uebernehmen(path, fach, "Prüfplatz").unwrap()
}
pub(super) fn fehler<T>(r: Result<T>) -> String {
    match r {
        Ok(_) => panic!("Der Zugriff hätte abgewiesen werden müssen."),
        Err(e) => e,
    }
}
pub(super) fn lage(path: &Path, fach: Fachmodell) -> Lage {
    uebersicht(path)
        .unwrap()
        .unwrap()
        .faecher
        .into_iter()
        .find(|l| l.fach == fach)
        .unwrap()
}
use Fachmodell::{Architektur, Elektro, Gebaeudetechnik, Tragwerk};

#[test]
fn bestehende_datei_bleibt_unveraendert_bis_zum_einrichten() {
    let dir = Ordner::neu();
    let path = dir.pfad("Bestand.kplan");
    let (d, b) = wand();
    let r = save(&path, &d, &b, None).unwrap();
    let bytes = fs::read(&path).unwrap();
    assert_eq!(
        load(&path).unwrap(),
        (d.clone(), b.clone(), r.revision.clone())
    );
    assert!(uebersicht(&path).unwrap().is_none());
    assert!(!eingerichtet(&path));
    assert!(fehler(uebernehmen(&path, Elektro, "Prüfplatz")).contains("keine getrennten"));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    // Der bisherige Speicherweg gilt weiter.
    let zwei = save(&path, &laenger(&d), &b, Some(&r.revision)).unwrap();
    assert_eq!(zwei.revision.number, 2);
    assert!(fehler(einrichten(&path, &r.revision)).contains("Revisionskonflikt"));
    einrichten(&path, &zwei.revision).unwrap();
    assert_eq!(
        load(&path).unwrap(),
        (laenger(&d), b, zwei.revision.clone())
    );
    let u = uebersicht(&path).unwrap().unwrap();
    assert_eq!(u.projekt, zwei.revision);
    assert_eq!(u.faecher.len(), 4);
    assert!(u.altbestand.is_empty());
    for l in &u.faecher {
        assert_eq!((l.nummer, l.freigabe, l.projektstand), (1, 1, 2));
        assert!(!l.offen && l.inhaber.is_none());
    }
    assert!(einrichten(&path, &zwei.revision).is_err());
}
#[test]
fn zweiter_schreibzugriff_wird_abgewiesen() {
    let dir = Ordner::neu();
    let (path, d, b) = dir.projekt();
    let (erster, ..) = holen(&path, Tragwerk);
    let meldung = fehler(uebernehmen(&path, Tragwerk, "Zweiter Platz"));
    assert!(
        meldung.contains("abgewiesen") && meldung.contains("Prüfplatz"),
        "{meldung}"
    );
    assert!(lage(&path, Tragwerk).aktiv);
    // Ein anderes Fachmodell ist davon unabhängig.
    let (elektro, ..) = holen(&path, Elektro);
    assert!(uebernehmen(&path, Elektro, "Zweiter Platz").is_err());
    drop(elektro);
    // Lesen bleibt jederzeit möglich.
    assert_eq!(load(&path).unwrap().0, d);
    drop(erster);
    assert!(lage(&path, Tragwerk).inhaber.is_none());
    let (mut zweiter, _, _, info) = holen(&path, Tragwerk);
    assert!(info.vorgaenger.is_none() && !info.fortgesetzt);
    zweiter.speichern(&d, &stuetze(&b, 0.)).unwrap();
}
#[test]
fn andere_sehen_bis_zur_veroeffentlichung_den_freigegebenen_stand() {
    let dir = Ordner::neu();
    let (path, d, b) = dir.projekt();
    let freigabe = load(&path).unwrap().2;
    let (mut architektur, ..) = holen(&path, Architektur);
    let neu = laenger(&d);
    assert_eq!(architektur.speichern(&neu, &b).unwrap().nummer, 2);
    // Unverändertes Speichern erzeugt keinen weiteren Stand.
    assert_eq!(architektur.speichern(&neu, &b).unwrap().nummer, 2);
    let l = lage(&path, Architektur);
    assert!(l.offen);
    assert_eq!((l.nummer, l.freigabe), (2, 1));
    // Weder beim Öffnen noch im anderen Fachmodell ist die Änderung sichtbar.
    assert_eq!(load(&path).unwrap(), (d.clone(), b.clone(), freigabe));
    let (tragwerk, gesehen, ..) = holen(&path, Tragwerk);
    assert_eq!(gesehen, d);
    drop(tragwerk);
    // Der eigene Arbeitsstand übersteht Abgabe und erneute Übernahme.
    drop(architektur);
    let (mut architektur, weiter, _, info) = holen(&path, Architektur);
    assert!(info.fortgesetzt);
    assert_eq!(weiter, neu);
    let v = architektur.veroeffentlichen().unwrap();
    assert_eq!((v.nummer, v.projekt.number), (2, 2));
    assert!(v.betroffen.is_empty() && v.warnungen.is_empty());
    let (offen, _, revision) = load(&path).unwrap();
    assert_eq!((offen, revision), (neu.clone(), v.projekt));
    let (_tragwerk, gesehen, ..) = holen(&path, Tragwerk);
    assert_eq!(gesehen, neu);
    assert!(fehler(architektur.veroeffentlichen()).contains("keine gespeicherten"));
    let l = lage(&path, Architektur);
    assert!(!l.offen);
    assert_eq!((l.nummer, l.freigabe, l.projektstand), (2, 2, 2));
    assert_eq!(lage(&path, Gebaeudetechnik).nummer, 1);
}
#[test]
fn zwei_fachmodelle_arbeiten_parallel_und_veroeffentlichen_nacheinander() {
    let dir = Ordner::neu();
    let (path, d, b) = dir.projekt();
    let (mut architektur, ..) = holen(&path, Architektur);
    let (mut tragwerk, ..) = holen(&path, Tragwerk);
    let mit = stuetze(&b, 0.);
    architektur.speichern(&laenger(&d), &b).unwrap();
    tragwerk.speichern(&d, &mit).unwrap();
    assert_eq!(load(&path).unwrap().2.number, 1);
    tragwerk.veroeffentlichen().unwrap();
    assert_eq!(load(&path).unwrap().0, d);
    // Die Architektur kennt den neuen Tragwerksstand noch nicht. Weder ihr
    // Speichern noch ihre Veröffentlichung darf ihn überschreiben.
    architektur.speichern(&laenger(&d), &b).unwrap();
    architektur.veroeffentlichen().unwrap();
    let (doc, book, r) = load(&path).unwrap();
    assert_eq!(
        (doc, book.tragwerk, r.number),
        (laenger(&d), mit.tragwerk, 3)
    );
}
#[test]
fn gemeinsamer_speicherweg_umgeht_kein_schreibrecht() {
    let dir = Ordner::neu();
    let path = dir.pfad("Fenster.kplan");
    let (d, b) = wand();
    let mut altes_fenster = None;
    let r = save_active(&path, &d, &b, None, &mut altes_fenster).unwrap();
    einrichten(&path, &r.revision).unwrap();
    // Ein bereits offenes Fenster mit zwischengespeicherter Sitzung.
    let meldung = fehler(save_active(
        &path,
        &laenger(&d),
        &b,
        Some(&r.revision),
        &mut altes_fenster,
    ));
    assert!(meldung.contains("Schreibrecht"), "{meldung}");
    let (doc, book, revision, mut sitzung) = load_active(&path).unwrap();
    assert!(save_active(&path, &laenger(&doc), &book, Some(&revision), &mut sitzung).is_err());
    assert_eq!(load(&path).unwrap(), (d.clone(), b.clone(), r.revision));
    // Eine Kopie entsteht weiterhin im bisherigen Format.
    let kopie = dir.pfad("Kopie.kplan");
    save(&kopie, &d, &b, None).unwrap();
    assert!(uebersicht(&kopie).unwrap().is_none());
}
#[test]
fn abgeloester_inhaber_kann_nicht_mehr_schreiben() {
    let dir = Ordner::neu();
    let (path, d, b) = dir.projekt();
    let (mut z, ..) = holen(&path, Tragwerk);
    z.speichern(&d, &stuetze(&b, 0.)).unwrap();
    // Neue Vergabe, während die alte Sitzung noch lebt, etwa nach dem Verlust
    // der Dateisperre auf einem Netzlaufwerk.
    connect(&path, true)
        .unwrap()
        .execute_batch(
            "UPDATE fachmodelle SET vergabe=vergabe+1,inhaber='Neu' WHERE fach='tragwerk'",
        )
        .unwrap();
    assert!(fehler(z.speichern(&d, &stuetze(&b, 3.))).contains("neu vergeben"));
    assert!(fehler(z.veroeffentlichen()).contains("neu vergeben"));
    assert!(z.verwerfen().is_err());
    drop(z);
    // Das Austragen des Abgelösten lässt den neuen Eintrag stehen.
    assert_eq!(lage(&path, Tragwerk).inhaber.as_deref(), Some("Neu"));
}
#[test]
fn absturz_kind() {
    let Some(ziel) = std::env::var_os("PLAN_FACHABSTURZ").map(PathBuf::from) else {
        return;
    };
    let (mut z, d, b, _) = uebernehmen(&ziel, Tragwerk, "Abgestürzter Platz").unwrap();
    z.speichern(&d, &stuetze(&b, 0.)).unwrap();
    if crate::dateien::simulated("abbruch", &ziel) {
        let _ = z.veroeffentlichen();
        panic!("Unterbrechung blieb aus")
    }
    std::process::exit(86)
}
fn kind(path: &Path, beim_veroeffentlichen: bool) -> i32 {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args([
        "--exact",
        "modellkern::fachstand::tests::absturz_kind",
        "--nocapture",
    ])
    .env("PLAN_FACHABSTURZ", path);
    if beim_veroeffentlichen {
        c.env("PLAN_FEHLERTEST", "abbruch")
            .env("PLAN_TESTZIEL", path);
    }
    c.status().unwrap().code().unwrap()
}
#[test]
fn absturz_gibt_das_recht_frei_und_behaelt_den_gespeicherten_stand() {
    let dir = Ordner::neu();
    for (n, beim_veroeffentlichen, code) in [(0, false, 86), (1, true, 85)] {
        let path = dir.pfad(&format!("Absturz-{n}.kplan"));
        let (d, b) = wand();
        let r = save(&path, &d, &b, None).unwrap();
        einrichten(&path, &r.revision).unwrap();
        assert_eq!(kind(&path, beim_veroeffentlichen), code);
        // Eingetragen, aber ohne lebende Sperre.
        let l = lage(&path, Tragwerk);
        assert_eq!(l.inhaber.as_deref(), Some("Abgestürzter Platz"));
        assert!(!l.aktiv && l.offen);
        assert_eq!(load(&path).unwrap(), (d.clone(), b.clone(), r.revision));
        let (mut z, _, book, info) = holen(&path, Tragwerk);
        assert_eq!(info.vorgaenger.as_deref(), Some("Abgestürzter Platz"));
        assert!(info.fortgesetzt);
        assert_eq!(book.tragwerk, stuetze(&b, 0.).tragwerk);
        z.veroeffentlichen().unwrap();
        assert_eq!(load(&path).unwrap().1.tragwerk, book.tragwerk);
    }
}
#[test]
fn fremde_daten_brauchen_das_fremde_schreibrecht() {
    let dir = Ordner::neu();
    let (path, d, b) = dir.projekt();
    let (mut tragwerk, ..) = holen(&path, Tragwerk);
    let meldung = fehler(tragwerk.speichern(&laenger(&d), &b));
    assert!(meldung.contains("fremde Fachmodelle"), "{meldung}");
    assert_eq!(
        tragwerk.fremder_schritt(&["walls"], false),
        Some(Architektur)
    );
    assert_eq!(
        tragwerk.fremder_schritt(&["network"], false),
        Some(Gebaeudetechnik)
    );
    assert_eq!(tragwerk.fremder_schritt(&[], true), Some(Architektur));
    assert_eq!(
        tragwerk.fremder_schritt(&["tragwerk", "network"], false),
        None
    );
    assert_eq!(tragwerk.fremder_schritt(&["agent"], false), None);
    // Die Architektur ändert Wand und Tragwerk gemeinsam, etwa beim Umordnen
    // der Geschosse. Das Tragwerk ist gerade vergeben.
    let (mut architektur, ..) = holen(&path, Architektur);
    let mit = stuetze(&b, 0.);
    let s = architektur.speichern(&laenger(&d), &mit).unwrap();
    assert_eq!(s.folgen.len(), 1);
    let meldung = fehler(architektur.veroeffentlichen());
    assert!(meldung.contains("wirkt auf Tragwerk"), "{meldung}");
    assert_eq!(load(&path).unwrap().0, d);
    // Offene Arbeit an denselben Daten sperrt auch bei freiem Schreibrecht.
    tragwerk.speichern(&d, &stuetze(&b, 4.)).unwrap();
    drop(tragwerk);
    assert!(fehler(architektur.veroeffentlichen()).contains("unveröffentlichte"));
    let (mut tragwerk, ..) = holen(&path, Tragwerk);
    tragwerk.verwerfen().unwrap();
    drop(tragwerk);
    let v = architektur.veroeffentlichen().unwrap();
    assert_eq!(v.betroffen, vec![Tragwerk]);
    let (doc, book, r) = load(&path).unwrap();
    assert_eq!((doc, book.tragwerk), (laenger(&d), mit.tragwerk));
    let l = lage(&path, Tragwerk);
    assert_eq!(l.projektstand, r.number);
    assert_eq!(l.nummer, l.freigabe);
}
#[test]
fn neue_freigabe_eines_anderen_fachs_wird_nicht_ueberschrieben() {
    let dir = Ordner::neu();
    let (path, d, b) = dir.projekt();
    let (mut architektur, ..) = holen(&path, Architektur);
    architektur
        .speichern(&laenger(&d), &stuetze(&b, 0.))
        .unwrap();
    let (mut tragwerk, ..) = holen(&path, Tragwerk);
    let fremd = stuetze(&b, 5.);
    tragwerk.speichern(&d, &fremd).unwrap();
    tragwerk.veroeffentlichen().unwrap();
    drop(tragwerk);
    assert!(fehler(architektur.veroeffentlichen()).contains("neu freigegeben"));
    drop(architektur);
    // Der Widerspruch bleibt auch nach erneutem Speichern bestehen.
    let (mut architektur, doc, book, info) = holen(&path, Architektur);
    assert_eq!(info.konflikte.len(), 1);
    architektur.speichern(&doc, &book).unwrap();
    assert!(architektur.veroeffentlichen().is_err());
    drop(architektur);
    let (mut architektur, doc, book, info) = abgleichen(&path, Architektur, "Prüfplatz").unwrap();
    assert!(info.konflikte.is_empty());
    assert_eq!((&doc, &book.tragwerk), (&laenger(&d), &fremd.tragwerk));
    architektur.veroeffentlichen().unwrap();
    let (doc, book, _) = load(&path).unwrap();
    assert_eq!((doc, book.tragwerk), (laenger(&d), fremd.tragwerk));
}
#[test]
fn altbestand_gehoert_bis_zur_uebergabe_zur_architektur() {
    let dir = Ordner::neu();
    let path = dir.pfad("Altbestand.kplan");
    let (d, b) = wand();
    let b = stuetze(&b, 0.);
    let r = save(&path, &d, &b, None).unwrap();
    einrichten(&path, &r.revision).unwrap();
    assert_eq!(uebersicht(&path).unwrap().unwrap().altbestand, ["tragwerk"]);
    let mehr = stuetze(&b, 5.);
    let (mut z, ..) = holen(&path, Tragwerk);
    assert!(fehler(z.speichern(&d, &mehr)).contains("fremde Fachmodelle"));
    // Bei gehaltenem Schreibrecht keine Übergabe.
    assert!(fehler(uebergeben(&path, "tragwerk")).contains("abgewiesen"));
    drop(z);
    let (mut a, ..) = holen(&path, Architektur);
    a.speichern(&d, &mehr).unwrap();
    drop(a);
    assert!(fehler(uebergeben(&path, "tragwerk")).contains("unveröffentlichte"));
    let (mut a, ..) = holen(&path, Architektur);
    a.veroeffentlichen().unwrap();
    drop(a);
    assert_eq!(uebergeben(&path, "tragwerk").unwrap(), Tragwerk);
    assert!(uebergeben(&path, "tragwerk").is_err());
    assert!(uebergeben(&path, "walls").is_err());
    let (mut z, ..) = holen(&path, Tragwerk);
    let noch = stuetze(&mehr, 9.);
    z.speichern(&d, &noch).unwrap();
    z.veroeffentlichen().unwrap();
    assert_eq!(load(&path).unwrap().1, noch);
}
#[test]
fn geschosswechsel_ist_keine_fremde_aenderung() {
    let dir = Ordner::neu();
    let mut d = crate::beispiel::haus();
    let mut h = crate::gebaeude::House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    h.switch(&mut d, 0);
    let mut b = Book {
        house: Some(h),
        ..Book::default()
    };
    crate::identitaet::reconcile(&Doc::default(), &Book::default(), &d, &mut b);
    let path = dir.pfad("Zwei-Geschosse.kplan");
    let r = save(&path, &d, &b, None).unwrap();
    einrichten(&path, &r.revision).unwrap();
    let (mut z, mut doc, mut book, _) = holen(&path, Tragwerk);
    book.house.as_mut().unwrap().switch(&mut doc, 1);
    let s = z.speichern(&doc, &book).unwrap();
    assert_eq!(s.nummer, 1);
    let mit = stuetze(&book, 30.);
    let s = z.speichern(&doc, &mit).unwrap();
    assert!(s.folgen.is_empty(), "{:?}", s.folgen);
    z.veroeffentlichen().unwrap();
    let (doc, book, _) = load(&path).unwrap();
    assert_eq!((&doc, &book.house), (&d, &b.house));
    assert_eq!(book.tragwerk, mit.tragwerk);
}
#[test]
fn ungueltiges_gesamtmodell_wird_nicht_gespeichert() {
    let dir = Ordner::neu();
    let (path, d, b) = dir.projekt();
    let (mut z, ..) = holen(&path, Architektur);
    let mut kaputt = d.clone();
    kaputt.items[1].height = 1000.;
    assert!(z.speichern(&kaputt, &b).is_err());
    assert!(!lage(&path, Architektur).offen);
    assert_eq!(load(&path).unwrap().0, d);
}
#[test]
fn veraenderte_fachtabellen_werden_erkannt() {
    let dir = Ordner::neu();
    for (n, stmt) in [
        "UPDATE fachentwuerfe SET wert=X'7b7d'",
        "DELETE FROM fachentwuerfe",
        "UPDATE fachmodelle SET nummer=9 WHERE fach='tragwerk'",
        "UPDATE fachfreigaben SET projektstand=7",
        "INSERT INTO fachzuordnung VALUES('tragwerk','unbekannt')",
        "CREATE TABLE fremd (a TEXT) STRICT",
    ]
    .iter()
    .enumerate()
    {
        let path = dir.pfad(&format!("Defekt-{n}.kplan"));
        let (d, b) = wand();
        let r = save(&path, &d, &b, None).unwrap();
        einrichten(&path, &r.revision).unwrap();
        let (mut z, ..) = holen(&path, Tragwerk);
        z.speichern(&d, &stuetze(&b, 0.)).unwrap();
        drop(z);
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(stmt)
            .unwrap();
        assert!(uebernehmen(&path, Tragwerk, "Prüfplatz").is_err(), "{stmt}");
        // Der fehlgeschlagene Zugriff hält keine Sperre zurück.
        assert!(recht::sperren(&path, Tragwerk).is_ok(), "{stmt}");
    }
}
