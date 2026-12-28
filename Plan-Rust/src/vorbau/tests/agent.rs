//! BIM-38 · Vordächer und Wintergärten als Fachauftrag des KI-Agenten. Es
//! läuft kein Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use serde_json::{json, Value};

fn projekt() -> Box<Plan> {
    let mut p = haus();
    let v = vor(vordach(&p));
    p.vorbau_setzen(&[v]).unwrap();
    p
}
/// Ohne die Zeichnung, denn der Prüfablauf zeichnet zwischendurch selbst
/// weiter. Dass sie nach der Rücknahme gleich ist, prüft er über die Revision.
fn merkmal(p: &Plan) -> Vorbauten {
    p.book.vorbauten.clone()
}
fn quelle() -> Value {
    json!({"quelle": "Synthetischer Auftrag", "stand": "2026-12-28"})
}
fn neuer_garten(p: &Plan) -> Value {
    let mut v = json!(garten(angabe(p)));
    v["wintergarten"]["id"] = json!("neu");
    v
}
fn neues_vordach(p: &Plan) -> Value {
    let sued = wand(p, SUED).unwrap();
    let v = Vordach { wand: sued, seite: aussen(p, sued), name: "Vordach Terrasse".into(), ..vordach(p) };
    let mut v = json!(vor(v));
    v["vordach"]["id"] = json!("neu");
    v
}
fn ohne(mut v: Value, pfad: &str, feld: &str) -> Value {
    v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
    v
}

#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let mut p = projekt();
    let gut = neuer_garten(&p);
    let mut unbekannt = gut.clone();
    unbekannt["wintergarten"]["wand"] = json!(9999);
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut, unbekannt, stand: merkmal });
    assert!(v.betroffen.iter().any(|t| t == "Wintergarten Süd · Lage und Maße"), "{v:?}");
    let folge = v.aenderungen.iter().find(|z| z.titel.contains("Wintergarten Süd · Glas im Dach")).unwrap();
    assert!(folge.nachher.as_deref().unwrap().starts_with("10,30"), "{folge:?}");
    assert!(v.unsicher.iter().any(|t| t.contains("Noch offen")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = projekt();
    let (neu, garten) = (neues_vordach(&p), neuer_garten(&p));
    let last = json!({"vorgang": "vordach_setzen", "vordach": {"id": "vordach-1",
        "eigenlast": {"wert": 0.4, "beleg": quelle()}}});
    let faelle = [
        (neu.clone(), ohne(neu, "/vordach", "ausladung"), "Ausladung"),
        (garten.clone(), ohne(garten.clone(), "/wintergarten", "traufe"), "Traufhöhe"),
        (garten.clone(), ohne(garten, "/wintergarten/dach", "sprosse"), "Sprossenbreite"),
        (last.clone(), ohne(last, "/vordach/eigenlast", "beleg"), "Quelle der Eigenlast"),
        (
            json!({"vorgang": "vordach_setzen", "vordach": {"id": "vordach-1", "breite": 2.6}}),
            json!({"vorgang": "vordach_setzen", "vordach": {"id": "fehlt", "breite": 2.6}}),
            "gibt es nicht",
        ),
        (json!({"vorgang": "entfernen", "id": "vordach-1"}), json!({"vorgang": "entfernen"}), "`id`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (abnahme(), abnahme());
    let a = hand.book.vorbauten.wintergaerten[0].angabe(&hand.doc, &hand.book).unwrap();
    hand.vorbau_setzen(&[garten(Wintergartenangabe { breite: 5., ..a })]).unwrap();
    let auftrag = json!({"vorgang": "wintergarten_setzen", "wintergarten": {"id": "garten-1", "breite": 5.0}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag.to_string()).unwrap();
    let mut b = agent.book.vorbauten.clone();
    // Die Platte trägt in jedem Projekt ihre eigene Kennung.
    b.wintergaerten[0].platte = hand.book.vorbauten.wintergaerten[0].platte.clone();
    assert_eq!(hand.book.vorbauten, b);
    assert_eq!(hand.doc, agent.doc);
}

/// Der Agent nennt nur die neue Tragart. Angaben der alten gelten nicht mehr.
#[test]
fn andere_tragart_und_eindeckung() {
    let mut p = projekt();
    let auftrag = json!({"vorgang": "vordach_setzen", "vordach": {"id": "vordach-1", "eindeckung": "blech",
        "tragart": {"art": "abgehaengt", "stangen": 2, "hoehe": 2.7}}});
    (FACHAUFTRAG.ausfuehren)(&mut p, &auftrag.to_string()).unwrap();
    let v = &p.book.vorbauten.vordaecher[0];
    assert_eq!(v.tragart, Tragart::Abgehaengt { stangen: 2, hoehe: 2.7 });
    assert!(v.verglasung.is_none() && v.eindeckung == Eindeckung::Blech);
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_nennt_waende_und_vorbauten_ohne_quellen() {
    let mut p = projekt();
    let v = Vordach { eigenlast: Some(Wert { wert: 0.4, beleg: beleg() }), ..vordach(&p) };
    p.vorbau_setzen(&[vor(v)]).unwrap();
    let v = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(v["waende"].as_array().unwrap().len(), 4);
    assert_eq!(v["vordaecher"][0]["eigenlast"]["wert"], 0.4);
    let t = v.to_string();
    assert!(!t.contains("Synthetisch") && !t.contains("quelle"), "{t}");
    assert!((FACHAUFTRAG.auszug)(&leer("Leer")).is_err());
}
