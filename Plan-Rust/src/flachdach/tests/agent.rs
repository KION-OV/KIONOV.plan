//! KI-10 · Flachdachgefälle als Fachauftrag des Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf as pruefablauf, operation, Fall};
use serde_json::{json, Value};

fn stand(p: &Plan) -> Flachdaecher {
    p.book.flachdach.clone()
}
fn wert(feld: &str, wert: f64) -> Value {
    json!({"feld": feld, "wert": wert, "quelle": {"titel": "Synthetischer Auftrag", "stand": "2026-12-26"}})
}
fn mit_notweg() -> Box<Plan> {
    let mut p = plan(l_haus());
    setzen(&mut p, angabe(2., 80., vec![weg("west", Wegart::Ueberlauf, (0.25, 4.), 30.)]));
    p
}

#[test]
fn gefaelle_von_der_antwort_bis_zur_ruecknahme() {
    let mut p = mit_notweg();
    let auftrag = |dach: &str| json!({"vorgang": "gefaelle", "dach": dach, "gefaelle": 2.5, "angaben": {"werte": [wert("anschluss", 120.)]}});
    let v = pruefablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: auftrag("dach-f"), unbekannt: auftrag("fehlt"), stand });
    assert_eq!(v.betroffen, ["Dach 1"]);
    let nennt = |t: &str| v.aenderungen.iter().any(|z| z.titel.contains(t));
    for t in ["Gefälle je Dachfläche", "Mindestanschlusshöhe", "Größte Dämmdicke", "Dämmung", "Anschlusshöhe über Belag", "Wasser bis zum Überlauf"] {
        assert!(nennt(t), "{t}: {:?}", v.aenderungen);
    }
    assert!(!nennt("Mindestdicke am Ablauf"), "Unverändertes bleibt weg");
}

#[test]
fn jede_operation_zum_flachdach() {
    let mut p = mit_notweg();
    let faelle = [
        (
            json!({"vorgang": "gefaelle", "dach": "dach-f", "mindestdicke": 100}),
            json!({"vorgang": "gefaelle", "dach": "dach-f"}),
            "Gefälle, Mindestdicke",
        ),
        (
            json!({"vorgang": "notweg", "dach": "dach-f", "id": "west", "ueber": 40, "angaben": {"werte": [wert("leistung", 3.)]}}),
            json!({"vorgang": "notweg", "dach": "dach-f", "id": "west", "angaben": {"werte": [{"feld": "leistung", "wert": 3}]}}),
            "Quelle",
        ),
        (
            json!({"vorgang": "notweg", "dach": "dach-f", "id": "neu", "art": "ablauf", "ort": {"x": 10.5, "y": 4}, "breite": 100, "ueber": 30}),
            json!({"vorgang": "notweg", "dach": "dach-f", "id": "neu", "art": "ueberlauf", "ort": {"x": 11.7, "y": 4}, "breite": 300, "ueber": 30}),
            "Höhe der Öffnung",
        ),
        (
            json!({"vorgang": "notweg_entfernen", "dach": "dach-f", "id": "west"}),
            json!({"vorgang": "notweg_entfernen", "dach": "dach-f"}),
            "`id`",
        ),
        (json!({"vorgang": "entfernen", "dach": "dach-f"}), json!({"vorgang": "entfernen"}), "`dach`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        let v = operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), stand);
        assert!(!v.aenderungen.is_empty(), "{gut}");
    }
}

/// Agent und Handbedienung führen zum selben Stand.
#[test]
fn agent_und_bedienung_nutzen_dieselbe_fachoperation() {
    let (mut hand, mut agent) = (mit_notweg(), mit_notweg());
    let v = Vorgang::Notweg { dach: "dach-f".into(), notweg: weg("west", Wegart::Ueberlauf, (0.25, 5.), 45.) };
    hand.flachdach_setzen(&v).unwrap();
    let text = json!({"vorgang": "notweg", "dach": "dach-f", "id": "west", "ort": {"x": 0.25, "y": 5}, "ueber": 45}).to_string();
    (FACHAUFTRAG.ausfuehren)(&mut agent, &text).unwrap();
    assert_eq!(hand.book.flachdach, agent.book.flachdach);

    // Ein Dach ohne Eintrag braucht Gefälle und Mindestdicke.
    let mut p = plan(l_haus());
    let auftrag = json!({"vorgang": "gefaelle", "dach": "dach-f", "gefaelle": 2}).to_string();
    assert!((FACHAUFTRAG.vorschau)(&p, &auftrag).unwrap_err().contains("Mindestdicke am Ablauf"));
    let auftrag = json!({"vorgang": "gefaelle", "dach": "dach-f", "gefaelle": 2, "mindestdicke": 80}).to_string();
    (FACHAUFTRAG.ausfuehren)(&mut p, &auftrag).unwrap();
    assert_eq!(p.book.flachdach.daecher, [Flachdach::neu("dach-f", 2., 80.)]);

    // Der Auszug nennt offene Stellen, aber keine Quellen.
    let auszug = (FACHAUFTRAG.auszug)(&mit_notweg()).unwrap().to_string();
    assert!(auszug.contains("dach-f") && auszug.contains("keinen eigenen Notweg"), "{auszug}");
    assert!(!auszug.contains("Synthetischer"), "{auszug}");
}
