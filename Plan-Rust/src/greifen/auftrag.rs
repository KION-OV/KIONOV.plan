use super::*;
use crate::lokal::Backend;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

pub(super) const EXAMPLE: &str =
    "Fenster Brüstung 1050 mm, Breite 2600 mm, Sturz fest, Mitte halten";
pub(super) const LIVE:&str="Die Oberkante des Fensters soll bleiben. Setze bitte die Unterkante auf 105 cm und die waagrechte Öffnungsweite auf 2,60 m. Halte die Mitte.";
const HELP:&str="Absolute Maße mit mm, cm oder m verwenden. Beispiel „Brüstung 1050 mm, Breite 2600 mm, Sturz fest“.";
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Order {
    pub task: String,
    pub source: Option<String>,
    pub prior: Size,
    pub station: Station,
    pub hold: Hold,
    pub numbers: [u8; 5],
    pub size: Size,
}
#[derive(Clone)]
struct Parsed {
    values: Vec<f64>,
    prefix: Vec<Vec<String>>,
    station: Option<Station>,
    hold: Option<Hold>,
    door: Option<bool>,
}
fn hint(w: &str, strict: bool) -> Option<usize> {
    Some(match w {
        "breite" | "öffnungsbreite" | "larghezza" => 0,
        "achsmaß" | "abstand" | "lage" | "posizione" | "distanza" => 1,
        "brüstung" | "bruestung" | "brüstungshöhe" | "schwelle" | "parapetto" | "soglia" => 2,
        "oberkante" | "sturz" | "sturzunterkante" | "architrave" => 3,
        "höhe" | "hoehe" | "öffnungshöhe" | "altezza" => 4,
        _ if strict => return None,
        "waagrechte" | "öffnungsweite" | "lichtebreite" | "breit" | "ampiezza" => 0,
        "unterkante" | "fensterbank" | "davanzale" | "sottofinestra" => 2,
        "oberer" | "hochpunkt" => 3,
        "lichthöhe" | "hoch" => 4,
        _ => return None,
    })
}
pub(crate) fn recognizes(s: &str) -> bool {
    let norm = s.to_lowercase();
    let words = norm.split(|c: char| !c.is_alphabetic()).collect::<Vec<_>>();
    words.iter().any(|w| hint(w, false).is_some())
        && words.iter().any(|w| {
            matches!(
                *w,
                "brüstung"
                    | "bruestung"
                    | "parapetto"
                    | "schwelle"
                    | "soglia"
                    | "sturz"
                    | "fenster"
                    | "finestra"
                    | "öffnung"
                    | "tür"
                    | "porta"
            )
        })
}
fn parse(t: &str) -> R<Parsed> {
    if t.trim().is_empty()
        || t.len() > 2048
        || t.chars().any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(HELP.into());
    }
    let mut norm = t.to_lowercase().replace('−', "-").replace('·', " ");
    let mut hold = None;
    let mut station = None;
    let mut door = norm.contains("des fensters").then_some(false);
    for (words, q) in [
        (
            &[
                "oberkante halten",
                "sturz fest",
                "sturz beibehalten",
                "oberkante beibehalten",
                "sturz halten",
                "oberkante fest",
                "die oberkante des fensters soll bleiben",
                "architrave fisso",
            ][..],
            Hold::Head,
        ),
        (
            &[
                "höhe fest",
                "höhe beibehalten",
                "höhe halten",
                "altezza fissa",
            ][..],
            Hold::Height,
        ),
    ] {
        for tag in words {
            if norm.contains(tag) {
                if hold.is_some() {
                    return Err("Einen Höhenbezug wählen.".into());
                }
                hold = Some(q);
                norm = norm.replace(tag, " ")
            }
        }
    }
    for (words, q) in [
        (
            &[
                "anfang halten",
                "anfang fest",
                "linke kante fest",
                "inizio fisso",
            ][..],
            Station::Start,
        ),
        (
            &[
                "mitte halten",
                "mitte fest",
                "halte die mitte",
                "mittig",
                "centro fisso",
            ][..],
            Station::Center,
        ),
        (
            &[
                "ende halten",
                "ende fest",
                "rechte kante fest",
                "fine fissa",
            ][..],
            Station::End,
        ),
    ] {
        for tag in words {
            if norm.contains(tag) {
                if station.is_some() {
                    return Err("Nur einen waagrechten Bezug wählen.".into());
                }
                station = Some(q);
                norm = norm.replace(tag, " ")
            }
        }
    }
    let mut s = norm.as_str();
    let mut values = vec![];
    let mut prefix = vec![];
    let mut words = vec![];
    while !s.is_empty() {
        s = s.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '.' | ':'));
        if s.is_empty() {
            break;
        }
        if s.starts_with(|c: char| c.is_alphabetic()) {
            let n = s.find(|q: char| !q.is_alphabetic()).unwrap_or(s.len());
            let w = &s[..n];
            s = &s[n..];
            if matches!(
                w,
                "nicht"
                    | "kein"
                    | "keine"
                    | "löschen"
                    | "lösche"
                    | "entfernen"
                    | "übernehmen"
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
                    | "weniger"
                    | "mehr"
                    | "plus"
                    | "più"
                    | "meno"
                    | "mm"
                    | "m"
                    | "cm"
                    | "circa"
                    | "ungefähr"
                    | "kürzer"
                    | "höher"
                    | "breiter"
                    | "schmaler"
                    | "tiefer"
                    | "verschiebe"
                    | "verschieben"
                    | "um"
                    | "alle"
                    | "weitere"
                    | "andere"
                    | "kopie"
                    | "neu"
                    | "neue"
                    | "hinzufügen"
                    | "vergrößern"
                    | "erhöhen"
                    | "reduzieren"
            ) {
                return Err(HELP.into());
            }
            if matches!(
                w,
                "tür"
                    | "tuer"
                    | "porta"
                    | "schwelle"
                    | "soglia"
                    | "fenster"
                    | "finestra"
                    | "brüstung"
                    | "bruestung"
                    | "parapetto"
            ) {
                let item = matches!(w, "tür" | "tuer" | "porta" | "schwelle" | "soglia");
                if door.is_some_and(|v| v != item) {
                    return Err("Tür und Fenster getrennt beauftragen.".into());
                }
                door = Some(item);
            }
            words.push(w.to_owned());
            continue;
        }
        let bytes = s.as_bytes();
        let mut n = 0;
        while n < bytes.len() && bytes[n].is_ascii_digit() {
            n += 1
        }
        if n == 0 {
            return Err(HELP.into());
        }
        if n + 1 < bytes.len() && matches!(bytes[n], b',' | b'.') && bytes[n + 1].is_ascii_digit() {
            n += 1;
            while n < bytes.len() && bytes[n].is_ascii_digit() {
                n += 1
            }
        }
        let length = &s[..n];
        s = s[n..].trim_start();
        let unit = [
            "millimeter",
            "millimetri",
            "zentimeter",
            "centimetri",
            "meter",
            "metri",
            "cm",
            "mm",
            "m",
        ]
        .into_iter()
        .find(|u| s.starts_with(u))
        .ok_or(HELP)?;
        s = &s[unit.len()..];
        if s.starts_with(|c: char| !c.is_whitespace() && !matches!(c, ',' | '.' | ';' | ':'))
            || values.len() >= 4
        {
            return Err(HELP.into());
        }
        values.push(value(&format!(
            "{length} {}",
            match unit {
                "mm" | "millimeter" | "millimetri" => "mm",
                "zentimeter" | "centimetri" | "cm" => "cm",
                _ => "m",
            }
        ))?);
        prefix.push(std::mem::take(&mut words))
    }
    if values.is_empty()
        || words.iter().any(|s| {
            !matches!(
                s.as_str(),
                "bitte" | "setzen" | "liegen" | "und" | "sein" | "betragen" | "per" | "favore"
            )
        })
    {
        return Err(HELP.into());
    }
    Ok(Parsed {
        values,
        prefix,
        station,
        hold,
        door,
    })
}
fn hint_of(row: &[String], strict: bool) -> R<Option<usize>> {
    let list = row
        .iter()
        .filter_map(|s| hint(s, strict))
        .collect::<std::collections::BTreeSet<_>>();
    if list.len() > 1 {
        return Err("Die Zuordnung eines Maßes ist mehrdeutig.".into());
    }
    Ok(list.into_iter().next())
}
impl Order {
    pub fn from(
        task: &str,
        source: Option<String>,
        prior: Size,
        station: Station,
        hold: Hold,
        numbers: [u8; 5],
    ) -> R<Self> {
        let v = parse(task)?;
        let mut used = std::collections::BTreeSet::new();
        let mut dims = [None; 5];
        for (k, i) in numbers.into_iter().enumerate() {
            if i == 0 {
                continue;
            }
            let index = i as usize - 1;
            let x = *v.values.get(index).ok_or("Das angeführte Maß fehlt.")?;
            if !used.insert(i) || hint_of(&v.prefix[index], false)?.is_some_and(|q| q != k) {
                return Err("Die Maßzuordnung widerspricht dem Auftrag.".into());
            }
            dims[k] = Some(x);
        }
        if used.len() != v.values.len() || dims[3].is_some() && dims[4].is_some() {
            return Err("Alle Maße einmal verwenden. Höhe oder Sturz wählen.".into());
        }
        if v.hold.is_some() && (dims[3].is_some() || dims[4].is_some()) {
            return Err("Der Auftrag fixiert und ändert den Höhenbezug zugleich.".into());
        }
        let station = v.station.unwrap_or(station);
        let hold = v.hold.unwrap_or(hold);
        let mut size = prior;
        if let Some(w) = dims[0] {
            size = size.with(Axis::Width, w, station, hold)
        }
        if let Some(x) = dims[1] {
            size = size.with(Axis::Along, x, station, hold)
        }
        if let Some(z) = dims[2] {
            size = size.with(Axis::Lower, z, station, hold)
        }
        if let Some(z) = dims[3] {
            size = size.with(Axis::Upper, z, station, hold)
        }
        if let Some(h) = dims[4] {
            size.height = h
        }
        Ok(Self {
            task: task.into(),
            source,
            prior,
            station,
            hold,
            numbers,
            size,
        })
    }
    pub fn direct(task: &str, prior: Size, s: Station, h: Hold) -> R<Self> {
        let data = parse(task)?;
        let mut numbers = [0; 5];
        for (i, prefix) in data.prefix.iter().enumerate() {
            let k = hint_of(prefix, true)?
                .ok_or("Maß mit Bezeichnung angeben oder die KI beauftragen.")?;
            if numbers[k] != 0 {
                return Err("Nur ein Wert pro Maß angeben.".into());
            }
            numbers[k] = (i + 1) as u8
        }
        Self::from(task, None, prior, s, h, numbers)
    }
    pub fn validate(&self) -> R<()> {
        if *self
            != Self::from(
                &self.task,
                self.source.clone(),
                self.prior,
                self.station,
                self.hold,
                self.numbers,
            )?
        {
            return Err("Die Werte weichen vom Auftrag ab.".into());
        }
        Ok(())
    }
    pub fn check_kind(&self, door: bool) -> R<()> {
        if parse(&self.task)?.door.is_some_and(|v| v != door) {
            return Err("Der Auftrag nennt eine andere Art von Öffnung.".into());
        }
        Ok(())
    }
    pub fn explain(&self) -> R<Vec<String>> {
        let d = parse(&self.task)?;
        let mut s = vec![];
        for (k, q) in self.numbers.iter().copied().enumerate() {
            if q > 0 {
                s.push(format!(
                    "{} · Angabe {} → {}",
                    ["Breite", "Lage", "Unterkante", "Oberkante", "Höhe"][k],
                    q,
                    mm(*d.values.get(q as usize - 1).ok_or(HELP)?)
                ))
            }
        }
        Ok(s)
    }
}

pub(super) fn request(s: &str, model: &str) -> R<Value> {
    let d = parse(s)?;
    let listing = d
        .values
        .iter()
        .enumerate()
        .map(|(i, &q)| format!("Nummer {} = {}", i + 1, mm(q)))
        .collect::<Vec<_>>()
        .join("\n");
    let keys = ["breite", "lage", "unterkante", "oberkante", "hoehe"];
    let opts = json!({"type":"integer","enum":(0..=d.values.len()).collect::<Vec<_>>()});
    let schema = json!({"name":"Oeffnungsmasse","strict":true,"schema":{"type":"object","properties":{
        "breite":opts,"lage":opts,"unterkante":opts,"oberkante":opts,"hoehe":opts
    },"additionalProperties":false,"required":keys}});
    let role="Ordne die nummerierten Maße einer Wandöffnung zu. Die Felder im JSON enthalten die NUMMER einer Angabe, oder 0 wenn für dieses Feld kein Maß genannt wird. Jede Nummer genau einmal. breite ist die waagrechte Öffnungsweite, lage der Abstand des Bezugspunkts entlang der Wand, unterkante ist Brüstung oder Schwelle über dem Geschoss, oberkante die obere Öffnungshöhe über dem Geschoss, hoehe ist die senkrechte Ausdehnung der Öffnung. Soll ein vorhandenes Maß bleiben und wird dafür kein Wert angegeben, setze 0. Bei Unklarheit sind alle Antworten 0.";
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":340,"stream":false,
       "response_format":{"type":"json_schema","json_schema":schema},
       "messages":[{"role":"system","content":role},{"role":"user","content":format!("{s}\n\n{listing}\n\nWelche Nummern gehören zu den Maßen?")}]}),
    )
}
pub(super) fn answer(
    t: &str,
    model: String,
    data: &Value,
    prior: Size,
    station: Station,
    hold: Hold,
) -> R<Order> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Positions {
        breite: u8,
        lage: u8,
        unterkante: u8,
        oberkante: u8,
        hoehe: u8,
    }
    let item = &data["choices"][0];
    if item["finish_reason"] != "stop" {
        return Err("Modellantwort ist unvollständig.".into());
    }
    let text = item["message"]["content"]
        .as_str()
        .filter(|v| v.len() <= 1024)
        .ok_or("Keine eindeutige Antwort.")?;
    let v: Positions = serde_json::from_str(text)
        .map_err(|_| "Erwartet werden nur die Maßnummern der Öffnung.")?;
    Order::from(
        t,
        Some(model),
        prior,
        station,
        hold,
        [v.breite, v.lage, v.unterkante, v.oberkante, v.hoehe],
    )
}
pub(super) fn local(
    server: Option<Arc<Backend>>,
    text: String,
    prior: Size,
    station: Station,
    hold: Hold,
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
        Arc::new(Backend::launch()?)
    };
    let (port, mut model) = backend.connection();
    let deadline = Instant::now() + Duration::from_secs(360);
    check()?;
    if model.is_empty() {
        let catalog = crate::agent::http(port, None, deadline)?;
        model = catalog["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell.")?
            .to_owned()
    }
    let body = request(&text, &model)?;
    check()?;
    let response = crate::agent::http(port, Some(&body), deadline)?;
    check()?;
    Ok((
        backend,
        answer(&text, model, &response, prior, station, hold)?,
    ))
}
