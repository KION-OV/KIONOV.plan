//! KI-10 · Balkone im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst. Bei vorhandenen Balkonen bleiben nicht genannte
//! Angaben stehen. Startwerte aus dem Formular gelten hier nicht.
use super::anschluss::aussenflaechen;
use super::befund::{befunde, werte, Befund};
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::kern::Doc;
use crate::trinkwasser::block::auftrag::{herkunft, vergleiche, Eintrag};
use serde_json::{json, Map, Value};

/// Offene Punkte, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "balkon",
    titel: "Balkone, Loggien und Terrassen",
    beschreibung: "Balkone, Loggien und Terrassen mit Platte, Gefälle, Abdichtung, Belag, Geländer, Entwässerung, Lagerung und Lastangaben anlegen, ändern oder entfernen. Die Vorschau nennt Flächen, Wandanschluss, Geländerlänge und offene Punkte.",
    anleitung: "Fachauftrag Balkon. Alle Maße in Metern, das Gefälle in Prozent, Lasten in kN/m² und kN/m. Geschosse zählen von unten ab 0, siehe „ebenen“. Koordinaten wie im Plan, y zeigt nach unten. Fehlende Maße erfragen, nie übliche Werte oder Normwerte aus dem Gedächtnis eintragen.\nOhne „bauteil“ entsteht ein neuer Balkon. Mit „bauteil“, etwa BK-01, nennst du nur die Angaben, die sich ändern, null macht eine Angabe wieder offen. „mehrere“ legt alle Balkone in einem Schritt an. „ebene“ ist das Geschoss, von dem man hinaustritt. Der Umriss beginnt an der Außenseite der Wand, siehe „aussenwaende“, nicht an ihrer Achse. „oberkante“ ist die höchste Stelle des Belags über dem Fertigfußboden, darunter negativ. „dicke“ ist der Beton an der höchsten Stelle, seine Unterseite ist waagrecht. „nach“ und „ohne“ zählen die Kanten des genannten Umrisses ab 0, Kante 0 verbindet die ersten beiden Punkte. „art“ keine oder keins heißt ausdrücklich nicht vorgesehen. Was unbekannt ist, weglassen. „trennung“ gibt es nur mit „lagerung“ auskragend. „lasten“ braucht „quelle“ und „stand“. Genau ein Auftrag je Antwort. Keine Aussage zu Tragfähigkeit, Zulässigkeit, Nachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr, text) = (json!({"type": "number"}), json!({"type": "integer"}), json!({"type": "string"}));
    let zahl_offen = json!({"type": ["number", "null"]});
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let wahl = |werte: &[&str]| json!({"type": "string", "enum": werte});
    let offen = |v: Value| json!({"anyOf": [v, {"type": "null"}]});
    let punkte = json!({"type": "array", "items": objekt(&["x", "y"], json!({"x": zahl, "y": zahl}))});
    let lage = json!({"anyOf": [
        variante("art", "keine", &[], json!({})),
        variante("art", "schicht", &["stoff"], json!({"stoff": text, "dicke": zahl_offen})),
        {"type": "null"},
    ]});
    let gelaender = json!({"anyOf": [
        variante("art", "keins", &[], json!({})),
        variante("art", "gelaender", &["hoehe"], json!({"hoehe": zahl, "ohne": {"type": "array", "items": nr}})),
        {"type": "null"},
    ]});
    let lasten = objekt(
        &[],
        json!({"nutzlast": zahl_offen, "ausbaulast": zahl_offen, "holmlast": zahl_offen, "quelle": text, "stand": text}),
    );
    let angabe = objekt(
        &[],
        json!({
            "name": text,
            "art": wahl(&["balkon", "loggia", "terrasse"]),
            "ebene": nr,
            "umriss": punkte,
            "oberkante": zahl,
            "dicke": zahl,
            "gefaelle": offen(objekt(&["prozent", "nach"], json!({"prozent": zahl, "nach": nr}))),
            "abdichtung": lage,
            "belag": lage,
            "gelaender": gelaender,
            "lagerung": offen(wahl(&["auskragend", "stuetzen", "erdreich"])),
            "trennung": zahl_offen,
            "entwaesserung": offen(objekt(&["weg"], json!({"weg": wahl(&["rinne", "ablauf", "kante"]), "ziel": text}))),
            "lasten": offen(lasten),
        }),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("auftrag", wert, noetig, felder);
    json!({"anyOf": [
        v("balkon", &["angabe"], json!({"bauteil": text, "angabe": angabe})),
        v("mehrere", &["balkone"], json!({"balkone": {"type": "array", "items": angabe}})),
        v("entfernen", &["bauteil"], json!({"bauteil": text})),
    ]})
}

fn punkt(p: Pt) -> Value {
    json!([rund(p.x), rund(p.y)])
}

/// Ebenen mit Decke, Außenwände des aktiven Geschosses mit ihren Zugängen,
/// vorhandene Balkone und offene Punkte.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let house = b.house.as_ref().ok_or("Im Projekt gibt es noch keine Geschosse.")?;
    let ebenen = house.levels.iter().enumerate().map(|(i, l)| {
        json!({"nr": i, "name": crate::erschliessung::geschoss(b, i), "aktiv": i == house.active,
            "rohdecke": rund(l.plate.slab), "bodenaufbau": rund(l.plate.finish)})
    });
    let waende = aussenflaechen(&p.doc, b, house.active).into_iter().map(|w| {
        let tueren: Vec<_> = w.zugaenge.iter().map(|(a, b)| json!([punkt(*a), punkt(*b)])).collect();
        json!({"wand": w.id, "aussenseite": [punkt(w.a), punkt(w.b)], "tueren": tueren})
    });
    let balkone = b.balkone.liste.values().map(|x| {
        let mut a = json!(x.angabe);
        // Quellen bleiben auf dem Rechner.
        if let Some(l) = a.get_mut("lasten").and_then(Value::as_object_mut) {
            l.remove("quelle");
            l.remove("stand");
        }
        json!({"bauteil": x.kennung().text(), "angabe": a})
    });
    let offen = befunde(&p.doc, b);
    Ok(json!({
        "ebenen": liste(ebenen, 700),
        "aussenwaende": liste(waende, 1200),
        "balkone": liste(balkone, 1600),
        "offen": liste(offen.iter().map(|o| json!(meldung(o))), 400),
    }))
}
fn meldung(b: &Befund) -> String {
    format!("{} · {}", b.balkon.text(), b.text)
}

/// Ergänzt nicht genannte Angaben aus dem vorhandenen Balkon.
fn ergaenzen(neu: &mut Map<String, Value>, alt: &Value) {
    for (k, v) in alt.as_object().into_iter().flatten() {
        match neu.get_mut(k) {
            None => {
                neu.insert(k.clone(), v.clone());
            }
            Some(Value::Object(n)) if k == "lasten" => ergaenzen(n, v),
            _ => {}
        }
    }
}

/// Nennt fehlende Angaben, bevor der Auftrag gelesen wird.
fn vollstaendig(a: &Value) -> R<()> {
    let pflicht = [
        ("art", "Art"),
        ("ebene", "Geschoss"),
        ("umriss", "Umriss"),
        ("oberkante", "Oberkante"),
        ("dicke", "Plattendicke"),
    ];
    let mut fehlt: Vec<&str> = pflicht.into_iter().filter(|(k, _)| a[*k].is_null()).map(|x| x.1).collect();
    if !a["lasten"].is_null() {
        let leer = |k: &str| a["lasten"][k].as_str().is_none_or(|t| t.trim().is_empty());
        let quelle = [("quelle", "Quelle der Lasten"), ("stand", "Stand der Quelle")];
        fehlt.extend(quelle.into_iter().filter(|(k, _)| leer(k)).map(|x| x.1));
    }
    if fehlt.is_empty() {
        Ok(())
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

/// Der ergänzte Auftrag und die darin genannten Quellen.
fn lesen(b: &Book, text: &str) -> R<(Auftrag, Vec<String>)> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| format!("Auftrag zum Balkon unlesbar: {e}"))?;
    let mut quellen: Vec<String> = Vec::new();
    let mehrere = v["balkone"].as_array().into_iter().flatten();
    for a in std::iter::once(&v["angabe"]).chain(mehrere) {
        if let (Some(q), Some(s)) = (a["lasten"]["quelle"].as_str(), a["lasten"]["stand"].as_str()) {
            let t = format!("{} · {}", q.trim(), s.trim());
            if !quellen.contains(&t) {
                quellen.push(t);
            }
        }
    }
    if let (Some(t), Some(_)) = (v["bauteil"].as_str(), v["angabe"].as_object()) {
        let k = Kennung::try_from(t.to_owned())?;
        let alt = b.balkone.liste.get(&k.0).map(|x| json!(x.angabe));
        let alt = alt.ok_or_else(|| format!("{t} gibt es nicht."))?;
        if let Some(a) = v["angabe"].as_object_mut() {
            ergaenzen(a, &alt);
        }
    }
    match v["auftrag"].as_str() {
        Some("balkon") => vollstaendig(&v["angabe"])?,
        Some("mehrere") => {
            for (i, a) in v["balkone"].as_array().into_iter().flatten().enumerate() {
                vollstaendig(a).map_err(|e| format!("Balkon {}: {e}", i + 1))?;
            }
        }
        _ => {}
    }
    Ok((Auftrag::aus_json(&v.to_string())?, quellen))
}

/// Alle Angaben einzeln, damit die Vorschau genau die Änderung zeigt.
fn eintraege(doc: &Doc, b: &Book) -> Vec<Eintrag> {
    let mut out = Vec::new();
    for x in b.balkone.liste.values() {
        let (k, titel) = (x.kennung().text(), x.titel());
        for (name, wert) in werte(doc, b, x) {
            out.push((format!("{name}/{k}"), format!("{titel} · {name}"), wert));
        }
        let a = &x.angabe;
        if let Some(Gelaender::Gelaender { ohne, .. }) = &a.gelaender {
            if !ohne.is_empty() {
                let namen: Vec<_> = ohne.iter().map(|i| a.kantenname(*i)).collect();
                out.push((format!("ohne/{k}"), format!("{titel} · Kanten ohne Geländer"), namen.join(", ")));
            }
        }
        let ecke = |p: &Pt| format!("{} | {}", zahl(p.x, 2), zahl(p.y, 2));
        let ecken: Vec<_> = a.umriss.iter().take(8).map(ecke).collect();
        let mehr = if a.umriss.len() > 8 { format!(" und {} weitere", a.umriss.len() - 8) } else { String::new() };
        out.push((format!("umriss/{k}"), format!("{titel} · Umriss"), format!("{}{mehr}", ecken.join(" · "))));
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (auftrag, quellen) = lesen(&p.book, text)?;
    let ergebnis = auftrag.anwenden(&p.book)?;
    let mut book = p.book.clone();
    book.balkone = ergebnis.balkone;
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.doc, &p.book), &eintraege(&p.doc, &book));
    v.betroffen = match &auftrag {
        Auftrag::Entfernen { bauteil } => vec![p.book.balkone.liste[&bauteil.0].titel()],
        _ => ergebnis.betroffen.iter().map(|k| book.balkone.liste[&k.0].titel()).collect(),
    };
    let offen: Vec<String> =
        befunde(&p.doc, &book).iter().filter(|b| ergebnis.betroffen.contains(&b.balkon)).map(meldung).collect();
    v.unsicher.extend(offen.iter().take(EINZELN).map(|t| format!("Noch offen: {t}")));
    if offen.len() > EINZELN {
        v.unsicher.push(format!("Noch offen: {} weitere Punkte.", offen.len() - EINZELN));
    }
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (auftrag, _) = lesen(&p.book, text)?;
    auftrag.ausfuehren(p)
}
