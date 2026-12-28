//! LAND-09 · Freianlagen im Verzeichnis der Fachaufträge.
//!
//! Der Agent führt dieselben [`Gartenvorgang`]-Schritte aus wie das Werkzeug
//! „Freianlagen“. Flächen, Mauern und Ausstattung stehen in einem Auftrag,
//! Bäume in einem zweiten. So bleibt die Anfrage klein. „pruefen“ allein ist
//! eine Auskunft.
use super::{
    super::fachauftrag::{frei, studie},
    bilanz::{aenderungen, Bilanz},
    konflikt::Stufe,
    vorgang::Gartenvorgang,
    *,
};
use crate::agent::fachauftraege::{
    liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau,
};
use netz::meter;
use serde_json::{json, Value};

pub(crate) static FREIANLAGEN: Fachauftrag = Fachauftrag {
    name: "freianlagen",
    titel: "Freianlagen",
    beschreibung: "Terrassen, Beläge, Pflanzflächen, Rasen, Mauern, Zäune, Tore, Leuchten und Ausstattung anlegen oder verschieben. Flächen, Schichten, Versiegelung und Konflikte mit Bäumen prüfen.",
    anleitung: "Fachauftrag Freianlagen. Längen in Metern, X nach rechts, Y nach unten, Norden ist −Y. „vorgaenge“ enthält die Schritte der Reihe nach, „pruefen“ Namen von Teilen. Nur „pruefen“ gibt Auskunft, ohne etwas zu ändern.\nTeile haben eindeutige Namen. Ein gleichnamiges Teil wird ganz ersetzt, dann alle bisherigen Angaben aus „daten“ mitgeben. Zum Verschieben „verschieben“ mit dx und dy verwenden.\nFlächen nennen ihren Umriss im „ring“ ohne Schlusspunkt. „schichten“ zählen von oben nach unten ab der fertigen Oberfläche. Überdecken sich Flächen, zählt jede Stelle nur einmal: Terrasse vor Belag, Pflanzfläche und Rasen. Ein Rasen darf deshalb durchlaufen. Wege und Stellplätze stehen in „wege“, sie erhalten mit „belag_setzen“ nur Aufbau und Versiegelung. „pflanzen“ mit fester Zahl „stueck“ oder „dichte“ in Stück je m².\n„punkte“ einer Mauer oder eines Zauns liegen in der Achse, die Höhe zählt ab dem Gelände. Ein Tor beginnt „ab“ Metern vom ersten Punkt.\n„versiegelung“ in Prozent und „dichte“ nur mit Wert und Quelle aus dem Auftrag. Fehlen Maß, Baustoff oder Quelle, lass die Angabe weg oder frage nach. Nenne keine Normwerte. Tragfähigkeit, Entwässerung, Lichtplanung und Genehmigung beurteilst du nicht.",
    schema: schema_freianlagen,
    auszug: auszug_freianlagen,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};
pub(crate) static BAEUME: Fachauftrag = Fachauftrag {
    name: "baeume",
    titel: "Bäume im Garten",
    beschreibung: "Bäume aus der Umgebung übernehmen, pflanzen, verschieben und mit Krone, Wurzelbereich und Schutzabstand führen. Konflikte mit Bauteilen prüfen.",
    anleitung: "Fachauftrag Bäume. Längen in Metern, X nach rechts, Y nach unten, Norden ist −Y. „vorgaenge“ enthält die Schritte der Reihe nach, „pruefen“ Namen von Bäumen. Nur „pruefen“ gibt Auskunft, ohne etwas zu ändern.\nBäume der Umgebung stehen in „umgebung“. „baum_uebernehmen“ führt einen davon als Bestand, mit Ebene und Nummer aus „daten“. Lege ihn nie zusätzlich mit „baum_setzen“ an, sonst zählt er doppelt.\n„baum_setzen“ ersetzt einen gleichnamigen Baum ganz, dann alle bisherigen Angaben aus „daten“ mitgeben. „ort“ ist die Mitte des Stamms, „krone“ der Durchmesser, „wurzel“ der Radius des Wurzelbereichs, „schutz“ der kleinste Abstand von Bauteilen zur Stammmitte. Diese drei Werte nur mit Quelle aus dem Auftrag eintragen, sonst weglassen. Bestehende Bäume lassen sich nicht verschieben. Soll ein Baum weg, setze den Zustand auf „entfall“.\nNenne keine Normwerte. Zustand, Verkehrssicherheit und Genehmigung einer Fällung beurteilst du nicht.",
    schema: schema_baeume,
    auszug: auszug_baeume,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Auftrag {
    #[serde(default)]
    vorgaenge: Vec<Gartenvorgang>,
    #[serde(default)]
    pruefen: Vec<String>,
}
fn lesen(text: &str) -> R<Auftrag> {
    let a: Auftrag =
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Garten unlesbar: {e}"))?;
    if a.vorgaenge.is_empty() && a.pruefen.is_empty() {
        return Err("Mindestens einen Vorgang oder eine Prüfung angeben.".into());
    }
    if a.vorgaenge.len() > 40 {
        return Err("Höchstens 40 Schritte je Auftrag.".into());
    }
    Ok(a)
}

fn objekt(noetig: &[&str], felder: Value) -> Value {
    json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
}
fn text() -> Value {
    json!({"type": "string"})
}
fn zahl() -> Value {
    json!({"type": "number"})
}
fn feld(v: Value) -> Value {
    json!({"type": "array", "items": v})
}
fn angabe_schema() -> Value {
    objekt(&["wert", "quelle"], json!({"wert": zahl(), "quelle": text()}))
}
fn ort() -> Value {
    objekt(&["x", "y"], json!({"x": zahl(), "y": zahl()}))
}
fn zustand() -> Value {
    json!({"type": "string", "enum": ["bestand", "planung", "entfall"]})
}
fn schritt(wert: &str, noetig: &[&str], felder: Value) -> Value {
    variante("vorgang", wert, noetig, felder)
}
/// Rahmen mit den Schritten, die für alle Teile gelten.
fn schema(mut eigene: Vec<Value>) -> Value {
    eigene.extend([
        schritt(
            "verschieben",
            &["name", "dx", "dy"],
            json!({"name": text(), "dx": zahl(), "dy": zahl()}),
        ),
        schritt(
            "umbenennen",
            &["name", "neu"],
            json!({"name": text(), "neu": text()}),
        ),
        schritt(
            "zustand_setzen",
            &["name", "zustand"],
            json!({"name": text(), "zustand": zustand()}),
        ),
        schritt("entfernen", &["name"], json!({"name": text()})),
    ]);
    let vorgaenge = feld(json!({"anyOf": eigene}));
    json!({"anyOf": [
        objekt(&["vorgaenge"], json!({"vorgaenge": vorgaenge})),
        objekt(&["pruefen"], json!({"pruefen": feld(text())})),
    ]})
}
fn schema_freianlagen() -> Value {
    let schichten = || {
        feld(objekt(
            &["baustoff", "dicke"],
            json!({"baustoff": text(), "dicke": zahl()}),
        ))
    };
    let pflanze = objekt(
        &["art"],
        json!({"art": text(), "groesse": text(), "stueck": {"type": "integer"}, "dichte": angabe_schema()}),
    );
    let flaeche = objekt(
        &["name", "art", "ring"],
        json!({"name": text(),
            "art": {"type": "string", "enum": ["terrasse", "belag", "pflanzflaeche", "rasen"]},
            "zustand": zustand(), "ring": feld(ort()), "schichten": schichten(),
            "versiegelung": angabe_schema(), "pflege": text(), "pflanzen": feld(pflanze)}),
    );
    let belag = objekt(
        &["weg"],
        json!({"weg": text(), "zustand": zustand(), "schichten": schichten(), "versiegelung": angabe_schema()}),
    );
    let tor = objekt(
        &["ab", "breite", "hoehe", "baustoff"],
        json!({"ab": zahl(), "breite": zahl(), "hoehe": zahl(), "baustoff": text()}),
    );
    let linie = objekt(
        &["name", "art", "punkte", "hoehe", "dicke", "baustoff"],
        json!({"name": text(), "art": {"type": "string", "enum": ["mauer", "zaun"]},
            "zustand": zustand(), "punkte": feld(ort()), "hoehe": zahl(), "dicke": zahl(),
            "baustoff": text(), "versiegelung": angabe_schema(), "tore": feld(tor)}),
    );
    let ding = objekt(
        &["name", "art", "ort", "breite", "tiefe", "hoehe", "baustoff"],
        json!({"name": text(), "art": {"type": "string", "enum": ["leuchte", "ausstattung"]},
            "zustand": zustand(), "ort": ort(), "winkel": zahl(), "breite": zahl(),
            "tiefe": zahl(), "hoehe": zahl(), "baustoff": text()}),
    );
    schema(vec![
        schritt("flaeche_setzen", &["flaeche"], json!({"flaeche": flaeche})),
        schritt("belag_setzen", &["belag"], json!({"belag": belag})),
        schritt("linie_setzen", &["linie"], json!({"linie": linie})),
        schritt("ding_setzen", &["ding"], json!({"ding": ding})),
    ])
}
fn schema_baeume() -> Value {
    let baum = objekt(
        &["name", "art", "ort"],
        json!({"name": text(), "art": text(), "groesse": text(), "zustand": zustand(),
            "ort": ort(), "hoehe": zahl(), "krone": angabe_schema(),
            "wurzel": angabe_schema(), "schutz": angabe_schema()}),
    );
    schema(vec![
        schritt("baum_setzen", &["baum"], json!({"baum": baum})),
        schritt(
            "baum_uebernehmen",
            &["ebene", "nummer", "name", "art"],
            json!({"ebene": text(), "nummer": {"type": "integer"}, "name": text(), "art": text()}),
        ),
    ])
}

/// Teil ohne Kennungen, so wie der Agent es wieder angeben darf.
fn ohne_kennung<T: Serialize>(t: &T) -> Value {
    fn weg(v: &mut Value) {
        match v {
            Value::Object(o) => {
                o.remove("id");
                o.remove("umgebung");
                o.values_mut().for_each(weg);
            }
            Value::Array(a) => a.iter_mut().for_each(weg),
            _ => {}
        }
    }
    let mut v = json!(t);
    weg(&mut v);
    v
}
fn ecken(ring: &[Pt]) -> Value {
    json!(ring
        .iter()
        .map(|q| [rund(q.x), rund(q.y)])
        .collect::<Vec<_>>())
}
/// Grenze und Gebäude, für beide Aufträge gleich.
fn umfeld(p: &Plan) -> R<(Study, Garten, Value)> {
    let (_, s) = studie(p)?;
    let g = s.garten().cloned().unwrap_or_default();
    let v = json!({
        "grenze": liste(s.surface.plot().iter().map(|q| json!([rund(q.x), rund(q.y)])), 450),
        "gebaeude": liste(bilanz::gebaeude(&p.book).iter().map(|r| ecken(r)), 350),
    });
    Ok((s, g, v))
}
fn auszug_freianlagen(p: &Plan) -> R<Value> {
    let (s, g, mut v) = umfeld(p)?;
    if let Some(w) = s.verkehr() {
        let strecken = w.strecken.iter().map(|q| json!(q.name));
        let platz = w.stellplaetze.iter().map(|q| json!(q.name));
        v["wege"] = liste(strecken.chain(platz), 250);
    }
    v["flaechen"] = liste(g.flaechen.iter().map(ohne_kennung), 1400);
    v["belaege"] = liste(g.belaege.iter().map(ohne_kennung), 350);
    v["linien"] = liste(g.linien.iter().map(ohne_kennung), 650);
    v["dinge"] = liste(g.dinge.iter().map(ohne_kennung), 400);
    let baeume = g.baeume.iter().map(|b| {
        let schutz = b.schutz.as_ref().map(|a| a.wert);
        json!([b.name, rund(b.ort.x), rund(b.ort.y), schutz])
    });
    v["felder_je_baum"] = json!("Name, X, Y, Schutzabstand");
    v["baeume"] = liste(baeume, 250);
    Ok(v)
}
fn auszug_baeume(p: &Plan) -> R<Value> {
    let (s, g, mut v) = umfeld(p)?;
    v["baeume"] = liste(g.baeume.iter().map(ohne_kennung), 1600);
    let umgebung = s.umgebungsbaeume().into_iter().map(|b| {
        json!([b.ebene, b.nummer, b.objekt, rund(b.ort.x), rund(b.ort.y), b.hoehe.map(rund)])
    });
    v["felder_je_umgebungsbaum"] = json!("Ebene, Nummer, Name, X, Y, Höhe");
    v["umgebung"] = liste(umgebung, 700);
    let teile = g.flaechen.iter().map(|f| json!([f.name, ecken(&f.ring)]));
    let teile = teile.chain(g.linien.iter().map(|l| json!([l.name, ecken(&l.punkte)])));
    v["bauteile"] = liste(teile, 800);
    Ok(v)
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    frei(p)?;
    let a = lesen(text)?;
    let (forms, s) = studie(p)?;
    let haus = bilanz::gebaeude(&p.book);
    let vorher = s.garten_bilanz(&haus);
    let mut v = Vorschau::default();
    if a.vorgaenge.is_empty() {
        v.auskunft = true;
        let meldungen = s.garten_pruefen(&vorher);
        for n in a.pruefen.iter().map(|n| n.trim()) {
            if !s.garten().is_some_and(|g| g.namen().any(|m| m == n)) {
                return Err(format!("„{n}“ gibt es im Garten nicht."));
            }
            v.betroffen.push(n.to_owned());
            if let Some(f) = vorher.feld(n) {
                let text = format!("{} m²", meter(f.m2));
                v.aenderungen
                    .push(zeile(format!("{n} · wirksame Fläche"), None, Some(text)));
            }
            let mut gut = true;
            for m in meldungen.iter().filter(|m| m.betrifft(n)) {
                gut = false;
                v.unsicher.push(format!("{} {}", m.text, m.hilfe));
            }
            if gut {
                v.aenderungen
                    .push(zeile(n, None, Some("ohne Meldung".into())));
            }
        }
        v.unsicher.dedup();
        return Ok(v);
    }
    let (_, neu, texte) = s.garten_aendern(&p.book.site, &forms, &a.vorgaenge)?;
    let nachher = neu.garten_bilanz(&haus);
    v.betroffen.push("Freianlagen".into());
    for (i, t) in texte.into_iter().enumerate() {
        v.aenderungen
            .push(zeile(format!("Schritt {}", i + 1), None, Some(t)));
    }
    let leer = Garten::default();
    let stand = |s: &Study, b: &Bilanz| b.beschreiben(s.garten().unwrap_or(&leer));
    for (titel, x, y) in aenderungen(stand(&s, &vorher), stand(&neu, &nachher)) {
        v.aenderungen.push(zeile(titel, x, y));
    }
    for m in neu.garten_pruefen(&nachher) {
        if m.stufe != Stufe::Hinweis {
            v.unsicher.push(format!("{} {}", m.text, m.hilfe));
        }
    }
    v.unsicher
        .push("Vorentwurf. Entwässerung, Standsicherheit und Genehmigung sind nicht geprüft.".into());
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    frei(p)?;
    let a = lesen(text)?;
    if a.vorgaenge.is_empty() {
        return Err("Die Prüfung ändert nichts. Es gibt nichts zu übernehmen.".into());
    }
    let (forms, s) = studie(p)?;
    let (_, neu, texte) = s.garten_aendern(&p.book.site, &forms, &a.vorgaenge)?;
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: neu.site,
    }
    .apply(p)?;
    Ok(texte.join(" · "))
}
