//! Eigene API-Abrechnung, unabhängig von der ChatGPT-Anmeldung.
//! Ausschließlich der abgeschlossene Satz und ein festes Fachvokabular.
use ring::rand::{SecureRandom, SystemRandom};
use std::{
    io::Read,
    sync::atomic::{AtomicBool, Ordering},
};
use zeroize::Zeroizing;

const ENDPOINT: &str = "https://api.openai.com/v1/audio/transcriptions";
const LIMIT: usize = 32768;

/// Die Fensterprobe zeigt den Dienst immer als nicht eingerichtet. Ihre Bilder
/// hängen dann nicht vom Schlüssel dieses Rechners ab.
pub(crate) fn available() -> bool {
    crate::fensterprobe::size().is_none() && key().is_ok()
}

pub(super) fn key() -> Result<Zeroizing<String>, String> {
    std::env::var("OPENAI_API_KEY")
        .ok()
        .map(Zeroizing::new)
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(|| "OpenAI API · OPENAI_API_KEY fehlt oder ist ungültig.".into())
}

fn multipart(wav: &[u8], it: bool, boundary: &str) -> Zeroizing<Vec<u8>> {
    let mut body = Zeroizing::new(Vec::with_capacity(wav.len() + 2048));
    let mut add = |name: &str, value: &str| {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    };
    add("model", "gpt-transcribe");
    add("languages[]", if it { "it" } else { "de" });
    let terms: &[&str] = if it {
        &[
            "parete",
            "porta",
            "finestra",
            "laterizio",
            "solaio",
            "architrave",
            "massetto",
            "asse",
            "linea",
            "parete selezionata",
            "centro",
            "foro",
        ]
    } else {
        &[
            "Wand",
            "Tür",
            "Fenster",
            "Ziegel",
            "Rohdecke",
            "Sturz",
            "Estrich",
            "Bezugslinie",
            "Leitung",
            "ausgewählte Wand",
            "Wandverbindung",
            // Beide Verben bleiben unterscheidbar. Ein positiver Befehl
            // benötigt zusätzlich eine unabhängige akustische Gegenprobe.
            "Verbinde",
            "verhindern",
            "mittig",
            "Durchbruch",
        ]
    };
    for keyword in terms {
        add("keywords[]", keyword);
    }
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"satz.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes());
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

fn result(status: u16, bytes: &[u8], it: bool) -> Result<String, String> {
    let msg = |de: &str, ita: &str| format!("OpenAI API · {}", if it { ita } else { de });
    match status {
        200 => (),
        401 | 403 => {
            return Err(msg(
                "Schlüssel und Modellzugriff prüfen.",
                "Verifica chiave e accesso al modello.",
            ))
        }
        429 => {
            return Err(msg(
                "Kontingent oder Anfragelimit erreicht.",
                "Credito o limite di richieste esaurito.",
            ))
        }
        _ => return Err(format!("OpenAI API · HTTP {status}")),
    }
    let invalid = || {
        msg(
            "Keine eindeutige Transkription.",
            "Trascrizione non disponibile.",
        )
    };
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    #[derive(serde::Deserialize)]
    struct Response {
        text: String,
    }
    let response: Response = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let text = response.text.trim();
    if text.is_empty()
        || text.chars().count() > 800
        || text.chars().any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(invalid());
    }
    Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub(crate) struct Speech {
    agent: ureq::Agent,
    key: Zeroizing<String>,
    it: bool,
}
impl Speech {
    pub fn new(it: bool) -> Result<Self, String> {
        Ok(Self {
            agent: super::netz::http(25),
            key: key()?,
            it,
        })
    }
    pub fn hear(&self, wav: &[u8], stop: &AtomicBool) -> Result<String, String> {
        if stop.load(Ordering::Acquire) {
            return Err("Stopp".into());
        }
        if !(45..=2_000_000).contains(&wav.len()) || &wav[..4] != b"RIFF" || &wav[8..12] != b"WAVE"
        {
            return Err("WAV?".into());
        }
        let mut random = [0_u8; 16];
        SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| "OpenAI API · Multipart")?;
        let boundary = format!("kionov{:032x}", u128::from_le_bytes(random));
        let body = multipart(wav, self.it, &boundary);
        let offline = || {
            if self.it {
                "OpenAI API · Connessione interrotta."
            } else {
                "OpenAI API · Verbindung fehlgeschlagen."
            }
        };
        if stop.load(Ordering::Acquire) {
            return Err("Stopp".into());
        }
        let mut response = self
            .agent
            .post(ENDPOINT)
            .header("Authorization", format!("Bearer {}", self.key.as_str()))
            .header(
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .send(body.as_slice())
            .map_err(|_| offline())?;
        let code = response.status().as_u16();
        let mut data = Zeroizing::new(Vec::new());
        if code == 200 {
            response
                .body_mut()
                .as_reader()
                .take((LIMIT + 1) as u64)
                .read_to_end(&mut data)
                .map_err(|_| offline())?;
        }
        if stop.load(Ordering::Acquire) {
            return Err("Stopp".into());
        }
        result(code, &data, self.it)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speech_payload_has_no_project_or_credentials() {
        let pkt = multipart(b"RIFF-Test", true, "unit");
        let s = std::str::from_utf8(&pkt).unwrap();
        assert!(s.contains("gpt-transcribe") && s.contains("languages[]\"\r\n\r\nit"));
        assert!(s.contains("parete selezionata") && !s.contains("Verbinde"));
        let de = multipart(b"RIFF-Test", false, "unit");
        let de = std::str::from_utf8(&de).unwrap();
        assert!(de.contains("ausgewählte Wand") && de.contains("mittig"));
        assert!(de.contains("Verbinde") && de.contains("verhindern") && !s.contains("collega"));
        assert!(s.contains("RIFF-Test\r\n--unit--\r\n"));
        assert_eq!(s.matches("filename=").count(), 1);
        assert!(!s.contains("Bearer") && !s.contains("project") && !s.contains("prompt"));
    }
    #[test]
    fn speech_rejects_bad_responses_and_discards_late_results() {
        for code in [302, 401, 403, 429, 500] {
            let error = result(code, br#"{"text":"private"}"#, false).unwrap_err();
            assert!(!error.contains("private"));
        }
        for data in [r#"{"text":" "}"#, r#"{"message":"text"}"#, ""] {
            assert!(result(200, data.as_bytes(), false).is_err());
        }
        assert!(result(200, &vec![0; LIMIT + 1], true).is_err());
        assert_eq!(
            result(200, br#"{"text":" Diese Wand. "}"#, false).unwrap(),
            "Diese Wand."
        );
        let s = Speech {
            agent: super::super::netz::http(1),
            key: Zeroizing::new(String::new()),
            it: false,
        };
        assert_eq!(s.hear(&[], &AtomicBool::new(true)).unwrap_err(), "Stopp");
    }
}
