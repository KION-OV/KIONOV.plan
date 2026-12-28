//! Glastrennwände im Verzeichnis der Fachaufträge.
use super::{ansicht, raster, Auftrag, R};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::kern::{Doc, Kind};
use crate::tuer::Angabenart;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "glastrennwand",
    titel: "Glastrennwände",
    beschreibung: "Eine Wand des aktiven Geschosses in eine Glastrennwand mit Pfosten, Riegeln und Glasfeldern umwandeln, das Raster ändern oder Angaben mit Quelle eintragen. Türen der Wand bleiben, das Raster richtet sich nach ihnen.",
    anleitung: "Fachauftrag Glastrennwand für das aktive Geschoss. Alle Maße in Metern. „setzen“ braucht „wand“ aus „waende“. „raster“ ist der größte Achsabstand der Pfosten, „ausrichtung“ gleich, anfang, mitte oder ende, „breite“ und „tiefe“ gehören zum Profil, „glas“ ist die Glasdicke, „riegel“ sind Achshöhen zusätzlicher Riegel. Nicht genannte Werte bleiben, bei einer neuen Glastrennwand gelten Beispielwerte, nenne das unter „unsicherheiten“. „angabe“ setzt eine Angabe „art“ mit „wert“ und „quelle“. Beide müssen im Auftrag stehen, sonst frage nach. „entfernen“ macht daraus wieder eine gewöhnliche Wand. Eine Glastür setzt der Fachauftrag Türen und Tore mit der Bauart „tuer_glas“. Genau ein Vorgang je Antwort. Keine Aussage zu Schallschutz, Absturzsicherung, Brandschutz oder Zulassung ohne Beleg.",
    schema,
    auszug,
    vorschau,
    ausfuehren: |p, text| Auftrag::aus_json(text)?.ausfuehren(p),
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, nr, text) = (json!({"type": "number"}), json!({"type": "integer"}), json!({"type": "string"}));
    let arten: Vec<Value> = Angabenart::ALLE.iter().map(|a| json!(a)).collect();
    let angabe = json!({"type": "object", "additionalProperties": false,
        "required": ["wert", "quelle"], "properties": {"wert": text, "quelle": text}});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("auftrag", wert, noetig, felder);
    json!({"anyOf": [
        v("setzen", &["wand"], json!({"wand": nr, "raster": zahl, "breite": zahl, "tiefe": zahl, "glas": zahl,
            "ausrichtung": {"type": "string", "enum": ["gleich", "anfang", "mitte", "ende"]},
            "riegel": {"type": "array", "items": zahl}})),
        v("angabe", &["wand", "art", "angabe"],
            json!({"wand": nr, "art": {"type": "string", "enum": arten}, "angabe": angabe})),
        v("entfernen", &["wand"], json!({"wand": nr})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let waende: Vec<Value> = p
        .doc
        .items
        .iter()
        .filter(|w| w.kind == Kind::Wall)
        .map(|w| {
            let glas = p.book.glaswaende.zu(w.id).map(|g| {
                json!({"raster": rund(g.raster), "ausrichtung": g.ausrichtung, "profil": g.profil.map(rund),
                    "glas": rund(g.glas), "riegel": g.riegel, "angaben": g.angaben})
            });
            json!({"nr": w.id, "von": [rund(w.a.x), rund(w.a.y)], "bis": [rund(w.b.x), rund(w.b.y)],
                "laenge": rund(w.a.dist(w.b)), "dicke": rund(w.thick), "hoehe": rund(w.height), "glastrennwand": glas})
        })
        .collect();
    if waende.is_empty() {
        return Err("Im aktiven Geschoss gibt es noch keine Wand.".into());
    }
    Ok(json!({"geschoss": p.book.level_name(p.book.index()), "waende": liste(waende, 3500)}))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = Auftrag::aus_json(text)?;
    let id = a.wand();
    let (d, neu, was) = a.anwenden(&p.doc, &p.book)?;
    let mut book = p.book.clone();
    book.glaswaende = neu;
    let kurz = |d: &Doc, book: &crate::detail::Book| {
        let w = d.items.iter().find(|w| w.id == id)?;
        Some(match raster(d, book, w) {
            Some(r) => ansicht::kurz(&r.mengen()),
            None => format!("Wand, {} mm dick", crate::oeffnung::mm(w.thick)),
        })
    };
    let mut v = Vorschau { betroffen: vec![format!("Wand {id}")], ..Vorschau::default() };
    v.aenderungen.push(match a {
        Auftrag::Angabe { .. } => zeile(was, None, None),
        _ => zeile(format!("Wand {id}"), kurz(&p.doc, &p.book), kurz(&d, &book)),
    });
    if matches!(a, Auftrag::Setzen { .. }) && p.book.glaswaende.zu(id).is_none() {
        v.unsicher.push("Nicht genannte Maße sind Beispielwerte ohne Herstellerbezug.".into());
        v.unsicher.push("Die Wand wird so dick wie das Profil tief ist. Die lichte Raumtiefe ändert sich entsprechend.".into());
    }
    Ok(v)
}
