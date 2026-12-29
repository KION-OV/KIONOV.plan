//! LAND-10 · Leitungen als Fachauftrag des KI-Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use serde_json::{json, Value};

fn merkmal(p: &Plan) -> Aussenleitungen {
    p.book.aussenleitungen.clone()
}
fn quelle() -> Value {
    json!({"titel": "Synthetisches Protokoll", "stand": "2026-12-28"})
}
fn messung(teil: &str) -> Value {
    json!({"vorgang": "ortung_eintragen", "teil": teil, "ort": {"x": 20.0, "y": 22.0},
        "messung": {"ueberdeckung": 1.1}, "genauigkeit": 0.02, "quelle": quelle()})
}
fn neue_leitung() -> Value {
    let beleg = json!({"herkunft": "plan", "quelle": quelle()});
    json!({"vorgang": "leitung_setzen", "angabe": {"sparte": "trinkwasser", "zustand": "geplant", "aussen": 0.04,
        "lage": beleg, "punkte": [{"ort": {"x": 27.0, "y": 5.0}}, {"ort": {"x": 39.0, "y": 5.0},
        "hoehe": {"z": 100.0, "bezug": "achse", "beleg": beleg}}]}})
}

#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let fall = Fall { fach: &FACHAUFTRAG, gut: messung("AL-02"), unbekannt: messung("AL-09"), stand: merkmal };
    let v = ablauf(&mut plan(), &fall);
    let punkt = v.aenderungen.iter().find(|z| z.titel == "AL-02 · Gasleitung · Punkt 2").unwrap_or_else(|| panic!("{v:#?}"));
    let text = punkt.nachher.as_deref().unwrap();
    assert!(text.contains("Scheitel außen 99,800 m, gemessen ±0,02 m"), "{text}");
    assert!(v.aenderungen.iter().any(|z| z.titel.starts_with("Folge")));
    assert!(v.unsicher.iter().any(|t| t.contains("Synthetisches Protokoll")), "{v:#?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = plan();
    let ohne = |mut v: Value, pfad: &str, feld: &str| {
        v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
        v
    };
    let anfordern = json!({"vorgang": "ortung_anfordern", "teil": "AL-02", "ort": {"x": 20.0, "y": 22.0},
        "grund": "Stützmauer 1", "datum": "2026-12-28"});
    let schacht = json!({"vorgang": "schacht_setzen", "angabe": {"sparte": "regenwasser", "zustand": "geplant",
        "ort": {"x": 5.0, "y": 5.0}, "lage": {"herkunft": "plan", "quelle": quelle()}}});
    let aendern = json!({"vorgang": "leitung_setzen", "teil": "AL-02", "angabe": {"betreiber": "Anderer Prüfbetreiber"}});
    let faelle = [
        (neue_leitung(), ohne(neue_leitung(), "/angabe/lage", "herkunft"), "Herkunft der Lage"),
        (neue_leitung(), ohne(neue_leitung(), "/angabe/punkte/1/hoehe/beleg", "quelle"), "Quelle der Höhe an Punkt 2"),
        (messung("AL-02"), ohne(messung("AL-02"), "/quelle", "stand"), "Stand der Messung"),
        (messung("AL-02"), ohne(messung("AL-02"), "", "messung"), "gemessener Wert"),
        (anfordern.clone(), ohne(anfordern, "", "grund"), "Grund der Ortung"),
        (schacht.clone(), ohne(schacht, "/angabe", "ort"), "Mitte des Schachts"),
        (aendern, json!({"vorgang": "leitung_setzen", "teil": "AL-08", "angabe": {"name": "x"}}), "AL-08 gibt es nicht"),
        (json!({"vorgang": "entfernen", "teil": "AS-01"}), json!({"vorgang": "entfernen"}), "`teil`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (plan(), plan());
    Vorgang::OrtungEintragen {
        teil: GAS,
        ort: pt(20., 22.),
        messung: Messung::Ueberdeckung(1.1),
        genauigkeit: Some(0.02),
        quelle: Quelle { titel: "Synthetisches Protokoll".into(), stand: "2026-12-28".into(), fundstelle: String::new() },
    }
    .ausfuehren(&mut hand)
    .unwrap();
    (FACHAUFTRAG.ausfuehren)(&mut agent, &messung("AL-02").to_string()).unwrap();
    assert_eq!(merkmal(&hand), merkmal(&agent));
    // Nur die genannte Angabe ändert sich.
    let mut soll = merkmal(&agent);
    soll.leitungen.get_mut(&3).unwrap().baustoff = "PVC-U".into();
    let teil = json!({"vorgang": "leitung_setzen", "teil": "AL-03", "angabe": {"baustoff": "PVC-U"}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &teil.to_string()).unwrap();
    assert_eq!(merkmal(&agent), soll);
}

/// Vorgaben kommen als Liste. Ein neuer Verlauf behält gemessene Stellen, ein
/// Feld des anderen Teils wird abgewiesen.
#[test]
fn vorgaben_und_gemessene_lage_im_auftrag() {
    let mut p = plan();
    assert!((FACHAUFTRAG.auszug)(&p).unwrap().to_string().contains(r#""art":"abstand""#));
    (FACHAUFTRAG.ausfuehren)(&mut p, &messung("AL-02").to_string()).unwrap();
    let setzen = |angabe: Value| json!({"vorgang": "leitung_setzen", "teil": "AL-02", "angabe": angabe}).to_string();
    let neu = setzen(json!({
        "vorgaben": [{"art": "schutzraum", "wert": 1.0, "quelle": quelle()}],
        "punkte": [{"ort": {"x": 20.0, "y": 30.0}}, {"ort": {"x": 20.0, "y": 22.0}}, {"ort": {"x": 20.0, "y": 2.0}}],
    }));
    (FACHAUFTRAG.ausfuehren)(&mut p, &neu).unwrap();
    let e = merkmal(&p);
    let l = &e.leitungen[&2];
    assert_eq!(l.punkte[1].lage.as_ref().map(|b| b.herkunft), Some(Herkunft::Gemessen));
    assert!(l.punkte[2].lage.is_none());
    nah(l.vorgaben.schutzraum.as_ref().unwrap().wert, 1.);
    nah(l.vorgaben.abstand.as_ref().unwrap().wert, 0.2);
    assert!((FACHAUFTRAG.vorschau)(&p, &setzen(json!({"durchmesser": 1.0}))).is_err());
    let doppelt = json!({"art": "abstand", "wert": 0.3, "quelle": quelle()});
    assert!((FACHAUFTRAG.vorschau)(&p, &setzen(json!({"vorgaben": [doppelt, doppelt]}))).is_err());
}

/// Eine fehlende Tiefe bleibt als offener Punkt sichtbar, Quellen bleiben hier.
#[test]
fn auszug_nennt_noetige_ortungen_ohne_quellen() {
    let p = plan();
    let v = (FACHAUFTRAG.auszug)(&p).unwrap();
    let text = v.to_string();
    assert!(text.contains("ortung_noetig") && text.contains("Stützmauer 1"), "{text}");
    assert!(!text.contains("Prüfvorgabe") && !text.contains("Synthetischer Prüffall"), "{text}");
    let v = (FACHAUFTRAG.vorschau)(&p, &neue_leitung().to_string()).unwrap();
    assert!(v.unsicher.iter().any(|t| t.starts_with("Noch offen")), "{v:#?}");
}
