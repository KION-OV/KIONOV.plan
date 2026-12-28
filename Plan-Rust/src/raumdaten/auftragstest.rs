//! BIM-27 · Raumnamen über den gemeinsamen Auftrag: Raumbuchfenster und
//! KI-Agent ergeben denselben Stand, mehrere Räume sind ein Schritt, ein
//! Fehler verwirft alles. Alle Namen sind frei gewählte Prüfwerte.
use super::auftrag::{Angabe, Auftrag, Bezug};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::kern::{Item, Kind};
use serde_json::json;

fn haus() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_house();
    p
}
/// Zwei Räume nebeneinander, 6 × 4 m und 4 × 4 m auf den Achsen.
fn zeichnung() -> Doc {
    let linien = [
        (0., 0., 10., 0.),
        (10., 0., 10., 4.),
        (10., 4., 0., 4.),
        (0., 4., 0., 0.),
        (6., 0., 6., 4.),
    ];
    let items = linien.iter().enumerate().map(|(i, &(x, y, xx, yy))| Item {
        id: i as u32 + 1,
        kind: Kind::Wall,
        a: Pt::new(x, y),
        b: Pt::new(xx, yy),
        thick: 0.2,
        ..Item::default()
    });
    Doc { items: items.collect() }
}
fn paar() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.replace(zeichnung(), "Zwei Räume");
    p
}
fn stand(p: &Plan) -> RoomBook {
    p.book.rooms.clone()
}
fn im_raum(geschoss: usize, x: f64, y: f64, name: &str) -> Angabe {
    Angabe { name: Some(name.into()), ..Angabe::neu(geschoss, Bezug::Punkt(Pt::new(x, y))) }
}
fn info_bei(p: &Plan, ix: usize, q: Pt) -> Info {
    let raeume = places_auf(&p.doc, &p.book, ix);
    let r = raeume.iter().find(|r| crate::gelaende::contains_path(&r.room.punkte, &[q])).unwrap();
    r.stamp.info.clone()
}

#[test]
fn von_hand_und_ueber_den_ki_agenten_derselbe_stand() {
    // Beide beginnen mit derselben gespeicherten Datei.
    let anfang = paar();
    let start = crate::detail::encode(&anfang.doc, &anfang.book);
    let laden = || {
        let (d, b) = crate::detail::decode(start.as_bytes()).unwrap();
        let mut p = Plan::new(&Context::default());
        p.load_project(d, b, "Zwei Räume");
        p
    };
    let (mut hand, mut agent) = (laden(), laden());
    let vor = (hand.back.len(), agent.back.len());

    let mut ui = RoomUI::default();
    ui.show(&hand.doc, &hand.book, None);
    let n = ui.rows.iter().position(|r| r.room.mitte.x > 6.).unwrap();
    let nummer = ui.rows[n].stamp.info.number.clone();
    ui.select(Choice::Current(n), &hand.book);
    ui.fields = Info { number: "0.12".into(), name: "Labor".into(), usage: "Prüfung".into(), ..ui.fields.clone() };
    ui.auftrag(&hand.doc, &hand.book, false).unwrap().ausfuehren(&mut hand).unwrap();

    let text = json!({"auftrag": "benennen", "raeume": [{"geschoss": 0, "raum": {"nummer": nummer},
        "nummer": "0.12", "name": " Labor ", "nutzung": "Prüfung"}]});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &text.to_string()).unwrap();

    assert_eq!(hand.book.rooms, agent.book.rooms);
    assert_eq!(
        crate::detail::encode(&hand.doc, &hand.book),
        crate::detail::encode(&agent.doc, &agent.book),
        "derselbe gespeicherte Stand"
    );
    assert_eq!((hand.back.len(), agent.back.len()), (vor.0 + 1, vor.1 + 1));
    assert!(hand.ng.stamps && agent.ng.stamps);
    hand.history(false);
    assert!(hand.book.rooms.is_empty());
}

#[test]
fn mehrere_raeume_in_beiden_geschossen_sind_ein_schritt() {
    let mut p = haus();
    let (vorher, vor) = (stand(&p), p.back.len());
    let raeume = vec![im_raum(0, 2., 1., "Büro"), im_raum(0, 2., 6., "Lager"), im_raum(1, 2., 1., "Atelier")];
    let text = Auftrag::Benennen { raeume }.ausfuehren(&mut p).unwrap();
    assert_eq!(text, "3 Räume eingetragen");
    assert_eq!(p.back.len(), vor + 1);
    assert_eq!(p.book.index(), 0, "das aktive Geschoss bleibt");
    for (ix, q, name) in [(0, Pt::new(2., 1.), "Büro"), (0, Pt::new(2., 6.), "Lager"), (1, Pt::new(2., 1.), "Atelier")] {
        assert_eq!(info_bei(&p, ix, q).name, name);
    }
    // Nicht genannte Angaben bleiben, auch die zuvor gesetzte Nutzung.
    let nutzung = |t: &str| Angabe { nutzung: Some(t.into()), ..Angabe::neu(0, Bezug::Punkt(Pt::new(2., 1.))) };
    Auftrag::Benennen { raeume: vec![nutzung("Arbeiten")] }.ausfuehren(&mut p).unwrap();
    Auftrag::Benennen { raeume: vec![im_raum(0, 2., 1., "Kanzlei")] }.ausfuehren(&mut p).unwrap();
    let i = info_bei(&p, 0, Pt::new(2., 1.));
    assert_eq!((i.name.as_str(), i.usage.as_str()), ("Kanzlei", "Arbeiten"));
    for _ in 0..3 {
        p.history(false);
    }
    assert!(stand(&p) == vorher);
}

#[test]
fn ein_fehler_verwirft_den_ganzen_auftrag() {
    let mut p = paar();
    Auftrag::Benennen { raeume: vec![im_raum(0, 2., 2., "Halle")] }.ausfuehren(&mut p).unwrap();
    let (vorher, schritte) = (stand(&p), p.back.len());
    let gut = || im_raum(0, 8., 2., "Labor");
    let nummer = |x: f64, n: &str| Angabe { nummer: Some(n.into()), ..Angabe::neu(0, Bezug::Punkt(Pt::new(x, 2.))) };
    let faelle = [
        (vec![gut(), im_raum(0, 30., 2., "Außen")], "X 30,00 · Y 2,00"),
        (vec![gut(), im_raum(3, 2., 2., "Dach")], "Geschoss 3"),
        (vec![gut(), im_raum(0, 8.5, 2., "Zweimal")], "doppelt"),
        (vec![gut(), Angabe::neu(0, Bezug::Punkt(Pt::new(2., 2.)))], "fehlt eine Angabe"),
        (vec![nummer(2., "")], "Raumnummer eingeben"),
        (vec![nummer(2., "12345678901234567")], "Bis zu 16 Zeichen"),
        (vec![], "fehlt eine Angabe"),
    ];
    for (raeume, teil) in faelle {
        let e = Auftrag::Benennen { raeume }.ausfuehren(&mut p).unwrap_err();
        assert!(e.contains(teil), "{teil}: {e}");
        assert!(stand(&p) == vorher && p.back.len() == schritte);
    }
    // Zweimal dieselbe Nummer in einem Geschoss.
    let doppelt = Auftrag::Benennen { raeume: vec![nummer(2., "7"), nummer(8., "7")] };
    doppelt.ausfuehren(&mut p).unwrap_err();
    assert!(stand(&p) == vorher);
    // Ohne Änderung entsteht kein Schritt.
    let e = Auftrag::Benennen { raeume: vec![im_raum(0, 2., 2., "Halle")] }.ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("schon im Raumbuch") && p.back.len() == schritte, "{e}");
}

#[test]
fn ki_agent_benennt_ordnet_zu_und_legt_ab() {
    let mut p = paar();
    let gut = json!({"auftrag": "benennen", "raeume": [
        {"geschoss": 0, "raum": {"punkt": {"x": 2., "y": 2.}}, "nummer": "0.01", "name": "Halle", "sollflaeche": 22.5},
        {"geschoss": 0, "raum": {"punkt": {"x": 8., "y": 2.}}, "nummer": "0.02", "name": "Labor"}]});
    let mut unbekannt = gut.clone();
    unbekannt["raeume"][1]["raum"] = json!({"nummer": "X 99"});
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: gut.clone(), unbekannt, stand });
    assert_eq!(v.betroffen.len(), 2);
    let soll = v.aenderungen.iter().find(|z| z.titel.ends_with("0.01 · Halle · Sollfläche"));
    assert_eq!(soll.unwrap_or_else(|| panic!("{v:?}")).nachher.as_deref(), Some("22,50 m²"));

    // Ein offener Stempel lässt sich zuordnen oder ablegen.
    (FACHAUFTRAG.ausfuehren)(&mut p, &gut.to_string()).unwrap();
    let mut book = p.book.clone();
    book.rooms.records[1].state = Status::Review;
    let schluessel = book.rooms.records[1].key.clone();
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    let zuordnen = json!({"auftrag": "benennen", "raeume": [
        {"geschoss": 0, "raum": {"punkt": {"x": 8., "y": 2.}}, "bisher": schluessel}]});
    let mut fremd = zuordnen.clone();
    fremd["raeume"][0]["bisher"] = json!("room/0/fremd/1");
    operation(&mut p, &FACHAUFTRAG, &zuordnen, Some((fremd, "bisherige Stempel")), stand);
    let ablegen = json!({"auftrag": "ablegen", "schluessel": schluessel});
    let v = operation(&mut p, &FACHAUFTRAG, &ablegen, Some((json!({"auftrag": "ablegen"}), "schluessel")), stand);
    assert_eq!(v.aenderungen[0].nachher.as_deref(), Some("abgelegt"));
}
