//! KI wählt Parameter, die lokale Geometrie erzeugt daraus alle abhängigen Schnitte.
use crate::{agent::http, detail::*};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
mod baustoff;

pub const WINDOW:&str="Plane die Fensterbank mit 60 mm Überstand und 6° Neigung. Schlage auch eine passende Rahmenlage vor. Wanddicke beibehalten.";
pub const WALL:&str="Detailliere den Wandfuß. Wähle eine Variante für Perimeterdämmung, Estrich und Bodenbelag. Wanddicke beibehalten.";
const PROMPT: &str = r#"Du bereitest einen prüfbaren CAD-Entwurf vor. Gib nur ein JSON-Objekt aus: {"set":{"projection":50},"reason":"kurze Begründung","check":"ein konkreter offener Prüfpunkt"}. Deutsch, keine erfundenen Nachweise. Werte in mm, slope in Grad. Bearbeite nur relevante Parameter, beachte Auftrag und Grenzen. Nur Schlüssel aus current. Verändere die Wanddicke nur auf ausdrücklichen Wunsch. Für Fenster: frame Rahmentiefe, recess Montageposition von fertiger Außenkante bis Rahmenaußenkante, gap umlaufende Fuge, overlap Überdämmung, projection Überstand Fensterbank, slope Gefälle, glass Glaspaket. Für Wand: perimeter Sockeldämmung, ground Gelände unter Fertigfußboden, finish Belag, impact Trittschall, slab Betonplatte, screed Estrich. wood=true Holzfaser sonst Mineralwolle. material ist der Schlüssel für die Tragschicht. Zulässige Schlüssel stehen in materialien. Ändere das System nur auf ausdrücklichen Wunsch. reason und check jeweils ein kurzer Satz."#;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    set: serde_json::Map<String, Value>,
    reason: String,
    check: String,
}
fn bounded(s: String) -> Result<String, String> {
    if s.trim().is_empty() || s.chars().count() > 360 {
        return Err("Begründung oder Prüfpunkt fehlt bzw. ist zu lang.".into());
    }
    Ok(s.trim()
        .replace("recess ", "Einrückung ")
        .replace("projection ", "Überstand ")
        .replace("slope ", "Neigung "))
}
pub fn parse(d: &Draft, s: &str) -> Result<Draft, String> {
    let a: Reply = serde_json::from_str(s.trim().trim_start_matches("\u{feff}"))
        .map_err(|e| format!("Antwort nicht lesbar. {e}"))?;
    let mut next = d.clone();
    if let Some((impact, screed)) = d.plate_order {
        if a.set.len() != 2
            || a.set
                .get("impact")
                .and_then(Value::as_f64)
                .map(|x| x as f32)
                != Some(impact)
            || a.set
                .get("screed")
                .and_then(Value::as_f64)
                .map(|x| x as f32)
                != Some(screed)
        {
            return Err(format!(
                "Nur impact = {impact} und screed = {screed} in set eintragen."
            ));
        }
    }
    next.ai = true;
    next.reason = bounded(a.reason)?;
    next.check = bounded(a.check)?;
    if a.set.contains_key("material") && a.set.contains_key("concrete") {
        return Err("Die Tragschicht nur mit einem Baustoffschlüssel angeben.".into());
    }
    for (k, v) in a.set {
        match k.as_str() {
            "wood" => next.spec.wood = v.as_bool().ok_or("Ungültiger Dämmstoff.")?,
            "material" => {
                let key = v.as_str().ok_or("Baustoffschlüssel fehlt.")?;
                let m = material::System::ALL
                    .into_iter()
                    .find(|m| m.code() == key)
                    .ok_or("Unbekannter Baustoffschlüssel.")?;
                next.spec.kern_wechseln(m);
            }
            "concrete" => {
                if d.spec.system.is_some() {
                    return Err("Für diesen Wandtyp den Baustoffschlüssel material angeben.".into());
                }
                next.spec
                    .kern_wechseln(if v.as_bool().ok_or("Ungültiger Baustoff.")? {
                        material::System::Reinforced
                    } else {
                        material::System::Masonry
                    });
            }
            _ => {
                let ix = FIELDS
                    .iter()
                    .position(|f| f.0 == k)
                    .ok_or("Unbekannter Parameter.")?;
                if !d.base.window() && (4..=10).contains(&ix) {
                    return Err("Fensterparameter ohne Fenster.".into());
                }
                let n = v.as_f64().ok_or("Zahl erwartet.")?;
                *next.spec.value(ix) = n as f32;
            }
        }
    }
    if next.spec == d.spec {
        return Err("Keine Maße geändert. Einen konkreten Alternativvorschlag ausarbeiten.".into());
    }
    baustoff::check(d, &next.spec)?;
    next.spec.validate(&next.base)?;
    next.suggested = Some(next.spec.clone());
    Ok(next)
}
/// Anweisung, Angaben und Antwortformat zu einem Entwurf.
fn aufbau(d: &Draft) -> (String, Value, Value) {
    let b = &d.base;
    let mut current = serde_json::to_value(&d.spec).unwrap();
    if let Some(m) = current.as_object_mut() {
        m.remove("system");
        m.remove("concrete");
        m.insert("material".into(), json!(d.spec.material().code()));
    }
    let choices = baustoff::taxonomy();
    let mut limits = serde_json::Map::new();
    for (i, &(k, _, lo, hi)) in FIELDS.iter().enumerate() {
        if !b.window() && (4..=10).contains(&i) {
            current.as_object_mut().unwrap().remove(k);
            continue;
        }
        limits.insert(k.into(), json!([lo, hi]));
    }
    let task = json!({"materialien":choices,"element":b.title(),"width":b.width,"height":b.height,"sill":b.sill,"wall_mm":b.thickness,"wall_height":b.wall_height,"current":current,"cad_eingabegrenzen":limits,"auftrag":d.request});
    let system=format!("{PROMPT} Die CAD-Eingabegrenzen sind rein technisch und werden von der Software geprüft. In reason und check keine Wertebereiche, Normen oder Aussagen über Zulässigkeit nennen. In check eine am Anschluss offene konstruktive Frage stellen, etwa zum Übergang zwischen seitlichem Abschluss und Laibung oder zwischen Sockel und Bodenplatte. Benenne zwei zusammenwirkende Bauteile.");
    let (system, task, format) = if let Some((impact, screed)) = d.plate_order {
        let instructions = "Du bearbeitest einen Bodenaufbau. Übertrage beide Zielmaße aus dem Auftrag in set als Zahlen in mm. impact ist die Trittschalldämmung, screed der Estrich. reason beschreibt kurz die konkrete Änderung. Stelle in check eine präzise offene Frage zum Höhenanschluss, etwa an die Türschwelle. Keine Normen, Zusagen oder erfundenen Nachweise. Antworte auf Deutsch als JSON mit den drei Feldern set, reason und check.".to_owned();
        let input = json!({"auftrag":d.request,"bestand_mm":{"impact":d.spec.impact,"screed":d.spec.screed,"Belag":d.spec.finish,"Tragplatte":d.spec.slab},"ziel_mm":{"Trittschalldämmung":impact,"Estrich":screed}});
        let schema = json!({"type":"object","properties":{
            "set":{"type":"object","properties":{"impact":{"type":"number"},"screed":{"type":"number"}},"required":["impact","screed"],"additionalProperties":false},
            "reason":{"type":"string"},"check":{"type":"string"}},
            "required":["set","reason","check"],"additionalProperties":false});
        (
            instructions,
            input,
            json!({"type":"json_schema","json_schema":{"name":"Bodenaufbau","strict":true,"schema":schema}}),
        )
    } else if !b.window() {
        ("Erstelle einen CAD-Vorschlag für eine Wand und ihren Bodenanschluss. Antworte auf Deutsch nur als JSON-Objekt mit set (geänderte Parameter aus current in mm), reason (ein kurzer Satz zur Änderung), check (eine offene konstruktive Frage zum Anschluss zweier Bauteile). impact ist Trittschalldämmung, finish der Belag, screed der Estrich, slab die Betonplatte, perimeter die Sockeldämmung, ground die Geländetiefe unter OK FFB. Beachte den Auftrag. Wanddicke und Material nur auf Wunsch ändern. Der Dämmstoff und die Tragschicht haben getrennte Felder. Für die Tragschicht material als Schlüssel aus materialien verwenden und core für ihre Dicke. Für Holzfaser unbedingt wood=true setzen, für Mineralwolle wood=false. insulation ist nur die Dämmstärke. Außenputz heißt outside, Innenputz inside. Keine Normen, Eingabegrenzen oder erfundenen Nachweise nennen.".to_owned(),task,json!({"type":"json_object"}))
    } else {
        (system, task, json!({"type":"json_object"}))
    };
    (system, task, format)
}
/// KI-15 · Dieselbe Anfrage mit festem Antwortformat für den Koordinator. Er
/// sendet sie auf dem Weg aus „KI und Konto“.
pub(crate) fn anfrage(d: &Draft, hinweis: Option<&str>) -> Value {
    let (system, task, _) = aufbau(d);
    let mut werte = serde_json::Map::new();
    for (i, &(k, ..)) in FIELDS.iter().enumerate() {
        if d.base.window() || !(4..=10).contains(&i) {
            werte.insert(k.into(), json!({"type": "number"}));
        }
    }
    werte.insert("wood".into(), json!({"type": "boolean"}));
    werte.insert("material".into(), json!({"type": "string", "enum": material::System::ALL.map(|s| s.code())}));
    let schema = json!({"type": "object", "additionalProperties": false, "required": ["set", "reason", "check"], "properties": {
        "set": {"type": "object", "additionalProperties": false, "properties": werte},
        "reason": {"type": "string"}, "check": {"type": "string"}}});
    let nutzer = hinweis.map_or(task.to_string(), |h| format!("{task}\nKorrektur nötig. {h}"));
    json!({"model": "auswahl", "temperature": 0.0, "max_tokens": 450, "stream": false,
        "response_format": {"type": "json_schema", "json_schema": {"name": "Konstruktionsdetail", "strict": true, "schema": schema}},
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": nutzer}]})
}
pub fn request(port: u16, model: &str, d: &Draft) -> Result<Draft, String> {
    let until = Instant::now() + Duration::from_secs(300);
    let model = if model.is_empty() {
        http(port, None, until)?["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell verfügbar.")?
            .to_owned()
    } else {
        model.to_owned()
    };
    let (system, task, format) = aufbau(d);
    let mut feedback = String::new();
    for _ in 0..2 {
        let body = json!({"model":model,"temperature":0.0,"max_tokens":450,"stream":false,"response_format":format,"messages":[{"role":"system","content":system},{"role":"user","content":format!("{task}\n{feedback}")}]});
        let result = http(port, Some(&body), until)?;
        let answer = result["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("Lokale Modellantwort fehlt.")?;
        match parse(d, answer) {
            Ok(next) => return Ok(next),
            Err(e) => feedback = format!("Korrektur nötig. {e}"),
        }
    }
    Err(feedback)
}
pub fn probe() -> Result<Value, String> {
    let start = Instant::now();
    let doc = crate::beispiel::haus();
    let book = Book::default();
    let b = Basis::read(&doc, 18).unwrap();
    let mut d = Draft::new(&book, b);
    d.request = WINDOW.into();
    let server = crate::lokal::Backend::launch()?;
    let (port, model) = server.connection();
    let p = request(port, &model, &d)?;
    let (d2, book2) = p.checked(&doc, &book)?;
    if p.spec.slope != 6. || p.spec.projection != 60. || doc != d2 {
        return Err(format!("Maßauftrag nicht eingehalten. {:?}", p.changes()));
    }
    Ok(json!({"sekunden":start.elapsed().as_secs(),"bericht":book2.history.last()}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn floor_request_rejects_missing_extra_and_incorrect_fields() {
        let doc = crate::beispiel::haus();
        let mut d = Draft::new(&Book::default(), Basis::read(&doc, 6).unwrap());
        d.plate_order = Some((40., 65.));
        let try_set =
            |set: Value| parse(&d, &json!({"set":set,"reason":"A","check":"B"}).to_string());
        assert!(try_set(json!({"impact":40,"screed":65})).is_ok());
        for set in [
            json!({"impact":40}),
            json!({"projection":50}),
            json!({"impact":40,"screed":65,"slab":250}),
            json!({"impact":65,"screed":40}),
        ] {
            assert!(try_set(set).is_err());
        }
    }
    #[test]
    fn proposal_changes_fields_only() {
        let doc = crate::beispiel::haus();
        let b = Book::default();
        let d = Draft::new(&b, Basis::read(&doc, 18).unwrap());
        let next = parse(&d, r#"{"set":{"projection":57},"reason":"A","check":"B"}"#).unwrap();
        assert_eq!(next.spec.projection, 57.);
        assert_eq!(next.spec.total(), 360.);
        for k in ["recess", "file", "op"] {
            assert!(parse(
                &d,
                &json!({"set":{k:9999},"reason":"A","check":"B"}).to_string()
            )
            .is_err())
        }
    }
}
