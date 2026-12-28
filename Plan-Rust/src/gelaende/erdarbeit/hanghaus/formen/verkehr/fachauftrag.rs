//! LAND-08 · Erschließung im Verzeichnis der Fachaufträge.
//!
//! Der Agent führt dieselben [`Wegvorgang`]-Schritte aus wie das Werkzeug
//! „Wege & Zufahrt“. „pruefen“ allein ist eine Auskunft.
use super::{
    super::fachauftrag::{frei, studie},
    pruefung::{Punkt, Umfeld, Urteil},
    vorgang::Wegvorgang,
    *,
};
use crate::agent::fachauftraege::{
    liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau,
};
use netz::meter;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "aussenwege",
    titel: "Erschließung und Verkehrsflächen",
    beschreibung: "Zufahrt, Wege, Rampen, Treppen, Stellplätze und Bordsteine im Gelände anlegen. Längs- und Quergefälle, Engstellen, Schleppkurve, Bewegungsflächen und stufenlose Wege prüfen.",
    anleitung: "Fachauftrag Erschließung. Höhen und Längen in Metern, X nach rechts, Y nach unten, Norden ist −Y. „vorgaenge“ enthält die Schritte der Reihe nach, „pruefen“ Namen von Strecken oder Flächen. Nur „pruefen“ gibt Auskunft, ohne etwas zu ändern.\nEine Strecke führt über „knoten“ vom Straßenrand zum Ziel. Die ganze Breite liegt im Grundstück, die Grenze behält ihre Höhe. „fahrt“ ist eine Zufahrt, „gang“ ein Weg. Ohne „hoehe“ liegen Anfang und Ende auf dem Gelände, dazwischen ist das Gefälle gleichmäßig. „quer“ in Prozent fällt positiv nach rechts in Laufrichtung. „radius“ rundet einen Zwischenknoten aus, sonst entsteht ein Knick. „weiter“ gilt bis zum nächsten Knoten: „rampe“ mit größter Lauflänge und Podest, „treppe“ mit Stufenzahl und Höhen an beiden Enden, sonst Belag.\n„schwelle“ ist die Höhe am Ziel: „anschluss“ nennt einen Anschluss aus „daten“, „eg“ die Höhe zum EG. Sie folgt dem Haus, das Längsprofil rechnet sich daraus neu. „borde“ in Metern, „anfang“ ist die Stufe von der Straße. „stufenlos“ prüft mit den Grenzwerten der Barrierefreiheit im Projekt. „grenzen“ nur setzen, wenn der Auftrag Werte nennt.\n„strecke_setzen“ ersetzt eine gleichnamige Strecke ganz, für einzelne Werte „knoten_aendern“ verwenden, Nummern ab 1. Ein Stellplatz liegt rechts seiner Kante a → b. Das Fahrzeug in „daten“ ist ein Beispiel, seine Maße nur nach Auftrag ändern.\nFehlen Breite, Lage oder Ziel, frage nach. Nenne keine Normwerte. Entwässerung, Sichtdreiecke, Tragfähigkeit und Genehmigung beurteilst du nicht.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Auftrag {
    #[serde(default)]
    vorgaenge: Vec<Wegvorgang>,
    #[serde(default)]
    pruefen: Vec<String>,
}
fn lesen(text: &str) -> R<Auftrag> {
    let a: Auftrag =
        serde_json::from_str(text).map_err(|e| format!("Auftrag zur Erschließung unlesbar: {e}"))?;
    if a.vorgaenge.is_empty() && a.pruefen.is_empty() {
        return Err("Mindestens einen Vorgang oder eine Prüfung angeben.".into());
    }
    if a.vorgaenge.len() > 40 {
        return Err("Höchstens 40 Schritte je Auftrag.".into());
    }
    Ok(a)
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let (ja, ganz) = (json!({"type": "boolean"}), json!({"type": "integer"}));
    let objekt = |noetig: &[&str], felder: Value| json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder});
    let punkt = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let weiter = json!({"anyOf": [
        variante("art", "belag", &[], json!({})),
        variante("art", "rampe", &["lauf", "podest"], json!({"lauf": zahl, "podest": zahl})),
        variante("art", "treppe", &["stufen"], json!({"stufen": ganz})),
    ]});
    let knoten = objekt(
        &["x", "y", "breite"],
        json!({"x": zahl, "y": zahl, "breite": zahl, "radius": zahl, "hoehe": zahl, "quer": zahl, "weiter": weiter}),
    );
    let schwelle = json!({"anyOf": [
        variante("an", "anschluss", &["name"], json!({"name": text})),
        variante("an", "eg", &["versatz"], json!({"versatz": zahl})),
    ]});
    let strecke = objekt(
        &["name", "nutzung", "knoten"],
        json!({"name": text, "nutzung": {"type": "string", "enum": ["fahrt", "gang"]},
            "knoten": {"type": "array", "items": knoten},
            "borde": objekt(&[], json!({"anfang": zahl, "links": zahl, "rechts": zahl})),
            "schwelle": schwelle, "oeffnung": zahl,
            "grenzen": objekt(&[], json!({"laengs": zahl, "quer": zahl, "breite": zahl})),
            "stufenlos": ja, "gelaende": ja}),
    );
    let stellplatz = objekt(
        &["name", "a", "b", "tiefe"],
        json!({"name": text, "a": punkt, "b": punkt, "tiefe": zahl, "gefaelle": zahl}),
    );
    let form = json!({"anyOf": [
        variante("art", "rechteck", &["breite", "tiefe"], json!({"breite": zahl, "tiefe": zahl})),
        variante("art", "kreis", &["durchmesser"], json!({"durchmesser": zahl})),
    ]});
    let flaeche = objekt(
        &["name", "mitte", "form"],
        json!({"name": text, "mitte": punkt, "winkel": zahl, "form": form, "hoechstens": zahl}),
    );
    let fahrzeug = objekt(
        &["name", "laenge", "breite", "radstand", "vorn", "radius"],
        json!({"name": text, "laenge": zahl, "breite": zahl, "radstand": zahl, "vorn": zahl, "radius": zahl}),
    );
    let ort = json!({"type": "array", "items": zahl, "minItems": 2, "maxItems": 2});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    let vorgaenge = json!({"type": "array", "items": {"anyOf": [
        v("strecke_setzen", &["strecke"], json!({"strecke": strecke})),
        v("knoten_aendern", &["strecke", "nummer"], json!({"strecke": text, "nummer": ganz, "ort": ort, "breite": zahl, "radius": zahl, "hoehe": zahl, "gleichmaessig": ja, "quer": zahl})),
        v("stellplatz_setzen", &["stellplatz"], json!({"stellplatz": stellplatz})),
        v("flaeche_setzen", &["flaeche"], json!({"flaeche": flaeche})),
        v("fahrzeug_setzen", &["fahrzeug"], json!({"fahrzeug": fahrzeug})),
        v("entfernen", &["name"], json!({"name": text})),
    ]}});
    let pruefen = json!({"type": "array", "items": text});
    json!({"anyOf": [
        objekt(&["vorgaenge"], json!({"vorgaenge": vorgaenge, "pruefen": pruefen})),
        objekt(&["pruefen"], json!({"pruefen": pruefen})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let (_, s) = studie(p)?;
    let t = &s.surface;
    let mut v = json!({
        "eg_hoehe": rund(s.site.datum),
        "felder_je_grenzpunkt": "Kennung, X, Y, Höhe",
        "grenze": liste(t.limits.iter().map(|&i| {
            let n = &t.points[i];
            json!([n.code, rund(n.p.x), rund(n.p.y), rund(n.z)])
        }), 900),
    });
    if let Some(h) = s.hang() {
        let zeilen = s.befunde()?.into_iter().zip(&h.anschluesse).map(|(b, a)| {
            let orte = a.punkte.iter().take(8).map(|&k| {
                let q = t.points[k].p;
                json!([rund(q.x), rund(q.y)])
            });
            json!([a.name, rund(b.hoehe), a.bauteil.map(rund), orte.collect::<Vec<_>>()])
        });
        v["felder_je_anschluss"] = json!("Name, Geländehöhe, Bauteil zum EG, Punkte");
        v["anschluesse"] = liste(zeilen, 1000);
    }
    let Some(w) = s.verkehr() else {
        v["fahrzeug"] = json!(Fahrzeug::default());
        return Ok(v);
    };
    v["fahrzeug"] = json!(w.fahrzeug);
    v["strecken"] = liste(w.strecken.iter().map(|q| json!(q)), 1700);
    let platz = w.stellplaetze.iter().map(|q| json!(q));
    v["flaechen"] = liste(platz.chain(w.flaechen.iter().map(|q| json!(q))), 600);
    Ok(v)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    frei(p)?;
    let a = lesen(text)?;
    let (forms, s) = studie(p)?;
    let umfeld = Umfeld::aus(&p.doc, &p.book);
    let mut v = Vorschau::default();
    let mut namen = a.pruefen.clone();
    let mut stand = None;
    if a.vorgaenge.is_empty() {
        v.auskunft = true;
    } else {
        let (_, neu, texte) = s.wege_aendern(&p.book.site, &forms, &a.vorgaenge)?;
        v.betroffen.push("Geplantes Gelände".into());
        for (i, t) in texte.into_iter().enumerate() {
            v.aenderungen
                .push(zeile(format!("Schritt {}", i + 1), None, Some(t)));
        }
        let (x, y) = (s.site.masses()?, neu.site.masses()?);
        let m3 = |x: f64| Some(format!("{} m³", meter(x)));
        for (name, x, y) in [
            ("Abtrag gegen Bestand", x.cut, y.cut),
            ("Auftrag gegen Bestand", x.fill, y.fill),
        ] {
            if (x - y).abs() >= 0.005 {
                v.aenderungen.push(zeile(name, m3(x), m3(y)));
            }
        }
        // Ohne eigene Auswahl alles prüfen, was es danach gibt.
        if namen.is_empty() {
            let w = neu.verkehr().into_iter();
            namen = w.flat_map(Verkehr::namen).map(str::to_owned).collect();
        }
        v.unsicher.push(
            "Vorentwurf. Entwässerung, Sichtverhältnisse und Genehmigung sind nicht geprüft."
                .into(),
        );
        stand = Some(neu);
    }
    let neu = stand.as_ref().unwrap_or(&s);
    let (wege, flaechen) = (neu.wege_pruefen(&umfeld), neu.flaechen_pruefen(&umfeld));
    let vorher = s.wege_pruefen(&umfeld);
    for n in &namen {
        let n = n.trim();
        let punkte: &[Punkt] = if let Some(b) = wege.iter().find(|b| b.name == n) {
            let alt = vorher.iter().find(|b| b.name == n && !v.auskunft);
            let alt = alt.map(|b| b.text());
            v.aenderungen.push(zeile(n, alt, Some(b.text())));
            v.aenderungen.push(zeile(
                format!("{n} · Höhen"),
                None,
                Some(format!("{} → {} m", meter(b.von), meter(b.nach))),
            ));
            &b.punkte
        } else if let Some(f) = flaechen.iter().find(|f| f.name == n) {
            let text = format!("Gefälle bis {} %", meter(f.gefaelle));
            v.aenderungen.push(zeile(n, None, Some(text)));
            &f.punkte
        } else {
            return Err(format!("„{n}“ gibt es unter den Verkehrsflächen nicht."));
        };
        if v.auskunft {
            v.betroffen.push(n.to_owned());
        }
        for q in punkte {
            let wo = q
                .s
                .map_or(String::new(), |s| format!(" bei {} m", meter(s)));
            if q.urteil == Urteil::Gut {
                v.aenderungen
                    .push(zeile(format!("{n}{wo}"), None, Some(q.text.clone())));
            } else {
                v.unsicher.push(format!("{n}{wo}: {}.", q.text));
            }
        }
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    frei(p)?;
    let a = lesen(text)?;
    if a.vorgaenge.is_empty() {
        return Err("Die Prüfung ändert nichts. Es gibt nichts zu übernehmen.".into());
    }
    let (forms, s) = studie(p)?;
    let (_, neu, texte) = s.wege_aendern(&p.book.site, &forms, &a.vorgaenge)?;
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: neu.site,
    }
    .apply(p)?;
    Ok(texte.join(" · "))
}
