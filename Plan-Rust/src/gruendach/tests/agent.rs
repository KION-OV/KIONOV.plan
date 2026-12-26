//! KI-10 · Gründach als Fachauftrag des Agenten. Es läuft kein Sprachmodell.
//! Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf as pruefablauf, operation, Fall};
use serde_json::{json, Value};

fn stand(p: &Plan) -> (Vec<Gruendach>, String) {
    (alle(&p.book).to_vec(), daecher(&p.book)[0].typ.clone())
}
fn wert(feld: &str, wert: f64) -> Value {
    json!({"feld": feld, "wert": wert, "quelle": {"titel": "Synthetischer Auftrag", "stand": "2026-12-26"}})
}

#[test]
fn gruendach_von_der_antwort_bis_zur_ruecknahme() {
    let mut p = plan(Some(begruenung()));
    let auftrag = |dach: &str| json!({"vorgang": "dach", "dach": dach, "kies": 80, "angaben": {"werte": [wert("rand", 0.6)]}});
    let v = pruefablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: auftrag("dach-l"), unbekannt: auftrag("fehlt"), stand });
    assert_eq!(v.betroffen, ["Dach 1"]);
    let nennt = |t: &str| v.aenderungen.iter().any(|z| z.titel.contains(t));
    for t in ["Kiesschüttung", "Streifen am Dachrand", "Begrünte Fläche", "Eigenlast wassergesättigt", "Fallrohr rohr-west · Abfluss"] {
        assert!(nennt(t), "{t}: {:?}", v.aenderungen);
    }
}

#[test]
fn jede_operation_zum_gruendach() {
    let mut p = plan(Some(begruenung()));
    let faelle = [
        (
            json!({"vorgang": "feld", "dach": "dach-l", "id": "gruen", "schichten": {"substrat": 120}, "angaben": {"werte": [wert("nass", 1.9)]}}),
            json!({"vorgang": "feld", "dach": "dach-l", "id": "gruen", "angaben": {"werte": [{"feld": "nass", "wert": 1.9}]}}),
            "Quelle",
        ),
        (
            json!({"vorgang": "feld", "dach": "dach-l", "id": "neu", "name": "Beet", "art": "intensiv", "schichten": {"substrat": 300},
                "umriss": [{"x": 7, "y": 4.5}, {"x": 9, "y": 4.5}, {"x": 9, "y": 6.5}, {"x": 7, "y": 6.5}]}),
            json!({"vorgang": "feld", "dach": "dach-l", "id": "neu", "art": "intensiv"}),
            "Dicke des Substrats",
        ),
        (json!({"vorgang": "feld_entfernen", "dach": "dach-l", "id": "gruen"}), json!({"vorgang": "feld_entfernen", "dach": "dach-l"}), "`id`"),
        (json!({"vorgang": "dach", "dach": "dach-l", "kies": 60}), json!({"vorgang": "dach", "dach": "dach-l"}), "Kiesdicke"),
        (
            json!({"vorgang": "durchdringung", "dach": "dach-l", "id": "kuppel", "ort": {"x": 5, "y": 6}}),
            json!({"vorgang": "durchdringung", "dach": "dach-l", "id": "neu", "ort": {"x": 5, "y": 6}, "breite": 1}),
            "Tiefe",
        ),
        (
            json!({"vorgang": "durchdringung_entfernen", "dach": "dach-l", "id": "kuppel"}),
            json!({"vorgang": "durchdringung_entfernen", "dach": "dach-l"}),
            "`id`",
        ),
        (json!({"vorgang": "entfernen", "dach": "dach-l"}), json!({"vorgang": "entfernen"}), "`dach`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        let v = operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), stand);
        assert!(!v.aenderungen.is_empty(), "{gut}");
    }
}

/// Agent und Handbedienung führen zum selben Stand.
#[test]
fn agent_und_bedienung_nutzen_dieselbe_fachoperation() {
    let (mut hand, mut agent) = (plan(Some(begruenung())), plan(Some(begruenung())));
    let mut f = feld("gruen", &[]);
    f.schichten.substrat = 120.;
    hand.gruendach_setzen(&Vorgang::Feld { dach: "dach-l".into(), feld: f, dachtyp: None }).unwrap();
    let text = json!({"vorgang": "feld", "dach": "dach-l", "id": "gruen", "schichten": {"substrat": 120}}).to_string();
    (FACHAUFTRAG.ausfuehren)(&mut agent, &text).unwrap();
    assert_eq!(alle(&hand.book), alle(&agent.book));
    // Der Dachtyp wechselt nur auf ausdrücklichen Auftrag.
    let mut p = plan(None);
    p.dach_setzen(Aenderung::Typ { dach: "dach-l".into(), typ: AUF_PLATTE.into() }).unwrap();
    let mut a = json!({"vorgang": "feld", "dach": "dach-l", "id": "neu", "art": "extensiv", "schichten": {"substrat": 100}});
    assert!((FACHAUFTRAG.vorschau)(&p, &a.to_string()).unwrap_err().contains("eigene Deckschicht"));
    a["dachtyp_wechseln"] = json!(true);
    let v = (FACHAUFTRAG.vorschau)(&p, &a.to_string()).unwrap();
    assert!(v.aenderungen.iter().any(|z| z.titel.contains("Dachtyp")), "{v:?}");
    // Der Auszug nennt keine Quellen.
    let p = plan(Some(begruenung()));
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(auszug.contains("dach-l") && !auszug.contains("Synthetischer"), "{auszug}");
}
