//! Listen und Raumbuch im Verzeichnis der Fachaufträge.
use super::auftrag::{pruefe_geschoss, Auftrag, R};
use super::{bilanz, zeilen, Art, Bilanz, Sicht};
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::ausgabe::Meta;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "listen_raumbuch",
    titel: "Listen und Raumbuch",
    beschreibung: "Raumbuch, Türliste, Fensterliste oder Bauteilliste auf Planblätter legen und zählen, wie viele Räume, Türen und Fenster im Umbau bleiben, ersetzt werden, entfallen oder neu sind.",
    anleitung: "Fachauftrag Listen und Raumbuch. „auf_blaetter“ legt eine Liste auf Planblätter. Sie folgt dort dem Modell. „auskunft“ zählt je Bauzustand und ändert nichts. „liste“ ist raum, tuer, fenster oder bauteil. „sicht“ ist endstand, bestand, rueckbau oder neubau, ohne Angabe endstand. Bestand, Rückbau und Neubau setzen einen festgehaltenen Bestand voraus. „geschoss“ zählt von unten ab 0, ohne Angabe gelten alle. Mengen und Zahlen rechnet das Programm. Nenne keine eigenen Werte. Fehlende Angaben bleiben offen.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let ganz = json!({"type": "integer"});
    let listen = json!({"type": "string", "enum": Art::ALLE});
    let sichten = json!({"type": "string", "enum": Sicht::ALLE});
    json!({"anyOf": [
        variante("auftrag", "auf_blaetter", &["liste"], json!({"liste": listen, "sicht": sichten, "geschoss": ganz})),
        variante("auftrag", "auskunft", &["liste"], json!({"liste": listen, "geschoss": ganz})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let b = &p.book;
    let ebenen = (0..super::grundlage::ebenen(b)).map(|ix| json!({"nr": ix, "name": b.level_name(ix)}));
    // Bauteile fehlen im Auszug, ihre Mengen dauern bei großen Projekten.
    let zahlen = [Art::Raum, Art::Tuer, Art::Fenster]
        .map(|art| json!({"liste": art, "zahlen": bilanz(&zeilen(&p.doc, b, art), None)}));
    Ok(json!({
        "bestand_festgehalten": !b.phases.is_empty(),
        "ebenen": liste(ebenen, 600),
        "listen": zahlen,
    }))
}

fn deutsch(p: &Plan) -> Meta {
    let mut m = p.book.meta.clone();
    m.lang = 0;
    m
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let auftrag = Auftrag::aus_json(text)?;
    let m = deutsch(p);
    if let Auftrag::Auskunft { liste, geschoss } = &auftrag {
        pruefe_geschoss(&p.book, *geschoss)?;
        let z = zeilen(&p.doc, &p.book, *liste);
        let b = bilanz(&z, *geschoss);
        let mut out = Vorschau { betroffen: vec![liste.titel(&m).into()], auskunft: true, ..Default::default() };
        out.aenderungen = werte(&b, p.book.phases.is_empty())
            .into_iter()
            .map(|(name, n)| zeile(name, None, Some(n.to_string())))
            .collect();
        if p.book.phases.is_empty() {
            out.unsicher.push("Ohne festgehaltenen Bestand gibt es keinen Rückbau und keinen Vergleich.".into());
        }
        return Ok(out);
    }
    let (_, g) = auftrag.anwenden(&p.doc, &p.book)?;
    let mut out = Vorschau::default();
    for (nr, name) in &g.neu {
        out.betroffen.push(format!("Blatt {nr}"));
        out.aenderungen.push(zeile(format!("Blatt {nr}"), None, Some(name.clone())));
    }
    for (nr, name) in &g.entfernt {
        out.betroffen.push(format!("Blatt {nr}"));
        out.aenderungen.push(zeile(format!("Blatt {nr}"), Some(name.clone()), None));
    }
    out.aenderungen.push(zeile("Zeilen der Liste", None, Some(g.zeilen.to_string())));
    Ok(out)
}

/// Zahlen mit Namen. Ohne Bestand gibt es nur die Gesamtzahl.
pub(super) fn werte(b: &Bilanz, ohne_bestand: bool) -> Vec<(&'static str, usize)> {
    if ohne_bestand {
        return vec![("Anzahl", b.endstand)];
    }
    vec![
        ("Bestand", b.bestand),
        ("Rückbau", b.rueckbau),
        ("Neubau", b.neubau),
        ("Endstand", b.endstand),
        ("Ersetzt", b.ersetzt),
        ("Umgebaut", b.umgebaut),
        ("Geändert", b.geaendert),
        ("Entfällt ohne Ersatz", b.entfaellt),
        ("Neu ohne Vorgänger", b.neu),
    ]
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    Auftrag::aus_json(text)?.ausfuehren(p)
}
