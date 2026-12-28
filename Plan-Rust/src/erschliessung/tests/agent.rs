//! BIM-16 · Erschließung als Fachauftrag des KI-Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};

fn merkmal(p: &Plan) -> (Erschliessung, Teilebenen) {
    (p.book.erschliessung.clone(), p.book.teilebenen.clone())
}

#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let mut unbekannt = probe::rampe();
    unbekannt["bauteil"] = json!("RA-09");
    let v = ablauf(&mut leer(), &Fall { fach: &FACHAUFTRAG, gut: probe::rampe(), unbekannt, stand: merkmal });
    let titel = "RA-01 · Kellerrampe · Steigung";
    let steigung = v.aenderungen.iter().find(|z| z.titel == titel).unwrap_or_else(|| panic!("{v:?}"));
    assert_eq!(steigung.nachher.as_deref(), Some("10,00 %"));
    let folge = v.aenderungen.iter().find(|z| z.titel == "Folge · Erreichbare Ebenen").unwrap();
    assert!(folge.vorher.as_deref().unwrap().starts_with("Ohne Verbindung"), "{folge:?}");
    assert!(folge.nachher.as_deref().unwrap().starts_with("Alle Ebenen sind erreichbar"), "{folge:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = voll();
    let ohne = |mut v: Value, pfad: &str, feld: &str| {
        v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
        v
    };
    let neben = rechteckschacht(17., 7., 18., 8.);
    let zweiter = {
        let mut v = probe::aufzug();
        for q in v["angabe"]["kontur"].as_array_mut().unwrap() {
            q["x"] = json!(q["x"].as_f64().unwrap() + 8.);
        }
        v
    };
    let breiter = json!({"auftrag": "rampe", "bauteil": "RA-01", "angabe": {"breite": 1.6}});
    let grenze = json!({"auftrag": "rampe", "bauteil": "RA-01", "angabe": {
        "grenze": {"steigung": 6, "quelle": "Synthetischer Auftrag", "stand": "2026-12-26"}}});
    let kopf = json!({"auftrag": "schacht", "bauteil": "SC-01", "angabe": {"aufzug": {"kopf": 2.6}}});
    let faelle = [
        (neben.clone(), ohne(neben, "/angabe", "wand"), "Wanddicke"),
        (zweiter.clone(), ohne(zweiter, "/angabe/aufzug", "kopf"), "Schachtkopf"),
        (breiter, ohne(probe::rampe(), "/angabe", "breite"), "Im Auftrag fehlt: Breite"),
        (grenze.clone(), ohne(grenze, "/angabe/grenze", "quelle"), "Quelle der größten Steigung"),
        (kopf, json!({"auftrag": "schacht", "bauteil": "SC-09", "angabe": {"wand": 0.1}}), "SC-09 gibt es nicht"),
        (json!({"auftrag": "entfernen", "bauteil": "SC-02"}), json!({"auftrag": "entfernen"}), "`bauteil`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
    // Nach einer Deckenänderung führt der Agent nach.
    probe::lichte_hoehe(&mut p, 0, 2.4);
    let v = operation(&mut p, &FACHAUFTRAG, &json!({"auftrag": "nachfuehren"}), None, merkmal);
    assert!(!v.unsicher.iter().any(|t| t.starts_with("Noch offen")), "{v:?}");
}

/// Der Grenzwert erscheint mit Quelle und als offener Punkt.
#[test]
fn grenzwert_und_offene_punkte_stehen_in_der_vorschau() {
    let p = voll();
    let auftrag = json!({"auftrag": "rampe", "bauteil": "RA-01", "angabe": {
        "grenze": {"steigung": 6.0, "quelle": "Synthetischer Auftrag", "stand": "2026-12-26"}}});
    let v = (FACHAUFTRAG.vorschau)(&p, &auftrag.to_string()).unwrap();
    assert!(v.unsicher.iter().any(|t| t.contains("Synthetischer Auftrag")), "{v:?}");
    assert!(v.unsicher.iter().any(|t| t.starts_with("Noch offen: RA-01 · Steigung 10,00 %, höchstens 6,00 %")), "{v:?}");
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (voll(), voll());
    let mut ganz = probe::rampe();
    ganz["bauteil"] = json!("RA-01");
    ganz["angabe"]["dicke"] = json!(0.25);
    tu(&mut hand, &ganz);
    // Der Agent nennt nur, was sich ändert.
    let teil = json!({"auftrag": "rampe", "bauteil": "RA-01", "angabe": {"dicke": 0.25}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &teil.to_string()).unwrap();
    assert!(merkmal(&hand) == merkmal(&agent));
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_nennt_ebenen_und_bauteile_ohne_quellen() {
    let mut p = voll();
    let mut v = probe::rampe();
    v["bauteil"] = json!("RA-01");
    v["angabe"]["grenze"] = json!({"steigung": 12.0, "quelle": "Synthetische Quelle", "stand": "Fassung A"});
    tu(&mut p, &v);
    let v = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(v["ebenen"].as_array().unwrap().len(), 4);
    assert_eq!(v["ebenen"][0]["stufenlos"], true);
    assert_eq!(v["rampen"][0]["steigung"], 10.);
    assert_eq!(v["rampen"][0]["angabe"]["grenze"]["steigung"], 12.);
    assert_eq!(v["schaechte"].as_array().unwrap().len(), 2);
    let t = v.to_string();
    assert!(!t.contains("Synthetische") && !t.contains("quelle"), "{t}");
    let ohne = Plan::new(&Context::default());
    if ohne.book.house.is_none() {
        assert!((FACHAUFTRAG.auszug)(&ohne).is_err());
    }
}
