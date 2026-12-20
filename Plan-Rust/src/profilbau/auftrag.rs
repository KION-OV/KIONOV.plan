//! Das Sprachmodell darf nur auf vorhandene Maßangaben zeigen.
//! Bauteil, Querschnitt und Leitweg bleiben im lokalen Modell.
use super::*;
use crate::lokal::Backend;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
pub(super) const LIVE:&str="Für den schrägen Auszug brauche ich eine Höhe von 320 mm. Die Unterkante soll bei −80 mm liegen. Verschiebe das obere Profil in X um 120 mm und in Y um 35 mm.";
pub(super) fn example(m: Motion) -> &'static str {
    match m{
 Motion::Extrude{..}=>"Extrusion Höhe 320 mm, Unterkante −80 mm, X 120 mm, Y 35 mm",
 Motion::Revolve{..}=>"Drehung Winkel 240°, Innenradius 1250 mm, Achse X 5400 mm, Achse Y 4200 mm, Start 25°, Unterkante 450 mm",
 Motion::Sweep{..}=>"Profilführung Versatz 120 mm, Unterkante 630 mm"
}
}
fn mode(v: &str) -> Option<usize> {
    match v {
        "extrusion" | "estrusione" => Some(0),
        "drehung" | "rotazione" => Some(1),
        "profilführung" | "guida" => Some(2),
        _ => None,
    }
}
pub(crate) fn recognizes(s: &str) -> bool {
    s.split_whitespace()
        .next()
        .is_some_and(|k| mode(&k.to_lowercase()).is_some())
}
pub(super) fn procedure(s: &str) -> Option<usize> {
    mode(&s.split_whitespace().next()?.to_lowercase())
}
const KEYS: [&str; 8] = [
    "unterkante",
    "hoehe",
    "x",
    "y",
    "innenradius",
    "startwinkel",
    "drehwinkel",
    "versatz",
];
const HELP: &str =
    "Maße mit mm und Winkel in Grad angeben. Der Beispieltext zeigt die Reihenfolge.";
fn field(v: &str) -> Option<usize> {
    match v {
        "unterkante" | "uk" | "base" | "quota" => Some(0),
        "höhe" | "hoehe" | "altezza" => Some(1),
        "x" => Some(2),
        "y" => Some(3),
        "innenradius" | "raggio" => Some(4),
        "start" | "startwinkel" | "inizio" => Some(5),
        "winkel" | "drehwinkel" | "angolo" => Some(6),
        "versatz" | "scarto" => Some(7),
        _ => None,
    }
}
fn allowed(m: Motion) -> [bool; 8] {
    match m {
        Motion::Extrude { .. } => [true, true, true, true, false, false, false, false],
        Motion::Revolve { .. } => [true, false, true, true, true, true, true, false],
        Motion::Sweep { .. } => [true, false, false, false, false, false, false, true],
    }
}
#[derive(Debug, Clone)]
pub(super) struct Measure {
    pub raw: f64,
    pub deg: bool,
    pub before: Vec<String>,
}
pub(super) fn measures(s: &str) -> R<Vec<Measure>> {
    if s.trim().is_empty()
        || s.len() > 2048
        || s.chars().any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(HELP.into());
    }
    let norm = s.to_lowercase().replace('−', "-");
    let mut rest = norm.as_str();
    let mut out = vec![];
    let mut tokens = Vec::<String>::new();
    while !rest.is_empty() {
        rest = rest
            .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | ';' | ':'));
        if rest.is_empty() {
            break;
        }
        let c = rest.chars().next().unwrap();
        if c.is_alphabetic() {
            let n = rest
                .find(|q: char| !q.is_alphabetic())
                .unwrap_or(rest.len());
            let word = &rest[..n];
            if matches!(
                word,
                "löschen"
                    | "loeschen"
                    | "lösche"
                    | "entferne"
                    | "entfernen"
                    | "abreißen"
                    | "nein"
                    | "nicht"
                    | "verschicken"
                    | "senden"
                    | "abbruch"
                    | "cancella"
                    | "rimuovi"
                    | "non"
                    | "invia"
                    | "delete"
                    | "minus"
                    | "meno"
                    | "plus"
                    | "più"
                    | "mm"
                    | "m"
                    | "cm"
                    | "grad"
                    | "gradi"
            ) {
                return Err("Nur positive oder mit Vorzeichen bezifferte Maße eingeben. Andere Aufgaben getrennt bearbeiten.".into());
            }
            tokens.push(word.into());
            rest = &rest[n..];
            continue;
        }
        let bytes = rest.as_bytes();
        let mut n = usize::from(c == '-' || c == '+');
        if n >= bytes.len() || !bytes[n].is_ascii_digit() {
            return Err(HELP.into());
        }
        while n < bytes.len() && bytes[n].is_ascii_digit() {
            n += 1
        }
        if n + 1 < bytes.len()
            && (bytes[n] == b'.' || bytes[n] == b',')
            && bytes[n + 1].is_ascii_digit()
        {
            n += 1;
            while n < bytes.len() && bytes[n].is_ascii_digit() {
                n += 1
            }
        }
        let val = rest[..n]
            .replace(',', ".")
            .parse::<f64>()
            .map_err(|_| HELP)?;
        if !val.is_finite() || val.abs() > 1e9 || out.len() >= 8 {
            return Err("Zu viele oder zu große Maßangaben.".into());
        }
        rest = rest[n..].trim_start();
        let Some((unit, deg)) = [
            ("millimeter", false),
            ("millimetri", false),
            ("mm", false),
            ("gradi", true),
            ("grad", true),
            ("°", true),
        ]
        .into_iter()
        .find(|(u, _)| rest.starts_with(u)) else {
            return Err(HELP.into());
        };
        rest = &rest[unit.len()..];
        if rest.starts_with(|c: char| !matches!(c, ',' | '.' | ';' | ':') && !c.is_whitespace()) {
            return Err(HELP.into());
        }
        out.push(Measure {
            raw: val,
            deg,
            before: std::mem::take(&mut tokens),
        });
    }
    if out.is_empty()
        || !tokens.is_empty()
            && tokens.iter().any(|w| {
                !matches!(
                    w.as_str(),
                    "liegen"
                        | "sein"
                        | "betragen"
                        | "hoch"
                        | "spostare"
                        | "setzen"
                        | "verschieben"
                        | "bitte"
                )
            })
    {
        return Err(HELP.into());
    }
    Ok(out)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Origin {
    pub task: String,
    pub model: Option<String>,
    pub original: Form,
    pub request: Form,
    pub numbers: [u8; 8],
}
fn direct_assignment(s: &str, m: Motion) -> R<[u8; 8]> {
    let mut indices = [0u8; 8];
    for (k, mut v) in measures(s)?.into_iter().enumerate() {
        if k == 0 && !v.before.is_empty() {
            if let Some(i) = mode(&v.before[0]) {
                if i != match m {
                    Motion::Extrude { .. } => 0,
                    Motion::Revolve { .. } => 1,
                    Motion::Sweep { .. } => 2,
                } {
                    return Err("Zuerst das Verfahren aus dem Auftrag auswählen.".into());
                }
                v.before.remove(0);
            }
        }
        v.before
            .retain(|w| !matches!(w.as_str(), "mit" | "und" | "achse" | "asse" | "e" | "con"));
        if v.before.len() != 1 {
            return Err(HELP.into());
        }
        let j = field(&v.before[0]).ok_or(HELP)?;
        if indices[j] != 0 {
            return Err("Jedes Maß nur einmal angeben.".into());
        }
        indices[j] = (k + 1) as u8
    }
    Ok(indices)
}
fn assign(original: Form, task: &str, order: [u8; 8]) -> R<Form> {
    let v = measures(task)?;
    let ok = allowed(original.motion);
    let mut used = vec![false; v.len()];
    let mut form = original;
    for (i, n) in order.into_iter().enumerate() {
        if n == 0 {
            continue;
        }
        let k = n as usize - 1;
        if k >= v.len() || !ok[i] || used[k] {
            return Err("Unvollständige oder doppelte Zuordnung der Maße.".into());
        }
        used[k] = true;
        let val = &v[k];
        if val.deg != matches!(i, 5 | 6) {
            return Err("Die Einheiten des Auftrags stimmen nicht zum Verfahren.".into());
        }
        let named: Vec<usize> = val.before.iter().filter_map(|s| field(s)).collect();
        if named.len() == 1 && named[0] != i {
            return Err("Die Zuordnung widerspricht einem benannten Maß.".into());
        }
        let n = if val.deg {
            val.raw.to_radians()
        } else {
            val.raw / 1000.
        };
        if i == 0 {
            form.base = n;
            continue;
        }
        match &mut form.motion {
            Motion::Extrude { height, offset } => match i {
                1 => *height = n,
                2 => offset.x = n,
                3 => offset.y = n,
                _ => return Err(HELP.into()),
            },
            Motion::Revolve {
                axis,
                inner,
                start,
                angle,
            } => match i {
                2 => axis.x = n,
                3 => axis.y = n,
                4 => *inner = n,
                5 => *start = n,
                6 => *angle = n,
                _ => return Err(HELP.into()),
            },
            Motion::Sweep { offset } => *offset = n,
        }
    }
    if used.contains(&false) {
        return Err("Mindestens ein Maß wurde ausgelassen.".into());
    }
    if form == original {
        return Err("Der Auftrag ändert kein Maß.".into());
    }
    Ok(form)
}
impl Origin {
    pub fn check(&self) -> R<()> {
        if self.model.as_ref().is_some_and(|m| {
            m.trim().is_empty() || m.len() > 200 || m.chars().any(char::is_control)
        }) {
            return Err("Modellkennung ungültig.".into());
        }
        let direct = direct_assignment(&self.task, self.original.motion);
        if (self.model.is_none() && direct.is_err())
            || direct.is_ok_and(|v| v != self.numbers)
            || assign(self.original, &self.task, self.numbers)? != self.request
        {
            return Err("Der Auftrag stimmt nicht mit den gespeicherten Maßen überein.".into());
        }
        Ok(())
    }
}
pub(super) fn direct(task: &str, base: Form) -> R<Origin> {
    let numbers = direct_assignment(task, base.motion)?;
    let v = Origin {
        task: task.to_owned(),
        model: None,
        original: base,
        request: assign(base, task, numbers)?,
        numbers,
    };
    v.check()?;
    Ok(v)
}
pub(super) fn request(s: &str, model: &str, m: Motion) -> R<Value> {
    let values = measures(s)?;
    let active = allowed(m);
    let mut props = serde_json::Map::new();
    for (i, name) in KEYS.iter().enumerate() {
        props.insert(
            (*name).into(),
            json!({"type":"integer","minimum":0,"maximum":if active[i]{values.len()}else{0}}),
        );
    }
    let schema = json!({"name":"Koerpermasse","strict":true,"schema":{"type":"object","properties":props,"additionalProperties":false,"required":KEYS}});
    let role="Ordne aus einem deutschen oder italienischen Auftrag die nummerierten Maße den passenden Schlüsseln zu. Antworte mit der Positionsnummer 1, 2 usw., niemals mit dem Wert. Jede Positionsnummer genau einmal zuweisen. 0 bedeutet unverändert. x und y sind bei der Extrusion der seitliche Versatz des oberen Profils, bei der Drehung die Lage der Achse. Bei Unklarheit, Widerspruch oder anderen Aufgaben alle Indizes 0. Nur JSON.";
    let list = values
        .iter()
        .enumerate()
        .map(|(i, q)| {
            format!(
                "{} = {} {}",
                i + 1,
                q.raw,
                if q.deg { "Grad" } else { "mm" }
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let input = format!("{} · {list}\n{s}", label(m));
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":250,"stream":false,
   "response_format":{"type":"json_schema","json_schema":schema},
   "messages":[{"role":"system","content":role},{"role":"user","content":input}]}),
    )
}
fn answer(task: &str, model: String, data: &Value, base: Form) -> R<Origin> {
    let msg = &data["choices"][0];
    if msg["finish_reason"] != "stop" {
        return Err("Modellantwort ist unvollständig.".into());
    }
    let body = msg["message"]["content"]
        .as_str()
        .filter(|v| v.len() <= 4096)
        .ok_or("Das Modell lieferte keine gültige Zuordnung.")?;
    // Serde lehnt doppelte oder fehlende Schlüssel in einem benannten Struct ab.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Assignment {
        unterkante: u8,
        hoehe: u8,
        x: u8,
        y: u8,
        innenradius: u8,
        startwinkel: u8,
        drehwinkel: u8,
        versatz: u8,
    }
    let a: Assignment =
        serde_json::from_str(body).map_err(|_| "Antwort enthält kein vollständiges Maßschema.")?;
    let numbers = [
        a.unterkante,
        a.hoehe,
        a.x,
        a.y,
        a.innenradius,
        a.startwinkel,
        a.drehwinkel,
        a.versatz,
    ];
    let v = Origin {
        task: task.into(),
        model: Some(model),
        original: base,
        request: assign(base, task, numbers)?,
        numbers,
    };
    v.check()?;
    Ok(v)
}
pub(super) fn local(
    base: Form,
    server: Option<Arc<Backend>>,
    text: String,
    stop: &std::sync::atomic::AtomicBool,
) -> R<(Arc<Backend>, Origin)> {
    measures(&text)?;
    let backend = if let Some(v) = server {
        v
    } else {
        Arc::new(Backend::launch()?)
    };
    let (port, mut model) = backend.connection();
    let deadline = Instant::now() + Duration::from_secs(360);
    let cancel = || {
        if stop.load(std::sync::atomic::Ordering::Acquire) {
            Err("Auftrag verworfen.".to_string())
        } else {
            Ok(())
        }
    };
    cancel()?;
    if model.is_empty() {
        let catalog = crate::agent::http(port, None, deadline)?;
        model = catalog["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell.")?
            .to_owned()
    }
    let body = request(&text, &model, base.motion)?;
    cancel()?;
    let response = crate::agent::http(port, Some(&body), deadline)?;
    cancel()?;
    Ok((backend, answer(&text, model, &response, base)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn initial() -> Form {
        Form {
            base: 0.,
            motion: Motion::Extrude {
                height: 0.2,
                offset: p(0., 0.),
            },
        }
    }
    #[test]
    fn indices_statt_freie_zahlen() {
        let b = initial();
        let d = direct(example(b.motion), b).unwrap();
        let data = |v: &str| json!({"choices":[{"finish_reason":"stop","message":{"content":v}}]});
        let s = r#"{"unterkante":2,"hoehe":1,"x":3,"y":4,"innenradius":0,"startwinkel":0,"drehwinkel":0,"versatz":0}"#;
        let a = answer(LIVE, "Prüfung".into(), &data(s), b).unwrap();
        assert_eq!(a.request, d.request);
        assert_eq!(a.request.base, -0.08);
        for bad in [
            s.replace(":3", ":4"),
            s.replace(":4", ":5"),
            s.replace(":2", ":0"),
            s.replace(":3", ":1"),
            s.replace(":3", ":9"),
            s.replace(":3", ":4").replace("\"y\":4", "\"y\":3"),
            s.replace(":1", ":320"),
        ] {
            assert!(answer(LIVE, "Prüfung".into(), &data(&bad), b).is_err())
        }
        let j = request(LIVE, "nur hier", b.motion).unwrap();
        assert_eq!(
            j["response_format"]["json_schema"]["schema"]["properties"]["innenradius"]["maximum"],
            0
        );
        assert!(!j.to_string().contains(".kplan"))
    }
    #[test]
    fn direkte_massangaben() {
        let b = initial();
        for txt in [
            "Höhe 0,7 m",
            "Höhe 200 mm",
            "Höhe 220 mm nicht übernehmen",
            "Höhe 33 mm X 20 mm X 5 mm",
            "Drehung Höhe 220 mm",
            "Höhe 210 mm Y 30°",
            "Höhe - 80 mm",
            "Höhe 2e3 mm",
            "Höhe 20 mm und Wand entfernen",
            "Höhe 210 mm und Y",
            "Höhe 30 mm plus 200 mm",
        ] {
            assert!(direct(txt, b).is_err(), "{txt}")
        }
        let a = direct("Estrusione altezza 350,25 mm con quota −20 mm", b).unwrap();
        assert_eq!(a.request.base, -0.02);
        assert!(
            matches!(a.request.motion,Motion::Extrude{height,..}if (height-0.35025).abs()<1e-12)
        )
    }
}
