//! KI-10 · Solaranlage im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Vorgang`] selbst. Bei vorhandenen Einträgen bleiben nicht genannte
//! Angaben stehen, neue Werte brauchen eine neue Quelle.
use super::belegung::{auswerten, Auswertung, Feldstand};
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::baukoerper::dach::{daecher, Dach, Kante};
use crate::detail::Book;
use crate::trinkwasser::block::auftrag::{ergebnis, herkunft, vergleiche, Eintrag};
use serde_json::{json, Map, Value};

/// Kennung für einen neuen Eintrag. Die dauerhafte vergibt das Programm.
const NEU: &str = "neu";
/// Offene Angaben, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "solaranlage",
    titel: "Solaranlage",
    beschreibung: "Module nach Datenblatt eintragen und Modulfelder für Photovoltaik oder Solarthermie auf einer Dachfläche belegen, ändern oder entfernen. Die Vorschau nennt Modulzahl, Fläche, Leistung und Eigenlast.",
    anleitung: "Fachauftrag Solaranlage. Modulmaße, Dicke und Fuge in Millimetern, Masse in Kilogramm, Leistung in Watt, Abstände in Metern, Winkel in Grad. „modul“, „abstand“, „brandschutz“ und „unterbau“ brauchen einen „beleg“ mit „quelle“ und „stand“. Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein.\nFür einen neuen Eintrag ist „id“ gleich „neu“. Bei vorhandenen Einträgen nennst du nur, was sich ändert. Eine Dachfläche besteht aus „teil“ und „kante“, wie in „daten“. Bis 5° Dachneigung ist die Aufstellung „aufgestaendert“, darüber „dachparallel“. „ausrichtung“ ist die Blickrichtung im Planblatt, 0 oben, 90 rechts, 180 unten. Die „sonnenhoehe“ bestimmt den Reihenabstand. „leistung“ gibt es nur bei Photovoltaik. Ein Brandschutzabstand von 0 bedeutet, dass laut Quelle keiner nötig ist. „belegen“ verlegt ein Feld neu, „bereinigen“ entfernt nur ungültige Module, „weglassen“ entfernt Plätze als Spalte und Reihe ab 0. Genau ein Vorgang je Antwort. Keine Aussage zu Ertrag, elektrischer Auslegung, Nachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr, text) = (json!({"type": "number"}), json!({"type": "integer"}), json!({"type": "string"}));
    let wahl = |w: &[&str]| json!({"type": "string", "enum": w});
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false,
            "required": noetig, "properties": felder})
    };
    let beleg = objekt(&["quelle", "stand"], json!({"quelle": text, "stand": text}));
    let modul = objekt(
        &["id"],
        json!({"id": text, "name": text, "art": wahl(&["photovoltaik", "solarthermie"]),
            "breite": zahl, "laenge": zahl, "dicke": zahl, "leistung": zahl, "masse": zahl, "beleg": beleg}),
    );
    let aufstellung = json!({"anyOf": [
        variante("art", "dachparallel", &[], json!({})),
        variante("art", "aufgestaendert", &["neigung", "ausrichtung", "sonnenhoehe"],
            json!({"neigung": zahl, "ausrichtung": zahl, "sonnenhoehe": zahl})),
    ]});
    let kanten = json!({"type": "array",
        "items": objekt(&["teil", "kante"], json!({"teil": nr, "kante": nr}))});
    let angabe = objekt(
        &[],
        json!({"dach": text, "teil": nr, "kante": nr, "modul": text,
            "format": wahl(&["hoch", "quer"]), "fuge": zahl, "aufstellung": aufstellung,
            "abstand": objekt(&["rand", "hindernis"], json!({"rand": zahl, "hindernis": zahl, "beleg": beleg})),
            "brandschutz": objekt(&["abstand", "kanten"], json!({"abstand": zahl, "kanten": kanten, "beleg": beleg})),
            "unterbau": objekt(&["wert"], json!({"wert": zahl, "beleg": beleg}))}),
    );
    let platz = json!({"type": "array", "items": nr, "minItems": 2, "maxItems": 2});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("modul", &["modul"], json!({"modul": modul})),
        v("modul_entfernen", &["id"], json!({"id": text})),
        v("feld", &["id", "angabe"], json!({"id": text, "name": text, "angabe": angabe})),
        v("feld_entfernen", &["id"], json!({"id": text})),
        v("belegen", &["id"], json!({"id": text})),
        v("weglassen", &["id", "plaetze"],
            json!({"id": text, "plaetze": {"type": "array", "items": platz}})),
        v("bereinigen", &["id"], json!({"id": text})),
    ]})
}

/// Wert ohne die Belege. Quellen bleiben auf dem Rechner.
fn ohne_beleg(v: impl Serialize) -> Value {
    fn weg(v: &mut Value) {
        if let Value::Object(o) = v {
            o.remove("beleg");
            o.values_mut().for_each(weg);
        }
    }
    let mut v = json!(v);
    weg(&mut v);
    v
}

/// Dachflächen, Dachkanten, Module, Felder und offene Angaben.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    if daecher(b).is_empty() {
        return Err("Im Projekt gibt es noch kein Dach.".into());
    }
    let dach = |d: &Dach| {
        let f = d.flaechen().unwrap_or_default();
        let flaechen: Vec<_> = Dach::teilflaechen(&f)
            .into_iter()
            .map(|(k, stuecke)| {
                let x = &f[stuecke[0]];
                let bergab = x.ebene.steigung() * -1.;
                json!({"teil": k.0, "kante": k.1, "name": d.teilname(k), "neigung": rund(x.neigung),
                    "gefaelle_im_plan": rund(super::flaeche::planwinkel(bergab))})
            })
            .collect();
        let kanten: Vec<_> = d
            .teile
            .iter()
            .enumerate()
            .flat_map(|(t, x)| x.kanten.iter().enumerate().map(move |(k, r)| (t, k, r)))
            .filter(|(_, _, r)| **r != Kante::Anschluss)
            .map(|(t, k, r)| json!({"teil": t, "kante": k, "rolle": r}))
            .collect();
        json!({"dach": d.id, "name": d.name, "flaechen": flaechen, "kanten": kanten,
            "gauben": d.gauben.len(), "ablaeufe": d.ablaeufe.len(), "attika": d.attika.is_some()})
    };
    let a = auswerten(b);
    let felder = b.solar.felder.iter().zip(&a.felder).map(|(f, x)| {
        json!({"id": f.id, "name": f.name, "angabe": ohne_beleg(&f.angabe),
            "module": x.anzahl, "ungueltig": x.ungueltig()})
    });
    Ok(json!({
        "daecher": liste(daecher(b).iter().map(dach), 1700),
        "module": liste(b.solar.module.iter().map(ohne_beleg), 700),
        "felder": liste(felder, 1200),
        "offen": liste(offenes(&a).iter().map(|t| json!(t)), 400),
    }))
}

/// Ungültige Module und fehlende Angaben je Feld.
fn offenes(a: &Auswertung) -> Vec<String> {
    let mut out: Vec<String> = a.felder.iter().filter_map(Feldstand::meldung).collect();
    for f in &a.felder {
        out.extend(f.offen.iter().map(|o| format!("{} · {o}", f.name)));
    }
    out
}

/// Ergänzt nicht genannte Angaben aus dem vorhandenen Eintrag. Nur wenn die
/// Werte gleich bleiben, gilt auch die bisherige Quelle weiter.
fn ergaenzen(neu: &mut Map<String, Value>, alt: &Value, belegt: &[&str]) {
    let Some(alt) = alt.as_object() else { return };
    let gleich = belegt.iter().all(|k| neu.get(*k).is_none_or(|v| gleichwertig(v, alt.get(*k))));
    for (k, v) in alt {
        if k == "beleg" && !gleich {
            continue;
        }
        neu.entry(k.clone()).or_insert_with(|| v.clone());
    }
}
/// Vergleicht Zahlen ohne Rücksicht auf ganze oder gebrochene Schreibweise.
fn gleichwertig(a: &Value, b: Option<&Value>) -> bool {
    match (a.as_f64(), b.and_then(Value::as_f64)) {
        (Some(x), Some(y)) => x == y,
        (None, None) => b.map_or(a.is_null(), |b| match (a, b) {
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p == q),
            _ => a == b,
        }),
        _ => false,
    }
}

/// Nennt fehlende Werte und Belege, bevor der Vorgang gelesen wird.
fn vollstaendig(v: &Value) -> R<()> {
    let leer = |x: Option<&Value>| x.is_none_or(|x| x.is_null() || x.as_str().is_some_and(|t| t.trim().is_empty()));
    let mut fehlt: Vec<&str> = Vec::new();
    let mut braucht = |pfad: &str, name: &'static str| {
        if leer(v.pointer(pfad)) && !fehlt.contains(&name) {
            fehlt.push(name);
        }
    };
    match v["vorgang"].as_str() {
        Some("modul") => {
            braucht("/modul/name", "Name des Moduls");
            braucht("/modul/art", "Photovoltaik oder Solarthermie");
            braucht("/modul/breite", "Breite");
            braucht("/modul/laenge", "Länge");
            braucht("/modul/beleg/quelle", "Quelle der Moduldaten");
            braucht("/modul/beleg/stand", "Stand der Quelle");
        }
        Some("feld") => {
            braucht("/name", "Name des Modulfelds");
            braucht("/angabe/dach", "Dach");
            braucht("/angabe/teil", "Dachfläche");
            braucht("/angabe/kante", "Dachfläche");
            braucht("/angabe/modul", "Modul");
            braucht("/angabe/format", "Hoch- oder Querformat");
            braucht("/angabe/fuge", "Fuge");
            braucht("/angabe/aufstellung", "Aufstellung");
            braucht("/angabe/abstand/rand", "Randabstand");
            braucht("/angabe/abstand/hindernis", "Abstand zu Hindernissen");
            braucht("/angabe/abstand/beleg/quelle", "Quelle der Abstände");
            braucht("/angabe/abstand/beleg/stand", "Stand der Quelle");
            if !leer(v.pointer("/angabe/brandschutz")) {
                braucht("/angabe/brandschutz/beleg/quelle", "Quelle zum Brandschutz");
                braucht("/angabe/brandschutz/beleg/stand", "Stand der Quelle");
            }
            if !leer(v.pointer("/angabe/unterbau")) {
                braucht("/angabe/unterbau/beleg/quelle", "Quelle der Unterkonstruktion");
                braucht("/angabe/unterbau/beleg/stand", "Stand der Quelle");
            }
        }
        _ => {}
    }
    if fehlt.is_empty() {
        Ok(())
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

/// Der Vorgang mit dauerhaften Kennungen und die im Auftrag genannten Quellen.
fn lesen(b: &Book, text: &str) -> R<(Vorgang, Vec<String>)> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| format!("Solarvorgang unlesbar: {e}"))?;
    let mut quellen = Vec::new();
    let mut merken = |x: Option<&Value>| {
        let Some(x) = x else { return };
        if let (Some(q), Some(s)) = (x["quelle"].as_str(), x["stand"].as_str()) {
            let t = format!("{} · {}", q.trim(), s.trim());
            if !quellen.contains(&t) {
                quellen.push(t);
            }
        }
    };
    for pfad in ["/modul/beleg", "/angabe/abstand/beleg", "/angabe/brandschutz/beleg", "/angabe/unterbau/beleg"] {
        merken(v.pointer(pfad));
    }
    match v["vorgang"].as_str() {
        Some("modul") => {
            if let Some(m) = v["modul"].as_object_mut() {
                let id = m.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
                if id == NEU {
                    m.insert("id".into(), json!(crate::baukoerper::uid()));
                } else {
                    let alt = b.solar.modul(&id).ok_or("Dieses Modul gibt es nicht.")?;
                    let werte = ["art", "breite", "laenge", "dicke", "leistung", "masse"];
                    ergaenzen(m, &json!(alt), &werte);
                }
            }
        }
        Some("feld") => {
            let id = v["id"].as_str().unwrap_or_default().to_owned();
            if id == NEU {
                v["id"] = json!(crate::baukoerper::uid());
            } else {
                let f = b.solar.feld(&id).ok_or("Dieses Modulfeld gibt es nicht.")?;
                if v.get("name").is_none() {
                    v["name"] = json!(f.name);
                }
                let alt = json!(f.angabe);
                if let Some(a) = v["angabe"].as_object_mut() {
                    for (teil, werte) in [
                        ("abstand", &["rand", "hindernis"][..]),
                        ("brandschutz", &["abstand", "kanten"]),
                        ("unterbau", &["wert"]),
                    ] {
                        if let Some(x) = a.get_mut(teil).and_then(Value::as_object_mut) {
                            ergaenzen(x, &alt[teil], werte);
                        }
                    }
                    ergaenzen(a, &alt, &[]);
                }
            }
        }
        _ => {}
    }
    vollstaendig(&v)?;
    Ok((Vorgang::aus_json(&v.to_string())?, quellen))
}

/// Alle Angaben einzeln. Kennungen dienen nur dem Vergleich.
fn eintraege(b: &Book, a: &Auswertung) -> Vec<Eintrag> {
    let mut out = Vec::new();
    for m in &b.solar.module {
        let wert = |v: Option<f64>, e: &str| v.map_or("offen".to_owned(), |v| format!("{} {e}", komma(v)));
        let mut t = format!("{} · {} × {} mm", m.art.titel(), komma(m.breite), komma(m.laenge));
        t += &format!(" · Dicke {} · Masse {}", wert(m.dicke, "mm"), wert(m.masse, "kg"));
        if m.art == Art::Photovoltaik {
            t += &format!(" · Leistung {}", wert(m.leistung, "W"));
        }
        t += &format!(" · Quelle: {}", m.beleg.text());
        out.push((format!("modul/{}", m.id), format!("Modul · {}", m.name), t));
    }
    for (f, x) in b.solar.felder.iter().zip(&a.felder) {
        let g = &f.angabe;
        let d = daecher(b).iter().find(|d| d.id == g.dach);
        let ort = d.map_or("Dach fehlt".to_owned(), |d| format!("{} · {}", d.name, d.teilname((g.teil, g.kante))));
        let lage = match g.aufstellung {
            Aufstellung::Dachparallel {} => "dachparallel".to_owned(),
            Aufstellung::Aufgestaendert { neigung, ausrichtung, sonnenhoehe } => format!(
                "aufgeständert {}°, Ausrichtung im Plan {}°, Sonnenhöhe {}°",
                komma(neigung),
                komma(ausrichtung),
                komma(sonnenhoehe)
            ),
        };
        let mut eintrag = |key: &str, titel: &str, text: String| {
            out.push((format!("{key}/{}", f.id), format!("{} · {titel}", f.name), text));
        };
        eintrag(
            "belegung",
            "Belegung",
            format!("{ort} · {} · {} · Fuge {} mm · {lage} · {} Plätze", x.modul, g.format.titel(), komma(g.fuge), f.plaetze.len()),
        );
        let s = &g.abstand;
        eintrag(
            "abstand",
            "Abstände",
            format!("Rand {} m, Hindernisse {} m · Quelle: {}", komma(s.rand), komma(s.hindernis), s.beleg.text()),
        );
        if let Some(s) = &g.brandschutz {
            let k: Vec<_> = s.kanten.iter().map(|k| k.name()).collect();
            let k = if k.is_empty() { String::new() } else { format!(" an {}", k.join(", ")) };
            eintrag("brand", "Brandschutzabstand", format!("{} m{k} · Quelle: {}", komma(s.abstand), s.beleg.text()));
        }
        if let Some(s) = &g.unterbau {
            let t = format!("{} kg je Modul · Quelle: {}", komma(s.wert), s.beleg.text());
            eintrag("unterbau", "Unterkonstruktion", t);
        }
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (vorgang, quellen) = lesen(&p.book, text)?;
    let w = p.solar_pruefen(std::slice::from_ref(&vorgang))?;
    let alt = auswerten(&p.book);
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.book, &alt), &eintraege(&w.book, &w.ergebnis));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();
    for f in &w.ergebnis.felder {
        let vorher = alt.felder.iter().find(|x| x.id == f.id);
        let mut folge = |titel: &str, wert: fn(&Feldstand) -> Option<f64>, einheit: &str| {
            ergebnis(&mut v, &format!("{} · {titel}", f.name), (vorher.and_then(wert), wert(f)), einheit);
        };
        folge("Gültige Module", |f| Some(f.anzahl as f64), "Stück");
        folge("Modulfläche", |f| Some(f.modulflaeche), "m²");
        if f.art == Art::Photovoltaik {
            folge("Installierte Leistung", |f| f.leistung, "kWp");
        }
        folge("Eigenlast der Module", |f| f.last_module, "kN");
        folge("Eigenlast der Unterkonstruktion", |f| f.last_unterbau, "kN");
    }
    let offen = offenes(&w.ergebnis);
    v.unsicher.extend(offen.iter().take(EINZELN).map(|t| format!("Noch offen: {t}")));
    if offen.len() > EINZELN {
        v.unsicher.push(format!("Noch offen: {} weitere Punkte.", offen.len() - EINZELN));
    }
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (vorgang, _) = lesen(&p.book, text)?;
    p.solar_setzen(&[vorgang])
}
