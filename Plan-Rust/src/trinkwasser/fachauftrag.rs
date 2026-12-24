//! KI-10 · Eintrag des Trinkwassers ins Verzeichnis der Fachaufträge.
//! Ausgeführt wird der unveränderte [`Vorgang`].
use super::*;
use crate::agent::fachauftraege::{
    liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau as Fachvorschau,
};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "trinkwasser",
    titel: "Trinkwasser",
    beschreibung: "Kennwerte mit Quelle eintragen, Sanitärobjekte zuordnen und anschließen. Die Vorschau nennt die Folge für die ungünstigste Entnahmestelle.",
    anleitung: "Fachauftrag Trinkwasser. Drücke in Pa (1 bar = 100000 Pa), Dichte in kg/m³, Durchfluss in l/h, Druckverlust des Rohrs in Pa/m, Innendurchmesser in mm, Höhen in m. Jeder Kennwert braucht eine Quelle mit „titel“ und „stand“. Werte und Quellen müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. „strecke“ ersetzt alle Angaben der Strecke. „durchfluss_belegen“ belegt den Durchfluss, der schon im Leitungsnetz steht. „objekt_zuordnen“ mit null löst die Zuordnung. „objekt_anschliessen“ legt eine neue Entnahmestelle an, verbunden mit Punkt „von“. Genau ein Vorgang je Antwort. Keine Aussage zu Hygiene oder Bemessung.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr, text) = (
        json!({"type": "number"}),
        json!({"type": "integer"}),
        json!({"type": "string"}),
    );
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false,
            "required": noetig, "properties": felder})
    };
    let quelle = objekt(
        &["titel", "stand"],
        json!({"titel": text, "stand": text, "fundstelle": text}),
    );
    let angabe = objekt(&["wert", "quelle"], json!({"wert": zahl, "quelle": quelle}));
    let rohr = objekt(
        &["bezeichnung", "innen", "kennlinie", "quelle"],
        json!({"bezeichnung": text, "innen": zahl, "quelle": quelle,
            "kennlinie": {"type": "array", "items": objekt(&["menge", "gefaelle"],
                json!({"menge": zahl, "gefaelle": zahl}))}}),
    );
    let strecke = objekt(
        &[],
        json!({"rohr": text,
            "widerstaende": {"type": "array", "items": objekt(
                &["bezeichnung", "zeta", "anzahl", "quelle"],
                json!({"bezeichnung": text, "zeta": zahl, "anzahl": nr, "quelle": quelle}))},
            "geraete": {"type": "array", "items": objekt(
                &["bezeichnung", "menge", "druck", "quelle"],
                json!({"bezeichnung": text, "menge": zahl, "druck": zahl, "quelle": quelle}))}}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("versorgung", &["strang", "druck", "dichte"],
            json!({"strang": nr, "druck": angabe, "dichte": angabe})),
        v("rohr", &["kennung", "rohr"], json!({"kennung": text, "rohr": rohr})),
        v("rohr_entfernen", &["kennung"], json!({"kennung": text})),
        v("strecke", &["strang", "strecke", "angabe"],
            json!({"strang": nr, "strecke": nr, "angabe": strecke})),
        v("durchfluss_belegen", &["strang", "entnahme", "quelle"],
            json!({"strang": nr, "entnahme": nr, "quelle": quelle})),
        v("mindestdruck", &["strang", "entnahme", "druck"],
            json!({"strang": nr, "entnahme": nr, "druck": angabe})),
        v("objekt_zuordnen", &["strang", "entnahme", "objekt"],
            json!({"strang": nr, "entnahme": nr, "objekt": {"type": ["string", "null"]}})),
        v("objekt_anschliessen", &["strang", "von", "objekt", "hoehe"],
            json!({"strang": nr, "von": nr, "objekt": text, "hoehe": zahl})),
        v("aufraeumen", &["strang"], json!({"strang": nr})),
    ]})
}

/// Punkte, Strecken und offene Angaben. Eingetragene Quellen und Kennlinien
/// bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let netze = crate::netze::trinkwasser::straenge(&p.doc, &p.book);
    if netze.is_empty() {
        return Err("Im Leitungsnetz gibt es noch kein Trinkwasser.".into());
    }
    let punkte = netze.iter().flat_map(|(nr, n)| {
        n.punkte.iter().map(move |(id, q)| {
            json!({"strang": nr, "punkt": id, "name": q.name,
                "entnahme": q.art == Punktart::Entnahme, "durchfluss": q.menge})
        })
    });
    let strecken = netze.iter().flat_map(|(nr, n)| {
        n.strecken.iter().map(move |(id, s)| {
            json!({"strang": nr, "strecke": id, "von": s.von, "nach": s.nach,
                "laenge": rund(s.laenge)})
        })
    });
    let objekte = crate::moebel::sanitaerobjekte(&p.book);
    let objekte = objekte
        .iter()
        .map(|o| json!({"objekt": o.id, "art": o.art}));
    let offen = auswerten(&p.doc, &p.book);
    let offen = offen.iter().flat_map(|a| &a.offen).map(|t| json!(t));
    Ok(json!({
        "punkte": liste(punkte, 1100),
        "strecken": liste(strecken, 900),
        "rohre": liste(p.book.trinkwasser.rohre.keys().map(|k| json!(k)), 300),
        "sanitaerobjekte": liste(objekte, 500),
        "offene_angaben": liste(offen, 500),
    }))
}

/// Alle Quellen, die der Auftrag mitbringt, gleich an welcher Stelle.
fn quellen(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            if let (Some(t), Some(s)) = (
                o.get("titel").and_then(Value::as_str),
                o.get("stand").and_then(Value::as_str),
            ) {
                let q = format!("{t} · {s}");
                if !out.contains(&q) {
                    out.push(q);
                }
            }
            o.values().for_each(|v| quellen(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| quellen(v, out)),
        _ => {}
    }
}

/// Bezeichnung mit Einheit für ein gespeichertes Feld.
fn bezeichnung(feld: &str) -> &str {
    match feld {
        "straenge" => "Trinkwasser",
        "strecken" => "Strecke",
        "entnahmen" => "Entnahmestelle",
        "rohre" => "Rohr",
        "rohr" => "Rohr der Strecke",
        "druck" => "Druck in Pa",
        "mindestdruck" => "Mindestdruck in Pa",
        "dichte" => "Dichte in kg/m³",
        "durchfluss" => "Durchflussbeleg",
        "menge" => "Durchfluss in l/h",
        "gleichzeitigkeit" => "Gleichzeitigkeit",
        "innen" => "Innendurchmesser in mm",
        "kennlinie" => "Kennlinie",
        "widerstaende" => "Einzelwiderstand",
        "zeta" => "Zeta",
        "anzahl" => "Anzahl",
        "geraete" => "Gerät",
        "bezeichnung" => "Bezeichnung",
        "objekt" => "Sanitärobjekt",
        "quelle" => "Quelle",
        _ => feld,
    }
}

/// Zahl ohne Rundung, mit Dezimalkomma.
fn komma(v: &Value) -> String {
    let n = v.as_f64().map_or_else(|| v.to_string(), |n| n.to_string());
    n.replace('.', ",")
}

/// Zerlegt die gespeicherten Kennwerte in einzelne Werte. So zeigt die
/// Vorschau genau das, was sich ändert, gleich über welchen Vorgang.
fn einzeln(p: &Plan, v: &Value, pfad: &str, feld: &str, out: &mut BTreeMap<String, String>) {
    let weiter = |teil: &str| match pfad {
        "" => bezeichnung(teil).to_owned(),
        // Hier steht die frei gewählte Kennung des Rohrs.
        _ if feld == "rohre" => format!("{pfad} {teil}"),
        _ if teil == "wert" => pfad.to_owned(),
        _ if teil.parse::<u32>().is_ok() => format!("{pfad} {teil}"),
        _ => format!("{pfad} · {}", bezeichnung(teil)),
    };
    match v {
        Value::Object(o) if feld == "quelle" => {
            let teile = ["titel", "stand", "fundstelle"].map(|k| o.get(k).and_then(Value::as_str));
            let teile: Vec<&str> = teile.into_iter().flatten().collect();
            out.insert(pfad.to_owned(), teile.join(", "));
        }
        Value::Object(o) => {
            for (k, v) in o {
                // Der Zähler der Eingaben ist kein Kennwert.
                if pfad.is_empty() && k == "revision" {
                    continue;
                }
                let feld = if feld == "rohre" { "" } else { k.as_str() };
                einzeln(p, v, &weiter(k), feld, out);
            }
        }
        Value::Array(a) if feld == "kennlinie" => {
            let punkte: Vec<String> = a
                .iter()
                .map(|s| format!("{} l/h: {} Pa/m", komma(&s["menge"]), komma(&s["gefaelle"])))
                .collect();
            out.insert(pfad.to_owned(), punkte.join("; "));
        }
        Value::Array(a) => {
            for (n, v) in a.iter().enumerate() {
                einzeln(p, v, &weiter(&(n + 1).to_string()), feld, out);
            }
        }
        Value::String(t) if feld == "objekt" => {
            let objekte = crate::moebel::sanitaerobjekte(&p.book);
            let art = objekte.iter().find(|o| o.id == *t).map(|o| o.art);
            out.insert(
                pfad.to_owned(),
                art.unwrap_or("fehlt in der Möblierung").to_owned(),
            );
        }
        Value::String(t) => {
            out.insert(pfad.to_owned(), t.clone());
        }
        Value::Number(_) => {
            out.insert(pfad.to_owned(), komma(v));
        }
        _ => {}
    }
}
fn kennwerte(p: &Plan, k: &Kennwerte) -> R<BTreeMap<String, String>> {
    let v = serde_json::to_value(k).map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    einzeln(p, &v, "", "", &mut out);
    Ok(out)
}

fn vorschau(p: &Plan, text: &str) -> R<Fachvorschau> {
    let vorgang = Vorgang::aus_json(text)?;
    let folgen = p.trinkwasser_vorschau(std::slice::from_ref(&vorgang))?;
    let daten: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut v = Fachvorschau::default();
    for (feld, titel) in [
        ("strang", "Trinkwasser"),
        ("strecke", "Strecke"),
        ("entnahme", "Entnahmestelle"),
        ("von", "Punkt"),
        ("kennung", "Rohr"),
    ] {
        let wert = &daten[feld];
        if let Some(n) = wert.as_u64() {
            v.betroffen.push(format!("{titel} {n:02}"));
        } else if let Some(t) = wert.as_str() {
            v.betroffen.push(format!("{titel} {t}"));
        }
    }
    if let Some(id) = daten["objekt"].as_str() {
        let objekte = crate::moebel::sanitaerobjekte(&p.book);
        let art = objekte.iter().find(|o| o.id == id).map(|o| o.art);
        v.betroffen.extend(art.map(str::to_owned));
    }
    let mut zeilen = folgen.text.lines();
    let was = zeilen.next().unwrap_or_default();
    v.aenderungen
        .push(zeile("Eingabe", None, Some(was.to_owned())));
    let alt = kennwerte(p, &p.book.trinkwasser)?;
    let neu = kennwerte(p, &folgen.book.trinkwasser)?;
    for (titel, wert) in &neu {
        if alt.get(titel) != Some(wert) {
            v.aenderungen
                .push(zeile(titel, alt.get(titel).cloned(), Some(wert.clone())));
        }
    }
    for (titel, wert) in alt.iter().filter(|(t, _)| !neu.contains_key(*t)) {
        v.aenderungen.push(zeile(titel, Some(wert.clone()), None));
    }
    for z in zeilen {
        // „Trinkwasser 01 · bisher: … · neu: …“ oder „… · unverändert: …“
        let geteilt = z
            .split_once(" · bisher: ")
            .and_then(|(t, rest)| Some((t, rest.split_once(" · neu: ")?)));
        v.aenderungen.push(match geteilt {
            Some((t, (alt, neu))) => zeile(t, Some(alt.to_owned()), Some(neu.to_owned())),
            None => zeile("Folge", None, Some(z.to_owned())),
        });
    }
    let mut belege = Vec::new();
    quellen(&daten, &mut belege);
    v.unsicher.extend(
        belege
            .iter()
            .map(|q| format!("Quelle „{q}“ stammt aus dem Auftrag. Bitte am Original prüfen.")),
    );
    for a in auswerten(&p.doc, &folgen.book) {
        if !a.offen.is_empty() {
            v.unsicher.push(format!(
                "{}: Danach sind noch {} Angaben offen.",
                a.netz.name,
                a.offen.len()
            ));
        }
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    p.trinkwasser_json(text)
}

#[cfg(test)]
mod pruefung {
    use super::*;
    use crate::agent::fachauftraege::probe::{self, Fall};
    use eframe::egui::Context;

    /// Prüfnetz aus SAN-01. Entnahmestelle 5 liegt am weitesten entfernt.
    fn plan() -> Box<Plan> {
        let mut p = Box::new(Plan::new(&Context::default()));
        p.load_project(
            crate::beispiel::haus(),
            Book::default(),
            "KI-10 Trinkwasser",
        );
        let mut b = p.book.clone();
        b.network = crate::netze::trinkwasser::pruefnetz(&b);
        let d = p.doc.clone();
        p.try_commit_all(d, b, false).unwrap();
        p
    }
    fn druck(entnahme: u32) -> Value {
        json!({"vorgang": "mindestdruck", "strang": 1, "entnahme": entnahme,
            "druck": {"wert": 100000, "quelle": {"titel": "Synthetischer Prüffall", "stand": "2026-12-23"}}})
    }

    #[test]
    fn agentenauftrag_von_der_antwort_bis_zur_ruecknahme() {
        let mut p = plan();
        let v = probe::ablauf(
            &mut p,
            &Fall {
                fach: &FACHAUFTRAG,
                gut: druck(5),
                unbekannt: druck(99),
                stand: |p| p.book.trinkwasser.clone(),
            },
        );
        assert_eq!(v.betroffen, ["Trinkwasser 01", "Entnahmestelle 05"]);
        // Der Wert selbst steht mit Einheit da.
        let titel = "Trinkwasser 1 · Entnahmestelle 5 · Mindestdruck in Pa";
        let z = v.aenderungen.iter().find(|z| z.titel == titel).unwrap();
        assert_eq!((&z.vorher, z.nachher.as_deref()), (&None, Some("100000")));
        // Herkunft des Werts und offene Angaben stehen bei den Unsicherheiten.
        assert!(v
            .unsicher
            .iter()
            .any(|t| t.contains("Synthetischer Prüffall")));
        assert!(v.unsicher.iter().any(|t| t.contains("Angaben offen")));
    }

    #[test]
    fn vorschau_nennt_alle_werte_eines_rohrs() {
        let p = plan();
        let k = Kennwerte {
            revision: 7,
            rohre: BTreeMap::from([(
                "revision".to_owned(),
                Rohr {
                    bezeichnung: "Erfundenes Rohr".into(),
                    innen: 16.5,
                    kennlinie: vec![
                        Stuetzpunkt {
                            menge: 0.,
                            gefaelle: 0.,
                        },
                        Stuetzpunkt {
                            menge: 500.,
                            gefaelle: 1200.5,
                        },
                    ],
                    quelle: serde_json::from_value(
                        json!({"titel": "Synthetischer Prüffall", "stand": "2026-12-23"}),
                    )
                    .unwrap(),
                },
            )]),
            ..Default::default()
        };
        let w = kennwerte(&p, &k).unwrap();
        assert_eq!(w.len(), 4, "{w:?}");
        assert_eq!(w["Rohr revision · Innendurchmesser in mm"], "16,5");
        assert_eq!(
            w["Rohr revision · Kennlinie"],
            "0 l/h: 0 Pa/m; 500 l/h: 1200,5 Pa/m"
        );
        assert!(w["Rohr revision · Quelle"].starts_with("Synthetischer Prüffall"));
    }

    #[test]
    fn auszug_enthaelt_kein_quellenverzeichnis() {
        let mut p = plan();
        ausfuehren(&mut p, &druck(5).to_string()).unwrap();
        let a = auszug(&p).unwrap();
        assert!(!a.to_string().contains("Synthetischer Prüffall"));
        assert!(a["punkte"].to_string().contains("\"punkt\":5"));
        // Ohne Trinkwasser im Projekt gibt es nichts zu senden.
        p.load_project(crate::beispiel::haus(), Book::default(), "Leer");
        assert!(auszug(&p).is_err());
    }
}
