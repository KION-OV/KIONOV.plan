//! GPT-Live über eine einzelne, ausdrücklich gestartete WebSocket-Verbindung.
//! Niemals einen ChatGPT-Token verwenden, umleiten oder automatisch neu verbinden.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    io::ErrorKind,
    net::{TcpStream, ToSocketAddrs},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tungstenite::{
    client::IntoClientRequest, http::HeaderValue, protocol::WebSocketConfig,
    stream::MaybeTlsStream, Message, WebSocket,
};
use zeroize::Zeroizing;
type R<T> = Result<T, String>;
pub(crate) const MODEL: &str = "gpt-live-1.1";
const OFFLINE: &str = "GPT-Live · Verbindung unterbrochen. Keine automatische Wiederholung.";
pub(crate) struct Wire {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    pending: std::collections::HashSet<String>,
    sequence: u64,
}
fn start(it: bool) -> Value {
    let lang = if it { "Italian" } else { "German" };
    json!({"type":"session.start","session":{
        "model": MODEL, "store":false, "delegation":{"type":"client"},
        "audio":{"format":{"type":"audio/pcm","rate":16000},"output":{"voice":"marin"}},
        "instructions":format!("You are the voice of KIONOV CAD for architects. Speak concise {lang}. Stay silent until spoken to and listen when interrupted.

Delegation policy
The backend is CAD. Only CAD knows the selected wall, door, dimensions and open questions.
Delegate to the backend once per complete utterance when the user asks about the drawing or wants to edit it.
Delegate to the backend even when the size is missing. 'Mach die Tür breiter' or 'Allarga la porta' requires a lookup of the current door width before any clarification. Wait for CAD to supply its question.
Delegate to the backend when the user answers a CAD question, even with just 'Um zehn Zentimeter', 'Di dieci centimetri' or a measurement. Do not combine utterances.
Do not delegate greetings or unrelated conversation.

Ask questions supplied by CAD. Never invent measurements. Only report success from a verified CAD result. Preserve exact measurements, conflicts and warnings. Do not repeat commands.
Read verified CAD findings as supplied in {lang}, without summarizing or adding a follow-up. Read numbers as words. Keep the exact status of requests and authorizations. A pending request already exists in CAD. Do not ask the user to create it or imply permission to cut.
Vocabulary: Wand, tragende Innenwand, Ziegel, Tür, Sturz, Deckenanschluss, Nettofläche, Laibung, parete interna portante, laterizio, porta, solaio, superficie netta, imbotti.")
    }})
}
pub(crate) enum Frame {
    Caption(bool, String, u64, u64),
    Audio(Vec<u8>),
    Delegate(String),
    Closed,
    Other,
}
fn decode(v: &Value) -> R<Frame> {
    let bad = "GPT-Live · Ungültiges Ereignis.";
    Ok(match v["type"].as_str().ok_or(bad)? {
        "session.input_transcript.delta" | "session.output_transcript.delta" => {
            let input = v["type"] == "session.input_transcript.delta";
            let (a, b) = (
                v["start_ms"].as_u64().ok_or(bad)?,
                v["end_ms"].as_u64().ok_or(bad)?,
            );
            if b < a || b > 86_400_000 {
                return Err(bad.into());
            }
            Frame::Caption(input, v["delta"].as_str().ok_or(bad)?.into(), a, b)
        }
        "session.output_audio.delta" => {
            let bytes = STANDARD
                .decode(v["delta"].as_str().ok_or(bad)?)
                .map_err(|_| bad)?;
            if bytes.len() % 2 != 0 || bytes.len() > 128000 {
                return Err(bad.into());
            }
            Frame::Audio(bytes)
        }
        "session.delegation.created" if v["delegation"]["target"] == "client" => {
            let id = v["delegation"]["id"]
                .as_str()
                .filter(|id| !id.is_empty() && id.len() < 256)
                .ok_or(bad)?;
            Frame::Delegate(id.into())
        }
        "session.closed" => Frame::Closed,
        "error" => {
            let code = v["error"]["code"]
                .as_str()
                .filter(|s| {
                    s.len() <= 65 && s.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
                })
                .unwrap_or("API");
            return Err(format!("GPT-Live · {code} · Sitzung beendet."));
        }
        _ => Frame::Other,
    })
}
impl Wire {
    pub fn connect(it: bool, stop: &AtomicBool) -> R<Self> {
        super::netz::tls_provider();
        let mut req = "wss://api.openai.com/v1/live/sessions"
            .into_client_request()
            .map_err(|_| OFFLINE)?;
        let key = super::transkription::key()?;
        let bearer = Zeroizing::new(format!("Bearer {}", key.as_str()));
        let mut header = HeaderValue::from_str(&bearer).map_err(|_| OFFLINE)?;
        header.set_sensitive(true);
        req.headers_mut().insert("authorization", header);
        let timeout = Duration::from_secs(8);
        let tcp = ("api.openai.com", 443)
            .to_socket_addrs()
            .map_err(|_| OFFLINE)?
            .take(4)
            .find_map(|addr| {
                if stop.load(Ordering::Acquire) {
                    None
                } else {
                    TcpStream::connect_timeout(&addr, timeout).ok()
                }
            })
            .ok_or(OFFLINE)?;
        tcp.set_read_timeout(Some(timeout)).map_err(|_| OFFLINE)?;
        tcp.set_write_timeout(Some(timeout)).map_err(|_| OFFLINE)?;
        tcp.set_nodelay(true).map_err(|_| OFFLINE)?;
        if stop.load(Ordering::Acquire) {
            return Err("Stopp".into());
        }
        let config = WebSocketConfig::default()
            .max_frame_size(Some(512 * 1024))
            .max_message_size(Some(512 * 1024));
        let (socket, _) = tungstenite::client_tls_with_config(req, tcp, Some(config), None)
            .map_err(|e| match e {
                tungstenite::HandshakeError::Failure(tungstenite::Error::Http(r)) => format!(
                    "GPT-Live · HTTP {} · API-Zugriff prüfen.",
                    r.status().as_u16()
                ),
                _ => "GPT-Live · WebSocket-Verbindung fehlgeschlagen.".into(),
            })?;
        let mut wire = Self {
            socket,
            pending: Default::default(),
            sequence: 0,
        };
        if let MaybeTlsStream::Rustls(conn) = wire.socket.get_mut() {
            conn.sock
                .set_read_timeout(Some(Duration::from_millis(12)))
                .map_err(|_| OFFLINE)?;
            conn.sock
                .set_write_timeout(Some(Duration::from_secs(2)))
                .map_err(|_| OFFLINE)?;
        } else {
            return Err(OFFLINE.into());
        }
        if stop.load(Ordering::Acquire) {
            return Err("Stopp".into());
        }
        wire.send(start(it))?;
        let t = Instant::now();
        while t.elapsed() < timeout && !stop.load(Ordering::Acquire) {
            let Some(v) = wire.next()? else { continue };
            if v["type"] == "session.started" {
                if v["session"]["model"] != MODEL
                    || v["session"]["delegation"]["type"] != "client"
                    || v["session"]["audio"]["format"]["rate"] != 16000
                {
                    #[cfg(test)]
                    println!(
                        "Konfiguration {:?} {:?} {:?}",
                        v["session"]["model"],
                        v["session"]["delegation"]["type"],
                        v["session"]["audio"]["format"]
                    );
                    return Err(
                        "GPT-Live · Modell, Delegation oder Audioformat nicht bestätigt.".into(),
                    );
                }
                return Ok(wire);
            }
            decode(&v)?;
        }
        Err("GPT-Live · Sitzung nicht gestartet.".into())
    }
    fn send(&mut self, v: Value) -> R<()> {
        self.socket
            .send(Message::Text(v.to_string().into()))
            .map_err(|_| OFFLINE.into())
    }
    pub fn pcm(&mut self, chunk: &[u8]) -> R<()> {
        if chunk.len() != 3200 {
            return Err("GPT-Live · 100 ms PCM erforderlich.".into());
        }
        self.send(json!({"type":"session.input_audio.append","audio":STANDARD.encode(chunk)}))
    }
    pub fn accept(&mut self, id: &str, queued: bool, findings: bool) -> R<()> {
        if queued && findings {
            return self.update(
                id,
                "Local CAD validation pending. No change confirmed yet.",
                true,
            );
        }
        let status = if queued {
            "Passed to the local CAD queue for validation only. Result will appear on screen. Never claim success."
        } else {
            "No clear complete CAD input. Ask the user to repeat."
        };
        self.update(id, status, false)
    }
    pub fn finding(&mut self, id: &str, text: &str) -> R<()> {
        self.update(id, &format!("Verified CAD result: {text}"), false)
    }
    fn update(&mut self, id: &str, status: &str, silent: bool) -> R<()> {
        if self.pending.len() >= 16 {
            return Err("GPT-Live · Ausstehende Rückmeldungen prüfen.".into());
        }
        self.sequence += 1;
        let event = format!("cad_ack_{}", self.sequence);
        let event_type = if silent {
            "session.thinking.append"
        } else {
            "session.commentary.append"
        };
        self.send(json!({"type":event_type,"event_id":event,"delegation_id":id,"content":status}))?;
        self.pending.insert(event);
        Ok(())
    }
    #[cfg(test)]
    pub fn acknowledged(&self) -> bool {
        self.pending.is_empty()
    }
    fn next(&mut self) -> R<Option<Value>> {
        match self.socket.read() {
            Ok(Message::Text(t)) => serde_json::from_str(&t)
                .map(Some)
                .map_err(|_| OFFLINE.into()),
            Ok(Message::Close(_)) => Err(OFFLINE.into()),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                Ok(None)
            }
            Err(_) => Err(OFFLINE.into()),
        }
    }
    pub fn read(&mut self) -> R<Frame> {
        match self.next()? {
            Some(v)
                if v["type"] == "session.commentary.appended"
                    || v["type"] == "session.thinking.appended" =>
            {
                if let Some(id) = v["client_event_id"].as_str() {
                    self.pending.remove(id);
                }
                Ok(Frame::Other)
            }
            Some(v) => decode(&v),
            None => Ok(Frame::Other),
        }
    }
    pub fn finish(mut self) -> R<()> {
        self.send(json!({"type":"session.close"}))?;
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(5) {
            if let Some(v) = self.next()? {
                if v["type"] == "session.closed" {
                    #[cfg(test)]
                    println!("Sitzung beendet · {:?}", v["usage"]);
                    let _ = self.socket.close(None);
                    return Ok(());
                }
                // Ein manueller Stopp beendet die Übertragung sofort. Noch
                // ausstehende Bestätigungen können dann verworfen werden.
                // Trotzdem auf den Abschluss mit dem tatsächlichen Verbrauch warten.
                if v["type"] == "error"
                    && v["error"]["code"] == "context_injection_incomplete"
                    && v["error"]["client_event_id"]
                        .as_str()
                        .is_some_and(|id| self.pending.remove(id))
                {
                    continue;
                }
                decode(&v)?;
            }
        }
        Err("GPT-Live · Sitzungsende unbestätigt.".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpt_live_protocol() {
        let v = start(true);
        assert_eq!(v["session"]["model"], MODEL);
        assert_eq!(v["session"]["delegation"], json!({"type":"client"}));
        assert!(decode(&json!({"type":"session.output_audio.delta","delta":"AA=="})).is_err());
        assert!(decode(
            &json!({"type":"session.input_transcript.delta","start_ms":4,"end_ms":2,"delta":"Wand"})
        )
        .is_err());
        assert!(matches!(
            decode(
                &json!({"type":"session.delegation.created","delegation":{"id":"a","target":"other"}})
            ),
            Ok(Frame::Other)
        ));
    }
}
