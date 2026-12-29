//! BIM-41 · Innenausbau im Verzeichnis der Fachaufträge. Der Fachteil ist der
//! Auftrag, den auch das Fenster „Innenausbau“ sendet.
use super::ansicht::{komma, raumname};
use super::geometrie::{self, inhalt, Lage};
use super::{typen, Art, Auftrag, Ort, R};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Doc;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "innenausbau",
    titel: "Innenausbau",
    beschreibung: "Fußbodenaufbau, Doppel- oder Hohlboden, Wandbekleidung, Wandfliesen, abgehängte Decke oder Sockelleiste je Raum anlegen und ändern: Typ, Aufbauhöhe, Unterkante der Decke, Fliesenhöhe, Felder und Revisionsöffnungen. Dazu die Verlegung des Fußbodens für den Bodenplan. Die Vorschau nennt Flächen, Längen und die lichte Raumhöhe.",
    anleitung: "Fachauftrag Innenausbau für das aktive Geschoss. Alle Maße in Metern. „anlegen“ braucht „ebene“ und „ort“ mit „raum“ und dem „punkt“ eines Raums aus „raeume“, dazu „typ“ aus „typen“. Je Raum und Stelle ist nur ein Bauteil jeder Art möglich, ein vorhandenes ändert „typ“. „hoehe“ bedeutet beim Boden die gesamte Aufbauhöhe ab Rohdecke, bei der Decke die Unterkante über dem Fertigfußboden des Geschosses, bei der Wandbekleidung die Höhe über dem Fußboden und beim Sockel die Höhe der Leiste. „feld“ ist das Feldmaß von Rasterdecke oder Doppelboden. „revision“ ersetzt alle Revisionsöffnungen des Bauteils, übernimm vorhandene aus „bauteile“. „verlegen“ setzt alle Angaben zur Verlegung eines Fußbodens neu. Übernimm vorhandene aus „bauteile“ und schreibe null, was niemand genannt hat: „richtung“ in Grad (0 waagerecht, 90 senkrecht im Plan), „muster“, „format“ als Länge und Breite, „fugen“ als Strecken, „ablaeufe“ mit Punkt und „gefaelle“ in Prozent auf dem längsten Weg zum Ablauf. Erfinde weder Fugen noch Gefälle. „waende“ beschränkt Bekleidung oder Sockel auf diese Wände, leer bedeutet alle. Die Typen sind Beispielaufbauten, nenne das unter „unsicherheiten“. Fehlt eine Höhe oder ist der Raum nicht eindeutig, frage nach. Genau ein Vorgang je Antwort. Keine Aussage zu Brand-, Schall- oder Trittschallschutz oder Zulassung.",
    schema,
    auszug,
    vorschau,
    ausfuehren: |p, text| lesen(p, text)?.ausfuehren(p),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

/// Der Agent ändert nur das Geschoss, dessen Auszug er kennt.
fn lesen(p: &Plan, text: &str) -> R<Auftrag> {
    let a = Auftrag::aus_json(text)?;
    let ebene = match &a {
        Auftrag::Anlegen { ebene, .. } => Some(*ebene),
        _ => p.book.ausbau.get(nummer(&a).unwrap_or(0)).map(|a| a.ebene),
    };
    match ebene {
        Some(e) if e != p.book.index() => Err("Das Bauteil liegt nicht im aktiven Geschoss.".into()),
        _ => Ok(a),
    }
}

fn nummer(a: &Auftrag) -> Option<u32> {
    match a {
        Auftrag::Anlegen { .. } => None,
        Auftrag::Typ { ausbau, .. }
        | Auftrag::Ort { ausbau, .. }
        | Auftrag::Waende { ausbau, .. }
        | Auftrag::Hoehe { ausbau, .. }
        | Auftrag::Feld { ausbau, .. }
        | Auftrag::Revision { ausbau, .. }
        | Auftrag::Verlegen { ausbau, .. }
        | Auftrag::Entfernen { ausbau } => Some(*ausbau),
    }
}

fn schema() -> Value {
    let (zahl, nr, text) = (json!({"type": "number"}), json!({"type": "integer"}), json!({"type": "string"}));
    let objekt = |felder: Value| {
        let noetig: Vec<&String> = felder.as_object().map(|o| o.keys().collect()).unwrap_or_default();
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let paar = json!({"type": "array", "items": zahl, "minItems": 2, "maxItems": 2});
    let punkt = objekt(json!({"x": zahl, "y": zahl}));
    let raum = objekt(json!({"raum": objekt(json!({"punkt": punkt}))}));
    let waende = json!({"type": "array", "items": nr});
    let luke = objekt(json!({"punkt": punkt, "mass": paar}));
    let oder_null = |v: &Value| json!({"anyOf": [v, {"type": "null"}]});
    // PLN-17
    let wahl = |werte: Vec<Value>| json!({"type": "string", "enum": werte});
    let muster = wahl(super::verlegung::Muster::ALLE.iter().map(|m| json!(m)).collect());
    let fugenart = wahl(super::verlegung::Fugenart::ALLE.iter().map(|m| json!(m)).collect());
    let fuge = objekt(json!({"von": punkt, "bis": punkt, "art": fugenart}));
    let ablauf = objekt(json!({"punkt": punkt, "name": text, "nennweite": oder_null(&nr)}));
    let verlegung = objekt(json!({
        "richtung": oder_null(&zahl), "muster": oder_null(&muster), "format": oder_null(&paar), "gefaelle": oder_null(&zahl),
        "fugen": {"type": "array", "items": fuge}, "ablaeufe": {"type": "array", "items": ablauf},
    }));
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("auftrag", wert, noetig, felder);
    json!({"anyOf": [
        v("anlegen", &["ebene", "typ", "ort"], json!({"ebene": nr, "typ": text, "ort": raum, "waende": waende})),
        v("typ", &["ausbau", "typ"], json!({"ausbau": nr, "typ": text})),
        v("ort", &["ausbau", "ort"], json!({"ausbau": nr, "ort": raum})),
        v("waende", &["ausbau", "waende"], json!({"ausbau": nr, "waende": waende})),
        v("hoehe", &["ausbau", "hoehe"], json!({"ausbau": nr, "hoehe": oder_null(&zahl)})),
        v("feld", &["ausbau", "feld"], json!({"ausbau": nr, "feld": oder_null(&paar)})),
        v("revision", &["ausbau", "oeffnungen"], json!({"ausbau": nr, "oeffnungen": {"type": "array", "items": luke}})),
        v("verlegen", &["ausbau", "verlegung"], json!({"ausbau": nr, "verlegung": oder_null(&verlegung)})),
        v("entfernen", &["ausbau"], json!({"ausbau": nr})),
    ]})
}

/// Kennwerte eines Bauteils in einer Zeile.
fn kurz(l: &Lage) -> String {
    let hoch: f64 = l.teile.first().map_or(0., |t| t.oben - t.unten);
    let dicke: f64 = l.teile.iter().map(|t| t.dicke).sum();
    match l.art {
        Art::Sockel => format!("{} m Leiste, {} mm hoch", komma(l.laenge, 2), komma(hoch * 1000., 0)),
        Art::Wand => format!("{} m², {} m hoch", komma(l.teile.last().map_or(0., |t| t.ansicht), 2), komma(hoch, 3)),
        Art::Boden | Art::Decke => {
            let mut t = format!("{} m², {} mm Aufbau", komma(inhalt(&l.umriss), 2), komma(dicke * 1000., 1));
            if let Some(f) = &l.felder {
                t.push_str(&format!(", {} Felder", f.ganz + f.rand));
            }
            if !l.luken.is_empty() {
                t.push_str(&format!(", {} Revisionsöffnungen", l.luken.len()));
            }
            t
        }
    }
}

fn auszug(p: &Plan) -> R<Value> {
    let (doc, book, ix) = (&p.doc, &p.book, p.book.index());
    let raeume = crate::raeume::erkennen(doc);
    if raeume.is_empty() {
        return Err("Im aktiven Geschoss gibt es noch keinen geschlossenen Raum.".into());
    }
    let lagen = geometrie::ebene(doc, book, ix);
    let h = geometrie::hoehen(doc, book, ix);
    let raeume = raeume.iter().filter_map(|r| {
        let form = geometrie::raum(doc, r.mitte)?;
        let mut waende: Vec<u32> = form.kanten.iter().filter_map(|k| k.wand).collect();
        waende.sort_unstable();
        waende.dedup();
        Some(json!({"name": raumname(doc, book, ix, r.mitte), "punkt": {"x": rund(r.mitte.x), "y": rund(r.mitte.y)},
            "flaeche": rund(crate::platte::flaeche(&form.kontur)), "waende": waende,
            "lichte_hoehe": rund(geometrie::raumhoehe(&lagen, h, r.mitte).frei())}))
    });
    let bauteile = book.ausbau.auf_ebene(ix).map(|a| {
        let stand = match lagen.iter().find(|(id, _)| *id == a.id) {
            Some((_, Ok(l))) => kurz(l),
            Some((_, Err(e))) => e.clone(),
            None => String::new(),
        };
        let ort = match &a.ort {
            Ort::Raum { punkt } => raumname(doc, book, ix, *punkt),
            Ort::Bereich { .. } => "freier Bereich".into(),
        };
        json!({"nr": a.id, "typ": a.typ.id, "art": a.art().label(), "ort": ort, "hoehe": a.hoehe, "feld": a.feld,
            "waende": a.waende, "revision": a.revision, "verlegung": a.verlegung, "stand": stand})
    });
    let katalog = typen().iter().map(|t| json!({"typ": t.id, "name": t.name, "art": t.art.label(), "dicke": rund(t.dicke())}));
    Ok(json!({
        "ebene": ix,
        "geschoss": book.level_name(ix),
        "raeume": liste(raeume, 1500),
        "bauteile": liste(bauteile, 1500),
        "typen": liste(katalog, 1800),
    }))
}

/// Lichte Höhe und Kennwerte des Bauteils in einem Projektstand.
fn stand(doc: &Doc, book: &Book, id: u32) -> Option<(String, Option<f64>)> {
    let a = book.ausbau.get(id)?;
    let lagen = geometrie::ebene(doc, book, a.ebene);
    let l = lagen.iter().find(|(i, _)| *i == id)?.1.as_ref().ok()?;
    let frei = match &a.ort {
        Ort::Raum { punkt } => Some(geometrie::raumhoehe(&lagen, l.hoehen, *punkt).frei()),
        Ort::Bereich { .. } => None,
    };
    Some((format!("{} · {}", a.typ.titel(), kurz(l)), frei))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = lesen(p, text)?;
    let (neu, was) = a.anwenden(&p.doc, &p.book)?;
    let id = nummer(&a).unwrap_or_else(|| p.book.ausbau.naechste_id());
    let mut book = p.book.clone();
    book.ausbau = neu;
    let (vorher, nachher) = (stand(&p.doc, &p.book, id), stand(&p.doc, &book, id));
    let mut v = Vorschau { betroffen: vec![format!("Innenausbau A-{id:02}")], ..Vorschau::default() };
    let frei = |s: &Option<(String, Option<f64>)>| s.as_ref().and_then(|s| s.1).map(|h| format!("{} m", komma(h, 3)));
    let (hv, hn) = (frei(&vorher), frei(&nachher));
    v.aenderungen.push(zeile(was, vorher.map(|s| s.0), nachher.map(|s| s.0)));
    if hv != hn && hn.is_some() {
        v.aenderungen.push(zeile("Lichte Raumhöhe", hv, hn));
    }
    if matches!(a, Auftrag::Anlegen { .. } | Auftrag::Typ { .. }) {
        v.unsicher.push("Der Typ ist ein Beispielaufbau ohne Herstellerbezug.".into());
    }
    if let Auftrag::Verlegen { verlegung, .. } = &a {
        let text = |b: &Book| b.ausbau.get(id).and_then(|a| a.verlegung.as_ref()).map(|v| v.text());
        v.aenderungen.push(zeile("Verlegung", text(&p.book), text(&book)));
        if verlegung.as_ref().is_some_and(|v| v.gefaelle.is_some()) {
            v.unsicher.push("Abdichtung, Einbauhöhe des Ablaufs und Mindestdicke des Estrichs sind nicht geprüft.".into());
        }
    }
    if let Some(Ort::Raum { punkt }) = book.ausbau.get(id).map(|a| &a.ort) {
        let ix = p.book.index();
        let lagen = geometrie::ebene(&p.doc, &book, ix);
        let h = geometrie::hoehen(&p.doc, &book, ix);
        for s in geometrie::schwellen(&p.doc, &book, &lagen, h, *punkt).iter().filter(|s| s.stufe.abs() > 5e-4) {
            v.unsicher.push(format!(
                "An Tür {} entsteht eine Stufe von {} mm. Aufbauhöhen angleichen oder eine Rampe vorsehen.",
                s.tuer,
                komma(s.stufe.abs() * 1000., 0)
            ));
        }
    }
    Ok(v)
}
