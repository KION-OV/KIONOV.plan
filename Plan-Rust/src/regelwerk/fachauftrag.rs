//! KI-10 · Eintrag der Regelprofile ins Verzeichnis der Fachaufträge.
//! Ausgeführt wird der unveränderte [`Vorgang`]. Prüfen, Freigeben und
//! Widerrufen bleiben Personen vorbehalten.
use super::*;
use crate::agent::fachauftraege::{
    liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau, LISTE_BYTES,
};
use crate::app::Plan;
use serde_json::{json, Value};

/// Name, unter dem ein eingefrorener Stand den Agenten nennt.
const AGENT: &str = "KI-Agent";

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "regelprofile",
    titel: "Regelprofile",
    beschreibung: "Projektbezug setzen, Regelprofile aufnehmen, wählen und als Regelstand einfrieren. Prüfen und freigeben kann nur eine Person.",
    anleitung: "Fachauftrag Regelprofile. Ein Profil verweist nur auf ein Regelwerk, es enthält keine Normtexte und keine Tabellenwerte. „bezug“ ersetzt Gebiet und Stichtag vollständig. „aufnehmen“ legt ein Profil im Katalog an. Übernimm Quelle, Fassung und Gültigkeit nur aus dem Auftrag und lass fehlende Felder weg. „waehlen“ und „abwaehlen“ gelten für das Projekt, „einfrieren“ hält die Auswahl fest. Datum als JJJJ-MM-TT, „heute“ steht in „daten“. Prüfen, Freigeben und Widerrufen macht nur eine Person, frage dann zurück.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let text = json!({"type": "string"});
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false,
            "required": noetig, "properties": felder})
    };
    let gebiet = objekt(
        &["land"],
        json!({"land": text, "region": text, "gemeinde": text, "grundstueck": text}),
    );
    let profil = objekt(
        &["kennung", "fassung", "titel"],
        json!({"kennung": text, "fassung": text, "titel": text, "thema": text,
            "quelle": objekt(&["bezeichnung"],
                json!({"bezeichnung": text, "stelle": text, "fundstelle": text})),
            "gebiet": gebiet, "gueltig_ab": text, "gueltig_bis": text}),
    );
    let agent = objekt(
        &["agent"],
        json!({"agent": objekt(&["name"], json!({"name": {"type": "string", "enum": [AGENT]}}))}),
    );
    let fassung = json!({"kennung": text, "fassung": text});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("bezug", &["bezug"], json!({"bezug": objekt(&["gebiet", "stichtag"],
            json!({"gebiet": gebiet, "stichtag": text}))})),
        v("aufnehmen", &["profil"], json!({"profil": profil})),
        v("entfernen", &["kennung", "fassung"], fassung.clone()),
        v("waehlen", &["kennung", "fassung"], fassung.clone()),
        v("abwaehlen", &["kennung"], json!({"kennung": text})),
        v("einfrieren", &["datum", "durch"],
            json!({"bezeichnung": text, "datum": text, "durch": agent})),
    ]})
}

/// Katalog und Bezug ohne Personen, Prüfvermerke und Grundstück.
fn auszug(p: &Plan) -> R<Value> {
    let r = &p.book.regelwerk;
    let g = &r.bezug.gebiet;
    let katalog = r.profile.iter().map(|q| {
        json!({"kennung": q.kennung, "fassung": q.fassung, "titel": q.titel,
            "gewaehlt": r.gewaehlt(q)})
    });
    Ok(json!({
        "heute": crate::ausgabe::calendar(),
        "bezug": {"land": g.land, "region": g.region, "gemeinde": g.gemeinde,
            "grundstueck_eingetragen": !leer(&g.grundstueck), "stichtag": r.bezug.stichtag},
        "katalog": liste(katalog, LISTE_BYTES),
        "regelstaende": r.staende.len(),
    }))
}

/// Alle Angaben eines Profils, die im Katalog landen.
fn beschreibung(q: &RuleProfile) -> String {
    let offen = |t: &str| {
        if leer(t) {
            "offen".to_owned()
        } else {
            t.trim().to_owned()
        }
    };
    let quelle = [
        &q.quelle.bezeichnung,
        &q.quelle.stelle,
        &q.quelle.fundstelle,
    ];
    let quelle: Vec<&str> = quelle
        .iter()
        .map(|t| t.trim())
        .filter(|t| !leer(t))
        .collect();
    let nachweis = q.lizenz.nachweis.trim();
    let person = [&q.verantwortlich.name, &q.verantwortlich.rolle];
    let person: Vec<&str> = person
        .iter()
        .map(|t| t.trim())
        .filter(|t| !leer(t))
        .collect();
    let mut t = format!(
        "{} · Thema {} · Quelle {} · Gebiet {} · Gültig ab {} · bis {} · Lizenz {}{} · Verantwortlich {}",
        q.titel,
        offen(&q.thema),
        offen(&quelle.join(", ")),
        offen(&q.gebiet.text().replace(" · ", ", ")),
        offen(&q.gueltig_ab),
        offen(&q.gueltig_bis),
        q.lizenz.status.titel(),
        if nachweis.is_empty() {
            String::new()
        } else {
            format!(" ({nachweis})")
        },
        offen(&person.join(", ")),
    );
    if !q.ausnahmen.is_empty() {
        t.push_str(&format!(" · {} Ausnahmen", q.ausnahmen.len()));
    }
    if q.beispiel {
        t.push_str(" · Beispiel ohne Geltung");
    }
    t
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    // Weist auch ab, was nur eine Person darf.
    let meldung = p.regelwerk_vorschau_json(AGENT, text)?;
    let alt = &p.book.regelwerk;
    let (neu, _) = Vorgang::aus_json(text)?.anwenden(alt)?;
    let mut v = Vorschau::default();
    if alt.bezug != neu.bezug {
        v.betroffen.push("Projektbezug".into());
        v.aenderungen.push(zeile(
            "Projektbezug",
            Some(alt.bezug.text()),
            Some(neu.bezug.text()),
        ));
        let vorher = &alt.bezug.gebiet.grundstueck;
        if !leer(vorher) && leer(&neu.bezug.gebiet.grundstueck) {
            v.unsicher
                .push("Das eingetragene Grundstück entfällt.".into());
        }
    }
    let name = |q: &RuleProfile| format!("{} · {}", q.kennung, q.fassung);
    for q in &neu.profile {
        let vorher = alt.profil(&q.kennung, &q.fassung);
        if vorher == Some(q) {
            continue;
        }
        v.betroffen.push(name(q));
        v.aenderungen.push(zeile(
            format!("Regelprofil {}", name(q)),
            vorher.map(beschreibung),
            Some(beschreibung(q)),
        ));
        // Lücken im Profil sperren später die Freigabe.
        v.unsicher
            .extend(q.sperren(&neu.bezug).iter().map(Sperre::zeile));
    }
    for q in &alt.profile {
        if neu.profil(&q.kennung, &q.fassung).is_none() {
            v.betroffen.push(name(q));
            v.aenderungen.push(zeile(
                format!("Regelprofil {}", name(q)),
                Some(beschreibung(q)),
                None,
            ));
        }
    }
    let kennungen: BTreeSet<&String> = alt.auswahl.keys().chain(neu.auswahl.keys()).collect();
    for k in kennungen {
        let (x, y) = (alt.auswahl.get(k), neu.auswahl.get(k));
        if x != y {
            if !v.betroffen.iter().any(|b| b.starts_with(k.as_str())) {
                v.betroffen.push(k.clone());
            }
            v.aenderungen.push(zeile(
                format!("Auswahl {k}"),
                Some(x.map_or_else(|| "nicht gewählt".into(), Clone::clone)),
                Some(y.map_or_else(|| "nicht gewählt".into(), Clone::clone)),
            ));
        }
    }
    for s in neu.staende.iter().skip(alt.staende.len()) {
        let titel = format!("Regelstand {}", s.nummer);
        v.betroffen.push(titel.clone());
        v.aenderungen
            .push(zeile(titel, None, Some(meldung.clone())));
        v.unsicher.extend(s.sperren().iter().map(Sperre::zeile));
        v.unsicher
            .push("Der Regelstand ist nicht freigegeben. Das entscheidet eine Person.".into());
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    p.regelwerk_json(AGENT, text)
}

#[cfg(test)]
mod pruefung {
    use super::*;
    use crate::agent::fachauftraege::probe::{self, Fall};
    use eframe::egui::Context;

    /// Katalog mit den erfundenen Beispielprofilen, nichts gewählt.
    fn plan() -> Box<Plan> {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.load_project(
            crate::beispiel::haus(),
            crate::detail::Book::default(),
            "KI-10 Regelprofile",
        );
        p.book.regelwerk.profile = beispiele::profile();
        p
    }
    fn waehlen(kennung: &str, fassung: &str) -> Value {
        json!({"vorgang": "waehlen", "kennung": kennung, "fassung": fassung})
    }

    #[test]
    fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
        let mut p = plan();
        let q = p.book.regelwerk.profile[0].clone();
        let v = probe::ablauf(
            &mut p,
            &Fall {
                fach: &FACHAUFTRAG,
                gut: waehlen(&q.kennung, &q.fassung),
                unbekannt: waehlen("gibt-es-nicht", "2026"),
                stand: |p| p.book.regelwerk.clone(),
            },
        );
        assert_eq!(v.betroffen, [q.kennung.clone()]);
        assert_eq!(v.aenderungen[0].vorher.as_deref(), Some("nicht gewählt"));
        assert_eq!(v.aenderungen[0].nachher, Some(q.fassung));
    }

    #[test]
    fn freigabe_bleibt_einer_person_und_der_auszug_nennt_niemanden() {
        let p = plan();
        let frei = json!({"vorgang": "freigeben", "stand": 1, "person": "Beispielperson",
            "rolle": "Fachplanung", "datum": "2026-12-23"});
        assert!(vorschau(&p, &frei.to_string())
            .unwrap_err()
            .contains("nur eine Person"));
        assert!(!auszug(&p).unwrap().to_string().contains("Beispielperson"));
    }

    #[test]
    fn neues_profil_nennt_seine_luecken() {
        let p = plan();
        let neu = json!({"vorgang": "aufnehmen", "profil":
            {"kennung": "muster-neu", "fassung": "2026", "titel": "Erfundene Regel"}});
        let v = vorschau(&p, &neu.to_string()).unwrap();
        assert_eq!(v.betroffen, ["muster-neu · 2026"]);
        assert!(!v.unsicher.is_empty());
        let text = v.aenderungen[0].nachher.as_ref().unwrap();
        assert!(text.contains("Quelle offen") && text.contains("Verantwortlich offen"));
    }
}
