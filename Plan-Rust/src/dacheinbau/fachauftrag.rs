//! KI-10 · Dacheinbauten im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Vorgang`] selbst. Bei vorhandenen Einbauten bleiben nicht genannte
//! Angaben stehen, neue belegte Werte brauchen eine neue Quelle.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::baukoerper::dach::{daecher, Dach};
use crate::trinkwasser::block::auftrag::{ergebnis, herkunft, vergleiche, Eintrag};
use serde_json::{json, Map, Value};

/// Kennung für einen neuen Einbau. Die dauerhafte vergibt das Programm.
const NEU: &str = "neu";
/// Offene Angaben, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "dacheinbauten",
    titel: "Dachfenster und Einbauten",
    beschreibung: "Dachfenster, Glasdach, Lichtband, Lichtkuppel, Dachausstieg, Lüfter oder Kamin in eine Dachfläche einsetzen, ändern, versetzen oder entfernen. Die Vorschau nennt Öffnungsfläche und offene Angaben.",
    anleitung: "Fachauftrag Dachfenster und Einbauten. Alle Maße und Lagen in Metern, die Lage „ort“ ist die Mitte im Grundriss und liegt innerhalb der Flächen aus „daten“. Für einen neuen Einbau ist „id“ gleich „neu“. Bei vorhandenen Einbauten nennst du nur, was sich ändert.\n„dachfenster“ und „glasdach“ brauchen mehr als 5° Dachneigung, „lichtband“, „lichtkuppel“ und „dachausstieg“ ein Dach bis 5°. „luefter“ und „kamin“ stehen lotrecht in jeder Fläche. „breite“ läuft entlang der Traufe, „laenge“ bergauf in der Dachfläche, bei Lüfter und Kamin waagerecht. „rund“ gibt es bei Lichtkuppel, Lüfter und Kamin, dann ist „breite“ gleich „laenge“ der Durchmesser. „hoehe“ ist die Höhe von Aufkeilrahmen oder Aufsatzkranz über der Dachfläche, bei Lüfter und Kamin die Oberkante über der Dachfläche in der Mitte.\n„verglasung“ gibt es nur bei „lichtband“ und „glasdach“: „felder“ entlang „breite“, „reihen“ entlang „laenge“, „sprosse“ und „rand“ als Ansichtsbreite in Metern, „lueftung“ als Liste von [Feld, Reihe] ab 1, „sonnenschutz“ ist „aussen“ oder „innen“.\n„abstand“ ist ein verlangter Mindestabstand, „produkt“ nennt Hersteller und Kennwerte. Beide brauchen einen „beleg“ mit „quelle“ und „stand“. Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. Genau ein Vorgang je Antwort. Keine Aussage zu Wärme-, Schall- oder Brandschutz, Tragwerk oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let wahl = |w: &[&str]| json!({"type": "string", "enum": w});
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false,
            "required": noetig, "properties": felder})
    };
    let beleg = objekt(&["quelle", "stand"], json!({"quelle": text, "stand": text}));
    let ort = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let einbau = objekt(
        &["id"],
        json!({"id": text, "name": text, "dach": text, "ort": ort,
            "art": wahl(&["dachfenster", "lichtkuppel", "dachausstieg", "luefter", "kamin", "lichtband", "glasdach"]),
            "verglasung": crate::vorbau::glas::schema(),
            "breite": zahl, "laenge": zahl, "hoehe": zahl, "rund": {"type": "boolean"},
            "oeffnung": wahl(&["fest", "schwing", "klapp", "klapp_schwing", "aufstellbar"]),
            "abstand": objekt(&["meter"], json!({"meter": zahl, "beleg": beleg})),
            "produkt": objekt(&[], json!({"hersteller": text, "bezeichnung": text,
                "u_wert": zahl, "g_wert": zahl, "schall": zahl, "beleg": beleg}))}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("setzen", &["einbau"], json!({"einbau": einbau})),
        v("versetzen", &["id", "ort"], json!({"id": text, "ort": ort})),
        v("entfernen", &["id"], json!({"id": text})),
    ]})
}

/// Dachflächen mit Lage, Einbauten ohne Quellen und offene Angaben.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    if daecher(b).is_empty() {
        return Err("Im Projekt gibt es noch kein Dach.".into());
    }
    let punkte = |r: &[Pt]| r.iter().map(|q| json!([rund(q.x), rund(q.y)])).collect::<Vec<_>>();
    let dach = |d: &Dach| {
        let f = d.flaechen().unwrap_or_default();
        let flaechen: Vec<_> = d
            .flaechenliste(&f)
            .into_iter()
            .flat_map(|(k, neigung, ringe)| {
                let eintrag = |r: &Vec<Pt>| json!({"name": d.teilname(k), "neigung": rund(neigung), "umriss": punkte(r)});
                ringe.iter().map(eintrag).collect::<Vec<_>>()
            })
            .collect();
        json!({"dach": d.id, "name": d.name, "gebaeude": punkte(&d.umriss), "flaechen": flaechen,
            "gauben": d.gauben.len(), "ablaeufe": d.ablaeufe.len(), "attika": d.attika.is_some()})
    };
    let stand = auswerten(b);
    let einbauten = stand.iter().map(|s| {
        let mut v = json!(s.einbau);
        if let Some(o) = v.as_object_mut() {
            // Quellen bleiben auf dem Rechner, den Bezug bestimmt das Programm.
            for k in ["abstand", "produkt"] {
                if let Some(x) = o.get_mut(k).and_then(Value::as_object_mut) {
                    x.remove("beleg");
                }
            }
            o.remove("flaeche");
            o.insert("gueltig".into(), json!(s.gueltig()));
            if s.gefuehrt {
                o.insert("folgt".into(), "Schornstein, hier nicht änderbar".into());
            }
        }
        v
    });
    Ok(json!({
        "daecher": liste(daecher(b).iter().map(dach), 2200),
        "einbauten": liste(einbauten, 1500),
        "offen": liste(offenes(&stand).iter().map(|t| json!(t)), 400),
    }))
}

/// Ungültige Einbauten zuerst, danach fehlende Angaben.
fn offenes(stand: &[Stand]) -> Vec<String> {
    let mut out: Vec<String> = stand.iter().filter_map(Stand::meldung).collect();
    for s in stand {
        out.extend(s.offen.iter().map(|o| format!("{} · {o}", s.einbau.name)));
    }
    out
}

/// Ergänzt nicht genannte Angaben aus dem vorhandenen Eintrag. Nur wenn die
/// Werte gleich bleiben, gilt auch die bisherige Quelle weiter.
fn ergaenzen(neu: &mut Map<String, Value>, alt: &Value) {
    let Some(alt) = alt.as_object() else { return };
    let gleich = neu.iter().filter(|(k, _)| *k != "beleg").all(|(k, v)| match (v.as_f64(), alt.get(k)) {
        (Some(x), Some(y)) => y.as_f64() == Some(x),
        (None, Some(y)) => v == y,
        (_, None) => v.is_null(),
    });
    for (k, v) in alt {
        if k != "beleg" || gleich {
            neu.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
}

/// Nennt fehlende Werte und Belege, bevor der Vorgang gelesen wird.
fn vollstaendig(v: &Value) -> R<()> {
    if v["vorgang"] != "setzen" {
        return Ok(());
    }
    let leer = |x: Option<&Value>| x.is_none_or(|x| x.is_null() || x.as_str().is_some_and(|t| t.trim().is_empty()));
    let mut fehlt: Vec<&str> = Vec::new();
    let mut braucht = |pfad: &str, name: &'static str| {
        if leer(v.pointer(pfad)) && !fehlt.contains(&name) {
            fehlt.push(name);
        }
    };
    braucht("/einbau/name", "Name des Einbaus");
    braucht("/einbau/art", "Art");
    braucht("/einbau/dach", "Dach");
    braucht("/einbau/ort/x", "Lage im Grundriss");
    braucht("/einbau/ort/y", "Lage im Grundriss");
    braucht("/einbau/breite", "Breite");
    braucht("/einbau/laenge", "Länge");
    braucht("/einbau/hoehe", "Höhe über der Dachfläche");
    if !leer(v.pointer("/einbau/abstand")) {
        braucht("/einbau/abstand/meter", "Mindestabstand");
        braucht("/einbau/abstand/beleg/quelle", "Quelle des Mindestabstands");
        braucht("/einbau/abstand/beleg/stand", "Stand der Quelle");
    }
    if !leer(v.pointer("/einbau/verglasung")) {
        braucht("/einbau/verglasung/felder", "Glasfelder in der Breite");
        braucht("/einbau/verglasung/reihen", "Glasfelder im Gefälle");
        braucht("/einbau/verglasung/sprosse", "Sprossenbreite");
        braucht("/einbau/verglasung/rand", "Randprofil");
    }
    if !leer(v.pointer("/einbau/produkt")) {
        braucht("/einbau/produkt/hersteller", "Hersteller");
        braucht("/einbau/produkt/bezeichnung", "Produktbezeichnung");
        braucht("/einbau/produkt/beleg/quelle", "Quelle der Produktdaten");
        braucht("/einbau/produkt/beleg/stand", "Stand der Quelle");
    }
    if fehlt.is_empty() {
        Ok(())
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

/// Der Vorgang mit dauerhafter Kennung und die im Auftrag genannten Quellen.
fn lesen(b: &Book, text: &str) -> R<(Vorgang, Vec<String>)> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| format!("Dacheinbau unlesbar: {e}"))?;
    let mut quellen: Vec<String> = Vec::new();
    for pfad in ["/einbau/abstand/beleg", "/einbau/produkt/beleg"] {
        let teil = |k: &str| v.pointer(pfad).and_then(|x| x.get(k)).and_then(Value::as_str);
        if let (Some(q), Some(s)) = (teil("quelle"), teil("stand")) {
            let t = format!("{} · {}", q.trim(), s.trim());
            if !quellen.contains(&t) {
                quellen.push(t);
            }
        }
    }
    if v["vorgang"] == "setzen" {
        if let Some(e) = v["einbau"].as_object_mut() {
            let id = e.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
            // Ein Durchmesser genügt für beide Maße.
            let durchmesser = e.get("breite").filter(|_| !e.contains_key("laenge")).cloned();
            if id == NEU {
                e.insert("id".into(), json!(crate::baukoerper::uid()));
            } else {
                let alt = json!(b.dacheinbauten.einbau(&id).ok_or("Diesen Dacheinbau gibt es nicht.")?);
                for teil in ["abstand", "produkt", "verglasung"] {
                    if let Some(x) = e.get_mut(teil).and_then(Value::as_object_mut) {
                        ergaenzen(x, &alt[teil]);
                    }
                }
                ergaenzen(e, &alt);
            }
            if let (Some(d), Some(Value::Bool(true))) = (durchmesser, e.get("rund")) {
                e.insert("laenge".into(), d);
            }
        }
    }
    vollstaendig(&v)?;
    Ok((Vorgang::aus_json(&v.to_string())?, quellen))
}

/// Alle Angaben einzeln. Kennungen dienen nur dem Vergleich.
fn eintraege(stand: &[Stand]) -> Vec<Eintrag> {
    let mut out = Vec::new();
    for s in stand {
        let e = &s.einbau;
        let mut eintrag = |key: &str, titel: &str, text: String| {
            out.push((format!("{key}/{}", e.id), format!("{} · {titel}", e.name), text));
        };
        eintrag(
            "lage",
            "Lage",
            format!("{} · {} · Mitte {} / {} m", s.dachname, s.flaechenname, zahl(e.ort.x, 2), zahl(e.ort.y, 2)),
        );
        let mut t = format!("{} · {} · {} {} mm", e.art.titel(), e.masstext(), e.art.hoehenname(), komma(mm(e.hoehe)));
        if !e.art.oeffnungen().is_empty() {
            t += &format!(" · Öffnungsart {}", e.oeffnung.map_or("offen", Oeffnung::titel));
        }
        eintrag("bauteil", "Bauteil", t);
        if let Some(v) = &e.verglasung {
            eintrag("verglasung", "Verglasung", v.text());
        }
        if let Some(a) = &e.abstand {
            eintrag("abstand", "Mindestabstand", format!("{} m · Quelle: {}", komma(a.meter), a.beleg.text()));
        }
        if let Some(p) = &e.produkt {
            eintrag("produkt", "Produkt", format!("{} · Quelle: {}", p.text(), p.beleg.text()));
        }
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (vorgang, quellen) = lesen(&p.book, text)?;
    let w = p.dacheinbau_pruefen(std::slice::from_ref(&vorgang))?;
    let alt = auswerten(&p.book);
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&alt), &eintraege(&w.ergebnis));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();
    for d in daecher(&w.book) {
        let vorher = daecher(&p.book).iter().any(|x| x.id == d.id).then(|| abzug(&p.book, &d.id));
        let titel = format!("{} · Öffnungen in der Dachfläche", d.name);
        ergebnis(&mut v, &titel, (vorher, Some(abzug(&w.book, &d.id))), "m²");
    }
    let platte = [&p.book, &w.book].map(platte::abzug);
    if platte != [0.; 2] {
        ergebnis(&mut v, "Dachplatte · Öffnungen unter Dacheinbauten", (Some(platte[0]), Some(platte[1])), "m²");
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
    p.dacheinbau_setzen(&[vorgang])
}
