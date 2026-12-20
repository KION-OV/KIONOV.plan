use super::*;
use crate::lokal::Backend;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
pub(super) fn message(name: &str, v: &Target, h: &Edges) -> serde_json::Value {
    let schema = json!({"type":"object","properties":{
        "klasse":{"type":"string","enum":["fenster","tuer","verdeckt","offen"]},
        "hinweis":{"type":"string"},
        "pruefen":{"type":"string"}
    },"additionalProperties":false,"required":["klasse","hinweis","pruefen"]});
    json!({"model":name,"temperature":0.0,"stream":false,"max_tokens":300,
        "response_format":{"type":"json_schema","json_schema":{"name":"Wandbefund","strict":true,"schema":schema}},
        "messages":[{"role":"system","content":LOCAL},{"role":"user","content":v.local(h)}]})
}
pub(super) fn run(
    server: Option<Arc<Backend>>,
    v: &Target,
    h: &Edges,
    cancel: &AtomicBool,
) -> Result<(Reply, Method, Arc<Backend>)> {
    let stopped = || {
        if cancel.load(Ordering::Acquire) {
            Err("Prüfung beendet.")
        } else {
            Ok(())
        }
    };
    stopped()?;
    let b = if let Some(server) = server {
        server
    } else {
        Arc::new(Backend::launch()?)
    };
    stopped()?;
    let (port, mut model) = b.connection();
    let deadline = Instant::now() + Duration::from_secs(360);
    if model.is_empty() {
        let catalog = crate::agent::http(port, None, deadline)?;
        model = catalog["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell verfügbar.")?
            .to_owned()
    }
    if !plain(&model, 1) {
        return Err("Modellname ungültig.".into());
    }
    stopped()?;
    let body = message(&model, v, h);
    let response = crate::agent::http(port, Some(&body), deadline)?;
    stopped()?;
    let answer = &response["choices"][0];
    if answer["finish_reason"] != "stop" {
        return Err("Lokaler Auftrag unvollständig. Keine Änderung.".into());
    }
    let s = answer["message"]["content"]
        .as_str()
        .ok_or("Der lokale Agent hat keine Einordnung geliefert.")?;
    Ok((Reply::parse(s)?, Method::Local(model), b))
}
