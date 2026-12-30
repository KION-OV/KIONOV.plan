//! Arbeit abseits der Oberfläche. Ein verworfener Lauf bricht von selbst ab,
//! ein angehaltener wartet an der nächsten Prüfstelle.
use super::{Anfrage, R};
use crate::{
    agent::fachauftraege::{antworttext, lauf::lokal_fragen},
    lokal::Backend,
    mitrechnung::Abbruch,
};
use eframe::egui::Context;
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{channel, Receiver, TryRecvError},
        Arc, Mutex,
    },
    time::Duration,
};

const STAPEL: usize = 8 << 20;
const BEENDET: &str = "Der Lauf wurde beendet.";
const ABSTURZ: &str = "Diese Aufgabe ließ sich am heutigen Stand nicht bearbeiten.";

/// Prüfstelle für lange Arbeit.
#[derive(Clone, Default)]
pub(crate) struct Halt {
    pub(super) abbruch: Abbruch,
    pause: Arc<AtomicBool>,
}
impl Halt {
    pub(crate) fn abbruch(&self) -> &Abbruch {
        &self.abbruch
    }
    /// Wartet, solange gezeichnet wird. `Err`, wenn der Lauf verworfen ist.
    pub(crate) fn atempause(&self) -> R<()> {
        while self.pause.load(Ordering::Acquire) && !self.abbruch.gesetzt() {
            std::thread::sleep(Duration::from_millis(15));
        }
        if self.abbruch.gesetzt() {
            return Err(BEENDET.into());
        }
        Ok(())
    }
}

/// Gemeinsame Bremse aller Läufe und Zahl der noch belegten Plätze. Auch ein
/// verworfener Lauf zählt, bis er wirklich geendet hat.
#[derive(Clone, Default)]
pub(super) struct Plaetze {
    pub pause: Arc<AtomicBool>,
    belegt: Arc<AtomicUsize>,
}
impl Plaetze {
    /// Dieselbe Bremse, aber eigene Plätze.
    pub fn mit_eigenem_platz(&self) -> Self {
        Self { pause: self.pause.clone(), belegt: Arc::default() }
    }
    pub fn belegt(&self) -> usize {
        self.belegt.load(Ordering::Acquire)
    }
}
struct Platz(Arc<AtomicUsize>);
impl Drop for Platz {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

pub(super) struct Arbeiter<T> {
    rx: Receiver<R<T>>,
    halt: Halt,
}
impl<T> Drop for Arbeiter<T> {
    fn drop(&mut self) {
        self.halt.abbruch.setzen();
    }
}
impl<T: Send + 'static> Arbeiter<T> {
    pub fn starten(
        name: &str,
        plaetze: &Plaetze,
        wecken: Option<Context>,
        f: impl FnOnce(&Halt) -> R<T> + Send + 'static,
    ) -> R<Self> {
        let (tx, rx) = channel();
        let halt = Halt { abbruch: Abbruch::default(), pause: plaetze.pause.clone() };
        let hier = halt.clone();
        plaetze.belegt.fetch_add(1, Ordering::AcqRel);
        let platz = Platz(plaetze.belegt.clone());
        std::thread::Builder::new()
            .name(format!("Plan · Agent {name}"))
            .stack_size(STAPEL)
            .spawn(move || {
                let r = catch_unwind(AssertUnwindSafe(|| hier.atempause().and_then(|_| f(&hier))));
                drop(platz);
                let _ = tx.send(r.unwrap_or_else(|_| Err(ABSTURZ.into())));
                if let Some(c) = wecken {
                    c.request_repaint();
                }
            })
            .map_err(|e| format!("Der Lauf startet nicht. {e}"))?;
        Ok(Self { rx, halt })
    }
    /// `None`, solange gearbeitet wird.
    pub fn holen(&self) -> Option<R<T>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(ABSTURZ.into())),
        }
    }
}

/// Sprachmodell auf diesem Rechner. Tests setzen hier feste Antworten ein.
pub(crate) trait Sprachmodell: Send + Sync {
    fn fragen(&self, a: &Anfrage, h: &Halt) -> R<String>;
}
/// Das eingebaute Modell. Ein schon laufender Dienst wird mitbenutzt.
pub(super) struct Eingebaut(pub Mutex<Option<Arc<Backend>>>);
impl Sprachmodell for Eingebaut {
    fn fragen(&self, a: &Anfrage, h: &Halt) -> R<String> {
        let mut dienst = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let (neu, v) = lokal_fragen(dienst.clone(), h.abbruch.zeichen(), |m| a.json(m))?;
        *dienst = Some(neu);
        antworttext(&v)
    }
}
