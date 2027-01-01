//! KI-15 · Abnahme. Die erwarteten Werte stehen in
//! `Plan-Rust/Test/KI-15/Bericht.md`. Antworten und Preise sind erfunden.
use super::{
    koordinator::lagetext,
    lauf::Sprachmodell,
    mappe::Art,
    pruefung::pruefen,
    warteschlange::{Eintrag, Phase, Warteschlange},
    *,
};
use crate::{
    agent::fachauftraege::{finde, lauf::Weg},
    detail::Basis,
    konto::massauftrag::Packet,
    mitrechnung::kosten::tests::{innenputz_ohne_preis, netto_und_offen},
};
use eframe::egui;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        Mutex,
    },
    time::{Duration, Instant},
};

const PREIS: &str = r#"{"preise":[{"nr":1,"kodex":"02.09.01.01.A","grund":"Kalkputz statt Gipsputz."}]}"#;
const DETAIL: &str = r#"{"set":{"projection":60},"reason":"Der Überstand hält Wasser von der Fassade fern.","check":"Wie schließt die Fensterbank an die Laibung an?"}"#;

const WAND: &str = r#"{"set":{"screed":75},"reason":"Der Estrich deckt die Leitungen besser ab.","check":"Passt die Türschwelle zum höheren Boden?"}"#;

/// Sprachmodell mit festen Antworten. Es wartet am Tor und zählt mit.
#[derive(Default)]
struct Modell {
    tor: Arc<AtomicBool>,
    unlesbar: AtomicBool,
    gerade: AtomicUsize,
    hoechstens: AtomicUsize,
    anfragen: Mutex<Vec<Anfrage>>,
}
impl Sprachmodell for Modell {
    fn fragen(&self, a: &Anfrage, h: &Halt) -> R<String> {
        self.hoechstens.fetch_max(self.gerade.fetch_add(1, SeqCst) + 1, SeqCst);
        self.anfragen.lock().unwrap().push(a.clone());
        let frei = warten(&self.tor, h);
        self.gerade.fetch_sub(1, SeqCst);
        frei?;
        let form = &a.0["response_format"]["json_schema"];
        let name = form["name"].as_str().unwrap();
        // Für eine Wand steht kein Fenstermaß zur Wahl.
        let wand = form["schema"]["properties"]["set"]["properties"]["projection"].is_null();
        Ok(match (self.unlesbar.load(SeqCst), name) {
            (true, _) => "Gern, hier ist mein Vorschlag.",
            (_, "Preisluecken") => PREIS,
            (_, "Konstruktionsdetail") if wand => WAND,
            (_, "Konstruktionsdetail") => DETAIL,
            _ => panic!("{name}"),
        }
        .into())
    }
}
fn warten(tor: &AtomicBool, h: &Halt) -> R<()> {
    while !tor.load(SeqCst) {
        h.atempause()?;
        std::thread::sleep(Duration::from_millis(1));
    }
    h.atempause()
}

/// Dritte Rolle, nur für die Prüfung. Sie liest Höhe und Dicke jeder Wand und
/// schlägt eine dickere Sockeldämmung vor.
struct Pruefrolle(Arc<AtomicBool>);
static PRUEFROLLE: Rolle = Rolle {
    name: "pruefrolle",
    titel: "Prüfrolle",
    zustaendig: "Sockel der Wände",
    regeln: "Nur im Test",
    fachauftraege: &["raumbuch"],
    felder: &["walls", "detailauftraege", "types"],
    zeichnung: false,
    antwortform: "Keine",
};
const SOCKEL: f32 = 160.;
fn sockel(id: u32) -> Operation {
    Arc::new(move |p: &mut Plan| {
        let mut book = p.book.clone();
        book.walls.get_mut(&id).ok_or("Die Wand fehlt.")?.perimeter = SOCKEL;
        p.try_commit_all(p.doc.clone(), book, false)?;
        Ok("Sockel geändert.".into())
    })
}
fn vorschlag(titel: &str, schritte: Vec<Schritt>) -> Vorschlag {
    Vorschlag {
        bilder: Vec::new(),
        titel: titel.into(),
        gruppe: "Sockel".into(),
        grund: "Prüfung".into(),
        belege: vec![Beleg::Annahme("erfunden".into())],
        fragen: vec![],
        zeilen: vec![],
        schritte,
        bezug: None,
        aendern: None,
    }
}
impl Arbeitsquelle for Pruefrolle {
    fn aufgaben(&self, l: &Lage, _: &Halt) -> R<Vec<Aufgabe>> {
        let offen = l.stand.book.walls.iter().filter(|(_, s)| s.perimeter != SOCKEL);
        Ok(offen.map(|(id, _)| aufgabe(&format!("sockel/{id}"), &[], false)).collect())
    }
}
impl Fachrolle for Pruefrolle {
    fn rolle(&self) -> &'static Rolle {
        &PRUEFROLLE
    }
    fn gelesen(&self, l: &Lage, a: &Aufgabe, _: Option<u32>) -> R<Option<Gelesen>> {
        let b = Basis::read(&l.stand.doc, wand(a)).ok_or("Die Wand fehlt.")?;
        let m = |mm: f32| format!("{:.3} m", mm / 1000.).replace('.', ",");
        Ok(Some(Gelesen::from([("Wandhöhe".into(), m(b.wall_height)), ("Wanddicke".into(), m(b.thickness))])))
    }
    fn arbeiten(&self, _: &Lage, a: &Aufgabe, _: Option<&str>, h: &Halt) -> R<Arbeit> {
        warten(&self.0, h)?;
        Ok(Arbeit::Vorschlag(vorschlag(&a.was, vec![Schritt::Operation(sockel(wand(a)))])))
    }
    fn auswerten(&self, _: &Lage, _: &Aufgabe, _: &[String], _: &Halt) -> R<Vorschlag> {
        unreachable!()
    }
}
fn wand(a: &Aufgabe) -> u32 {
    a.schluessel.rsplit('/').next().unwrap().parse().unwrap()
}
fn aufgabe(schluessel: &str, abhaengig_von: &[&str], sperrt_blatt: bool) -> Aufgabe {
    Aufgabe {
        schluessel: schluessel.into(),
        rolle: PRUEFROLLE.name.into(),
        ziel: None,
        was: format!("Aufgabe {schluessel}"),
        abhaengig_von: abhaengig_von.iter().map(|s| s.to_string()).collect(),
        sperrt_blatt,
    }
}

fn aendern(p: &mut Plan, f: impl FnOnce(&mut Doc, &mut crate::detail::Book)) {
    let (mut d, mut b) = (p.doc.clone(), p.book.clone());
    f(&mut d, &mut b);
    p.try_commit_all(d, b, true).unwrap();
}
fn bauteil(d: &mut Doc, id: u32) -> &mut crate::kern::Item {
    d.items.iter_mut().find(|i| i.id == id).unwrap()
}
/// Prüfmodell nach einem Schritt von Hand: Beide Fenster haben 5 cm mehr Brüstung.
fn projekt() -> (Box<Plan>, Arc<Modell>) {
    let (doc, book) = innenputz_ohne_preis();
    let mut p = Box::new(Plan::new(&egui::Context::default()));
    p.load_project(doc, book, "KI-15");
    p.ng.auto = false;
    aendern(&mut p, |d, _| {
        for id in [5, 6] {
            bauteil(d, id).sill = 0.95;
        }
    });
    let modell = Arc::new(Modell::default());
    let l = &mut p.agentenlauf;
    (l.an, l.ruhe, l.parallel) = (true, Duration::from_millis(5), 8);
    l.modell = Some(modell.clone());
    (p, modell)
}
fn mit_pruefrolle() -> (Box<Plan>, Arc<Modell>) {
    let (mut p, m) = projekt();
    let r = Arc::new(Pruefrolle(m.tor.clone()));
    p.agentenlauf.rollen.push(r.clone());
    p.agentenlauf.quellen.push(r);
    (p, m)
}
fn bis(p: &mut Plan, was: &str, f: impl Fn(&Plan) -> bool) {
    let seit = Instant::now();
    loop {
        p.agentenlauf_takt(None);
        if f(p) {
            return;
        }
        if seit.elapsed() > Duration::from_secs(90) {
            let l = &p.agentenlauf;
            let stand: Vec<_> = l
                .liste
                .eintraege
                .iter()
                .map(|e| format!("{} · {} Läufe · {}", e.aufgabe.schluessel, e.laeufe, lagetext(&l.liste, e)))
                .collect();
            panic!("{was}: {stand:#?} {:?}", l.fehler);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn ruhig(p: &mut Plan) {
    bis(p, "Zur Ruhe kommen", |p| p.agentenlauf.ruhig(p.modellrevision()));
}
fn eintrag<'a>(p: &'a Plan, s: &str) -> &'a Eintrag {
    p.agentenlauf.liste.finde(s).unwrap_or_else(|| panic!("{s} fehlt"))
}
/// Schlüssel, Läufe und Nummer aller Einträge.
fn stand(p: &Plan) -> BTreeMap<String, (u32, u64)> {
    p.agentenlauf.liste.eintraege.iter().map(|e| (e.aufgabe.schluessel.clone(), (e.laeufe, e.nummer))).collect()
}
fn kostenschluessel(p: &Plan) -> String {
    stand(p).into_keys().find(|s| s.starts_with("kosten/")).expect("Preislücke")
}

#[test]
fn wand_aendern_waehrend_drei_rollen_arbeiten() {
    let (mut p, m) = mit_pruefrolle();
    // Alle sieben Aufgaben haben begonnen und warten am Tor.
    bis(&mut p, "Drei Rollen arbeiten", |p| {
        let l = &p.agentenlauf.liste.eintraege;
        let fragen = l.iter().filter(|e| matches!(e.phase, Phase::Anfragen(_))).count();
        l.len() == 7 && l.iter().all(|e| e.laeufe == 1) && fragen == 3 && m.gerade.load(SeqCst) == 1
    });
    assert_eq!(p.agentenlauf.statustext(true), "3 Agenten arbeiten");
    let schritte = p.back.len();
    // A · Von Hand
    aendern(&mut p, |d, _| bauteil(d, 1).height = 2.8);
    bis(&mut p, "Abgleich", |p| p.agentenlauf.abgeglichen(p.modellrevision()));
    m.tor.store(true, SeqCst);
    ruhig(&mut p);
    let a = stand(&p);
    let kosten = kostenschluessel(&p);
    let laeufe: BTreeMap<&str, u32> = a.iter().map(|(s, (l, _))| (s.as_str(), *l)).collect();
    let soll = BTreeMap::from([
        (kosten.as_str(), 1),
        ("detail/5", 2),
        ("detail/6", 1),
        ("sockel/1", 2),
        ("sockel/2", 1),
        ("sockel/3", 1),
        ("sockel/4", 1),
    ]);
    assert_eq!(laeufe, soll);
    for s in a.keys() {
        let e = eintrag(&p, s);
        assert!(e.vorschlag().is_some(), "{s}: {:?}", e.frage());
        let neu = e.anlass.as_deref().is_some_and(|t| t.contains("Wandhöhe 2,600 m → 2,800 m"));
        assert_eq!(neu, ["detail/5", "sockel/1"].contains(&s.as_str()), "{s}: {:?}", e.anlass);
    }
    assert_eq!(p.agentenlauf.statustext(true), "Agenten bereit · 7 Vorschläge");
    assert_eq!(p.agentenlauf.statustext(false), "7 Vorschläge");
    // Am Projekt hat nur die Person etwas geändert.
    assert_eq!(p.back.len(), schritte + 1);
    assert!(p.back.iter().all(|s| s.agent.is_none()));
    assert_eq!(bauteil(&mut p.doc, 1).height, 2.8);
    assert_eq!(m.hoechstens.load(SeqCst), 1, "Anfragen laufen nacheinander");

    // C · Eine Änderung ohne Bezug
    let benennen = r#"{"auftrag":"benennen","raeume":[{"geschoss":0,"raum":{"punkt":{"x":2.5,"y":2.0}},"name":"Stube"}]}"#;
    (finde("raumbuch").unwrap().ausfuehren)(&mut p, benennen).unwrap();
    assert_eq!(p.back.len(), schritte + 2);
    ruhig(&mut p);
    assert_eq!(stand(&p), a);

    // B · Dieselbe Wand noch einmal
    aendern(&mut p, |d, _| bauteil(d, 1).height = 2.9);
    ruhig(&mut p);
    let b = stand(&p);
    assert_eq!(b, a, "kein dritter Lauf");
    for s in a.keys() {
        let e = eintrag(&p, s);
        if ["detail/5", "sockel/1"].contains(&s.as_str()) {
            let f = e.frage().unwrap_or_else(|| panic!("{s} ist keine Frage"));
            assert!(f.contains("Wandhöhe 2,800 m → 2,900 m"), "{f}");
        } else {
            assert!(e.vorschlag().is_some(), "{s}");
        }
    }
    assert_eq!(p.agentenlauf.statustext(true), "Agenten bereit · 5 Vorschläge · 2 offene Fragen");
    p.agentenlauf.liste.erneut("detail/5");
    ruhig(&mut p);
    assert!(eintrag(&p, "detail/5").vorschlag().is_some());
    assert_eq!(eintrag(&p, "detail/5").laeufe, 1);
}

#[test]
fn gruppe_aus_zwei_fachbereichen_ist_ein_schritt() {
    let (mut p, m) = projekt();
    m.tor.store(true, SeqCst);
    ruhig(&mut p);
    let vorher = stand(&p);
    assert_eq!(vorher.len(), 3);
    let kosten = kostenschluessel(&p);
    let ueberstand = |p: &Plan| p.book.spec(&Basis::read(&p.doc, 5).unwrap()).projection;
    let (doc, book, n) = (p.doc.clone(), p.book.clone(), p.back.len());
    assert_eq!((netto_und_offen(&p), ueberstand(&p)), ((1_145_584, 4), 45.));

    p.agenten_uebernehmen(&[kosten.clone(), "detail/5".into()]).unwrap();
    assert_eq!(p.back.len(), n + 1);
    let schritt = p.back.last().unwrap();
    assert_eq!(schritt.agent.as_deref(), Some("Agenten Konstruktion und Kosten · 2 Vorschläge"));
    assert_eq!(schritt.revisions[1], p.revision.current());
    assert_eq!((netto_und_offen(&p), ueberstand(&p)), ((1_235_938, 0), 60.));
    let (doc2, book2) = (p.doc.clone(), p.book.clone());
    ruhig(&mut p);
    assert_eq!(stand(&p).into_keys().collect::<Vec<_>>(), ["detail/6"]);

    // Zurück in einem Schritt. Beide Vorschläge liegen wieder vor, ohne neuen Lauf.
    p.history(false);
    assert_eq!(p.back.len(), n);
    assert!(p.doc == doc && p.book == book, "Rücknahme stellt nicht alles her");
    assert_eq!((netto_und_offen(&p), ueberstand(&p)), ((1_145_584, 4), 45.));
    ruhig(&mut p);
    assert_eq!(stand(&p), vorher);
    assert!(p.agentenlauf.liste.eintraege.iter().all(|e| e.vorschlag().is_some()));

    // Wiederholen
    p.history(true);
    assert!(p.doc == doc2 && p.book == book2, "Wiederholen stellt nicht alles her");
    assert_eq!((netto_und_offen(&p), ueberstand(&p)), ((1_235_938, 0), 60.));
    ruhig(&mut p);
    assert_eq!(stand(&p).into_keys().collect::<Vec<_>>(), ["detail/6"]);
}

#[test]
fn uebernommenes_detail_dient_als_vorlage() {
    let (mut p, m) = projekt();
    m.tor.store(true, SeqCst);
    ruhig(&mut p);
    p.agenten_uebernehmen(&["detail/5".into()]).unwrap();
    ruhig(&mut p);
    let gefragt = || m.anfragen.lock().unwrap().len();
    let vorher = gefragt();
    p.agentenlauf.liste.erneut("detail/6");
    ruhig(&mut p);
    let v = eintrag(&p, "detail/6").vorschlag().unwrap();
    assert_eq!(v.bezug, Some(5));
    assert_eq!(v.belege, [Beleg::Quelle("Übernommenes Detail F-05 in diesem Projekt".into())]);
    let z = v.zeilen.iter().find(|z| z.vorher.as_deref() == Some("45 mm")).expect("Überstand");
    assert_eq!(z.nachher.as_deref(), Some("60 mm"));
    assert_eq!(gefragt(), vorher, "dafür ist keine Anfrage nötig");
    // Ändert sich die Vorlage, beginnt auch F-06 neu.
    aendern(&mut p, |_, b| b.windows.get_mut(&5).unwrap().projection = 70.);
    ruhig(&mut p);
    let e = eintrag(&p, "detail/6");
    assert_eq!(e.laeufe, 2);
    assert!(e.anlass.as_ref().unwrap().contains("Vorlage F-05"), "{:?}", e.anlass);
    assert!(e.vorschlag().unwrap().zeilen.iter().any(|z| z.nachher.as_deref() == Some("70 mm")));
}

#[test]
fn fehler_in_einer_gruppe_laesst_alles_unveraendert() {
    let (mut p, _) = projekt();
    aendern(&mut p, |d, _| bauteil(d, 2).height = 2.7);
    p.history(false);
    let (doc, book) = (p.doc.clone(), p.book.clone());
    let (zurueck, wieder, stand) = (p.back.len(), p.future.len(), p.revision.current());
    let erster = sockel(1);
    let r = p.gemeinsam("Zwei Schritte", |p| {
        erster(p)?;
        assert_eq!(p.book.walls[&1].perimeter, SOCKEL);
        Err::<(), _>("Der zweite Schritt passt nicht.".into())
    });
    assert_eq!(r.unwrap_err(), "Der zweite Schritt passt nicht.");
    assert!(p.doc == doc && p.book == book);
    assert_eq!((p.back.len(), p.future.len(), p.revision.current()), (zurueck, wieder, stand));
    // Wiederholen geht danach wie zuvor.
    p.history(true);
    assert_eq!(bauteil(&mut p.doc, 2).height, 2.7);
    // Ohne Wirkung entsteht kein leerer Schritt.
    let n = p.back.len();
    assert!(p.gemeinsam("Nichts", |_| Ok(())).is_err());
    assert_eq!(p.back.len(), n);
}

/// Wand im Obergeschoss, während das Erdgeschoss geöffnet ist.
#[test]
fn wandanschluss_auf_einem_anderen_geschoss() {
    let (_, m) = projekt();
    let mut p = Box::new(Plan::new(&egui::Context::default()));
    p.sample_house();
    p.ng.auto = false;
    let (oben, id) = {
        let h = p.book.house.as_ref().unwrap();
        let frei = |d: &Doc, w: &crate::kern::Item| {
            w.kind == crate::kern::Kind::Wall && w.thick > 0.2 && !d.items.iter().any(|i| i.host == w.id && i.kind == crate::kern::Kind::Window)
        };
        (1..h.levels.len())
            .find_map(|ix| {
                let mut d = p.doc.clone();
                h.clone().switch(&mut d, ix);
                d.items.iter().find(|w| frei(&d, w)).map(|w| (ix, w.id))
            })
            .expect("Wand ohne Fenster")
    };
    assert!(p.switch_floor(oben));
    aendern(&mut p, |d, _| bauteil(d, id).height -= 0.05);
    assert!(p.switch_floor(0));
    m.tor.store(true, SeqCst);
    let l = &mut p.agentenlauf;
    (l.an, l.ruhe) = (true, Duration::from_millis(5));
    l.modell = Some(m.clone());
    ruhig(&mut p);
    let s = format!("detail/{id}");
    // Im Beispiel fehlt noch der Wandaufbau. Erst nach der Eingabe darf der Anschluss starten.
    assert!(p.agentenlauf.liste.finde(&s).is_none());
    let dicke = Basis::read(&p.book.house.as_ref().unwrap().levels[oben].plan, id).unwrap().thickness;
    aendern(&mut p, |_, b| {
        b.walls.insert(id, crate::detail::Spec::for_wall(dicke));
    });
    ruhig(&mut p);
    let e = eintrag(&p, &s);
    assert_eq!(e.aufgabe.ziel, Some((oben, id)));
    let v = e.vorschlag().unwrap_or_else(|| panic!("{:?}", e.frage()));
    assert!(v.zeilen.iter().any(|z| z.nachher.as_deref() == Some("75 mm")), "{:?}", v.zeilen);
    let (doc, book) = (p.doc.clone(), p.book.clone());
    p.agenten_uebernehmen(&[s]).unwrap();
    assert_eq!(p.book.index(), 0, "das geöffnete Geschoss bleibt");
    assert!((p.book.house.as_ref().unwrap().levels[oben].plate.screed - 0.075).abs() < 1e-9);
    p.history(false);
    assert!(p.doc == doc && p.book == book);
}

/// „Ändern“ öffnet den Vorschlag als Entwurf. Am Projekt ändert sich nichts.
#[test]
fn vorschlag_laesst_sich_im_editor_aendern() {
    let (mut p, m) = projekt();
    m.tor.store(true, SeqCst);
    ruhig(&mut p);
    let (doc, book) = (p.doc.clone(), p.book.clone());
    let oeffnen = |p: &Plan, s: &str| eintrag(p, s).vorschlag().unwrap().aendern.clone().unwrap();
    let kosten = kostenschluessel(&p);
    oeffnen(&p, &kosten)(&mut p).unwrap();
    assert!(p.costs.open);
    p.costs.open = false;
    oeffnen(&p, "detail/5")(&mut p).unwrap();
    assert!(p.ng.open && p.ng.id == 5);
    assert_eq!((p.ng.drafts[&5].was.projection, p.ng.drafts[&5].spec.projection), (45., 60.));
    assert!(p.doc == doc && p.book == book);
    // Ab jetzt bearbeitet die Detailansicht das Fenster, nicht mehr die Mappe.
    ruhig(&mut p);
    assert!(p.agentenlauf.liste.finde("detail/5").is_none());
}

fn lage(p: &Plan) -> Lage {
    Lage::neu(Modellstand { doc: p.doc.clone(), book: p.book.clone(), revision: p.modellrevision() }, Default::default())
}

#[test]
fn pruefschritt_weist_unpassende_vorschlaege_ab() {
    let (p, _) = projekt();
    let l = lage(&p);
    let h = Halt::default();
    let op = |f: fn(&mut Plan) -> R<String>| vec![Schritt::Operation(Arc::new(f) as Operation)];
    let fehler = |s: Vec<Schritt>| pruefen(&l, &PRUEFROLLE, vorschlag("Probe", s), &h).err().expect("abgelehnt");
    assert!(pruefen(&l, &PRUEFROLLE, vorschlag("Probe", vec![Schritt::Operation(sockel(1))]), &h).is_ok());
    assert!(fehler(vec![]).contains("keine Änderung"));
    assert!(fehler(op(|_| Ok(String::new()))).contains("ändert sich nichts"));
    // Der Name des Projekts gehört nicht zu dieser Rolle.
    let fremd = fehler(op(|p| {
        let mut b = p.book.clone();
        b.windows.insert(5, b.spec(&Basis::read(&p.doc, 5).unwrap()));
        p.try_commit_all(p.doc.clone(), b, false).map(|_| String::new())
    }));
    assert!(fremd.contains("windows") && fremd.contains("Prüfrolle"), "{fremd}");
    let zeichnung = fehler(op(|p| {
        let mut d = p.doc.clone();
        bauteil(&mut d, 1).height = 3.;
        p.try_commit_all(d, p.book.clone(), false).map(|_| String::new())
    }));
    assert!(zeichnung.contains("Zeichnung"), "{zeichnung}");
    let auftrag = |name| vec![Schritt::Fachauftrag { name, json: "{}".into() }];
    assert!(fehler(auftrag("baukosten")).contains("gehört nicht zur Rolle"));
    // Ein erlaubter Fachauftrag läuft über das Verzeichnis. Räume darf die
    // Prüfrolle aber nicht ändern.
    let benennen = r#"{"auftrag":"benennen","raeume":[{"geschoss":0,"raum":{"punkt":{"x":2.5,"y":2.0}},"name":"Stube"}]}"#;
    let raum = fehler(vec![Schritt::Fachauftrag { name: "raumbuch", json: benennen.into() }]);
    assert!(raum.contains("rooms"), "{raum}");
}

#[test]
fn unlesbare_antwort_wird_nach_zwei_laeufen_zur_frage() {
    let (mut p, m) = projekt();
    m.tor.store(true, SeqCst);
    m.unlesbar.store(true, SeqCst);
    ruhig(&mut p);
    assert!(p.agentenlauf.liste.eintraege.iter().all(|e| e.laeufe == 2 && e.frage().is_some()));
    let anfragen = m.anfragen.lock().unwrap().clone();
    assert_eq!((anfragen.len(), m.hoechstens.load(SeqCst)), (6, 1));
    // Jede Anfrage, auch mit Korrektur, passt unverändert in die Freigabe.
    for a in &anfragen {
        let k = a.0["messages"][1]["content"].as_str().unwrap();
        Packet::from_numbers(&a.0, "agentenmappe".into()).unwrap_or_else(|e| panic!("{} Bytes: {e}", k.len()));
    }
    assert_eq!(anfragen.iter().filter(|a| a.0.to_string().contains("Korrektur nötig")).count(), 3);
}

/// Weitere Quelle, wie sie die Offenliste aus KI-16 später stellt.
struct Fremd;
impl Arbeitsquelle for Fremd {
    fn aufgaben(&self, _: &Lage, _: &Halt) -> R<Vec<Aufgabe>> {
        let a = |s: &str, rolle: &str, vor: &[&str]| Aufgabe { rolle: rolle.into(), ..aufgabe(s, vor, false) };
        Ok(vec![
            a("detail/5", "konstruktion", &["detail/6"]),
            a("detail/Kennung/sturz", "konstruktion", &[]),
            a("kosten/unbekannt", "kosten", &[]),
            a("raum/1", "ausbau", &[]),
        ])
    }
}
#[test]
fn weitere_quelle_ergaenzt_ohne_zu_stoeren() {
    let (mut p, m) = projekt();
    p.agentenlauf.quellen.push(Arc::new(Fremd));
    m.tor.store(true, SeqCst);
    ruhig(&mut p);
    // Gleiche Schlüssel fallen zusammen, unbekannte Punkte bleiben außen vor.
    assert_eq!((stand(&p).len(), p.agentenlauf.fehler.as_deref()), (3, None));
    let e = eintrag(&p, "detail/5");
    assert!(e.laeufe == 0 && lagetext(&p.agentenlauf.liste, e).starts_with("Wartet auf: F-06"));
    p.agenten_uebernehmen(&["detail/6".into()]).unwrap();
    ruhig(&mut p);
    assert!(eintrag(&p, "detail/5").vorschlag().is_some(), "beginnt, sobald F-06 erledigt ist");
}

#[test]
fn abgelehnt_kommt_erst_mit_anderen_werten_wieder() {
    let (mut p, m) = projekt();
    m.tor.store(true, SeqCst);
    ruhig(&mut p);
    let kosten = kostenschluessel(&p);
    p.agentenlauf.liste.ablehnen(&kosten);
    p.agentenlauf.liste.ablehnen("detail/6");
    aendern(&mut p, |d, _| bauteil(d, 5).sill = 0.93);
    ruhig(&mut p);
    assert_eq!(stand(&p).into_keys().collect::<Vec<_>>(), ["detail/5"]);
    assert_eq!(p.agentenlauf.liste.abgelehnt.len(), 2);
    aendern(&mut p, |d, _| bauteil(d, 6).sill = 1.);
    ruhig(&mut p);
    assert_eq!(stand(&p).into_keys().collect::<Vec<_>>(), ["detail/5", "detail/6"]);
    assert_eq!(p.agentenlauf.liste.abgelehnt.len(), 1);
}

#[test]
fn anhalten_zaehlt_nicht_als_lauf() {
    let (mut p, m) = mit_pruefrolle();
    bis(&mut p, "Beginn", |p| p.agentenlauf.liste.eintraege.iter().filter(|e| e.arbeiter.is_some()).count() >= 5);
    p.agentenlauf.umschalten().unwrap();
    assert!(p.agentenlauf.liste.eintraege.iter().all(|e| e.arbeiter.is_none()));
    assert!(p.agentenlauf.liste.eintraege.iter().filter(|e| matches!(e.phase, Phase::Wartet)).all(|e| e.laeufe == 0));
    assert_eq!(p.agentenlauf.statustext(true), "Agenten angehalten");
    m.tor.store(true, SeqCst);
    for _ in 0..20 {
        p.agentenlauf_takt(None);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(p.agentenlauf.liste.eintraege.iter().all(|e| e.vorschlag().is_none()));
    p.agentenlauf.umschalten().unwrap();
    ruhig(&mut p);
    assert_eq!(stand(&p).len(), 7);
    assert!(p.agentenlauf.liste.eintraege.iter().all(|e| e.vorschlag().is_some() && e.laeufe == 1));
    // Ein anderes Projekt beginnt mit leerer Mappe.
    p.agentenlauf.zuruecksetzen();
    assert!(p.agentenlauf.liste.leer() && p.agentenlauf.an);
}

#[test]
fn ohne_ki_arbeiten_nur_die_regeln() {
    let (mut p, m) = mit_pruefrolle();
    m.tor.store(true, SeqCst);
    p.agentenlauf.modell = None;
    // Gilt für die ganze Prüfung, auch wenn auf dem Rechner ein Modell liegt.
    p.agentenlauf.weg = Some((Instant::now() + Duration::from_secs(3600), Err("KI ist ausgeschaltet.".into())));
    let fertig = |p: &Plan| p.agentenlauf.liste.eintraege.iter().filter(|e| e.vorschlag().is_some()).count() == 4;
    bis(&mut p, "Regeln", |p| fertig(p) && p.agentenlauf.ruhig(p.modellrevision()));
    let wartet = p.agentenlauf.liste.eintraege.iter().filter(|e| matches!(e.phase, Phase::Anfragen(_)));
    assert_eq!(wartet.filter(|e| e.arbeiter.is_none() && e.laeufe == 1).count(), 3);
    assert_eq!(m.anfragen.lock().unwrap().len(), 0);
    assert_eq!(p.agentenlauf.statustext(true), "Agenten warten · 4 Vorschläge");
}

#[test]
fn chatgpt_erhaelt_nichts_vor_der_freigabe() {
    let (mut p, _) = projekt();
    p.agentenlauf.modell = None;
    p.konto = crate::konto::tests::plan().0.konto;
    p.agentenlauf.weg = Some((Instant::now() + Duration::from_secs(3600), Ok(Weg::Freigabe)));
    let bereit = |p: &Plan| {
        let l = &p.agentenlauf;
        l.liste.eintraege.len() == 3
            && l.liste.eintraege.iter().all(|e| e.arbeiter.is_none() && matches!(e.phase, Phase::Anfragen(_)))
    };
    bis(&mut p, "Anfragen stehen fest", bereit);
    // Solange die Mappe geschlossen ist, belegt nichts das Konto.
    p.agentenlauf_takt(None);
    assert_eq!(p.agentenlauf.zur_freigabe(), 0);
    p.agentenlauf.offen = true;
    bis(&mut p, "Vorlage", |p| p.agentenlauf.zur_freigabe() == 3);
    for _ in 0..10 {
        p.agentenlauf_takt(None);
    }
    assert!(!p.agentenlauf.freigabe.laeuft(), "wartet auf die Freigabe");
    assert!(bereit(&p));
}

#[test]
fn abhaengigkeiten_bestimmen_die_reihenfolge() {
    let werte = || Gelesen::from([("Maß".to_owned(), "1".to_owned())]);
    let liste = |l: &[(&str, &[&str], bool)]| l.iter().map(|(s, v, b)| (aufgabe(s, v, *b), werte())).collect::<Vec<_>>();
    let mut w = Warteschlange::default();
    let alle: &[(&str, &[&str], bool)] = &[("a", &[], false), ("b", &["a"], true), ("c", &[], true)];
    assert!(w.abgleichen(liste(alle), &BTreeMap::new()));
    let naechste = |w: &Warteschlange| w.naechste().map(|i| w.eintraege[i].aufgabe.schluessel.clone());
    // Was ein Blatt sperrt, kommt zuerst. b wartet auf a.
    assert_eq!(naechste(&w).as_deref(), Some("c"));
    w.ablehnen("c");
    assert_eq!(naechste(&w).as_deref(), Some("a"));
    assert_eq!(lagetext(&w, w.finde("b").unwrap()), "Wartet auf: Aufgabe a");
    // a ist erledigt, sobald es nicht mehr in der Liste steht.
    w.abgleichen(liste(&alle[1..]), &BTreeMap::new());
    assert_eq!(naechste(&w).as_deref(), Some("b"));
    // Ein Kreis kommt nie an die Reihe und wird zur Frage.
    let mut w = Warteschlange::default();
    w.abgleichen(liste(&[("x", &["y"], false), ("y", &["z"], false), ("z", &["x"], false), ("frei", &[], false)]), &BTreeMap::new());
    assert_eq!(w.eintraege.iter().filter(|e| e.frage().is_some()).count(), 3);
    assert_eq!(naechste(&w).as_deref(), Some("frei"));
}

/// Alle Texte eines Bildes mit ihrer Lage.
fn texte(s: &egui::Shape, aus: &mut Vec<(String, egui::Rect)>) {
    match s {
        egui::Shape::Text(t) => aus.push((t.galley.text().into(), t.visual_bounding_rect())),
        egui::Shape::Vec(v) => v.iter().for_each(|s| texte(s, aus)),
        _ => {}
    }
}
#[test]
fn mappe_zeigt_grund_quelle_und_schaltflaechen() {
    let (mut p, m) = mit_pruefrolle();
    m.tor.store(true, SeqCst);
    ruhig(&mut p);
    let gruppen: Vec<_> =
        p.agentenlauf.gruppen().iter().map(|g| (g.rolle.titel, g.name.clone(), g.art, g.schluessel.len())).collect();
    let geschoss = p.book.level_name(0);
    let soll = [
        ("Kosten", "Fehlende Preise".to_owned(), Art::Vorschlaege, 1),
        ("Konstruktion", format!("Fensterdetails · {geschoss}"), Art::Vorschlaege, 2),
        ("Prüfrolle", "Sockel".to_owned(), Art::Vorschlaege, 4),
    ];
    assert_eq!(gruppen, soll);
    for groesse in [egui::vec2(1440., 900.), egui::vec2(1280., 720.), egui::vec2(720., 720.)] {
        for (rolle, erwartet) in [
            ("kosten", &["Übernehmen", "Quelle", "Kalkputz statt Gipsputz.", "Ändern", "Ablehnen", "Im Plan zeigen"][..]),
            ("konstruktion", &["Gruppe übernehmen", "Annahme", "45 mm  →", "60 mm", "Vor der Übernahme klären", "Nur diesen"][..]),
        ] {
            let c = egui::Context::default();
            // Schriften und Farben der App.
            let _ = Plan::new(&c);
            let name = p.agentenlauf.gruppen().iter().find(|g| g.rolle.name == rolle).unwrap().name.clone();
            p.agentenlauf.wahl = Some((rolle.into(), name));
            p.agentenlauf.offen = true;
            let feld = egui::Rect::from_min_size(egui::Pos2::ZERO, groesse);
            let mut aus = Vec::new();
            for _ in 0..4 {
                let ein = egui::RawInput { screen_rect: Some(feld), ..Default::default() };
                let bild = c.run(ein, |c| {
                    crate::bereich::festlegen(c, feld);
                    p.agentenmappe_ui(c);
                });
                aus.clear();
                bild.shapes.iter().for_each(|s| texte(&s.shape, &mut aus));
            }
            for t in ["Vorschlagsmappe", "Agenten anhalten", "Schließen", "Alle 7 Vorschläge übernehmen"].iter().chain(erwartet) {
                assert!(aus.iter().any(|(x, _)| x.contains(t)), "{groesse:?} {rolle}: „{t}“ fehlt in {aus:#?}");
            }
            for (t, r) in &aus {
                assert!(r.right() <= groesse.x + 1., "{groesse:?}: „{t}“ ragt bis {}", r.right());
            }
            assert!(p.agentenlauf.offen);
        }
    }
}

#[test]
fn fachrollen_mit_projektvorlage_ortung_und_umleitung() -> R<()> {
    use crate::{
        ausbau::{Auftrag, Ort},
        detail::Book,
        kern::Pt,
        raumdaten::RoomBook,
    };
    let c = egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    // Die echten Quellen und Fachprüfungen müssen den Schritt hergeben, einschließlich Rücknahme.
    fn vorschlag(p: &Plan, name: &str) -> R<Vorschlag> {
        let h = Halt::default();
        let mut l = Lage::neu(
            Modellstand {
                doc: p.doc.clone(),
                book: p.book.clone(),
                revision: p.modellrevision(),
            },
            BTreeSet::new(),
        );
        l.werkplan = true;
        l.offen = Arc::new(crate::offenliste::ableiten(&p.doc, &p.book));
        let rolle = werkplan::rollen().find(|r| r.rolle().name == name).unwrap();
        let mut fragen = vec![];
        for a in werkplan::Quelle
            .aufgaben(&l, &h)?
            .into_iter()
            .filter(|a| a.rolle == name)
        {
            assert!(rolle.gelesen(&l, &a, None)?.is_some());
            match rolle.arbeiten(&l, &a, None, &h)? {
                Arbeit::Vorschlag(v) => return pruefen(&l, rolle.rolle(), v, &h),
                Arbeit::Frage(t) => fragen.push((a.schluessel, t)),
                _ => panic!("Die Fachprüfung braucht kein Modell"),
            }
        }
        Err(format!("Kein Vorschlag für {name}: {fragen:?}"))
    }
    let d = crate::beispiel::haus();
    let mut b = Book {
        house: Some(crate::gebaeude::House::new(&d).unwrap()),
        ..Default::default()
    };
    let links = Pt::new(5., 1.6);
    b.rooms = RoomBook::from_labels(&d, &b, &[(links, "Büro".into()), (Pt::new(6.2, 1.6), "Büro".into())])?;
    b.ausbau = Auftrag::Anlegen {
        ebene: 0,
        typ: "FB-01".into(),
        ort: Ort::Raum { punkt: links },
        waende: vec![],
    }
    .anwenden(&d, &b)?
    .0;
    p.load_project(d, b, "BIM-17");
    let v = vorschlag(&p, "ausbau")?;
    pruefung::anwenden(&mut p, &v.schritte)?;
    assert_eq!(p.book.ausbau.liste.len(), 2);
    assert!(p.book.ausbau.liste.values().all(|a| a.typ.id == "FB-01"));
    let d = Doc::default();
    let b = crate::aussenleitungen::beispiel::projekt(&d, &Book::default())?;
    p.load_project(d, b, "LAND-10");
    let v = vorschlag(&p, "technik")?;
    let n = p.book.aussenleitungen.ortungen.len();
    p.gemeinsam("Ortung", |p| pruefung::anwenden(p, &v.schritte))?;
    assert_eq!(p.book.aussenleitungen.ortungen.len(), n + v.schritte.len());
    assert!(p.apply_step(false)?);
    assert_eq!(p.book.aussenleitungen.ortungen.len(), n);
    p.service_sample(&c)?;
    let v = vorschlag(&p, "koordination")?;
    let netz = p.book.network.clone();
    use crate::kollision::{self, Umfang, Zustand};
    let befunde = |p: &Plan| kollision::pruefen(&p.doc, &p.book, Umfang::Alles, &AtomicBool::new(false)).unwrap();
    let vorher = befunde(&p);
    p.gemeinsam("Umleitung", |p| pruefung::anwenden(p, &v.schritte))?;
    let danach = befunde(&p);
    assert_ne!(p.book.network, netz);
    assert!(danach.offen() < vorher.offen());
    assert!(!danach.befunde.iter().any(|b| matches!(b.zustand, Zustand::Angefragt | Zustand::Durchbruch(..))));
    assert!(p.apply_step(false)?);
    assert_eq!(p.book.network, netz);
    Ok(())
}
