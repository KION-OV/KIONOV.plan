//! DET-01 · Abnahmefälle. Alle Beispiele sind synthetisch.
use super::*;
use crate::app::Plan;
use crate::kern::{Doc, Item, Kind, Op, Pt};
use eframe::egui::Context;

/// Raum 6 × 4 m mit 36 cm Außenwänden, einer 10-cm-Trennwand (5) und zwei
/// Fenstern: 10 in Wand 1, 11 in Wand 3.
fn raum() -> Doc {
    let ecken = [(0., 0.), (6., 0.), (6., 4.), (0., 4.)];
    let mut items: Vec<Item> = (0..4)
        .map(|i| {
            let (a, b) = (ecken[i], ecken[(i + 1) % 4]);
            Item {
                id: i as u32 + 1,
                kind: Kind::Wall,
                a: Pt::new(a.0, a.1),
                b: Pt::new(b.0, b.1),
                thick: 0.36,
                height: 2.75,
                ..Item::default()
            }
        })
        .collect();
    items.push(Item {
        id: 5,
        kind: Kind::Wall,
        a: Pt::new(3., 0.18),
        b: Pt::new(3., 3.82),
        thick: 0.10,
        height: 2.75,
        ..Item::default()
    });
    for (id, host, mitte) in [(10, 1, 2.0), (11, 3, 3.0)] {
        let wand = items[host as usize - 1].clone();
        let mut f = Item {
            id,
            kind: Kind::Window,
            host,
            thick: 0.36,
            height: 1.3,
            sill: 0.9,
            ..Item::default()
        };
        f.set_opening_span(&wand, mitte, 1.2);
        items.push(f);
    }
    let d = Doc { items };
    crate::kern::validate(&d).unwrap();
    d
}

fn plan() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.ng.auto = false;
    p.linked = false;
    p.replace(raum(), "DET-01");
    assert!(p.book.detailauftraege.offen.is_empty(), "Laden erzeugt keine Aufträge");
    p
}
fn item(p: &Plan, id: u32) -> Item {
    p.doc.items.iter().find(|i| i.id == id).unwrap().clone()
}
fn breite(p: &mut Plan, id: u32, b: f64) {
    let mut f = item(p, id);
    let wand = item(p, f.host);
    let mitte = {
        let ax = (wand.b - wand.a) * wand.a.dist(wand.b).recip();
        let m = (f.a + f.b) * 0.5 - wand.a;
        m.x * ax.x + m.y * ax.y
    };
    f.set_opening_span(&wand, mitte, b);
    assert!(p.execute(&[Op::Set { item: f }]), "{:?}", p.notice);
}
fn offen(p: &Plan) -> Vec<(u32, Anschluss)> {
    p.book.detailauftraege.offen.iter().map(|o| (o.teil, o.anschluss)).collect()
}

#[test]
fn breiteres_fenster_meldet_fensterbank_und_sturz() {
    let mut p = plan();
    breite(&mut p, 10, 1.4);
    assert_eq!(offen(&p), vec![(10, Anschluss::Fensterbank), (10, Anschluss::Sturz)]);
    let o = p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap();
    assert_eq!(o.gruende(), vec!["Fensterbreite 1,200 m → 1,400 m".to_string()]);
    assert_eq!(o.ausgang_revision + 1, o.revision);
}

#[test]
fn unbeteiligte_aenderungen_loesen_keinen_auftrag_aus() {
    let mut p = plan();
    // Fenster nur in der Wand verschieben: Schnitt aller Anschlüsse gleich.
    assert!(p.execute(&[Op::Move { id: 11, dx: 0.5, dy: 0. }]), "{:?}", p.notice);
    assert_ne!(item(&p, 11), raum().items[6]);
    // Dünne Trennwand verschieben: kein eigener Wandanschluss.
    assert!(p.execute(&[Op::Move { id: 5, dx: 0.4, dy: 0. }]), "{:?}", p.notice);
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));
}

#[test]
fn hoeheres_fenster_betrifft_laibung_und_sturz_aber_nicht_das_andere_fenster() {
    let mut p = plan();
    let mut f = item(&p, 10);
    f.height = 1.5;
    assert!(p.execute(&[Op::Set { item: f }]));
    assert_eq!(offen(&p), vec![(10, Anschluss::Laibung), (10, Anschluss::Sturz)]);
}

#[test]
fn zwei_rasche_aenderungen_und_ruecknahme_liefern_hoechstens_einen_auftrag() {
    let mut p = plan();
    breite(&mut p, 10, 1.4);
    breite(&mut p, 10, 1.6);
    let o = p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap();
    assert_eq!(o.aenderungen, 2);
    assert_eq!(o.gruende(), vec!["Fensterbreite 1,200 m → 1,600 m".to_string()]);
    assert_eq!(p.book.detailauftraege.fuer(10).count(), 2);
    // Händische Rücknahme auf das Ausgangsmaß: nichts mehr zu überarbeiten.
    breite(&mut p, 10, 1.2);
    assert!(offen(&p).is_empty());
    // Rücknahme über den Verlauf stellt das Register mit zurück.
    p.history(false);
    assert_eq!(p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap().aenderungen, 2);
    p.history(false);
    p.history(false);
    assert!(offen(&p).is_empty());
    p.history(true);
    assert_eq!(offen(&p).len(), 2);
}

#[test]
fn geaenderter_wandaufbau_betrifft_wand_und_ihre_fenster() {
    let mut p = plan();
    let b = Basis::read(&p.doc, 1).unwrap();
    let mut s = p.book.spec(&b);
    s.insulation += 20.;
    s.core -= 20.;
    let mut book = p.book.clone();
    book.store(&b, &s);
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    let liste = offen(&p);
    assert!(liste.contains(&(1, Anschluss::Sockel)), "{liste:?}");
    for a in [Anschluss::Fensterbank, Anschluss::Laibung, Anschluss::Sturz] {
        assert!(liste.contains(&(10, a)), "{liste:?}");
    }
    assert!(liste.iter().all(|(t, _)| *t == 1 || *t == 10), "{liste:?}");
    let o = p.book.detailauftraege.finde(10, Anschluss::Laibung).unwrap();
    assert!(o.gruende().iter().any(|g| g.starts_with("Dämmung")), "{:?}", o.gruende());
}

#[test]
fn neue_wand_wird_vorgemerkt_und_beim_loeschen_entfernt() {
    let mut p = plan();
    let neu = Item {
        id: 40,
        kind: Kind::Wall,
        a: Pt::new(0., 6.),
        b: Pt::new(4., 6.),
        thick: 0.30,
        height: 2.75,
        ..Item::default()
    };
    assert!(p.execute(&[Op::Add { item: neu }]), "{:?}", p.notice);
    let o = p.book.detailauftraege.finde(40, Anschluss::Sockel).unwrap();
    assert!(o.neu());
    assert_eq!(o.gruende(), vec!["Neu gezeichnet".to_string()]);
    assert!(p.execute(&[Op::Delete { id: 40 }]));
    assert!(offen(&p).is_empty());
}

#[test]
fn hand_und_agent_verwenden_dieselbe_fachoperation() {
    let mut a = plan();
    let mut b = plan();
    breite(&mut a, 10, 1.4);
    breite(&mut b, 10, 1.4);
    a.detailauftrag(&Befehl::Erledigt { teil: 10, anschluss: "Sturz".into(), durch: Durch::Hand })
        .unwrap();
    let json = r#"{"befehl":"erledigt","teil":10,"anschluss":"sturz","durch":"agent"}"#;
    b.detailauftrag(&Befehl::aus_json(json).unwrap()).unwrap();
    assert_eq!(offen(&a), offen(&b));
    assert_eq!(offen(&a), vec![(10, Anschluss::Fensterbank)]);
    assert_eq!(a.book.detailauftraege.erledigt[0].durch, Durch::Hand);
    assert_eq!(b.book.detailauftraege.erledigt[0].durch, Durch::Agent);
    // Erledigt ist zurücknehmbar.
    a.history(false);
    assert_eq!(offen(&a).len(), 2);
    // Ein unbekannter Anschluss ändert nichts.
    let vorher = b.book.clone();
    assert!(b
        .detailauftrag(&Befehl::Erledigt { teil: 10, anschluss: "Dach".into(), durch: Durch::Agent })
        .is_err());
    assert!(b.book == vorher);
    // Geprüft wird der neue Ausgang: dieselbe Breite erzeugt keinen neuen Auftrag.
    b.detailauftrag(&Befehl::BauteilErledigt { teil: 10, durch: Durch::Hand }).unwrap();
    assert!(offen(&b).is_empty());
    breite(&mut b, 10, 1.2);
    assert_eq!(offen(&b).len(), 2, "Zurück auf 1,20 m ist jetzt selbst eine Änderung");
}

#[test]
fn vorschlag_bleibt_an_seinen_stand_gebunden() {
    let mut p = plan();
    breite(&mut p, 10, 1.4);
    let alt = p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap().stand();
    let vorschlag = |stand: &str| Befehl::Vorschlag {
        teil: 10,
        anschluss: "sturz".into(),
        stand: stand.into(),
        text: "Sturz 1,65 m mit 17,5 cm Auflager".into(),
        durch: Durch::Agent,
    };
    p.detailauftrag(&vorschlag(&alt)).unwrap();
    assert!(p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap().aktueller_vorschlag().is_some());
    // Während der Agent arbeitet, ändert die Hand das Fenster erneut.
    breite(&mut p, 10, 1.6);
    let o = p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap().clone();
    assert!(o.aktueller_vorschlag().is_none());
    assert_eq!(o.veraltet, 1);
    // Die verspätete Antwort zum alten Stand wird abgewiesen.
    let vorher = p.book.clone();
    assert!(p.detailauftrag(&vorschlag(&alt)).unwrap_err().contains("älteren Modellstand"));
    assert!(p.book == vorher);
    p.detailauftrag(&vorschlag(&o.stand())).unwrap();
    let aktuell = p
        .book
        .detailauftraege
        .offen
        .iter()
        .filter(|o| o.aktueller_vorschlag().is_some())
        .count();
    assert_eq!(aktuell, 1, "höchstens ein aktueller Vorschlag");
}

#[test]
fn register_wird_gespeichert_und_geladen() {
    let mut p = plan();
    breite(&mut p, 10, 1.4);
    let text = crate::detail::encode(&p.doc, &p.book);
    let (_, b) = crate::detail::decode(text.as_bytes()).unwrap();
    assert_eq!(b.detailauftraege, p.book.detailauftraege);
    // Ein Projekt ohne Aufträge schreibt keinen Eintrag.
    let leer = crate::detail::encode(&raum(), &Book::default());
    assert!(!leer.contains("detailauftraege"));
}

#[test]
fn uebernommenes_detail_erledigt_die_auftraege_des_bauteils() {
    let mut p = plan();
    breite(&mut p, 10, 1.4);
    let b = Basis::read(&p.doc, 10).unwrap();
    let mut book = p.book.clone();
    let s = book.spec(&b);
    book.history.push(crate::detail::Note {
        origin: vec![],
        suggested: None,
        index: 1,
        id: 10,
        wall: 1,
        changes: vec![],
        request: "Sturz prüfen".into(),
        reason: String::new(),
        check: String::new(),
        ai: false,
        edited: false,
        source: b,
        after: s,
    });
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    assert!(offen(&p).is_empty());
    assert_eq!(p.book.detailauftraege.erledigt.len(), 2);
}

// Zweiter Durchgang: Hintergrundbearbeitung und Agentenkanal.

fn mitarbeiten() -> Plan {
    let mut p = plan();
    p.ng.auto = true;
    p
}

/// Startet für ein Bauteil einen Agentenauftrag auf dem aktuellen Stand,
/// ohne lokales Sprachmodell. Der Sender liefert später die Antwort.
fn agent_starten(p: &mut Plan, id: u32) -> std::sync::mpsc::Sender<Result<crate::detail::Draft, String>> {
    let b = crate::detail::Basis::read(p.book.plan(&p.doc, id), id).unwrap();
    let mut d = crate::detail::Draft::new(&p.book, b);
    d.ai = true;
    d.request = p.auftrag_mit_anschluessen(id, "Fensteranschlüsse auf die neue Breite abstimmen.".into());
    let (tx, rx) = std::sync::mpsc::channel();
    p.ng.queue.retain(|v| *v != id);
    p.ng.briefs.remove(&id);
    if p.ng.auto {
        p.ng.assign_groups(&[id], true);
    }
    p.ng.busy = Some(crate::studio::Work { id, start: std::time::Instant::now(), rx, original: d });
    tx
}
/// Antwort des Agenten: geänderte Überdämmung mit Begründung und Prüfpunkt.
fn antwort(p: &Plan) -> crate::detail::Draft {
    let mut d = p.ng.busy.as_ref().unwrap().original.clone();
    d.spec.overlap = (d.spec.overlap + 20.).min(60.);
    d.suggested = Some(d.spec.clone());
    d.reason = "Überdämmung an die breitere Öffnung angepasst.".into();
    d.check = "Wie schließt die Überdämmung an den Sturz an?".into();
    d
}
fn ankommen(p: &mut Plan, tx: std::sync::mpsc::Sender<Result<crate::detail::Draft, String>>, d: crate::detail::Draft) {
    // Keinen weiteren Auftrag starten: ohne Modell bleibt die Warteschlange stehen.
    p.ng.paused = true;
    tx.send(Ok(d)).unwrap();
    p.watch_details(&Context::default());
    assert!(p.ng.busy.is_none());
}

#[test]
fn hintergrund_plant_nur_geaenderte_anschluesse() {
    let mut p = mitarbeiten();
    // Lage ändern: kein Anschluss betroffen, nichts zu bearbeiten.
    assert!(p.execute(&[Op::Move { id: 11, dx: 0.5, dy: 0. }]));
    assert!(p.ng.queue.is_empty(), "{:?}", p.ng.queue);
    breite(&mut p, 10, 1.4);
    assert_eq!(p.ng.queue, [10]);
    assert!(p.ng.tickets.get(&10).is_some_and(|t| t.automatic));
    // Eine zweite rasche Änderung reiht nicht doppelt ein.
    breite(&mut p, 10, 1.5);
    assert_eq!(p.ng.queue, [10]);
    // Rücknahme durch Eingabe der alten Breite: kein Auftrag, kein Eintrag.
    breite(&mut p, 10, 1.2);
    assert!(offen(&p).is_empty());
    assert!(p.ng.queue.is_empty() && p.ng.briefs.is_empty(), "{:?}", p.ng.queue);
}

#[test]
fn hintergrund_folgt_rueckgaengig_und_geprueftem_anschluss() {
    let mut p = mitarbeiten();
    breite(&mut p, 10, 1.4);
    assert_eq!(p.ng.queue, [10]);
    p.history(false);
    assert!(offen(&p).is_empty() && p.ng.queue.is_empty());
    p.history(true);
    assert_eq!(offen(&p).len(), 2);
    // Neu zu planen ist nur, was sich danach ändert.
    let mut f = item(&p, 11);
    f.height = 1.5;
    assert!(p.execute(&[Op::Set { item: f }]));
    assert_eq!(p.ng.queue, [11]);
    for a in ["laibung", "sturz"] {
        let b = Befehl::Erledigt { teil: 11, anschluss: a.into(), durch: Durch::Hand };
        p.detailauftrag(&b).unwrap();
    }
    assert!(p.ng.queue.is_empty(), "Geprüfte Anschlüsse brauchen keinen Agentenlauf");
}

#[test]
fn ausdruecklicher_auftrag_bleibt_bei_ruecknahme_erhalten() {
    let mut p = mitarbeiten();
    breite(&mut p, 10, 1.4);
    // Von Hand beauftragt: mit eigenem Text und ohne Automatik.
    let mut d = crate::detail::Draft::new(&p.book, crate::detail::Basis::read(&p.doc, 10).unwrap());
    d.request = "Fensterbank mit 50 mm Überstand.".into();
    p.ng.briefs.insert(10, d);
    p.ng.assign_groups(&[10], false);
    breite(&mut p, 10, 1.2);
    assert!(offen(&p).is_empty());
    assert_eq!(p.ng.queue, [10]);
}

#[test]
fn agent_sieht_die_vorgemerkten_anschluesse() {
    let mut p = mitarbeiten();
    assert_eq!(p.auftrag_mit_anschluessen(10, "Prüfen.".into()), "Prüfen.");
    breite(&mut p, 10, 1.4);
    let text = p.auftrag_mit_anschluessen(10, "Prüfen.".into());
    let stand = p.book.detailauftraege.finde(10, Anschluss::Sturz).unwrap().stand();
    assert!(text.starts_with("Prüfen.\n"), "{text}");
    for teil in ["Fensterbank", "Sturz", "Fensterbreite 1,200 m → 1,400 m", &stand[..8]] {
        assert!(text.contains(teil), "{teil} fehlt in {text}");
    }
    assert!(!text.contains("Laibung"));
    // Nicht doppelt anhängen, wenn der Auftrag erneut gestartet wird.
    assert_eq!(p.auftrag_mit_anschluessen(10, text.clone()), text);
}

#[test]
fn agentenvorschlag_wird_an_den_ausgangsstand_gebunden_und_nicht_uebernommen() {
    let mut p = mitarbeiten();
    breite(&mut p, 10, 1.4);
    let vorher = (p.doc.clone(), p.book.windows.clone(), p.book.walls.clone());
    let schritte = p.back.len();
    let tx = agent_starten(&mut p, 10);
    let d = antwort(&p);
    ankommen(&mut p, tx, d);
    for a in [Anschluss::Fensterbank, Anschluss::Sturz] {
        let o = p.book.detailauftraege.finde(10, a).unwrap();
        let v = o.aktueller_vorschlag().expect("Vorschlag am aktuellen Stand");
        assert_eq!(v.durch, Durch::Agent);
        assert!(v.text.contains("Prüfpunkt: Wie schließt"), "{}", v.text);
    }
    // Keine automatische Übernahme: Modell unverändert, Entwurf wartet auf Prüfung.
    assert_eq!((p.doc.clone(), p.book.windows.clone(), p.book.walls.clone()), vorher);
    assert!(p.ng.drafts.get(&10).is_some_and(|d| d.error.is_empty()));
    assert_eq!(p.back.len(), schritte, "Die Antwort verdrängt kein Rückgängig");
    assert_eq!(p.hintergrund_lage(10), Some("Entwurf des Agenten wartet in der Detailprüfung"));
}

#[test]
fn veralteter_agentenvorschlag_wird_verworfen_und_neu_vorgemerkt() {
    let mut p = mitarbeiten();
    breite(&mut p, 10, 1.4);
    let tx = agent_starten(&mut p, 10);
    assert_eq!(p.hintergrund_lage(10), Some("Agent arbeitet am aktuellen Stand"));
    let d = antwort(&p);
    // Während der Agent rechnet, ändert die Hand das Fenster erneut.
    breite(&mut p, 10, 1.5);
    ankommen(&mut p, tx, d);
    assert!(p.book.detailauftraege.offen.iter().all(|o| o.vorschlag.is_none()));
    assert!(!p.ng.drafts.contains_key(&10), "Kein veralteter Entwurf zur Prüfung");
    assert_eq!(p.ng.queue, [10], "Neu für den aktuellen Stand vorgemerkt");
    assert_eq!(p.hintergrund_lage(10), Some("Für den Agenten vorgemerkt"));
}

#[test]
fn veralteter_ausdruecklicher_auftrag_ist_nicht_freigabefaehig() {
    let mut p = plan();
    breite(&mut p, 10, 1.4);
    let tx = agent_starten(&mut p, 10);
    let d = antwort(&p);
    breite(&mut p, 10, 1.5);
    ankommen(&mut p, tx, d);
    assert!(p.book.detailauftraege.offen.iter().all(|o| o.vorschlag.is_none()));
    let e = &p.ng.drafts[&10];
    assert_eq!(e.error, hintergrund::VERALTET);
    assert!(!e.fresh(&p.doc, &p.book));
}

#[test]
fn bildprobe_haengt_nicht_vom_vorigen_schritt_ab() {
    for start in 0..probe::NAMEN.len() {
        let mut p = Plan::new(&Context::default());
        // Ein offener Agentenauftrag aus einem früheren Bild darf nicht stören.
        p.ng.auto = true;
        p.prompt = "Verschiebe 40 cm nach oben".into();
        for ix in start..probe::NAMEN.len() {
            probe::screen(&mut p, ix);
        }
        assert!(p.proposal.is_none() && p.job.is_none());
        let id = p.book.detailauftraege.offen[0].teil;
        assert!(p.book.detailauftraege.fuer(id).count() >= 2, "Start bei {start}");
    }
}
