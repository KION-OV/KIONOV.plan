//! BIM-42 · Hallen und Tiefgaragen als Fachauftrag des KI-Agenten. Es läuft
//! kein Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::{
    probe::{ablauf, operation, Fall},
    Anfrage,
};
use crate::stuetze::Tragwerk;

fn merkmal(p: &Plan) -> (Hallenbau, Tragwerk) {
    (p.book.hallenbau.clone(), p.book.tragwerk.clone())
}

#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let mut unbekannt = probe::halle(1, 0., 22.);
    unbekannt["bauteil"] = json!("HA-09");
    let fall = Fall { fach: &HALLENAUFTRAG, gut: probe::halle(1, 0., 22.), unbekannt, stand: merkmal };
    let v = ablauf(&mut haus(), &fall);
    let zeile = |titel: &str| {
        let z = v.aenderungen.iter().find(|z| z.titel == titel).unwrap_or_else(|| panic!("{titel}: {v:?}"));
        z.nachher.clone().unwrap()
    };
    assert!(zeile("HA-01 · Lager · Wand").ends_with("617,35 m² · 116 Stück"), "{v:?}");
    assert_eq!(zeile("Folge · Tragwerk"), "16 Stützen, 6 Träger");
    assert!(v.unsicher.iter().any(|t| t.starts_with("Offene Projektvorgaben: Dach: Flächengewicht")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = voll();
    let ohne = |mut v: Value, pfad: &str, feld: &str| {
        v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
        v
    };
    let zweite = probe::halle(1, 0., 60.);
    // Im Untergeschoss stehen schon die Stützen von TG-01.
    let mut zweite_garage = probe::garage(false);
    zweite_garage["angabe"]["ebene"] = json!(1);
    let abstand = json!({"auftrag": "halle", "bauteil": "HA-01", "angabe": {"achsen": {"art": "abstand", "abstand": 5.0}}});
    let vorgabe = json!({"auftrag": "garage", "bauteil": "TG-01", "angabe": {
        "vorgaben": {"platzbreite": {"wert": 2.3, "quelle": "Prüfauftrag", "stand": "2026-12-28"}}}});
    let faelle = [
        (zweite.clone(), ohne(zweite.clone(), "/angabe", "hoehe"), "Im Auftrag fehlt: Stützenhöhe"),
        (abstand, ohne(zweite, "/angabe/wand", "breite"), "Wand: Baubreite"),
        (json!({"auftrag": "entfernen", "bauteil": "HA-01"}), json!({"auftrag": "entfernen"}), "Bauteil, etwa HA-01"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &HALLENAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
    let faelle = [
        (zweite_garage.clone(), ohne(zweite_garage, "/angabe", "reihen"), "Stellplatzreihen"),
        (
            vorgabe.clone(),
            ohne(vorgabe, "/angabe/vorgaben/platzbreite", "quelle"),
            "Mindestbreite der Stellplätze: Quelle",
        ),
        (json!({"auftrag": "entfernen", "bauteil": "TG-01"}), json!({"auftrag": "nachfuehren"}), "Bauteil, etwa HA-01"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &GARAGENAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
    // Nach einem Eingriff in das Tragwerk führt der Agent nach.
    let mut book = p.book.clone();
    let id = book.hallenbau.hallen[&1].teile["S1-1"];
    book.tragwerk.stuetzen.get_mut(&id).unwrap().fuss.x += 0.2;
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    let v = operation(&mut p, &HALLENAUFTRAG, &json!({"auftrag": "nachfuehren", "bauteil": "HA-01"}), None, merkmal);
    assert!(!v.unsicher.iter().any(|t| t.starts_with("Noch offen")), "{v:?}");
}

/// Die enge Stelle steht mit Rat in der Vorschau.
#[test]
fn enge_stelle_steht_in_der_vorschau() {
    let p = haus();
    let v = (GARAGENAUFTRAG.vorschau)(&p, &probe::garage(true).to_string()).unwrap();
    assert!(v.unsicher.iter().any(|t| t.starts_with("Noch offen: TG-01 · Stellplatz 3 wird durch S-03 zu schmal")), "{v:?}");
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (voll(), voll());
    let mut ganz = probe::halle(1, 0., 22.);
    ganz["bauteil"] = json!("HA-01");
    ganz["angabe"]["achsen"]["abstand"] = json!(5.0);
    ganz["angabe"]["dach"] = Value::Null;
    tu(&mut hand, &ganz);
    // Der Agent nennt nur, was sich ändert. Null lässt das Dach offen.
    let teil = json!({"auftrag": "halle", "bauteil": "HA-01",
        "angabe": {"achsen": {"art": "abstand", "abstand": 5.0}, "dach": null}});
    (HALLENAUFTRAG.ausfuehren)(&mut agent, &teil.to_string()).unwrap();
    assert!(merkmal(&hand) == merkmal(&agent));
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_nennt_bauteile_ohne_quellen() {
    let mut p = voll();
    let mut v = probe::garage(true);
    v["bauteil"] = json!("TG-01");
    v["angabe"]["vorgaben"] = json!({"platzbreite": {"wert": 2.3, "quelle": "Synthetische Quelle", "stand": "Fassung A"}});
    tu(&mut p, &v);
    let v = (HALLENAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(v["ebenen"].as_array().unwrap().len(), 2);
    assert_eq!(v["hallen"][0]["bauteil"], "HA-01");
    let v = (GARAGENAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(v["tiefgaragen"][0]["angabe"]["vorgaben"]["platzbreite"]["wert"], 2.3);
    assert_eq!(v["offen"].as_array().unwrap().len(), 1);
    // Die Meldung nennt die Herkunft nicht, der Auszug auch nicht.
    let mut ohne_meldung = v.clone();
    ohne_meldung["offen"] = json!([]);
    let t = ohne_meldung.to_string();
    assert!(!t.contains("Synthetische") && !t.contains("quelle"), "{t}");
}

/// Jeder Auftrag passt mit seinem Auszug in die Anfrage und bleibt bei seinen
/// eigenen Bauteilen.
#[test]
fn anfrage_passt_und_bereiche_bleiben_getrennt() {
    let mut p = voll();
    for f in [&HALLENAUFTRAG, &GARAGENAUFTRAG] {
        Anfrage::neu(&p, f, &"a".repeat(400)).map(|_| ()).unwrap();
    }
    let fremd = json!({"auftrag": "entfernen", "bauteil": "TG-01"}).to_string();
    let e = (HALLENAUFTRAG.ausfuehren)(&mut p, &fremd).unwrap_err();
    assert!(e.contains("„Tiefgaragen“"), "{e}");
    let e = (GARAGENAUFTRAG.ausfuehren)(&mut p, &probe::halle(1, 0., 60.).to_string()).unwrap_err();
    assert!(e.contains("„Hallen“"), "{e}");
}
