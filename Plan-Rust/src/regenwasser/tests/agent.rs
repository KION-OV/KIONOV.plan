//! REG-01 bis REG-03 · Regenwasser als Fachaufträge des Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählte Prüfwerte.
use super::speicher::rueck;
use super::versickerung::mulde;
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::agent::fachauftraege::Vorschau;
use crate::app::Plan;
use crate::baukoerper::dach::Aenderung;
use eframe::egui::Context;
use serde_json::{json, Value};

/// Beispielhaus mit dem L-Dach und diesen Angaben.
fn plan(angaben: Entwaesserung) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.replace(crate::beispiel::haus(), "REG-01");
    let mut d = l_dach();
    d.level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(d)).unwrap();
    let mut b = p.book.clone();
    b.regenwasser = angaben;
    let d = p.doc.clone();
    p.try_commit_all(d, b, false).unwrap();
    p
}
fn voll() -> Entwaesserung {
    l_haus().regenwasser
}
/// Mit Speicher und Mulde.
fn anlagen() -> Entwaesserung {
    Entwaesserung {
        rueckhaltung: rueck(),
        versickerung: mulde(),
        ..voll()
    }
}
fn stand(p: &Plan) -> Entwaesserung {
    p.book.regenwasser.clone()
}
fn json_beleg() -> Value {
    json!({"quelle": "Synthetischer Auftrag", "stand": "2026-12-25"})
}
fn nenne(v: &Vorschau, titel: &str) -> bool {
    v.aenderungen.iter().any(|z| z.titel == titel)
}

#[test]
fn dachentwaesserung_von_der_antwort_bis_zur_ruecknahme() {
    let beiwert = |dach: &str| json!({"vorgang": "beiwert", "dach": dach, "wert": 0.8, "beleg": json_beleg()});
    let v = ablauf(
        &mut plan(voll()),
        &Fall {
            fach: &FACHAUFTRAG,
            gut: beiwert("dach-l"),
            unbekannt: beiwert("fehlt"),
            stand,
        },
    );
    let z = &v.aenderungen[0];
    assert_eq!(z.titel, "Dach 1 · Abflussbeiwert");
    let neu = z.nachher.as_deref();
    assert_eq!(
        neu,
        Some("0,8 · Quelle: Synthetischer Auftrag · 2026-12-25")
    );
    assert!(nenne(&v, "Folge · Fallrohr rohr-sw · Abfluss"), "{v:?}");
}

/// REG-01: Annahme, Ablehnung, fehlende Angabe und veralteter Stand.
#[test]
fn jede_operation_zur_dachentwaesserung() {
    let mut p = plan(voll());
    let faelle = [
        (
            json!({"vorgang": "regen",
                "regen": {"spende": 350, "dauer": 5, "beleg": json_beleg()}}),
            json!({"vorgang": "regen",
                "regen": {"dauer": 5, "beleg": {"quelle": "Synthetischer Auftrag"}}}),
            "Im Auftrag fehlt: Regenspende, Stand der Quelle.",
        ),
        (
            json!({"vorgang": "beiwert", "dach": "dach-l", "wert": 0.8,
                "beleg": json_beleg()}),
            json!({"vorgang": "beiwert", "dach": "dach-l", "wert": 0.8}),
            "Im Auftrag fehlt: Quelle, Stand der Quelle.",
        ),
        (
            json!({"vorgang": "beiwert_entfernen", "dach": "dach-l"}),
            json!({"vorgang": "beiwert_entfernen"}),
            "`dach`",
        ),
        (
            json!({"vorgang": "rinne", "rinne": {"id": "sued", "name": "Rinne Süd",
                "dach": "dach-l", "traufen": [{"teil": 0, "kante": 0}],
                "ablaeufe": ["a-sw"]}}),
            json!({"vorgang": "rinne", "rinne": {"id": "sued", "name": "Rinne Süd",
                "dach": "dach-l", "ablaeufe": ["a-sw"]}}),
            "Im Auftrag fehlt: Traufen.",
        ),
        (
            json!({"vorgang": "rinne_entfernen", "id": "sued"}),
            json!({"vorgang": "rinne_entfernen"}),
            "`id`",
        ),
        (
            json!({"vorgang": "fallrohr", "fallrohr": {"id": "rohr-sw",
                "name": "Fallrohr Südwest", "ablaeufe": ["a-sw"]}}),
            json!({"vorgang": "fallrohr", "fallrohr": {"id": "rohr-sw",
                "ablaeufe": ["a-sw"]}}),
            "Im Auftrag fehlt: Name des Fallrohrs.",
        ),
        (
            json!({"vorgang": "fallrohr_entfernen", "id": "rohr-sw"}),
            json!({"vorgang": "fallrohr_entfernen"}),
            "`id`",
        ),
    ];
    for (gut, luecke, fehlt) in faelle {
        operation(&mut p, &FACHAUFTRAG, &gut, Some((luecke, fehlt)), stand);
    }
    // Dieser Vorgang hat keine Angabe, die fehlen könnte.
    let entfernen = json!({"vorgang": "regen_entfernen"});
    let v = operation(&mut p, &FACHAUFTRAG, &entfernen, None, stand);
    let offen = v.unsicher.iter().any(|t| t.contains("Regenspende fehlt"));
    assert!(offen, "{v:?}");
}

/// Neue Einträge bekommen ihre Kennung vom Programm. Die Vorschau hängt nicht
/// davon ab, sonst ließe sich kein Vorschlag übernehmen.
#[test]
fn neue_rinnen_und_fallrohre_sind_uebernehmbar() {
    let mut p = plan(Entwaesserung {
        rinnen: vec![],
        fallrohre: vec![],
        ..voll()
    });
    let vorschlag = json!({"vorgang": "vorschlag", "dach": "dach-l"});
    let luecke = Some((json!({"vorgang": "vorschlag"}), "`dach`"));
    let v = operation(&mut p, &FACHAUFTRAG, &vorschlag, luecke, stand);
    let rohre = v.aenderungen.iter();
    let rohre = rohre.filter(|z| z.titel.starts_with("Fallrohr · "));
    assert_eq!(rohre.count(), 4, "{v:?}");
    let offen = v.unsicher.iter().any(|t| t.contains("Einleitstelle fehlt"));
    assert!(offen, "{v:?}");

    let rinne = json!({"vorgang": "rinne", "rinne": {"id": "neu", "name": "Rinne Süd",
        "dach": "dach-l", "traufen": [{"teil": 0, "kante": 0}], "ablaeufe": ["a-sw"]}});
    operation(&mut p, &FACHAUFTRAG, &rinne, None, stand);
    let rohr = json!({"vorgang": "fallrohr", "fallrohr": {"id": "neu",
        "name": "Fallrohr Süd", "ablaeufe": ["a-sw"]}});
    operation(&mut p, &FACHAUFTRAG, &rohr, None, stand);
    (FACHAUFTRAG.ausfuehren)(&mut p, &rohr.to_string()).unwrap();
    let f = &p.book.regenwasser.fallrohre[0];
    assert!(f.id != "neu" && f.ziel.is_none());
}

#[test]
fn dachentwaesserung_behaelt_das_ziel_und_kennt_keine_freigabe() {
    let mut p = plan(voll());
    let pruefe = |p: &Plan, v: &Value| (FACHAUFTRAG.vorschau)(p, &v.to_string());
    let rohr = json!({"vorgang": "fallrohr", "fallrohr": {"id": "rohr-sw",
        "name": "Fallrohr Südwest", "ablaeufe": ["a-sw"]}});
    let mut falsch = rohr.clone();
    falsch["freigabe"] = json!(true);
    assert!(pruefe(&p, &falsch).is_err());
    assert!(pruefe(&p, &json!({"vorgang": "freigeben"})).is_err());
    let mut falsch = rohr.clone();
    falsch["fallrohr"]["id"] = json!("rohr-xx");
    assert!(pruefe(&p, &falsch).unwrap_err().contains("gibt es nicht"));
    // Für Speicher und Versickerung gibt es den eigenen Auftrag.
    let e = pruefe(&p, &json!({"vorgang": "rueckhaltung", "angabe": {}})).unwrap_err();
    assert!(e.contains("Rückhaltung und Versickerung"), "{e}");

    let a = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert!(!a.to_string().contains("Synthetischer Prüfwert"), "{a}");
    assert_eq!(a["daecher"][0]["dach"], "dach-l");

    let ziel = p.book.regenwasser.fallrohre[0].ziel.clone();
    assert!(ziel.is_some());
    (FACHAUFTRAG.ausfuehren)(&mut p, &rohr.to_string()).unwrap();
    let f = &p.book.regenwasser.fallrohre[0];
    assert_eq!((f.name.as_str(), &f.ziel), ("Fallrohr Südwest", &ziel));
    // Mit null entfällt das Ziel ausdrücklich.
    let mut ohne = rohr;
    ohne["fallrohr"]["ziel"] = Value::Null;
    (FACHAUFTRAG.ausfuehren)(&mut p, &ohne.to_string()).unwrap();
    assert_eq!(p.book.regenwasser.fallrohre[0].ziel, None);
}

fn quelle() -> Value {
    json!({"titel": "Synthetischer Auftrag", "stand": "2026-12-25"})
}
fn anlage(vorgang: &str, angabe: Value) -> Value {
    json!({"vorgang": vorgang, "angabe": angabe})
}
fn eintrag(feld: &str, wert: f64) -> Value {
    json!({"werte": [{"feld": feld, "wert": wert, "quelle": quelle()}]})
}

#[test]
fn anlagen_von_der_antwort_bis_zur_ruecknahme() {
    let v = ablauf(
        &mut plan(anlagen()),
        &Fall {
            fach: &ANLAGENAUFTRAG,
            gut: anlage("rueckhaltung", eintrag("drossel", 2.)),
            unbekannt: anlage("rueckhaltung", json!({"bezug": ["rohr-xx"]})),
            stand,
        },
    );
    assert_eq!(v.aenderungen[0].titel, "Rückhaltung · Drosselabfluss");
    let folge = "Folge · Rückhaltung · Erforderliches Volumen";
    assert!(nenne(&v, folge), "{v:?}");
}

/// REG-02: Annahme, Ablehnung, fehlende Angabe und veralteter Stand.
#[test]
fn jede_operation_zur_rueckhaltung() {
    let mut p = plan(anlagen());
    let ohne_quelle = json!({"werte": [{"feld": "drossel", "wert": 2}]});
    operation(
        &mut p,
        &ANLAGENAUFTRAG,
        &anlage("rueckhaltung", eintrag("drossel", 2.)),
        Some((
            anlage("rueckhaltung", ohne_quelle),
            "Drosselabfluss in l/s: Die Quelle mit Titel und Stand fehlt",
        )),
        stand,
    );
    let reihe = |werte: Value| {
        let zeile = json!({"name": "D 10", "werte": werte, "quelle": quelle()});
        anlage("rueckhaltung", json!({"zeilen": [zeile]}))
    };
    operation(
        &mut p,
        &ANLAGENAUFTRAG,
        &reihe(json!({"dauer": 10, "spende": 200})),
        Some((reihe(json!({"dauer": 10})), "Regenspende fehlt")),
        stand,
    );
}

/// REG-03: dieselben Wege für die Versickerung.
#[test]
fn jede_operation_zur_versickerung() {
    let mut p = plan(anlagen());
    let ohne_wert = json!({"werte": [{"feld": "kf", "quelle": quelle()}]});
    let v = operation(
        &mut p,
        &ANLAGENAUFTRAG,
        &anlage("versickerung", eintrag("kf", 1e-4)),
        Some((
            anlage("versickerung", ohne_wert),
            "Durchlässigkeitsbeiwert kf in m/s: Der Wert fehlt",
        )),
        stand,
    );
    let folge = "Folge · Versickerung · Erforderliches Muldenvolumen";
    assert!(nenne(&v, folge), "{v:?}");
}

/// Nutzt die Versickerung die Regenreihe der Rückhaltung, nennt ein Auftrag
/// zur Rückhaltung auch die Folge für die Versickerung.
#[test]
fn geteilte_regenreihe_nennt_beide_anlagen() {
    let mut p = plan(anlagen());
    let teilen = json!({"wahl": [{"feld": "reihe", "wert": "rueckhaltung"}],
        "zeilen": [], "entfernen": ["ort", "haeufigkeit"]});
    let teilen = anlage("versickerung", teilen);
    (ANLAGENAUFTRAG.ausfuehren)(&mut p, &teilen.to_string()).unwrap();
    // Alles andere an der Versickerung bleibt stehen.
    let neu = &p.book.regenwasser.versickerung;
    assert!(neu.posten.is_empty());
    assert_eq!(
        (&neu.angaben, &neu.bezug),
        (&mulde().angaben, &mulde().bezug)
    );

    let zeile = json!({"name": "D 10", "quelle": quelle(),
        "werte": {"dauer": 10, "spende": 200}});
    let reihe = anlage("rueckhaltung", json!({"zeilen": [zeile]}));
    let v = (ANLAGENAUFTRAG.vorschau)(&p, &reihe.to_string()).unwrap();
    assert_eq!(v.betroffen, ["Rückhaltung", "Versickerung"]);
    let folge = "Folge · Versickerung · Erforderliches Muldenvolumen";
    assert!(nenne(&v, folge), "{v:?}");
}

#[test]
fn anlagen_ohne_freigabe_und_auszug_ohne_ort() {
    let p = plan(anlagen());
    let mut falsch = anlage("rueckhaltung", eintrag("drossel", 2.));
    falsch["freigabe"] = json!(true);
    for v in [falsch, json!({"vorgang": "regen_entfernen"})] {
        assert!((ANLAGENAUFTRAG.vorschau)(&p, &v.to_string()).is_err());
    }
    let a = (ANLAGENAUFTRAG.auszug)(&p).unwrap();
    let text = a.to_string();
    assert!(!text.contains("Musterort") && !text.contains("Prüfwert"));
    assert_eq!(a["eingetragen"]["rueckhaltung"]["zeilen"], 6);
    assert_eq!(a["fallrohre"].as_array().unwrap().len(), 4);
}
