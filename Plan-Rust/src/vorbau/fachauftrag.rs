//! KI-10 · Vordächer und Wintergärten im Verzeichnis der Fachaufträge. Der
//! Fachteil ist der [`Vorgang`] selbst. Bei vorhandenen Vorbauten bleiben nicht
//! genannte Angaben stehen, neue belegte Werte brauchen eine neue Quelle.
use super::geometrie::Flucht;
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{ergebnis, herkunft, vergleiche, Eintrag};
use serde_json::{json, Map, Value};

/// Kennung für einen neuen Vorbau. Die dauerhafte vergibt das Programm.
const NEU: &str = "neu";
/// Offene Angaben, die einzeln in der Vorschau stehen.
const EINZELN: usize = 6;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "vorbauten",
    titel: "Vordächer und Wintergärten",
    beschreibung: "Vordach oder Wintergarten an eine Wand setzen, ändern oder entfernen, mit Gefälle, Sprossenteilung, Tragart, Entwässerung und der Angabe beheizt oder unbeheizt. Die Vorschau nennt Dach-, Glas- und Raumflächen und offene Angaben.",
    anleitung: "Fachauftrag Vordächer und Wintergärten. Alle Maße in Metern, Höhen über dem Fußboden des Geschosses, Winkel in Grad. Für einen neuen Vorbau ist „id“ gleich „neu“. Bei vorhandenen nennst du nur, was sich ändert.\n„wand“ ist die Nummer einer Wand aus „daten“. „seite“ ist dort je Wand mit der Himmelsrichtung beschrieben, die positive y-Achse zeigt nach unten im Plan. „mitte“ ist der Weg vom Wandanfang a zur Mitte des Vorbaus.\nVordach: „breite“ entlang der Wand, „ausladung“ waagerecht, „anschluss“ ist die Unterkante an der Wand, „neigung“ das Gefälle nach außen, „eindeckung“ glas, blech, holz oder beton. „verglasung“ gibt es nur bei Glas: „felder“ entlang der Wand, „reihen“ im Gefälle, „sprosse“ und „rand“ als Ansichtsbreite, „lueftung“ als Liste von [Feld, Reihe] ab 1, „sonnenschutz“ ist „aussen“ oder „innen“. „tragart“ hat „art“ gleich „auskragend“, „abgehaengt“ mit „stangen“ und „hoehe“ der Befestigung oder „stuetzen“ mit „anzahl“ und „typ“ aus „stuetzentypen“.\nWintergarten: „breite“ und „tiefe“ sind Außenmaße, „traufe“ ist die Wandhöhe vorn, „anschluss“ die Unterkante des Glasdachs am Haus und liegt höher als „traufe“. „dach“ ist die Sprossenteilung wie „verglasung“, „giebelrand“ die Rahmenbreite der Giebel. „beheizt“ ist true oder false und muss aus dem Auftrag kommen. Ein Wintergarten entsteht nur im geöffneten Geschoss.\n„entwaesserung“ hat „art“ gleich „rinne“ oder „tropfkante“ und bei Rinne wahlweise „fallrohr“ gleich „anfang“ oder „ende“. „produkt“ und „eigenlast“ in kN/m² brauchen einen „beleg“ mit „quelle“ und „stand“. Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. Genau ein Vorgang je Antwort. Keine Aussage zu Tragwerk, Wärmeschutz, Absturzsicherheit oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text, ganz) = (json!({"type": "number"}), json!({"type": "string"}), json!({"type": "integer"}));
    let wahl = |w: &[&str]| json!({"type": "string", "enum": w});
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false,
            "required": noetig, "properties": felder})
    };
    let beleg = objekt(&["quelle", "stand"], json!({"quelle": text, "stand": text}));
    let last = objekt(&["wert"], json!({"wert": zahl, "beleg": beleg}));
    let wasser = objekt(&["art"], json!({"art": wahl(&["rinne", "tropfkante"]), "fallrohr": wahl(&["anfang", "ende"])}));
    let tragart = json!({"anyOf": [
        variante("art", "auskragend", &[], json!({})),
        variante("art", "abgehaengt", &["stangen", "hoehe"], json!({"stangen": ganz, "hoehe": zahl})),
        variante("art", "stuetzen", &["anzahl", "typ"], json!({"anzahl": ganz, "typ": text})),
    ]});
    let vordach = objekt(
        &["id"],
        json!({"id": text, "name": text, "wand": ganz, "seite": wahl(&["plus", "minus"]), "mitte": zahl,
            "breite": zahl, "ausladung": zahl, "anschluss": zahl, "neigung": zahl, "dicke": zahl,
            "eindeckung": wahl(&["glas", "blech", "holz", "beton"]),
            "verglasung": glas::schema(), "tragart": tragart, "entwaesserung": wasser, "eigenlast": last}),
    );
    let wintergarten = objekt(
        &["id"],
        json!({"id": text, "name": text, "wand": ganz, "seite": wahl(&["plus", "minus"]), "mitte": zahl,
            "breite": zahl, "tiefe": zahl, "traufe": zahl, "anschluss": zahl, "wanddicke": zahl,
            "plattendicke": zahl, "dicke": zahl, "dach": glas::schema(), "giebelrand": zahl,
            "beheizt": {"type": "boolean"}, "entwaesserung": wasser, "eigenlast": last,
            "produkt": objekt(&[], json!({"hersteller": text, "bezeichnung": text,
                "u_wert": zahl, "g_wert": zahl, "schall": zahl, "beleg": beleg}))}),
    );
    json!({"anyOf": [
        variante("vorgang", "vordach_setzen", &["vordach"], json!({"vordach": vordach})),
        variante("vorgang", "wintergarten_setzen", &["wintergarten"], json!({"wintergarten": wintergarten})),
        variante("vorgang", "entfernen", &["id"], json!({"id": text})),
    ]})
}

/// Himmelsrichtung im Plan, Norden liegt oben.
fn richtung(n: Pt) -> &'static str {
    if n.y.abs() >= n.x.abs() {
        if n.y > 0. { "unten" } else { "oben" }
    } else if n.x > 0. {
        "rechts"
    } else {
        "links"
    }
}

/// Wände des geöffneten Geschosses, Vorbauten ohne Quellen und offene Angaben.
fn auszug(p: &Plan) -> R<Value> {
    let (doc, b) = (&p.doc, &p.book);
    if !doc.items.iter().any(|i| i.kind == Kind::Wall) && b.vorbauten.is_empty() {
        return Err("Im geöffneten Geschoss gibt es noch keine Wand.".into());
    }
    let waende = doc.items.iter().filter(|i| i.kind == Kind::Wall).filter_map(|w| {
        let f = Flucht::neu(doc, b, w.id, Wandseite::Plus)?;
        Some(json!({"wand": w.id, "a": [rund(w.a.x), rund(w.a.y)], "b": [rund(w.b.x), rund(w.b.y)],
            "laenge": rund(f.laenge), "hoehe": rund(w.height),
            "plus": richtung(f.n), "minus": richtung(f.n * -1.)}))
    });
    let ohne_quellen = |mut v: Value| {
        if let Some(o) = v.as_object_mut() {
            for k in ["eigenlast", "produkt"] {
                if let Some(x) = o.get_mut(k).and_then(Value::as_object_mut) {
                    x.remove("beleg");
                }
            }
            if let Some(t) = o.get_mut("tragart").and_then(Value::as_object_mut) {
                t.remove("ids");
            }
        }
        v
    };
    let stand = auswerten(doc, b);
    let gueltig = |id: &str| stand.iter().any(|s| s.id == id && s.gueltig());
    let mit = |mut v: Value, id: &str| {
        v["gueltig"] = json!(gueltig(id));
        ohne_quellen(v)
    };
    let v = &b.vorbauten;
    let gaerten = v.wintergaerten.iter().map(|w| match w.angabe(doc, b) {
        Ok(a) => mit(json!(a), &w.id),
        Err(e) => json!({"id": w.id, "name": w.name, "gueltig": false, "grund": e}),
    });
    let typen = crate::stuetze::typen_fuer(crate::stuetze::Art::Stuetze);
    Ok(json!({
        "waende": liste(waende, 1800),
        "vordaecher": liste(v.vordaecher.iter().map(|x| mit(json!(x), &x.id)), 900),
        "wintergaerten": liste(gaerten, 900),
        "stuetzentypen": liste(typen.map(|t| json!([t.id, t.titel()])), 500),
        "offen": liste(offenes(&stand).iter().map(|t| json!(t)), 400),
    }))
}

/// Ungültige Vorbauten zuerst, danach fehlende Angaben.
fn offenes(stand: &[Stand]) -> Vec<String> {
    let mut out: Vec<String> = stand.iter().filter_map(Stand::meldung).collect();
    for s in stand {
        out.extend(s.hinweise.iter().chain(&s.offen).map(|o| format!("{} · {o}", s.name)));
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
fn vollstaendig(teil: &Value, vordach: bool) -> R<()> {
    let leer = |x: Option<&Value>| x.is_none_or(|x| x.is_null() || x.as_str().is_some_and(|t| t.trim().is_empty()));
    let mut fehlt: Vec<&str> = Vec::new();
    let mut braucht = |pfad: &str, name: &'static str| {
        if leer(teil.pointer(pfad)) && !fehlt.contains(&name) {
            fehlt.push(name);
        }
    };
    for (pfad, name) in [
        ("/name", "Name"),
        ("/wand", "Wand"),
        ("/seite", "Seite der Wand"),
        ("/mitte", "Mitte an der Wand"),
        ("/breite", "Breite"),
        ("/anschluss", "Höhe des Anschlusses"),
        ("/dicke", if vordach { "Dicke" } else { "Höhe der Dachprofile" }),
    ] {
        braucht(pfad, name);
    }
    let eigene: &[(&str, &'static str)] = if vordach {
        &[
            ("/ausladung", "Ausladung"),
            ("/neigung", "Gefälle"),
            ("/eindeckung", "Eindeckung"),
            ("/tragart/art", "Tragart"),
        ]
    } else {
        &[
            ("/tiefe", "Tiefe"),
            ("/traufe", "Traufhöhe"),
            ("/wanddicke", "Wanddicke"),
            ("/plattendicke", "Dicke der Bodenplatte"),
            ("/giebelrand", "Rahmenbreite der Giebel"),
        ]
    };
    for (pfad, name) in eigene {
        braucht(pfad, name);
    }
    let glas = if vordach { "/verglasung" } else { "/dach" };
    if !vordach || !leer(teil.pointer(glas)) {
        for (feld, name) in [
            ("felder", "Glasfelder in der Breite"),
            ("reihen", "Glasfelder im Gefälle"),
            ("sprosse", "Sprossenbreite"),
            ("rand", "Randprofil"),
        ] {
            braucht(&format!("{glas}/{feld}"), name);
        }
    }
    if !leer(teil.pointer("/eigenlast")) {
        braucht("/eigenlast/wert", "Eigenlast");
        braucht("/eigenlast/beleg/quelle", "Quelle der Eigenlast");
        braucht("/eigenlast/beleg/stand", "Stand der Quelle");
    }
    if !leer(teil.pointer("/produkt")) {
        braucht("/produkt/hersteller", "Hersteller");
        braucht("/produkt/bezeichnung", "Produktbezeichnung");
        braucht("/produkt/beleg/quelle", "Quelle der Produktdaten");
        braucht("/produkt/beleg/stand", "Stand der Quelle");
    }
    if fehlt.is_empty() {
        Ok(())
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

/// Der Vorgang mit dauerhafter Kennung und die im Auftrag genannten Quellen.
fn lesen(doc: &Doc, b: &Book, text: &str) -> R<(Vorgang, Vec<String>)> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| format!("Vorbau unlesbar: {e}"))?;
    let feld = match v["vorgang"].as_str() {
        Some("vordach_setzen") => "vordach",
        Some("wintergarten_setzen") => "wintergarten",
        _ => return Ok((Vorgang::aus_json(text)?, vec![])),
    };
    let vordach = feld == "vordach";
    let mut quellen: Vec<String> = Vec::new();
    for pfad in ["eigenlast", "produkt"] {
        let teil = |k: &str| v.pointer(&format!("/{feld}/{pfad}/beleg/{k}")).and_then(Value::as_str);
        if let (Some(q), Some(s)) = (teil("quelle"), teil("stand")) {
            let t = format!("{} · {}", q.trim(), s.trim());
            if !quellen.contains(&t) {
                quellen.push(t);
            }
        }
    }
    if let Some(e) = v[feld].as_object_mut() {
        let id = e.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
        if id == NEU {
            e.insert("id".into(), json!(crate::baukoerper::uid()));
        } else {
            let alt = if vordach {
                json!(b.vorbauten.vordach(&id).ok_or("Dieses Vordach gibt es nicht.")?)
            } else {
                json!(b.vorbauten.wintergarten(&id).ok_or("Diesen Wintergarten gibt es nicht.")?.angabe(doc, b)?)
            };
            for teil in ["verglasung", "dach", "eigenlast", "produkt"] {
                if let Some(x) = e.get_mut(teil).and_then(Value::as_object_mut) {
                    ergaenzen(x, &alt[teil]);
                }
            }
            // Eine andere Tragart beginnt ohne die Angaben der bisherigen.
            if let Some(x) = e.get_mut("tragart").and_then(Value::as_object_mut) {
                if x.get("art") == alt["tragart"].get("art") {
                    ergaenzen(x, &alt["tragart"]);
                }
            }
            ergaenzen(e, &alt);
            // Mit Glas geht auch die Sprossenteilung.
            if vordach && e.get("eindeckung").is_some_and(|x| x != "glas") {
                e.remove("verglasung");
            }
        }
    }
    vollstaendig(&v[feld], vordach)?;
    Ok((Vorgang::aus_json(&v.to_string())?, quellen))
}

/// Alle Angaben einzeln. Kennungen dienen nur dem Vergleich.
fn eintraege(b: &Book, stand: &[Stand]) -> Vec<Eintrag> {
    let mut out = Vec::new();
    for s in stand {
        let mut eintrag = |key: &str, titel: &str, text: String| {
            out.push((format!("{key}/{}", s.id), format!("{} · {titel}", s.name), text));
        };
        let ort = s.ebene.map_or(String::new(), |ix| format!("{} · ", b.level_name(ix)));
        if let Some(w) = s.werte {
            let mass = format!("{} × {} m", zahl(w.breite, 2), zahl(w.tiefe, 2));
            eintrag("lage", "Lage und Maße", format!("{} · {ort}Wand {} · {mass}", s.art.titel(), s.wand));
            let hoehen = format!(
                "Anschluss {} m · Traufe {} m · Neigung {}°",
                zahl(w.anschluss, 2),
                zahl(w.vorn, 2),
                zahl(w.neigung, 1)
            );
            eintrag("hoehen", "Höhen", hoehen);
        }
        let quelle = |l: &Wert| format!("{} kN/m² · Quelle: {}", komma(l.wert), l.beleg.text());
        if let Some(v) = b.vorbauten.vordach(&s.id) {
            eintrag("bauteil", "Bauteil", format!("{}, {} mm · {}", v.eindeckung.titel(), komma(mm(v.dicke)), v.tragart.titel()));
            if let Some(g) = &v.verglasung {
                eintrag("glas", "Verglasung", g.text());
            }
            if let Some(e) = &v.entwaesserung {
                eintrag("wasser", "Entwässerung", e.text());
            }
            if let Some(l) = &v.eigenlast {
                eintrag("last", "Eigenlast", quelle(l));
            }
        }
        if let Some(w) = b.vorbauten.wintergarten(&s.id) {
            eintrag("raum", "Raum", Wintergarten::waermetext(w.beheizt).into());
            eintrag("glas", "Glasdach", w.dach.text());
            if let Some(e) = &w.entwaesserung {
                eintrag("wasser", "Entwässerung", e.text());
            }
            if let Some(p) = &w.produkt {
                eintrag("produkt", "Produkt", format!("{} · Quelle: {}", p.text(), p.beleg.text()));
            }
            if let Some(l) = &w.eigenlast {
                eintrag("last", "Eigenlast", quelle(l));
            }
        }
    }
    out
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (vorgang, quellen) = lesen(&p.doc, &p.book, text)?;
    let w = p.vorbau_pruefen(std::slice::from_ref(&vorgang))?;
    let alt = auswerten(&p.doc, &p.book);
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.book, &alt), &eintraege(&w.book, &w.ergebnis));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();
    let id = vorgang.kennung();
    let werte = |l: &[Stand]| l.iter().find(|s| s.id == id).and_then(|s| Some((s.name.clone(), s.werte?)));
    let (vorher, nachher) = (werte(&alt), werte(&w.ergebnis));
    if let Some((name, _)) = nachher.as_ref().or(vorher.as_ref()) {
        type Lesen = fn(&Werte) -> Option<f64>;
        let zeilen: [(&str, Lesen); 4] = [
            ("Dachfläche", |w| Some(w.dach)),
            ("Glas im Dach", |w| w.glas.map(|g| g.glas)),
            ("Rahmen und Sprossen", |w| w.glas.map(|g| g.rahmen)),
            ("Raumfläche", |w| w.raum.map(|r| r.flaeche)),
        ];
        for (titel, lesen) in zeilen {
            let paar = (vorher.as_ref().and_then(|x| lesen(&x.1)), nachher.as_ref().and_then(|x| lesen(&x.1)));
            if paar != (None, None) {
                ergebnis(&mut v, &format!("{name} · {titel}"), paar, "m²");
            }
        }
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
    let (vorgang, _) = lesen(&p.doc, &p.book, text)?;
    p.vorbau_setzen(&[vorgang])
}
