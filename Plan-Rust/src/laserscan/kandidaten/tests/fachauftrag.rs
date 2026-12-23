//! KI-10 · Scankandidat vom Agenten bestätigt, geprüft und zurückgenommen.
use super::*;
use crate::agent::fachauftraege::probe::{self, Fall};
use serde_json::{json, Value};

static FACH: &crate::agent::fachauftraege::Fachauftrag = &super::super::FACHAUFTRAG;

fn auftrag(kandidat: u32, typ: Option<&str>) -> Value {
    let mut v = json!({"vorgang": "bestaetigen", "kandidat": kandidat});
    if let Some(typ) = typ {
        v["typ"] = json!(typ);
    }
    v
}

#[test]
fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
    let mut q = projekt("Agent", lage(0.));
    q.vormerken();
    let id = q.finde(eckig).id;
    let v = probe::ablauf(
        &mut q.p,
        &Fall {
            fach: FACH,
            gut: auftrag(id, Some(TYP_STUETZE)),
            unbekannt: auftrag(99, Some(TYP_STUETZE)),
            stand: |p| (p.book.kandidaten.clone(), p.book.tragwerk.clone()),
        },
    );
    assert_eq!(v.betroffen[0], format!("K-{id:02}"));
    assert_eq!(v.betroffen.len(), 2, "Kandidat und neue Stütze: {v:?}");
    assert!(v.unsicher.iter().any(|t| t.contains("Baustoff")));
}

#[test]
fn verdeckter_abschnitt_steht_bei_den_unsicherheiten() {
    let mut q = projekt("Agent-Leitung", lage(0.));
    q.vormerken();
    let id = q.finde(verdeckt).id;
    let v = (FACH.vorschau)(&q.p, &auftrag(id, None).to_string()).unwrap();
    assert!(v.unsicher.iter().any(|t| t.contains("angenommen")), "{v:?}");
    // Der Auszug nennt weder den Scan noch seine Lage.
    let auszug = (FACH.auszug)(&q.p).unwrap().to_string();
    assert!(!auszug.contains(&q.scan) && !auszug.contains("Technik"));
    let typen: Value = serde_json::from_str(&auszug).unwrap();
    let typen = typen["typen_stuetze"].as_array().unwrap();
    assert!(typen.iter().any(|t| t["typ"] == TYP_STUETZE));
}

#[test]
fn agent_bestaetigt_nur_vorhandene_kandidaten() {
    let mut q = projekt("Agent-Grenze", lage(0.));
    q.vormerken();
    let id = q.finde(eckig).id;
    let stand = q.p.revision.current();
    for v in [
        json!({"vorgang": "verwerfen", "kandidat": id, "grund": "Prüffall"}),
        json!({"vorgang": "oeffnen", "kandidat": id}),
    ] {
        assert!((FACH.vorschau)(&q.p, &v.to_string()).is_err());
        assert!((FACH.ausfuehren)(&mut q.p, &v.to_string()).is_err());
    }
    assert_eq!(q.p.revision.current(), stand);
}
