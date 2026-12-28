//! Teilangaben des KI-Agenten. Er nennt bei vorhandenen Bauteilen nur, was
//! sich ändert. Eine Quelle gilt nur weiter, wenn ihre Werte gleich bleiben.
use serde_json::{Map, Value};

type R<T> = Result<T, String>;

/// Füllt nicht genannte Felder in `neu` aus `alt`, auch in Unterobjekten.
/// `null` leert ein Feld. Wechselt die Kennart `wo`, gilt das neue Unterobjekt
/// als Ganzes.
pub(crate) fn ergaenzen(neu: &mut Value, alt: &Value) {
    let (Some(neu), Some(alt)) = (neu.as_object_mut(), alt.as_object()) else { return };
    if neu.get("wo").is_some_and(|w| alt.get("wo") != Some(w)) {
        return;
    }
    for (k, v) in neu.iter_mut() {
        if let Some(a) = alt.get(k).filter(|_| k != "beleg") {
            ergaenzen(v, a);
        }
    }
    let gleich = neu.iter().filter(|(k, _)| *k != "beleg").all(|(k, v)| match (v.as_f64(), alt.get(k)) {
        (Some(x), Some(y)) => y.as_f64() == Some(x),
        (None, Some(y)) => v == y,
        (_, None) => v.is_null(),
    });
    for (k, v) in alt {
        if k != "beleg" || gleich {
            neu.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
}

/// Entfernt alle Quellen. Sie bleiben auf dem Rechner.
pub(crate) fn ohne_quellen(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.remove("beleg");
            o.values_mut().for_each(ohne_quellen);
        }
        Value::Array(a) => a.iter_mut().for_each(ohne_quellen),
        _ => {}
    }
}

/// Alle genannten Quellen eines Auftrags, je einmal.
pub(crate) fn quellen(v: &Value) -> Vec<String> {
    fn suchen(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(o) => {
                if let Some(b) = o.get("beleg") {
                    let t = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_owned();
                    let t = format!("{} · {}", t("quelle"), t("stand"));
                    if t.chars().count() > 3 && !out.contains(&t) {
                        out.push(t);
                    }
                }
                o.values().for_each(|v| suchen(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| suchen(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    suchen(v, &mut out);
    out
}

/// Nennt fehlende Pflichtangaben mit ihrem Namen statt als Lesefehler. Ein
/// Unterobjekt darf ganz fehlen, dann bleibt es offen.
pub(crate) fn vollstaendig(angabe: &Value, noetig: &[(&str, &str)]) -> R<()> {
    let leer = |x: Option<&Value>| match x {
        None | Some(Value::Null) => true,
        Some(x) => x.as_str().is_some_and(|t| t.trim().is_empty()),
    };
    let mut fehlt: Vec<&str> = Vec::new();
    for (pfad, name) in noetig {
        let eltern = pfad.rfind('/').map_or("", |i| &pfad[..i]);
        if !eltern.is_empty() && leer(angabe.pointer(eltern)) {
            continue;
        }
        if leer(angabe.pointer(pfad)) && !fehlt.contains(name) {
            fehlt.push(name);
        }
    }
    if fehlt.is_empty() {
        Ok(())
    } else {
        Err(format!("Im Auftrag fehlt: {}. Bitte ergänzen.", fehlt.join(", ")))
    }
}

/// JSON-Objekt mit Pflichtfeldern für das Schema.
pub(crate) fn objekt(noetig: &[&str], felder: Value) -> Value {
    let mut o = Map::new();
    o.insert("type".into(), "object".into());
    o.insert("additionalProperties".into(), false.into());
    o.insert("required".into(), noetig.iter().map(|n| Value::from(*n)).collect::<Vec<_>>().into());
    o.insert("properties".into(), felder);
    Value::Object(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn quelle_gilt_nur_bei_gleichem_wert() {
        let alt = json!({"breite": 1.0, "sockel": {"meter": 0.3, "beleg": {"quelle": "A", "stand": "1"}}});
        let mut neu = json!({"breite": 1.2, "sockel": {"meter": 0.3}});
        ergaenzen(&mut neu, &alt);
        assert_eq!(neu["sockel"], alt["sockel"]);
        assert_eq!(quellen(&neu), ["A · 1"]);
        let mut neu = json!({"sockel": {"meter": 0.4}});
        ergaenzen(&mut neu, &alt);
        assert_eq!(neu["breite"], 1.0);
        assert!(neu["sockel"].get("beleg").is_none());
        let fehlt = vollstaendig(&neu, &[("/sockel/beleg", "Quelle der Sockelhöhe"), ("/dicke", "Dicke")]);
        assert_eq!(fehlt.unwrap_err(), "Im Auftrag fehlt: Quelle der Sockelhöhe, Dicke. Bitte ergänzen.");
    }
}
