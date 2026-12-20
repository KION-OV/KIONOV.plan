//! Kleiner Modellauftrag für eine einzige vorausgewählte Öffnung. Der Text
//! wird unverändert übergeben. Weder Richtung noch Maß werden vorausgefüllt.
use super::{apply, Doc, Op};
use crate::kern::{Item, Kind, Pt};
use serde::Deserialize;
use serde_json::{json, Value};

pub(super) const RULES: &str = "Extract one relative move of the selected opening. JSON: dir=right/left/up/down, n=original positive number (decimal dot), unit=mm/cm/m. Do not convert. If unsure use dir=ask, n=0, unit=m.";
const QUESTION: &str = "In welche Richtung und um welches Maß soll die Öffnung verschoben werden? / In quale direzione e di quanto vuoi spostare l’apertura?";
const AXIS: &str = "Die Richtung passt nicht zur Wandachse. Welcher Versatz entlang der Wand ist gemeint? / Quale spostamento intendi lungo la parete?";

pub(super) fn body(model: &str, text: &str) -> Value {
    let schema = json!({"type":"object","properties":{
        "dir":{"type":"string","enum":["right","left","up","down","ask"]},
        "n":{"type":"number"},
        "unit":{"type":"string","enum":["mm","cm","m"]}
    },"required":["dir","n","unit"],"additionalProperties":false});
    json!({"model":model,"temperature":0.0,"stream":false,"max_tokens":40,
        "response_format":{"type":"json_schema","json_schema":{"name":"Move","strict":true,"schema":schema}},
        "messages":[{"role":"system","content":RULES},{"role":"user","content":text}]})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    dir: Direction,
    n: f64,
    unit: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Direction {
    Right,
    Left,
    Up,
    Down,
    Ask,
}

pub(super) struct Versatz {
    id: u32,
    // Belegstellen für die Gegenprüfung. Keine vorbereitete CAD-Operation.
    direction: String,
    measure: String,
    unit: String,
}

// Nur ganze Satzteile an festgelegten Stellen entfernen. Dadurch können
// Zusätze wie „wenn …“, „und …“ oder „se …“ nicht in einem Treffer aufgehen.
fn prefix<'a>(s: &'a str, words: &[&str]) -> Option<&'a str> {
    words.iter().find_map(|&word| s.strip_prefix(word))
}

fn suffix<'a>(s: &'a str, words: &[&str]) -> Option<&'a str> {
    words.iter().find_map(|&word| s.strip_suffix(word))
}

fn noun<'a>(s: &'a str, windows: &[&str], doors: &[&str]) -> Option<(Kind, &'a str)> {
    prefix(s, windows)
        .map(|rest| (Kind::Window, rest))
        .or_else(|| prefix(s, doors).map(|rest| (Kind::Door, rest)))
}

fn german(s: &str) -> Option<(Kind, &str)> {
    let s = s.strip_suffix(". nutze move").unwrap_or(s);
    let s = if let Some(question) = prefix(s, &["kannst du ", "könntest du "]) {
        let q = question.strip_suffix('?').unwrap_or(question);
        let q = suffix(q, &[", bitte", " bitte"]).unwrap_or(q);
        suffix(q, &[" verschieben", " schieben"])?
    } else {
        let command = prefix(s, &["bitte ", "bitte, "]).unwrap_or(s);
        prefix(command, &["verschiebe ", "schiebe ", "schieb "])?
    };
    let s = s.strip_prefix("bitte ").unwrap_or(s);
    let (kind, rest) = noun(
        s.strip_prefix("nur ").unwrap_or(s),
        &[
            "dieses fenster ",
            "das ausgewählte fenster ",
            "das gewählte fenster ",
            "das markierte fenster ",
        ],
        &[
            "diese tür ",
            "die ausgewählte tür ",
            "die gewählte tür ",
            "die markierte tür ",
        ],
    )?;
    let rest = rest.strip_prefix("bitte ").unwrap_or(rest);
    Some((kind, rest.strip_prefix("um ").unwrap_or(rest)))
}

fn italian(s: &str) -> Option<(Kind, &str)> {
    let s = s.strip_suffix(". usa move").unwrap_or(s);
    let s = prefix(s, &["per favore, ", "per favore "]).unwrap_or(s);
    let s = if let Some(question) = prefix(s, &["puoi ", "potresti "]) {
        let q = question.strip_suffix('?').unwrap_or(question);
        prefix(q, &["spostare ", "per favore spostare "])?
    } else {
        prefix(s, &["sposta ", "sposta, per favore, "])?
    };
    let s = suffix(s, &[", per favore", " per favore"]).unwrap_or(s);
    let s = s.strip_prefix("per favore ").unwrap_or(s);
    let (kind, rest) = noun(
        prefix(s, &["soltanto ", "solo "]).unwrap_or(s),
        &[
            "questa finestra ",
            "la finestra selezionata ",
            "la finestra evidenziata ",
        ],
        &[
            "questa porta ",
            "la porta selezionata ",
            "la porta evidenziata ",
        ],
    )?;
    Some((kind, rest.strip_prefix("di ")?))
}

fn amount_and_unit(s: &str) -> Option<(&str, &'static str)> {
    let (amount, label) = s.split_at(s.find(char::is_alphabetic)?);
    let unit = match label {
        "mm" | "millimeter" | "millimetern" | "millimetro" | "millimetri" => "mm",
        "cm" | "zentimeter" | "zentimetern" | "centimetro" | "centimetri" => "cm",
        "m" | "meter" | "metern" | "metro" | "metri" => "m",
        _ => return None,
    };
    Some((amount.trim_end(), unit))
}

impl Versatz {
    /// Nur ein einzelner relativer Auftrag. Insbesondere keine Listen,
    /// zusätzlichen Bedingungen, absoluten Ziele oder fremden Kennungen.
    pub(super) fn new(item: &Item, request: &str) -> Result<Option<Self>, String> {
        if request.len() > 320 {
            return Ok(None);
        }
        let lower = request.trim_end_matches(['.', '!']).to_lowercase();
        let lower = lower.split_whitespace().collect::<Vec<_>>().join(" ");
        let (kind, rest, dirs): (Kind, &str, &[&str]) = if let Some((kind, rest)) = german(&lower) {
            (
                kind,
                rest,
                &["nach rechts", "nach links", "nach oben", "nach unten"],
            )
        } else if let Some((kind, rest)) = italian(&lower) {
            (
                kind,
                rest,
                &[
                    "verso destra",
                    "verso sinistra",
                    "a destra",
                    "a sinistra",
                    "in alto",
                    "in basso",
                ],
            )
        } else {
            return Ok(None);
        };
        let Some((amount, direction)) = dirs
            .iter()
            .find_map(|&d| rest.strip_suffix(d)?.strip_suffix(' ').map(|s| (s, d)))
        else {
            return Ok(None);
        };
        let Some((amount, unit)) = amount_and_unit(amount) else {
            return Ok(None);
        };
        let measure = amount.replace(',', ".");
        if !measure.starts_with(|c: char| c.is_ascii_digit())
            || !measure.ends_with(|c: char| c.is_ascii_digit())
            || !measure.chars().all(|c| c.is_ascii_digit() || c == '.')
            || measure.matches('.').count() > 1
        {
            return Ok(None);
        }
        if item.kind != kind {
            return Err(
                "Die ausgewählte Öffnung passt nicht zum Auftrag. / Controlla la selezione.".into(),
            );
        }
        Ok(Some(Self {
            id: item.id,
            direction: direction.into(),
            measure,
            unit: unit.into(),
        }))
    }

    /// Die Antwort ist die einzige Quelle des Versatzes. Bei Abweichungen
    /// weder einen Ersatzwert einsetzen noch an den allgemeinen Agenten geben.
    pub(super) fn check(&self, doc: &Doc, choice: &Value) -> Result<Vec<Op>, String> {
        if choice["finish_reason"] == "length" {
            return Err(format!("Die Modellantwort ist unvollständig. {QUESTION}"));
        }
        let raw = choice["message"]["content"]
            .as_str()
            .map(str::trim)
            .filter(|s| s.starts_with('{') && s.len() <= 512)
            .ok_or_else(|| format!("Die Modellantwort ist unlesbar. {QUESTION}"))?;
        let r: Reply = serde_json::from_str(raw).map_err(|_| {
            format!("Die Modellantwort hat kein gültiges Verschiebemaß. {QUESTION}")
        })?;
        let mismatch =
            || format!("Die Modellantwort stimmt nicht mit dem Auftrag überein. {QUESTION}");
        let axis = match (r.dir, self.direction.as_str()) {
            (Direction::Ask, _) => return Err(format!("Rückfrage des Modells – {QUESTION}")),
            (Direction::Right, "nach rechts" | "verso destra" | "a destra") => Pt::new(1., 0.),
            (Direction::Left, "nach links" | "verso sinistra" | "a sinistra") => Pt::new(-1., 0.),
            (Direction::Up, "nach oben" | "in alto") => Pt::new(0., -1.),
            (Direction::Down, "nach unten" | "in basso") => Pt::new(0., 1.),
            _ => return Err(mismatch()),
        };
        if !r.n.is_finite()
            || r.n <= 0.
            || self.measure.parse::<f64>().ok() != Some(r.n)
            || self.unit != r.unit
        {
            return Err(mismatch());
        }
        let distance = match r.unit.as_str() {
            "mm" => r.n / 1000.,
            "cm" => r.n / 100.,
            "m" => r.n,
            _ => return Err(mismatch()),
        };
        if !(0.001..=200000.).contains(&distance) {
            return Err(
                "Bitte ein positives Maß ab 1 mm angeben. / Indica una misura di almeno 1 mm."
                    .into(),
            );
        }
        let delta = axis * distance;
        let old = doc
            .items
            .iter()
            .find(|i| i.id == self.id && i.kind.is_opening())
            .ok_or("Bitte die Öffnung erneut auswählen.")?;
        let wall = doc
            .items
            .iter()
            .find(|i| i.id == old.host && i.kind == Kind::Wall)
            .ok_or("Die Wand der Öffnung fehlt.")?;
        let edge = wall.b - wall.a;
        if (edge.x * axis.y - edge.y * axis.x).abs() > 1e-8 {
            return Err(AXIS.into());
        }
        let ops = vec![Op::Move {
            id: self.id,
            dx: delta.x,
            dy: delta.y,
        }];
        let next = apply(doc, &ops).map_err(|e| {
            format!("{e} Welcher kleinere Versatz ist möglich? / Quale distanza minore vuoi usare?")
        })?;
        let new = next
            .items
            .iter()
            .find(|i| i.id == self.id)
            .ok_or("Öffnung fehlt.")?;
        if new.a.dist(old.a + delta) > 1e-8
            || new.b.dist(old.b + delta) > 1e-8
            || new.kind != old.kind
            || new.host != old.host
            || !crate::ausschnitt::only_target(doc, &next, Some(self.id))
        {
            return Err(AXIS.into());
        }
        Ok(ops)
    }
}
