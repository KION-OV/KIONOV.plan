//! Ausgabe der Richtpreise im Verzeichnis der Fachaufträge. Ausgeführt wird
//! derselbe [`Auftrag`] wie von Hand.
use super::{bestand, Auftrag, Projektpreise, R};
use crate::agent::fachauftraege::{variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "richtpreise",
    titel: "Richtpreise",
    beschreibung: "Ausgabe des Südtiroler Richtpreisverzeichnisses für das Projekt festlegen oder aufheben.",
    anleitung: "Fachauftrag Richtpreise. „festlegen“ bindet das Projekt an eine Ausgabe des Südtiroler Richtpreisverzeichnisses. Möglich sind nur die Ausgaben unter „geladen“, übernimm Land, Jahr und Fassung genau von dort. „aufheben“ nimmt die Festlegung zurück. Fehlt die gewünschte Ausgabe, frage zurück. Laden kann sie nur eine Person. Nenne nie Preise aus dem Gedächtnis.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: Some(stand),
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let ausgabe = json!({"type": "object", "additionalProperties": false,
        "required": ["land", "jahr", "fassung"],
        "properties": {"land": {"type": "string"}, "jahr": {"type": "integer"},
            "fassung": {"type": "integer"}}});
    json!({"anyOf": [
        variante("vorgang", "festlegen", &["ausgabe"], json!({"ausgabe": ausgabe})),
        variante("vorgang", "aufheben", &[], json!({})),
    ]})
}
fn auszug(p: &Plan) -> R<Value> {
    let geladen: Vec<Value> = bestand::alle()
        .iter()
        .map(|k| {
            let g = k.kopf.gueltigkeit();
            json!({"ausgabe": k.kopf.ausgabe, "positionen": k.positionen().len(),
                "gueltig_ab": g.ab, "gueltig_bis": g.bis, "uebergang_bis": g.uebergang_bis})
        })
        .collect();
    Ok(json!({
        "heute": crate::ausgabe::calendar(),
        "projekt": p.book.richtpreise.ausgabe,
        "geladen": geladen,
    }))
}
/// Welche Kataloge geladen sind, steht außerhalb des Projekts.
fn stand(_: &Plan) -> R<String> {
    let alle = bestand::alle();
    let teile: Vec<&str> = alle.iter().map(|k| k.kopf.inhalt.as_str()).collect();
    Ok(teile.join(" "))
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let alt = &p.book.richtpreise;
    let (neu, _) = Auftrag::aus_json(text)?.anwenden(alt, &bestand::alle())?;
    let mut unsicher = Vec::new();
    if neu.ausgabe.is_some() && neu.preisstand.is_empty() {
        unsicher.push("Das Datum der Veröffentlichung ist nicht belegt.".into());
    }
    if alt.ausgabe.is_some() {
        unsicher.push(
            "Zugeordnete Positionen können sich in Text, Einheit und Preis ändern.".into(),
        );
    }
    let wert = |x: &Projektpreise| Some(x.text());
    Ok(Vorschau {
        betroffen: vec!["Projekt".into()],
        aenderungen: vec![zeile("Richtpreise", wert(alt), wert(&neu))],
        unsicher,
        auskunft: false,
    })
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    p.richtpreise_ausfuehren(&Auftrag::aus_json(text)?)
}
