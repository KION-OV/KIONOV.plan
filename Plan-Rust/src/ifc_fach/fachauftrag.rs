//! IFC-10 · Übernahme aus IFC im Verzeichnis der Fachaufträge. Der Fachteil
//! ist der [`Auftrag`] selbst, dazu kommt eine reine Auskunft.
use super::uebersicht::Stand;
use super::*;
use crate::agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::netze::fremd::Dienst;
use serde_json::{json, Value};

const ZEILEN: usize = 40;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "fachbauteile",
    titel: "Bauteile aus IFC",
    beschreibung: "Wände, Stützen, Träger, Leitungen und Geräte der geöffneten IFC-Datei als eigene Bauteile übernehmen, offene Bauteile zuordnen und zeigen, was aus jeder Eigenschaft geworden ist.",
    anleitung: "Fachauftrag Bauteile aus IFC. „uebersicht“ ist nur Auskunft. „bauteile“ sind GlobalIds: beim Übernehmen aus „datei“, beim Zuordnen und Entfernen aus „offen“. Ohne geöffnete Datei gibt es nichts zu übernehmen, dann bitte sie unter IFC-Referenzen laden lassen. Unklare Profile, Baustoffe und Anlagen bleiben offen. Eine Zuordnung nur eintragen, wenn der Auftrag sie nennt, sonst fragen. „name“ ist genau der Name aus der Datei, „schluessel“ ein Baustoff aus „baustoffe“, „art“ eine Leitungsart aus „leitungsarten“. Querschnitte in Metern. Fremde Modelle ausrichten und Revisionen vergleichen macht KIONOV.coordinate.",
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
    let form = |wert: &str, noetig: &[&str], felder: Value| variante("form", wert, noetig, felder);
    let querschnitt = json!({"anyOf": [
        form("rechteck", &["breite", "tiefe"], json!({"breite": zahl, "tiefe": zahl})),
        form("rund", &["durchmesser"], json!({"durchmesser": zahl})),
        form("profil", &["reihe", "nenn"], json!({
            "reihe": {"type": "string", "enum": ["hea", "heb"]},
            "nenn": {"type": "integer", "enum": crate::stuetze::PROFILGROESSEN},
        })),
    ]});
    let arten: Vec<&str> = Dienst::alle().map(Dienst::schluessel).collect();
    let zuordnung = objekt(
        &[],
        json!({
            "stoffe": {"type": "array", "items": objekt(&["name", "schluessel"], json!({"name": text, "schluessel": text}))},
            "anlagen": {"type": "array", "items": objekt(&["name", "art"],
                json!({"name": text, "art": {"type": "string", "enum": arten}}))},
            "profile": {"type": "array", "items": objekt(&["name", "querschnitt"], json!({"name": text, "querschnitt": querschnitt}))},
        }),
    );
    let teile = json!({"type": "array", "minItems": 1, "maxItems": HOECHSTENS, "items": text});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("uebersicht", &[], json!({})),
        v("uebernehmen", &["bauteile"], json!({"bauteile": teile, "zuordnung": zuordnung})),
        v("zuordnen", &["bauteile", "zuordnung"], json!({"bauteile": teile, "zuordnung": zuordnung})),
        v("entfernen", &["bauteile"], json!({"bauteile": teile})),
    ]})
}

/// Dateiname und Pfad bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let f = &p.book.fachbauteile;
    let quelle = p.fachquelle();
    let belegt: BTreeSet<&String> = f.kennungen().collect();
    let datei = quelle.iter().flat_map(|(q, _)| &q.kandidaten).filter(|k| !belegt.contains(&k.guid)).map(|k| {
        json!({"bauteil": k.guid, "art": klassentitel(&k.klasse), "name": k.name, "geschoss": k.geschoss})
    });
    let offen = f.offen.values().map(|o| {
        let t = &o.teil;
        json!({
            "bauteil": t.guid,
            "titel": t.titel(),
            "gruende": o.gruende,
            "profil": t.form.as_ref().map(|k| json!({"name": k.name, "masse": k.profil.text()})),
            "baustoffe": t.stoffe.iter().map(|s| &s.name).collect::<Vec<_>>(),
            "anlagen": t.anlagen.iter().map(|a| &a.name).collect::<Vec<_>>(),
        })
    });
    let stoffe = crate::stuetze::tragstoffe().into_iter().map(|s| json!({"schluessel": s.schluessel, "name": s.name}));
    let arten = Dienst::alle().map(|d| json!({"art": d.schluessel(), "name": d.titel()}));
    Ok(json!({
        "datei_geoeffnet": quelle.is_some(),
        "datei": liste(datei, 3200),
        "offen": liste(offen, 2200),
        "uebernommen": f.herkunft.len(),
        "baustoffe": liste(stoffe, 900),
        "leitungsarten": liste(arten, 700),
    }))
}

fn ist_auskunft(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|v| v == json!({"vorgang": "uebersicht"}))
}
fn lesen(text: &str) -> R<Auftrag> {
    serde_json::from_str(text).map_err(|e| format!("Auftrag zu IFC-Bauteilen unlesbar: {e}"))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    if ist_auskunft(text) {
        return auskunft(p);
    }
    let a = lesen(text)?;
    let quelle = p.fachquelle();
    let f = a.anwenden(&p.doc, &p.book, quelle.as_ref().map(|(q, o)| (q.as_ref(), o)))?;
    let mut v = Vorschau::default();
    let vorher = match a {
        Auftrag::Uebernehmen { .. } => "in der Datei",
        _ => "offen",
    };
    for z in f.zeilen.iter().take(ZEILEN) {
        v.betroffen.push(z.titel.clone());
        v.aenderungen.push(zeile(z.titel.clone(), Some(vorher.into()), Some(z.text(&f.book))));
    }
    if f.zeilen.len() > ZEILEN {
        v.unsicher.push(format!("{} weitere Bauteile stehen nicht in dieser Liste.", f.zeilen.len() - ZEILEN));
    }
    let verloren: usize = f.uebersicht().iter().map(|t| t.anzahl(Stand::Verloren)).sum();
    if verloren > 0 {
        v.unsicher.push(format!("{verloren} Angaben der Datei gehen verloren. Die Übersicht nennt sie einzeln."));
    }
    if f.zeilen.iter().any(|z| matches!(&z.ergebnis, Some(einsetzen::Ergebnis::Bauteil(k)) if k.starts_with("net/"))) {
        v.unsicher.push("Die Fließrichtung der Leitungen bitte in PLAN prüfen.".into());
    }
    if !matches!(a, Auftrag::Entfernen { .. }) && a.zuordnung().is_some_and(|z| !z.is_empty()) {
        v.unsicher.push("Die Zuordnung von Profil, Baustoff oder Anlage stammt aus dem Auftrag.".into());
    }
    Ok(v)
}
fn auskunft(p: &Plan) -> R<Vorschau> {
    let alle = uebersicht::alle(&p.doc, &p.book);
    if alle.is_empty() {
        return Err("Im Projekt gibt es noch keine Bauteile aus IFC.".into());
    }
    let mut v = Vorschau { auskunft: true, ..Default::default() };
    for t in alle.iter().take(ZEILEN) {
        let zahlen = Stand::ALLE.iter().filter(|s| t.anzahl(**s) > 0).map(|s| format!("{} {}", t.anzahl(*s), s.titel()));
        let mut text = zahlen.collect::<Vec<_>>().join(", ");
        let weg: Vec<&str> = t.angaben.iter().filter(|a| a.stand == Stand::Verloren).map(|a| a.eigenschaft.as_str()).collect();
        if !weg.is_empty() {
            text.push_str(&format!(" · verloren: {}", weg.join(", ")));
        }
        v.betroffen.push(t.titel.clone());
        v.aenderungen.push(zeile(t.titel.clone(), None, Some(text)));
    }
    if alle.len() > ZEILEN {
        v.unsicher.push(format!("{} weitere Bauteile stehen in der Übersicht unter IFC-Referenzen.", alle.len() - ZEILEN));
    }
    Ok(v)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    if ist_auskunft(text) {
        return Err("Die Auskunft ändert nichts. Es gibt nichts zu übernehmen.".into());
    }
    lesen(text)?.ausfuehren(p)
}
