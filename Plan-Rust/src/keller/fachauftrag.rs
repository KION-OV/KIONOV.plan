//! BIM-37 · Keller im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Vorgang`] selbst. Bei vorhandenen Bauteilen bleiben nicht genannte
//! Angaben stehen, neue belegte Werte brauchen eine neue Quelle.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::trinkwasser::block::auftrag::{ergebnis, herkunft, vergleiche, Eintrag};
use crate::werkbereich::ergaenzen::{ergaenzen, objekt, ohne_quellen, quellen, vollstaendig};
use crate::werkbereich::{geaendert, offene_punkte, Fach};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "keller",
    titel: "Kellerabdichtung und Lichtschächte",
    beschreibung: "Bauwerksabdichtung, Schutzschicht, Drainage, Lichtschächte und Durchdringungen am Keller eintragen, ändern oder entfernen. Die Vorschau nennt Flächen, Tiefen und Unterbrechungen der Abdichtung.",
    anleitung: "Fachauftrag Keller. Alle Maße in Metern, auch Schichtdicken und Durchmesser. Höhen „oberkante“, „hoehe“ und „meter“ der Geländehöhe gelten über Projekt-Null. „gefaelle“ ist der Höhenverlust je Meter, 0.005 bedeutet 0,5 %. Flächen, Sohlen und Tiefen rechnet das Programm, nenne sie nie selbst.\nFür ein neues Bauteil entfällt „bauteil“. Bei vorhandenen nennst du die Kennung und nur, was sich ändert. null leert eine Angabe. „fenster“ und „oeffnung“ sind Kennungen aus „oeffnungen“. „unter“ ist das Maß von der Brüstung bis zur Sohle des Lichtschachts. Ein Rohr ohne „hoehe“ geht durch die Bodenplatte, mit „hoehe“ durch die nächste Außenwand.\n„sockel“, „eignung“, die Wassereinwirkung und die Geländehöhe brauchen einen „beleg“ mit „quelle“ und „stand“. Werte und Belege müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte aus dem Gedächtnis ein und schließe die Wassereinwirkung nie aus dem Gelände. Genau ein Vorgang je Antwort. Keine Freigabe und keine Aussage zur Dichtheit.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let offen = |t: &str| json!({"type": [t, "null"]});
    let ganz = json!({"type": "integer"});
    let wahl = |w: Vec<&str>| json!({"type": "string", "enum": w});
    let beleg = objekt(&["quelle", "stand"], json!({"quelle": text, "stand": text}));
    let mass = objekt(&["meter"], json!({"meter": zahl, "beleg": beleg}));
    let art = wahl(Art::ALLE.iter().map(|a| a.kurz()).collect());
    let schicht = objekt(&["art"], json!({"art": art, "dicke": offen("number")}));
    let einwirkung = wahl(Einwirkung::ALLE.iter().map(|a| a.kurz()).collect());
    let ort = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let abdichtung = objekt(
        &[],
        json!({"boden": schicht, "wand": schicht,
            "lage": wahl(Lage::ALLE.iter().map(|a| a.kurz()).collect()),
            "anschluss": wahl(Anschluss::ALLE.iter().map(|a| a.kurz()).collect()),
            "sockel": mass,
            "schutz": objekt(&["baustoff"], json!({"baustoff": text, "dicke": offen("number")})),
            "eignung": objekt(&["einwirkungen"], json!({
                "einwirkungen": {"type": "array", "items": einwirkung}, "beleg": beleg}))}),
    );
    let schacht = objekt(
        &[],
        json!({"name": text, "fenster": ganz, "breite": zahl, "ausladung": zahl, "unter": zahl,
            "oberkante": zahl, "wand": zahl, "baustoff": offen("string"), "rost": offen("string"),
            "entwaesserung": offen("string"), "anschluss": offen("string")}),
    );
    let rohr = objekt(
        &[],
        json!({"name": text, "ort": ort, "hoehe": offen("number"), "durchmesser": zahl, "abdichtung": offen("string")}),
    );
    let drainage = objekt(
        &[],
        json!({"abstand": zahl, "durchmesser": zahl, "tiefe": zahl, "gefaelle": zahl,
            "baustoff": offen("string"), "ableitung": offen("string")}),
    );
    let wasser = objekt(&["einwirkung"], json!({"einwirkung": einwirkung, "beleg": beleg}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("abdichtung", &["angabe"], json!({"angabe": abdichtung})),
        v("gelaende", &["angabe"], json!({"angabe": mass})),
        v("wasser", &["angabe"], json!({"angabe": wasser})),
        v("drainage", &["angabe"], json!({"angabe": drainage})),
        v("lichtschacht", &["angabe"], json!({"bauteil": text, "angabe": schacht})),
        v("durchdringung", &["angabe"], json!({"bauteil": text, "angabe": rohr})),
        v("oeffnung", &["oeffnung", "anschluss"], json!({"oeffnung": ganz, "anschluss": text})),
        v("entfernen", &["bauteil"], json!({"bauteil": text})),
    ]})
}

/// Öffnungen, Gelände und Bauteile ohne Quellen, dazu die offenen Punkte.
fn auszug(p: &Plan) -> R<Value> {
    let s = auswerten(&p.doc, &p.book)?;
    let k = &s.keller;
    let ohne = |mut v: Value| {
        ohne_quellen(&mut v);
        v
    };
    let mit = |kennung: String, v: Value| ohne(json!({"bauteil": kennung, "angabe": v}));
    let seiten = s.seiten.iter().map(|x| {
        let g = x.gelaende.as_ref().map(|g| [g.first(), g.last()].map(|q| q.map(|q| rund(q.1))));
        json!({"von": [rund(x.a.x), rund(x.a.y)], "bis": [rund(x.b.x), rund(x.b.y)], "gelaende": g})
    });
    let oeffnungen = s.oeffnungen.iter().map(|o| {
        json!({"id": o.id, "art": if o.fenster { "fenster" } else { "tuer" }, "geschoss": o.ebene,
            "breite": rund(o.loch.s[1] - o.loch.s[0]), "unterkante": rund(o.loch.z[0]),
            "oberkante": rund(o.loch.z[1]), "ort": [rund(o.ort.x), rund(o.ort.y)]})
    });
    Ok(json!({
        "seiten": liste(seiten, 900),
        "oeffnungen": liste(oeffnungen, 1200),
        "unterkante_bodenplatte": rund(s.unten),
        "abdichtung": ohne(json!(k.abdichtung)),
        "wasser": ohne(json!(k.wasser)),
        "gelaendehoehe": ohne(json!(k.gelaende)),
        "drainage": ohne(json!(k.drainage)),
        "lichtschaechte": liste(k.lichtschaechte.iter().map(|(id, l)| mit(schachtkennung(*id), json!(l))), 900),
        "durchdringungen": liste(k.durchdringungen.iter().map(|(id, l)| mit(rohrkennung(*id), json!(l))), 600),
        "offen": liste(s.befunde.iter().map(|b| json!(b.satz())), 500),
    }))
}

/// Pflichtangaben je Vorgang mit ihrem Namen.
fn noetig(vorgang: &str) -> &'static [(&'static str, &'static str)] {
    match vorgang {
        "abdichtung" => &[
            ("/lage", "Lage der Bodenabdichtung"),
            ("/boden/art", "Art der Bodenabdichtung"),
            ("/wand/art", "Art der Wandabdichtung"),
            ("/sockel/meter", "Sockelhöhe"),
            ("/sockel/beleg", "Quelle der Sockelhöhe"),
            ("/schutz/baustoff", "Baustoff der Schutzschicht"),
            ("/eignung/einwirkungen", "Einwirkungen der Eignung"),
            ("/eignung/beleg", "Quelle der Eignung"),
        ],
        "gelaende" => &[("/meter", "Geländehöhe"), ("/beleg", "Quelle der Geländehöhe")],
        "wasser" => &[("/einwirkung", "Wassereinwirkung"), ("/beleg", "Quelle der Wassereinwirkung")],
        "drainage" => &[
            ("/abstand", "Abstand"),
            ("/durchmesser", "Durchmesser"),
            ("/tiefe", "Tiefe der Rohrsohle"),
            ("/gefaelle", "Gefälle"),
        ],
        "lichtschacht" => &[
            ("/fenster", "Kellerfenster"),
            ("/breite", "Lichte Breite"),
            ("/ausladung", "Lichte Tiefe vor der Wand"),
            ("/unter", "Sohle unter der Brüstung"),
            ("/oberkante", "Oberkante"),
            ("/wand", "Wanddicke"),
        ],
        "durchdringung" => &[("/name", "Leitung"), ("/ort", "Lage"), ("/durchmesser", "Durchmesser")],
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
    let k = &b.keller;
    let alt = match art.as_str() {
        "abdichtung" => json!(k.abdichtung),
        // Geländehöhe und Wassereinwirkung sind je ein Wert mit seiner Quelle.
        // Sie kommen immer zusammen, die alte Quelle wird nicht ergänzt.
        "gelaende" | "wasser" => Value::Null,
        "drainage" => json!(k.drainage),
        "lichtschacht" if !bauteil.is_empty() => {
            json!(k.lichtschaechte[&finde(&k.lichtschaechte, &bauteil, schachtkennung)?])
        }
        "durchdringung" if !bauteil.is_empty() => {
            json!(k.durchdringungen[&finde(&k.durchdringungen, &bauteil, rohrkennung)?])
        }
        _ => Value::Null,
    };
    if let Some(angabe) = v.get_mut("angabe") {
        ergaenzen(angabe, &alt);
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
    let paar = |f: fn(&Stand) -> Option<f64>| (f(&alt), f(&neu));
    ergebnis(&mut v, "Abdichtungsfläche", paar(Stand::abdichtungsflaeche), "m²");
    ergebnis(&mut v, "Erdberührte Wandfläche", paar(Stand::erdflaeche), "m²");
    v.unsicher.extend(offene_punkte(&neu.befunde));
    herkunft(&mut v, &quellen);
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (vorgang, _) = lesen(&p.book, text)?;
    crate::werkbereich::ausfuehren::<Bereich>(p, &vorgang)
}
