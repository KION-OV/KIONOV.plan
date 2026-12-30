//! LAND-01 · Vermessungsaufnahmen im Verzeichnis der Fachaufträge.
//!
//! Der Agent führt dieselben [`Vorgang`]-Schritte aus wie der Reiter
//! „Aufnahmen“. Er sieht keine Koordinaten. Dateien liest eine Person ein.
use super::{
    abgleich::{Pruefung, Stufe, Weg},
    *,
};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "vermessung",
    titel: "Vermessungsaufnahmen",
    beschreibung: "Aufnahmen vergleichen, Achsen, Einheit, Lage- und Höhenbezug zuordnen und eine Aufnahme als Gelände übernehmen.",
    anleitung: "Fachauftrag Vermessung. Dateien liest eine Person unter „Standort“, „Kataster und OSM“, „Aufnahmen“ ein. Du siehst Namen, Art, Bezüge und Genauigkeit, aber keine Koordinaten.\nBeginne mit „pruefen“. Die Auskunft nennt vertauschte Achsen, eine falsche Einheit und einen Höhenversatz gegenüber den anderen Aufnahmen und dem heutigen Gelände.\n„zuordnen“ ändert nur die genannten Felder, die Datei bleibt unverändert. „tauschen“ vertauscht Ost und Nord. „versatz“ ist ein Zuschlag auf jede Höhe in Metern und braucht einen „beleg“ aus dem Auftrag, etwa einen Festpunkt. Erfinde keinen Beleg und rechne keine Höhensysteme um. „s_lage“ und „s_hoehe“ sind Standardabweichungen in Millimetern.\n„uebernehmen“ ersetzt das Gelände. Massenbilanz, Geländeformen und Bohrprofile des alten Geländes entfallen. Bei einem Höhenversatz braucht es eine „begruendung“ aus dem Auftrag. „projektnull“ ist die absolute Höhe von ±0,00, nur angeben, wenn sie im Auftrag steht.\nMessungen auswerten und Punktwolken bereinigen gehört nach SURVEY.\nGenau ein Vorgang je Antwort. Fehlt eine Angabe, frage nach.",
    schema,
    auszug,
    vorschau,
    ausfuehren: |p, t| match lesen(t)? {
        Auftrag::Pruefen(_) => Err("Die Prüfung gibt nur Auskunft.".into()),
        Auftrag::Vorgang(v) => p.aufnahme_anwenden(&v),
    },
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

enum Auftrag {
    Vorgang(Vorgang),
    /// Reine Auskunft zu einer Aufnahme.
    Pruefen(String),
}
fn lesen(text: &str) -> R<Auftrag> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Pruefen {
        #[serde(rename = "vorgang")]
        _vorgang: String,
        name: String,
    }
    let unlesbar = |e| format!("Auftrag zur Vermessung unlesbar: {e}");
    let v: Value = serde_json::from_str(text).map_err(unlesbar)?;
    if v.get("vorgang") == Some(&json!("pruefen")) {
        let p: Pruefen = serde_json::from_value(v).map_err(unlesbar)?;
        return Ok(Auftrag::Pruefen(p.name));
    }
    serde_json::from_value(v).map(Auftrag::Vorgang).map_err(unlesbar)
}

fn schema() -> Value {
    let (zahl, text, ja) = (json!({"type": "number"}), json!({"type": "string"}), json!({"type": "boolean"}));
    let wahl = |v: Vec<Value>| json!({"type": "string", "enum": v});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("pruefen", &["name"], json!({"name": text})),
        v("zuordnen", &["name"], json!({
            "name": text,
            "art": wahl(Art::ALLE.iter().map(|a| json!(a)).collect()),
            "tauschen": ja,
            "einheit": wahl(Einheit::ALLE.iter().map(|a| json!(a)).collect()),
            "bezug": wahl(["EPSG:25832", "EPSG:25833", "EPSG:3003", "EPSG:3004", "örtlich"].map(|b| json!(b)).into()),
            "hoehensystem": wahl(Hoehensystem::ALLE.iter().map(|a| json!(a)).collect()),
            "versatz": zahl,
            "beleg": text,
            "s_lage": zahl,
            "s_hoehe": zahl,
        })),
        v("uebernehmen", &["name"], json!({"name": text, "grenze_behalten": ja, "begruendung": text, "projektnull": zahl})),
        v("entfernen", &["name"], json!({"name": text})),
    ]})
}

fn bezug(z: &Zuordnung) -> String {
    z.bezug.map_or("örtlich".into(), |b| b.text())
}
fn auszug(p: &Plan) -> R<Value> {
    let s = &p.book.site;
    Ok(json!({
        "aufnahmen": liste(s.aufnahmen.liste.iter().map(|a| {
            let (z, q) = (&a.zuordnung, &a.quelle);
            let ([lage, hoehe], angenommen) = a.genauigkeit();
            json!({
                "name": a.name, "art": z.art, "punkte": q.anzahl(), "messdatum": q.messdatum,
                "tauschen": z.tauschen, "einheit": z.einheit, "einheit_in_datei": q.einheit,
                "bezug": z.kennung(), "hoehensystem": z.hoehensystem, "hoehensystem_in_datei": q.hoehensystem,
                "versatz": rund(z.versatz), "beleg": z.beleg,
                "s_lage": rund(lage), "s_hoehe": rund(hoehe), "genauigkeit_angenommen": angenommen,
            })
        }), 4000),
        "gelaende": s.aufnahmen.uebernommen.as_ref().map(|u| json!({
            "aus": u.name, "datum": u.datum, "danach_geaendert": u.gelaende != s.gelaendesumme(),
        })),
        "gelaende_vorhanden": s.land.is_some(),
        "projektnull": rund(s.datum),
    }))
}

fn unterschiede(p: &Pruefung, v: &mut Vorschau) {
    for x in &p.vergleiche {
        let t = match &x.mass {
            None => "kein Vergleich möglich".into(),
            Some(m) => format!(
                "{} Punkte {}, Versatz {} m, Streuung {} m",
                m.anzahl,
                if m.weg == Weg::Nummern { "mit gleicher Nummer" } else { "über der Fläche" },
                de(m.versatz, 3),
                de(m.streuung, 3)
            ),
        };
        v.aenderungen.push(zeile(format!("Gegen {}", x.mit), None, Some(t)));
    }
    v.unsicher.extend(p.befunde.iter().filter(|b| b.stufe >= Stufe::Hinweis).map(|b| format!("{} {}", b.text, b.hilfe).trim().to_owned()));
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let site = &p.book.site;
    let vorgang = match lesen(text)? {
        Auftrag::Pruefen(name) => {
            let name = &site.aufnahmen.liste[site.aufnahmen.finde(&name)?].name;
            let mut v = Vorschau { betroffen: vec![format!("Aufnahme {name}")], auskunft: true, ..Default::default() };
            unterschiede(&site.aufnahme_pruefen(name)?, &mut v);
            return Ok(v);
        }
        Auftrag::Vorgang(v) => v,
    };
    let (neu, titel) = site.aufnahme_anwenden(&vorgang, &crate::ausgabe::calendar())?;
    let mut v = Vorschau { aenderungen: vec![zeile("Schritt", None, Some(titel))], ..Default::default() };
    match &vorgang {
        Vorgang::Einlesen { .. } => return Err("Dateien liest eine Person ein.".into()),
        Vorgang::Zuordnen { name, .. } => {
            let i = site.aufnahmen.finde(name)?;
            let (a, b) = (&site.aufnahmen.liste[i], &neu.aufnahmen.liste[i]);
            v.betroffen.push(format!("Aufnahme {}", a.name));
            let achsen = |z: &Zuordnung| if z.tauschen { "Ost und Nord getauscht" } else { "wie in der Datei" }.to_owned();
            let felder: [(&str, fn(&Zuordnung) -> String); 6] = [
                ("Art", |z| z.art.name().into()),
                ("Einheit", |z| z.einheit.name().into()),
                ("Lagebezug", bezug),
                ("Höhensystem", |z| z.hoehensystem.name().into()),
                ("Höhenversatz", |z| format!("{} m", de(z.versatz, 3))),
                ("Beleg", |z| z.beleg.clone()),
            ];
            let (x, y) = (&a.zuordnung, &b.zuordnung);
            if x.tauschen != y.tauschen {
                v.aenderungen.push(zeile("Achsen", Some(achsen(x)), Some(achsen(y))));
            }
            for (t, f) in felder {
                if f(x) != f(y) {
                    v.aenderungen.push(zeile(t, Some(f(x)), Some(f(y))));
                }
            }
            unterschiede(&neu.aufnahme_pruefen(name)?, &mut v);
        }
        Vorgang::Uebernehmen { name, .. } => {
            v.betroffen.push("Gelände".into());
            v.betroffen.push(format!("Aufnahme {name}"));
            let punkte = |s: &Site| s.land.as_ref().map(|t| format!("{} Punkte", t.points.len()));
            v.aenderungen.push(zeile("Gelände", punkte(site), punkte(&neu)));
            if site.datum != neu.datum {
                let m = |x: f64| Some(format!("{} m", de(x, 3)));
                v.aenderungen.push(zeile("Höhe von ±0,00", m(site.datum), m(neu.datum)));
            }
            unterschiede(&site.aufnahme_pruefen(name)?, &mut v);
        }
        Vorgang::Entfernen { name } => v.betroffen.push(format!("Aufnahme {name}")),
    }
    Ok(v)
}
