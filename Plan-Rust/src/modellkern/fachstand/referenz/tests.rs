use super::super::{
    eingerichtet, einrichten,
    lagebezug::tests::anderer_nullpunkt,
    tests::{fehler, holen, lage, stuetze, wand, Ordner},
    uebersicht, Book, Doc,
};
use super::*;
use crate::modellkern::{load, save};
use std::{fs, path::PathBuf};
use Fachmodell::{Architektur, Elektro, Tragwerk};

struct Fall {
    _dir: Ordner,
    path: PathBuf,
    doc: Doc,
    book: Book,
}
/// Eingerichtetes Projekt mit oder ohne Vermessungsbezug.
fn fall(bezug: Option<System>) -> Fall {
    let dir = Ordner::neu();
    let path = dir.pfad("Gemeinsam.kplan");
    let (doc, mut book) = wand();
    book.coordinates = bezug;
    let r = save(&path, &doc, &book, None).unwrap();
    einrichten(&path, &r.revision).unwrap();
    Fall {
        _dir: dir,
        path,
        doc,
        book,
    }
}
impl Fall {
    fn mit_referenz() -> Self {
        let f = fall(Some(System::example()));
        let (mut z, ..) = holen(&f.path, Tragwerk);
        z.referenz_setzen(None).unwrap();
        drop(z);
        f
    }
    fn heute(&self) -> Option<System> {
        uebersicht(&self.path).unwrap().unwrap().bezug
    }
    fn bewertung(&self, fach: Fachmodell) -> Bewertung {
        let l = lage(&self.path, fach);
        let heute = self.heute();
        bewerten(l.referenz.as_ref().unwrap(), &l, heute.as_ref())
    }
    /// Die Architektur veröffentlicht einen geänderten Vermessungsbezug.
    fn bezug_veroeffentlichen(&self, bezug: Option<System>) {
        let mut b = self.book.clone();
        b.coordinates = bezug;
        let (mut a, ..) = holen(&self.path, Architektur);
        a.speichern(&self.doc, &b).unwrap();
        a.veroeffentlichen().unwrap();
    }
}
#[test]
fn freigabe_fingerabdruck_und_bezug_werden_festgehalten() {
    let f = fall(Some(System::example()));
    let vorher = load(&f.path).unwrap();
    assert!(lage(&f.path, Tragwerk).referenz.is_none());
    let (mut z, ..) = holen(&f.path, Tragwerk);
    let r = z.referenz_setzen(None).unwrap();
    let l = lage(&f.path, Tragwerk);
    assert_eq!(l.referenz.as_ref(), Some(&r));
    assert_eq!(
        (r.freigabe, &r.freigabestand, &r.fingerabdruck),
        (l.freigabe, &l.freigabestand, &l.fingerabdruck)
    );
    assert_eq!(r.bezug, System::example());
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Aktuell, "{:?}", b.gruende);
    // Modell und Dateirevision bleiben unverändert, andere Fächer ohne Eintrag.
    assert_eq!(load(&f.path).unwrap(), vorher);
    assert!(lage(&f.path, Architektur).referenz.is_none());
    // Das Schreibrecht arbeitet danach normal weiter.
    z.speichern(&f.doc, &stuetze(&f.book, 0.)).unwrap();
    z.veroeffentlichen().unwrap();
}
#[test]
fn abweichender_fingerabdruck_gilt_als_veraltet() {
    let f = Fall::mit_referenz();
    let (mut z, ..) = holen(&f.path, Tragwerk);
    z.speichern(&f.doc, &stuetze(&f.book, 0.)).unwrap();
    // Bis zur Veröffentlichung gilt der freigegebene Stand.
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
    let meldung = fehler(z.referenz_setzen(None));
    assert!(meldung.contains("unveröffentlichte"), "{meldung}");
    z.veroeffentlichen().unwrap();
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Veraltet);
    assert!(b.gruende[0].contains("Fingerabdruck"));
    assert!(b.gruende[0].contains("freigegeben ist Stand 2"));
    // Gleicher Bezug: Der neue Stand braucht keine Bestätigung.
    assert_eq!(z.referenz_setzen(None).unwrap().freigabe, 2);
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
}
#[test]
fn anderer_nullpunkt_blockiert_bis_zur_bestaetigung() {
    let f = Fall::mit_referenz();
    let neu = anderer_nullpunkt(&System::example());
    f.bezug_veroeffentlichen(Some(neu.clone()));
    // Das Tragwerk selbst ist unverändert, seine Lage aber nicht mehr belegt.
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Blockiert);
    assert_eq!(b.gruende.len(), 1, "{:?}", b.gruende);
    assert!(b.gruende[0].contains("Ost 10,000 m, Nord 0,000 mm, Höhe -2,000 m"));
    let (mut z, ..) = holen(&f.path, Tragwerk);
    let vorher = load(&f.path).unwrap();
    assert!(fehler(z.referenz_setzen(None)).contains("Nullpunkt abweichend"));
    // Eine Bestätigung gilt nur für den Bezug, der angezeigt wurde.
    let alt = System::example();
    assert!(fehler(z.referenz_setzen(Some(&alt))).contains("weicht ab"));
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Blockiert);
    z.referenz_setzen(Some(&neu)).unwrap();
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
    // Bestätigen verschiebt kein Modell.
    assert_eq!(load(&f.path).unwrap(), vorher);
}
#[test]
fn verschobener_kontrollpunkt_blockiert_jedes_betroffene_fachmodell() {
    let f = Fall::mit_referenz();
    let (mut z, ..) = holen(&f.path, Elektro);
    z.referenz_setzen(None).unwrap();
    drop(z);
    let mut neu = System::example();
    neu.pairs[3].grid[1] += 0.06;
    f.bezug_veroeffentlichen(Some(neu.clone()));
    for fach in [Tragwerk, Elektro] {
        let b = f.bewertung(fach);
        assert_eq!(b.zustand, Zustand::Blockiert);
        assert!(b.gruende[0].contains("„K1“ verschoben"));
        assert!(b.gruende[0].contains("60,000 mm"));
    }
    // Die Bestätigung eines Fachmodells gilt nicht für das andere.
    let (mut z, ..) = holen(&f.path, Tragwerk);
    z.referenz_setzen(Some(&neu)).unwrap();
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
    assert_eq!(f.bewertung(Elektro).zustand, Zustand::Blockiert);
}
#[test]
fn fehlender_bezug_und_reine_angaben() {
    let f = fall(None);
    let (mut z, ..) = holen(&f.path, Tragwerk);
    assert!(fehler(z.referenz_setzen(None)).contains("fehlt der Vermessungsbezug"));
    drop(z);
    let mut ohne_kontrolle = System::example();
    ohne_kontrolle.pairs.truncate(3);
    f.bezug_veroeffentlichen(Some(ohne_kontrolle));
    let (mut z, ..) = holen(&f.path, Tragwerk);
    assert!(fehler(z.referenz_setzen(None)).contains("keinen Kontrollpunkt"));
    assert!(lage(&f.path, Tragwerk).referenz.is_none());
    drop(z);

    let f = Fall::mit_referenz();
    // Ein neuer Beleg ändert keine Lage, soll aber auffallen.
    let mut neu = System::example();
    neu.evidence = "Synthetische zweite Messung".into();
    f.bezug_veroeffentlichen(Some(neu));
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Veraltet);
    f.bezug_veroeffentlichen(None);
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Blockiert);
    assert_eq!(b.gruende, [OHNE_BEZUG]);
}
#[test]
fn veraenderte_eintraege_werden_erkannt() {
    let f = Fall::mit_referenz();
    let (mut z, ..) = holen(&f.path, Tragwerk);
    z.referenz_setzen(None).unwrap();
    z.referenz_setzen(None).unwrap();
    drop(z);
    let anzahl: u64 = connect(&f.path, false)
        .unwrap()
        .query_row("SELECT count(*) FROM fachreferenzen", [], |r| r.get(0))
        .unwrap();
    assert_eq!(anzahl, 3);
    assert!(eingerichtet(&f.path));
    let bytes = fs::read(&f.path).unwrap();
    for stmt in [
        "UPDATE fachreferenzen SET inhalt=X'7b7d' WHERE folge=1",
        "UPDATE fachreferenzen SET inhalt=X'7b7d' WHERE folge=3",
        "DELETE FROM fachreferenzen WHERE folge=2",
        "CREATE TABLE fremd (a TEXT) STRICT",
    ] {
        fs::write(&f.path, &bytes).unwrap();
        assert!(uebersicht(&f.path).is_ok());
        rusqlite::Connection::open(&f.path)
            .unwrap()
            .execute_batch(stmt)
            .unwrap();
        assert!(uebersicht(&f.path).is_err(), "{stmt}");
    }
}
