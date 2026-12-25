//! SAN-02, SAN-03 · Warmwasser und Zirkulation als Fachauftrag des Agenten.
//! Es läuft kein Sprachmodell. Alle Werte sind frei gewählt und synthetisch.
use super::kreis::{kreisdaten, ruecklaufrohr};
use super::modell::{eingaben, plan_in};
use super::warmwasser::{wasser, wohnung};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::agent::fachauftraege::Fachauftrag;
use crate::app::Plan;
use eframe::egui::Context;
use serde_json::{json, Value};

static FACH: &Fachauftrag = &crate::trinkwasser::warmwasser::FACHAUFTRAG;

/// Prüfnetz mit Warmwasser, einer Wohnung und Zirkulation.
fn plan() -> Box<Plan> {
    let mut p = plan_in(&Context::default());
    let mut v = eingaben();
    v.push(Vorgang::Rohr {
        kennung: "R10".into(),
        rohr: ruecklaufrohr(),
    });
    v.push(Vorgang::Warmwasser {
        strang: 1,
        angabe: wasser(),
    });
    v.push(Vorgang::Nutzungseinheit {
        strang: 1,
        name: "Wohnung 1".into(),
        angabe: Some(wohnung()),
    });
    v.push(Vorgang::Zirkulation {
        strang: 1,
        angabe: kreisdaten(),
    });
    p.trinkwasser_ausfuehren(&v).unwrap();
    p
}
fn beleg() -> Value {
    json!({"titel": "Synthetischer Auftrag", "stand": "2026-12-25"})
}
fn eintrag(feld: &str, wert: f64) -> Value {
    json!({"werte": [{"feld": feld, "wert": wert, "quelle": beleg()}]})
}
fn stand(p: &Plan) -> Kennwerte {
    p.book.trinkwasser.clone()
}
fn warmwasser(angabe: Value) -> Value {
    json!({"vorgang": "warmwasser", "strang": 1, "angabe": angabe})
}

#[test]
fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
    let v = ablauf(
        &mut plan(),
        &Fall {
            fach: FACH,
            gut: warmwasser(eintrag("heiss", 65.)),
            unbekannt: json!({"vorgang": "warmwasser", "strang": 9,
                "angabe": eintrag("heiss", 65.)}),
            stand,
        },
    );
    // Nur die genannte Angabe ändert sich, mit altem und neuem Beleg.
    let eigene = v.aenderungen.iter();
    let eigene: Vec<_> = eigene.filter(|z| !z.titel.starts_with("Folge")).collect();
    assert_eq!(eigene.len(), 1, "{v:?}");
    assert_eq!(eigene[0].titel, "Warmwasser · Temperatur am Erwärmer");
    let (alt, neu) = (&eigene[0].vorher, &eigene[0].nachher);
    let beginnt = |t: &Option<String>, soll: &str| t.as_ref().is_some_and(|t| t.starts_with(soll));
    assert!(beginnt(alt, "60 °C · Quelle: Synthetischer Prüffall"));
    assert!(beginnt(neu, "65 °C · Quelle: Synthetischer Auftrag"));
    assert!(v.unsicher.iter().any(|t| t.contains("am Original prüfen")));
}

/// SAN-02: Annahme, Ablehnung, fehlende Angabe und veralteter Stand.
#[test]
fn jede_operation_zum_warmwasser() {
    let mut p = plan();
    let ohne_quelle = json!({"werte": [{"feld": "heiss", "wert": 65}]});
    operation(
        &mut p,
        FACH,
        &warmwasser(eintrag("heiss", 65.)),
        Some((
            warmwasser(ohne_quelle),
            "Temperatur am Erwärmer in °C: Die Quelle mit Titel und Stand fehlt",
        )),
        stand,
    );
    let einheit = |angabe: Value| {
        json!({"vorgang": "nutzungseinheit", "strang": 1, "name": "Wohnung 1",
            "angabe": angabe})
    };
    let ohne_wert = json!({"werte": [{"feld": "leistung", "quelle": beleg()}]});
    operation(
        &mut p,
        FACH,
        &einheit(eintrag("leistung", 2500.)),
        Some((einheit(ohne_wert), "Heizleistung in W: Der Wert fehlt")),
        stand,
    );
    // Eine unvollständige Zapfung wird nicht ergänzt.
    let ohne_dauer = json!({"zeilen": [{"name": "Dusche", "quelle": beleg(),
        "werte": {"menge": 40, "temperatur": 40, "beginn": 7}}]});
    let e = (FACH.vorschau)(&p, &einheit(ohne_dauer).to_string()).unwrap_err();
    assert!(e.contains("Dusche · Dauer fehlt"), "{e}");
    operation(
        &mut p,
        FACH,
        &json!({"vorgang": "nutzungseinheit_entfernen", "strang": 1, "name": "Wohnung 1"}),
        Some((
            json!({"vorgang": "nutzungseinheit_entfernen", "strang": 1}),
            "`name`",
        )),
        stand,
    );
}

/// SAN-03: dieselben Wege für Kreis und einzelne Strecke.
#[test]
fn jede_operation_zur_zirkulation() {
    let mut p = plan();
    let kreis = |angabe: Value| json!({"vorgang": "zirkulation", "strang": 1, "angabe": angabe});
    let ohne_stand = json!({"werte": [{"feld": "abfall", "wert": 4,
        "quelle": {"titel": "Synthetischer Auftrag"}}]});
    let v = operation(
        &mut p,
        FACH,
        &kreis(eintrag("abfall", 4.)),
        Some((
            kreis(ohne_stand),
            "Zulässiger Temperaturabfall in K: Die Quelle",
        )),
        stand,
    );
    let folge = "Folge · Volumenstrom der Zirkulation";
    assert!(v.aenderungen.iter().any(|z| z.titel == folge), "{v:?}");
    let strecke = |angabe: Value| {
        json!({"vorgang": "zirkulationsstrecke", "strang": 1, "strecke": 9,
            "angabe": angabe})
    };
    let ohne_wert = json!({"werte": [{"feld": "umgebung", "quelle": beleg()}]});
    operation(
        &mut p,
        FACH,
        &strecke(eintrag("umgebung", 5.)),
        Some((
            strecke(ohne_wert),
            "Umgebungstemperatur in °C: Der Wert fehlt",
        )),
        stand,
    );
    // Eine Strecke, die es im Netz nicht gibt, lehnt der Auftrag ab.
    let falsch = kreis(json!({"bezug": ["7", "99"]})).to_string();
    let e = (FACH.vorschau)(&p, &falsch).unwrap_err();
    assert!(e.contains("99 gibt es nicht"), "{e}");
}

/// Die Fachoperation ersetzt den ganzen Block. Der Auftrag nennt nur einzelne
/// Angaben, alle übrigen müssen stehen bleiben.
#[test]
fn nicht_genannte_angaben_bleiben_erhalten() {
    let mut p = plan();
    let auftrag = json!({"vorgang": "nutzungseinheit", "strang": 1, "name": "Wohnung 1",
        "angabe": {"werte": [{"feld": "leistung", "wert": 2500, "quelle": beleg()}],
            "entfernen": ["nutzbar"]}});
    (FACH.ausfuehren)(&mut p, &auftrag.to_string()).unwrap();
    let mut soll = wohnung();
    soll.angaben.remove("nutzbar");
    let neu = Angabe {
        wert: 2500.,
        quelle: Quelle {
            titel: "Synthetischer Auftrag".into(),
            stand: "2026-12-25".into(),
            fundstelle: String::new(),
        },
    };
    soll.angaben.insert("leistung".into(), neu);
    let warm = &p.book.trinkwasser.warm[&1];
    assert_eq!(warm.einheiten["Wohnung 1"], soll);
    assert_eq!(warm.wasser, wasser());
    assert_eq!(warm.kreis, kreisdaten());
}

#[test]
fn keine_freigabe_und_keine_quellen_im_auszug() {
    let p = plan();
    let pruefe = |v: Value| (FACH.vorschau)(&p, &v.to_string());
    let mut v = warmwasser(eintrag("heiss", 65.));
    assert!(pruefe(v.clone()).is_ok());
    v["freigabe"] = json!(true);
    assert!(pruefe(v).is_err());
    assert!(pruefe(json!({"vorgang": "freigeben", "strang": 1})).is_err());
    // Derselbe Wert mit derselben Quelle ist keine Änderung.
    let q = quelle();
    let alt = json!({"werte": [{"feld": "heiss", "wert": 60,
        "quelle": {"titel": q.titel, "stand": q.stand}}]});
    assert!(pruefe(warmwasser(alt))
        .unwrap_err()
        .contains("ändert keine"));

    let a = (FACH.auszug)(&p).unwrap();
    assert!(!a.to_string().contains("Prüffall"), "{a}");
    assert_eq!(a["entnahmestellen"].as_array().unwrap().len(), 3);
    assert!(
        a["eingetragen"].to_string().contains("\"heiss\":60.0"),
        "{a}"
    );
}
