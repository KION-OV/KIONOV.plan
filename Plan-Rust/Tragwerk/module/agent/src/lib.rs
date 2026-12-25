//! Zugang zum KI-Agenten für Tragwerk, Bewehrung und Holzbau.
//! Der Anschluss liegt im aktuellen egui-Kontext, nie im Fachentwurf.
//!
//! STR-17: Eingebaut in PLAN läuft jede Anfrage über den [`Anbieter`] von
//! PLAN. Eigene Anmeldung, Schlüssel und Prozessstart gibt es nur nach
//! [`eigenstaendig`], das ruft allein das Prüfwerkzeug auf.
mod anbieter;
mod chatgpt;
mod dialog;
pub mod grenze;
mod modell;
pub use anbieter::{anbieten, Anbieter, Format, Lage};
pub use dialog::Einrichtung;
use egui::{Context, Id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::Duration;

type R<T> = Result<T, String>;
const GRENZE: usize = 512 * 1024;
const ABBRUCH: &str = "Anfrage abgebrochen oder Stand geändert.";
static EIGENSTAENDIG: AtomicBool = AtomicBool::new(false);

/// Erlaubt die eigene Einrichtung mit Anmeldung, Schlüsseln und Prozessstart.
/// Nur für `tragwerk-pruefung`, nie aus PLAN.
pub fn eigenstaendig() {
    EIGENSTAENDIG.store(true, Ordering::Release);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
enum Wahl {
    #[default]
    Aus,
    Lokal,
    Server,
    ChatGPT,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Adresse {
    basis: String,
    modell: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profil {
    anbieter: Wahl,
    lokal: Adresse,
    server: Adresse,
    chatgpt: String,
}
impl Default for Profil {
    fn default() -> Self {
        let vorgabe = |name: &str| {
            ["KIONOV_AI_", "KIONOV_ASTRA_"].iter().find_map(|praefix| {
                std::env::var(format!("{praefix}{name}"))
                    .ok()
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
            })
        };
        let port = vorgabe("PORT")
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|p| *p > 0)
            .unwrap_or(18473);
        let modell = vorgabe("MODEL")
            .filter(|s| modellname(s))
            .unwrap_or_else(|| "grat".to_owned());
        Self {
            anbieter: Wahl::Aus,
            lokal: Adresse {
                basis: format!("http://127.0.0.1:{port}/v1"),
                modell,
            },
            server: Adresse::default(),
            chatgpt: String::new(),
        }
    }
}
fn modellname(m: &str) -> bool {
    !m.is_empty()
        && m.len() <= 200
        && m.is_ascii()
        && !m.starts_with("sk-")
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".:/_-@+".contains(c))
        && !m.contains("://")
}
impl Profil {
    fn pruefen(&self) -> R<()> {
        for (x, lokal) in [(&self.lokal, true), (&self.server, false)] {
            if !x.basis.is_empty() {
                modell::ziel(&x.basis, lokal)?;
            }
            if !x.modell.is_empty() && !modellname(&x.modell) {
                return Err("Modellkennung ohne Leerzeichen und Zugangsdaten angeben.".into());
            }
        }
        if !self.chatgpt.is_empty() && !modellname(&self.chatgpt) {
            return Err("Ungültige ChatGPT-Modellkennung.".into());
        }
        if self.anbieter != Wahl::Aus && !modellname(self.modell()) {
            return Err("Bitte ein Modell auswählen oder die Kennung eintragen.".into());
        }
        self.ziel().map(|_| ())
    }
    fn modell(&self) -> &str {
        match self.anbieter {
            Wahl::Aus => "",
            Wahl::Lokal => &self.lokal.modell,
            Wahl::Server => &self.server.modell,
            Wahl::ChatGPT => &self.chatgpt,
        }
    }
    fn ziel(&self) -> R<String> {
        match self.anbieter {
            Wahl::Aus => Ok("Ohne KI".into()),
            Wahl::Lokal => modell::ziel(&self.lokal.basis, true),
            Wahl::Server => modell::ziel(&self.server.basis, false),
            Wahl::ChatGPT => Ok("ChatGPT · OpenAI über Codex".into()),
        }
    }
    fn titel(&self) -> String {
        let name = match self.anbieter {
            Wahl::Aus => return "Ohne KI".into(),
            Wahl::Lokal => "Lokal",
            Wahl::Server => "Modellserver",
            Wahl::ChatGPT => "ChatGPT",
        };
        format!("{name} · {}", self.modell())
    }
}

struct Nachfrage {
    ziel: String,
    modell: String,
    inhalt: String,
    antwort: mpsc::Sender<bool>,
    aktiv: Arc<AtomicBool>,
    erstellt: std::time::Instant,
}
/// Woher die Antworten kommen.
#[derive(Clone)]
enum Quelle {
    /// Eigene Einrichtung des Prüfwerkzeugs.
    Eigen(Profil, mpsc::Sender<Nachfrage>),
    /// STR-17: PLAN mit seiner Anmeldung, Modellwahl und Freigabe. Die Lage
    /// ist der Stand beim Holen des Clients.
    Plan(Arc<dyn Anbieter>, Lage),
}
#[derive(Clone)]
pub struct Client {
    quelle: Quelle,
    aktiv: Arc<AtomicBool>,
}
fn id() -> Id {
    Id::new("KIONOV.struct/ki-verbindung")
}
impl Client {
    pub fn fuer(ctx: &Context) -> R<Self> {
        let mut c = ctx.data(|d| d.get_temp::<Client>(id())).ok_or(
            "Der KI-Agent ist hier nicht angeschlossen. Alle Eingaben gehen auch von Hand.",
        )?;
        match &mut c.quelle {
            Quelle::Eigen(profil, _) if profil.anbieter == Wahl::Aus => {
                return Err("Der KI-Agent ist ausgeschaltet. Über Einstellungen kannst du ein Modell auswählen.".into());
            }
            Quelle::Eigen(..) => {}
            Quelle::Plan(a, lage) => *lage = a.lage(),
        }
        c.pruefen()?;
        Ok(c)
    }
    /// Direkter Anschluss an einen Dienst auf diesem Rechner, für Tests.
    #[doc(hidden)]
    pub fn lokal(modell: String, port: u16) -> R<Self> {
        if port == 0 {
            return Err("Port fehlt.".into());
        }
        let mut profil = Profil {
            anbieter: Wahl::Lokal,
            ..Default::default()
        };
        profil.lokal = Adresse {
            basis: format!("http://127.0.0.1:{port}/v1"),
            modell,
        };
        profil.pruefen()?;
        Ok(Self {
            quelle: Quelle::Eigen(profil, mpsc::channel().0),
            aktiv: Arc::new(AtomicBool::new(true)),
        })
    }
    pub fn modell(&self) -> &str {
        match &self.quelle {
            Quelle::Eigen(profil, _) => profil.modell(),
            Quelle::Plan(_, lage) => &lage.modell,
        }
    }
    pub fn titel(&self) -> String {
        match &self.quelle {
            Quelle::Eigen(profil, _) => profil.titel(),
            Quelle::Plan(_, lage) => lage.titel.clone(),
        }
    }
    /// Externer Textauftrag ohne Werkzeuge, mit Freigabe vor dem Senden.
    pub fn chatgpt(&self) -> bool {
        match &self.quelle {
            Quelle::Eigen(profil, _) => profil.anbieter == Wahl::ChatGPT,
            Quelle::Plan(_, lage) => lage.format == Format::Freigabe,
        }
    }
    /// Lokales Sprachmodell mit Antwort nach JSON-Schema.
    pub fn grat(&self) -> bool {
        match &self.quelle {
            Quelle::Eigen(profil, _) => {
                profil.anbieter != Wahl::ChatGPT && profil.modell().eq_ignore_ascii_case("grat")
            }
            Quelle::Plan(_, lage) => lage.format == Format::Lokal,
        }
    }
    /// Größter Umfang eines Textteils in Bytes.
    pub fn text_bytes(&self) -> usize {
        match &self.quelle {
            Quelle::Eigen(..) => GRENZE,
            Quelle::Plan(_, lage) => lage.text_bytes.min(GRENZE),
        }
    }
    fn pruefen(&self) -> R<()> {
        if !self.aktiv.load(Ordering::Acquire) {
            return Err(ABBRUCH.into());
        }
        match &self.quelle {
            Quelle::Eigen(profil, _) => profil.pruefen(),
            // Der aktuelle Stand zählt, nicht der beim Holen des Clients.
            Quelle::Plan(a, _) => a.lage().sperre.map_or(Ok(()), Err),
        }
    }
    /// Aufruf im Fachthread. Extern geht nichts ohne Freigabe hinaus.
    pub fn senden(&self, ctx: &Context, mut body: Value) -> R<Value> {
        self.pruefen()?;
        if !body.is_object() || !body["messages"].is_array() {
            return Err("Ungültiger Nachrichtenaufbau.".into());
        }
        body["model"] = Value::String(self.modell().into());
        if !self.grat() {
            body.as_object_mut().unwrap().remove("chat_template_kwargs");
        }
        if body.to_string().len() > GRENZE {
            return Err("Anfrage zu groß. Auswahl verkleinern.".into());
        }
        let antwort = match &self.quelle {
            Quelle::Eigen(profil, eingang) => self.eigen(ctx, profil, eingang, &body),
            Quelle::Plan(a, lage) => {
                // Zwischen Vorbereiten und Senden darf der Anbieter nicht wechseln.
                let jetzt = a.lage();
                if (jetzt.format, &jetzt.modell) != (lage.format, &lage.modell) {
                    return Err(
                        "Unter „KI und Konto“ wurde etwas geändert. Bitte erneut fragen.".into(),
                    );
                }
                a.senden(ctx, body, &self.aktiv)
            }
        }?;
        if !self.aktiv.load(Ordering::Acquire) {
            return Err(ABBRUCH.into());
        }
        Ok(antwort)
    }
    /// Eigener Weg des Prüfwerkzeugs. Nur das lokale Modell darf ohne
    /// zusätzlichen Sendedialog direkt antworten.
    fn eigen(
        &self,
        ctx: &Context,
        profil: &Profil,
        eingang: &mpsc::Sender<Nachfrage>,
        body: &Value,
    ) -> R<Value> {
        let ziel = profil.ziel()?;
        if matches!(profil.anbieter, Wahl::ChatGPT | Wahl::Server) {
            let (tx, rx) = mpsc::channel();
            let inhalt = if self.chatgpt() {
                chatgpt::auftrag(body)?
            } else {
                serde_json::to_string_pretty(body).map_err(|e| e.to_string())?
            };
            eingang
                .send(Nachfrage {
                    ziel: ziel.clone(),
                    modell: self.modell().into(),
                    inhalt,
                    antwort: tx,
                    aktiv: self.aktiv.clone(),
                    erstellt: std::time::Instant::now(),
                })
                .map_err(|_| ABBRUCH)?;
            ctx.request_repaint();
            if rx.recv_timeout(Duration::from_secs(300)) != Ok(true) {
                return Err(ABBRUCH.into());
            }
        }
        self.pruefen()?;
        match profil.anbieter {
            Wahl::Aus => Err("KI ausgeschaltet.".into()),
            Wahl::Lokal | Wahl::Server => {
                modell::anfrage(&ziel, body.clone(), profil.anbieter == Wahl::Server)
            }
            Wahl::ChatGPT => chatgpt::anfrage(self.modell(), body, self.aktiv.clone()),
        }
    }
}
impl Client {
    #[doc(hidden)]
    pub fn lokaltest(ctx: &Context, modell: String, port: u16) -> R<()> {
        let c = Self::lokal(modell, port)?;
        ctx.data_mut(|d| d.insert_temp(id(), c));
        Ok(())
    }
}
#[cfg(test)]
mod eingebaut;
