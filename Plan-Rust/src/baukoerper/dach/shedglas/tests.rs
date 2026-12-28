//! BIM-36 · Angaben zur Shedverglasung über dieselbe Fachoperation für Hand
//! und KI-Agent. Alle Kennwerte sind frei gewählte Prüfwerte.
use super::super::FORMAUFTRAG;
use super::*;
use crate::agent::fachauftraege::probe::operation;
use crate::kern::{Doc, Item, Kind as ItemKind};
use serde_json::json;

/// Halle mit 10 × 8 m Außenmaß, 36 cm Außenwand und auf Wunsch einer
/// Innenwand. Darüber 4 Sheds mit 2 : 5, Dachdicke 415 mm, ohne Überstand.
/// Siehe Plan-Rust/Test/BIM-36/Shedverglasung.md.
pub(crate) fn halle(innenwand: Option<(Pt, Pt)>) -> (Plan, String) {
    let e = [Pt::new(0.18, 0.18), Pt::new(9.82, 0.18), Pt::new(9.82, 7.82), Pt::new(0.18, 7.82)];
    let mut waende: Vec<(Pt, Pt, f64)> = (0..4).map(|i| (e[i], e[(i + 1) % 4], 0.36)).collect();
    waende.extend(innenwand.map(|(a, b)| (a, b, 0.12)));
    let mut doc = Doc::default();
    for (i, (a, b, thick)) in waende.into_iter().enumerate() {
        doc.items.push(Item { id: i as u32 + 1, kind: ItemKind::Wall, a, b, thick, ..Item::default() });
    }
    let mut p = Plan::new(&Default::default());
    p.replace(doc, "Halle");
    let mut v = vorgabe(&p, Form::Shed);
    v.typ = TYPEN[0].key.into();
    v.neigung = 0.4f64.atan().to_degrees();
    v.ueberstand = 0.;
    v.masse = Formmasse { sheds: Some(4), ..Default::default() };
    p.dach_aus_gebaeude(Pt::new(5., 1.), &v).unwrap();
    let d = &daecher(&p.book)[0];
    assert!((d.dachtyp().dicke() - 0.415).abs() < 1e-9);
    let id = d.id.clone();
    (p, id)
}
pub(crate) fn beispiel() -> Angaben {
    Angaben {
        aufbau: Some("Prüfverglasung".into()),
        u_wert: Some(1.3),
        g_wert: Some(0.5),
        beleg: Beleg { quelle: "Frei gewählter Prüfwert".into(), stand: "Index A".into() },
    }
}
fn wieder_geoeffnet(b: &Book) -> Book {
    serde_json::from_str(&serde_json::to_string(b).unwrap()).unwrap()
}

#[test]
fn angaben_setzen_zuruecknehmen_und_wieder_oeffnen() {
    let (mut p, id) = halle(None);
    let ohne = p.book.clone();
    // Ein Projekt ohne Angaben schreibt kein neues Feld und bleibt lesbar.
    assert!(!serde_json::to_string(&ohne).unwrap().contains("\"shedglas\""));
    let setzen = |a: Angaben| Aenderung::Shedglas { dach: id.clone(), angaben: Some(a) };
    let bericht = p.dach_setzen(setzen(beispiel())).unwrap();
    assert!(bericht.contains("U-Wert 1,3 W/(m²K)") && bericht.contains("Index A"), "{bericht}");
    assert_eq!(angaben(&p.book, &id), Some(&beispiel()));
    assert_eq!(wieder_geoeffnet(&p.book), p.book);
    let e = p.dach_setzen(setzen(beispiel())).unwrap_err();
    assert!(e.contains("unverändert"), "{e}");
    p.history(false);
    assert_eq!(p.book, ohne);

    // Ohne Beleg, ohne Wert oder außerhalb der Grenzen ändert sich nichts.
    let falsch = [
        (Angaben { beleg: Beleg::default(), ..beispiel() }, "Quelle"),
        (Angaben { aufbau: None, u_wert: None, g_wert: None, ..beispiel() }, "eingeben"),
        (Angaben { u_wert: Some(0.), ..beispiel() }, "U-Wert"),
        (Angaben { g_wert: Some(1.5), ..beispiel() }, "g-Wert"),
    ];
    for (a, grund) in falsch {
        let e = p.dach_setzen(setzen(a)).unwrap_err();
        assert!(e.contains(grund), "{e}");
        assert_eq!(p.book, ohne);
    }
    let e = p.dach_setzen(Aenderung::Shedglas { dach: id.clone(), angaben: None }).unwrap_err();
    assert!(e.contains("keine Angaben"), "{e}");
}

#[test]
fn angaben_folgen_dem_sheddach() {
    let (mut p, id) = halle(None);
    p.dach_setzen(Aenderung::Shedglas { dach: id.clone(), angaben: Some(beispiel()) }).unwrap();
    let mit = p.book.clone();
    // Zahl und Richtung der Sheds lassen die Angaben stehen.
    let masse = Formmasse { sheds: Some(2), richtung: Some(Richtung::Oben), ..Default::default() };
    p.dach_setzen(Aenderung::Formmasse { dach: id.clone(), masse }).unwrap();
    assert_eq!(angaben(&p.book, &id), Some(&beispiel()));
    p.history(false);
    assert_eq!(p.book, mit);
    // Ohne Sheds gibt es kein Glas. Der Bericht nennt das.
    let bericht = p.dach_setzen(Aenderung::Form { dach: id.clone(), form: Form::Sattel }).unwrap();
    assert!(bericht.contains("Angaben zur Shedverglasung entfernt"), "{bericht}");
    assert_eq!(angaben(&p.book, &id), None);
    let e = p.dach_setzen(Aenderung::Shedglas { dach: id.clone(), angaben: Some(beispiel()) }).unwrap_err();
    assert!(e.contains("nur am Sheddach"), "{e}");
    p.history(false);
    assert_eq!(p.book, mit);
    p.dach_setzen(Aenderung::Loeschen { dach: id.clone() }).unwrap();
    assert_eq!(angaben(&p.book, &id), None);
}

#[test]
fn hand_und_agent_setzen_dieselben_angaben() {
    let stand = |p: &Plan| p.book.volumes.clone();
    let (mut p, id) = halle(None);
    let vorher = p.book.clone();
    // Eingabe im Rechtsklickmenü.
    let feld = |t: [&str; 5]| Eingabe(t.map(String::from));
    let hand = feld(["Prüfverglasung", "1,3", "0,5", "Frei gewählter Prüfwert", "Index A"]).lesen().unwrap();
    assert_eq!(hand, beispiel());
    assert_eq!(Eingabe::neu(Some(&hand)).lesen().unwrap(), hand);
    assert!(feld(["", "1.3", "", "Quelle", "Stand"]).lesen().unwrap_err().contains("Komma"));
    assert!(feld(["", "1,3", "", "", "Stand"]).lesen().unwrap_err().contains("Quelle"));
    let nur_u = feld(["", "1,3", "", "Quelle", "Stand"]).lesen().unwrap();
    assert_eq!((nur_u.aufbau, nur_u.u_wert, nur_u.g_wert), (None, Some(1.3), None));
    p.dach_setzen(Aenderung::Shedglas { dach: id.clone(), angaben: Some(hand) }).unwrap();
    let von_hand = stand(&p);
    p.history(false);
    assert_eq!(p.book, vorher);

    let auftrag = json!({"vorgang": "shedverglasung", "dach": id, "aufbau": "Prüfverglasung", "u_wert": 1.3, "g_wert": 0.5,
        "beleg": {"quelle": "Frei gewählter Prüfwert", "stand": "Index A"}});
    let luecke = json!({"vorgang": "shedverglasung", "dach": id, "u_wert": 1.3});
    let v = operation(&mut p, &FORMAUFTRAG, &auftrag, Some((luecke, "Quelle")), stand);
    let zeile = v.aenderungen.iter().find(|z| z.titel == "Shedverglasung · U-Wert").unwrap();
    assert_eq!((zeile.vorher.as_deref(), zeile.nachher.as_deref()), (None, Some("1,3 W/(m²K)")));

    // Der Prüfablauf nimmt seinen Schritt zurück. Direkt ausgeführt ergibt der
    // Auftrag denselben Stand wie die Eingabe von Hand. Nur das Gespräch bleibt
    // nach der Rücknahme im Projekt stehen.
    let mut danach = p.book.clone();
    assert!(danach.agent != vorher.agent, "Der Auftrag steht im Gespräch");
    danach.agent = vorher.agent.clone();
    assert_eq!(danach, vorher);
    (FORMAUFTRAG.ausfuehren)(&mut p, &auftrag.to_string()).unwrap();
    assert_eq!(stand(&p), von_hand);
    let auszug = (FORMAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(auszug.contains(&format!("{id}-g3")) && auszug.contains("Index A"), "{auszug}");
    (FORMAUFTRAG.ausfuehren)(&mut p, &json!({"vorgang": "shedverglasung_entfernen", "dach": id}).to_string()).unwrap();
    assert_eq!(angaben(&p.book, &id), None);
}
