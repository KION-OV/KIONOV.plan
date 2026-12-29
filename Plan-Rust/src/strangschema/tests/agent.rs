//! Strangschema als Fachauftrag des Agenten. Es läuft kein Sprachmodell.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use serde_json::{json, Value};

fn beleg() -> Value {
    json!({"titel": "Synthetischer Auftrag", "stand": "2026-12-26"})
}
fn dn(wert: f64) -> Value {
    json!({"werte": [{"feld": "dn", "wert": wert, "quelle": beleg()}]})
}
fn stand(p: &Plan) -> Strangschema {
    p.book.strangschema.clone()
}

#[test]
fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
    let auftrag = |ids: &[u32]| json!({"vorgang": "nennweite", "strecken": ids, "angabe": dn(25.)});
    let v = ablauf(
        &mut plan(haus()),
        &Fall {
            fach: &FACHAUFTRAG,
            gut: auftrag(&[33, 34]),
            // Punkt 2 ist keine Strecke.
            unbekannt: auftrag(&[33, 2]),
            stand,
        },
    );
    assert_eq!(v.betroffen, ["Strecke 33", "Strecke 34"]);
    let z = &v.aenderungen[0];
    assert_eq!(z.titel, "Strecke 33 · Nennweite DN");
    let neu = z.nachher.as_deref().unwrap();
    assert!(
        neu.starts_with("25 · Quelle: Synthetischer Auftrag"),
        "{neu}"
    );
}

#[test]
fn jede_operation_zum_strangschema() {
    let mut p = plan(haus_mit_angaben());
    let pruefe = |p: &mut Plan, gut: Value, luecke: Option<(Value, &str)>| {
        operation(p, &FACHAUFTRAG, &gut, luecke, stand)
    };
    let medium = |w: Value| json!({"vorgang": "medium", "netz": 1, "angabe": {"wahl": [w]}});
    pruefe(
        &mut p,
        medium(json!({"feld": "medium", "wert": "warm"})),
        Some((
            medium(json!({"feld": "medium"})),
            "Medium: Die Angabe fehlt",
        )),
    );
    let name = |w: Value| json!({"vorgang": "kennzeichen", "strecke": 38, "angabe": {"wahl": [w]}});
    let v = pruefe(
        &mut p,
        name(json!({"feld": "kennzeichen", "wert": "K-C"})),
        Some((
            name(json!({"feld": "kennzeichen"})),
            "Kennzeichen: Die Angabe fehlt",
        )),
    );
    assert_eq!(v.betroffen, ["Strang PWC 01.1"]);
    let ohne_quelle = json!({"werte": [{"feld": "dn", "wert": 15.}]});
    let weite = |a: Value| json!({"vorgang": "nennweite", "strecken": [44], "angabe": a});
    pruefe(
        &mut p,
        weite(dn(15.)),
        Some((
            weite(ohne_quelle),
            "Nennweite DN: Die Quelle mit Titel und Stand fehlt",
        )),
    );
    let v = pruefe(&mut p, json!({"vorgang": "festhalten"}), None);
    let z = &v.aenderungen[0];
    assert_eq!(z.vorher.as_deref(), Some("Kein Stand festgehalten"));
    assert!(z.nachher.as_deref().unwrap().contains("aktuell"));

    let (d, mut b) = haus_mit_angaben();
    b.network.probe_entfernen(11);
    let v = pruefe(&mut plan((d, b)), json!({"vorgang": "aufraeumen"}), None);
    let z = &v.aenderungen[0];
    assert_eq!(z.titel, "Strecke 41 · Nennweite DN");
    assert!(z.vorher.is_some() && z.nachher.is_none());
}

/// Hand und Agent führen denselben Vorgang aus und kommen zum selben Stand.
#[test]
fn hand_und_agent_kommen_zum_selben_ergebnis() {
    let (mut hand, mut agent) = (plan(haus()), plan(haus()));
    let auftrag = json!({"vorgang": "kennzeichen", "strecke": 34,
        "angabe": {"wahl": [{"feld": "kennzeichen", "wert": "K-A"}]}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag.to_string()).unwrap();
    hand.strangschema_ausfuehren(&[Vorgang::Kennzeichen {
        strecke: 34,
        angabe: wahl("kennzeichen", "K-A"),
    }])
    .unwrap();
    assert_eq!(hand.book.strangschema, agent.book.strangschema);
}

#[test]
fn auszug_ohne_quellen_und_ohne_freigabe() {
    let p = plan(haus_mit_angaben());
    let a = (FACHAUFTRAG.auszug)(&p).unwrap();
    let text = a.to_string();
    assert!(
        !text.contains("Synthetischer Prüfwert") && !text.contains("K-A"),
        "{text}"
    );
    assert_eq!(a["straenge"].as_array().unwrap().len(), 4);
    for falsch in [
        json!({"vorgang": "freigeben"}),
        json!({"vorgang": "festhalten", "freigabe": true}),
        json!({"vorgang": "nennweite", "strecken": [], "angabe": dn(15.)}),
    ] {
        assert!(
            (FACHAUFTRAG.vorschau)(&p, &falsch.to_string()).is_err(),
            "{falsch}"
        );
    }
}

/// PLN-19: Dämmdicke über denselben Vorgang, von Hand und durch den Agenten,
/// mit einem Rücknahmeschritt. 0 heißt ohne Dämmung und ist eine Angabe.
#[test]
fn daemmdicke_einer_strecke() {
    let auftrag = |werte: Value| json!({"vorgang": "nennweite", "strecken": [34], "angabe": {"werte": werte}});
    let feld = |wert: f64| json!([{"feld": "daemmung", "wert": wert, "quelle": beleg()}]);
    let v = operation(
        &mut plan(haus()),
        &FACHAUFTRAG,
        &auftrag(feld(13.)),
        Some((auftrag(json!([{"feld": "daemmung", "wert": 13.}])), "Dämmdicke in mm: Die Quelle mit Titel und Stand fehlt")),
        stand,
    );
    assert_eq!(v.aenderungen[0].titel, "Strecke 34 · Dämmdicke");
    for wert in [0., 13.] {
        let (mut hand, mut agent) = (plan(haus()), plan(haus()));
        (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag(feld(wert)).to_string()).unwrap();
        let quelle = crate::trinkwasser::Quelle { titel: "Synthetischer Auftrag".into(), stand: "2026-12-26".into(), ..Default::default() };
        let mut angabe = nennweite(&[("daemmung", wert)]);
        angabe.angaben.values_mut().for_each(|a| a.quelle = quelle.clone());
        hand.strangschema_ausfuehren(&[Vorgang::Nennweite { strecke: 34, angabe }]).unwrap();
        assert_eq!(hand.book.strangschema, agent.book.strangschema);
        assert_eq!(hand.book.strangschema.strecken[&34].wert("daemmung"), Some(wert));
    }
    // Eine ältere Datei kennt das Feld nicht.
    let alt: Strangschema = serde_json::from_value(json!({})).unwrap();
    assert_eq!(alt, Strangschema::default());
}
