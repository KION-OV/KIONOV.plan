//! KI-10 · Absturzsicherung und Schneefang im Verzeichnis der Fachaufträge.
//! Der Fachteil ist der [`Vorgang`] selbst. Bei vorhandenen Einträgen bleiben
//! nicht genannte Angaben stehen, neue Grenzwerte brauchen eine neue Quelle.
use super::flaeche::Haut;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::baukoerper::dach::{daecher, Dach};
use crate::detail::Book;
use crate::trinkwasser::block::auftrag::{ergebnis, herkunft, vergleiche, Eintrag};
use serde_json::{json, Map, Value};

/// Kennung für einen neuen Eintrag. Die dauerhafte vergibt das Programm.
const NEU: &str = "neu";
/// Befunde, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "dachsicherheit",
    titel: "Absturzsicherung und Schneefang",
    beschreibung: "Anschlagpunkte, Seilsysteme, Geländer, Wartungswege und Schneefänge auf einem Dach anlegen, ändern, vorschlagen oder entfernen. Die Vorschau nennt offene Dachränder, unterbrochene Wege und fehlende Angaben. Kein Nachweis der Absturzsicherung.",
    anleitung: "Fachauftrag Absturzsicherung und Schneefang. Alle Maße in Metern, Koordinaten wie in „daten“, y zeigt im Plan nach unten. Grenzwerte sind „randabstand“, „seillaenge“, „umwehrung“ (Mindesthöhe) und „freiraum“ (um Anschlagpunkte). Jeder braucht „wert“ und einen „beleg“ mit „quelle“ und „stand“. Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein.\nFür ein neues Bauteil ist „id“ gleich „neu“. Bei vorhandenen nennst du nur, was sich ändert. Eine Dachfläche besteht aus „teil“ und „kante“. Stellen im Bauteil brauchen nur „ort“, die Dachfläche ergibt sich daraus. Ein Seilsystem nennt mindestens zwei Kennungen von Anschlagpunkten. Geländer stehen auf Abschnitten aus „rand“. Ein Schneefang läuft parallel zur Traufe auf einer geneigten Fläche. „punkte_vorschlagen“ setzt Anschlagpunkte an den freien Rändern einer Fläche und braucht Randabstand und Seillänge als Grenzwerte. „schneefang_vorschlagen“ braucht den „abstand“ zur Traufe und zu den Seiten. Genau ein Vorgang je Antwort. Keine Aussage zu Tragfähigkeit, Schneelast, Nachweis, Zulassung oder Freigabe.",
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
        json!({"type": "object", "additionalProperties": false,
            "required": noetig, "properties": felder})
    };
    let reihe = |x: &Value| json!({"type": "array", "items": x});
    let beleg = objekt(&["quelle", "stand"], json!({"quelle": text, "stand": text}));
    let wert = objekt(&["wert"], json!({"wert": zahl, "beleg": beleg}));
    let punkt = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let ort = objekt(&["ort"], json!({"teil": nr, "kante": nr, "ort": punkt}));
    let strecke = objekt(&["von", "bis"], json!({"von": punkt, "bis": punkt}));
    let lage = json!({"anyOf": [
        variante("art", "anschlagpunkt", &["ort"], json!({"ort": ort})),
        variante("art", "seilsystem", &["punkte"], json!({"punkte": reihe(&text)})),
        variante("art", "gelaender", &[], json!({"hoehe": zahl, "strecken": reihe(&strecke)})),
        variante("art", "wartungsweg", &[], json!({"breite": zahl, "punkte": reihe(&ort)})),
        variante("art", "schneefang", &[], json!({"von": ort, "bis": ort})),
    ]});
    let mut grenzen = Map::from_iter([("dach".to_owned(), text.clone())]);
    for g in Grenze::ALLE {
        grenzen.insert(g.key().into(), wert.clone());
    }
    let grenzwerte = objekt(&["dach"], Value::Object(grenzen));
    let bauteil = objekt(&["id"], json!({"id": text, "name": text, "dach": text, "lage": lage}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("grenzwerte", &["grenzwerte"], json!({"grenzwerte": grenzwerte})),
        v("bauteil", &["bauteil"], json!({"bauteil": bauteil})),
        v("entfernen", &["id"], json!({"id": text})),
        v("punkte_vorschlagen", &["dach", "teil", "kante"],
            json!({"dach": text, "teil": nr, "kante": nr})),
        v("schneefang_vorschlagen", &["dach", "teil", "kante", "abstand", "seite"],
            json!({"dach": text, "teil": nr, "kante": nr, "abstand": zahl, "seite": zahl})),
    ]})
}

fn stelle(p: Pt) -> Value {
    json!({"x": rund(p.x), "y": rund(p.y)})
}

/// Dachflächen, freie Ränder, Grenzwerte ohne Quellen, Bauteile, belegte
/// Flächen und Befunde.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    if daecher(b).is_empty() {
        return Err("Im Projekt gibt es noch kein Dach.".into());
    }
    let dach = |d: &Dach| {
        let Ok(h) = Haut::neu(d) else { return json!({"dach": d.id, "name": d.name, "flaechen": []}) };
        let flaechen: Vec<_> = d
            .flaechenliste(&h.f)
            .into_iter()
            .map(|(k, neigung, ringe)| {
                let ringe: Vec<Vec<Value>> = ringe.iter().map(|r| r.iter().map(|q| stelle(*q)).collect()).collect();
                json!({"teil": k.0, "kante": k.1, "name": d.teilname(k),
                    "neigung": rund(neigung), "umriss": ringe})
            })
            .collect();
        // Am Tonnendach steht jeder Giebel als ein Rand da, nicht je Streifen.
        let raender = if d.teile.iter().any(|t| t.gebogen()) {
            h.gerade_raender()
        } else {
            h.rand.iter().map(|r| (r.name, r.a, r.b)).collect()
        };
        let rand: Vec<_> =
            raender.iter().map(|(name, a, b)| json!({"name": name, "von": stelle(*a), "bis": stelle(*b)})).collect();
        json!({"dach": d.id, "name": d.name, "flaechen": flaechen, "rand": rand, "gauben": h.gauben.len()})
    };
    let s = &b.dachsicherheit;
    let grenzwerte = s.vorgaben.iter().map(|v| {
        let mut o = Map::from_iter([("dach".to_owned(), json!(v.dach))]);
        for g in Grenze::ALLE {
            o.insert(g.key().into(), json!(v.wert(g).map(|w| w.wert)));
        }
        Value::Object(o)
    });
    let belegt = daecher(b).iter().flat_map(|d| belegte_flaechen(b, &d.id)).map(|x| {
        let umriss: Vec<_> = if x.ort.is_some() { Vec::new() } else { x.ring.iter().map(|q| stelle(*q)).collect() };
        json!({"bauteil": x.bauteil, "name": x.name, "teil": x.teil, "kante": x.kante,
            "ort": x.ort.map(stelle), "umriss": umriss})
    });
    let a = auswerten(&p.doc, b);
    let mut befunde = befunde(&a).into_iter().map(|(_, t)| json!(t));
    Ok(json!({
        "daecher": liste(daecher(b).iter().map(dach), 2200),
        "grenzwerte": liste(grenzwerte, 400),
        "bauteile": liste(s.bauteile.iter().map(|t| json!(t)), 1200),
        "belegt": liste(belegt, 500),
        "befunde": liste(&mut befunde, 500),
    }))
}

/// Mängel zuerst, danach fehlende Angaben und Hinweise.
fn befunde(a: &Auswertung) -> Vec<(Stufe, String)> {
    let mut out = Vec::new();
    for d in &a.daecher {
        out.extend(d.fehler.iter().map(|f| (Stufe::Mangel, format!("{} · {f}", d.name))));
        out.extend(d.befunde.iter().map(|b| (b.stufe, format!("{} · {}", d.name, b.text))));
    }
    out.sort_by_key(|b| b.0);
    out
}

/// Ergänzt nicht genannte Angaben aus dem vorhandenen Eintrag.
fn ergaenzen(neu: &mut Map<String, Value>, alt: &Value) {
    for (k, v) in alt.as_object().into_iter().flatten() {
        neu.entry(k.clone()).or_insert_with(|| v.clone());
    }
}

/// Stellen ohne Dachfläche erhalten eine vorläufige. Der Vorgang ordnet sie
/// nach der Lage zu.
fn mit_flaeche(o: Option<&mut Value>) {
    if let Some(o) = o.and_then(Value::as_object_mut).filter(|o| o.contains_key("ort")) {
        o.entry("teil").or_insert(json!(0));
        o.entry("kante").or_insert(json!(0));
    }
}

/// Nennt fehlende Werte und Belege, bevor der Vorgang gelesen wird.
fn vollstaendig(v: &Value) -> R<()> {
    let leer = |x: Option<&Value>| x.is_none_or(|x| x.is_null() || x.as_str().is_some_and(|t| t.trim().is_empty()));
    let mut fehlt: Vec<String> = Vec::new();
    let mut braucht = |pfad: &str, name: String| {
        if leer(v.pointer(pfad)) && !fehlt.contains(&name) {
            fehlt.push(name);
        }
    };
    match v["vorgang"].as_str() {
        Some("grenzwerte") => {
            for g in Grenze::ALLE {
                let pfad = format!("/grenzwerte/{}", g.key());
                if !leer(v.pointer(&pfad)) {
                    braucht(&format!("{pfad}/wert"), g.titel().into());
                    braucht(&format!("{pfad}/beleg/quelle"), format!("Quelle zu {}", g.titel()));
                    braucht(&format!("{pfad}/beleg/stand"), "Stand der Quelle".into());
                }
            }
        }
        Some("bauteil") => {
            braucht("/bauteil/name", "Name des Bauteils".into());
            braucht("/bauteil/dach", "Dach".into());
            braucht("/bauteil/lage/art", "Art des Bauteils".into());
            let felder: &[(&str, &str)] = match v.pointer("/bauteil/lage/art").and_then(Value::as_str) {
                Some("gelaender") => &[("hoehe", "Höhe des Geländers"), ("strecken", "Dachrand für das Geländer")],
                Some("wartungsweg") => &[("breite", "Breite des Wegs"), ("punkte", "Punkte des Wegs")],
                Some("schneefang") => &[("von", "Anfang des Schneefangs"), ("bis", "Ende des Schneefangs")],
                Some("anschlagpunkt") => &[("ort", "Ort des Anschlagpunkts")],
                Some("seilsystem") => &[("punkte", "Anschlagpunkte des Seils")],
                _ => &[],
            };
            for (feld, name) in felder {
                braucht(&format!("/bauteil/lage/{feld}"), (*name).into());
            }
        }
        Some("schneefang_vorschlagen") => {
            braucht("/abstand", "Abstand zur Traufe".into());
            braucht("/seite", "Abstand zu den Seiten".into());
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
    let mut v: Value =
        serde_json::from_str(text).map_err(|e| format!("Vorgang zur Dachsicherheit unlesbar: {e}"))?;
    let mut quellen: Vec<String> = Vec::new();
    match v["vorgang"].as_str() {
        Some("grenzwerte") => {
            if let Some(o) = v["grenzwerte"].as_object_mut() {
                for g in Grenze::ALLE {
                    let Some(q) = o.get(g.key()).and_then(|w| w.get("beleg")) else { continue };
                    if let (Some(q), Some(s)) = (q["quelle"].as_str(), q["stand"].as_str()) {
                        let t = format!("{} · {}", q.trim(), s.trim());
                        if !quellen.contains(&t) {
                            quellen.push(t);
                        }
                    }
                }
                let dach = o.get("dach").and_then(Value::as_str).unwrap_or_default();
                if let Some(alt) = b.dachsicherheit.vorgabe(dach) {
                    ergaenzen(o, &json!(alt));
                }
            }
        }
        Some("bauteil") => {
            if let Some(o) = v["bauteil"].as_object_mut() {
                let id = o.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
                if id == NEU {
                    o.insert("id".into(), json!(crate::baukoerper::uid()));
                } else {
                    let alt = json!(b.dachsicherheit.bauteil(&id).ok_or("Dieses Bauteil gibt es nicht.")?);
                    if let Some(l) = o.get_mut("lage").and_then(Value::as_object_mut) {
                        // Eine andere Art übernimmt keine Maße der bisherigen.
                        if l.get("art").is_none_or(|a| *a == alt["lage"]["art"]) {
                            ergaenzen(l, &alt["lage"]);
                        }
                    }
                    ergaenzen(o, &alt);
                }
                if let Some(l) = o.get_mut("lage") {
                    let art = l["art"].as_str().unwrap_or_default().to_owned();
                    match art.as_str() {
                        "anschlagpunkt" => mit_flaeche(l.get_mut("ort")),
                        "wartungsweg" => {
                            let punkte = l.get_mut("punkte").and_then(Value::as_array_mut);
                            punkte.into_iter().flatten().for_each(|o| mit_flaeche(Some(o)));
                        }
                        "schneefang" => {
                            mit_flaeche(l.get_mut("von"));
                            mit_flaeche(l.get_mut("bis"));
                        }
                        _ => {}
                    }
                }
            }
        }
        Some("punkte_vorschlagen" | "schneefang_vorschlagen") => {
            v["id"] = json!(crate::baukoerper::uid());
        }
        _ => {}
    }
    vollstaendig(&v)?;
    Ok((Vorgang::aus_json(&v.to_string())?, quellen))
}

/// Alle Angaben einzeln. Kennungen dienen nur dem Vergleich.
fn eintraege(b: &Book) -> Vec<Eintrag> {
    let s = &b.dachsicherheit;
    let dachname =
        |id: &str| daecher(b).iter().find(|d| d.id == id).map_or("Dach fehlt".to_owned(), |d| d.name.clone());
    let mut out: Vec<Eintrag> = Vec::new();
    for v in &s.vorgaben {
        for g in Grenze::ALLE {
            if let Some(w) = v.wert(g) {
                let t = format!("{} m · Quelle: {}", komma(w.wert), w.beleg.text());
                out.push((format!("{}/{}", g.key(), v.dach), format!("{} · {}", dachname(&v.dach), g.titel()), t));
            }
        }
    }
    let ort = |p: Pt| format!("x {} m, y {} m", zahl(p.x, 2), zahl(p.y, 2));
    for t in &s.bauteile {
        let lage = match &t.lage {
            Lage::Anschlagpunkt { ort: o } => ort(o.ort),
            Lage::Seilsystem { punkte } => {
                let namen: Vec<_> =
                    punkte.iter().map(|p| s.bauteil(p).map_or("fehlt", |t| t.name.as_str())).collect();
                format!("über {}", namen.join(", "))
            }
            Lage::Gelaender { hoehe, strecken } => {
                let k: Vec<_> = strecken.iter().map(|s| format!("{} bis {}", ort(s.von), ort(s.bis))).collect();
                format!("{} m hoch · {}", komma(*hoehe), k.join("; "))
            }
            Lage::Wartungsweg { breite, punkte } => {
                let k: Vec<_> = punkte.iter().map(|p| ort(p.ort)).collect();
                format!("{} m breit · {}", komma(*breite), k.join("; "))
            }
            Lage::Schneefang { von, bis } => format!("{} bis {}", ort(von.ort), ort(bis.ort)),
        };
        out.push((
            format!("bauteil/{}", t.id),
            format!("{} · {}", t.lage.titel(), t.name),
            format!("{} · {lage}", dachname(&t.dach)),
        ));
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (vorgang, quellen) = lesen(&p.book, text)?;
    let w = p.dachsicherheit_pruefen(std::slice::from_ref(&vorgang))?;
    let alt = auswerten(&p.doc, &p.book);
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.book), &eintraege(&w.book));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();
    for d in &w.ergebnis.daecher {
        let vorher = alt.dach(&d.id);
        let mut folge = |titel: &str, wert: fn(&Dachstand) -> Option<f64>, einheit: &str| {
            ergebnis(&mut v, &format!("{} · {titel}", d.name), (vorher.and_then(wert), wert(d)), einheit);
        };
        folge("Dachrand nicht abgedeckt", Dachstand::luecke, "m");
        folge("Schneefang", |d| Some(d.faenge.iter().map(|f| f.laenge).sum()), "m");
        folge("Wartungswege", |d| Some(d.wege.iter().map(|w| w.laenge).sum()), "m");
    }
    let offen = befunde(&w.ergebnis);
    v.unsicher.extend(offen.iter().take(EINZELN).map(|(s, t)| match s {
        Stufe::Mangel => format!("Mangel: {t}"),
        Stufe::Offen => format!("Noch offen: {t}"),
        Stufe::Hinweis => format!("Hinweis: {t}"),
    }));
    if offen.len() > EINZELN {
        v.unsicher.push(format!("Dazu {} weitere Punkte aus der Kontrolle.", offen.len() - EINZELN));
    }
    v.unsicher.push(KEIN_NACHWEIS.into());
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (vorgang, _) = lesen(&p.book, text)?;
    p.dachsicherheit_setzen(&[vorgang])
}
