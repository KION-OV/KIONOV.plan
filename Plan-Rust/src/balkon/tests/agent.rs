//! BIM-32 · Balkone als Fachauftrag des KI-Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};

fn merkmal(p: &Plan) -> Balkone {
    p.book.balkone.clone()
}

#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let mut unbekannt = probe::sued();
    unbekannt["bauteil"] = json!("BK-09");
    let v = ablauf(&mut leer(), &Fall { fach: &FACHAUFTRAG, gut: probe::sued(), unbekannt, stand: merkmal });
    let zeile = |titel: &str| {
        let z = v.aenderungen.iter().find(|z| z.titel == titel).unwrap_or_else(|| panic!("{titel}: {v:?}"));
        z.nachher.clone().unwrap()
    };
    assert_eq!(zeile("BK-01 · Süd · Fläche"), "7,20 m²");
    assert_eq!(zeile("BK-01 · Süd · Geländer"), "1,00 m hoch, 7,60 m lang");
    assert_eq!(zeile("BK-01 · Süd · Wandanschluss"), "4,00 m");
    assert!(v.unsicher.iter().any(|t| t.contains("Synthetische Festlegung")), "{v:?}");
    assert!(!v.unsicher.iter().any(|t| t.starts_with("Noch offen")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = mit();
    let ohne = |mut v: Value, pfad: &str, feld: &str| {
        v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
        v
    };
    let teil = |angabe: Value| json!({"auftrag": "balkon", "bauteil": "BK-01", "angabe": angabe});
    let viele = json!({"auftrag": "mehrere", "balkone": [probe::knapp()["angabe"]]});
    let last = teil(json!({"lasten": {"nutzlast": 5.0, "quelle": "Synthetische Festlegung", "stand": "Fassung B"}}));
    let faelle = [
        (probe::knapp(), ohne(probe::knapp(), "/angabe", "dicke"), "Im Auftrag fehlt: Plattendicke"),
        (viele.clone(), ohne(viele, "/balkone/0", "umriss"), "Balkon 1: Im Auftrag fehlt: Umriss"),
        (last, ohne(probe::sued(), "/angabe/lasten", "quelle"), "Quelle der Lasten"),
        (teil(json!({"belag": {"art": "keine"}})), json!({"auftrag": "balkon"}), "Im Auftrag fehlt: Art"),
        (
            json!({"auftrag": "entfernen", "bauteil": "BK-01"}),
            json!({"auftrag": "entfernen"}),
            "`bauteil`",
        ),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis. Der Agent nennt nur,
/// was sich ändert, null macht eine Angabe wieder offen.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (mit(), mit());
    let mut ganz = geaendert("dicke", json!(0.22));
    ganz["bauteil"] = json!("BK-01");
    ganz["angabe"].as_object_mut().unwrap().remove("entwaesserung");
    tu(&mut hand, &ganz);
    let teil = json!({"auftrag": "balkon", "bauteil": "BK-01", "angabe": {"dicke": 0.22, "entwaesserung": null}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &teil.to_string()).unwrap();
    assert!(merkmal(&hand) == merkmal(&agent));
    assert_eq!(themen(&agent), [Thema::Offen]);
}

/// Außenwände und Türen stehen im Auszug, Quellen verlassen den Rechner nicht.
#[test]
fn auszug_nennt_aussenwaende_und_balkone_ohne_quellen() {
    let p = mit();
    let v = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(v["ebenen"].as_array().unwrap().len(), 4);
    let waende = v["aussenwaende"].as_array().unwrap();
    assert_eq!(waende.len(), 4);
    let sued = waende.iter().find(|w| !w["tueren"].as_array().unwrap().is_empty()).unwrap();
    assert_eq!(sued["aussenseite"], json!([[22.0, 12.15], [0.0, 12.15]]));
    assert_eq!(sued["tueren"], json!([[[6.5, 12.15], [7.5, 12.15]]]));
    assert_eq!(v["balkone"][0]["bauteil"], "BK-01");
    assert_eq!(v["balkone"][0]["angabe"]["lasten"]["nutzlast"], 4.0);
    let t = v.to_string();
    assert!(!t.contains("Synthetische") && !t.contains("quelle"), "{t}");
}
