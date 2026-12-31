//! Freitext lokal strukturieren. Weder Bild noch Gelände verlassen den Entwurfsdialog.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const RULES: &str = r#"Extrahiere ein deutsches Raumprogramm für ein einzelnes Geschoss. Nur kompaktes JSON. Beispiel {"rooms":[{"name":"Wohnen","area":28,"side":"Süd"},{"name":"Küche","near":"Wohnen"}],"entry":"West"}. Ausschließlich ausdrücklich verlangte Räume und Wünsche übernehmen. Jeden Raum einzeln wiederholen, auch bei gleicher Nutzung. Erlaubte Namen für name und near: Wohnen, Küche, Schlafen, Kind, Büro, Bad, Gäste, Atelier, Technik, Essen, WC. area ist eine Zahl in Quadratmetern. side und entry sind Nord, Ost, Süd oder West. Fehlende Angaben weglassen. Kein Flur. Bei unbekannten Räumen oder unklarem Auftrag nur {}."#;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    rooms: Vec<Room>,
    entry: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Room {
    name: String,
    area: Option<f64>,
    side: Option<String>,
    near: Option<String>,
}
pub(super) fn checked(raw: &str) -> R<String> {
    if raw.len() > 4096 {
        return Err("Raumprogramm zu umfangreich.".into());
    }
    let program: Program = serde_json::from_str(raw)
        .map_err(|_| "Raumprogramm unklar. Wünsche präzisieren oder manuell eingeben.")?;
    let known = |n: &str| {
        matches!(
            n,
            "Wohnen"
                | "Küche"
                | "Schlafen"
                | "Kind"
                | "Büro"
                | "Bad"
                | "Gäste"
                | "Atelier"
                | "Technik"
                | "Essen"
                | "WC"
        )
    };
    let side = |s: &str| varianten::SIDES.contains(&s);
    let count = program.rooms.len();
    let mut list = Vec::new();
    for r in program.rooms {
        if !known(&r.name)
            || r.near.as_deref().is_some_and(|s| !known(s))
            || r.side.as_deref().is_some_and(|s| !side(s))
        {
            return Err("Raum oder Orientierung unbekannt.".into());
        }
        let mut line = r.name;
        if let Some(area) = r.area {
            if !(1.0..=2000.).contains(&area) {
                return Err("Ungültige Raumfläche.".into());
            }
            line.push_str(&format!(" {area} m²"));
        }
        if let Some(s) = r.side {
            line.push_str(&format!(" {s}"))
        }
        if let Some(n) = r.near {
            line.push_str(&format!(" neben {n}"))
        }
        list.push(line);
    }
    if let Some(s) = program.entry {
        if !side(&s) {
            return Err("Eingangsseite prüfen.".into());
        }
        list.push(format!("Eingang {s}"));
    }
    let text = list.join(", ");
    if varianten::Brief::parse(&text)?.rooms.len() != count {
        return Err("Raumanzahl prüfen.".into());
    }
    Ok(text)
}
#[derive(Default)]
pub(super) struct Job(pub Arc<AtomicBool>);
impl Drop for Job {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release)
    }
}

pub(super) fn run(
    server: Option<Arc<crate::lokal::Backend>>,
    brief: &str,
    stop: &AtomicBool,
) -> R<String> {
    checked(&roh(server, brief, stop, RULES)?)
}

pub(super) fn roh(
    server: Option<Arc<crate::lokal::Backend>>,
    brief: &str,
    stop: &AtomicBool,
    regeln: &'static str,
) -> R<String> {
    if brief.trim().is_empty() || brief.chars().count() > 900 {
        return Err("Raumwünsche in maximal 900 Zeichen eingeben.".into());
    }
    let server = match server {
        Some(v) => v,
        None => Arc::new(crate::lokal::Backend::launch_while(|| {
            !stop.load(Ordering::Acquire)
        })?),
    };
    let (port, model) = server.connection();
    let body = serde_json::json!({"model":model,"temperature":0.0,"stream":false,"max_tokens":650,"response_format":{"type":"json_object"},"messages":[{"role":"system","content":regeln},{"role":"user","content":brief}]});
    let reply = crate::agent::http_abortable(
        port,
        Some(&body),
        Instant::now() + Duration::from_secs(180),
        Some(stop),
    )?;
    let text = reply["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("Keine lokale Modellantwort.")?;
    Ok(text.to_owned())
}
#[test]
fn entwurf_agent_begrenzt_auf_raumdaten() {
    let valid = r#"{"rooms":[{"name":"Wohnen","area":30,"side":"Süd"},{"name":"Küche","near":"Wohnen"}],"entry":"West"}"#;
    assert_eq!(
        checked(valid).unwrap(),
        "Wohnen 30 m² Süd, Küche neben Wohnen, Eingang West"
    );
    for bad in [
        valid.replace("30", "-3"),
        valid.replace("West", "Ost, Bad"),
        valid.replace("Küche", "Datei"),
        valid.replace("entry", "operation"),
        valid.replace("Süd", "Oben"),
    ] {
        assert!(checked(&bad).is_err());
    }
}
