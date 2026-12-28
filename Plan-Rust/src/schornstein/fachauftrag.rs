//! BIM-37 · Schornstein und Feuerstätte im Verzeichnis der Fachaufträge. Der
//! Fachteil ist der [`Vorgang`] selbst. Bei vorhandenen Bauteilen bleiben
//! nicht genannte Angaben stehen, ein neuer Abstand braucht eine neue Quelle.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{ergebnis, herkunft, vergleiche, Eintrag};
use crate::werkbereich::ergaenzen::{ergaenzen, objekt, ohne_quellen, quellen, vollstaendig};
use crate::werkbereich::{geaendert, offene_punkte, Fach};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "schornstein",
    titel: "Schornstein und Feuerstätte",
    beschreibung: "Einen durchgehenden Schornstein mit Schalen, Reinigungsöffnungen und Höhe über Dach sowie Ofen oder Kamin mit Anschluss einsetzen, ändern oder entfernen. Decken und Dach werden ausgespart. Die Vorschau nennt Zuglänge, Öffnungen und offene Punkte.",
    anleitung: "Fachauftrag Schornstein. Alle Maße in Metern, auch Schalendicken und Durchmesser, Drehung in Grad. „von“ und „ebene“ sind Geschossnummern ab 0. „fuss“ und „hoehe“ gelten über dem Fußboden des Geschosses. „ueber_dach“ ist die Höhe der Oberkante über der Dachfläche an der Mitte des Zugs. „breite“ und „tiefe“ des Zugs sind lichte Maße, „schalen“ stehen von innen nach außen. „schalen“ und „reinigung“ nennst du immer vollständig, wenn sich darin etwas ändert. „seite“ 0 zeigt im Plan nach unten, 1 nach rechts, 2 nach oben, 3 nach links. Zuglänge, Oberkante und Öffnungen rechnet das Programm, nenne sie nie selbst.\nFür ein neues Bauteil entfällt „bauteil“. Bei vorhandenen nennst du die Kennung und nur, was sich ändert. null leert eine Angabe. „zug“ im Anschluss ist die Nummer aus der Kennung, bei ZU-01 also 1. Eine Dachdurchdringung „Kamin“ über dem Zug übernimmt er selbst.\n„abstand“ zu Holz braucht einen „beleg“ mit „quelle“ und „stand“. Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein. Genau ein Vorgang je Antwort. Keine Aussage zu Brandschutz, Zug oder Heizleistung.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let offen = json!({"type": ["string", "null"]});
    let ganz = json!({"type": "integer"});
    let wahl = |w: Vec<&str>| json!({"type": "string", "enum": w});
    let beleg = objekt(&["quelle", "stand"], json!({"quelle": text, "stand": text}));
    let abstand = objekt(&["meter"], json!({"meter": zahl, "beleg": beleg}));
    let ort = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let schale = objekt(
        &["art", "dicke"],
        json!({"art": wahl(Schalenart::ALLE.iter().map(|a| a.kurz()).collect()), "dicke": zahl, "baustoff": offen}),
    );
    let reinigung = objekt(
        &["ebene", "hoehe", "breite", "hoch"],
        json!({"ebene": ganz, "hoehe": zahl, "breite": zahl, "hoch": zahl, "seite": ganz}),
    );
    let zug = objekt(
        &[],
        json!({"name": text, "von": ganz, "fuss": zahl, "ort": ort, "drehung": zahl, "breite": zahl,
            "tiefe": zahl, "rund": {"type": "boolean"}, "schalen": {"type": "array", "items": schale},
            "fuge": zahl, "abstand": abstand, "ueber_dach": zahl,
            "reinigung": {"type": "array", "items": reinigung}}),
    );
    let anschluss = objekt(&[], json!({"zug": ganz, "hoehe": zahl, "durchmesser": zahl}));
    let ofen = objekt(
        &[],
        json!({"name": text, "art": wahl(Ofenart::ALLE.iter().map(|a| a.kurz()).collect()), "ebene": ganz,
            "ort": ort, "drehung": zahl, "breite": zahl, "tiefe": zahl, "hoehe": zahl, "baustoff": offen,
            "anschluss": anschluss}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("zug", &["angabe"], json!({"bauteil": text, "angabe": zug})),
        v("feuerstaette", &["angabe"], json!({"bauteil": text, "angabe": ofen})),
        v("entfernen", &["bauteil"], json!({"bauteil": text})),
    ]})
}

/// Angaben eines Zugs ohne die übernommene Dachdurchdringung.
fn zugangabe(z: &Zug) -> Value {
    let mut v = json!(z);
    if let Some(o) = v.as_object_mut() {
        o.remove("kamin");
    }
    v
}

/// Geschosse, Dächer und Bauteile ohne Quellen, dazu die offenen Punkte.
fn auszug(p: &Plan) -> R<Value> {
    let s = auswerten(&p.doc, &p.book)?;
    let b = &p.book;
    let ohne = |mut v: Value| {
        ohne_quellen(&mut v);
        v
    };
    let geschosse = s.fussboden.iter().enumerate().map(|(i, z)| {
        json!({"ebene": i, "name": b.level_label(i, 0, true), "fussboden": rund(*z)})
    });
    let daecher = daecher(b).iter().map(|d| {
        let umriss: Vec<_> = d.umriss.iter().map(|p| [rund(p.x), rund(p.y)]).collect();
        json!({"name": d.name, "umriss": umriss})
    });
    let kamine = b.dacheinbauten.liste.iter().filter(|e| e.art == Einbauart::Kamin);
    let kamine = kamine.map(|k| json!({"name": k.name, "ort": [rund(k.ort.x), rund(k.ort.y)], "ueber_dach": rund(k.hoehe)}));
    let zuege = s.zuege.iter().map(|z| {
        ohne(json!({"bauteil": zugkennung(z.id), "angabe": zugangabe(&z.angabe),
            "laenge": rund(z.laenge()), "unten": rund(z.unten), "oben": rund(z.oben)}))
    });
    let oefen = s.oefen.iter().map(|o| json!({"bauteil": ofenkennung(o.id), "angabe": o.angabe}));
    Ok(json!({
        "geschosse": liste(geschosse, 700),
        "daecher": liste(daecher, 700),
        "kamine_am_dach": liste(kamine, 300),
        "schornsteine": liste(zuege, 1500),
        "feuerstaetten": liste(oefen, 900),
        "offen": liste(s.befunde.iter().map(|b| json!(b.satz())), 500),
    }))
}

/// Pflichtangaben je Vorgang mit ihrem Namen.
fn noetig(vorgang: &str) -> &'static [(&'static str, &'static str)] {
    match vorgang {
        "zug" => &[
            ("/ort", "Lage"),
            ("/von", "Geschoss am Fuß"),
            ("/fuss", "Höhe des Fußes"),
            ("/breite", "Lichte Breite"),
            ("/tiefe", "Lichte Tiefe"),
            ("/schalen", "Schalen"),
            ("/fuge", "Spalt zu Betondecken"),
            ("/ueber_dach", "Höhe über der Dachfläche"),
            ("/abstand/meter", "Abstand zu Holz"),
            ("/abstand/beleg", "Quelle des Abstands zu Holz"),
        ],
        "feuerstaette" => &[
            ("/art", "Art der Feuerstätte"),
            ("/ebene", "Geschoss"),
            ("/ort", "Lage"),
            ("/breite", "Breite"),
            ("/tiefe", "Tiefe"),
            ("/hoehe", "Höhe"),
            ("/anschluss/zug", "Schornstein des Anschlusses"),
            ("/anschluss/hoehe", "Höhe des Anschlusses"),
            ("/anschluss/durchmesser", "Durchmesser des Rauchrohrs"),
        ],
        _ => &[],
    }
}

/// Liest den Fachteil und ergänzt ihn aus dem vorhandenen Bauteil. Dazu die
/// neu genannten Quellen.
fn lesen(b: &Book, text: &str) -> R<(Vorgang, Vec<String>)> {
    let unlesbar = |e: serde_json::Error| format!("Der Auftrag ist unlesbar: {e}");
    let mut v: Value = serde_json::from_str(text).map_err(unlesbar)?;
    let neu = quellen(&v);
    let art = v["vorgang"].as_str().unwrap_or_default().to_owned();
    let bauteil = v["bauteil"].as_str().unwrap_or_default().trim().to_owned();
    let s = &b.schornsteine;
    let alt = match art.as_str() {
        _ if bauteil.is_empty() => Value::Null,
        "zug" => zugangabe(&s.zuege[&finde(&s.zuege, &bauteil, zugkennung)?]),
        "feuerstaette" => json!(s.feuerstaetten[&finde(&s.feuerstaetten, &bauteil, ofenkennung)?]),
        _ => Value::Null,
    };
    if let Some(angabe) = v.get_mut("angabe") {
        ergaenzen(angabe, &alt);
        if let Some(o) = angabe.as_object_mut() {
            // Die Übernahme eines Kamins am Dach regelt allein das Programm.
            o.remove("kamin");
            if o.get("rund").and_then(Value::as_bool) == Some(true) {
                if let Some(d) = o.get("breite").cloned() {
                    o.insert("tiefe".into(), d);
                }
            }
            if o.get("reinigung").is_some_and(Value::is_null) {
                o.remove("reinigung");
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
    let (alt, neu) = (auswerten(&p.doc, &p.book)?, auswerten(&p.doc, &book)?);
    let mut v = Vorschau::default();
    vergleiche(&mut v, &eintraege(&p.doc, &p.book), &eintraege(&p.doc, &book));
    v.betroffen = v.aenderungen.iter().map(|z| z.titel.clone()).collect();
    let paar = |f: fn(&Stand) -> f64| (Some(f(&alt)), Some(f(&neu)));
    ergebnis(&mut v, "Zuglänge", paar(|s| s.zuege.iter().map(|z| z.laenge()).sum()), "m");
    ergebnis(&mut v, "Öffnungen in Decken", paar(|s| s.zuege.iter().flat_map(|z| &z.decken).map(|d| d.flaeche).sum()), "m²");
    ergebnis(&mut v, "Öffnungen im Dach", paar(|s| s.zuege.iter().flat_map(|z| &z.daecher).map(|d| d.flaeche).sum()), "m²");
    v.unsicher.extend(offene_punkte(&neu.befunde));
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (vorgang, _) = lesen(&p.book, text)?;
    crate::werkbereich::ausfuehren::<Bereich>(p, &vorgang)
}
