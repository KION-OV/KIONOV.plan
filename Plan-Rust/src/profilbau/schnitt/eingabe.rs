//! Aufträge dürfen die ausgewählten Körper weder ersetzen noch erweitern.
//! Die KI ordnet nur vorhandene Maßnummern zu. Die Lage prüft der Rust-Kern.
use super::super::auftrag::measures;
use super::*;
use crate::lokal::Backend;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

pub(super) const EXAMPLE: &str = "Schacht abziehen, X 240 mm, Y −80 mm, Z 0 mm";
pub(super) const LIVE:&str="Ziehe den Schacht von den gewählten Decken ab. Setze den Versatz in der Höhe auf 0 mm, waagrecht auf 240 mm und in der zweiten Grundrissrichtung auf −80 mm.";
const HELP: &str =
    "Verfahren und Versatz in mm eingeben, etwa „Schacht abziehen, X 240 mm, Y −80 mm, Z 0 mm“.";
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Order {
    pub task: String,
    pub model: Option<String>,
    pub operation: Operation,
    pub initial: Position,
    pub offset: Position,
    pub numbers: [u8; 3],
}
pub(crate) fn recognizes(s: &str) -> bool {
    let t = s.to_lowercase();
    [
        "schacht",
        "profilkörper",
        "cavedio",
        "solidi",
        "durchbruch",
        "aussparung",
        "werkzeugkörper",
    ]
    .iter()
    .any(|q| t.contains(q))
        && operation(&t).is_ok()
}
fn operation(s: &str) -> R<Operation> {
    let s = s.to_lowercase();
    let mut op = None;
    let words = s.split(|c: char| !c.is_alphabetic()).collect::<Vec<_>>();
    for word in &words {
        let mode = match *word {
            "abziehen" | "aussparen" | "subtrahieren" | "differenz" | "sottrai" | "sottrarre"
            | "sottrazione" => Operation::Difference,
            "ziehe" if words.contains(&"ab") => Operation::Difference,
            "vereinigen" | "vereinige" | "unisci" | "unire" | "vereinigung" => Operation::Union,
            "schnittmenge" | "intersezione" | "interseca" => Operation::Intersection,
            "oder" | "senza" | "nicht" | "kein" | "ohne" | "außer" | "ungefähr" | "circa"
            | "löschen" | "versenden" | "abbruch" | "senden" | "entfernen" | "rimuovi" | "non"
            | "cancella" | "invia" => return Err(HELP.into()),
            _ => continue,
        };
        if op.replace(mode).is_some() {
            return Err("Genau ein Verfahren pro Auftrag angeben.".into());
        }
    }
    op.ok_or_else(|| HELP.into())
}
fn axis(v: &str, explicit: bool) -> Option<usize> {
    Some(match v {
        "x" | "dx" => 0,
        "y" | "dy" => 1,
        "z" | "dz" => 2,
        _ if explicit => return None,
        "waagrecht" | "waagerecht" | "horizontal" | "orizzontale" => 0,
        "grundrissrichtung" | "ordinata" => 1,
        "höhenversatz" | "höhe" | "hoehe" | "quota" | "verticale" => 2,
        _ => return None,
    })
}
fn hints(tags: &[String], explicit: bool) -> R<Option<usize>> {
    let v = tags
        .iter()
        .filter_map(|s| axis(s, explicit))
        .collect::<Vec<_>>();
    if v.len() > 1 {
        return Err("Jeder Achse genau ein Maß zuordnen.".into());
    }
    Ok(v.first().copied())
}
impl Order {
    pub fn from(task: &str, initial: Position, model: Option<String>, numbers: [u8; 3]) -> R<Self> {
        let operation = operation(task)?;
        let m = measures(task)?;
        if m.len() > 3 || m.iter().any(|q| q.deg) {
            return Err(HELP.into());
        }
        let mut offset = initial;
        let mut used = BTreeSet::new();
        for (k, i) in numbers.into_iter().enumerate() {
            if i == 0 {
                continue;
            }
            let q = m.get(i as usize - 1).ok_or("Das genannte Maß fehlt.")?;
            if !used.insert(i) || hints(&q.before, false)?.is_some_and(|j| j != k) {
                return Err("Maß doppelt zugeordnet oder die Richtung stimmt nicht. Bitte X, Y und Z prüfen.".into());
            }
            offset[k] = q.raw / 1000.;
        }
        if used.len() != m.len()
            || offset
                .iter()
                .chain(initial.iter())
                .any(|x| !(x.abs() <= 1_000_000.))
        {
            return Err("Es bleiben ungeklärte Maße. Versatz einzeln prüfen.".into());
        }
        if model.as_ref().is_some_and(|s| {
            s.trim().is_empty() || s.len() > 192 || s.chars().any(char::is_control)
        }) {
            return Err("Modellname ungültig.".into());
        }
        Ok(Self {
            task: task.into(),
            operation,
            model,
            numbers,
            offset,
            initial,
        })
    }
    pub fn validate(&self) -> R<()> {
        if *self != Self::from(&self.task, self.initial, self.model.clone(), self.numbers)? {
            return Err("Der gespeicherte Auftrag ergibt einen anderen Versatz.".into());
        }
        Ok(())
    }
    pub fn direct(s: &str, initial: Position) -> R<Self> {
        let mut indices = [0; 3];
        for (i, q) in measures(s)?.iter().enumerate() {
            let k = hints(&q.before, true)?
                .ok_or("X, Y oder Z vor das Maß setzen oder die lokale KI beauftragen.")?;
            if indices[k] != 0 {
                return Err("Zwei Maße für dieselbe Richtung.".into());
            }
            indices[k] = (i + 1) as u8
        }
        Self::from(s, initial, None, indices)
    }
    pub fn describe(&self) -> String {
        format!("{} · Δ {}", caption(self.operation), vector(self.offset))
    }
    pub fn explain(&self) -> Vec<String> {
        self.numbers
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                let k = ["X", "Y", "Z"][i];
                if n == 0 {
                    format!("{k} · bisheriger Wert")
                } else {
                    format!("{k} · Angabe {n} · {} mm", f(self.offset[i] * 1000., 5))
                }
            })
            .collect()
    }
}
pub(super) fn request(s: &str, model: &str) -> R<Value> {
    operation(s)?;
    let m = measures(s)?;
    if m.len() != 3 || m.iter().any(|q| q.deg) {
        return Err("Für die freie Zuordnung drei Längen in mm nennen.".into());
    }
    let list = m
        .iter()
        .enumerate()
        .map(|(i, q)| format!("Nummer {} = {} mm", i + 1, f(q.raw, 6)))
        .collect::<Vec<_>>()
        .join("\n");
    let keys = ["x", "y", "z"];
    let opts = json!({"type":"integer","enum":[0,1,2,3]});
    let schema = json!({"name":"Versatz","strict":true,"schema":{"type":"object","properties":{"x":opts,"y":opts,"z":opts},"additionalProperties":false,"required":keys}});
    let role="Ordne die drei nummerierten Maßangaben eines CAD-Auftrags den Achsen zu. x ist die waagrechte erste Grundrissrichtung, y die zweite Grundrissrichtung, z die Höhenlage. Gib für jede Achse die Nummer der passenden Angabe als JSON aus. Auch ein Nullmaß hat eine Nummer. Jede Nummer genau einmal. Bei Unklarheit sind alle Antworten 0.";
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":250,"stream":false,
       "response_format":{"type":"json_schema","json_schema":schema},
       "messages":[{"role":"system","content":role},{"role":"user","content":format!("{s}\n\n{list}\n\nWelche Nummer gehört zu welcher Achse?")}]}),
    )
}
pub(super) fn answer(s: &str, model: String, data: &Value, initial: Position) -> R<Order> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Positions {
        x: u8,
        y: u8,
        z: u8,
    }
    let item = &data["choices"][0];
    if item["finish_reason"] != "stop" {
        return Err("Unvollständige Modellantwort.".into());
    }
    let text = item["message"]["content"]
        .as_str()
        .filter(|v| v.len() <= 1024)
        .ok_or("Keine eindeutige Antwort.")?;
    let q: Positions = serde_json::from_str(text)
        .map_err(|_| "Erwartet werden nur drei Maßnummern für X, Y und Z.")?;
    Order::from(s, initial, Some(model), [q.x, q.y, q.z])
}
pub(super) fn local(
    server: Option<Arc<Backend>>,
    text: String,
    initial: Position,
    stop: &AtomicBool,
) -> R<(Arc<Backend>, Order)> {
    request(&text, "local")?;
    let cancel = || {
        if stop.load(Ordering::Acquire) {
            Err("Auftrag verworfen.".to_owned())
        } else {
            Ok(())
        }
    };
    cancel()?;
    let backend = if let Some(v) = server {
        v
    } else {
        Arc::new(Backend::launch()?)
    };
    let (port, mut model) = backend.connection();
    let deadline = Instant::now() + Duration::from_secs(360);
    cancel()?;
    if model.is_empty() {
        let catalog = crate::agent::http(port, None, deadline)?;
        model = catalog["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell.")?
            .to_owned()
    }
    let body = request(&text, &model)?;
    cancel()?;
    let response = crate::agent::http(port, Some(&body), deadline)?;
    cancel()?;
    Ok((backend, answer(&text, model, &response, initial)?))
}
