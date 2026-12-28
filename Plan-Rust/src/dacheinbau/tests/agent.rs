//! BIM-24 · Dacheinbauten als Fachauftrag des KI-Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use serde_json::{json, Value};

fn projekt() -> Box<Plan> {
    let mut p = mit_dach(satteldach());
    p.dacheinbau_setzen(&[setzen(fenster("a", 5., 6.))]).unwrap();
    p
}
fn merkmal(p: &Plan) -> Dacheinbauten {
    p.book.dacheinbauten.clone()
}
fn quelle() -> Value {
    json!({"quelle": "Synthetischer Auftrag", "stand": "2026-12-26"})
}
fn neues_fenster() -> Value {
    json!({"vorgang": "setzen", "einbau": {"id": "neu", "name": "Dachfenster Bad", "art": "dachfenster",
        "dach": "sattel", "ort": {"x": 2, "y": 6}, "breite": 0.78, "laenge": 1.4, "hoehe": 0.1,
        "oeffnung": "klapp_schwing", "abstand": {"meter": 0.5, "beleg": quelle()}}})
}
fn ohne(mut v: Value, pfad: &str, feld: &str) -> Value {
    v.pointer_mut(pfad).unwrap().as_object_mut().unwrap().remove(feld);
    v
}

#[test]
fn von_der_antwort_bis_zur_ruecknahme() {
    let mut unbekannt = neues_fenster();
    unbekannt["einbau"]["dach"] = json!("fehlt");
    let v = ablauf(&mut projekt(), &Fall { fach: &FACHAUFTRAG, gut: neues_fenster(), unbekannt, stand: merkmal });
    assert!(v.betroffen.iter().any(|t| t == "Dachfenster Bad · Lage"), "{v:?}");
    let folge = v.aenderungen.iter().find(|z| z.titel == "Folge · Satteldach · Öffnungen in der Dachfläche").unwrap();
    assert!(folge.nachher.as_deref().unwrap().starts_with("2,18"), "{folge:?}");
    assert!(v.unsicher.iter().any(|t| t.contains("Synthetischer Auftrag")), "{v:?}");
    assert!(v.unsicher.iter().any(|t| t.contains("Hersteller und Kennwerte")), "{v:?}");
}

#[test]
fn jede_operation_mit_fehlender_angabe() {
    let mut p = projekt();
    let produkt = json!({"vorgang": "setzen", "einbau": {"id": "fenster-a",
        "produkt": {"hersteller": "Probehersteller", "bezeichnung": "Muster", "u_wert": 1.1, "beleg": quelle()}}});
    let breiter = json!({"vorgang": "setzen", "einbau": {"id": "fenster-a", "breite": 0.94}});
    let faelle = [
        (neues_fenster(), ohne(neues_fenster(), "/einbau", "hoehe"), "Höhe über der Dachfläche"),
        (neues_fenster(), ohne(neues_fenster(), "/einbau/abstand", "beleg"), "Quelle des Mindestabstands"),
        (produkt.clone(), ohne(produkt, "/einbau/produkt", "beleg"), "Quelle der Produktdaten, Stand der Quelle"),
        (breiter, json!({"vorgang": "setzen", "einbau": {"id": "x", "breite": 0.94}}), "gibt es nicht"),
        (
            json!({"vorgang": "versetzen", "id": "fenster-a", "ort": {"x": 3, "y": 6}}),
            json!({"vorgang": "versetzen", "id": "fenster-a"}),
            "`ort`",
        ),
        (json!({"vorgang": "entfernen", "id": "fenster-a"}), json!({"vorgang": "entfernen"}), "`id`"),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), merkmal);
    }
}

/// Handbedienung und KI-Agent führen zum selben Ergebnis.
#[test]
fn gleiche_fachoperation_wie_von_hand() {
    let (mut hand, mut agent) = (projekt(), projekt());
    let e = Einbau { breite: 0.94, oeffnung: Some(Oeffnung::Schwing), ..fenster("a", 5., 6.) };
    hand.dacheinbau_setzen(&[setzen(e)]).unwrap();
    let auftrag = json!({"vorgang": "setzen", "einbau": {"id": "fenster-a", "breite": 0.94, "oeffnung": "schwing"}});
    (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag.to_string()).unwrap();
    assert_eq!(hand.book.dacheinbauten, agent.book.dacheinbauten);
}

/// Ein neuer Wert braucht eine neue Quelle, die alte belegt ihn nicht. Beim
/// runden Einbau genügt der Durchmesser.
#[test]
fn quelle_und_durchmesser_beim_aendern() {
    let mut p = projekt();
    let mut a = luefter(2., 6.);
    a.abstand = Some(Mindestabstand { meter: 0.5, beleg: beleg("Festlegung") });
    p.dacheinbau_setzen(&[setzen(a)]).unwrap();
    let auftrag = |v: Value| json!({"vorgang": "setzen", "einbau": v}).to_string();
    let f = (FACHAUFTRAG.vorschau)(&p, &auftrag(json!({"id": "luefter", "abstand": {"meter": 0.6}})));
    assert!(f.err().unwrap().contains("Quelle des Mindestabstands"));
    (FACHAUFTRAG.ausfuehren)(&mut p, &auftrag(json!({"id": "luefter", "breite": 0.25, "abstand": {"meter": 0.5}})))
        .unwrap();
    let e = p.book.dacheinbauten.einbau("luefter").unwrap();
    assert_eq!((e.breite, e.laenge), (0.25, 0.25));
    assert_eq!(e.abstand.as_ref().unwrap().beleg.quelle, "Festlegung");
}

/// Quellen verlassen den Rechner nicht.
#[test]
fn auszug_nennt_flaechen_und_einbauten_ohne_quellen() {
    let mut p = projekt();
    let mut a = luefter(2., 6.);
    a.abstand = Some(Mindestabstand { meter: 0.5, beleg: beleg("Synthetische Festlegung") });
    p.dacheinbau_setzen(&[setzen(a)]).unwrap();
    let v = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert_eq!(v["daecher"][0]["flaechen"].as_array().unwrap().len(), 2);
    assert_eq!(v["einbauten"].as_array().unwrap().len(), 2);
    assert_eq!(v["einbauten"][1]["abstand"]["meter"], 0.5);
    let t = v.to_string();
    assert!(!t.contains("Synthetisch") && !t.contains("quelle"), "{t}");
    assert!((FACHAUFTRAG.auszug)(&plan()).is_err());
}
