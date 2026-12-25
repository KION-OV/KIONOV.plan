//! STR-13 · Tragwerksstand im Projekt. Nur synthetische Werte.
//! Bericht: Plan-Rust/Test/STR-13/Tragwerksstand.md
use super::*;
use crate::kern::Kind;
use ::tragwerk::sicherung::Lage;
use eframe::egui::Context;
use serde_json::{json, Value};

const FACH: &str = "tragwerk";

fn haus() -> Box<Plan> {
    let (doc, book) = crate::tragwerkslauf::tests::referenzhaus();
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(doc, book, "STR-13 Referenzhaus");
    p
}
fn neuer_stand(p: &Plan) -> Vec<u8> {
    let bild = crate::modellkern::tragwerksabbild(&p.doc, &p.book).unwrap();
    let a = ::tragwerk::Arbeitsplatz::neu(&Context::default(), &bild, &AtomicBool::new(false));
    a.unwrap().stand().unwrap()
}
/// Setzt Rollen und eine Bestätigung wie im Arbeitsplatz. Der Prüfwert des
/// Laufs stammt aus der Auskunft der Bibliothek und nicht aus dem Test.
fn bearbeitet(daten: &[u8], bestaetigt: bool) -> Vec<u8> {
    let mut v: Value = serde_json::from_slice(daten).unwrap();
    let wand = v["entwurf"]["system"]["teile"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|t| t["flaeche"] == true)
        .unwrap();
    wand["rolle"] = json!("Tragend");
    wand["material"] = json!("Prüfbaustoff");
    v["entwurf"]["system"]["pruefer"] = json!("Max Beispiel");
    let daten = serde_json::to_vec(&v).unwrap();
    if bestaetigt {
        let lauf = sicherung::auskunft(&daten).unwrap().lauf;
        v["entwurf"]["system"]["bestaetigt"] = json!(lauf);
        serde_json::to_vec(&v).unwrap()
    } else {
        daten
    }
}
fn mit_stand() -> Box<Plan> {
    let mut p = haus();
    let daten = bearbeitet(&neuer_stand(&p), true);
    assert!(p.tragwerksstand_sichern(daten.clone()).unwrap());
    assert!(!p.tragwerksstand_sichern(daten).unwrap());
    p
}
fn vermerk() -> Pruefvermerk {
    Pruefvermerk {
        person: "Max Beispiel".into(),
        datum: "2026-12-24".into(),
        umfang: "Synthetische Prüfung der Eingaben".into(),
    }
}
fn freigeben(p: &mut Plan) -> R<()> {
    p.tragwerk_freigeben(FACH, vermerk(), Bestaetigung::test())
}
fn geltung(p: &Plan) -> Geltung {
    let t = &p.book.tragwerksstand;
    let m = match &t.stand {
        Some(s) => modellwert(&p.doc, &p.book, s),
        None => Err("ohne Stand".into()),
    };
    t.geltung(
        t.freigaben().last().unwrap(),
        m.as_deref().map_err(Clone::clone),
    )
}
/// Verdickt eine Wand über den gewöhnlichen Weg mit Verlauf.
fn wand_aendern(p: &mut Plan) {
    let mut d = p.doc.clone();
    let w = d.items.iter_mut().find(|i| i.kind == Kind::Wall).unwrap();
    w.thick += 0.05;
    p.try_commit_all(d, p.book.clone(), false).unwrap();
}
struct Ordner(std::path::PathBuf);
impl Ordner {
    fn neu() -> Self {
        let dir = std::env::temp_dir().join(format!("STR-13-{}", crate::ausgabe::uid()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn speichern_und_oeffnen_ueber_eine_projektdatei() {
    let ordner = Ordner::neu();
    let datei = ordner.0.join("Tragwerk.kplan");
    let mut p = mit_stand();
    freigeben(&mut p).unwrap();
    crate::modellkern::save(&datei, &p.doc, &p.book, None).unwrap();
    let (doc, book, _) = crate::modellkern::load(&datei).unwrap();
    assert_eq!(book.tragwerksstand, p.book.tragwerksstand);
    let mut q = Box::new(Plan::new(&Context::default()));
    q.load_project(doc, book, "Wieder geöffnet");
    assert_eq!(geltung(&q), Geltung::Gueltig);
    let s = q.book.tragwerksstand.stand.as_ref().unwrap();
    assert_eq!(s.nummer, 1);
    let bild = crate::modellkern::tragwerksabbild(&q.doc, &q.book).unwrap();
    let stop = AtomicBool::new(false);
    let mut a = ::tragwerk::Arbeitsplatz::neu(&Context::default(), &bild, &stop).unwrap();
    a.laden(s.daten()).unwrap();
    assert!(a.abgleichen(&bild, &stop).unwrap().modell_gleich);
    // `bearbeitet` sortiert die Felder um, verglichen wird daher der Inhalt.
    let erneut = a.stand().unwrap();
    let inhalt = |d: &[u8]| serde_json::from_slice::<Value>(d).unwrap();
    assert_eq!(inhalt(&erneut), inhalt(s.daten()));
    // Ein Stand aus dem Arbeitsplatz bleibt beim Laden Byte für Byte gleich.
    a.laden(&erneut).unwrap();
    assert!(a.stand().unwrap() == erneut);
}

#[test]
fn projekt_ohne_tragwerk_bleibt_byte_fuer_byte_gleich() {
    let (doc, book) = crate::tragwerkslauf::tests::referenzhaus();
    let text = serde_json::to_string(&book).unwrap();
    assert!(!text.contains("tragwerksstand"));
    // Ein altes Projekt kennt das Feld nicht und öffnet unverändert.
    let mut wieder: Book = serde_json::from_str(&text).unwrap();
    // Dauerhafte Kennungen stehen in den Zeilen des Modells, nicht im Text.
    wieder.identity = book.identity.clone();
    assert_eq!(wieder, book);
    assert_eq!(serde_json::to_string(&wieder).unwrap(), text);
    let ordner = Ordner::neu();
    let datei = ordner.0.join("Ohne.kplan");
    crate::modellkern::save(&datei, &doc, &book, None).unwrap();
    let (d, b, _) = crate::modellkern::load(&datei).unwrap();
    assert!(b.tragwerksstand.is_empty());
    let bild = |d: &Doc, b: &Book| {
        let a = crate::modellkern::tragwerksabbild(d, b).unwrap();
        (a.project, a.digest)
    };
    assert_eq!(bild(&d, &b), bild(&doc, &book));
}

/// Sichern und Freigeben ändern weder das Abbild noch seinen Prüfwert.
#[test]
fn stand_und_freigabe_gehen_nicht_ins_modell_ein() {
    let p = haus();
    let bild = crate::modellkern::tragwerksabbild(&p.doc, &p.book).unwrap();
    let mut q = mit_stand();
    freigeben(&mut q).unwrap();
    let nachher = crate::modellkern::tragwerksabbild(&q.doc, &q.book).unwrap();
    assert_eq!(nachher.digest, bild.digest);
    assert!(nachher.project == bild.project && nachher.rows == bild.rows);
}

#[test]
fn geaenderte_wand_hebt_die_freigabe_auf_und_ruecknahme_stellt_sie_her() {
    let mut p = mit_stand();
    freigeben(&mut p).unwrap();
    assert_eq!(geltung(&p), Geltung::Gueltig);
    wand_aendern(&mut p);
    let Geltung::Veraltet(grund) = geltung(&p) else {
        panic!("Freigabe gilt trotz geänderter Wand")
    };
    assert!(grund.contains("Modell"), "{grund}");
    assert_eq!(p.book.tragwerksstand.freigaben().len(), 1);
    let a = p
        .tragwerksstand_vergleichen(&AtomicBool::new(false))
        .unwrap();
    assert_eq!(a.anzahl(Lage::Veraltet), 1);
    // Ein veralteter Stand lässt sich nicht freigeben.
    assert!(freigeben(&mut p).unwrap_err().contains("abgleichen"));
    p.history(false);
    assert_eq!(geltung(&p), Geltung::Gueltig);
    p.history(true);
    assert!(matches!(geltung(&p), Geltung::Veraltet(_)));
}

#[test]
fn geaenderte_eingabe_hebt_die_freigabe_auf() {
    let mut p = mit_stand();
    freigeben(&mut p).unwrap();
    let daten = p.book.tragwerksstand.stand.as_ref().unwrap().daten();
    let mut v: Value = serde_json::from_slice(daten).unwrap();
    v["entwurf"]["system"]["teilung"] = json!(3);
    p.tragwerksstand_sichern(serde_json::to_vec(&v).unwrap())
        .unwrap();
    assert_eq!(p.book.tragwerksstand.stand.as_ref().unwrap().nummer, 2);
    assert!(matches!(geltung(&p), Geltung::Veraltet(_)));
}

/// Der Stand ist ein Schritt im Verlauf. Freigaben bleiben stehen.
#[test]
fn ruecknahme_betrifft_den_stand_und_nicht_die_freigaben() {
    let mut p = mit_stand();
    freigeben(&mut p).unwrap();
    let voll = p.book.clone();
    assert!(p.dirty());
    p.history(false);
    assert!(p.book.tragwerksstand.stand.is_none());
    assert_eq!(p.book.tragwerksstand.freigaben().len(), 1);
    assert!(matches!(geltung(&p), Geltung::Veraltet(_)));
    p.history(true);
    assert_eq!(p.book, voll);
    assert_eq!(geltung(&p), Geltung::Gueltig);
    let w = Widerruf {
        person: "Erika Beispiel".into(),
        datum: "2026-12-24".into(),
        grund: "Annahme geändert".into(),
    };
    p.tragwerk_widerrufen(0, w.clone(), Bestaetigung::test())
        .unwrap();
    p.history(false);
    p.history(true);
    assert_eq!(geltung(&p), Geltung::Widerrufen);
    assert!(p.tragwerk_widerrufen(0, w, Bestaetigung::test()).is_err());
}

#[test]
fn freigabe_braucht_person_umfang_und_bestaetigten_stand() {
    let mut p = mit_stand();
    for (person, datum, umfang) in [
        ("", "2026-12-24", "Umfang"),
        ("KI-Agent", "2026-12-24", "Umfang"),
        ("Max Beispiel", "24.12.2026", "Umfang"),
        ("Max Beispiel", "2026-12-24", " "),
    ] {
        let v = Pruefvermerk {
            person: person.into(),
            datum: datum.into(),
            umfang: umfang.into(),
        };
        assert!(p.tragwerk_freigeben(FACH, v, Bestaetigung::test()).is_err());
    }
    let ohne = p.tragwerk_freigeben("holzbau", vermerk(), Bestaetigung::test());
    assert!(ohne.unwrap_err().contains("keine Eingaben"));
    assert!(p.book.tragwerksstand.freigaben().is_empty());
    let mut p = haus();
    let daten = bearbeitet(&neuer_stand(&p), false);
    p.tragwerksstand_sichern(daten).unwrap();
    assert!(freigeben(&mut p).unwrap_err().contains("nicht bestätigt"));
}

#[test]
fn entwurf_einlesen_zeigt_erst_die_vorschau() {
    let mut p = haus();
    let huelle: Value = serde_json::from_slice(&bearbeitet(&neuer_stand(&p), true)).unwrap();
    let datei = |projekt: &str| {
        serde_json::to_vec(&json!({
            "format": "kionov.fach/1",
            "modul": "struct",
            "quelle": {"projekt_id": projekt, "revision": "A · Stand 3", "digest": "0".repeat(64), "beispiel": false},
            "entwurf": huelle["entwurf"],
        }))
        .unwrap()
    };
    let stop = AtomicBool::new(false);
    let uid = p.book.meta.uid.clone();
    let vorher = p.book.clone();
    let v = p.tragwerk_entwurf_lesen(&datei(&uid), &stop).unwrap();
    assert_eq!(v.import.art, "Tragwerk");
    assert_eq!(p.book, vorher);
    assert!(p.tragwerk_uebernehmen(v).unwrap());
    let s = p.book.tragwerksstand.stand.as_ref().unwrap();
    assert!(!s.faecher[0].offen.is_empty(), "Import ist nicht bestätigt");
    p.history(false);
    assert_eq!(p.book, vorher);

    let e = p
        .tragwerk_entwurf_lesen(&datei("K-fremd"), &stop)
        .unwrap_err();
    assert!(e.contains("anderen Projekt"), "{e}");
    let v = p.tragwerk_entwurf_lesen(&datei(&uid), &stop).unwrap();
    wand_aendern(&mut p);
    assert!(p.tragwerk_uebernehmen(v).unwrap_err().contains("Vorschau"));
    assert!(p.book.tragwerksstand.stand.is_none());
    // Auch ein fertiger Stand eines anderen Projekts wird abgelehnt.
    let mut fremd = huelle.clone();
    fremd["quelle"]["projekt_id"] = json!("K-fremd");
    let fremd = serde_json::to_vec(&fremd).unwrap();
    assert!(p.tragwerksstand_sichern(fremd).is_err());
}
