//! HEI-03 · Fußbodenheizung im Verzeichnis der Fachaufträge. Der Fachteil ist
//! der [`Vorgang`] selbst. Bei vorhandenen Räumen, Verteilern und Vorgaben
//! bleiben nicht genannte Angaben stehen, ein neuer Wert braucht eine Quelle.
use super::leistung::leistungen;
use super::stand::Raumstand;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{ergebnis, herkunft, vergleiche, Eintrag};
use crate::werkbereich::ergaenzen::{ergaenzen, objekt, ohne_quellen, quellen, vollstaendig};
use crate::werkbereich::{geaendert, offene_punkte, Fach};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "fussbodenheizung",
    titel: "Fußbodenheizung",
    beschreibung: "Räume mit Fußbodenheizung belegen, Verteiler setzen, Vorgaben mit Quelle eintragen und die Rohrführung ändern oder festhalten. Die Vorschau nennt belegte Fläche, Rohrlänge, Kreise, Leistung und offene Punkte.",
    anleitung: "Fachauftrag Fußbodenheizung. Längen in Metern, auch Verlegeabstand, Randabstand und Rohrmaße, Temperaturen in °C, Drehung in Grad. „ebene“ ist die Geschossnummer ab 0, „punkt“ eine Stelle im Raum. „verteiler“ ist die Nummer aus der Kennung, bei HV-01 also 1. „heizkreis“ ist die Nummer von Vorlauf und Rücklauf aus der Heizlast. Kreise, Längen, Flächen und Leistung rechnet das Programm, nenne sie nie selbst.\nFür einen neuen Raum oder Verteiler entfällt „bauteil“. Bei vorhandenen nennst du die Kennung und nur, was sich ändert. null leert eine Angabe. „fugen“, „fest“ und „frei“ nennst du immer vollständig. „fest“ sind Kennungen von Möbeln, unter denen kein Rohr liegen soll, „frei“ von Einbauten, unter denen trotzdem geheizt wird. Bei „vorgaben“ nennst du nur, was sich ändert, auch bei „stoffe“. Die Namen der Stoffe stehen im Auszug.\nMit „punkt“ änderst du einen Punkt eines Kreises wie BH-01.2, mit „fuehrung“ verlegst du einen Raum neu oder hältst ihn fest.\nHöchste Kreislänge, Bodentemperatur, Estrichfelder, Wärmeleitfähigkeit und Kennwerte brauchen einen „beleg“ mit „quelle“ und „stand“. Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. Genau ein Vorgang je Antwort. Keine Aussage zu hydraulischem Abgleich oder Druckverlust.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let ganz = json!({"type": "integer"});
    let ganz_offen = json!({"type": ["integer", "null"]});
    let wahl = |w: Vec<&str>| json!({"type": "string", "enum": w});
    let feld = |v: &Value| json!({"type": "array", "items": v});
    // Das Schema hat eine feste Größengrenze. Innere Objekte stehen deshalb
    // ohne „additionalProperties“, Unbekanntes weist der [`Vorgang`] beim
    // Lesen ab.
    let innen = |noetig: &[&str], felder: Value| json!({"type": "object", "required": noetig, "properties": felder});
    let oder_leer = |mut v: Value| {
        v["type"] = json!(["object", "null"]);
        v
    };
    let beleg = innen(&["quelle", "stand"], json!({"quelle": text, "stand": text}));
    let wert = oder_leer(innen(&["wert"], json!({"wert": zahl, "beleg": beleg})));
    let ort = innen(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let randzone = oder_leer(innen(&[], json!({"breite": zahl, "abstand": zahl, "waende": feld(&ganz)})));
    let raum = objekt(
        &[],
        json!({"name": text, "ebene": ganz, "punkt": ort, "verteiler": ganz_offen, "heizkreis": ganz_offen,
            "nutzung": wahl(Nutzung::ALLE.iter().map(|a| a.kurz()).collect()), "abstand": zahl, "randabstand": zahl,
            "randzone": randzone, "fugen": feld(&json!({"type": "array", "items": ort})),
            "fest": feld(&text), "frei": feld(&text),
            "kennwert": wert, "kennwert_rand": wert, "grenzstrom": wert}),
    );
    let verteiler = objekt(
        &[],
        json!({"name": text, "ebene": ganz, "ort": ort, "drehung": zahl, "breite": zahl, "tiefe": zahl, "hoehe": zahl}),
    );
    let rohr = oder_leer(innen(&[], json!({"bezeichnung": text, "aussen": zahl, "wand": zahl, "lambda": zahl, "beleg": beleg})));
    let stoff = innen(&["stoff", "wert"], json!({"stoff": text, "wert": {"type": ["number", "null"]}, "beleg": beleg}));
    let vorgaben = objekt(
        &[],
        json!({"kreislaenge": wert, "boden_aufenthalt": wert, "boden_bad": wert, "boden_rand": wert, "feldlaenge": wert,
            "feldflaeche": wert, "schornstein": wert, "rohr": rohr, "stoffe": feld(&stoff), "rohre_in_3d": {"type": "boolean"}}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("raum", &["angabe"], json!({"bauteil": text, "angabe": raum})),
        v("verteiler", &["angabe"], json!({"bauteil": text, "angabe": verteiler})),
        v("vorgaben", &["angabe"], json!({"angabe": vorgaben})),
        v("punkt", &["kreis", "teil", "griff", "nr"], json!({"kreis": text,
            "teil": wahl(Leitungsteil::ALLE.iter().map(|a| a.kurz()).collect()),
            "griff": wahl(Handgriff::ALLE.iter().map(|a| a.kurz()).collect()), "nr": ganz, "ort": ort})),
        v("fuehrung", &["bauteil", "art"], json!({"bauteil": text,
            "art": wahl(Fuehrungsart::ALLE.iter().map(|a| a.kurz()).collect())})),
        v("entfernen", &["bauteil"], json!({"bauteil": text})),
    ]})
}

/// Angaben eines Raums ohne die festgehaltene Führung.
fn raumangabe(r: &Raumheizung) -> Value {
    let mut v = json!(r);
    if let Some(o) = v.as_object_mut() {
        o.remove("hand");
    }
    v
}

/// Räume, Verteiler und Vorgaben ohne Quellen, dazu die offenen Punkte.
fn auszug(p: &Plan) -> R<Value> {
    let (doc, b, ix) = (&p.doc, &p.book, p.book.index());
    let f = &b.fussbodenheizung;
    let v = verlegung(doc, b);
    let l = leistungen(doc, b, &v);
    let ohne = |mut v: Value| {
        ohne_quellen(&mut v);
        v
    };
    let paar = |p: &Pt| json!([rund(p.x), rund(p.y)]);
    let geschosse = (0..geschosse(b)).map(|i| json!({"ebene": i, "name": b.level_label(i, 0, true)}));
    let raeume = crate::raeume::im_modell(doc, b); // BIM-48
    let raeume = raeume.iter().map(|r| {
        json!({"ebene": ix, "name": crate::ausbau::ansicht::raumname(doc, b, ix, r.mitte),
            "punkt": {"x": rund(r.mitte.x), "y": rund(r.mitte.y)}, "flaeche": rund(r.flaeche)})
    });
    let moebel = b.volumes.furniture.iter().filter(|m| m.ix(b) == Some(ix));
    let moebel = moebel.map(|m| json!({"id": m.id, "name": m.name(), "ohne_rohr": m.fest_verbaut(), "ort": paar(&m.umriss()[0])}));
    let heizkreise = b.heizung.kreise.iter().map(|(nr, k)| json!({"nr": nr, "titel": k.titel()}));
    let beheizt = v.raeume.iter().filter_map(|s| {
        let r = f.raeume.get(&s.id)?;
        let l = l.iter().find(|l| l.id == s.id);
        let kreise: Vec<Value> = (s.kreise.iter())
            .map(|k| {
                json!({"kreis": k.kennung, "laenge": k.gesamtlaenge.map(rund), "von_hand": k.von_hand, "veraltet": k.veraltet,
                    "anschluss": k.rohr.first().map(paar), "punkte": k.rohr.len()})
            })
            .collect();
        Some(ohne(json!({"bauteil": s.kennung, "angabe": raumangabe(r), "belegt": rund(s.belegt),
            "leistung": l.and_then(|l| l.leistung()).map(rund), "heizlast": l.and_then(|l| l.heizlast).map(rund), "kreise": kreise})))
    });
    let verteiler = f.verteiler.iter().map(|(id, x)| json!({"bauteil": verteilerkennung(*id), "angabe": x}));
    let stoffe = bereich::stoffliste(&v, &f.vorgaben);
    let befunde = Bereich::bericht(doc, b).befunde;
    Ok(json!({
        "geschosse": liste(geschosse, 500),
        "raeume_im_geschoss": liste(raeume, 1000),
        "moebel_im_geschoss": liste(moebel, 800),
        "heizkreise": liste(heizkreise, 300),
        "beheizte_raeume": liste(beheizt, 2000),
        "verteiler": liste(verteiler, 500),
        "vorgaben": ohne(json!(f.vorgaben)),
        "stoffe_im_boden": liste(stoffe.iter().map(|s| json!(s)), 500),
        "offen": liste(befunde.iter().map(|b| json!(b.satz())), 700),
    }))
}

/// Pflichtangaben je Vorgang mit ihrem Namen.
fn noetig(vorgang: &str) -> &'static [(&'static str, &'static str)] {
    match vorgang {
        "raum" => &[
            ("/ebene", "Geschoss"),
            ("/punkt", "Stelle im Raum"),
            ("/nutzung", "Nutzung"),
            ("/abstand", "Verlegeabstand"),
            ("/randabstand", "Abstand zu Wand und Einbauten"),
            ("/randzone/breite", "Breite der Randzone"),
            ("/randzone/abstand", "Verlegeabstand der Randzone"),
            ("/kennwert/beleg", "Quelle des Kennwerts"),
            ("/kennwert_rand/beleg", "Quelle des Kennwerts der Randzone"),
            ("/grenzstrom/beleg", "Quelle der Grenzwärmestromdichte"),
        ],
        "verteiler" => &[
            ("/ebene", "Geschoss"),
            ("/ort", "Lage"),
            ("/breite", "Breite"),
            ("/tiefe", "Tiefe"),
            ("/hoehe", "Höhe"),
        ],
        "vorgaben" => &[
            ("/kreislaenge/beleg", "Quelle der höchsten Kreislänge"),
            ("/boden_aufenthalt/beleg", "Quelle der Bodentemperatur im Aufenthaltsraum"),
            ("/boden_bad/beleg", "Quelle der Bodentemperatur im Bad"),
            ("/boden_rand/beleg", "Quelle der Bodentemperatur in der Randzone"),
            ("/feldlaenge/beleg", "Quelle der Seitenlänge eines Estrichfelds"),
            ("/feldflaeche/beleg", "Quelle der Fläche eines Estrichfelds"),
            ("/schornstein/beleg", "Quelle des Abstands zum Schornstein"),
            ("/rohr/bezeichnung", "Bezeichnung des Heizrohrs"),
            ("/rohr/aussen", "Außendurchmesser des Heizrohrs"),
            ("/rohr/wand", "Wanddicke des Heizrohrs"),
            ("/rohr/lambda", "Wärmeleitfähigkeit des Heizrohrs"),
            ("/rohr/beleg", "Quelle zum Heizrohr"),
        ],
        _ => &[],
    }
}

/// Stoffe nach Namen zusammenführen. Nicht genannte bleiben, ein Wert null
/// entfernt den Stoff.
fn stoffe_ergaenzen(angabe: &mut Value, alt: &Vorgaben) -> R<()> {
    let Some(neu) = angabe.get_mut("stoffe") else { return Ok(()) };
    if neu.is_null() {
        *neu = json!([]);
    }
    let Some(neu) = neu.as_array_mut() else { return Err("Die Stoffe als Liste nennen.".into()) };
    let name = |v: &Value| v["stoff"].as_str().unwrap_or_default().trim().to_owned();
    for a in &alt.stoffe {
        match neu.iter_mut().find(|n| name(n) == a.stoff.trim()) {
            Some(n) => ergaenzen(n, &json!(a)),
            None => neu.push(json!(a)),
        }
    }
    neu.retain(|n| !n["wert"].is_null());
    match neu.iter().find(|n| n.get("beleg").is_none_or(Value::is_null)) {
        Some(n) => Err(format!("Im Auftrag fehlt: Quelle der Wärmeleitfähigkeit von {}. Bitte ergänzen.", name(n))),
        None => Ok(()),
    }
}

/// Liest den Fachteil und ergänzt ihn aus dem vorhandenen Stand. Dazu die neu
/// genannten Quellen.
fn lesen(b: &Book, text: &str) -> R<(Vorgang, Vec<String>)> {
    let unlesbar = |e: serde_json::Error| format!("Der Auftrag ist unlesbar: {e}");
    let mut v: Value = serde_json::from_str(text).map_err(unlesbar)?;
    let neu = quellen(&v);
    let art = v["vorgang"].as_str().unwrap_or_default().to_owned();
    let bauteil = v["bauteil"].as_str().unwrap_or_default().trim().to_owned();
    let f = &b.fussbodenheizung;
    let alt = match art.as_str() {
        "vorgaben" => json!(f.vorgaben),
        _ if bauteil.is_empty() => Value::Null,
        "raum" => raumangabe(&f.raeume[&finde(&f.raeume, &bauteil, raumkennung)?]),
        "verteiler" => json!(f.verteiler[&finde(&f.verteiler, &bauteil, verteilerkennung)?]),
        _ => Value::Null,
    };
    if let Some(angabe) = v.get_mut("angabe") {
        if art == "vorgaben" {
            stoffe_ergaenzen(angabe, &f.vorgaben)?;
        }
        ergaenzen(angabe, &alt);
        if let Some(o) = angabe.as_object_mut() {
            // Die festgehaltene Führung ändern nur „punkt“ und „fuehrung“.
            o.remove("hand");
            for liste in ["fugen", "fest", "frei"] {
                if o.get(liste).is_some_and(Value::is_null) {
                    o.remove(liste);
                }
            }
        }
        vollstaendig(angabe, noetig(&art))?;
    }
    Ok((serde_json::from_value(v).map_err(unlesbar)?, neu))
}

fn eintraege(d: &Doc, b: &Book) -> Vec<Eintrag> {
    let teile = Bereich::bericht(d, b).bauteile.into_iter();
    teile.map(|e| (e.kennung, e.titel, e.werte.join(" · "))).collect()
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (vorgang, quellen) = lesen(&p.book, text)?;
    let (book, _) = vorgang.anwenden(&p.doc, &p.book)?;
    geaendert(p, &book)?;
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.doc, &p.book), &eintraege(&p.doc, &book));
    if v.aenderungen.is_empty() {
        // Eine festgehaltene Führung ändert die Zahlen des Raums nicht immer.
        return Err("Der Auftrag ändert nichts Sichtbares.".into());
    }
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();
    let (alt, neu) = (verlegung(&p.doc, &p.book), verlegung(&p.doc, &book));
    let flaeche = |v: &Verlegung| Some(v.raeume.iter().map(|r| r.belegt).sum());
    ergebnis(&mut v, "Belegte Fläche", (flaeche(&alt), flaeche(&neu)), "m²");
    let rohr = |v: &Verlegung| v.raeume.iter().map(Raumstand::rohrlaenge).sum();
    ergebnis(&mut v, "Heizrohr", (rohr(&alt), rohr(&neu)), "m");
    let watt = |b: &Book, v: &Verlegung| leistungen(&p.doc, b, v).iter().map(|l| l.leistung()).sum();
    ergebnis(&mut v, "Leistung", (watt(&p.book, &alt), watt(&book, &neu)), "W");
    v.unsicher.extend(offene_punkte(&Bereich::bericht(&p.doc, &book).befunde));
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (vorgang, _) = lesen(&p.book, text)?;
    crate::werkbereich::ausfuehren::<Bereich>(p, &vorgang)
}
