//! SAN-04, SAN-05 · Schmutzwasser als Fachauftrag des Agenten. Es läuft kein
//! Sprachmodell. Alle Werte sind frei gewählt und synthetisch.
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::app::Plan;
use eframe::egui::Context;
use serde_json::{json, Value};

/// Beispielhaus mit Prüfnetz und diesen Angaben.
fn plan(s: Strang) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(
        crate::beispiel::haus(),
        Book::default(),
        "SAN-04 Schmutzwasser",
    );
    let mut b = p.book.clone();
    b.network = abwassernetz(&b);
    b.abwasser.straenge.insert(1, s);
    let d = p.doc.clone();
    p.try_commit_all(d, b, false).unwrap();
    p
}
fn beleg() -> Value {
    json!({"titel": "Synthetischer Auftrag", "stand": "2026-12-25"})
}
fn eintrag(feld: &str, wert: f64) -> Value {
    json!({"werte": [{"feld": feld, "wert": wert, "quelle": beleg()}]})
}
fn ohne_wert(feld: &str) -> Value {
    json!({"werte": [{"feld": feld, "quelle": beleg()}]})
}
fn ohne_quelle(feld: &str, wert: f64) -> Value {
    json!({"werte": [{"feld": feld, "wert": wert}]})
}
fn ganz(vorgang: &str, angabe: Value) -> Value {
    json!({"vorgang": vorgang, "strang": 1, "angabe": angabe})
}
fn stand(p: &Plan) -> Abwasser {
    p.book.abwasser.clone()
}

#[test]
fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
    let gegenstand = |nr: u32| {
        json!({"vorgang": "gegenstand", "strang": 1, "gegenstand": nr,
            "angabe": eintrag("du", 2.5)})
    };
    let v = ablauf(
        &mut plan(strang()),
        &Fall {
            fach: &FACHAUFTRAG,
            gut: gegenstand(WC),
            // Punkt 2 ist ein Zusammenfluss.
            unbekannt: gegenstand(2),
            stand,
        },
    );
    assert_eq!(v.betroffen, ["Abwasser 01", "Gegenstand 5 WC"]);
    let z = &v.aenderungen[0];
    assert_eq!(z.titel, "Gegenstand 5 · Anschlusswert DU");
    let neu = z.nachher.as_deref().unwrap();
    assert!(neu.starts_with("2,5 l/s · Quelle: Synthetischer Auftrag"));
}

/// SAN-04: Annahme, Ablehnung, fehlende Angabe und veralteter Stand.
#[test]
fn jede_operation_zum_schmutzwasser() {
    let mut p = plan(strang());
    operation(
        &mut p,
        &FACHAUFTRAG,
        &ganz("vorgaben", eintrag("k", 0.7)),
        Some((
            ganz("vorgaben", ohne_quelle("k", 0.7)),
            "Abflusskennzahl K: Die Quelle mit Titel und Stand fehlt",
        )),
        stand,
    );
    let gegenstand = |angabe: Value| json!({"vorgang": "gegenstand", "strang": 1, "gegenstand": WC, "angabe": angabe});
    operation(
        &mut p,
        &FACHAUFTRAG,
        &gegenstand(eintrag("du", 2.5)),
        Some((
            gegenstand(ohne_wert("du")),
            "Anschlusswert DU in l/s: Der Wert fehlt",
        )),
        stand,
    );
    let strecke =
        |angabe: Value| json!({"vorgang": "strecke", "strang": 1, "strecke": 12, "angabe": angabe});
    operation(
        &mut p,
        &FACHAUFTRAG,
        &strecke(eintrag("innen", 100.)),
        Some((
            strecke(ohne_quelle("innen", 100.)),
            "Innendurchmesser in mm: Die Quelle",
        )),
        stand,
    );
    // Angaben zu einer Strecke, die es im Netz nicht mehr gibt.
    let mut s = strang();
    s.strecken.insert(99, block(&[("innen", 100.)]));
    let v = operation(
        &mut plan(s),
        &FACHAUFTRAG,
        &json!({"vorgang": "aufraeumen", "strang": 1}),
        Some((json!({"vorgang": "aufraeumen"}), "`strang`")),
        stand,
    );
    let z = &v.aenderungen[0];
    assert_eq!(z.titel, "Strecke 99 · Innendurchmesser");
    assert!(z.vorher.is_some() && z.nachher.is_none());
}

/// SAN-05: dieselben Wege für Höhen und Verlegung.
#[test]
fn jede_operation_zu_den_sohlhoehen() {
    let mut p = plan(strang());
    operation(
        &mut p,
        &FACHAUFTRAG,
        &ganz("hoehen", eintrag("kanal", -1.3)),
        Some((
            ganz("hoehen", ohne_wert("kanal")),
            "Sohlhöhe des Kanals am Anschluss in m: Der Wert fehlt",
        )),
        stand,
    );
    let lage = |wahl: Value| {
        json!({"vorgang": "strecke", "strang": 1, "strecke": 13,
            "angabe": {"wahl": [wahl]}})
    };
    let v = operation(
        &mut p,
        &FACHAUFTRAG,
        &lage(json!({"feld": "lage", "wert": "erde"})),
        Some((lage(json!({"feld": "lage"})), "Verlegung: Die Angabe fehlt")),
        stand,
    );
    let z = &v.aenderungen[0];
    assert_eq!(z.titel, "Strecke 13 · Verlegung");
    assert_eq!(z.nachher.as_deref(), Some("Im Erdreich"));
}

#[test]
fn nicht_genannte_angaben_bleiben_und_eine_freigabe_gibt_es_nicht() {
    let mut p = plan(strang());
    let gut = ganz("vorgaben", eintrag("k", 0.7));
    let mut mit_freigabe = gut.clone();
    mit_freigabe["freigabe"] = json!(true);
    // Diese Lüftungsart gibt es nur an einer Strecke.
    let leitung = json!({"wahl": [{"feld": "lueftung", "wert": "leitung"}]});
    for falsch in [
        mit_freigabe,
        json!({"vorgang": "freigeben", "strang": 1}),
        ganz("vorgaben", leitung),
    ] {
        assert!((FACHAUFTRAG.vorschau)(&p, &falsch.to_string()).is_err());
    }
    let a = (FACHAUFTRAG.auszug)(&p).unwrap();
    assert!(!a.to_string().contains("Prüffall"), "{a}");
    assert_eq!(a["gegenstaende"].as_array().unwrap().len(), 3);

    (FACHAUFTRAG.ausfuehren)(&mut p, &gut.to_string()).unwrap();
    let neu = &p.book.abwasser.straenge[&1];
    let mut soll = strang();
    let k = neu.vorgaben.angaben["k"].clone();
    assert_eq!(k.wert, 0.7);
    assert_eq!(k.quelle.titel, "Synthetischer Auftrag");
    soll.vorgaben.angaben.insert("k".into(), k);
    assert_eq!(*neu, soll);
}
