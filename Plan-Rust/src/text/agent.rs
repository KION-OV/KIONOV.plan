//! PLN-07 · Beschriftungen im Verzeichnis der Fachaufträge. Der KI-Agent
//! nutzt dieselben Aufträge wie das Ziehen mit der Maus.
use super::schild::{Ansicht, Handlage, Sichtbar};
use super::{Auftrag, R};
use crate::agent::fachauftraege::{liste, rund, variante, zeile, Fachauftrag, Ruecknahme, Vorschau};
use crate::app::Plan;
use crate::kern::Pt;
use serde_json::{json, Value};

pub(crate) static FACHAUFTRAG: Fachauftrag = Fachauftrag {
    name: "beschriftung",
    titel: "Beschriftungen",
    beschreibung: "Maßzahlen, Höhenkoten, Raumstempel und andere Beschriftungen im Grundriss oder Schnitt an einen anderen Platz setzen oder wieder automatisch anordnen. Der Inhalt kommt weiter aus dem Modell.",
    anleitung: "Fachauftrag Beschriftungen. Koordinaten in Metern. Im Grundriss wie im Plan: x nach rechts, y nach unten. Im Schnitt ist x der Weg ab dem Anfang der Schnittlinie und y die absolute Höhe nach oben. „schild_versetzen“ übernimmt „ansicht“, „schild“ und „anker“ unverändert aus „daten“ und setzt „ort“ auf die neue Mitte des Texts. Hat die Beschriftung schon eine „handlage“, gehört diese Nummer in „id“. „schild_loesen“ mit der Nummer der Handlage ordnet wieder automatisch an. Werte und Texte lassen sich hier nicht ändern. Genau ein Auftrag je Antwort. Ist nicht klar, welche Beschriftung gemeint ist oder wohin sie soll, frage nach.",
    schema,
    auszug,
    vorschau,
    ausfuehren,
    stand: None,
    ruecknahme: Ruecknahme::Verlauf,
};

fn schema() -> Value {
    let (z, nr) = (json!({"type": "number"}), json!({"type": "integer"}));
    let punkt = json!({"type": "object", "additionalProperties": false, "required": ["x", "y"],
        "properties": {"x": z, "y": z}});
    let grundriss = json!({"type": "object", "additionalProperties": false, "required": ["grundriss"],
        "properties": {"grundriss": {"type": "object", "additionalProperties": false, "required": ["ebene"],
            "properties": {"ebene": nr}}}});
    let ansicht = json!({"anyOf": [grundriss, {"type": "string", "enum": ["schnitt"]}]});
    let lage = json!({"type": "object", "additionalProperties": false, "required": ["ansicht", "schild", "anker", "ort"],
        "properties": {"ansicht": ansicht, "schild": {"type": "string"}, "anker": punkt, "ort": punkt}});
    json!({"anyOf": [
        variante("op", "schild_versetzen", &["lage"], json!({"id": nr, "lage": lage})),
        variante("op", "schild_loesen", &["id"], json!({"id": nr})),
    ]})
}

/// Alle Beschriftungen einer Ansicht, wie sie auf dem Blatt stehen.
pub(super) fn schilder(p: &Plan, ansicht: Ansicht) -> R<Vec<Sichtbar>> {
    let m = &p.book.meta;
    Ok(match ansicht {
        Ansicht::Grundriss { ebene } => crate::planblatt::grundriss(&p.doc, &p.book, m, ebene)?.schilder,
        Ansicht::Schnitt => crate::planbuch::schnittblatt(&p.doc, &p.book, p.book.index(), m.scale, m.lang)?.schilder,
    })
}

fn auszug(p: &Plan) -> R<Value> {
    let punkt = |q: Pt| json!({"x": rund(q.x), "y": rund(q.y)});
    let eintraege = |a: Ansicht| -> R<Vec<Value>> {
        let ansicht = serde_json::to_value(a).map_err(|e| e.to_string())?;
        Ok(schilder(p, a)?
            .into_iter()
            .filter(|s| s.schluessel.is_some())
            .map(|s| {
                json!({"ansicht": ansicht, "schild": s.schluessel, "text": s.text.replace('\n', " · "),
                    "anker": punkt(s.anker), "ort": punkt(s.ort), "handlage": s.hand})
            })
            .collect())
    };
    let ebene = p.book.index();
    let mut out = json!({"grundriss": liste(eintraege(Ansicht::Grundriss { ebene })?, 2600)});
    if p.book.section.is_some_and(|a| a.valid()) {
        out["schnitt"] = liste(eintraege(Ansicht::Schnitt)?, 1600);
    }
    Ok(out)
}

/// Liest den Auftrag und bindet ihn an eine Beschriftung, die es gibt.
fn lesen(p: &Plan, text: &str) -> R<(Auftrag, Option<Sichtbar>)> {
    let mut a: Auftrag = serde_json::from_str(text).map_err(|e| format!("Beschriftungsauftrag unlesbar: {e}"))?;
    match &mut a {
        Auftrag::SchildVersetzen { lage, .. } => {
            lage.pruefen()?;
            let s = schilder(p, lage.ansicht)?
                .into_iter()
                .filter(|s| s.schluessel.as_deref() == Some(lage.schild.as_str()))
                .min_by(|a, b| a.anker.dist(lage.anker).total_cmp(&b.anker.dist(lage.anker)))
                .ok_or("Diese Beschriftung gibt es in der Ansicht nicht.")?;
            lage.anker = s.anker;
            Ok((a, Some(s)))
        }
        Auftrag::SchildLoesen { .. } => Ok((a, None)),
        _ => Err("Dieser Auftrag gehört nicht zu den automatischen Beschriftungen.".into()),
    }
}

fn ort(l: &Handlage) -> String {
    let (x, y) = (super::zahl(l.ort.x, 2), super::zahl(l.ort.y, 2));
    match l.ansicht {
        Ansicht::Grundriss { .. } => format!("x {x} m, y {y} m"),
        Ansicht::Schnitt => format!("Station {x} m, Höhe {y} m"),
    }
}

fn vorschau(p: &Plan, text: &str) -> R<Vorschau> {
    let (a, schild) = lesen(p, text)?;
    let alt = &p.book.texte;
    let (neu, meldung, id) = a.anwenden(alt)?;
    let beide = |t: &super::Texte| t.lagen.get(&id).map(ort);
    let titel = match &schild {
        Some(s) => s.text.replace('\n', " · "),
        None => alt.lagen.get(&id).map_or(meldung, |l| l.schild.clone()),
    };
    let auto = || Some("automatisch".to_owned());
    Ok(Vorschau {
        betroffen: vec![titel.clone()],
        aenderungen: vec![zeile(titel, beide(alt).or_else(auto), beide(&neu).or_else(auto))],
        ..Default::default()
    })
}

fn ausfuehren(p: &mut Plan, text: &str) -> R<String> {
    let (a, _) = lesen(p, text)?;
    let (_, meldung, _) = a.anwenden(&p.book.texte)?;
    a.ausfuehren(p)?;
    Ok(meldung)
}
