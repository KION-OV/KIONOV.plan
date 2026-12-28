//! BIM-27 · Raumbuch im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! [`Auftrag`] selbst, den auch das Raumbuchfenster sendet.
use super::auftrag::Auftrag;
use super::{levels, places, Info, Place, Status};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::detail::Book;
use serde_json::{json, Value};

type R<T> = Result<T, String>;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "raumbuch",
    titel: "Raumnamen und Nutzung",
    beschreibung: "Nummer, Name, Nutzung, Bodenbelag, Sollfläche und Höhenbezug von Räumen eintragen, auch für mehrere Räume in einem Schritt. Stempel ohne Raum lassen sich neu zuordnen oder ablegen.",
    anleitung: "Fachauftrag Raumbuch. „benennen“ trägt Angaben zu einem oder mehreren Räumen ein, jeder Raum steht genau einmal in „raeume“. „geschoss“ zählt von unten ab 0. „raum“ nennt entweder „nummer“ aus „daten“ oder „punkt“ mit x und y in Metern, y zeigt nach unten. Nenne nur Angaben, die sich ändern sollen. Eine Raumnummer hat höchstens 16 Zeichen und kommt je Geschoss einmal vor. Name und Bodenbelag haben höchstens 48 Zeichen, die Nutzung 40. „sollflaeche“ in m², 0 ohne Vorgabe. „hoehenbezug“ in Metern ab Fertigfußboden. Unter „offen“ stehen Stempel, deren Raum sich geändert hat: Mit „bisher“ und ihrem Schlüssel gehen die Angaben an einen Raum über, „ablegen“ behält sie ohne Raum. Sollflächen und neue Nummern nur aus dem Auftrag übernehmen. Keine Aussage zu Vorschriften oder Freigaben.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let punkt = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let raum = json!({"anyOf": [
        objekt(&["nummer"], json!({"nummer": text})),
        objekt(&["punkt"], json!({"punkt": punkt})),
    ]});
    let angabe = objekt(
        &["geschoss", "raum"],
        json!({"geschoss": {"type": "integer"}, "raum": raum, "bisher": text, "nummer": text, "name": text,
            "nutzung": text, "sollflaeche": zahl, "hoehenbezug": zahl, "bodenbelag": text}),
    );
    json!({"anyOf": [
        variante("auftrag", "benennen", &["raeume"], json!({"raeume": {"type": "array", "items": angabe}})),
        variante("auftrag", "ablegen", &["schluessel"], json!({"schluessel": text})),
    ]})
}

/// Räume mit ihren Angaben, zuerst die des aktiven Geschosses.
fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let mut raeume = places(&p.doc, b);
    if raeume.is_empty() {
        return Err("Im Projekt gibt es noch keinen geschlossenen Raum.".into());
    }
    raeume.sort_by_key(|r| (r.ix != b.index(), r.ix));
    let eintrag = |r: &Place| {
        let i = &r.stamp.info;
        json!({"geschoss": r.ix, "nummer": i.number, "name": i.name, "nutzung": i.usage,
            "flaeche": rund(r.room.flaeche), "mitte": [rund(r.room.mitte.x), rund(r.room.mitte.y)]})
    };
    let ebenen = (0..levels(b)).map(|i| json!({"nr": i, "name": b.level_name(i).to_string()}));
    let offen = b.rooms.records.iter().filter(|r| r.state == Status::Review);
    Ok(json!({
        "ebenen": liste(ebenen, 500),
        "raeume": liste(raeume.iter().map(eintrag), 2300),
        "offen": liste(offen.map(|r| json!({"schluessel": r.key, "raum": r.info.label()})), 600),
    }))
}

/// Angaben eines Raums als Zeilen der Vorschau.
fn werte(i: &Info) -> [(&'static str, String); 6] {
    let zahl = |v: f64, einheit: &str| {
        if v == 0. {
            String::new()
        } else {
            format!("{v:.2} {einheit}").replace('.', ",")
        }
    };
    [
        ("Nummer", i.number.clone()),
        ("Name", i.name.clone()),
        ("Nutzung", i.usage.clone()),
        ("Bodenbelag", i.finish.clone()),
        ("Sollfläche", zahl(i.target, "m²")),
        ("Höhenbezug", zahl(i.offset, "m")),
    ]
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let b: &Book = &p.book;
    let (neu, _) = Auftrag::aus_json(text)?.anwenden(&p.doc, b)?;
    let mut v = Vorschau::default();
    for r in &neu.records {
        let alt = b.rooms.records.iter().find(|a| a.key == r.key);
        if alt == Some(r) {
            continue;
        }
        let titel = format!("{} · {}", b.level_name(r.ix), r.info.label());
        v.betroffen.push(titel.clone());
        if alt.is_some_and(|a| a.state != r.state) {
            let nach = if r.state == Status::Linked { "dem Raum zugeordnet" } else { "abgelegt" };
            let vor = Some("ohne Raum".to_owned());
            v.aenderungen.push(zeile(format!("{titel} · Stempel"), vor, Some(nach.to_owned())));
        }
        let vorher = alt.map(|a| werte(&a.info));
        for (n, (feld, wert)) in werte(&r.info).into_iter().enumerate() {
            let war = vorher.as_ref().map(|w| w[n].1.clone()).unwrap_or_default();
            if war != wert {
                let da = |t: String| (!t.is_empty()).then_some(t);
                v.aenderungen.push(zeile(format!("{titel} · {feld}"), da(war), da(wert)));
            }
        }
    }
    if v.aenderungen.is_empty() {
        return Err("Diese Angaben stehen schon im Raumbuch.".into());
    }
    Ok(v)
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
