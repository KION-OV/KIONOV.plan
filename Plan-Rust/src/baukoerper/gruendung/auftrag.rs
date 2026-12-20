use super::*;
use crate::lokal::Backend;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

pub(super) const EXAMPLE: &str =
    "Streifenfundament Breite 70 cm, Anfangshöhe 50 cm, ab 2,40 m Gesamthöhe 75 cm";
pub(super) const LIVE:&str="Am Anfang braucht das Streifenfundament eine Höhe von 50 cm. Vom Anfang bis zum Sprung sind es 2,40 m. Danach soll der ganze Querschnitt 75 cm hoch sein. Die Breite soll über die ganze Strecke 70 cm betragen.";
const GUIDE:&str="Absolute Maße mit mm, cm oder m angeben. Zum Beispiel „Breite 70 cm, Anfangshöhe 50 cm, ab 2,40 m Gesamthöhe 75 cm“.";
pub(crate) fn recognizes(s: &str) -> bool {
    let t = s.to_lowercase();
    [
        "streifenfundament",
        "einzelfundament",
        "gründung",
        "fundamentbreite",
        "fondazione continua",
        "plinto",
    ]
    .iter()
    .any(|q| t.contains(q))
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Order {
    pub task: String,
    pub by: Option<String>,
    pub before: Footing,
    pub after: Footing,
    pub numbers: [u8; 4],
    pub values: Vec<f64>,
}
fn spoken(raw: &str) -> R<Vec<(f64, Option<usize>)>> {
    if raw.trim().is_empty()
        || raw.len() > 2048
        || raw.chars().any(|q| {
            q.is_control() && !q.is_whitespace()
                || matches!(
                    q,
                    '-' | '−' | '+' | '%' | '#' | '/' | '*' | '⁄' | '×' | '³' | '²'
                )
        })
    {
        return Err(GUIDE.into());
    }
    let lower = raw.to_lowercase();
    let mut line = String::new();
    let chars = lower.chars().collect::<Vec<_>>();
    for (i, &c) in chars.iter().enumerate() {
        let is_num = |n: usize| chars.get(n).is_some_and(char::is_ascii_digit);
        let last = i.checked_sub(1).is_some_and(is_num);
        if matches!(c, '.' | ',') && is_num(i + 1) {
            if !last {
                return Err(GUIDE.into());
            }
            line.push('.');
            continue;
        }
        if c.is_ascii_digit() {
            if i > 0 && chars[i - 1].is_alphabetic() {
                return Err(GUIDE.into());
            }
            line.push(c);
        } else if c.is_alphabetic() {
            if last {
                line.push(' ')
            }
            line.push(c);
        } else if c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '!' | '?') {
            line.push(' ')
        } else {
            return Err(GUIDE.into());
        }
    }
    let parts: Vec<_> = line.split_whitespace().collect();
    let mut i = 0;
    let mut values = vec![];
    let mut next = None;
    while i < parts.len() {
        let s = parts[i];
        i += 1;
        if s.as_bytes()[0].is_ascii_digit() {
            let v = s.parse::<f64>().map_err(|_| GUIDE)?;
            let scale = match parts.get(i).copied() {
                Some("mm" | "millimeter" | "millimetri") => 0.001,
                Some("cm" | "zentimeter" | "centimetri") => 0.01,
                Some("m" | "meter" | "metri") => 1.,
                _ => return Err(GUIDE.into()),
            };
            let mm = (v * scale * 1000.).round();
            if !(1.0..=5000000.).contains(&mm) || (v * scale * 1000. - mm).abs() > 1e-6 {
                return Err(GUIDE.into());
            }
            values.push((mm / 1000., next.take()));
            i += 1;
            continue;
        }
        let hint=match s{
            "breite"|"fundamentbreite"|"larghezza"=>Some(0),
            "anfangshöhe"|"anfangshoehe"|"anfangsmaß"|"altezzainiziale"=>Some(1),
            "station"|"ab"|"stazione"=>Some(2),
            "gesamthöhe"|"gesamthoehe"|"endhöhe"|"altezzafinale"=>Some(3),
            "tiefer"|"höher"|"zusätzlich"|"mehr"|"weniger"|"mindestens"|"höchstens"|"etwa"|"plus"|"minus"|"nicht"|"oder"|"löschen"|"entfernen"|"rückgängig"|"abbrechen"|"ohne"|"um"|"zwischen"|"non"|"più"|"meno"|"cancella"=>return Err("Nur eindeutige absolute Maße verwenden. Löschungen und relative Änderungen bleiben der manuellen Bearbeitung vorbehalten.".into()),
            _=>None
        };
        if let Some(idx) = hint {
            if next.replace(idx).is_some() {
                return Err(GUIDE.into());
            }
        }
    }
    if next.is_some() || values.is_empty() || values.len() > 4 {
        return Err(GUIDE.into());
    }
    Ok(values)
}
impl Order {
    fn build(text: &str, before: Footing, by: Option<String>, numbers: [u8; 4]) -> R<Self> {
        let fields = spoken(text)?;
        let mut used = BTreeSet::new();
        let mut fields_by_id = [None; 4];
        for (i, slot) in numbers.into_iter().enumerate() {
            if slot == 0 {
                continue;
            }
            let &(v, tag) = fields
                .get(slot as usize - 1)
                .ok_or("Das Modell hat eine unbekannte Maßnummer gewählt.")?;
            if !used.insert(slot) || tag.is_some_and(|k| k != i) {
                return Err("Maßzuordnung passt nicht zum Text. Den Auftrag präzisieren.".into());
            }
            fields_by_id[i] = Some(v)
        }
        if used.len() != fields.len() {
            return Err("Die Zuordnung erfasst nicht alle Maße.".into());
        }
        let mut after = before.clone();
        let [w, d, x, h] = fields_by_id;
        if let Some(n) = w {
            after.width = n
        }
        if let Some(n) = d {
            after.depth = n
        }
        match (x, h) {
            (Some(at), Some(depth)) => {
                if let Some(s) = after.steps.iter_mut().find(|q| (q.at - at).abs() < EPS) {
                    s.depth = depth
                } else {
                    after.steps.push(Step { at, depth });
                    after.steps.sort_by(|a, b| a.at.total_cmp(&b.at));
                }
            }
            (None, None) => (),
            _ => return Err("Eine Stufe braucht Station und neue Gesamthöhe.".into()),
        }
        after.check()?;
        if after == before {
            return Err("Die angegebenen Maße sind bereits vorhanden.".into());
        }
        Ok(Self {
            task: text.into(),
            by,
            before,
            after,
            numbers,
            values: fields.into_iter().map(|q| q.0).collect(),
        })
    }
    pub fn direct(text: &str, prior: Footing) -> R<Self> {
        let words = text.to_lowercase();
        let allowed = [
            "streifenfundament",
            "einzelfundament",
            "fundamentbreite",
            "breite",
            "anfangshöhe",
            "anfangshoehe",
            "anfangsmaß",
            "station",
            "ab",
            "gesamthöhe",
            "gesamthoehe",
            "endhöhe",
            "mm",
            "cm",
            "m",
            "meter",
            "millimeter",
            "zentimeter",
            "plinto",
            "larghezza",
            "altezzainiziale",
            "stazione",
            "altezzafinale",
            "und",
        ];
        if words
            .split(|c: char| !c.is_alphabetic())
            .any(|q| !q.is_empty() && !allowed.contains(&q))
        {
            return Err(
                "Für frei formulierte Sätze bitte das lokale Modell oder ChatGPT wählen.".into(),
            );
        }
        let mut n = [0; 4];
        for (i, (_, key)) in spoken(text)?.into_iter().enumerate() {
            let k = key.ok_or(GUIDE)?;
            if n[k] != 0 {
                return Err("Dasselbe Feld ist mehrfach angegeben.".into());
            }
            n[k] = (i + 1) as u8
        }
        Self::build(text, prior, None, n)
    }
    pub fn validate(&self) -> R<()> {
        let r = if self.by.is_some() {
            Self::build(
                &self.task,
                self.before.clone(),
                self.by.clone(),
                self.numbers,
            )?
        } else {
            Self::direct(&self.task, self.before.clone())?
        };
        if *self != r {
            return Err("Geänderte Ausgangswerte. Erneut zuordnen.".into());
        }
        Ok(())
    }
    pub fn apply(&self, f: &mut Footing) -> R<()> {
        self.validate()?;
        if f != &self.before {
            return Err("Das gewählte Fundament wurde verändert.".into());
        }
        *f = self.after.clone();
        Ok(())
    }
    pub fn explain(&self) -> String {
        ["Breite", "Anfangshöhe", "Station", "neue Höhe"]
            .into_iter()
            .zip(self.numbers)
            .filter_map(|(name, i)| {
                if i == 0 {
                    return None;
                }
                Some(format!(
                    "{} aus Angabe {}  ·  {:.0} mm",
                    name,
                    i,
                    self.values[i as usize - 1] * 1000.
                ))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
pub(super) fn request(s: &str, model: &str) -> R<Value> {
    let d = spoken(s)?;
    let listing = d
        .iter()
        .enumerate()
        .map(|(i, q)| format!("Nummer {} = {:.0} mm", i + 1, q.0 * 1000.))
        .collect::<Vec<_>>()
        .join("\n");
    let keys = ["breite", "anfang", "station", "danach"];
    let opts = json!({"type":"integer","enum":(0..=d.len()).collect::<Vec<_>>()});
    let schema = json!({"name":"Fundamentstufe","strict":true,"schema":{"type":"object","properties":{
        "breite":opts,"anfang":opts,"station":opts,"danach":opts
    },"additionalProperties":false,"required":keys}});
    let role="Ordne die nummerierten Maße eines Fundaments zu. breite ist die horizontale Breite quer zur Achse. anfang ist die gesamte vertikale Höhe zu Beginn. station ist die horizontale Entfernung ab Achsanfang bis zur Änderung. danach ist die gesamte vertikale Höhe nach dem Sprung. Jedes JSON-Feld erhält ausschließlich die NUMMER einer Angabe, oder 0 wenn sie nicht geändert wird. Jede Nummer genau einmal verwenden. Keine Bemessung, keine Ergänzungen. Bei Unklarheit sind alle Antworten 0.";
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":340,"stream":false,
       "response_format":{"type":"json_schema","json_schema":schema},
       "messages":[{"role":"system","content":role},{"role":"user","content":format!("{s}\n\n{listing}\n\nGib die Maßnummern an.")}]}),
    )
}
pub(super) fn answer(t: &str, model: String, data: &Value, prior: Footing) -> R<Order> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Positions {
        breite: u8,
        anfang: u8,
        station: u8,
        danach: u8,
    }
    let item = &data["choices"][0];
    if item["finish_reason"] != "stop" {
        return Err("Modellantwort ist unvollständig.".into());
    }
    let text = item["message"]["content"]
        .as_str()
        .filter(|v| v.len() <= 1024)
        .ok_or("Keine eindeutige Antwort.")?;
    let v: Positions =
        serde_json::from_str(text).map_err(|_| "Erwartet werden nur die Maßnummern.")?;
    Order::build(
        t,
        prior,
        Some(model),
        [v.breite, v.anfang, v.station, v.danach],
    )
}
pub(super) fn local(
    server: Option<Arc<Backend>>,
    text: String,
    prior: Footing,
    stop: &AtomicBool,
) -> R<(Arc<Backend>, Order)> {
    request(&text, "local")?;
    let check = || {
        if stop.load(Ordering::Acquire) {
            Err("Auftrag verworfen.".to_owned())
        } else {
            Ok(())
        }
    };
    check()?;
    let backend = if let Some(v) = server {
        v
    } else {
        Arc::new(Backend::launch_while(|| !stop.load(Ordering::Acquire))?)
    };
    let (port, mut model) = backend.connection();
    let deadline = Instant::now() + Duration::from_secs(360);
    check()?;
    if model.is_empty() {
        let catalog = crate::agent::http_abortable(port, None, deadline, Some(stop))?;
        model = catalog["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell.")?
            .to_owned()
    }
    let body = request(&text, &model)?;
    check()?;
    let response = crate::agent::http_abortable(port, Some(&body), deadline, Some(stop))?;
    check()?;
    Ok((backend, answer(&text, model, &response, prior)?))
}
