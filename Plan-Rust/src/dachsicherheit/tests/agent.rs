//! BIM-26 · Dachsicherheit als Fachauftrag des KI-Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use serde_json::{json, Value};

fn projekt() -> Box<Plan> {
    let mut p = plan();
    dach_setzen(&mut p, satteldach());
    p.dachsicherheit_setzen(&[
        grenzwerte("sattel", 2., 4.),
        punkt("a", "sattel", 3., 6.),
        punkt("b", "sattel", 7., 6.),
        weg("w", "sattel", 0.6, &[(1., 5.), (9., 5.)]),
    ])
    .unwrap();
    p
}
fn merkmal(p: &Plan) -> Dachsicherheit {
    p.book.dachsicherheit.clone()
}
fn quelle() -> Value {
    json!({"quelle": "Synthetischer Auftrag", "stand": "2026-12-26"})
}
fn neuer_punkt(dach: &str) -> Value {
    json!({"vorgang": "bauteil", "bauteil": {"id": "neu", "name": "AP Nord", "dach": dach,
        "lage": {"art": "anschlagpunkt", "ort": {"ort": {"x": 5, "y": 2}}}}})
}

#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let fall = Fall { fach: &FACHAUFTRAG, gut: neuer_punkt("sattel"), unbekannt: neuer_punkt("fehlt"), stand: merkmal };
    let v = ablauf(&mut projekt(), &fall);
    assert!(v.betroffen.iter().any(|t| t == "Anschlagpunkt · AP Nord"), "{v:?}");
    let folge = "Folge · Satteldach · Dachrand nicht abgedeckt";
    assert!(v.aenderungen.iter().any(|z| z.titel == folge), "{v:?}");
    assert!(v.unsicher.iter().any(|t| t == KEIN_NACHWEIS), "{v:?}");
    assert!(v.unsicher.iter().any(|t| t.starts_with("Mangel: Satteldach · Dachrand nicht abgedeckt")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = projekt();
    let ohne = |mut v: Value, pfad: &str, feld: &str| {
        v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
        v
    };
    let seillaenge = json!({"vorgang": "grenzwerte", "grenzwerte": {"dach": "sattel",
        "seillaenge": {"wert": 5, "beleg": quelle()}}});
    let neuer_weg = json!({"vorgang": "bauteil", "bauteil": {"id": "neu", "name": "Weg 2", "dach": "sattel",
        "lage": {"art": "wartungsweg", "breite": 0.8, "punkte": [{"ort": {"x": 1, "y": 2}}, {"ort": {"x": 9, "y": 2}}]}}});
    let seil = json!({"vorgang": "bauteil", "bauteil": {"id": "neu", "name": "Seil 1", "dach": "sattel",
        "lage": {"art": "seilsystem", "punkte": ["a", "b"]}}});
    let gelaender = json!({"vorgang": "bauteil", "bauteil": {"id": "neu", "name": "Geländer 1", "dach": "sattel",
        "lage": {"art": "gelaender", "hoehe": 1.1,
            "strecken": [{"von": {"x": -0.5, "y": 8.5}, "bis": {"x": 10.5, "y": 8.5}}]}}});
    let breiter = json!({"vorgang": "bauteil", "bauteil": {"id": "w", "lage": {"breite": 0.9}}});
    let fang = json!({"vorgang": "schneefang_vorschlagen", "dach": "sattel", "teil": 0, "kante": 2,
        "abstand": 0.5, "seite": 0.2});
    let punkte = json!({"vorgang": "punkte_vorschlagen", "dach": "sattel", "teil": 0, "kante": 0});
    let faelle = [
        // Ein neuer Wert braucht eine neue Quelle, die alte belegt ihn nicht.
        (seillaenge.clone(), ohne(seillaenge, "/grenzwerte/seillaenge", "beleg"), "Quelle zu Seillänge"),
        (neuer_weg.clone(), ohne(neuer_weg, "/bauteil/lage", "breite"), "Breite des Wegs"),
        (seil.clone(), ohne(seil, "/bauteil/lage", "punkte"), "Anschlagpunkte des Seils"),
        (gelaender.clone(), ohne(gelaender, "/bauteil/lage", "hoehe"), "Höhe des Geländers"),
        (
            breiter,
            json!({"vorgang": "bauteil", "bauteil": {"id": "x", "lage": {"breite": 0.9}}}),
            "Dieses Bauteil gibt es nicht",
        ),
        (fang.clone(), ohne(fang, "", "abstand"), "Abstand zur Traufe"),
        (punkte.clone(), ohne(punkte, "", "kante"), "`kante`"),
        (json!({"vorgang": "entfernen", "id": "w"}), json!({"vorgang": "entfernen"}), "`id`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (projekt(), projekt());
    hand.dachsicherheit_setzen(&[weg("w", "sattel", 0.9, &[(1., 5.), (9., 5.)])]).unwrap();
    let auftrag = json!({"vorgang": "bauteil", "bauteil": {"id": "w", "lage": {"breite": 0.9}}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag.to_string()).unwrap();
    assert_eq!(hand.book.dachsicherheit, agent.book.dachsicherheit);
    // Nicht genannte Grenzwerte bleiben mit ihrer Quelle stehen.
    let auftrag = json!({"vorgang": "grenzwerte", "grenzwerte": {"dach": "sattel",
        "freiraum": {"wert": 0.5, "beleg": quelle()}}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag.to_string()).unwrap();
    let v = agent.book.dachsicherheit.vorgabe("sattel").unwrap();
    assert_eq!(v.randabstand, wert(2.));
    assert_eq!(v.freiraum.as_ref().unwrap().beleg.quelle, "Synthetischer Auftrag");
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_nennt_rand_und_bauteile_ohne_quellen() {
    let v = (FACHAUFTRAG.auszug)(&projekt()).unwrap();
    assert_eq!(v["daecher"][0]["flaechen"].as_array().unwrap().len(), 2);
    let rand = v["daecher"][0]["rand"].as_array().unwrap();
    // Zwei Traufen und vier Ortgänge, der First ist kein Dachrand.
    assert_eq!(rand.len(), 6, "{rand:?}");
    assert_eq!(v["bauteile"].as_array().unwrap().len(), 3);
    assert_eq!(v["belegt"].as_array().unwrap().len(), 3);
    assert_eq!(v["grenzwerte"][0]["seillaenge"], 4.);
    let t = v.to_string();
    assert!(!t.contains("Synthetisch") && !t.contains("quelle"), "{t}");
    assert!((FACHAUFTRAG.auszug)(&plan()).is_err());
}
