//! Ausschließlich offizielle HTTPS-Endpunkte. Keine Umleitungen, keine
//! Konsole mit Anfrageinhalt, keine automatische Wiederholung eines Auftrags.
use super::{Abbruch, Resultat};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
use std::time::Duration;
use url::Url;
use zeroize::Zeroizing;
pub(super) const ISSUER: &str = "https://auth.openai.com";
pub(super) const RESOURCE: &str = "https://api.openai.com/v1";
pub(super) const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const CONFIG: &str = "https://auth.openai.com/.well-known/openid-configuration";
pub(super) const USAGE: &str = "https://chatgpt.com/settings/usage";

pub(super) fn tls_provider() {
    // Der im lokalen Windows-GNU-Build verfügbare rustls-Provider ist ring.
    // Die Auswahl ist auf diese Installation begrenzt, kein TLS ohne Prüfung.
    #[allow(
        deprecated,
        reason = "ring bietet derzeit keine hybriden Post-Quanten-Verfahren"
    )]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

pub(super) fn http(seconds: u64) -> ureq::Agent {
    tls_provider();
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .timeout_connect(Some(Duration::from_secs(12)))
        .user_agent(concat!("KIONOV.plan/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}
fn unavailable(_: ureq::Error) -> String {
    "OpenAI ist gerade nicht erreichbar. Internetverbindung und Uhrzeit prüfen. Der Entwurf bleibt erhalten.".into()
}
fn status(code: u16) -> Resultat<()> {
    match code {
        200 => Ok(()),
        401 => Err("Sitzung abgelaufen. Melde dich erneut bei ChatGPT an.".into()),
        403 => Err(
            "Für dieses Konto fehlt eine Freigabe. Prüfe Modell, Arbeitsbereich und Plannutzung."
                .into(),
        ),
        429 => Err(
            "Nutzungslimit erreicht. In ChatGPT die Nutzung prüfen oder lokal weiterarbeiten."
                .into(),
        ),
        400 | 404 => {
            Err("Anfrage abgelehnt. Bitte Modellliste aktualisieren oder erneut anmelden.".into())
        }
        _ => Err(format!(
            "OpenAI meldet HTTP {code}. Der Auftrag wurde nicht übernommen."
        )),
    }
}
fn read_json(r: ureq::http::Response<ureq::Body>) -> Resultat<Value> {
    status(r.status().as_u16())?;
    let mut buffer = Zeroizing::new(Vec::new());
    r.into_body()
        .into_reader()
        .take(2_000_001)
        .read_to_end(&mut buffer)
        .map_err(|_| "Verbindung beim Empfang unterbrochen.")?;
    if buffer.len() > 2_000_000 {
        return Err("Antwort zu groß.".into());
    }
    serde_json::from_slice(&buffer).map_err(|_| "OpenAI hat unlesbare Daten geliefert.".into())
}
pub(super) fn token(fields: &[(&str, &str)]) -> Resultat<Value> {
    let r = http(35)
        .post(TOKEN)
        .send_form(fields.iter().copied())
        .map_err(unavailable)?;
    if r.status().as_u16() == 400 {
        return Err("ChatGPT-Anmeldung abgelaufen oder abgelehnt. Bitte erneut anmelden.".into());
    }
    read_json(r)
}
fn trusted(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str() == Some("auth.openai.com")
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
            && u.fragment().is_none()
            && u.query().is_none()
    })
}
fn discovery(field: &str) -> Resultat<String> {
    let meta = read_json(http(18).get(CONFIG).call().map_err(unavailable)?)?;
    let url = meta[field]
        .as_str()
        .ok_or("OpenAI-Anmeldedaten sind unvollständig.")?;
    if meta["issuer"] != ISSUER || !trusted(url) {
        return Err("Unbekannter OpenAI-Anmeldedienst.".into());
    }
    Ok(url.into())
}
pub(super) fn signing_keys() -> Resultat<Value> {
    let url = discovery("jwks_uri")?;
    read_json(http(18).get(&url).call().map_err(unavailable)?)
}
pub(super) fn revoke(refresh: &str, client: &str) -> Resultat<()> {
    let url = discovery("revocation_endpoint")?;
    for pass in 0..2 {
        match http(12).post(&url).send_form([
            ("token", refresh),
            ("token_type_hint", "refresh_token"),
            ("client_id", client),
        ]) {
            Ok(r) if r.status().as_u16() == 200 => return Ok(()),
            Ok(r) if r.status().as_u16() < 500 => break,
            _ if pass == 0 => std::thread::sleep(Duration::from_millis(650)),
            _ => (),
        }
    }
    Err("Abmeldung bei OpenAI nicht bestätigt.".into())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Model {
    pub slug: String,
    pub name: String,
}
fn catalog(data: Value) -> Resultat<Vec<Model>> {
    let rows = data["models"]
        .as_array()
        .ok_or("Für dieses Konto ist kein ChatGPT-Modellkatalog verfügbar.")?;
    let mut list = Vec::<Model>::new();
    for row in rows.iter().filter(|r| r["visibility"] == "list") {
        let Some(slug) = row["slug"].as_str() else {
            continue;
        };
        if slug.is_empty()
            || slug.len() > 160
            || slug.chars().any(|c| c.is_control())
            || list.iter().any(|m| m.slug == slug)
        {
            continue;
        }
        let name = row["display_name"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() < 200)
            .unwrap_or(slug);
        list.push(Model {
            slug: slug.into(),
            name: name.into(),
        });
    }
    if list.is_empty() {
        return Err("Kein freigegebenes Modell im gewählten Konto.".into());
    }
    Ok(list)
}
pub(super) fn models(token: &str) -> Resultat<Vec<Model>> {
    let r = http(35)
        .get(format!("{RESOURCE}/models"))
        .header("Authorization", format!("Bearer {token}"))
        .call()
        .map_err(unavailable)?;
    catalog(read_json(r)?)
}
fn body(slug: &str, rules: &str, content: &str) -> Value {
    json!({"model":slug,"store":false,"stream":true,"instructions":rules,
        "input":[{"role":"user","content":[{"type":"input_text","text":content}]}]})
}
fn image_body(slug: &str, rules: &str, text: &str, png: &[u8]) -> Value {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mut request = body(slug, rules, text);
    let mut url = String::from("data:image/png;base64,");
    STANDARD.encode_string(png, &mut url);
    request["input"][0]["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"input_image","image_url":url,"detail":"auto"}));
    request
}
pub(super) fn image(
    token: &str,
    slug: &str,
    rules: &str,
    text: &str,
    png: &[u8],
    cancel: &Abbruch,
) -> Resultat<String> {
    cancel.check()?;
    transmit(token, image_body(slug, rules, text, png), cancel).map(|r| r.0)
}
pub(super) fn stream(
    token: &str,
    slug: &str,
    rules: &str,
    text: &str,
    cancel: &Abbruch,
) -> Resultat<String> {
    measured(token, slug, rules, text, cancel).map(|r| r.0)
}
#[derive(Default, Debug)]
pub(super) struct Receipt {
    pub model: Option<String>,
    pub tokens: Option<(u64, u64)>,
}
impl Receipt {
    fn read(v: &Value) -> Self {
        let usage = &v["usage"];
        Self {
            model: v["model"]
                .as_str()
                .filter(|s| {
                    !s.trim().is_empty() && s.len() <= 160 && !s.chars().any(char::is_control)
                })
                .map(str::to_owned),
            tokens: usage["input_tokens"]
                .as_u64()
                .zip(usage["output_tokens"].as_u64()),
        }
    }
}
pub(super) fn measured(
    token: &str,
    slug: &str,
    rules: &str,
    text: &str,
    cancel: &Abbruch,
) -> Resultat<(String, Receipt)> {
    transmit(token, body(slug, rules, text), cancel)
}
fn plan_error(code: &str) -> Option<&'static str> {
    match code{
        "subscription_sharing_usage_limit_exceeded"=>Some("ChatGPT meldet ein Nutzungslimit für diesen Auftrag. Prüfe App-Limit und Plan in ChatGPT. Der Entwurf bleibt lokal."),
        "subscription_sharing_usage_unavailable"=>Some("ChatGPT kann die Plannutzung gerade nicht prüfen. Anmeldung bleibt erhalten. Später erneut versuchen."),
        _=>None,
    }
}
fn transmit(token: &str, input: Value, cancel: &Abbruch) -> Resultat<(String, Receipt)> {
    cancel.check()?;
    let r = http(320)
        .post(format!("{RESOURCE}/responses"))
        .header("Authorization", format!("Bearer {token}"))
        .header("Accept", "text/event-stream")
        .send_json(input)
        .map_err(unavailable)?;
    let code = r.status().as_u16();
    if code != 200 {
        let mut bytes = Zeroizing::new(Vec::new());
        if r.into_body()
            .into_reader()
            .take(65536)
            .read_to_end(&mut bytes)
            .is_ok()
        {
            if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                if let Some(msg) = v["error"]["code"].as_str().and_then(plan_error) {
                    return Err(msg.into());
                }
            }
        }
        status(code)?;
        return Err("ChatGPT-Auftrag nicht abgeschlossen.".into());
    }
    events(r.into_body().into_reader(), cancel)
}
// Ein fertig wirkendes JSON aus einem abgebrochenen Strom reicht nie zur Übernahme.
fn events(r: impl Read, cancel: &Abbruch) -> Resultat<(String, Receipt)> {
    let mut buffer = BufReader::new(r.take(8 * 1024 * 1024));
    let mut line = String::new();
    let mut data = String::new();
    let mut text = String::new();
    loop {
        cancel.check()?;
        line.clear();
        let n = buffer
            .read_line(&mut line)
            .map_err(|_| "Verbindung beim Lesen der Antwort unterbrochen.")?;
        let s = line.trim_end_matches(['\r', '\n']);
        if let Some(part) = s.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n')
            }
            data.push_str(part.trim_start());
            if data.len() > 2_000_000 {
                return Err("Einzelantwort zu groß.".into());
            }
        } else if s.is_empty() && !data.is_empty() {
            if data.trim() == "[DONE]" {
                break;
            }
            let ev: Value =
                serde_json::from_str(&data).map_err(|_| "Unverständliche ChatGPT-Antwort.")?;
            data.clear();
            match ev["type"].as_str() {
                Some("response.output_text.delta") => {
                    text.push_str(ev["delta"].as_str().ok_or("Textteil fehlt.")?);
                    if text.len() > 256_000 {
                        return Err(
                            "Zeichenauftrag zu umfangreich. Bitte in Schritte teilen.".into()
                        );
                    }
                }
                Some("response.completed") => {
                    if ev["response"]["status"] != "completed" {
                        break;
                    }
                    let mut final_text = String::new();
                    if let Some(items) = ev["response"]["output"].as_array() {
                        for item in items {
                            if item["type"] == "message" {
                                for v in item["content"]
                                    .as_array()
                                    .ok_or("Unvollständige Modellantwort.")?
                                {
                                    if v["type"] == "refusal" {
                                        return Err("ChatGPT hat diesen Auftrag abgelehnt.".into());
                                    }
                                    if v["type"] == "output_text" {
                                        final_text
                                            .push_str(v["text"].as_str().ok_or("Text fehlt.")?)
                                    }
                                }
                            }
                        }
                    }
                    if !final_text.is_empty() && !text.is_empty() && text != final_text {
                        return Err(
                            "Die bestätigte Antwort stimmt nicht mit dem Verlauf überein.".into(),
                        );
                    }
                    if text.is_empty() {
                        text = final_text
                    }
                    if text.trim().is_empty() || text.len() > 256_000 {
                        break;
                    }
                    cancel.check()?;
                    return Ok((text, Receipt::read(&ev["response"])));
                }
                Some("response.refusal.delta") => return Err("Der Auftrag wurde abgelehnt.".into()),
                Some("response.failed" | "error" | "response.incomplete") => {
                    let code = ev["response"]["error"]["code"]
                        .as_str()
                        .or(ev["error"]["code"].as_str())
                        .or(ev["code"].as_str())
                        .unwrap_or("");
                    if let Some(msg) = plan_error(code) {
                        return Err(msg.into());
                    }
                    if code.contains("limit") || code.contains("quota") {
                        status(429)?
                    }
                    break;
                }
                _ => (),
            }
        }
        if n == 0 {
            break;
        }
    }
    Err("Keine vollständig bestätigte Antwort. Der Plan bleibt unverändert.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nur_ein_bildausschnitt_und_die_gezeigten_masse() {
        let data = image_body("konto-test", "Regeln", "Öffnung 850 mm", b"1234");
        assert_eq!(
            data,
            json!({"model":"konto-test","instructions":"Regeln","store":false,"stream":true,"input":[{"role":"user","content":[{"type":"input_text","text":"Öffnung 850 mm"},{"type":"input_image","image_url":"data:image/png;base64,MTIzNA==","detail":"auto"}]}]})
        );
        let c = Abbruch::default();
        c.stop();
        assert!(image("dummy", "konto-test", "Regeln", "Text", &[], &c).is_err());
    }
    #[test]
    fn katalog_ist_kontogebunden() {
        let m=catalog(json!({"models":[{"visibility":"hide","slug":"abc"},{"visibility":"list","slug":"gpt-6.2-sol","display_name":"Sol"},{"visibility":"list","slug":"gpt-6.2-sol"}]})).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].name, "Sol");
        assert!(catalog(json!({"data":[{"id":"fremd"}]})).is_err());
    }
    #[test]
    fn kontingent_nur_nach_abschluss() {
        let run = |v: Value| events(format!("data: {v}\n\n").as_bytes(), &Abbruch::default());
        let (_,receipt)=run(json!({"type":"response.completed","response":{"status":"completed","model":"test-model","usage":{"input_tokens":88,"output_tokens":12},"output":[{"type":"message","content":[{"type":"output_text","text":"ok"}]}]}})).unwrap();
        assert_eq!(receipt.model.as_deref(), Some("test-model"));
        assert_eq!(receipt.tokens, Some((88, 12)));
        assert!(Receipt::read(&json!({"usage":{"input_tokens":1}}))
            .tokens
            .is_none());
        for (code, part) in [
            ("subscription_sharing_usage_limit_exceeded", "App-Limit"),
            ("subscription_sharing_usage_unavailable", "Anmeldung bleibt"),
        ] {
            let error = run(json!({"type":"response.failed","response":{"error":{"code":code}}}))
                .unwrap_err();
            assert!(error.contains(part));
        }
    }
    #[test]
    #[ignore = "Nur explizit online, ohne Anmeldung und ohne Projektdaten"]
    fn oeffentliche_anmeldung_erreichbar() -> Resultat<()> {
        let keys = signing_keys()?;
        assert!(keys["keys"].as_array().is_some_and(|k| !k.is_empty()));
        let r = http(20)
            .get(format!("{RESOURCE}/models"))
            .call()
            .map_err(unavailable)?;
        assert_eq!(r.status().as_u16(), 401);
        Ok(())
    }
    #[test]
    fn nur_ein_abgeschlossener_stream_zaehlt() {
        let a = Abbruch::default();
        let first="event: response.output_text.delta\r\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"{}\"}\r\n\r\n";
        let last =
            "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n\n";
        assert_eq!(
            events(format!("{first}{last}").as_bytes(), &a).unwrap().0,
            "{}"
        );
        for bad in [
            "",
            "data: [DONE]\n\n",
            "data: {\"type\":\"response.failed\"}\n\n",
            "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"incomplete\"}}\n\n",
        ] {
            assert!(events(format!("{first}{bad}").as_bytes(), &a).is_err());
        }
        a.stop();
        assert!(events(format!("{first}{last}").as_bytes(), &a).is_err());
    }
    #[test]
    fn anfrage_ohne_dateien_und_ohne_speicherung() {
        let b = body("test", "Regeln", "nur Auswahl");
        assert_eq!(b["stream"], true);
        assert_eq!(b["store"], false);
        assert_eq!(b["input"][0]["content"][0]["text"], "nur Auswahl");
        for k in [
            "temperature",
            "metadata",
            "previous_response_id",
            "background",
            "max_output_tokens",
            "tools",
        ] {
            assert!(b.get(k).is_none())
        }
        assert!(trusted("https://auth.openai.com/a"));
        for u in [
            "http://auth.openai.com/a",
            "https://auth.openai.com.example.net",
            "https://user@auth.openai.com/xyz",
            "https://auth.openai.com:8443/x",
        ] {
            assert!(!trusted(u))
        }
        assert!(status(429).is_err());
    }
}
