//! Türen und Tore im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! Auftrag der Öffnung selbst, den auch Werkzeug und Eigenschaften senden.
use super::liste::zeilen;
use super::pruefung::pruefe;
use super::{Angabenart, R};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Kind;
use crate::oeffnung::{bauarten, Auftrag};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "tuer",
    titel: "Türen und Tore",
    beschreibung: "Eine Tür, ein Garagentor oder eine Glastür setzen, Bauart, Maße und Anschlag ändern oder Beschlag, Schließung, Schutz und Antrieb mit Quelle eintragen. Die Vorschau meldet, wenn der Platz für ein Tor oder eine in der Wand laufende Schiebetür nicht reicht.",
    anleitung: "Fachauftrag Türen und Tore für das aktive Geschoss. Alle Maße in Metern. „setzen“ braucht „wand“ aus „waende“, „mitte“ als Abstand der Türmitte vom Wandanfang „von“ und „bauart“ aus „bauarten“. Ohne Maße gelten die der Bauart, nenne das unter „unsicherheiten“. „bauart“, „masse“, „anschlag“, „angabe“ und „raumbedarf“ ändern die Tür mit der Nummer „id“ aus „tueren“. „bezug“ ist rohbau, stock oder licht. „angabe“ setzt eine Angabe „art“ mit „wert“ und „quelle“. Beide müssen im Auftrag stehen, sonst frage nach. Trage nie übliche Werte zu Feuer-, Rauch- oder Schallschutz aus dem Gedächtnis ein. „raumbedarf“ nennt den Platz des Tors aus den Unterlagen des Herstellers: „sturz“ über der Öffnung, „seite“ je Seite, „tiefe“ als Zuschlag zur Torhöhe, dazu „quelle“. Genau ein Vorgang je Antwort. Keine Aussage zu Zulassung, Brandschutznachweis oder Freigabe.",
    schema,
    auszug,
    vorschau,
    ausfuehren: |p, text| lesen(text)?.ausfuehren(p),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

/// Fensteraufgaben und Löschen gehören nicht zu diesem Fachauftrag.
fn lesen(text: &str) -> R<Auftrag> {
    let a = Auftrag::aus_json(text)?;
    match &a {
        Auftrag::Setzen { bauart, .. } | Auftrag::Bauart { bauart, .. }
            if !bauarten(Kind::Door).iter().any(|v| v.id == bauart) =>
        {
            Err(format!("„{bauart}“ ist keine Bauart für Türen und Tore."))
        }
        Auftrag::Setzen { .. }
        | Auftrag::Bauart { .. }
        | Auftrag::Masse { .. }
        | Auftrag::Anschlag { .. }
        | Auftrag::Angabe { .. }
        | Auftrag::Raumbedarf { .. } => Ok(a),
        _ => Err("Dieser Vorgang gehört nicht zum Fachauftrag Türen und Tore.".into()),
    }
}

fn schema() -> Value {
    let (zahl, nr, text) = (json!({"type": "number"}), json!({"type": "integer"}), json!({"type": "string"}));
    let band = json!({"type": "string", "enum": ["links", "rechts"]});
    let richtung = json!({"type": "string", "enum": ["innen", "aussen"]});
    let arten: Vec<Value> = Angabenart::ALLE.iter().map(|a| json!(a)).collect();
    let objekt = |felder: Value| {
        let noetig: Vec<&String> = felder.as_object().map(|o| o.keys().collect()).unwrap_or_default();
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let angabe = objekt(json!({"wert": text, "quelle": text}));
    let bedarf = objekt(json!({"sturz": zahl, "seite": zahl, "tiefe": zahl, "quelle": text}));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("auftrag", wert, noetig, felder);
    json!({"anyOf": [
        v("setzen", &["wand", "mitte", "bauart"], json!({"wand": nr, "mitte": zahl, "bauart": text,
            "breite": zahl, "hoehe": zahl, "band": band, "richtung": richtung})),
        v("bauart", &["id", "bauart"], json!({"id": nr, "bauart": text})),
        v("masse", &["id"], json!({"id": nr, "breite": zahl, "hoehe": zahl,
            "bezug": {"type": "string", "enum": ["rohbau", "stock", "licht"]}})),
        v("anschlag", &["id"], json!({"id": nr, "band": band, "richtung": richtung})),
        v("angabe", &["id", "art", "angabe"], json!({"id": nr, "art": {"type": "string", "enum": arten}, "angabe": angabe})),
        v("raumbedarf", &["id", "raumbedarf"], json!({"id": nr, "raumbedarf": bedarf})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let d = &p.doc;
    let waende: Vec<Value> = d
        .items
        .iter()
        .filter(|w| w.kind == Kind::Wall)
        .map(|w| {
            json!({"nr": w.id, "von": [rund(w.a.x), rund(w.a.y)], "bis": [rund(w.b.x), rund(w.b.y)],
                "laenge": rund(w.a.dist(w.b)), "dicke": rund(w.thick), "hoehe": rund(w.height)})
        })
        .collect();
    if waende.is_empty() {
        return Err("Im aktiven Geschoss gibt es noch keine Wand.".into());
    }
    let ix = p.book.index();
    let tueren = zeilen(&p.doc, &p.book).into_iter().filter(|z| z.ebene == ix && z.kind == Kind::Door).map(|z| {
        let angaben: Vec<Value> = z.angaben.iter().map(|a| json!([a.0, a.1])).collect();
        json!({"id": z.id, "wand": z.wand, "bauart": z.bauart, "rohbau": z.rohbau.map(rund),
            "anschlag": z.anschlag, "angaben": angaben, "hinweise": z.hinweise})
    });
    let arten = bauarten(Kind::Door).into_iter().map(|v| json!({"bauart": v.id, "name": v.titel, "masse": v.masse}));
    Ok(json!({
        "geschoss": p.book.level_name(ix),
        "waende": liste(waende, 1500),
        "tueren": liste(tueren, 1600),
        "bauarten": liste(arten, 1200),
    }))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = lesen(text)?;
    let (d, oeffnungen, id, was) = a.anwenden(&p.doc, &p.book.oeffnungen, p.linked)?;
    let id = id.ok_or("Der Auftrag nennt keine Tür.")?;
    let mut book: Book = p.book.clone();
    book.oeffnungen = oeffnungen;
    // Die Prüfung liest das aktive Geschoss aus der neuen Zeichnung.
    let befund = pruefe(&d, &book, id);
    let neu = zeilen(&d, &book).into_iter().find(|z| z.id == id);
    let alt = zeilen(&p.doc, &p.book).into_iter().find(|z| z.id == id);
    if neu.as_ref().is_some_and(|z| z.kind != Kind::Door) {
        return Err("Die Nummer gehört zu einem Fenster.".into());
    }
    let kurz = |z: super::liste::Zeile| {
        format!("{} · {} × {} m · {}", z.bauart, crate::oeffnung::komma(z.rohbau[0], 3), crate::oeffnung::komma(z.rohbau[1], 3), z.anschlag)
    };
    let mut v = Vorschau { betroffen: vec![format!("Tür {id}")], ..Vorschau::default() };
    v.aenderungen.push(match &a {
        Auftrag::Angabe { .. } | Auftrag::Raumbedarf { .. } => zeile(was, None, None),
        _ => zeile(format!("Tür {id}"), alt.map(kurz), neu.map(kurz)),
    });
    if matches!(&a, Auftrag::Setzen { breite, hoehe, .. } if breite.is_none() || hoehe.is_none()) {
        v.unsicher.push("Nicht genannte Maße kommen aus der Bauart.".into());
    }
    if let Some(b) = befund {
        v.unsicher.extend(b.hinweise);
        v.unsicher.extend(b.offen);
    }
    Ok(v)
}
