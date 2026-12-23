use super::super::{
    ausrichtung::tests::{eigener_nullpunkt, toleranz},
    eingerichtet, einrichten,
    tests::{fehler, holen, lage, stuetze, wand, Ordner},
    uebersicht, Book, Doc, Uebersicht,
};
use super::quelle::{Art, Datei};
use super::*;
use crate::modellkern::{load, save};
use std::{fs, path::PathBuf};
use Fachmodell::{Architektur, Tragwerk};

struct Fall {
    dir: Ordner,
    path: PathBuf,
    doc: Doc,
    book: Book,
}
/// Eingerichtetes Projekt mit Vermessungsbezug, daneben eine externe Quelle
/// mit eigenem Nullpunkt und ihrem Vermessungsbericht.
fn fall() -> Fall {
    let dir = Ordner::neu();
    let path = dir.pfad("Gemeinsam.kplan");
    let (doc, mut book) = wand();
    book.coordinates = Some(System::example());
    let r = save(&path, &doc, &book, None).unwrap();
    einrichten(&path, &r.revision).unwrap();
    fs::write(dir.pfad("Tragwerk.ifc"), b"synthetische Quelle 1").unwrap();
    bericht(&dir, &eigener_nullpunkt(&System::example()));
    Fall {
        dir,
        path,
        doc,
        book,
    }
}
fn bericht(dir: &Ordner, s: &System) {
    let (name, bytes) = s.report().unwrap().swap_remove(0);
    assert_eq!(name, "Vermessung.json");
    fs::write(dir.pfad(&name), bytes).unwrap();
}
impl Fall {
    fn quelle(&self) -> Result<Quelle> {
        Quelle::lesen(
            &self.path,
            &self.dir.pfad("Tragwerk.ifc"),
            Some(&self.dir.pfad("Vermessung.json")),
            toleranz(6., 3.),
        )
    }
    fn uebersicht(&self) -> Uebersicht {
        uebersicht(&self.path).unwrap().unwrap()
    }
    /// Bewertung wie im Dialog, mit frischem Vergleich der Dateien.
    fn bewertung(&self, fach: Fachmodell) -> Bewertung {
        let l = lage(&self.path, fach);
        let r = l.referenz.as_ref().unwrap();
        let q = r.quelle.as_ref().map(|q| quelle_pruefen(&self.path, q));
        bewerten(r, &l, self.uebersicht().bezug.as_ref(), q.as_ref())
    }
    fn verknuepft() -> Self {
        let f = fall();
        let (mut z, ..) = holen(&f.path, Tragwerk);
        z.referenz_setzen(Some(f.quelle().unwrap())).unwrap();
        drop(z);
        f
    }
}
#[test]
fn freigabe_bezug_und_fingerabdruck_werden_verknuepft() {
    let f = fall();
    let vorher = load(&f.path).unwrap();
    assert!(lage(&f.path, Tragwerk).referenz.is_none());
    let (mut z, ..) = holen(&f.path, Tragwerk);
    let q = f.quelle().unwrap();
    assert_eq!(q.datei.pfad, "Tragwerk.ifc");
    assert!(q.innen());
    let r = z.referenz_setzen(Some(q)).unwrap();
    // SHA-256 der Quelldatei, mit der vorhandenen eigenen Umsetzung gegengeprüft.
    assert_eq!(
        r.fingerabdruck(),
        crate::referenzen::sha256(b"synthetische Quelle 1")
    );
    let l = lage(&f.path, Tragwerk);
    assert_eq!(l.referenz.as_ref(), Some(&r));
    assert_eq!(
        (r.freigabe, &r.freigabestand),
        (l.freigabe, &l.freigabestand)
    );
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Aktuell, "{:?}", b.gruende);
    assert_eq!(b.ausrichtung.unwrap().kontrollen, 2);
    // Modell und Dateirevision bleiben unverändert, andere Fächer ohne Eintrag.
    assert_eq!(load(&f.path).unwrap(), vorher);
    assert!(lage(&f.path, Architektur).referenz.is_none());
    // Das Schreibrecht arbeitet danach normal weiter.
    z.speichern(&f.doc, &stuetze(&f.book, 0.)).unwrap();
    z.veroeffentlichen().unwrap();
}
#[test]
fn abweichender_fingerabdruck_gilt_als_veraltet() {
    let f = Fall::verknuepft();
    // Gleiche Länge, anderer Inhalt.
    fs::write(f.dir.pfad("Tragwerk.ifc"), b"synthetische Quelle 2").unwrap();
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Veraltet);
    assert!(b.gruende[0].contains("Tragwerk.ifc"));
    fs::write(f.dir.pfad("Tragwerk.ifc"), b"synthetische Quelle 1").unwrap();
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
    // Auch der Vermessungsbericht gehört zur Quelle.
    let mut s = eigener_nullpunkt(&System::example());
    s.pairs[3].local[0] += 0.002;
    bericht(&f.dir, &s);
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Veraltet);
    assert!(b.gruende[0].contains("Vermessung.json"));
    // Eine fehlende Quelle ist weder aktuell noch nachweislich geändert.
    fs::remove_file(f.dir.pfad("Tragwerk.ifc")).unwrap();
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Ungeprueft);
}
#[test]
fn neue_freigabe_macht_den_referenzstand_veraltet() {
    let f = Fall::verknuepft();
    let (mut z, ..) = holen(&f.path, Tragwerk);
    z.speichern(&f.doc, &stuetze(&f.book, 0.)).unwrap();
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
    let meldung = fehler(z.referenz_setzen(None));
    assert!(meldung.contains("unveröffentlichte"), "{meldung}");
    z.veroeffentlichen().unwrap();
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Veraltet);
    assert!(b.gruende[0].contains("freigegeben ist inzwischen Stand 2"));
    // Direkt im Projekt geführt: Der Prüfwert des Modells ist der Fingerabdruck.
    let r = z.referenz_setzen(None).unwrap();
    assert_eq!((r.freigabe, r.fingerabdruck()), (2, r.inhalt.as_str()));
    let b = f.bewertung(Tragwerk);
    assert_eq!(
        (b.zustand, b.ausrichtung.is_none()),
        (Zustand::Aktuell, true)
    );
}
#[test]
fn verschobener_kontrollpunkt_im_projekt_blockiert_den_referenzstand() {
    let f = Fall::verknuepft();
    let mut b = f.book.clone();
    b.coordinates.as_mut().unwrap().pairs[3].grid[1] += 0.06;
    let (mut a, ..) = holen(&f.path, Architektur);
    a.speichern(&f.doc, &b).unwrap();
    // Bis zur Veröffentlichung gilt der freigegebene Bezug.
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
    a.veroeffentlichen().unwrap();
    let b = f.bewertung(Tragwerk);
    assert_eq!(b.zustand, Zustand::Blockiert);
    assert!(b.ausrichtung.is_none());
    let text = b.gruende.join("\n");
    assert!(text.contains("„K1“") && text.contains("seit der Verknüpfung geändert"));
    // Auch eine neue Verknüpfung entsteht so nicht.
    let (mut z, ..) = holen(&f.path, Tragwerk);
    let meldung = fehler(z.referenz_setzen(Some(f.quelle().unwrap())));
    assert!(meldung.contains("Nicht verknüpft") && meldung.contains("„K1“"));
}
#[test]
fn ohne_passende_grundlage_entsteht_kein_eintrag() {
    let f = fall();
    let q = f.quelle().unwrap();
    // Zwischen Prüfung und Verknüpfung geändert.
    fs::write(f.dir.pfad("Tragwerk.ifc"), b"inzwischen anders").unwrap();
    let (mut z, ..) = holen(&f.path, Tragwerk);
    assert!(fehler(z.referenz_setzen(Some(q))).contains("seit der Prüfung geändert"));
    assert!(fehler(z.referenz_loesen()).contains("kein Referenzstand"));
    let ifc = f.dir.pfad("Tragwerk.ifc");
    let t = || toleranz(6., 3.);
    assert!(fehler(Quelle::lesen(&f.path, &ifc, None, t())).contains("Vermessungsbericht"));
    assert!(Quelle::lesen(&f.path, &ifc, Some(&ifc), t()).is_err());
    assert!(fehler(Quelle::lesen(&f.path, &f.path, None, t())).contains("dieses Projekt"));
    // Das Projekt selbst hat keinen Bezug.
    let ohne = f.dir.pfad("Ohne-Bezug.kplan");
    let (d, b) = wand();
    let r = save(&ohne, &d, &b, None).unwrap();
    einrichten(&ohne, &r.revision).unwrap();
    let (mut z, ..) = holen(&ohne, Tragwerk);
    let q = f.quelle().unwrap();
    assert!(fehler(z.referenz_setzen(Some(q))).contains("fehlt der Vermessungsbezug"));
    assert!(lage(&ohne, Tragwerk).referenz.is_none());
    z.referenz_setzen(None).unwrap();
}
#[test]
fn kplan_quelle_bringt_ihren_bezug_mit() {
    let f = fall();
    let quelle = f.dir.pfad("Fachplaner.kplan");
    let (d, mut b) = wand();
    let ohne = save(&quelle, &d, &b, None).unwrap();
    let lesen = || Quelle::lesen(&f.path, &quelle, None, toleranz(6., 3.));
    assert!(fehler(lesen()).contains("kein Vermessungsbezug"));
    b.coordinates = Some(eigener_nullpunkt(&System::example()));
    let mit = save(&quelle, &d, &b, Some(&ohne.revision)).unwrap();
    let q = lesen().unwrap();
    assert_eq!((q.datei.art, q.bericht.is_none()), (Art::Projekt, true));
    assert_eq!(q.datei.fingerabdruck, mit.revision.digest);
    let (mut z, ..) = holen(&f.path, Tragwerk);
    z.referenz_setzen(Some(q)).unwrap();
    // Einrichten und Schreibrechte ändern nur die Bytes, nicht den Inhalt.
    einrichten(&quelle, &mit.revision).unwrap();
    let (mut fremd, ..) = holen(&quelle, Tragwerk);
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
    fremd.speichern(&d, &stuetze(&b, 0.)).unwrap();
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Aktuell);
    fremd.veroeffentlichen().unwrap();
    assert_eq!(f.bewertung(Tragwerk).zustand, Zustand::Veraltet);
}
#[test]
fn nur_dateien_im_projektordner_werden_ohne_zutun_geoeffnet() {
    let d = |pfad: &str| Datei {
        art: Art::Datei,
        name: "Quelle.ifc".into(),
        pfad: pfad.into(),
        fingerabdruck: String::new(),
        bytes: 0,
    };
    assert!(d("Quelle.ifc").innen() && d("Fachplaner/Quelle.ifc").innen());
    for pfad in [
        "../Quelle.ifc",
        "/Quelle.ifc",
        "Fachplaner/../../Quelle.ifc",
    ] {
        assert!(!d(pfad).innen(), "{pfad}");
    }
    #[cfg(windows)]
    for pfad in [
        r"C:\Quelle.ifc",
        r"\\rechner\freigabe\Quelle.ifc",
        "C:Quelle.ifc",
    ] {
        assert!(!d(pfad).innen(), "{pfad}");
    }
}
#[test]
fn kette_loesen_und_veraenderte_eintraege() {
    let f = Fall::verknuepft();
    let (mut z, ..) = holen(&f.path, Tragwerk);
    z.referenz_loesen().unwrap();
    assert!(lage(&f.path, Tragwerk).referenz.is_none());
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
        "UPDATE fachreferenzen SET inhalt=NULL WHERE folge=1",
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
