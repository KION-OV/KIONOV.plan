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
