use super::profil::Leaf;
use super::*;
use crate::lokal::Backend;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

pub(super) const EXAMPLE: &str =
    "Fensterfamilie Stulp 100 mm, Rahmen 75 mm, Teilung links 55 %, Gehflügel links";
pub(super) const LIVE:&str="Für die beiden Fenster soll der linke Flügel aktiv sein. Die sichtbare Breite in der Mitte soll 10 cm betragen, der äußere Rand jeweils 7,5 cm. Links möchte ich 55 Prozent der freien Glasbreite.";
const HINT:&str="Ein bis drei absolute Werte nennen. Beispiel „Stulp 100 mm, Rahmen 75 mm, Teilung links 55 %“.";
pub(crate) fn recognizes(s: &str) -> bool {
    let t = s.to_lowercase();
    t.contains("fensterfamilie")
        || t.contains("gehflügel")
        || t.contains("stulp")
        || t.contains("famiglia finestra")
        || t.contains("montante centrale")
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Order {
    pub task: String,
    pub source: Option<String>,
    pub prior: Config,
    pub config: Config,
    pub numbers: [u8; 3],
    pub active: u8,
}
#[derive(Clone)]
struct Number {
    mm: u32,
    percent: bool,
    field: Option<usize>,
    free: Option<usize>,
}
fn hint(w: &str, exact: bool) -> Option<usize> {
    Some(match w {
        "rahmen" | "rahmenbreite" | "telaio" => 0,
        "stulp" | "stulpbreite" | "montante" => 1,
        "teilung" | "anteil" | "ripartizione" | "quota" => 2,
        _ if exact => return None,
        "rahmenschenkel" | "einfassung" | "umrandung" | "rand" | "randprofil" | "außenrahmen"
        | "cornice" => 0,
        "mittelsteg" | "mittelprofil" | "mittelpfosten" | "mitte" | "mittelstulp"
        | "mittelteil" | "centrale" | "zentrale" => 1,
        "links" | "sinistra" => 2,
        _ => return None,
    })
}
struct Inputs {
    values: Vec<Number>,
    active: u8,
}
fn parse(t: &str) -> R<Inputs> {
    if t.trim().is_empty()
        || t.len() > 2048
        || t.chars().any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(HINT.into());
    }
    let mut norm = t.to_lowercase();
    let mut active = 0;
    for (n, terms) in [
        (
            1,
            &[
                "gehflügel links",
                "linker gehflügel",
                "der linke flügel aktiv",
                "links aktiv",
                "anta attiva a sinistra",
                "anta sinistra attiva",
            ][..],
        ),
        (
            2,
            &[
                "gehflügel rechts",
                "rechter gehflügel",
                "der rechte flügel aktiv",
                "rechts aktiv",
                "anta attiva a destra",
                "anta destra attiva",
            ][..],
        ),
    ] {
        for tag in terms {
            if norm.contains(tag) {
                if active != 0 {
                    return Err("Nur einen Gehflügel wählen.".into());
                }
                active = n;
                norm = norm.replace(tag, " ");
            }
        }
    }
    let mut s = norm.as_str();
    let mut values = Vec::new();
    let mut words = Vec::new();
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
                    | "gehflügel"
                    | "aktiv"
                    | "destra"
                    | "rechts"
                    | "breiteänderung"
                    | "rohbaubreite"
                    | "rohbauhöhe"
                    | "brüstung"
                    | "höhe"
                    | "schwelle"
                    | "abstand"
                    | "fuge"
                    | "erstellen"
            ) {
                return Err("Nur Rahmen, Stulp, linken Glasanteil und Gehflügel für die getroffene Auswahl angeben.".into());
            }
            words.push(w);
            continue;
        }
        let bytes = s.as_bytes();
        let mut n = 0;
        while n < bytes.len() && bytes[n].is_ascii_digit() {
            n += 1
        }
        if n == 0 {
            return Err(HINT.into());
        }
        if n + 1 < bytes.len() && matches!(bytes[n], b',' | b'.') && bytes[n + 1].is_ascii_digit() {
            n += 1;
            while n < bytes.len() && bytes[n].is_ascii_digit() {
                n += 1
            }
        }
        let x = s[..n].replace(',', ".").parse::<f64>().map_err(|_| HINT)?;
        s = s[n..].trim_start();
        let unit = [
            "millimeter",
            "millimetri",
            "zentimeter",
            "centimetri",
            "percento",
            "prozent",
            "cm",
            "mm",
            "%",
            "m",
        ]
        .into_iter()
        .find(|u| s.starts_with(u))
        .ok_or(HINT)?;
        s = &s[unit.len()..];
        if s.starts_with(|c: char| !c.is_whitespace() && !matches!(c, ',' | '.' | ';' | ':'))
            || values.len() >= 3
        {
            return Err(HINT.into());
        }
        let percent = matches!(unit, "percento" | "prozent" | "%");
        let mag = x * match unit {
            "mm" | "millimeter" | "millimetri" => 1.,
            "m" => 1000.,
            _ => 10.,
        };
        if !(1.0..=9999.).contains(&mag) || (mag - mag.round()).abs() > 1e-8 {
            return Err("Ganze Millimeter und Zehntelprozent verwenden.".into());
        }
        let kind = |strict| -> R<Option<usize>> {
            let list = words
                .iter()
                .filter_map(|s| hint(s, strict))
                .collect::<BTreeSet<_>>();
            if list.len() > 1 {
                return Err(
                    "Mehrere Eigenschaften vor derselben Zahl. Bitte getrennt nennen.".into(),
                );
            }
            Ok(list.into_iter().next())
        };
        let field = kind(true)?;
        let free = kind(false)?;
        if percent && free != Some(2) {
            return Err("Den Anteil links mit Prozent angeben.".into());
        }
        if !percent && free == Some(2) {
            return Err("Die Aufteilung braucht eine Angabe in Prozent.".into());
        }
        values.push(Number {
            mm: mag.round() as u32,
            field,
            free,
            percent,
        });
        words.clear()
    }
    if values.is_empty()
        || words.iter().any(|q| {
            !matches!(
                *q,
                "der"
                    | "freien"
                    | "glasbreite"
                    | "gläser"
                    | "bitte"
                    | "sein"
                    | "betragen"
                    | "nehmen"
                    | "haben"
                    | "einstellen"
                    | "im"
                    | "entwurf"
                    | "vetro"
                    | "grazie"
                    | "di"
                    | "per"
                    | "favore"
                    | "und"
                    | "e"
                    | "sind"
                    | "ein"
            )
        })
    {
        return Err(HINT.into());
    }
    Ok(Inputs { active, values })
}
impl Order {
    fn from(
        t: &str,
        prior: Config,
        source: Option<String>,
        numbers: [u8; 3],
        active: u8,
    ) -> R<Self> {
        if source
            .as_ref()
            .is_some_and(|s| s.is_empty() || s.len() > 250 || s.chars().any(|c| c.is_control()))
        {
            return Err("Modellkennung ungültig.".into());
        }
        let fields = parse(t)?;
        let mut cfg = prior.clone();
        let mut seen = BTreeSet::new();
        if active != fields.active {
            return Err("Gehflügel weicht vom Auftrag ab.".into());
        }
        match active {
            0 => (),
            1 => cfg.primary = Leaf::Left,
            2 => cfg.primary = Leaf::Right,
            _ => return Err(HINT.into()),
        }
        for (k, &n) in numbers.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let q = fields
                .values
                .get(n as usize - 1)
                .ok_or("Das Maß fehlt im Auftrag.")?;
            if !seen.insert(n)
                || q.free.is_some_and(|expected| k != expected)
                || (k == 2) != q.percent
            {
                return Err(
                    "Mindestens eine Zuordnung ist widersprüchlich. Werte einzeln prüfen.".into(),
                );
            }
            match k {
                0 => cfg.frame = q.mm,
                1 => cfg.post = q.mm,
                _ => cfg.share = q.mm,
            }
        }
        if seen.len() != fields.values.len() {
            return Err("Nicht alle Angaben sind zugeordnet.".into());
        }
        cfg.validate()?;
        if prior == cfg {
            return Err("Diese Einstellungen gelten bereits im Entwurf.".into());
        }
        Ok(Self {
            task: t.into(),
            prior,
            config: cfg,
            numbers,
            active,
            source,
        })
    }
    pub fn direct(t: &str, prior: Config) -> R<Self> {
        let entries = parse(t)?;
        let mut positions = [0; 3];
        for (n, v) in entries.values.iter().enumerate() {
            let k = v.field.ok_or(
                "Den Wert mit Rahmen, Stulp oder Teilung beschriften oder die KI zuordnen lassen.",
            )?;
            positions[k] = (n + 1) as u8
        }
        Self::from(t, prior, None, positions, entries.active)
    }
    pub fn validate(&self) -> R<()> {
        if *self
            != Self::from(
                &self.task,
                self.prior.clone(),
                self.source.clone(),
                self.numbers,
                self.active,
            )?
        {
            return Err("Auftragsdaten nachträglich verändert.".into());
        }
        Ok(())
    }
    pub fn explain(&self) -> String {
        let mut v = vec![];
        for (k, &n) in self.numbers.iter().enumerate() {
            if n > 0 {
                v.push(format!(
                    "{} aus Angabe {}",
                    ["Rahmen", "Stulp", "Teilung"][k],
                    n
                ))
            }
        }
        if self.active != 0 {
            v.push(format!("Gehflügel {}", self.config.primary.caption()))
        }
        v.join(" · ")
    }
}

pub(super) fn request(s: &str, model: &str) -> R<Value> {
    let d = parse(s)?;
    let listing = d
        .values
        .iter()
        .enumerate()
        .map(|(i, q)| {
            if q.percent {
                format!("Nummer {} = {:.1} Prozent", i + 1, q.mm as f64 / 10.)
            } else {
                format!("Nummer {} = {} mm", i + 1, q.mm)
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let keys = ["rahmen", "stulp", "links", "aktiv"];
    let opts = json!({"type":"integer","enum":(0..=d.values.len()).collect::<Vec<_>>()});
    let schema = json!({"name":"ZweifluegeligesFenster","strict":true,"schema":{"type":"object","properties":{
        "rahmen":opts,"stulp":opts,"links":opts,"aktiv":{"type":"integer","enum":[0,1,2]}
    },"additionalProperties":false,"required":keys}});
    let role="Ordne die nummerierten Maße einer zweiflügeligen Fensterfamilie zu. rahmen ist der äußere Rand, stulp das Mittelprofil zwischen den beiden Flügeln, links der prozentuale Anteil der Glasbreite auf der linken Seite. Diese drei JSON-Felder erhalten nur die NUMMER einer Angabe, oder 0 wenn sie nicht geändert werden. Jede Nummer genau einmal verwenden. Das vierte Feld aktiv bezeichnet den Gehflügel mit 1 für links, 2 für rechts und 0 falls kein Gehflügel genannt ist. Bei Unklarheit sind alle Antworten 0.";
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":340,"stream":false,
       "response_format":{"type":"json_schema","json_schema":schema},
       "messages":[{"role":"system","content":role},{"role":"user","content":format!("{s}\n\n{listing}\n\nGib die Maßnummern und die aktive Seite an.")}]}),
    )
}
pub(super) fn answer(t: &str, model: String, data: &Value, prior: Config) -> R<Order> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Positions {
        rahmen: u8,
        stulp: u8,
        links: u8,
        aktiv: u8,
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
        .map_err(|_| "Erwartet werden nur die Maßnummern und Gehflügel.")?;
    Order::from(t, prior, Some(model), [v.rahmen, v.stulp, v.links], v.aktiv)
}
pub(super) fn local(
    server: Option<Arc<Backend>>,
    text: String,
    prior: Config,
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
