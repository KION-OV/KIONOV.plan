use super::{eingriff::Edit, staende::R, *};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::{Duration, Instant};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    steps: Vec<Edit>,
}
fn parse(s: &str, ids: &[u32]) -> R<Vec<Edit>> {
    let r: Reply =
        serde_json::from_str(s).map_err(|_| "Antwort enthält keinen eindeutigen Umbauauftrag.")?;
    if !(1..=12).contains(&r.steps.len()) || r.steps.iter().any(|e| !ids.contains(&e.id())) {
        return Err("Kein eindeutiges Bauteil im aktuellen Geschoss. Auftrag präzisieren.".into());
    }
    Ok(r.steps)
}
// Bei einer einzelnen benannten Richtung bestimmt der Auftrag die Achse.
// Das Modell identifiziert das Objekt und liefert den Betrag in Metern.
fn directed(text: &str, mut steps: Vec<Edit>) -> R<Vec<Edit>> {
    let text = text.to_lowercase().replace(',', ".");
    let words: Vec<_> = text
        .split_whitespace()
        .map(|s| s.trim_matches(|c: char| !c.is_alphanumeric() && c != '-'))
        .collect();
    let directions: Vec<_> = words
        .windows(2)
        .filter_map(|pair| match pair {
            ["nach", "westen" | "west"] => Some((-1., 0.)),
            ["nach", "osten" | "ost"] => Some((1., 0.)),
            ["nach", "norden" | "nord"] => Some((0., -1.)),
            ["nach", "süden" | "süd"] => Some((0., 1.)),
            _ => None,
        })
        .collect();
    if directions.is_empty() {
        return Ok(steps);
    }
    let err =
        "Richtung oder Maß nicht eindeutig. Bitte je Auftrag nur einen Versatz vorschlagen lassen.";
    let ([(x, y)], [Edit::Move(id, dx, dy)]) = (directions.as_slice(), steps.as_mut_slice()) else {
        return Err(err.into());
    };
    if words
        .iter()
        .any(|w| matches!(*w, "nicht" | "kein" | "keine" | "statt" | "oder"))
    {
        return Err(err.into());
    }
    for pair in words.windows(2) {
        if matches!(pair[0], "tür" | "wand" | "fenster")
            && pair[1].parse::<u32>().is_ok_and(|v| v != *id)
        {
            return Err("Bauteilnummer widerspricht dem Auftrag.".into());
        }
    }
    let dist = dx.hypot(*dy);
    if dist < 0.0001 || !dist.is_finite() || dx.abs().min(dy.abs()) > 1e-8 {
        return Err(err.into());
    }
    for pair in words.windows(2) {
        let scale = match pair[1] {
            "mm" => 0.001,
            "cm" => 0.01,
            "m" | "meter" => 1.,
            _ => continue,
        };
        if let Ok(n) = pair[0].parse::<f64>() {
            if (dist - n * scale).abs() > 1e-7 {
                return Err("Modellvorschlag weicht vom angegebenen Maß ab.".into());
            }
        }
    }
    *dx = x * dist;
    *dy = y * dist;
    Ok(steps)
}
#[test]
fn akte_richtung() {
    for (word, x, y) in [
        ("Osten", 0.6, 0.),
        ("Westen", -0.6, 0.),
        ("Norden", 0., -0.6),
        ("Süden", 0., 0.6),
    ] {
        let q = directed(
            &format!("Tür 8 um 60 cm nach {word}"),
            vec![Edit::Move(8, 0., 0.6)],
        )
        .unwrap();
        assert!(matches!(q[0],Edit::Move(8,a,b) if (a,b)==(x,y)));
    }
    for t in [
        "Tür 7 nach Westen",
        "Wand 8 um 9 cm nach Osten",
        "Nicht nach Westen",
        "nach Osten oder nach Norden",
    ] {
        assert!(directed(t, vec![Edit::Move(8, 0., 0.6)]).is_err());
    }
}
pub(super) struct Job {
    pub rx: mpsc::Receiver<R<Vec<Edit>>>,
    stop: Arc<AtomicBool>,
    pub at: (u64, usize, String),
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
pub(super) fn stamp(p: &Plan) -> (u64, usize, String) {
    (
        p.revision.epoch(),
        p.book.index(),
        p.book.identity.key(&format!("storey/{}", p.book.index())),
    )
}
pub(super) fn start(p: &Plan, text: &str) -> R<Job> {
    if text.trim().is_empty() || text.chars().count() > 900 {
        return Err("Auftrag mit bis zu 900 Zeichen eingeben.".into());
    }
    let mut items = vec![];
    let mut ids = vec![];
    for i in p
        .doc
        .items
        .iter()
        .filter(|v| v.kind == Kind::Wall || v.kind.is_opening())
    {
        ids.push(i.id);
        items.push(format!(
            "{} {} ({:.2},{:.2}) bis ({:.2},{:.2}), Länge {:.2}, Wand {}",
            name(i.kind),
            i.id,
            i.a.x,
            i.a.y,
            i.b.x,
            i.b.y,
            width(i),
            i.host
        ));
    }
    if ids.is_empty() || ids.len() > 120 {
        return Err("Für den lokalen Vorschlag ein Geschoss mit 1–120 Bauteilen verwenden.".into());
    }
    let request = format!(
        "Geschoss in Metern, X Osten, Y Süden.\n{}\nAuftrag: {}",
        items.join("\n"),
        text
    );
    let text = text.to_owned();
    let stop = Arc::new(AtomicBool::new(false));
    let running = stop.clone();
    let server = p.server.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> R<Vec<Edit>> {
            let server = match server {
                Some(v) => v,
                None => Arc::new(crate::lokal::Backend::launch_while(|| {
                    !running.load(Ordering::Acquire)
                })?),
            };
            let (port, model) = server.connection();
            let instructions = r#"Übersetze nur verlangte Eingriffe in ein JSON-Objekt {"steps":[{"open":[42,3.0,0.9]}]}. Ein Schlüssel je Schritt. Erlaubt: move=[id,dx,dy] in m, cut=[wand_id,von,bis] Teilabbruch ab Wandanfang in m, open=[wand_id,mitte,breite] neue Tür in m, replace=[wand_id,dicke] in m, keep=id wiederherstellen, wing=[ostwand_id,start,spanne,tiefe] Ostanbau in m. 100 cm = 1 m. Keine zusätzlichen Eingriffe. Bei unklarer Zuordnung leere steps."#;
            let body = serde_json::json!({"model":model,"temperature":0.0,"stream":false,"max_tokens":800,"response_format":{"type":"json_object"},"messages":[{"role":"system","content":instructions},{"role":"user","content":request}]});
            let reply = crate::agent::http_abortable(
                port,
                Some(&body),
                Instant::now() + Duration::from_secs(180),
                Some(&running),
            )?;
            parse(
                reply["choices"][0]["message"]["content"]
                    .as_str()
                    .ok_or("Keine Modellantwort.")?,
                &ids,
            )
            .and_then(|v| directed(&text, v))
        })();
        let _ = tx.send(result);
    });
    Ok(Job {
        rx,
        stop,
        at: stamp(p),
    })
}
#[test]
fn akte_ki_format() {
    for s in [
        r#"{"steps":[]}"#,
        r#"{"steps":[{"delete":1}]}"#,
        r#"{"steps":[{"move":[2,1,0]}]}"#,
        r#"{"steps":[{"keep":1}],"apply":true}"#,
    ] {
        assert!(parse(s, &[1]).is_err());
    }
    assert!(matches!(
        parse(r#"{"steps":[{"cut":[1,1.1,2.6]}]}"#, &[1]).unwrap()[0],
        Edit::Cut(1, _, _)
    ));
}
