//! KI-10 · Weg einer Anfrage zum Sprachmodell. Lokal läuft sie nur über die
//! Rechneradresse 127.0.0.1. Extern gilt unverändert die Einzelfreigabe aus
//! „KI und Konto“, sie liegt in [`crate::konto::massauftrag`].
use super::{antworttext, Anfrage, R};
use crate::lokal::Backend;
use eframe::egui::Context;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};

const FRIST: Duration = Duration::from_secs(360);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Weg {
    /// Eingebautes Sprachmodell auf diesem Rechner.
    Lokal,
    /// ChatGPT nach Prüfung und Freigabe des Ausschnitts.
    Freigabe,
}

/// Was „KI und Konto“ gerade vorgibt.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Einstellung {
    pub ohne_ki: bool,
    pub eingebaut: bool,
    /// Ein Anbieter wurde ausdrücklich gewählt.
    pub gewaehlt: bool,
    /// ChatGPT ist gewählt oder als Konto aktiv.
    pub chatgpt: bool,
}
impl Einstellung {
    pub fn aus(k: &crate::konto::Konto) -> Self {
        Self {
            ohne_ki: k.manual(),
            eingebaut: k.builtin(),
            gewaehlt: k.configured(),
            chatgpt: k.provider_label() == "ChatGPT",
        }
    }
    /// Bestimmt den Weg oder sagt, warum es keinen gibt. Es wird nie auf einen
    /// anderen Dienst ausgewichen.
    pub fn weg(self, modell: impl FnOnce() -> bool) -> R<Weg> {
        if self.ohne_ki {
            return Err("KI ist ausgeschaltet. Es wurde nichts gesendet. Unter „KI und Konto“ einrichten oder einen fertigen Auftrag als JSON einfügen.".into());
        }
        if self.chatgpt {
            return Ok(Weg::Freigabe);
        }
        if self.gewaehlt && !self.eingebaut {
            return Err("Fachaufträge laufen mit dem eingebauten Sprachmodell oder mit ChatGPT. Der gewählte Modellserver ist dafür noch nicht angeschlossen. Es wurde nichts gesendet.".into());
        }
        if !modell() {
            return Err("Das lokale Sprachmodell ist nicht eingerichtet. Es wurde nichts gesendet. Ein fertiger Auftrag lässt sich als JSON einfügen.".into());
        }
        Ok(Weg::Lokal)
    }
}

type Ergebnis = R<(Option<Arc<Backend>>, String)>;

/// Laufende lokale Anfrage. Verwerfen bricht sie ab.
pub(crate) struct Lauf {
    pub anfrage: Anfrage,
    pub seit: Instant,
    rx: mpsc::Receiver<Ergebnis>,
    halt: Arc<AtomicBool>,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.halt.store(true, Ordering::Release);
    }
}
impl Lauf {
    pub fn starten(anfrage: Anfrage, server: Option<Arc<Backend>>, c: &Context) -> R<Self> {
        let (tx, rx) = mpsc::channel();
        let halt = Arc::new(AtomicBool::new(false));
        let (stopp, ctx, frage) = (halt.clone(), c.clone(), anfrage.clone());
        std::thread::Builder::new()
            .name("Plan · Fachauftrag lokal".into())
            .spawn(move || {
                let _ = tx.send(fragen(server, &frage, &stopp));
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            anfrage,
            seit: Instant::now(),
            rx,
            halt,
        })
    }
    /// Lauf, dessen Antwort der Test selbst liefert. Ohne Dienst.
    #[cfg(test)]
    pub fn probe(anfrage: Anfrage) -> (Self, mpsc::Sender<Ergebnis>) {
        let (tx, rx) = mpsc::channel();
        let lauf = Self {
            anfrage,
            seit: Instant::now(),
            rx,
            halt: Arc::new(AtomicBool::new(false)),
        };
        (lauf, tx)
    }
    /// `None`, solange das Sprachmodell rechnet.
    pub fn holen(&self) -> Option<Ergebnis> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err("Der lokale Auftrag wurde unterbrochen.".into()))
            }
        }
    }
}

fn fragen(server: Option<Arc<Backend>>, a: &Anfrage, halt: &AtomicBool) -> Ergebnis {
    let (dienst, antwort) = lokal_fragen(server, halt, |modell| {
        let mut paket = a.json(modell);
        // Nur den gemeinsamen Präfix auf dem lokalen Dienst weiterverwenden.
        if a.fach.name == "fachwahl" {
            paket["cache_prompt"] = serde_json::Value::Bool(true);
        }
        paket
    })?;
    #[cfg(test)]
    if a.fach.name == "fachwahl" {
        if let Some(t) = antwort.get("timings") {
            println!("Lokale Fachwahl · Eingabe {} Token / {} ms · Antwort {} Token / {} ms · Cache {}",
                t["prompt_n"], t["prompt_ms"], t["predicted_n"], t["predicted_ms"], t["cache_n"]);
        }
    }
    Ok((Some(dienst), antworttext(&antwort)?))
}

/// Fragt den Dienst auf diesem Rechner und startet ihn bei Bedarf. STR-17: Auch
/// das Tragwerk nutzt diesen Weg, die Anfrage baut der Aufrufer.
pub(crate) fn lokal_fragen(
    server: Option<Arc<Backend>>,
    halt: &AtomicBool,
    anfrage: impl FnOnce(&str) -> serde_json::Value,
) -> R<(Arc<Backend>, serde_json::Value)> {
    let frist = Instant::now() + FRIST;
    let dienst = match server {
        Some(s) => s,
        None => Arc::new(Backend::launch_while(|| !halt.load(Ordering::Acquire))?),
    };
    let (port, mut modell) = dienst.connection();
    if modell.is_empty() {
        let katalog = crate::agent::http_abortable(port, None, frist, Some(halt))?;
        modell = katalog["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Sprachmodell gefunden.")?
            .to_owned();
    }
    let antwort = crate::agent::http_abortable(port, Some(&anfrage(&modell)), frist, Some(halt))?;
    Ok((dienst, antwort))
}
