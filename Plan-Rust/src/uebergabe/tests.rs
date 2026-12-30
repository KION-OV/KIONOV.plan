//! PLN-12, KOD-07 · Abnahme der Übergabepakete. Alle Namen, Maße und Freigaben
//! sind erfunden. Berichte: `Test/PLN-12/Bericht.md`, `Test/KOD-07/Bericht.md`.
use super::empfang::Befund;
use super::entfall::Fach;
use super::paket::{Manifest, Rolle};
use super::pruefung::{abweichend, pruefen, Art, Ergebnis, Ort};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, Fall};
use crate::kern::Kind;
use crate::leistungsverzeichnis::angaben::Stand;
use crate::planbuch::uebergabe as planbuch;
use crate::tragwerksstand::{Bestaetigung, Pruefvermerk};
use eframe::egui::Context;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

const PERSON: &str = "Nora Beispiel";
const STAND: &str = "Kosten zur Übergabe";

struct Ordner(PathBuf);
impl Ordner {
    fn neu() -> Self {
        let dir = std::env::temp_dir().join(format!("PLN-12-{}", crate::ausgabe::uid()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn unter(&self, name: &str) -> PathBuf {
        let d = self.0.join(name);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn leer(d: &Path) -> bool {
    std::fs::read_dir(d).unwrap().next().is_none()
}

/// Tragwerksstand mit einer freigegebenen Annahme zu einem Bauteil.
fn tragwerk(p: &mut Plan, freigeben: bool) {
    let bild = crate::modellkern::tragwerksabbild(&p.doc, &p.book).unwrap();
    let a = ::tragwerk::Arbeitsplatz::neu(&Context::default(), &bild, &AtomicBool::new(false)).unwrap();
    let mut v: Value = serde_json::from_slice(&a.stand().unwrap()).unwrap();
    let teile = v["entwurf"]["system"]["teile"].as_array_mut().unwrap();
    let wand = teile.iter_mut().find(|t| t["flaeche"] == true).unwrap();
    wand["rolle"] = json!("Tragend");
    wand["material"] = json!("Prüfbaustoff");
    v["entwurf"]["system"]["pruefer"] = json!("Max Beispiel");
    let lauf = ::tragwerk::sicherung::auskunft(&serde_json::to_vec(&v).unwrap()).unwrap().lauf;
    v["entwurf"]["system"]["bestaetigt"] = json!(lauf);
    p.tragwerksstand_sichern(serde_json::to_vec(&v).unwrap()).unwrap();
    if freigeben {
        let vermerk = Pruefvermerk { person: "Max Beispiel".into(), datum: "2026-12-29".into(), umfang: "Synthetische Prüfung".into() };
        p.tragwerk_freigeben("tragwerk", vermerk, Bestaetigung::test()).unwrap();
    }
}
fn kostenstand(p: &mut Plan, name: &str) {
    crate::kostenfortschreibung::auftrag::Auftrag::StandFesthalten { name: name.into(), variante: None }.ausfuehren(p).unwrap();
}
fn zusammenstellen(p: &mut Plan, zweck: Zweck, stand: &str) {
    Vorgang::Zusammenstellen { zweck, blaetter: vec![], kostenstand: stand.into() }.ausfuehren(p).unwrap();
}
/// Prüfhaus mit ausgegebenem Planbuch, Tragwerk, Kosten und Ausführungspaket.
/// `frei`: X-01 zur Ausführung freigegeben. Zurück kommt der Ordner der Ausgabe.
fn fertig(o: &Ordner, frei: bool) -> (Box<Plan>, PathBuf) {
    let mut p = Box::new(planbuch::probe());
    p.entry.open = false;
    p.konto.ohne_ki();
    tragwerk(&mut p, true);
    let blaetter: &[&str] = if frei { &["X-01"] } else { &[] };
    let quelle = planbuch::ausgeben(&mut p, &o.unter("planbuch"), blaetter).unwrap();
    kostenstand(&mut p, STAND);
    zusammenstellen(&mut p, Zweck::Ausfuehrung, STAND);
    (p, quelle)
}
fn ausgeben(p: &mut Plan, zweck: Zweck, quelle: &Path, ziel: &Path) -> R<PathBuf> {
    paket::ausgeben(p, zweck, PERSON, quelle, ziel, Bestaetigung::test())
}
fn ergebnis(p: &Plan, zweck: Zweck) -> Ergebnis {
    pruefen(&p.doc, &p.book, zweck).unwrap()
}
fn hat(e: &Ergebnis, art: Art, ort: Ort, text: &str) -> bool {
    e.punkte.iter().any(|x| x.art == art && x.ort == ort && x.text.contains(text))
}
/// Überträgt nur die Dateien des Pakets in einen leeren Ordner.
fn uebertragen(von: &Path, nach: &Path) {
    assert!(leer(nach));
    for f in std::fs::read_dir(von).unwrap() {
        let f = f.unwrap();
        std::fs::copy(f.path(), nach.join(f.file_name())).unwrap();
    }
}
fn manifest_aendern(d: &Path, f: impl FnOnce(&mut Value)) {
    let pfad = d.join("Manifest.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&pfad).unwrap()).unwrap();
    f(&mut v);
    std::fs::write(&pfad, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
}
fn dickere_wand(p: &mut Plan) {
    let mut d = p.doc.clone();
    d.items.iter_mut().find(|i| i.kind == Kind::Wall).unwrap().thick += 0.05;
    p.try_commit_all(d, p.book.clone(), false).unwrap();
}

/// Abnahme KOD-07: Ein gültiger Stand öffnet sich ohne das Ursprungsprojekt.
#[test]
fn paket_ist_vollstaendig_und_oeffnet_sich_in_einem_leeren_ordner() {
    let o = Ordner::neu();
    let (mut p, quelle) = fertig(&o, true);
    let e = ergebnis(&p, Zweck::Ausfuehrung);
    assert_eq!(e.punkte, vec![], "{}", e.meldung());
    let schritte = p.back.len();
    let pfad = ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &o.unter("ziel")).unwrap();
    // Die Ausgabe ist ein Schritt. Das Register nennt Blätter, Prüfer und
    // die Prüfsumme des Pakets.
    assert_eq!(p.back.len(), schritte + 1);
    let x = p.book.uebergaben.register[0].clone();
    assert_eq!((x.nummer, x.zweck, x.ausgabe, x.person.as_str()), (1, Zweck::Ausfuehrung, 1, PERSON));
    assert_eq!(x.blaetter, BTreeMap::from([("X-01".to_owned(), "A".to_owned())]));
    p.book.uebergaben.pruefe().unwrap();

    // Ohne Änderung lässt sich dasselbe Paket erneut ausgeben. Der Eintrag im
    // Register entwertet also keine Freigabe.
    let zweites = ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &o.unter("ziel")).unwrap();
    assert_ne!(zweites, pfad);
    p.history(false);
    assert_eq!(p.book.uebergaben.register, [x.clone()]);

    // Zweiter Rechner: nur die Dateien des Pakets, in einem leeren Ordner.
    let uid = p.book.meta.uid.clone();
    let doc = p.doc.clone();
    drop(p);
    let fern = o.unter("zweiter-rechner");
    uebertragen(&pfad, &fern);
    std::fs::remove_dir_all(&pfad).unwrap();
    std::fs::remove_dir_all(&quelle).unwrap();
    let b = empfang::pruefen(&fern).unwrap();
    assert_eq!((&b.fehler, &b.hinweise), (&vec![], &vec![]));
    assert_eq!(b.summe, x.manifest);
    let m = &b.manifest;
    assert_eq!((m.zweck, m.projekt.uid.as_str(), m.geprueft.as_str()), (Zweck::Ausfuehrung, uid.as_str(), PERSON));
    assert_eq!((m.ausgabe.nummer, m.ausgabe.geprueft.as_str()), (1, "Mara Beispiel"));
    let blatt = &m.blaetter[0];
    assert_eq!((blatt.nr.as_str(), blatt.index.as_str(), blatt.datei.as_str()), ("X-01", "A", "Blatt-X-01-Index-A.pdf"));
    assert_eq!((blatt.geprueft.as_str(), blatt.datum.as_str()), ("Mara Beispiel", "2026-12-29"));
    let bereiche: BTreeSet<&str> = m.freigaben.iter().map(|f| f.bereich.as_str()).collect();
    assert_eq!(bereiche, BTreeSet::from(["Ausführungsplan", "Tragwerk"]));
    for r in [Rolle::Blatt, Rolle::Planbuchausgabe, Rolle::Aenderungen, Rolle::Mengen, Rolle::Kosten, Rolle::Projekt, Rolle::Uebersicht, Rolle::Lizenz] {
        assert!(m.dateien.iter().any(|d| d.rolle == r), "{r:?}");
    }
    let pdf = std::fs::read(fern.join(&blatt.datei)).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let text = std::fs::read_to_string(fern.join("Uebersicht.txt")).unwrap();
    for t in ["Übergabepaket Ausführung", "X-01 · Probe · Index A", STAND, PERSON, "Max Beispiel"] {
        assert!(text.contains(t), "{t}\n{text}");
    }

    // Die Projektkopie öffnet sich mit gleicher Zeichnung und einem Kostenstand.
    let (d, book) = crate::detail::decode(&std::fs::read(b.projekt().unwrap()).unwrap()).unwrap();
    assert!(d == doc);
    assert_eq!(book.costs.leistungen.staende.len(), 1);
    assert!(book.uebergaben.register.is_empty());
    let mut q = Box::new(Plan::new(&Context::default()));
    q.load_project(d, book, "Paket");
    assert_eq!(q.book.sheets.letzte_ausgabe().unwrap().manifest, m.ausgabe.manifest);
}

/// Abnahme KOD-07: Gemischte Revisionen verhindern die Ausgabe.
#[test]
fn gemischte_revisionen_verhindern_die_ausgabe() {
    let o = Ordner::neu();
    let (mut p, quelle) = fertig(&o, true);
    let ziel = o.unter("ziel");
    let sauber = p.book.clone();

    // Ein Blatt trägt schon einen anderen Index als die Ausgabe.
    planbuch::index_setzen(&mut p, "A-01", "C");
    let e = ergebnis(&p, Zweck::Ausfuehrung);
    assert!(hat(&e, Art::Revision, Ort::Planbuch, "A-01"), "{}", e.meldung());
    let t = ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &ziel).unwrap_err();
    assert!(t.contains("A-01") && t.contains("Im Planbuch prüfen und ausgeben"), "{t}");
    assert!(leer(&ziel) && p.book.uebergaben.register.is_empty());
    p.book = sauber;

    // Das Modell ist weitergezeichnet: Pläne, Kosten und Tragwerk sind älter.
    dickere_wand(&mut p);
    let e = ergebnis(&p, Zweck::Ausfuehrung);
    for (art, ort, text) in [
        (Art::Revision, Ort::Planbuch, "geänderte Bauteile"),
        (Art::Revision, Ort::Planbuch, "Mengen weichen"),
        (Art::Revision, Ort::Kosten, STAND),
        (Art::Freigabe, Ort::Tragwerk, "gilt nicht mehr"),
    ] {
        assert!(hat(&e, art, ort, text), "{text}\n{}", e.meldung());
    }
    assert!(ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &ziel).is_err());
    assert!(leer(&ziel));
    // Zurückgenommen passt wieder alles zusammen.
    p.history(false);
    assert_eq!(ergebnis(&p, Zweck::Ausfuehrung).punkte, vec![]);

    // Der Ordner einer anderen Ausgabe gehört nicht zu diesem Stand.
    planbuch::index_setzen(&mut p, "A-01", "D");
    let neu = planbuch::ausgeben(&mut p, &o.unter("planbuch"), &["X-01"]).unwrap();
    assert_eq!(ergebnis(&p, Zweck::Ausfuehrung).punkte, vec![]);
    let t = ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &ziel).unwrap_err();
    assert!(t.contains("Ausgabe 02") && leer(&ziel), "{t}");
    ausgeben(&mut p, Zweck::Ausfuehrung, &neu, &ziel).unwrap();
}

/// Abnahme KOD-07: Eine fehlende Datei verhindert die Ausgabe.
#[test]
fn fehlende_datei_verhindert_die_ausgabe() {
    let o = Ordner::neu();
    let (mut p, quelle) = fertig(&o, true);
    let ziel = o.unter("ziel");
    let pdf = std::fs::read(quelle.join("Planbuch.pdf")).unwrap();
    std::fs::remove_file(quelle.join("Planbuch.pdf")).unwrap();
    let t = ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &ziel).unwrap_err();
    assert!(t.contains("Planbuch.pdf") && t.contains("Ausgabe 01"), "{t}");
    let mut anders = pdf.clone();
    let mitte = anders.len() / 2;
    anders[mitte] ^= 1;
    std::fs::write(quelle.join("Planbuch.pdf"), &anders).unwrap();
    assert!(ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &ziel).unwrap_err().contains("Planbuch.pdf"));
    std::fs::write(quelle.join("Planbuch.pdf"), &pdf).unwrap();
    assert!(leer(&ziel) && p.book.uebergaben.register.is_empty());

    // Fehlt der Kostenstand, nennt die Meldung die Kostenfortschreibung.
    let sauber = p.book.clone();
    p.book.costs.leistungen.staende.clear();
    let e = ergebnis(&p, Zweck::Ausfuehrung);
    assert!(hat(&e, Art::Datei, Ort::Kosten, STAND) && e.meldung().contains("Kostenfortschreibung"));
    p.book = sauber;
    // Ein gewähltes Blatt, das es nicht mehr gibt.
    p.book.uebergaben.pakete.get_mut(&Zweck::Ausfuehrung).unwrap().blaetter.push("X-09".into());
    assert!(hat(&ergebnis(&p, Zweck::Ausfuehrung), Art::Datei, Ort::Hier, "X-09"));
    p.book.uebergaben.pakete.get_mut(&Zweck::Ausfuehrung).unwrap().blaetter.pop();
    ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &ziel).unwrap();

    // Vor der ersten Ausgabe des Planbuchs gibt es nichts zu übergeben.
    let mut q = planbuch::probe();
    kostenstand(&mut q, STAND);
    zusammenstellen(&mut q, Zweck::Bestand, STAND);
    assert!(hat(&ergebnis(&q, Zweck::Bestand), Art::Datei, Ort::Planbuch, "noch nicht ausgegeben"));
}

/// Abnahme PLN-12: Eine fehlende Fachfreigabe verhindert das Ausführungspaket.
#[test]
fn fehlende_fachfreigabe_verhindert_das_ausfuehrungspaket() {
    let o = Ordner::neu();
    let (mut p, quelle) = fertig(&o, false);
    let ziel = o.unter("ziel");
    // X-01 ist ausgegeben, aber nicht zur Ausführung freigegeben.
    let e = ergebnis(&p, Zweck::Ausfuehrung);
    assert!(hat(&e, Art::Freigabe, Ort::Planbuch, "X-01 · Zur Ausführung nicht freigegeben"), "{}", e.meldung());
    assert_eq!(e.punkte.len(), 1, "{}", e.meldung());
    let t = ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &ziel).unwrap_err();
    assert!(t.contains("nicht freigegeben") && leer(&ziel), "{t}");

    let (mut p, quelle) = fertig(&o, true);
    let sauber = p.book.clone();
    // Ohne Tragwerksstand, danach mit Stand ohne Freigabe.
    p.book.tragwerksstand = Default::default();
    let e = ergebnis(&p, Zweck::Ausfuehrung);
    assert!(hat(&e, Art::Freigabe, Ort::Tragwerk, "kein nachgewiesener Tragwerksstand"));
    assert!(ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &ziel).unwrap_err().contains("Freigaben und Import"));
    tragwerk(&mut p, false);
    assert!(hat(&ergebnis(&p, Zweck::Ausfuehrung), Art::Freigabe, Ort::Tragwerk, "Noch nicht freigegeben"));
    p.book = sauber.clone();

    // Eine offene Durchbruchsanfrage.
    let vermerk = crate::durchbruch::Vermerk { person: "Tim Beispiel".into(), datum: "2026-12-29".into() };
    let anfrage = crate::durchbruch::Anfrage {
        leitung: 1,
        bauteil: crate::durchbruch::Bauteil::Wand(1),
        namen: ["Lüftungskanal".into(), "Wand 1".into()],
        grund: "Erfundener Prüffall".into(),
        mass: crate::durchbruch::Mass { breite: 200., hoehe: 200., ..Default::default() },
        gestellt: vermerk,
        entscheid: None,
    };
    p.book.durchbruchsanfragen.liste.insert(1, anfrage);
    assert!(hat(&ergebnis(&p, Zweck::Ausfuehrung), Art::Freigabe, Ort::Durchbrueche, "DB-01"));
    p.book = sauber;

    // Ein Entwurfsblatt gehört nicht in das Ausführungspaket.
    Vorgang::Zusammenstellen { zweck: Zweck::Ausfuehrung, blaetter: vec!["a-01".into(), "X-01".into()], kostenstand: STAND.into() }
        .ausfuehren(&mut p)
        .unwrap();
    assert_eq!(p.book.uebergaben.pakete[&Zweck::Ausfuehrung].blaetter, ["X-01", "A-01"]);
    assert!(hat(&ergebnis(&p, Zweck::Ausfuehrung), Art::Freigabe, Ort::Hier, "A-01"));
    assert!(leer(&ziel));

    // Im Bestand steht es neben den Ausführungsplänen. Jedes Blatt hat eine Datei.
    zusammenstellen(&mut p, Zweck::Bestand, STAND);
    let pfad = ausgeben(&mut p, Zweck::Bestand, &quelle, &ziel).unwrap();
    let b = empfang::pruefen(&pfad).unwrap();
    assert_eq!((b.fehler.len(), b.manifest.blaetter.len()), (0, 2));
    // Der KI-Agent kann kein Paket prüfen und ausgeben.
    for name in ["KI-Agent", "Agent", "  "] {
        assert!(paket::ausgeben(&mut p, Zweck::Bestand, name, &quelle, &ziel, Bestaetigung::test()).is_err(), "{name}");
    }
}

/// PLN-12: Ein Fach, das im Projekt nicht vorkommt, entfällt mit Begründung.
#[test]
fn fach_entfaellt_nur_mit_begruendung_einer_person() {
    const GRUND: &str = "Umbau ohne Eingriff in tragende Bauteile";
    let o = Ordner::neu();
    let (mut p, quelle) = fertig(&o, true);
    let ziel = o.unter("ziel");
    let klick = Bestaetigung::test;
    let zweck = Zweck::Ausfuehrung;

    // Es liegt ein Tragwerksstand vor. Dann zählt seine Freigabe, auch wenn sie
    // veraltet ist.
    let t = entfall::eintragen(&mut p, zweck, Fach::Tragwerk, GRUND, PERSON, klick()).unwrap_err();
    assert!(t.contains("Freigabe nötig"), "{t}");
    dickere_wand(&mut p);
    let e = ergebnis(&p, zweck);
    assert!(hat(&e, Art::Freigabe, Ort::Tragwerk, "gilt nicht mehr") && e.punkte.iter().all(|x| x.entfaellt.is_none()));
    assert!(entfall::eintragen(&mut p, zweck, Fach::Tragwerk, GRUND, PERSON, klick()).is_err());
    p.history(false);
    let mit_tragwerk = p.book.tragwerksstand.clone();

    // Ohne Tragwerksstand nennt die Meldung die Begründung als Weg.
    p.book.tragwerksstand = Default::default();
    let e = ergebnis(&p, zweck);
    assert_eq!((e.punkte.len(), e.punkte[0].entfaellt), (1, Some(Fach::Tragwerk)), "{}", e.meldung());
    assert!(e.meldung().contains("kann eine Person das bei der Prüfung begründen"));
    let vorher = (p.book.uebergaben.clone(), p.back.len());
    let lang = "x".repeat(entfall::GRUND + 1);
    for (grund, name) in [("", PERSON), (" \n ", PERSON), ("--", PERSON), (lang.as_str(), PERSON), (GRUND, ""), (GRUND, "KI-Agent")] {
        assert!(entfall::eintragen(&mut p, zweck, Fach::Tragwerk, grund, name, klick()).is_err(), "{grund} / {name}");
    }
    assert!(entfall::eintragen(&mut p, zweck, Fach::Hauslage, GRUND, PERSON, klick()).unwrap_err().contains("verlangt"));
    assert!(entfall::eintragen(&mut p, Zweck::Bestand, Fach::Tragwerk, GRUND, PERSON, klick()).unwrap_err().contains("zusammengestellt"));
    assert_eq!((p.book.uebergaben.clone(), p.back.len()), vorher);
    // Der KI-Agent hat dafür keinen Auftrag.
    let auftrag = json!({"vorgang": "entfallen", "zweck": "ausfuehrung", "fach": "tragwerk", "grund": GRUND, "person": PERSON}).to_string();
    assert!((FACHAUFTRAG.vorschau)(&p, &auftrag).is_err() && (FACHAUFTRAG.ausfuehren)(&mut p, &auftrag).is_err());

    // Eingetragen ist es ein Schritt. Andere Blätter ändern daran nichts, und der
    // Auszug für den KI-Agenten nennt weder Person noch Begründung.
    entfall::eintragen(&mut p, zweck, Fach::Tragwerk, " Umbau ohne Eingriff\n in tragende Bauteile ", PERSON, klick()).unwrap();
    assert_eq!(p.back.len(), vorher.1 + 1);
    p.history(false);
    assert_eq!(p.book.uebergaben, vorher.0);
    p.history(true);
    let eintrag = p.book.uebergaben.pakete[&zweck].entfallen[&Fach::Tragwerk].clone();
    assert_eq!((eintrag.grund.as_str(), eintrag.person.as_str()), (GRUND, PERSON));
    Vorgang::Zusammenstellen { zweck, blaetter: vec!["X-01".into(), "A-01".into()], kostenstand: STAND.into() }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.uebergaben.pakete[&zweck].entfallen[&Fach::Tragwerk], eintrag);
    p.history(false);
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(auszug.contains("Tragwerk") && !auszug.contains(PERSON) && !auszug.contains(GRUND), "{auszug}");

    // Das Paket nennt das Fach, die Begründung und die Person.
    assert_eq!(ergebnis(&p, zweck).punkte, vec![]);
    let pfad = ausgeben(&mut p, zweck, &quelle, &ziel).unwrap();
    let b = empfang::pruefen(&pfad).unwrap();
    assert_eq!(b.fehler, Vec::<String>::new());
    let x = &b.manifest.entfallen;
    assert_eq!((x.len(), x[0].fach, x[0].grund.as_str(), x[0].person.as_str()), (1, Fach::Tragwerk, GRUND, PERSON));
    assert!(b.manifest.freigaben.iter().all(|f| f.bereich != "Tragwerk"));
    let text = std::fs::read_to_string(pfad.join("Uebersicht.txt")).unwrap();
    assert!(text.contains("Entfallene Fächer") && text.contains(GRUND), "{text}");
    // Wer den Eintrag im Verzeichnis entfernt, widerspricht der Projektkopie.
    manifest_aendern(&pfad, |v| drop(v.as_object_mut().unwrap().remove("entfallen")));
    assert_eq!(empfang::pruefen(&pfad).unwrap().fehler, ["Die entfallenen Fächer passen nicht zur Projektkopie."]);

    // Kommt später ein Tragwerksstand dazu, hebt der Eintrag nichts auf.
    p.book.tragwerksstand = mit_tragwerk;
    let e = ergebnis(&p, zweck);
    assert!(hat(&e, Art::Freigabe, Ort::Hier, "Als entfallen eingetragen"), "{}", e.meldung());
    assert!(ausgeben(&mut p, zweck, &quelle, &ziel).is_err());
    let schritte = p.back.len();
    entfall::zuruecknehmen(&mut p, zweck, Fach::Tragwerk, klick()).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert_eq!(ergebnis(&p, zweck).punkte, vec![]);
    assert!(entfall::zuruecknehmen(&mut p, zweck, Fach::Tragwerk, klick()).is_err());
    // Ein Fach, das nicht zum Zweck gehört, macht die Angaben ungültig.
    let z = p.book.uebergaben.pakete.get_mut(&zweck).unwrap();
    z.entfallen.insert(Fach::Hauslage, eintrag);
    assert!(p.book.uebergaben.pruefe().is_err());
}

/// Abnahme PLN-12: Das Archiv wird anhand des Verzeichnisses geprüft.
#[test]
fn nachtraeglich_veraenderte_dateien_fallen_auf() {
    let o = Ordner::neu();
    let (mut p, quelle) = fertig(&o, true);
    let pfad = ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &o.unter("ziel")).unwrap();
    drop(p);
    let mut n = 0;
    let mut fall = |aendern: &dyn Fn(&Path)| -> R<Befund> {
        n += 1;
        let d = o.unter(&format!("fall-{n}"));
        uebertragen(&pfad, &d);
        aendern(&d);
        empfang::pruefen(&d)
    };
    let gut = fall(&|_| {}).unwrap();
    assert!(gut.fehler.is_empty() && gut.projekt().is_some());

    // Ein geändertes Byte bei gleicher Länge, danach eine längere Datei.
    let b = fall(&|d| {
        let f = d.join("Kosten.csv");
        let mut v = std::fs::read(&f).unwrap();
        *v.last_mut().unwrap() ^= 1;
        std::fs::write(f, v).unwrap();
    })
    .unwrap();
    assert_eq!(b.fehler, ["Kosten.csv wurde nach der Ausgabe verändert (Kosten)."]);
    assert!(b.projekt().is_none());
    let b = fall(&|d| {
        let f = d.join("Blatt-X-01-Index-A.pdf");
        let mut v = std::fs::read(&f).unwrap();
        v.push(b'\n');
        std::fs::write(f, v).unwrap();
    })
    .unwrap();
    assert_eq!(b.fehler, ["Blatt-X-01-Index-A.pdf wurde nach der Ausgabe verändert (Blatt)."]);
    let b = fall(&|d| std::fs::remove_file(d.join("Mengen.csv")).unwrap()).unwrap();
    assert_eq!(b.fehler, ["Mengen.csv fehlt (Mengen)."]);
    // Eine zusätzliche Datei ist kein Fehler, wird aber genannt.
    let b = fall(&|d| std::fs::write(d.join("Notiz.txt"), "x").unwrap()).unwrap();
    assert!(b.fehler.is_empty() && b.hinweise[0].contains("Notiz.txt"));

    // Ein geändertes Verzeichnis: Die Projektkopie widerspricht dem Index, die
    // Prüfsumme ist nicht mehr die des Absenders.
    let b = fall(&|d| manifest_aendern(d, |v| v["blaetter"][0]["index"] = json!("B"))).unwrap();
    assert!(b.fehler.iter().any(|t| t.contains("Im Paket Index B, in der Projektkopie Index A")), "{:?}", b.fehler);
    assert_ne!(b.summe, gut.summe);
    let b = fall(&|d| manifest_aendern(d, |v| v["ausgabe"]["nummer"] = json!(7))).unwrap();
    assert!(b.fehler.iter().any(|t| t.contains("Ausgabe 07")));
    // Eine Angabe, die sich nirgends gegenprüfen lässt, zeigt nur die Prüfsumme.
    let b = fall(&|d| manifest_aendern(d, |v| v["geprueft"] = json!("Jemand anders"))).unwrap();
    assert!(b.fehler.is_empty() && b.summe != gut.summe);
    // Namen mit Pfad werden nicht gelesen.
    for name in ["../Kosten.csv", "C:\\Kosten.csv", "/etc/hosts", ".versteckt", "Manifest.json"] {
        let b = fall(&|d| manifest_aendern(d, |v| v["dateien"][0]["name"] = json!(name)));
        assert!(b.unwrap_err().contains("unzulässige Einträge"), "{name}");
    }

    // Kein Paket, beschädigtes Verzeichnis, andere Fassung, andere Art.
    assert!(empfang::pruefen(&o.unter("nichts")).unwrap_err().contains("kein Übergabepaket"));
    assert!(empfang::pruefen(&quelle).unwrap_err().contains("Planbuch"));
    assert!(fall(&|d| std::fs::write(d.join("Manifest.json"), "{").unwrap()).unwrap_err().contains("beschädigt"));
    assert!(fall(&|d| manifest_aendern(d, |v| v["schema"] = json!(2))).unwrap_err().contains("Programmversion"));
}

#[test]
fn genehmigung_braucht_die_freigegebene_hauslage() {
    let o = Ordner::neu();
    // Ohne Grundstück.
    let mut p = Box::new(planbuch::probe());
    planbuch::ausgeben(&mut p, &o.unter("planbuch"), &[]).unwrap();
    kostenstand(&mut p, STAND);
    zusammenstellen(&mut p, Zweck::Genehmigung, STAND);
    let e = ergebnis(&p, Zweck::Genehmigung);
    assert!(hat(&e, Art::Freigabe, Ort::Grundstueck, "Baugrundstück"), "{}", e.meldung());
    assert_eq!(e.punkte.len(), 1, "{}", e.meldung());
    // Ein Umbau im Bestand kommt mit Begründung ohne Hauslage aus.
    let grund = "Umbau im Bestand, die Lage bleibt gleich";
    entfall::eintragen(&mut p, Zweck::Genehmigung, Fach::Hauslage, grund, PERSON, Bestaetigung::test()).unwrap();
    assert_eq!(ergebnis(&p, Zweck::Genehmigung).punkte, vec![]);

    // Erfundenes Grundstück mit freigegebener Lage aus LAND-04.
    // Gezeichnet ist erst eine einzelne Mauer, das Haus steht nur als Studie.
    let waende: Vec<_> = p.doc.items.iter().filter(|i| i.kind == Kind::Wall).cloned().collect();
    let mut p = crate::grundstueck::auflagen::tests::freigegebene_lage();
    p.doc.items = vec![waende[0].clone()];
    p.book.sheets = planbuch::entwurf(&p.book);
    let v = crate::leistungsverzeichnis::auftrag::aus_modell(&p.doc, &p.book);
    let stand = Stand::mit_kosten(STAND, "2026-12-29", &v, &p.book, None);
    p.book.costs.leistungen.staende.push(stand);
    let quelle = planbuch::ausgeben(&mut p, &o.unter("planbuch"), &[]).unwrap();
    zusammenstellen(&mut p, Zweck::Genehmigung, STAND);
    let e = ergebnis(&p, Zweck::Genehmigung);
    assert_eq!(e.punkte, vec![], "{}", e.meldung());
    assert_eq!((e.freigaben.len(), e.freigaben[0].person.as_str()), (1, "Erika Muster"));
    let pfad = ausgeben(&mut p, Zweck::Genehmigung, &quelle, &o.unter("ziel")).unwrap();
    assert_eq!(empfang::pruefen(&pfad).unwrap().fehler, Vec::<String>::new());
    // Sobald ein Haus gezeichnet ist, genügt die Freigabe einer Studie nicht.
    let mauer = std::mem::replace(&mut p.doc.items, waende);
    assert!(hat(&ergebnis(&p, Zweck::Genehmigung), Art::Freigabe, Ort::Grundstueck, "Gezeichnetes Gebäude"));
    p.doc.items = mauer;
    // Nach einer Änderung der Auflagen gilt die Freigabe nicht mehr.
    p.book.site.grundstueck.as_mut().unwrap().auflagen.liste.pop();
    assert!(hat(&ergebnis(&p, Zweck::Genehmigung), Art::Freigabe, Ort::Grundstueck, "gilt nach einer Änderung nicht mehr"));
}

/// Von Hand und über den KI-Agenten dieselbe Operation, je ein Schritt.
#[test]
fn zusammenstellung_von_hand_und_ueber_den_agenten() {
    let mut p = Box::new(planbuch::probe());
    p.entry.open = false;
    p.konto.ohne_ki();
    kostenstand(&mut p, STAND);
    let auftrag = json!({"vorgang": "zusammenstellen", "zweck": "ausfuehrung", "blaetter": ["X-01"], "kostenstand": STAND});
    let fall = Fall {
        fach: &FACHAUFTRAG,
        gut: auftrag.clone(),
        unbekannt: json!({"vorgang": "zusammenstellen", "zweck": "ausfuehrung", "blaetter": ["Z-99"], "kostenstand": STAND}),
        stand: |p| p.book.uebergaben.clone(),
    };
    let v = ablauf(&mut p, &fall);
    assert_eq!(v.betroffen, ["Paket Ausführung"]);

    let vorher = p.back.len();
    (FACHAUFTRAG.ausfuehren)(&mut p, &auftrag.to_string()).unwrap();
    let agent = p.book.uebergaben.clone();
    assert_eq!(p.back.len(), vorher + 1);
    p.history(false);
    assert!(p.book.uebergaben.is_empty());
    // Dieselbe Zusammenstellung im Fenster.
    p.uebergabe_oeffnen();
    p.uebergabe_schritt("ausfuehrung").unwrap();
    p.uebergabe_schritt("uebernehmen").unwrap();
    assert_eq!((p.book.uebergaben.clone(), p.back.len()), (agent, vorher + 1));
    let gleich = Vorgang::Zusammenstellen { zweck: Zweck::Ausfuehrung, blaetter: vec![], kostenstand: STAND.into() };
    assert!(gleich.ausfuehren(&mut p).unwrap_err().contains("unverändert"));

    // Die Prüfung ist eine Auskunft. Ausgeben kennt der Fachauftrag nicht.
    let pruefen = json!({"vorgang": "pruefen", "zweck": "ausfuehrung"}).to_string();
    let v = (FACHAUFTRAG.vorschau)(&p, &pruefen).unwrap();
    assert!(v.auskunft && !v.aenderungen.is_empty());
    assert!((FACHAUFTRAG.ausfuehren)(&mut p, &pruefen).is_err());
    assert!((FACHAUFTRAG.vorschau)(&p, &json!({"vorgang": "ausgeben", "zweck": "ausfuehrung"}).to_string()).is_err());
    assert!((FACHAUFTRAG.vorschau)(&p, &json!({"vorgang": "zusammenstellen", "zweck": "bestand", "kostenstand": "Unbekannt"}).to_string()).is_err());
}

#[test]
fn ohne_pakete_bleibt_das_projekt_unveraendert() {
    let mut p = planbuch::probe();
    let text = crate::detail::encode(&p.doc, &p.book);
    assert!(!text.contains("uebergaben"));
    let (d, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(crate::detail::encode(&d, &b), text);
    kostenstand(&mut p, STAND);
    zusammenstellen(&mut p, Zweck::Bestand, STAND);
    let text = crate::detail::encode(&p.doc, &p.book);
    let (_, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(b.uebergaben, p.book.uebergaben);
    // Beschädigte Angaben öffnen sich nicht.
    p.book.uebergaben.pakete.get_mut(&Zweck::Bestand).unwrap().blaetter.clear();
    assert!(p.book.uebergaben.pruefe().is_err());
}

/// Ein neuer Einzelpreis macht einen Kostenstand nicht falsch, eine andere
/// Menge schon.
#[test]
fn kostenstand_gilt_nach_mengen_und_leistungen() {
    let mut p = planbuch::probe();
    kostenstand(&mut p, STAND);
    let alt = p.book.costs.leistungen.staende[0].clone();
    assert_eq!(abweichend(&alt, &alt), Vec::<String>::new());
    let mut preis = alt.clone();
    for x in &mut preis.positionen {
        x.preis = Some(12.5);
        if let Some(typ) = x.schluessel.strip_prefix("typ|") {
            x.schluessel = format!("einzel|{typ}|12.5000");
        }
    }
    assert_eq!(abweichend(&alt, &preis), Vec::<String>::new());
    let mut menge = alt.clone();
    let teil = menge.positionen.iter_mut().flat_map(|x| x.teile.values_mut()).find(|t| t.menge.is_some()).unwrap();
    teil.menge = teil.menge.map(|m| m + 0.01);
    let name = teil.name.clone();
    assert_eq!(abweichend(&alt, &menge), [name]);
    let mut weniger = alt.clone();
    weniger.positionen.pop();
    assert!(!abweichend(&alt, &weniger).is_empty() && !abweichend(&weniger, &alt).is_empty());
}

#[test]
fn bereich_zeichnet_sich_breit_und_schmal() {
    let o = Ordner::neu();
    let (mut p, quelle) = fertig(&o, true);
    let c = Context::default();
    let _ = Plan::new(&c); // lädt die Schriften
    let pfad = ausgeben(&mut p, Zweck::Ausfuehrung, &quelle, &o.unter("ziel")).unwrap();
    p.uebergabe_oeffnen();
    p.uebergabe_schritt("ausfuehrung").unwrap();
    for breite in [1280., 700.] {
        let _ = p.uebergabe_bild(&c, breite);
        p.uebergabe_schritt("pruefen").unwrap();
        let _ = p.uebergabe_bild(&c, breite);
    }
    p.uebergabe_zeigen(empfang::pruefen(&pfad));
    let _ = p.uebergabe_bild(&c, 1280.);
    std::fs::remove_file(pfad.join("Mengen.csv")).unwrap();
    p.uebergabe_zeigen(empfang::pruefen(&pfad));
    let _ = p.uebergabe_bild(&c, 700.);
    p.uebergabe_zeigen(Err("Beispiel".into()));
    let _ = p.uebergabe_bild(&c, 700.);
    assert!(p.uebergabe.open && !p.uebergabe.pending());
    let _: &Manifest = &empfang::pruefen(&pfad).unwrap().manifest;
}
