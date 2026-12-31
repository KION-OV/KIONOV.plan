//! KI-10 · Erschließung im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst. Bei vorhandenen Bauteilen bleiben nicht genannte
//! Angaben stehen. Startwerte aus dem Formular gelten hier nicht.
use super::befund::{geschoss, Befund, Ebenenstand};
use super::fenster::werte;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{herkunft, vergleiche, Eintrag};
use serde_json::{json, Map, Value};

/// Offene Punkte, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "erschliessung",
    titel: "Rampen, Schächte und Aufzüge",
    beschreibung: "Rampen, Installationsschächte und Aufzüge anlegen, ändern oder entfernen und ihre Deckenöffnungen nachführen. Die Vorschau nennt Steigung, Lauflänge, Öffnungen, offene Punkte und erreichbare Ebenen.",
    anleitung: "Fachauftrag Erschließung. Alle Maße in Metern, die größte Steigung in Prozent. Geschosse zählen von unten ab 0, siehe „ebenen“. Koordinaten wie im Plan, y zeigt nach unten. Fehlende Maße erfragen, nie übliche Werte oder Normwerte aus dem Gedächtnis eintragen.\nOhne „bauteil“ entsteht ein neues Bauteil. Mit „bauteil“, etwa RA-01 oder SC-01, nennst du nur die Angaben, die sich ändern. Eine Rampe folgt „punkte“ vom unteren zum oberen Ende, waagrecht oder senkrecht im Plan. „lauf“ ist die größte Lauflänge zwischen Podesten, „dicke“ lotrecht gemessen. Ohne „hoehe“ führt sie ins Geschoss darüber. „grenze“ braucht „quelle“ und „stand“. Ein Schacht reicht von „von“ bis „bis“, „kontur“ ist die lichte Kontur, „wand“ 0 bei vorhandenen Wänden. Ohne „aufzug“ ist es ein Installationsschacht. „tuerseite“ zählt die Kanten der Kontur ab 0. „halte“ nennt alle Geschosse mit Tür, das erste ist „von“, das letzte „bis“. Die Grube schneidet die Platte des untersten Halts aus. „sohle“ und „grubenwand“ sind die Dicken von Grubensohle und Grubenwänden, ohne Angabe im Auftrag weglassen. Ohne „grubenwand“ gilt „wand“. „vorplatzhoehe“ ist die projektbezogene freie Höhe über dem Fußboden an allen Halten. Nur mit „hoehe“ in Metern, „quelle“ und „stand“ zusammen setzen. Nie aus der Türhöhe ableiten. Weglassen erhält die bisherige Angabe, null entfernt sie auf Wunsch. „nachfuehren“ passt Öffnungen und Steigung an geänderte Decken und Geschosshöhen an. Genau ein Auftrag je Antwort. Keine Aussage zu Zulässigkeit, Nachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr, text) = (json!({"type": "number"}), json!({"type": "integer"}), json!({"type": "string"}));
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let punkte = json!({"type": "array", "items": objekt(&["x", "y"], json!({"x": zahl, "y": zahl}))});
    let gelaender = json!({"anyOf": [
        variante("art", "keins", &[], json!({})),
        variante("art", "handlauf", &["hoehe"], json!({"hoehe": zahl})),
        variante("art", "gelaender", &["hoehe"], json!({"hoehe": zahl})),
    ]});
    let grenze = objekt(&["steigung", "quelle", "stand"], json!({"steigung": zahl, "quelle": text, "stand": text}));
    let rampe = objekt(
        &[],
        json!({"name": text, "von": nr, "hoehe": {"type": ["number", "null"]}, "punkte": punkte,
            "breite": zahl, "lauf": zahl, "podest": zahl, "dicke": zahl, "gelaender": gelaender, "grenze": grenze}),
    );
    let aufzug = objekt(
        &[],
        json!({"kabine_breite": zahl, "kabine_tiefe": zahl, "tuerseite": nr, "tuer_breite": zahl,
            "tuer_hoehe": zahl, "halte": {"type": "array", "items": nr}, "grube": zahl, "kopf": zahl,
            "sohle": {"type": ["number", "null"]}, "grubenwand": {"type": ["number", "null"]},
            "vorplatz": zahl, "vorplatzhoehe": {"anyOf": [
                {"type": "null"},
                objekt(&["hoehe","quelle","stand"], json!({"hoehe": zahl, "quelle": text, "stand": text}))
            ]}}),
    );
    let schacht = objekt(
        &[],
        json!({"name": text, "von": nr, "bis": nr, "kontur": punkte, "wand": zahl, "aufzug": aufzug}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("auftrag", wert, noetig, felder);
    json!({"anyOf": [
        v("rampe", &["angabe"], json!({"bauteil": text, "angabe": rampe})),
        v("schacht", &["angabe"], json!({"bauteil": text, "angabe": schacht})),
        v("entfernen", &["bauteil"], json!({"bauteil": text})),
        v("nachfuehren", &[], json!({"bauteil": text})),
    ]})
}

/// Ebenen mit Umriss, vorhandene Bauteile und offene Punkte.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let house = b.house.as_ref().ok_or("Im Projekt gibt es noch keine Geschosse.")?;
    let h = Hoehen::aus(b);
    let stand = uebersicht(b);
    let ebenen = stand.iter().map(|s| {
        let u = &house.levels[s.ebene].plate.outline;
        let ecken: Vec<_> = u.iter().take(12).map(|p| json!([rund(p.x), rund(p.y)])).collect();
        let loch = |(lo, hi): (crate::kern::Pt, crate::kern::Pt)| {
            json!([rund(lo.x), rund(lo.y), rund(hi.x), rund(hi.y)])
        };
        // BIM-27: Eine Treppe steht wie bisher als ein Rechteck da.
        let mut treppen: Vec<Value> = house.loecher(s.ebene + 1).into_iter().map(loch).collect();
        let treppe = if treppen.len() > 1 { json!(treppen) } else { treppen.pop().unwrap_or(Value::Null) };
        json!({"nr": s.ebene, "name": geschoss(b, s.ebene), "z": rund(h.z(s.ebene)),
            "licht": rund(h.decke_unten(s.ebene) - h.z(s.ebene)), "umriss": ecken, "treppe": treppe,
            "erreichbar": s.erreichbar, "stufenlos": s.stufenlos})
    });
    // Quellen bleiben auf dem Rechner.
    let ohne_quelle = |v: Value| {
        let mut v = v;
        for pfad in ["/grenze", "/aufzug/vorplatzhoehe"] {
            let Some(g) = v.pointer_mut(pfad).and_then(Value::as_object_mut) else { continue };
            g.remove("quelle");
            g.remove("stand");
        }
        v
    };
    let e = &b.erschliessung;
    let rampen = e.rampen.values().map(|r| {
        json!({"bauteil": r.bauteil().kennung(), "angabe": ohne_quelle(json!(r.angabe)), "steigung": rund(r.steigung * 100.)})
    });
    let schaechte = e.schaechte.values().map(|s| json!({"bauteil": s.bauteil().kennung(), "angabe": ohne_quelle(json!(s.angabe))}));
    let offen = befunde(&p.doc, b);
    Ok(json!({
        "ebenen": liste(ebenen, 1700),
        "rampen": liste(rampen, 900),
        "schaechte": liste(schaechte, 1000),
        "offen": liste(offen.iter().map(|o| json!(meldung(o))), 400),
    }))
}
fn meldung(b: &Befund) -> String {
    format!("{} · {}", b.bauteil.kennung(), b.text)
}

/// Ergänzt nicht genannte Angaben aus dem vorhandenen Bauteil.
fn ergaenzen(neu: &mut Map<String, Value>, alt: &Value) {
    for (k, v) in alt.as_object().into_iter().flatten() {
        match neu.get_mut(k) {
            None => {
                neu.insert(k.clone(), v.clone());
            }
            Some(Value::Object(n)) if k == "aufzug" => ergaenzen(n, v),
            _ => {}
        }
    }
}

/// Nennt fehlende Angaben, bevor der Auftrag gelesen wird.
fn vollstaendig(v: &Value) -> R<()> {
    let a = &v["angabe"];
    let pflicht: &[(&str, &str)] = match v["auftrag"].as_str() {
        Some("rampe") => &[
            ("von", "Geschoss am unteren Ende"),
            ("punkte", "Lauflinie"),
            ("breite", "Breite"),
            ("lauf", "größte Lauflänge"),
            ("podest", "Podestlänge"),
            ("dicke", "Dicke"),
        ],
        Some("schacht") => &[
            ("von", "unterstes Geschoss"),
            ("bis", "oberstes Geschoss"),
            ("kontur", "lichte Kontur"),
            ("wand", "Wanddicke"),
        ],
        _ => &[],
    };
    let mut fehlt: Vec<&str> = pflicht.iter().filter(|(k, _)| a[*k].is_null()).map(|x| x.1).collect();
    if !a["aufzug"].is_null() {
        let aufzug = [
            ("kabine_breite", "Kabinenbreite"),
            ("kabine_tiefe", "Kabinentiefe"),
            ("tuerseite", "Türseite"),
            ("tuer_breite", "lichte Türbreite"),
            ("tuer_hoehe", "Türhöhe"),
            ("halte", "Haltestellen"),
            ("grube", "Schachtgrube"),
            ("kopf", "Schachtkopf"),
            ("vorplatz", "freie Fläche vor der Tür"),
        ];
        fehlt.extend(aufzug.into_iter().filter(|(k, _)| a["aufzug"][*k].is_null()).map(|x| x.1));
    }
    if !a["grenze"].is_null() {
        let grenze = [("quelle", "Quelle der größten Steigung"), ("stand", "Stand der Quelle")];
        let leer = |k: &str| a["grenze"][k].as_str().is_none_or(|t| t.trim().is_empty());
        fehlt.extend(grenze.into_iter().filter(|(k, _)| leer(k)).map(|x| x.1));
    }
    if fehlt.is_empty() {
        Ok(())
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

/// Der ergänzte Auftrag und die darin genannten Quellen.
fn lesen(b: &Book, text: &str) -> R<(Auftrag, Vec<String>)> {
    let mut v: Value =
        serde_json::from_str(text).map_err(|e| format!("Auftrag zur Erschließung unlesbar: {e}"))?;
    let quellen = [&v["angabe"]["grenze"], &v["angabe"]["aufzug"]["vorplatzhoehe"]]
        .into_iter()
        .filter_map(|g| Some(format!("{} · {}", g["quelle"].as_str()?.trim(), g["stand"].as_str()?.trim())))
        .collect();
    if let (Some(t), Some(_)) = (v["bauteil"].as_str(), v["angabe"].as_object()) {
        let e = &b.erschliessung;
        let alt = match Bauteil::try_from(t.to_owned())? {
            Bauteil::Rampe(id) => e.rampen.get(&id).map(|r| json!(r.angabe)),
            Bauteil::Schacht(id) => e.schaechte.get(&id).map(|s| json!(s.angabe)),
        };
        let alt = alt.ok_or_else(|| format!("{t} gibt es nicht."))?;
        if let Some(a) = v["angabe"].as_object_mut() {
            ergaenzen(a, &alt);
        }
    }
    vollstaendig(&v)?;
    Ok((Auftrag::aus_json(&v.to_string())?, quellen))
}

/// Alle Angaben einzeln, dazu die geführten Öffnungen der Decken.
fn eintraege(b: &Book) -> Vec<Eintrag> {
    let e = &b.erschliessung;
    let mut out = Vec::new();
    for (x, titel) in e.liste() {
        let k = x.kennung();
        let mut neu = |key: &str, name: String, text: String| out.push((format!("{key}/{k}"), name, text));
        for (name, wert) in werte(b, x) {
            neu(name, format!("{titel} · {name}"), wert);
        }
        match x {
            Bauteil::Rampe(id) => {
                let a = &e.rampen[&id].angabe;
                let grenze = a.grenze.as_ref().map_or(String::new(), |g| {
                    format!(" · höchstens {} %, Quelle: {} · {}", zahl(g.steigung, 2), g.quelle, g.stand)
                });
                let seiten = match a.gelaender {
                    Gelaender::Keins => "ohne Handlauf".to_owned(),
                    Gelaender::Handlauf { hoehe } => format!("Handlauf {} m", zahl(hoehe, 2)),
                    Gelaender::Gelaender { hoehe } => format!("Geländer {} m", zahl(hoehe, 2)),
                };
                neu(
                    "angaben",
                    format!("{titel} · Angaben"),
                    format!(
                        "Läufe bis {} m, Podeste {} m, Dicke {} m, {seiten}{grenze}",
                        zahl(a.lauf, 2),
                        zahl(a.podest, 2),
                        zahl(a.dicke, 2)
                    ),
                );
                neu("linie", format!("{titel} · Lauflinie"), punkte(&a.punkte));
            }
            Bauteil::Schacht(id) => {
                let a = &e.schaechte[&id].angabe;
                neu("wand", format!("{titel} · Wanddicke"), format!("{} m", zahl(a.wand, 3)));
                neu("kontur", format!("{titel} · Lichte Kontur"), punkte(&a.kontur));
                if let Some(x) = &a.aufzug {
                    let halte: Vec<_> = x.halte.iter().map(|i| geschoss(b, *i)).collect();
                    let text = format!(
                        "{} · Grube {} m, Kopf {} m, freie Fläche {} m",
                        halte.join(", "),
                        zahl(x.grube, 2),
                        zahl(x.kopf, 2),
                        zahl(x.vorplatz, 2)
                    );
                    neu("halte", format!("{titel} · Haltestellen"), text);
                    let licht = x.vorplatzhoehe.as_ref().map_or_else(
                        || "offen".to_string(),
                        |h| format!("{} m · {} · {}", zahl(h.hoehe, 3), h.quelle, h.stand),
                    );
                    neu("vorplatzhoehe", format!("{titel} · Freie Höhe an allen Halten"), licht);
                }
            }
        }
    }
    for d in b.decken.liste.values() {
        let namen: Vec<_> = d
            .oeffnungen
            .iter()
            .map(|o| format!("{} {} m²", o.name, zahl(crate::platte::flaeche(&o.kontur), 2)))
            .collect();
        if !namen.is_empty() {
            out.push((format!("decke/{}", d.id), format!("Decke D-{:02} · Öffnungen", d.id), namen.join(", ")));
        }
    }
    out
}
fn punkte(p: &[Pt]) -> String {
    let k: Vec<_> = p.iter().take(8).map(|p| format!("{} | {}", zahl(p.x, 2), zahl(p.y, 2))).collect();
    let mehr = if p.len() > 8 { format!(" und {} weitere", p.len() - 8) } else { String::new() };
    format!("{}{mehr}", k.join(" · "))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (auftrag, quellen) = lesen(&p.book, text)?;
    let mut book = p.book.clone();
    auftrag.anwenden(&p.book)?.eintragen(&mut book);
    let mut v = Vorschau::default();
    let (mut alt, mut neu) = (eintraege(&p.book), eintraege(&book));
    let folge = |l: &mut Vec<Eintrag>, b: &Book| {
        let stand: Vec<Ebenenstand> = uebersicht(b);
        l.push(("ebenen".into(), "Folge · Erreichbare Ebenen".into(), befund::luecken(b, &stand)));
    };
    folge(&mut alt, &p.book);
    folge(&mut neu, &book);
    vergleiche(&mut v, &alt, &neu);
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).filter(|t| !t.starts_with("Folge")).collect();
    let offen: Vec<String> = befunde(&p.doc, &book).iter().map(meldung).collect();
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
