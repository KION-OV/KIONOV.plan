//! LAND-12 · Lageplan und Absteckung im Verzeichnis der Fachaufträge.
//!
//! Der Agent führt dieselben [`Vorgang`]-Schritte aus wie der Reiter
//! „Lageplan und Absteckung“. Er sieht nur lokale Meter, keine Koordinaten des
//! Lagebezugs. Dateien schreibt immer eine Person.
use super::*;
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "lageplan",
    titel: "Lageplan und Absteckung",
    beschreibung: "Planstände festhalten und auf Änderungen prüfen, eigene Geländeschnitte und Absteckpunkte setzen, Mengen der Außenanlagen auslesen.",
    anleitung: "Fachauftrag Lageplan. Koordinaten in lokalen Metern, X nach rechts, Y nach unten, Norden ist −Y. Absolute Höhen in Metern.\nAbsteckpunkte für Gebäude, Wege, Stellplätze, geplante Leitungen und Schächte entstehen von selbst, ebenso die Schnitte A-A und B-B und die Längsprofile der Wege. Du änderst sie über ihre eigenen Fachaufträge.\n„stand_festhalten“ hält den heutigen Stand vor einer Weitergabe fest. Ein vorhandener Name wird nie überschrieben. „schnitt_setzen“ und „punkt_setzen“ legen einen Eintrag an oder ersetzen den gleichnamigen. Eigene Punktnummern bestehen aus Zeichen ohne Umlaute und dürfen keine vorhandene Nummer wiederholen. Lass „hoehe“ weg, wenn sie nicht im Auftrag steht.\n„pruefen“ gibt nur Auskunft: ob übergebene Stände noch gelten, welche Punkte und Mengen sich geändert haben und was offen ist. Nenne keine Toleranzen und keine Preise. Dateien in LandXML, DXF, IFC, PDF und als Punktliste schreibt eine Person unter „Standort“, „Lageplan und Absteckung“.\nGenau ein Vorgang je Antwort. Fehlt ein Name oder eine Koordinate, frage nach.",
    schema,
    auszug,
    vorschau,
    ausfuehren: |p, t| match lesen(t)? {
        Auftrag::Pruefen {} => Err("Die Prüfung gibt nur Auskunft.".into()),
        a => p.lageplan_anwenden(&a.vorgang()?),
    },
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

/// Die Vorgänge und eine reine Auskunft.
enum Auftrag {
    Vorgang(Vorgang),
    Pruefen {},
}
impl Auftrag {
    fn vorgang(self) -> R<Vorgang> {
        match self {
            Self::Vorgang(v) => Ok(v),
            Self::Pruefen {} => Err("Die Prüfung gibt nur Auskunft.".into()),
        }
    }
}
fn lesen(text: &str) -> R<Auftrag> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Auftrag zum Lageplan unlesbar: {e}"))?;
    if v == json!({"vorgang": "pruefen"}) {
        return Ok(Auftrag::Pruefen {});
    }
    serde_json::from_value(v).map(Auftrag::Vorgang).map_err(|e| format!("Auftrag zum Lageplan unlesbar: {e}"))
}

fn schema() -> Value {
    let (zahl, text) = (json!({"type": "number"}), json!({"type": "string"}));
    let ort = json!({"type": "array", "items": zahl, "minItems": 2, "maxItems": 2});
    let v = |wert: &str, noetig: &[&str], felder: Value| variante("vorgang", wert, noetig, felder);
    json!({"anyOf": [
        v("stand_festhalten", &["name"], json!({"name": text})),
        v("stand_entfernen", &["name"], json!({"name": text})),
        v("schnitt_setzen", &["name", "von", "bis"], json!({"name": text, "von": ort, "bis": ort})),
        v("schnitt_entfernen", &["name"], json!({"name": text})),
        v("punkt_setzen", &["name", "ort"], json!({"name": text, "ort": ort, "hoehe": zahl})),
        v("punkt_entfernen", &["name"], json!({"name": text})),
        v("pruefen", &[], json!({})),
    ]})
}

fn auszug(p: &Plan) -> R<Value> {
    let l = lagebild(&p.doc, &p.book)?;
    let site = &p.book.site.lageplan;
    Ok(json!({
        "hoehenbezug": if l.rahmen.hoehen { "bekannt" } else { "offen" },
        "grenze": liste(l.grenze.iter().map(|q| json!([rund(q.x), rund(q.y)])), 300),
        "felder_je_punkt": "Nummer, X, Y, Höhe",
        "punkte": liste(l.punkte.iter().map(|q| json!([q.nummer, rund(q.ort.x), rund(q.ort.y), q.hoehe.map(rund)])), 1000),
        "schnitte": liste(l.schnitte.iter().map(|s| json!([s.name, rund(s.von.x), rund(s.von.y), rund(s.bis.x), rund(s.bis.y)])), 400),
        "planstaende": liste(site.staende.iter().map(|s| {
            json!([s.name, s.datum, stand::vergleichen(s, &l).map_or_else(|e| e, |a| a.text())])
        }), 400),
        "mengen": liste(l.mengen.iter().map(|m| json!([m.name, m.menge.map(rund), m.einheit])), 700),
        "offen": liste(l.offen.iter().map(|t| json!(t)), 500),
    }))
}

fn hoehe(v: Option<f64>) -> String {
    v.map_or("offen".into(), |v| format!("{} m", de(v, 3)))
}
fn wert(v: Option<f64>, einheit: &str) -> Option<String> {
    Some(v.map_or("offen".into(), |v| format!("{} {einheit}", de(v, 2))))
}

fn auskunft(p: &Plan) -> R<Vorschau> {
    let l = lagebild(&p.doc, &p.book)?;
    let mut v = Vorschau { betroffen: vec!["Lageplan und Absteckung".into()], auskunft: true, unsicher: l.offen.clone(), ..Default::default() };
    v.unsicher.extend(l.rahmen.sperre.clone());
    let ohne = l.punkte.iter().filter(|q| q.hoehe.is_none()).count();
    v.aenderungen.push(zeile("Absteckpunkte", None, Some(format!("{}, davon {ohne} ohne Höhe", l.punkte.len()))));
    for s in &p.book.site.lageplan.staende {
        let a = stand::vergleichen(s, &l)?;
        v.aenderungen.push(zeile(format!("Planstand {} vom {}", s.name, s.datum), None, Some(a.text())));
        if a.gilt() {
            continue;
        }
        if let Some(g) = &a.gelaende {
            let t = format!("Abtrag {} m³, Auftrag {} m³", de(g.abtrag, 2), de(g.auftrag, 2));
            v.aenderungen.push(zeile("Gelände, alt gegen neu", None, Some(t)));
        }
        for (n, was) in a.punkte.iter().take(8) {
            v.aenderungen.push(zeile(format!("Punkt {n}"), None, Some(was.text())));
        }
        for m in a.mengen.iter().take(8) {
            v.aenderungen.push(zeile(m.name.clone(), wert(m.alt, &m.einheit), wert(m.neu, &m.einheit)));
        }
        let weitere = a.punkte.len().saturating_sub(8) + a.mengen.len().saturating_sub(8);
        if weitere > 0 {
            v.aenderungen.push(zeile("Weitere Unterschiede", None, Some(weitere.to_string())));
        }
        v.unsicher.extend(a.hinweise);
    }
    if p.book.site.lageplan.staende.is_empty() {
        for m in l.mengen.iter().take(16) {
            v.aenderungen.push(zeile(m.name.clone(), None, wert(m.menge, &m.einheit)));
        }
    }
    Ok(v)
}
fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let a = match lesen(text)? {
        Auftrag::Pruefen {} => return auskunft(p),
        a => a.vorgang()?,
    };
    let site = &p.book.site.lageplan;
    let (neu, titel) = site.anwenden(&p.doc, &p.book, &a, &crate::ausgabe::calendar())?;
    let mut v = Vorschau { aenderungen: vec![zeile("Schritt", None, Some(titel))], ..Default::default() };
    match &a {
        Vorgang::StandFesthalten { name } | Vorgang::StandEntfernen { name } => {
            v.betroffen.push(format!("Planstand {name}"));
            if let Vorgang::StandEntfernen { .. } = a {
                v.unsicher.push("Ohne den Stand zeigt PLAN nicht mehr, ob der übergebene Plan gilt.".into());
            }
        }
        Vorgang::SchnittSetzen { name, .. } | Vorgang::SchnittEntfernen { name } => {
            v.betroffen.push(format!("Schnitt {name}"));
            let mut b = p.book.clone();
            b.site.lageplan = neu;
            let l = lagebild(&p.doc, &b)?;
            if let Some(s) = l.schnitte.iter().find(|s| s.name == *name) {
                if let Some([ab, auf]) = s.flaechen {
                    v.aenderungen.push(zeile("Schnittfläche", None, Some(format!("Abtrag {} m², Auftrag {} m²", de(ab, 2), de(auf, 2)))));
                }
                if s.luecken {
                    v.unsicher.push("Das Gelände ist nicht auf der ganzen Schnittlänge aufgenommen.".into());
                }
            }
        }
        Vorgang::PunktSetzen { name, hoehe: z, .. } => {
            v.betroffen.push(format!("Absteckpunkt {name}"));
            let vorher = site.punkte.iter().find(|q| q.name == *name).map(|q| hoehe(q.hoehe));
            v.aenderungen.push(zeile("Höhe", vorher, Some(hoehe(*z))));
        }
        Vorgang::PunktEntfernen { name } => v.betroffen.push(format!("Absteckpunkt {name}")),
    }
    Ok(v)
}
