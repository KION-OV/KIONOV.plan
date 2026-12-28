//! KI-10 · Hallen und Tiefgaragen im Verzeichnis der Fachaufträge, je mit
//! eigenem Eintrag. Der Fachteil ist der [`Auftrag`] selbst. Bei vorhandenen Bauteilen bleiben nicht
//! genannte Angaben stehen. Startwerte aus dem Formular gelten hier nicht.
use super::befund::{geschoss, offene_vorgaben, Befund};
use super::fenster::werte;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{herkunft, vergleiche, Eintrag};
use serde_json::{json, Map, Value};

/// Offene Punkte, die einzeln in der Vorschau stehen.
const EINZELN: usize = 4;

pub(crate) static HALLENAUFTRAG: Fachauftrag = Fachauftrag {
    name: "hallen",
    titel: "Hallen",
    beschreibung: "Hallen mit Rahmen, Wand- und Dachplatten anlegen, ändern oder entfernen. Die Vorschau nennt Flächen, Stückzahlen und offene Projektvorgaben.",
    anleitung: "Fachauftrag Hallen. Maße in Metern, Blechdicken in Millimetern, Winkel in Grad. Geschosse zählen von unten ab 0, siehe „ebenen“. Koordinaten wie im Plan, y zeigt nach unten, 90° zeigt nach unten. Fehlende Maße erfragen, nie übliche Werte, Herstellerwerte oder Normwerte aus dem Gedächtnis eintragen.\nOhne „bauteil“ entsteht eine neue Halle. Mit „bauteil“, etwa HA-01, nennst du nur die Angaben, die sich ändern. Öffnungen immer vollständig nennen.\n„ursprung“ ist der Achspunkt der ersten Stütze, „achsen“ nennt Anzahl und Abstand der Rahmen, „breite“ die Spannweite zwischen den Stützenachsen, „hoehe“ die Stützenhöhe bis zur Unterkante der Binder. Querschnitt: rechteck mit breite und tiefe, rund mit durchmesser, profil mit reihe und nenn. „wand“ und „dach“ nennen Aufbau, Baubreite „breite“ und größte Länge „laenge“ der Platten, null lässt sie offen. Sandwich braucht dicke, blech_aussen_mm, blech_innen_mm und kern. Trapezblech braucht profilhoehe und blech_mm. Wandtafel und Hohldiele brauchen dicke. Dachplatten liegen liegend. „von“ einer Öffnung zählt ab dem Anfang der Wandseite. „gewicht“ in kg/m² und „hohlanteil“ in Prozent brauchen „quelle“ und „stand“.\n„nachfuehren“ stellt Stützen und Binder nach den Angaben her. Genau ein Auftrag je Antwort. Keine Aussage zu Tragfähigkeit, Zulässigkeit oder Freigabe.",
    schema: hallenschema,
    auszug: hallenauszug,
    vorschau: |p, t| vorschau(p, t, true),
    ausfuehren: |p, t| ausfuehren(p, t, true),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};
pub(crate) static GARAGENAUFTRAG: Fachauftrag = Fachauftrag {
    name: "tiefgaragen",
    titel: "Tiefgaragen",
    beschreibung: "Tiefgaragen mit Stellplätzen, Fahrgassen und Stützen anlegen, ändern oder entfernen. Die Vorschau nennt lichte Höhe, zu schmale Stellplätze und offene Projektvorgaben.",
    anleitung: "Fachauftrag Tiefgaragen. Maße in Metern, Winkel in Grad. Geschosse zählen von unten ab 0, siehe „ebenen“. Koordinaten wie im Plan, y zeigt nach unten, 90° zeigt nach unten. Fehlende Maße erfragen, nie übliche Werte oder Normwerte aus dem Gedächtnis eintragen.\nOhne „bauteil“ entsteht eine neue Tiefgarage. Mit „bauteil“, etwa TG-01, nennst du nur die Angaben, die sich ändern. Reihen, Gassen und Stützen immer vollständig nennen.\nEine Reihe läuft ab „anfang“ in „richtung“, die Plätze liegen rechts davon. Eine Fahrgasse folgt ihrer Mittellinie. Querschnitt: rechteck mit breite und tiefe, rund mit durchmesser, profil mit reihe und nenn. „rampe“ nennt eine vorhandene Rampe, etwa RA-01. „abhaengung“ ist die Höhe für Leitungen unter der Decke. Jede Angabe in „vorgaben“ braucht „quelle“ und „stand“.\n„nachfuehren“ stellt die Stützen nach den Angaben her. Genau ein Auftrag je Antwort. Keine Aussage zu Tragfähigkeit, Befahrbarkeit, Zulässigkeit oder Freigabe.",
    schema: garagenschema,
    auszug: garagenauszug,
    vorschau: |p, t| vorschau(p, t, false),
    ausfuehren: |p, t| ausfuehren(p, t, false),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn zahlfeld() -> Value {
    json!({"type": "number"})
}
fn ganz() -> Value {
    json!({"type": "integer"})
}
fn textfeld() -> Value {
    json!({"type": "string"})
}
fn eins_von(werte: &[&str]) -> Value {
    json!({"type": "string", "enum": werte})
}
fn feld(v: Value) -> Value {
    json!({"type": "array", "items": v})
}
fn objekt(noetig: &[&str], felder: Value) -> Value {
    json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
}
fn punkt() -> Value {
    objekt(&["x", "y"], json!({"x": zahlfeld(), "y": zahlfeld()}))
}
fn vorgabe() -> Value {
    objekt(&["wert", "quelle", "stand"], json!({"wert": zahlfeld(), "quelle": textfeld(), "stand": textfeld()}))
}
/// Ein flaches Objekt statt einer Variante je Form hält das Schema kurz. Die
/// genaue Prüfung macht der [`Auftrag`] beim Lesen.
fn stab() -> Value {
    let z = zahlfeld;
    let querschnitt = objekt(
        &["form"],
        json!({"form": eins_von(&["rechteck", "rund", "profil"]), "breite": z(), "tiefe": z(), "durchmesser": z(),
            "reihe": eins_von(&["hea", "heb"]), "nenn": ganz()}),
    );
    objekt(&["querschnitt", "stoff"], json!({"querschnitt": querschnitt, "stoff": textfeld()}))
}
fn huellenschema(dach: bool) -> Value {
    let z = zahlfeld;
    let mut felder = json!({"art": eins_von(&["sandwich", "trapezblech", if dach { "hohldiele" } else { "wandtafel" }]),
        "dicke": z(), "blech_aussen_mm": z(), "blech_innen_mm": z(), "kern": textfeld(), "profilhoehe": z(),
        "blech_mm": z(), "ueberdeckung": z(), "gewicht": vorgabe()});
    if dach {
        felder["hohlanteil"] = vorgabe();
    }
    let mut huelle = objekt(
        &[],
        json!({"aufbau": objekt(&["art"], felder), "breite": z(), "laenge": z(), "fuge": z(),
            "verlegung": eins_von(&["liegend", "stehend"])}),
    );
    huelle["type"] = json!(["object", "null"]);
    huelle
}
/// Der Auftrag selbst, dazu Entfernen und Nachführen.
fn auftraege(art: &str, angabe: Value) -> Value {
    let bauteil = || json!({"bauteil": textfeld()});
    json!({"anyOf": [
        variante("auftrag", art, &["angabe"], json!({"bauteil": textfeld(), "angabe": angabe})),
        variante("auftrag", "entfernen", &["bauteil"], bauteil()),
        variante("auftrag", "nachfuehren", &["bauteil"], bauteil()),
    ]})
}
fn hallenschema() -> Value {
    let z = zahlfeld;
    let oeffnung = objekt(
        &["seite", "von", "breite", "hoehe"],
        json!({"seite": eins_von(&["laengs1", "laengs2", "giebel1", "giebel2"]), "von": z(), "unten": z(),
            "breite": z(), "hoehe": z()}),
    );
    let achsen = objekt(&["art"], json!({"art": eins_von(&["abstand"]), "anzahl": ganz(), "abstand": z()}));
    let angabe = objekt(
        &[],
        json!({"name": textfeld(), "ebene": ganz(), "ursprung": punkt(), "drehung": z(), "achsen": achsen,
            "breite": z(), "hoehe": z(), "stuetze": stab(), "binder": stab(), "giebelfelder": ganz(),
            "wand": huellenschema(false), "dach": huellenschema(true), "oeffnungen": feld(oeffnung)}),
    );
    auftraege("halle", angabe)
}
fn garagenschema() -> Value {
    let z = zahlfeld;
    let reihe = objekt(
        &["anfang", "anzahl", "breite", "laenge"],
        json!({"anfang": punkt(), "richtung": z(), "anzahl": ganz(), "breite": z(), "laenge": z()}),
    );
    let gasse = objekt(&["von", "bis", "breite"], json!({"von": punkt(), "bis": punkt(), "breite": z()}));
    let stuetzen = objekt(
        &["anfang", "anzahl", "abstand", "stab"],
        json!({"anfang": punkt(), "richtung": z(), "anzahl": ganz(), "abstand": z(), "stab": stab()}),
    );
    let vorgaben = objekt(
        &[],
        json!({"platzbreite": vorgabe(), "platzlaenge": vorgabe(), "gassenbreite": vorgabe(), "lichte_hoehe": vorgabe()}),
    );
    let angabe = objekt(
        &[],
        json!({"name": textfeld(), "ebene": ganz(), "reihen": feld(reihe), "gassen": feld(gasse),
            "stuetzen": feld(stuetzen), "rampe": {"type": ["string", "null"]}, "abhaengung": z(), "vorgaben": vorgaben}),
    );
    auftraege("garage", angabe)
}

/// Quellen bleiben auf dem Rechner.
fn ohne_quellen(v: &mut Value) {
    match v {
        Value::Object(m) => {
            if m.contains_key("wert") {
                m.remove("quelle");
                m.remove("stand");
            }
            m.values_mut().for_each(ohne_quellen);
        }
        Value::Array(a) => a.iter_mut().for_each(ohne_quellen),
        _ => {}
    }
}
fn sammeln(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if let (Some(q), Some(s)) = (m.get("quelle").and_then(Value::as_str), m.get("stand").and_then(Value::as_str)) {
                let t = format!("{} · {}", q.trim(), s.trim());
                if !out.contains(&t) {
                    out.push(t);
                }
            }
            m.values().for_each(|v| sammeln(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| sammeln(v, out)),
        _ => {}
    }
}

fn ebenen(b: &Book) -> Value {
    let h = Hoehen::aus(b);
    let zeilen = (0..h.anzahl()).map(|i| {
        let u = b.house.as_ref().map_or(&[][..], |h| h.levels[i].plate.outline.as_slice());
        let ecken: Vec<_> = u.iter().take(12).map(|p| json!([rund(p.x), rund(p.y)])).collect();
        json!({"nr": i, "name": geschoss(b, i), "licht": rund(h.decke_unten(i) - h.z(i)), "umriss": ecken})
    });
    liste(zeilen, 800)
}
fn tragstoffe() -> Value {
    let s = crate::stuetze::tragstoffe().into_iter().map(|s| json!({"schluessel": s.schluessel, "name": s.name}));
    liste(s, 450)
}
/// Offene Punkte der Hallen oder der Tiefgaragen.
fn offene(p: &Plan, b: &Book, halle: bool) -> Vec<Befund> {
    let mut v = befunde(&p.doc, b);
    v.retain(|x| x.bauteil.ist_halle() == halle);
    v
}
fn teil(k: Bauteil, mut a: Value) -> Value {
    ohne_quellen(&mut a);
    json!({"bauteil": k.kennung(), "angabe": a})
}
/// Ebenen, Baustoffe, vorhandene Hallen und offene Punkte.
fn hallenauszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let hallen = b.hallenbau.hallen.values().map(|x| teil(x.bauteil(), json!(x.angabe)));
    let kerne = ["M", "X"].into_iter().map(|k| json!({"schluessel": k, "name": stoffname(k)}));
    Ok(json!({
        "ebenen": ebenen(b),
        "tragstoffe": tragstoffe(),
        "daemmkerne": liste(kerne, 200),
        "hallen": liste(hallen, 1700),
        "offen": liste(offene(p, b, true).iter().map(|o| json!(meldung(o))), 500),
    }))
}
/// Ebenen, Baustoffe, Rampen, vorhandene Tiefgaragen und offene Punkte.
fn garagenauszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let garagen = b.hallenbau.garagen.values().map(|x| teil(x.bauteil(), json!(x.angabe)));
    let rampen = b.erschliessung.rampen.values().map(|r| json!(r.bauteil().kennung()));
    Ok(json!({
        "ebenen": ebenen(b),
        "tragstoffe": tragstoffe(),
        "rampen": liste(rampen, 100),
        "tiefgaragen": liste(garagen, 1700),
        "offen": liste(offene(p, b, false).iter().map(|o| json!(meldung(o))), 600),
    }))
}
fn meldung(b: &Befund) -> String {
    format!("{} · {}", b.bauteil.kennung(), b.text)
}

/// Ergänzt nicht genannte Angaben aus dem vorhandenen Bauteil. Achsen, Wand,
/// Dach und Vorgaben ergänzen sich Feld für Feld, Listen gelten als Ganzes.
fn ergaenzen(neu: &mut Map<String, Value>, alt: &Value) {
    for (k, v) in alt.as_object().into_iter().flatten() {
        match neu.get_mut(k) {
            None => {
                neu.insert(k.clone(), v.clone());
            }
            Some(Value::Object(n)) if matches!(k.as_str(), "achsen" | "wand" | "dach" | "vorgaben") => ergaenzen(n, v),
            _ => {}
        }
    }
}

/// Nennt fehlende Angaben, bevor der Auftrag gelesen wird.
fn vollstaendig(v: &Value) -> R<()> {
    let a = &v["angabe"];
    let pflicht: &[(&str, &str)] = match v["auftrag"].as_str() {
        Some("halle") => &[
            ("/ebene", "Geschoss"),
            ("/ursprung", "Achspunkt der ersten Stütze"),
            ("/achsen/anzahl", "Anzahl der Rahmen"),
            ("/achsen/abstand", "Rahmenabstand"),
            ("/breite", "Spannweite"),
            ("/hoehe", "Stützenhöhe"),
            ("/stuetze", "Querschnitt und Baustoff der Stützen"),
            ("/binder", "Querschnitt und Baustoff der Binder"),
        ],
        Some("garage") => &[("/ebene", "Geschoss"), ("/reihen", "Stellplatzreihen")],
        _ => &[],
    };
    let mut fehlt: Vec<String> = Vec::new();
    fehlt.extend(pflicht.iter().filter(|(k, _)| a.pointer(k).is_none_or(Value::is_null)).map(|x| x.1.to_owned()));
    for (k, name) in [("wand", "Wand"), ("dach", "Dach")] {
        if a[k].is_object() {
            let teile = [("aufbau", "Aufbau"), ("breite", "Baubreite"), ("laenge", "größte Plattenlänge")];
            fehlt.extend(teile.iter().filter(|(t, _)| a[k][*t].is_null()).map(|(_, t)| format!("{name}: {t}")));
        }
    }
    let herkunft = [
        ("/vorgaben/platzbreite", "Mindestbreite der Stellplätze"),
        ("/vorgaben/platzlaenge", "Mindestlänge der Stellplätze"),
        ("/vorgaben/gassenbreite", "Mindestbreite der Fahrgassen"),
        ("/vorgaben/lichte_hoehe", "Geforderte lichte Höhe"),
        ("/wand/aufbau/gewicht", "Flächengewicht der Wand"),
        ("/dach/aufbau/gewicht", "Flächengewicht des Dachs"),
        ("/dach/aufbau/hohlanteil", "Hohlraumanteil"),
    ];
    for (k, name) in herkunft {
        let Some(x) = a.pointer(k).filter(|x| !x.is_null()) else { continue };
        for (t, was) in [("quelle", "Quelle"), ("stand", "Stand der Quelle")] {
            if x[t].as_str().is_none_or(|t| t.trim().is_empty()) {
                fehlt.push(format!("{name}: {was}"));
            }
        }
    }
    if a.is_null() && v["bauteil"].is_null() {
        fehlt.push("Bauteil, etwa HA-01 oder TG-01".into());
    }
    if fehlt.is_empty() {
        Ok(())
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

/// Der ergänzte Auftrag und die darin genannten Quellen.
fn lesen(b: &Book, text: &str, halle: bool) -> R<(Auftrag, Vec<String>)> {
    let mut v: Value =
        serde_json::from_str(text).map_err(|e| format!("Auftrag zu Hallen und Tiefgaragen unlesbar: {e}"))?;
    let mut quellen = Vec::new();
    sammeln(&v, &mut quellen);
    let bauteil = v["bauteil"].as_str().map(|t| Bauteil::try_from(t.to_owned())).transpose()?;
    let fremd = if halle { "garage" } else { "halle" };
    if v["auftrag"] == fremd || bauteil.is_some_and(|b| b.ist_halle() != halle) {
        let ziel = if halle { "Tiefgaragen" } else { "Hallen" };
        return Err(format!("Dafür gibt es den Fachauftrag „{ziel}“."));
    }
    if let (Some(t), Some(_)) = (bauteil, v["angabe"].as_object()) {
        let h = &b.hallenbau;
        let alt = match t {
            Bauteil::Halle(id) => h.hallen.get(&id).map(|x| json!(x.angabe)),
            Bauteil::Garage(id) => h.garagen.get(&id).map(|x| json!(x.angabe)),
        };
        let alt = alt.ok_or_else(|| format!("{} gibt es nicht.", t.kennung()))?;
        if let Some(a) = v["angabe"].as_object_mut() {
            ergaenzen(a, &alt);
        }
    }
    vollstaendig(&v)?;
    Ok((Auftrag::aus_json(&v.to_string())?, quellen))
}

/// Alle Angaben und Mengen einzeln.
fn eintraege(b: &Book, halle: bool) -> Vec<Eintrag> {
    let mut out = Vec::new();
    for (x, titel) in b.hallenbau.liste().into_iter().filter(|x| x.0.ist_halle() == halle) {
        let k = x.kennung();
        let mut neu = |key: &str, name: String, text: String| out.push((format!("{key}/{k}"), name, text));
        for (name, wert) in werte(b, x) {
            neu(name, format!("{titel} · {name}"), wert);
        }
        match x {
            Bauteil::Halle(id) => {
                let a = &b.hallenbau.hallen[&id].angabe;
                let lage = format!("{} | {} · {}°", zahl(a.ursprung.x, 2), zahl(a.ursprung.y, 2), zahl(a.drehung, 1));
                neu("lage", format!("{titel} · Lage"), lage);
                neu("giebel", format!("{titel} · Giebelfelder"), a.giebelfelder.to_string());
                for (k, name, h) in [("wandplatten", "Wandplatten", &a.wand), ("dachplatten", "Dachplatten", &a.dach)] {
                    if let Some(h) = h {
                        neu(k, format!("{titel} · {name}"), plattentext(h));
                    }
                }
                let oeffnungen: Vec<String> = a
                    .oeffnungen
                    .iter()
                    .map(|o| format!("{} {} × {} m bei {} m", o.seite.name(), zahl(o.breite, 2), zahl(o.hoehe, 2), zahl(o.von, 2)))
                    .collect();
                if !oeffnungen.is_empty() {
                    neu("oeffnungen", format!("{titel} · Öffnungen"), oeffnungen.join(", "));
                }
            }
            Bauteil::Garage(id) => {
                let a = &b.hallenbau.garagen[&id].angabe;
                let punkt = |p: Pt| format!("{} | {}", zahl(p.x, 2), zahl(p.y, 2));
                for (i, r) in a.reihen.iter().enumerate() {
                    let text = format!(
                        "{} Plätze {} × {} m ab {} · {}°",
                        r.anzahl,
                        zahl(r.breite, 2),
                        zahl(r.laenge, 2),
                        punkt(r.anfang),
                        zahl(r.richtung, 1)
                    );
                    neu(&format!("reihe-{i}"), format!("{titel} · Reihe {}", i + 1), text);
                }
                for (i, g) in a.gassen.iter().enumerate() {
                    let text = format!("{} m breit von {} bis {}", zahl(g.breite, 2), punkt(g.von), punkt(g.bis));
                    neu(&format!("gasse-{i}"), format!("{titel} · Fahrgasse {}", i + 1), text);
                }
                for (i, s) in a.stuetzen.iter().enumerate() {
                    let text = format!(
                        "{} × {} ab {} · Abstand {} m · {}°",
                        s.anzahl,
                        s.stab.text(),
                        punkt(s.anfang),
                        zahl(s.abstand, 2),
                        zahl(s.richtung, 1)
                    );
                    neu(&format!("stuetzen-{i}"), format!("{titel} · Stützenreihe {}", i + 1), text);
                }
                for (name, v) in a.vorgaben.liste() {
                    if let Some(v) = v {
                        neu(name, format!("{titel} · {name}"), format!("{} m, Quelle: {}", zahl(v.wert, 2), v.herkunft()));
                    }
                }
            }
        }
    }
    let t = &b.tragwerk;
    let zahlen = format!("{} Stützen, {} Träger", t.stuetzen.len(), t.traeger.len());
    out.push(("tragwerk".into(), "Folge · Tragwerk".into(), zahlen));
    out
}
fn plattentext(h: &Huelle) -> String {
    let lage = if h.verlegung == Verlegung::Stehend { "stehend" } else { "liegend" };
    let herkunft = match &h.aufbau {
        Aufbau::Trapezblech { gewicht: Some(g), .. } => format!(" · {} kg/m², Quelle: {}", zahl(g.wert, 2), g.herkunft()),
        Aufbau::Hohldiele { hohlanteil: Some(g), .. } => {
            format!(" · {} % Hohlraum, Quelle: {}", zahl(g.wert, 1), g.herkunft())
        }
        _ => String::new(),
    };
    format!(
        "Baubreite {} m, Länge bis {} m, Fuge {} m, {lage}{herkunft}",
        zahl(h.breite, 2),
        zahl(h.laenge, 2),
        zahl(h.fuge, 3)
    )
}

fn vorschau(p: &Plan, text: &str, halle: bool) -> R<Vorschau> {
    let (auftrag, quellen) = lesen(&p.book, text, halle)?;
    let mut book = p.book.clone();
    auftrag.anwenden(&p.book)?.eintragen(&mut book);
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.book, halle), &eintraege(&book, halle));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).filter(|t| !t.starts_with("Folge")).collect();
    if v.betroffen.is_empty() {
        // Nachführen ändert nur Lage oder Maße im Tragwerk.
        let ziel = |x: &Bauteil| matches!(&auftrag, Auftrag::Nachfuehren { bauteil: Some(b) } if b == x);
        v.betroffen = book.hallenbau.liste().into_iter().filter(|x| ziel(&x.0)).map(|x| x.1).collect();
    }
    if v.aenderungen.is_empty() {
        let (alt, neu) = (abweichend(p, &p.book, halle), abweichend(p, &book, halle));
        vergleiche(&mut v, &[alt], &[neu]);
    }
    let offen: Vec<String> = offene(p, &book, halle).iter().map(meldung).collect();
    v.unsicher.extend(offen.iter().take(EINZELN).map(|t| format!("Noch offen: {t}")));
    if offen.len() > EINZELN {
        v.unsicher.push(format!("Noch offen: {} weitere Punkte.", offen.len() - EINZELN));
    }
    let ziel = match &auftrag {
        Auftrag::Halle { bauteil, .. } | Auftrag::Garage { bauteil, .. } => {
            let neu = || book.hallenbau.liste().into_iter().map(|x| x.0).find(|b| !p.book.hallenbau.gibt_es(*b));
            bauteil.or_else(neu)
        }
        _ => None,
    };
    if let Some(b) = ziel {
        let fehlt = offene_vorgaben(&book, b);
        if !fehlt.is_empty() {
            v.unsicher.push(format!("Offene Projektvorgaben: {}.", fehlt.join(", ")));
        }
    }
    herkunft(&mut v, &quellen);
    Ok(v)
}
/// Zahl der geführten Teile, die von den Angaben abweichen.
fn abweichend(p: &Plan, b: &Book, halle: bool) -> Eintrag {
    let n = offene(p, b, halle).iter().filter(|x| x.nachfuehrbar).count();
    let text = if n == 0 { "stimmt mit den Angaben überein".into() } else { format!("{n} Abweichungen") };
    ("gefuehrt".into(), "Stützen und Binder".into(), text)
}

fn ausfuehren(p: &mut Plan, text: &str, halle: bool) -> R<String> {
    let (auftrag, _) = lesen(&p.book, text, halle)?;
    auftrag.ausfuehren(p)
}
