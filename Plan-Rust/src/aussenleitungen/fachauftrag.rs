//! KI-10 · Leitungen im Außenbereich im Verzeichnis der Fachaufträge. Der
//! Fachteil ist der [`Vorgang`] selbst. Bei vorhandenen Teilen bleiben nicht
//! genannte Angaben stehen. Fehlende Höhen und Belege füllt niemand auf.
use super::fenster::werte;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::kern::Doc;
use crate::trinkwasser::block::auftrag::{herkunft, vergleiche, Eintrag};
use serde_json::{json, Map, Value};

/// Offene Punkte, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "aussenleitungen",
    titel: "Leitungen & Hausanschlüsse",
    beschreibung: "Vorhandene und geplante Leitungen, Schächte und Hausanschlüsse im Außenbereich eintragen, Ortungen anfordern und Messungen übernehmen. Die Vorschau nennt Gefälle, Überdeckung, Querungen mit Baugrube und Stützmauer und fehlende Tiefen.",
    anleitung: "Fachauftrag Leitungen im Außenbereich. Längen und Durchmesser in Metern, Gefälle in Prozent, Höhen absolut wie das Gelände. Koordinaten wie im Plan, y zeigt nach unten. Eine unbekannte Tiefe bleibt weg. Nie eine Tiefe aus üblichen Verlegetiefen, Nachbarleitungen oder dem Gedächtnis eintragen, sondern „ortung_anfordern“. Mindestmaße nur mit Quelle.\n„herkunft“ ist „gemessen“, „plan“ oder „vermutet“, „genauigkeit“ die mögliche Abweichung in Metern. „hoehe“ hat „z“, „bezug“ (sohle innen, achse, scheitel außen) und „beleg“. „punkte“ folgt bei Abwasser der Fließrichtung. „an“ ist {\"schacht\":1} oder {\"haus\":\"Kennung aus uebergaben\"}. Ohne „teil“ entsteht ein neues Teil. Mit „teil“, etwa AL-01 oder AS-01, nennst du nur die Angaben, die sich ändern. „punkte“ ersetzt den ganzen Verlauf. „ort“, „durchmesser“, „deckel“ und „sohle“ gelten nur für „schacht_setzen“, „aussen“, „innen“, „punkte“, „vorgaben“, „graben“ und „trasse“ nur für „leitung_setzen“. „graben“ nur bei geplanten Leitungen, in einer gemeinsamen „trasse“ nur bei einer. „ortung_eintragen“ übernimmt eine bestätigte Messung aus einem Protokoll, „messung“ ist {\"ueberdeckung\":m}, {\"scheitel\":z} oder {\"sohle\":z}. Genau ein Vorgang je Antwort. Keine Aussage zu Zulässigkeit, Leitungsfreiheit oder Freigabe von Erdarbeiten.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let wahl = |werte: &[&str]| json!({"type": "string", "enum": werte});
    let quelle = objekt(&["titel", "stand"], json!({"titel": text, "stand": text}));
    let beleg = objekt(
        &["herkunft", "quelle"],
        json!({"herkunft": wahl(&["gemessen", "plan", "vermutet"]), "genauigkeit": zahl, "quelle": quelle}),
    );
    let ort = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let hoehe = objekt(
        &["z", "bezug", "beleg"],
        json!({"z": zahl, "bezug": wahl(&["sohle", "achse", "scheitel"]), "beleg": beleg}),
    );
    let an = json!({"anyOf": [
        objekt(&["schacht"], json!({"schacht": {"type": "integer"}})),
        objekt(&["haus"], json!({"haus": text})),
    ]});
    let punkt = objekt(&["ort"], json!({"ort": ort, "hoehe": hoehe, "an": an}));
    let vorgabe = objekt(
        &["art", "wert", "quelle"],
        json!({"art": wahl(&["ueberdeckung", "gefaelle", "abstand", "schutzraum"]), "wert": zahl, "quelle": quelle}),
    );
    let sparte = wahl(&[
        "schmutzwasser", "regenwasser", "mischwasser", "trinkwasser", "gas", "strom", "telekom", "fernwaerme", "sonstige",
    ]);
    let zustand = wahl(&["bestand", "geplant", "stillgelegt"]);
    // Leitung und Schacht teilen sich die Angaben, sonst sprengt das Schema die
    // Grenze der Anfrage. Ein Feld des anderen Teils weist das Einlesen ab.
    let angabe = objekt(
        &[],
        json!({"name": text, "sparte": sparte, "zustand": zustand, "betreiber": text, "baustoff": text, "lage": beleg,
            "aussen": zahl, "innen": zahl, "punkte": {"type": "array", "items": punkt},
            "vorgaben": {"type": "array", "items": vorgabe},
            "graben": objekt(&["breite", "bettung"], json!({"breite": zahl, "bettung": zahl})), "trasse": text,
            "ort": ort, "durchmesser": zahl, "deckel": hoehe, "sohle": hoehe}),
    );
    let messung = json!({"anyOf": [
        objekt(&["ueberdeckung"], json!({"ueberdeckung": zahl})),
        objekt(&["scheitel"], json!({"scheitel": zahl})),
        objekt(&["sohle"], json!({"sohle": zahl})),
    ]});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    let mut setzen = v("leitung_setzen", &["angabe"], json!({"teil": text, "angabe": angabe}));
    setzen["properties"]["vorgang"] = wahl(&["leitung_setzen", "schacht_setzen"]);
    json!({"anyOf": [
        setzen,
        v("entfernen", &["teil"], json!({"teil": text})),
        v("ortung_anfordern", &["teil", "ort", "grund", "datum"],
            json!({"teil": text, "ort": ort, "grund": text, "datum": text})),
        v("ortung_eintragen", &["teil", "ort", "messung", "quelle"],
            json!({"teil": text, "ort": ort, "messung": messung, "genauigkeit": zahl, "quelle": quelle})),
        v("ortung_streichen", &["nummer"], json!({"nummer": {"type": "integer"}})),
    ]})
}

/// Entfernt Quellen und kürzt Zahlen. Quellen bleiben auf dem Rechner.
fn schlank(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            Value::Object(m.into_iter().filter(|(k, _)| k != "quelle").map(|(k, v)| (k, schlank(v))).collect())
        }
        Value::Array(a) => Value::Array(a.into_iter().map(schlank).collect()),
        Value::Number(n) if n.is_f64() => json!(rund(n.as_f64().unwrap_or_default())),
        v => v,
    }
}
fn ort(p: Pt) -> Value {
    json!({"x": rund(p.x), "y": rund(p.y)})
}

fn auszug(p: &Plan) -> R<Value> {
    let (d, b) = (&p.doc, &p.book);
    let e = &b.aussenleitungen;
    let r = pruefen(d, b);
    let null = b.site.projektnull();
    let leitungen = e.leitungen.iter().map(|(i, l)| {
        let mut angabe = schlank(json!(l));
        vorgaben_als_liste(&mut angabe);
        json!({"teil": Teil::Leitung(*i).kennung(), "angabe": angabe})
    });
    let schaechte = e.schaechte.iter().map(|(i, s)| {
        json!({"teil": Teil::Schacht(*i).kennung(), "nr": i, "angabe": schlank(json!(s))})
    });
    let uebergaben = crate::netze::uebergabe::uebergaben(d, b).into_iter().map(|u| {
        json!({"kennung": u.kennung, "name": u.name, "sparte": u.sparte, "ort": ort(u.ort),
            "achse": u.hoehe.map(|z| rund(z + null))})
    });
    let nr = |i: u32| Teil::Leitung(i).kennung();
    let angefordert =
        e.ortungen.iter().map(|(n, o)| json!({"nummer": n, "teil": nr(o.leitung), "ort": ort(o.ort)}));
    let noetig = r.bedarf.iter().map(|b| json!({"teil": nr(b.leitung), "ort": ort(b.ort), "grund": b.grund}));
    Ok(json!({
        "leitungen": liste(leitungen, 1600),
        "schaechte": liste(schaechte, 600),
        "uebergaben": liste(uebergaben, 500),
        "ortungen": liste(angefordert, 250),
        "ortung_noetig": liste(noetig, 400),
        "offen": liste(offen(&r).into_iter().map(|t| json!(ohne_quellen(e, t))), 500),
    }))
}
/// Befunde nennen hinter einer Vorgabe deren Quelle. Sie bleibt auf dem Rechner.
fn ohne_quellen(e: &Aussenleitungen, text: String) -> String {
    let mut text = text;
    for l in e.leitungen.values() {
        for a in l.vorgaben.liste().into_iter().filter_map(|x| x.2) {
            text = text.replace(&pruefung::quelle_text(&a.quelle), "");
        }
    }
    text
}

/// In Auszug und Auftrag stehen Vorgaben als Liste mit „art“, gespeichert sind
/// sie nach Namen.
fn vorgaben_als_liste(angabe: &mut Value) {
    let Some(v) = angabe.get_mut("vorgaben") else { return };
    let liste = v.as_object().into_iter().flatten().map(|(art, a)| json!({"art": art, "wert": a["wert"]})).collect();
    *v = Value::Array(liste);
}
fn vorgaben_nach_namen(angabe: &mut Map<String, Value>) -> R<()> {
    let Some(Value::Array(liste)) = angabe.get("vorgaben").cloned() else { return Ok(()) };
    let mut namen = Map::new();
    for mut a in liste {
        let art = a.as_object_mut().and_then(|m| m.remove("art"));
        let Some(art) = art.as_ref().and_then(Value::as_str) else {
            return Err("Im Auftrag fehlt: Art der Vorgabe. Bitte ergänzen.".into());
        };
        if namen.insert(art.to_owned(), a).is_some() {
            return Err(format!("Die Vorgabe „{art}“ steht doppelt im Auftrag."));
        }
    }
    angabe.insert("vorgaben".into(), Value::Object(namen));
    Ok(())
}

/// Ein Punkt, der an seiner Stelle bleibt, behält den eigenen Beleg der Lage.
/// Sonst verlöre ein neuer Verlauf die gemessenen Stellen.
fn lagebelege_behalten(neu: &mut Map<String, Value>, alt: &Leitung) {
    for p in neu.get_mut("punkte").and_then(Value::as_array_mut).into_iter().flatten() {
        let (x, y) = (p["ort"]["x"].as_f64(), p["ort"]["y"].as_f64());
        let (Some(x), Some(y)) = (x, y) else { continue };
        // Der Auszug nennt Orte auf Millimeter gerundet.
        let gleich = |q: &&Punkt| (q.ort.x - x).abs() < 1e-3 && (q.ort.y - y).abs() < 1e-3;
        let beleg = alt.punkte.iter().find(gleich).and_then(|q| q.lage.as_ref());
        let ohne = p["lage"]["quelle"].is_null();
        if let (Some(b), true, Some(m)) = (beleg, ohne, p.as_object_mut()) {
            m.insert("lage".into(), json!(b));
        }
    }
}
fn offen(r: &pruefung::Ergebnis) -> Vec<String> {
    let alle = r.befunde.iter().filter(|b| b.urteil != Urteil::Gut);
    alle.map(|b| format!("{} · {}", b.teil.kennung(), b.text)).collect()
}

/// Ergänzt nicht genannte Angaben aus dem vorhandenen Teil.
fn ergaenzen(neu: &mut Map<String, Value>, alt: &Value) {
    for (k, v) in alt.as_object().into_iter().flatten() {
        match neu.get_mut(k) {
            None => {
                neu.insert(k.clone(), v.clone());
            }
            Some(Value::Object(n)) if k == "vorgaben" => ergaenzen(n, v),
            _ => {}
        }
    }
}

/// Nennt fehlende Angaben, bevor der Vorgang gelesen wird.
fn vollstaendig(v: &Value) -> R<()> {
    let leer = |v: &Value| v.is_null() || v.as_str().is_some_and(|t| t.trim().is_empty());
    let mut fehlt: Vec<String> = Vec::new();
    let mut belegt = |b: &Value, was: &str| {
        for (k, name) in [("/herkunft", "Herkunft"), ("/quelle/titel", "Quelle"), ("/quelle/stand", "Stand der Quelle")] {
            if b.pointer(k).is_none_or(leer) {
                fehlt.push(format!("{name} {was}"));
            }
        }
    };
    let a = &v["angabe"];
    let mut pflicht: Vec<(&str, &str)> = Vec::new();
    match v["vorgang"].as_str() {
        Some(art @ ("leitung_setzen" | "schacht_setzen")) => {
            belegt(&a["lage"], "der Lage");
            for (i, p) in a["punkte"].as_array().into_iter().flatten().enumerate() {
                if !p["hoehe"].is_null() {
                    belegt(&p["hoehe"]["beleg"], &format!("der Höhe an Punkt {}", i + 1));
                }
            }
            for (k, name) in [("deckel", "der Deckelhöhe"), ("sohle", "der Sohlhöhe")] {
                if !a[k].is_null() {
                    belegt(&a[k]["beleg"], name);
                }
            }
            pflicht.extend([("/angabe/sparte", "Sparte"), ("/angabe/zustand", "Zustand")]);
            pflicht.push(if art == "leitung_setzen" {
                ("/angabe/punkte", "Verlauf")
            } else {
                ("/angabe/ort", "Mitte des Schachts")
            });
        }
        Some("ortung_eintragen") => pflicht.extend([
            ("/teil", "Leitung"),
            ("/ort", "gemessene Stelle"),
            ("/messung", "gemessener Wert"),
            ("/quelle/titel", "Quelle der Messung"),
            ("/quelle/stand", "Stand der Messung"),
        ]),
        Some("ortung_anfordern") => pflicht.extend([
            ("/teil", "Leitung"),
            ("/ort", "Stelle der Ortung"),
            ("/grund", "Grund der Ortung"),
            ("/datum", "Datum der Anforderung"),
        ]),
        _ => {}
    }
    let offen = pflicht.into_iter().filter(|(k, _)| v.pointer(k).is_none_or(leer)).map(|x| x.1.to_owned());
    let alle: Vec<String> = offen.chain(fehlt).collect();
    if alle.is_empty() {
        Ok(())
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", alle.join(", ")))
    }
}

/// Alle Quellen, die der Auftrag selbst nennt.
fn quellen(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if let Some(q) = m.get("quelle") {
                if let (Some(t), Some(s)) = (q["titel"].as_str(), q["stand"].as_str()) {
                    let text = format!("{} · {}", t.trim(), s.trim());
                    if !out.contains(&text) {
                        out.push(text);
                    }
                }
            }
            m.values().for_each(|v| quellen(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| quellen(v, out)),
        _ => {}
    }
}

/// Der ergänzte Vorgang und die darin genannten Quellen.
fn lesen(b: &Book, text: &str) -> R<(Vorgang, Vec<String>)> {
    let mut v: Value =
        serde_json::from_str(text).map_err(|e| format!("Auftrag zu den Außenleitungen unlesbar: {e}"))?;
    let mut genannt = Vec::new();
    quellen(&v, &mut genannt);
    if let Some(a) = v.get_mut("angabe").and_then(Value::as_object_mut) {
        vorgaben_nach_namen(a)?;
    }
    if let (Some(t), Some(_)) = (v["teil"].as_str(), v["angabe"].as_object()) {
        let e = &b.aussenleitungen;
        let teil = Teil::try_from(t.to_owned())?;
        let leitung = if let Teil::Leitung(i) = teil { e.leitungen.get(&i) } else { None };
        let alt = match teil {
            Teil::Leitung(i) => e.leitungen.get(&i).map(|l| json!(l)),
            Teil::Schacht(i) => e.schaechte.get(&i).map(|s| json!(s)),
        };
        let alt = alt.ok_or_else(|| format!("{t} gibt es nicht."))?;
        if let Some(a) = v["angabe"].as_object_mut() {
            if let Some(l) = leitung {
                lagebelege_behalten(a, l);
            }
            ergaenzen(a, &alt);
        }
    }
    vollstaendig(&v)?;
    let vorgang =
        serde_json::from_value(v).map_err(|e| format!("Auftrag zu den Außenleitungen unlesbar: {e}"))?;
    Ok((vorgang, genannt))
}

/// Alle Angaben einzeln, mit den Ergebnissen der Prüfung.
fn eintraege(d: &Doc, b: &Book) -> (Vec<Eintrag>, pruefung::Ergebnis) {
    let e = &b.aussenleitungen;
    let r = pruefen(d, b);
    let mut out = Vec::new();
    for t in e.liste() {
        let (k, titel) = (t.kennung(), e.titel(t));
        let mut neu = |key: &str, name: &str, text: String| {
            out.push((format!("{key}/{k}"), format!("{titel} · {name}"), text));
        };
        for (name, wert) in werte(e, &r, t) {
            neu(name, name, wert);
        }
        let Teil::Leitung(i) = t else { continue };
        let l = &e.leitungen[&i];
        for (n, p) in l.punkte.iter().enumerate() {
            let hoehe = p.hoehe.as_ref().map_or("Tiefe unbekannt".into(), |h| {
                format!("{} {} m, {}", h.bezug.titel(), zahl(h.z, 3), h.beleg.kurz())
            });
            let an = match &p.an {
                Some(Anschluss::Schacht(s)) => format!(" an {}", Teil::Schacht(*s).kennung()),
                Some(Anschluss::Haus(_)) => " am Haus".into(),
                None => String::new(),
            };
            let text = format!("{} | {}{an} · {hoehe}", zahl(p.ort.x, 2), zahl(p.ort.y, 2));
            neu(&format!("punkt{n}"), &format!("Punkt {}", n + 1), text);
        }
        for (name, einheit, a) in l.vorgaben.liste() {
            if let Some(a) = a {
                neu(name, name, format!("{} {einheit}, Quelle: {}", zahl(a.wert, 2), a.quelle.kurz()));
            }
        }
        if !l.baustoff.is_empty() {
            neu("baustoff", "Baustoff", l.baustoff.clone());
        }
        if let Some(i) = l.innen {
            neu("innen", "Durchmesser innen", format!("{} mm", zahl(i * 1000., 0)));
        }
        if let Some(g) = &l.graben {
            neu("graben", "Graben", format!("{} m breit, {} m Bettung", zahl(g.breite, 2), zahl(g.bettung, 2)));
        }
        if !l.trasse.is_empty() {
            neu("trasse", "Trasse", l.trasse.clone());
        }
    }
    for (n, o) in &e.ortungen {
        let text = format!("{} | {} · {} · {}", zahl(o.ort.x, 2), zahl(o.ort.y, 2), o.grund, o.angefordert);
        out.push((format!("ortung/{n}"), format!("Ortung {n} · {}", Teil::Leitung(o.leitung).kennung()), text));
    }
    let folge = format!("{} Stellen, {} offene Punkte", r.bedarf.len(), r.offen());
    out.push(("folge".into(), "Folge · Nötige Ortungen und offene Punkte".into(), folge));
    (out, r)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (vorgang, genannt) = lesen(&p.book, text)?;
    let mut book = p.book.clone();
    book.aussenleitungen = vorgang.anwenden(&p.doc, &p.book)?.leitungen;
    let mut v = Vorschau::default();
    let ((alt, _), (neu, r)) = (eintraege(&p.doc, &p.book), eintraege(&p.doc, &book));
    vergleiche(&mut v, &alt, &neu);
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).filter(|t| !t.starts_with("Folge")).collect();
    let offen = offen(&r);
    v.unsicher.extend(offen.iter().take(EINZELN).map(|t| format!("Noch offen: {t}")));
    if offen.len() > EINZELN {
        v.unsicher.push(format!("Noch offen: {} weitere Punkte.", offen.len() - EINZELN));
    }
    herkunft(&mut v, &genannt);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (vorgang, _) = lesen(&p.book, text)?;
    vorgang.ausfuehren(p)
}
