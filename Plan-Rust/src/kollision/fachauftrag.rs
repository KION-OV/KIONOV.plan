//! KOD-05 · Prüfvorgaben und Ausnahmen im Verzeichnis der Fachaufträge. Der
//! Fachteil ist der [`Vorgang`] selbst, dazu kommt eine reine Auskunft.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::netze::gesamt;
use serde_json::{json, Value};

const ZEILEN: usize = 40;

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "kollisionen",
    titel: "Kollisionen & Wartungsräume",
    beschreibung: "Überschneidungen, Wartungsbereiche und Mindestabstände der Leitungen auswerten, Vorgaben eintragen und geprüfte Ausnahmen festhalten.",
    anleitung: "Fachauftrag Kollisionen im eigenen Modell. „befunde“ ist nur Auskunft. Maße der Wartungsbereiche in Metern, Mindestabstände in Millimetern, Richtung in Grad im Plan: 0 rechts, 90 unten, 180 links, 270 oben. „ort“ ist {\"anschluss\":Nummer} aus „anschluesse“ oder {\"frei\":{\"geschoss\":Kennung aus „geschosse“,\"p\":{\"x\":m,\"y\":m}}}. Abstände und Maße nur mit der Quelle aus dem Auftrag, nie aus dem Gedächtnis. Fehlt die Quelle, frage nach. „bereich“ nur beim Ändern, dann mit allen Angaben. „befund“ ist der Schlüssel aus „befunde“. Eine Ausnahme nur eintragen, wenn der Auftrag Begründung, Beleg, prüfende Person und Datum nennt. Du selbst prüfst und genehmigst keine Ausnahme. Fremde IFC-Modelle prüft KIONOV.coordinate.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (zahl, text, ganz) = (json!({"type": "number"}), json!({"type": "string"}), json!({"type": "integer"}));
    let objekt = |noetig: &[&str], felder: Value| {
        json!({"type": "object", "additionalProperties": false, "required": noetig, "properties": felder})
    };
    let quelle = objekt(&["titel", "stand"], json!({"titel": text, "stand": text, "fundstelle": text}));
    let gegen = json!({"type": "string", "enum": ["bauteil", "leitung"]});
    let netze: Vec<String> = gesamt::netze().into_iter().map(|n| n.0).collect();
    let netz = json!({"type": "string", "enum": netze});
    let p = objekt(&["x", "y"], json!({"x": zahl, "y": zahl}));
    let ort = json!({"anyOf": [
        objekt(&["anschluss"], json!({"anschluss": ganz})),
        objekt(&["frei"], json!({"frei": objekt(&["geschoss", "p"], json!({"geschoss": text, "p": p}))})),
    ]});
    let angabe = objekt(
        &["name", "zweck", "ort", "richtung", "versatz", "breite", "tiefe", "hoehe", "unterkante", "quelle"],
        json!({"name": text, "zweck": text, "ort": ort, "richtung": zahl, "versatz": zahl, "breite": zahl,
            "tiefe": zahl, "hoehe": zahl, "unterkante": zahl, "quelle": quelle}),
    );
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("befunde", &[], json!({})),
        v("abstand_setzen", &["netz", "gegen", "mm", "quelle"],
            json!({"netz": netz, "gegen": gegen, "mm": zahl, "quelle": quelle})),
        v("abstand_entfernen", &["netz", "gegen"], json!({"netz": netz, "gegen": gegen})),
        v("bereich_setzen", &["angabe"], json!({"bereich": ganz, "angabe": angabe})),
        v("bereich_entfernen", &["bereich"], json!({"bereich": ganz})),
        v("ausnahme_eintragen", &["befund", "begruendung", "beleg", "person", "datum"],
            json!({"befund": text, "begruendung": text, "beleg": quelle, "person": text, "datum": text})),
        v("ausnahme_entfernen", &["befund"], json!({"befund": text})),
    ]})
}

/// Namen prüfender Personen bleiben auf dem Rechner.
fn auszug(p: &Plan) -> R<Value> {
    let (book, ix) = (&p.book, p.book.index());
    let a = &book.kollisionen;
    let bereiche = a.bereiche.iter().map(|(id, w)| {
        json!({"bereich": id, "name": w.name, "zweck": w.zweck, "ort": w.ort, "richtung": w.richtung,
            "versatz": rund(w.versatz), "breite": rund(w.breite), "tiefe": rund(w.tiefe),
            "hoehe": rund(w.hoehe), "unterkante": rund(w.unterkante)})
    });
    let abstaende = a.abstaende.iter().map(|m| json!({"netz": m.netz, "gegen": m.gegen, "mm": m.mm}));
    let ergebnis = p.kollision.dienst.aktuell(p.modellrevision());
    let befunde = ergebnis.into_iter().flat_map(|e| &e.befunde).map(|b| {
        json!({"befund": b.schluessel, "titel": b.titel, "text": b.text, "zustand": b.zustand.titel()})
    });
    let anschluesse = gesamt::anschluesse(book, ix).into_iter().map(|(id, name)| json!({"anschluss": id, "name": name}));
    let ebenen = 0..book.house.as_ref().map_or(1, |h| h.levels.len());
    let geschosse = ebenen
        .map(|ix| json!({"geschoss": book.identity.key(&format!("storey/{ix}")), "name": book.level_name(ix)}));
    Ok(json!({
        "geprueft": ergebnis.map_or_else(|| "Prüfung läuft noch".to_owned(), Ergebnis::text),
        "befunde": liste(befunde, 1600),
        "abstaende": liste(abstaende, 500),
        "bereiche": liste(bereiche, 900),
        "geschoss": book.level_name(ix),
        "anschluesse": liste(anschluesse, 700),
        "geschosse": liste(geschosse, 600),
    }))
}

fn ist_auskunft(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|v| v == json!({"vorgang": "befunde"}))
}
fn lesen(text: &str) -> R<Vorgang> {
    serde_json::from_str(text).map_err(|e| format!("Prüfauftrag unlesbar: {e}"))
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    if ist_auskunft(text) {
        return auskunft(p);
    }
    let vorgang = lesen(text)?;
    let f = vorgang.anwenden(&p.doc, &p.book)?;
    let alt = &p.book.kollisionen;
    let mut v = Vorschau::default();
    match &vorgang {
        Vorgang::AbstandSetzen { netz, gegen, .. } | Vorgang::AbstandEntfernen { netz, gegen } => {
            let wert = |a: &Pruefangaben| a.abstand(netz, *gegen).map(|m| format!("{} mm · {}", zahl(m.mm), m.quelle.kurz()));
            let titel = format!("Mindestabstand {} {}", netztitel(netz).unwrap_or(netz), gegen.titel());
            v.betroffen.push(titel.clone());
            v.aenderungen.push(zeile(titel, wert(alt), wert(&f.angaben)));
        }
        Vorgang::BereichSetzen { .. } | Vorgang::BereichEntfernen { .. } => {
            let ids: std::collections::BTreeSet<&u32> = alt.bereiche.keys().chain(f.angaben.bereiche.keys()).collect();
            for id in ids {
                let (vorher, nachher) = (alt.bereiche.get(id), f.angaben.bereiche.get(id));
                if vorher == nachher {
                    continue;
                }
                let name = nachher.or(vorher).map_or("", |w| w.name.as_str());
                v.betroffen.push(format!("{} · {name}", kennung(*id)));
                v.aenderungen.push(zeile(kennung(*id), vorher.map(kurz), nachher.map(kurz)));
            }
            let weg = alt.ausnahmen.len() - f.angaben.ausnahmen.len();
            if weg > 0 {
                v.unsicher.push(format!("{weg} Ausnahmen zu diesem Bereich entfallen."));
            }
        }
        Vorgang::AusnahmeEintragen { befund, .. } | Vorgang::AusnahmeEntfernen { befund } => {
            let wert = |a: &Pruefangaben| {
                a.ausnahmen.get(befund).map(|x| format!("{} · {} · {} am {}", x.begruendung, x.beleg.kurz(), x.person, x.datum))
            };
            let teile = f.angaben.ausnahmen.get(befund).or(alt.ausnahmen.get(befund)).map(|a| &a.teile);
            v.betroffen.extend(teile.into_iter().flatten().map(|t| t.name.clone()));
            v.aenderungen.push(zeile("Ausnahme", wert(alt), wert(&f.angaben)));
        }
    }
    if matches!(vorgang, Vorgang::AusnahmeEintragen { .. }) {
        v.unsicher.push("Begründung, Beleg und Person stammen aus dem Auftrag. Bitte am Original prüfen.".into());
        v.unsicher.push("Die Ausnahme verfällt, sobald sich ein beteiligtes Bauteil ändert.".into());
    } else {
        v.unsicher.push("Die Befunde rechnet das Programm nach der Übernahme im Hintergrund neu.".into());
    }
    Ok(v)
}
fn kurz(w: &Wartungsbereich) -> String {
    let m = |v: f64| format!("{v:.2}").replace('.', ",");
    format!("{} · {} × {} × {} m · {}", w.zweck, m(w.breite), m(w.tiefe), m(w.hoehe), w.quelle.kurz())
}

fn auskunft(p: &Plan) -> R<Vorschau> {
    let e = p.kollision.dienst.aktuell(p.modellrevision());
    let e = e.ok_or("Die Prüfung ist noch nicht fertig. „Kollisionen & Wartungsräume“ öffnen und kurz warten.")?;
    let mut v = Vorschau { auskunft: true, ..Default::default() };
    v.aenderungen.push(zeile("Übersicht", None, Some(e.text())));
    for b in e.befunde.iter().take(ZEILEN) {
        v.betroffen.push(b.titel.clone());
        v.aenderungen.push(zeile(b.titel.clone(), None, Some(format!("{} · {}", b.text, b.zustand.titel()))));
    }
    if e.befunde.len() > ZEILEN {
        v.unsicher.push(format!("{} weitere Befunde stehen im Bereich.", e.befunde.len() - ZEILEN));
    }
    v.unsicher.extend(e.luecken.iter().take(5).cloned());
    Ok(v)
}
fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    if ist_auskunft(text) {
        return Err("Die Auskunft ändert nichts. Es gibt nichts zu übernehmen.".into());
    }
    lesen(text)?.ausfuehren(p)
}
