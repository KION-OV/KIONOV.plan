//! BIM-22 · Solaranlage als Fachauftrag des KI-Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use serde_json::{json, Value};

fn projekt() -> Box<Plan> {
    let mut p = plan();
    anlage(&mut p);
    p.solar_setzen(&[Vorgang::Modul { modul: kollektor() }]).unwrap();
    p
}
fn merkmal(p: &Plan) -> Solaranlage {
    p.book.solar.clone()
}
fn quelle() -> Value {
    json!({"quelle": "Synthetischer Auftrag", "stand": "2026-12-26"})
}
fn neues_feld() -> Value {
    json!({"vorgang": "feld", "id": "neu", "name": "Kollektoren", "angabe": {
        "dach": "sattel", "teil": 0, "kante": 0, "modul": "st", "format": "hoch", "fuge": 20,
        "aufstellung": {"art": "dachparallel"},
        "abstand": {"rand": 0.3, "hindernis": 0.2, "beleg": quelle()}}})
}

#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let mut unbekannt = neues_feld();
    unbekannt["angabe"]["dach"] = json!("fehlt");
    let v = ablauf(&mut projekt(), &Fall { fach: &FACHAUFTRAG, gut: neues_feld(), unbekannt, stand: merkmal });
    assert!(v.betroffen.iter().any(|t| t == "Kollektoren · Belegung"), "{v:?}");
    let folge = v.aenderungen.iter().find(|z| z.titel == "Folge · Kollektoren · Gültige Module").unwrap();
    assert!(folge.nachher.as_deref().unwrap().starts_with("20"), "{folge:?}");
    assert!(v.unsicher.iter().any(|t| t.contains("Synthetischer Auftrag")), "{v:?}");
    assert!(v.unsicher.iter().any(|t| t.contains("Brandschutzabstand")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = projekt();
    let ohne = |mut v: Value, pfad: &str, feld: &str| {
        v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
        v
    };
    let modul = json!({"vorgang": "modul", "modul": {"id": "neu", "name": "Zweites Modul",
        "art": "photovoltaik", "breite": 1100, "laenge": 1800, "beleg": quelle()}});
    let staerker = json!({"vorgang": "modul", "modul": {"id": "pv", "leistung": 420, "beleg": quelle()}});
    let quer = json!({"vorgang": "feld", "id": "a", "angabe": {"format": "quer"}});
    let rand = json!({"vorgang": "feld", "id": "a", "angabe": {
        "abstand": {"rand": 0.4, "hindernis": 0.2, "beleg": quelle()}}});
    let faelle = [
        (modul.clone(), ohne(modul, "/modul", "beleg"), "Quelle der Moduldaten, Stand der Quelle"),
        // Ein neuer Wert braucht eine neue Quelle, die alte belegt ihn nicht.
        (staerker.clone(), ohne(staerker, "/modul", "beleg"), "Quelle der Moduldaten"),
        (neues_feld(), ohne(neues_feld(), "/angabe/abstand", "rand"), "Randabstand"),
        (neues_feld(), ohne(neues_feld(), "/angabe/abstand", "beleg"), "Quelle der Abstände"),
        (quer.clone(), json!({"vorgang": "feld", "id": "x", "angabe": {"format": "quer"}}), "gibt es nicht"),
        (rand.clone(), ohne(rand, "/angabe/abstand", "beleg"), "Quelle der Abstände"),
        (
            json!({"vorgang": "weglassen", "id": "a", "plaetze": [[0, 0]]}),
            json!({"vorgang": "weglassen", "id": "a"}),
            "`plaetze`",
        ),
        (json!({"vorgang": "feld_entfernen", "id": "a"}), json!({"vorgang": "feld_entfernen"}), "`id`"),
        (json!({"vorgang": "modul_entfernen", "id": "st"}), json!({"vorgang": "modul_entfernen"}), "`id`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
    // Stränge: elektrische Kennwerte, Zelltemperaturen, Wechselrichter, Strang.
    let strom = json!({"vorgang": "modul", "modul": {"id": "pv", "beleg": quelle(),
        "strom": {"uoc": 37, "umpp": 31, "isc": 13.9, "impp": 12.9, "tk_uoc": -0.28, "tk_umpp": -0.35}}});
    let temperatur = json!({"vorgang": "temperatur", "temperatur": {"min": -10, "max": 70, "beleg": quelle()}});
    let wr = json!({"vorgang": "wechselrichter", "wechselrichter": {"id": "neu", "name": "Probewechselrichter",
        "umax": 1000, "mpp": [200, 800], "imax": 26, "iscmax": 40, "eingaenge": 2, "beleg": quelle()}});
    for (gut, luecke, fehlt) in [
        (strom.clone(), ohne(strom.clone(), "/modul", "beleg"), "Quelle der Moduldaten"),
        (temperatur.clone(), ohne(temperatur.clone(), "/temperatur", "beleg"), "Quelle der Zelltemperaturen"),
        (wr.clone(), ohne(wr.clone(), "/wechselrichter", "umax"), "Höchste Eingangsspannung"),
    ] {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
    for v in [&strom, &temperatur, &wr] {
        (FACHAUFTRAG.ausfuehren)(&mut p, &v.to_string()).unwrap();
    }
    let id = p.book.solar.wechselrichter[0].id.clone();
    let strang = json!({"vorgang": "strang", "strang": {"id": "neu", "name": "Strang 1", "feld": "a",
        "module": 12, "parallel": 1, "wechselrichter": id, "eingang": 1}});
    let v = (FACHAUFTRAG.vorschau)(&p, &strang.to_string()).unwrap();
    let z = v.aenderungen.iter().find(|z| z.titel == "Strang · Strang 1 · Prüfung").unwrap();
    assert!(z.nachher.as_deref().unwrap().starts_with("Leerlaufspannung 487,5 V, höchstens 1000,0 V"), "{z:?}");
    operation(&mut p, &FACHAUFTRAG, &strang, Some((ohne(strang.clone(), "/strang", "module"), "Module in Reihe")), merkmal);
    (FACHAUFTRAG.ausfuehren)(&mut p, &strang.to_string()).unwrap();
    let strang = p.book.solar.straenge[0].id.clone();
    let kuerzer = json!({"vorgang": "strang", "strang": {"id": strang, "module": 11}});
    operation(&mut p, &FACHAUFTRAG, &kuerzer, Some((json!({"vorgang": "strang", "strang": {"id": "x"}}), "gibt es nicht")), merkmal);
    let weg = |art: &str, id: &str| json!({"vorgang": art, "id": id});
    operation(&mut p, &FACHAUFTRAG, &weg("strang_entfernen", &strang), Some((json!({"vorgang": "strang_entfernen"}), "`id`")), merkmal);
    (FACHAUFTRAG.ausfuehren)(&mut p, &weg("strang_entfernen", &strang).to_string()).unwrap();
    let luecke = json!({"vorgang": "wechselrichter_entfernen"});
    operation(&mut p, &FACHAUFTRAG, &weg("wechselrichter_entfernen", &id), Some((luecke, "`id`")), merkmal);
    // Nach verschobener Gaube: neu belegen und bereinigen.
    p.dach_setzen(Aenderung::Gaube { dach: "sattel".into(), gaube: gaube(2.) }).unwrap();
    for art in ["belegen", "bereinigen"] {
        let v = json!({"vorgang": art, "id": "a"});
        operation(&mut p, &FACHAUFTRAG, &v, Some((json!({"vorgang": art}), "`id`")), merkmal);
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let mut hand = projekt();
    let mut agent = projekt();
    let mut a = angabe(Format::Quer);
    a.unterbau = Some(Wert { wert: 4., beleg: beleg("Synthetischer Auftrag") });
    hand.solar_setzen(&[feld("a", a)]).unwrap();
    let auftrag = json!({"vorgang": "feld", "id": "a", "angabe": {"format": "quer",
        "unterbau": {"wert": 4, "beleg": {"quelle": "Synthetischer Auftrag", "stand": "Prüfung"}}}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag.to_string()).unwrap();
    assert_eq!(hand.book.solar, agent.book.solar);
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_nennt_flaechen_und_felder_ohne_quellen() {
    let p = projekt();
    let v = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(v["daecher"][0]["flaechen"].as_array().unwrap().len(), 2);
    assert_eq!(v["daecher"][0]["flaechen"][1]["gefaelle_im_plan"], 180.);
    assert_eq!(v["felder"][0]["module"], 12);
    let t = v.to_string();
    assert!(!t.contains("Synthetisch") && !t.contains("quelle"), "{t}");
    assert!((FACHAUFTRAG.auszug)(&plan()).is_err());
}
