//! Die Wahl von Achsen, Versatz und Abständen folgt dem Auftrag.
//! Bauteilkennungen, Anschlüsse und Kopien gibt das Programm vor.
use super::*;
use crate::lokal::Backend;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
const KEYS: [&str; 8] = ["winkel", "x", "y", "x2", "y2", "dx", "dy", "abstand"];
pub(super) const LIVE:&str="Bitte spiegle meine Auswahl als Kopie. Die Achse soll 87 Grad haben. Der Bezugspunkt liegt auf der Waagrechten bei 18 m und auf der Senkrechten bei 4,25 m.";
pub(super) const EXAMPLE: &str = "Spiegeln als Kopie · X 18 m · Y 4,25 m · Winkel 87°";
const HELP: &str = "Eine Aktion mit Maßen angeben, z. B. „Drehen um 30° X 12 m Y 2 m“.";
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Order {
    pub task: String,
    pub model: Option<String>,
    pub act: Act,
    pub indices: [u8; 8],
    pub measures: Vec<String>,
}
#[derive(Clone, Debug)]
struct Input {
    mode: u8,
    copy: bool,
    start: bool,
    short: bool,
    hints: Vec<Option<usize>>,
    values: Vec<(f64, bool, String)>,
}
fn action(w: &str) -> Option<u8> {
    Some(match w {
        "drehen" | "drehe" | "dreh" | "rotieren" | "rotiere" | "ruota" | "ruotare" => 0,
        "spiegeln" | "spiegle" | "spiegel" | "spiegele" | "specchia" | "specchiare" => 1,
        "strecken" | "strecke" | "stira" | "stirare" => 2,
        "teilen" | "teile" | "trennen" | "trenne" | "dividi" | "dividere" => 3,
        "verlängern" | "verlängere" | "verlaengern" | "kürzen" | "kürze" | "kuerzen"
        | "allunga" | "allungare" | "accorcia" | "accorciare" => 4,
        _ => return None,
    })
}
pub(crate) fn recognizes(s: &str) -> bool {
    let low = s.to_lowercase();
    low.split(|ch: char| !ch.is_alphabetic())
        .any(|w| action(w).is_some())
        && !low.contains("profil")
        && ![
            "kamera",
            "ansicht",
            "schnittbox",
            "videocamera",
            "vista",
            "sichtfeld",
            "grundriss",
            "bildschirm",
            "planblatt",
            "datei",
            "projekt",
        ]
        .iter()
        .any(|q| low.contains(q))
}
fn parse(s: &str) -> R<Input> {
    if s.trim().is_empty()
        || s.len() > 1400
        || s.chars().any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(HELP.into());
    }
    let mut norm = s.to_lowercase().replace('−', "-").replace('·', " ");
    for (a, b) in [("x2", "xende"), ("y2", "yende"), ("x1", "x"), ("y1", "y")] {
        norm = norm
            .split_whitespace()
            .map(|w| if w == a { b } else { w })
            .collect::<Vec<_>>()
            .join(" ")
    }
    let mut text = norm.as_str();
    let mut mode = None;
    let (mut copy, mut start, mut end, mut short) = (false, false, false, false);
    let mut hints = Vec::new();
    let mut values = Vec::new();
    let mut hint = None;
    let mut prev = "";
    while !text.is_empty() {
        text = text
            .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '.' | ':'));
        if text.is_empty() {
            break;
        }
        if text.starts_with(|c: char| c.is_alphabetic()) {
            let n = text
                .find(|c: char| !c.is_alphabetic())
                .unwrap_or(text.len());
            let w = &text[..n];
            text = &text[n..];
            if let Some(q) = action(w) {
                if mode.replace(q).is_some() {
                    return Err("Nur eine Umformung gleichzeitig beauftragen.".into());
                }
                short = matches!(
                    w,
                    "kürze" | "kürzen" | "kuerzen" | "accorcia" | "accorciare"
                );
            } else if matches!(w, "kopie" | "copia" | "duplikat") {
                copy = true
            } else if matches!(
                w,
                "nicht"
                    | "kein"
                    | "keine"
                    | "löschen"
                    | "lösche"
                    | "entfernen"
                    | "einschließlich"
                    | "verschieben"
                    | "versetze"
                    | "übernehmen"
                    | "löscht"
                    | "ohne"
                    | "oder"
                    | "senden"
                    | "abreißen"
                    | "cancella"
                    | "rimuovi"
                    | "non"
                    | "senza"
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
                    | "gegen"
                    | "antiorario"
                    | "rechtsherum"
                    | "linksherum"
                    | "ungefähr"
                    | "circa"
            ) {
                return Err(
                    "Für Richtungen ein Vorzeichen verwenden. Andere Aufträge getrennt bearbeiten."
                        .into(),
                );
            } else if matches!(
                prev,
                "ende" | "punkt" | "estremo" | "punto" | "an" | "ab" | "da"
            ) && matches!(w, "a" | "b")
            {
                start |= w == "a";
                end |= w == "b";
            } else if let Some(k) = match w {
                "winkel" | "angolo" => Some(0),
                "x" | "ascissa" => Some(1),
                "y" | "ordinata" => Some(2),
                "xende" => Some(3),
                "yende" => Some(4),
                "dx" => Some(5),
                "dy" => Some(6),
                "abstand" | "distanza" => Some(7),
                _ => None,
            } {
                if hint.replace(k).is_some() {
                    return Err("Zu jedem Feld ein eigenes Maß angeben.".into());
                }
            }
            prev = w;
            continue;
        }
        let bytes = text.as_bytes();
        let sign = usize::from(matches!(bytes[0], b'+' | b'-'));
        let mut n = sign;
        while n < bytes.len() && bytes[n].is_ascii_digit() {
            n += 1;
        }
        if n == sign {
            return Err(HELP.into());
        }
        if n + 1 < bytes.len() && matches!(bytes[n], b'.' | b',') && bytes[n + 1].is_ascii_digit() {
            n += 1;
            while n < bytes.len() && bytes[n].is_ascii_digit() {
                n += 1;
            }
        }
        let value = text[..n]
            .replace(',', ".")
            .parse::<f64>()
            .map_err(|_| HELP)?;
        if !value.is_finite() || value.abs() > 1e9 || values.len() >= 6 {
            return Err(HELP.into());
        }
        text = text[n..].trim_start();
        let (unit, factor, angle) = [
            ("grad", 1., true),
            ("gradi", 1., true),
            ("°", 1., true),
            ("cm", 0.01, false),
            ("mm", 0.001, false),
            ("m", 1., false),
            ("meter", 1., false),
            ("metri", 1., false),
            ("millimeter", 0.001, false),
            ("millimetri", 0.001, false),
            ("zentimeter", 0.01, false),
            ("centimetri", 0.01, false),
        ]
        .into_iter()
        .find(|(u, _, _)| {
            text.strip_prefix(u)
                .is_some_and(|t| !t.starts_with(|c: char| c.is_alphanumeric()))
        })
        .ok_or("Bitte jedes Maß mit mm, cm, m oder ° angeben.")?;
        text = &text[unit.len()..];
        hints.push(hint.take());
        values.push((
            if angle {
                value.to_radians()
            } else {
                value * factor
            },
            angle,
            format!("{} {}", num(value), unit),
        ));
        prev = "";
    }
    let mode = mode.ok_or(HELP)?;
    if hint.is_some()
        || start && end
        || mode >= 2 && copy
        || mode == 3 && end
        || mode == 4 && !start && !end
        || mode < 3 && (start || end)
    {
        return Err("Teilpunkte ab A messen. Zum Verlängern Ende A oder B angeben. Eine Kopie ist beim Drehen und Spiegeln möglich.".into());
    }
    if values.len()
        != match mode {
            0 | 1 => 3,
            2 => 6,
            _ => 1,
        }
    {
        return Err(match mode {
            0 | 1 => "Winkel, X und Y des Bezugspunkts angeben.",
            2 => "Zwei Rahmenecken und Versatz mit X, Y, X2, Y2, DX und DY angeben.",
            _ => "Genau einen Abstand eingeben.",
        }
        .into());
    }
    Ok(Input {
        mode,
        copy,
        start,
        short,
        hints,
        values,
    })
}
impl Input {
    fn enabled(&self, k: usize) -> bool {
        match self.mode {
            0 | 1 => k < 3,
            2 => (1..=6).contains(&k),
            _ => k == 7,
        }
    }
    fn create(&self, s: &str, model: Option<String>, order: [u8; 8]) -> R<Order> {
        let mut used = Set::new();
        let mut d = [0.; 8];
        for (k, &ix) in order.iter().enumerate() {
            if self.enabled(k) != (ix > 0) {
                return Err(format!(
                    "Für {} fehlt eine eindeutige Maßzuordnung. Eingabe einzeln prüfen.",
                    KEYS[k]
                ));
            }
            if ix == 0 {
                continue;
            }
            let i = usize::from(ix - 1);
            let Some((val, angle, _)) = self.values.get(i) else {
                return Err("Unbekannte Maßnummer.".into());
            };
            if !used.insert(i) || self.hints[i].is_some_and(|hint| hint != k) || *angle != (k == 0)
            {
                return Err(format!("Maß {ix} passt nicht zu {}.", KEYS[k]));
            }
            d[k] = *val;
        }
        if used.len() != self.values.len() {
            return Err("Es sind noch ungeklärte Maße vorhanden.".into());
        }
        let a = Point::new(d[1], d[2]);
        let op = match self.mode {
            0 => Some(Change::Rotate {
                center: a,
                angle: d[0],
            }),
            1 => Some(Change::Reflect {
                through: a,
                bearing: d[0],
            }),
            2 => Some(Change::Stretch {
                a,
                b: Point::new(d[3], d[4]),
                delta: Point::new(d[5], d[6]),
            }),
            _ => None,
        };
        let act = if let Some(op) = op {
            op.validate().map_err(|_| "Bezug oder Winkel ungültig.")?;
            Act::Map {
                op,
                copy: self.copy,
            }
        } else if d[7] <= 0. {
            return Err("Der Abstand muss größer als null sein.".into());
        } else if self.mode == 3 {
            Act::Split { at: d[7] }
        } else {
            Act::Extend {
                start: self.start,
                delta: if self.short { -d[7] } else { d[7] },
            }
        };
        Ok(Order {
            task: s.into(),
            model,
            act,
            indices: order,
            measures: self.values.iter().map(|x| x.2.clone()).collect(),
        })
    }
}
pub(super) fn direct(s: &str) -> R<Order> {
    let input = parse(s)?;
    let mut order = [0; 8];
    for (i, h) in input.hints.iter().enumerate() {
        let k = h
            .or_else(|| {
                if input.values[i].1 {
                    Some(0)
                } else if input.mode >= 3 {
                    Some(7)
                } else {
                    None
                }
            })
            .ok_or("Bitte X und Y ergänzen oder die lokale KI mit der Zuordnung beauftragen.")?;
        if order[k] != 0 {
            return Err("Ein Feld ist doppelt belegt.".into());
        }
        order[k] = (i + 1) as u8;
    }
    input.create(s, None, order)
}
pub(super) fn request(s: &str, model: &str) -> R<Value> {
    let input = parse(s)?;
    let mut keys = vec![];
    let mut props = serde_json::Map::new();
    for (k, name) in KEYS.iter().enumerate().filter(|(k, _)| input.enabled(*k)) {
        keys.push(*name);
        let mut choices = vec![0];
        choices.extend(
            input
                .values
                .iter()
                .enumerate()
                .filter(|(i, (_, angle, _))| {
                    *angle == (k == 0) && input.hints[*i].is_none_or(|h| h == k)
                })
                .map(|(i, _)| i + 1),
        );
        if choices.len() == 1 {
            return Err(format!("Für {} fehlt ein passendes Maß.", KEYS[k]));
        }
        props.insert((*name).into(), json!({"type":"integer","enum":choices}));
    }
    let schema = json!({"name":"Umformen","strict":true,"schema":{"type":"object","properties":props,"additionalProperties":false,"required":keys}});
    let role=match input.mode{
        0|1=>"Du ordnest die drei nummerierten Maßangaben eines CAD-Auftrags drei Feldern zu. winkel ist der Winkel der Achse oder der Drehung in Grad. x ist die waagrechte Koordinate des Bezugspunkts. y ist die senkrechte Koordinate des Bezugspunkts. Gib für jedes Feld nur die zugehörige Nummer als JSON aus. Jede Nummer genau einmal. Bei Widerspruch gib für alle Positionen 0 zurück.",
        2=>"Ordne Nummern von Maßangaben einer CAD-Streckung zu. Benutze x und y für die erste Rahmenecke, x2 und y2 für die zweite. dx und dy sind die Verschiebung. Gib nur die Positionsnummern als JSON aus. Jede genau einmal. Bei Widerspruch alle Positionen 0.",
        _=>"Ordne dem Abstand abstand die Positionsnummer des genannten Maßes zu. Bei Widerspruch 0. Nur JSON."
    };
    let list = input
        .values
        .iter()
        .enumerate()
        .map(|(i, v)| format!("Nummer {} = {}", i + 1, v.2))
        .collect::<Vec<_>>()
        .join("\n");
    let msg = format!("{s}\n\n{list}\n\nWelche Nummer gehört zu welchem Feld?");
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":250,"stream":false,
       "response_format":{"type":"json_schema","json_schema":schema},
       "messages":[{"role":"system","content":role},{"role":"user","content":msg}]}),
    )
}
fn answer(s: &str, model: String, data: &Value) -> R<Order> {
    #[derive(Deserialize)]
    #[serde(untagged, deny_unknown_fields)]
    enum Positions {
        Rigid {
            winkel: u8,
            x: u8,
            y: u8,
        },
        Window {
            x: u8,
            y: u8,
            x2: u8,
            y2: u8,
            dx: u8,
            dy: u8,
        },
        Distance {
            abstand: u8,
        },
    }
    let value = &data["choices"][0];
    if value["finish_reason"] != "stop" {
        return Err("Unvollständige Modellantwort.".into());
    }
    let text = value["message"]["content"]
        .as_str()
        .filter(|v| v.len() <= 1024)
        .ok_or("Das Modell lieferte keine Zuordnung.")?;
    let a: Positions =
        serde_json::from_str(text).map_err(|_| "Unzulässige Felder in der Maßzuordnung.")?;
    let indices = match a {
        Positions::Rigid { winkel, x, y } => [winkel, x, y, 0, 0, 0, 0, 0],
        Positions::Window {
            x,
            y,
            x2,
            y2,
            dx,
            dy,
        } => [0, x, y, x2, y2, dx, dy, 0],
        Positions::Distance { abstand } => [0, 0, 0, 0, 0, 0, 0, abstand],
    };
    let data = parse(s)?;
    if data.mode <= 1 {
        let mut vertical = None;
        let mut previous = false;
        let mut nth = 0;
        for token in s
            .to_lowercase()
            .split(|c: char| !c.is_alphabetic() && !c.is_numeric() && c != ',' && c != '.')
        {
            let token = token.trim_matches([',', '.']);
            if token.is_empty() {
                continue;
            }
            if [
                "waagrecht",
                "waagrechten",
                "waagerechten",
                "horizontal",
                "orizzontale",
            ]
            .contains(&token)
            {
                vertical = Some(false)
            } else if ["senkrecht", "senkrechten", "vertikal", "verticale"].contains(&token) {
                vertical = Some(true)
            }
            let number = token.starts_with(|c: char| c.is_ascii_digit());
            if number && !previous {
                nth += 1;
                if let Some(y) = vertical.take() {
                    if indices[if y { 2 } else { 1 }] != nth {
                        return Err(
                            "Die Achsen passen nicht zum Auftrag. X und Y einzeln prüfen.".into(),
                        );
                    }
                }
            }
            previous = number;
        }
    }
    data.create(s, Some(model), indices)
}
pub(super) fn local(
    server: Option<Arc<Backend>>,
    text: String,
    stop: &AtomicBool,
) -> R<(Arc<Backend>, Order)> {
    parse(&text)?;
    let backend = if let Some(v) = server {
        v
    } else {
        Arc::new(Backend::launch()?)
    };
    let (port, mut model) = backend.connection();
    let deadline = Instant::now() + Duration::from_secs(360);
    let cancel = || {
        if stop.load(Ordering::Acquire) {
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
    let body = request(&text, &model)?;
    cancel()?;
    let response = crate::agent::http(port, Some(&body), deadline)?;
    cancel()?;
    Ok((backend, answer(&text, model, &response)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nur_echte_masspositionen_eindeutig_zugeordnet() {
        let a = direct(EXAMPLE).unwrap();
        let data = |v: &str| json!({"choices":[{"finish_reason":"stop","message":{"content":v}}]});
        let answer = |text: &str, v: &str| super::answer(text, "Modell".into(), &data(v));
        let v = r#"{"winkel":1,"x":2,"y":3}"#;
        assert_eq!(answer(LIVE, v).unwrap().act, a.act);
        for bad in [
            v.replace("\"x\":2", "\"x\":3"),
            v.replace("\"y\":3", "\"y\":4"),
            v.replace("}", ",\"dx\":5}"),
            v.replace("}", ",\"id\":122}"),
            v.replace("\"x\":2", "\"x\":2,\"x\":1"),
        ] {
            assert!(answer(LIVE, &bad).is_err());
        }
        let wrong = r#"{"winkel":3,"x":2,"y":1}"#;
        assert!(answer(EXAMPLE, wrong).is_err());
        assert!(answer(LIVE, r#"{"winkel":1,"x":3,"y":2}"#).is_err());
        assert!(answer(LIVE, r#"{"winkel":1,"x":0,"y":3}"#).is_err());
        assert!(answer(LIVE, r#"{"winkel":1,"x":2,"y":3,"dx":null}"#).is_err());
        assert_eq!(
            request(LIVE, "local").unwrap()["response_format"]["json_schema"]["schema"]["required"],
            json!(["winkel", "x", "y"])
        );
        assert_eq!(
            answer("Teilen bei 80 cm ab A", r#"{"abstand":1}"#)
                .unwrap()
                .act,
            Act::Split { at: 0.8 }
        );
        let t = "Strecken X 15,7 m Y 1,3 m X2 16,6 m Y2 8,5 m DX 65 cm DY 0 mm";
        assert_eq!(
            answer(t, r#"{"x":1,"y":2,"x2":3,"y2":4,"dx":5,"dy":6}"#)
                .unwrap()
                .act,
            direct(t).unwrap().act
        );

        assert_eq!(
            request(LIVE, "local").unwrap()["response_format"]["json_schema"]["schema"]
                ["additionalProperties"],
            false
        );
    }
}
