//! KOD-05 · Prüfung im Hintergrund. Das Zeichnen wartet nie auf sie.
//!
//! Ein neuer Modellstand bricht den laufenden Lauf ab. Erst nach kurzer Ruhe
//! entsteht eine Kopie des Projekts, auf der ein eigener Faden rechnet.
use super::*;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};

const RUHE: Duration = Duration::from_millis(250);
const ABSTURZ: &str = "Dieser Stand ließ sich nicht prüfen.";

struct Lauf {
    rx: Receiver<Option<Ergebnis>>,
    stop: Arc<AtomicBool>,
    revision: [u64; 2],
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(super) struct Dienst {
    gesehen: Option<([u64; 2], Instant)>,
    lauf: Option<Lauf>,
    /// Zuletzt fertiges Ergebnis mit seinem Planstand.
    ergebnis: Option<([u64; 2], Ergebnis)>,
    fehler: Option<[u64; 2]>,
}
impl Dienst {
    /// Ergebnis genau zu diesem Planstand.
    pub fn aktuell(&self, revision: [u64; 2]) -> Option<&Ergebnis> {
        self.ergebnis.as_ref().filter(|e| e.0 == revision).map(|e| &e.1)
    }
    /// Letztes Ergebnis, auch wenn der Plan inzwischen weiter ist.
    pub fn letztes(&self) -> Option<&Ergebnis> {
        self.ergebnis.as_ref().map(|e| &e.1)
    }
    pub fn fehler(&self, revision: [u64; 2]) -> Option<&'static str> {
        (self.fehler == Some(revision)).then_some(ABSTURZ)
    }
    pub fn fertig(&self, revision: [u64; 2]) -> bool {
        self.aktuell(revision).is_some() || self.fehler(revision).is_some()
    }
    pub fn ruhen(&mut self) {
        (self.lauf, self.gesehen) = (None, None);
    }

    /// Einmal je Bild. `true`, solange noch ein Ergebnis aussteht.
    pub fn takt(&mut self, revision: [u64; 2], doc: &Doc, book: &Book) -> bool {
        if self.gesehen.is_none_or(|g| g.0 != revision) {
            self.gesehen = Some((revision, Instant::now()));
        }
        if let Some(l) = self.lauf.take_if(|l| l.revision == revision) {
            match l.rx.try_recv() {
                Ok(Some(e)) => self.ergebnis = Some((revision, e)),
                Err(TryRecvError::Empty) => self.lauf = Some(l),
                Ok(None) | Err(TryRecvError::Disconnected) => self.fehler = Some(revision),
            }
        } else {
            self.lauf = None;
        }
        if self.fertig(revision) {
            return false;
        }
        let ruhig = self.gesehen.is_some_and(|g| g.1.elapsed() >= RUHE);
        if self.lauf.is_none() && ruhig {
            let (tx, rx) = channel();
            let stop = Arc::new(AtomicBool::new(false));
            let (worker, stand) = (stop.clone(), (doc.clone(), book.clone()));
            // Ein Absturz schließt nur den Kanal. Die Oberfläche läuft weiter.
            std::thread::spawn(move || {
                let _ = tx.send(pruefen(&stand.0, &stand.1, Umfang::Alles, &worker));
            });
            self.lauf = Some(Lauf { rx, stop, revision });
        }
        true
    }
}

impl Plan {
    /// Neben den Kennzahlen, einmal je Bild. Ohne Angaben zur Prüfung und ohne
    /// geöffneten Bereich ruht der Dienst.
    pub(crate) fn kollision_takt(&mut self, c: &eframe::egui::Context) {
        let ohne = self.book.durchbruchsanfragen.leer() && self.book.durchbrueche.leer();
        if !self.kollision.open && self.book.kollisionen.leer() && ohne {
            self.kollision.dienst.ruhen();
            return;
        }
        let revision = self.modellrevision();
        self.durchbruch_nachfuehren(revision); // KOD-06
        if self.kollision.dienst.takt(revision, &self.doc, &self.book) {
            c.request_repaint_after(Duration::from_millis(80));
            return;
        }
        self.verfall_melden(revision);
    }
    /// Nennt eine Ausnahme oder Zustimmung einmal, wenn sie durch eine Änderung
    /// verfällt.
    fn verfall_melden(&mut self, revision: [u64; 2]) {
        if self.kollision.gemeldet == Some(revision) {
            return;
        }
        let Some(e) = self.kollision.dienst.aktuell(revision) else { return };
        let mut jetzt: Vec<(String, String)> = e
            .befunde
            .iter()
            .filter(|b| matches!(b.zustand, Zustand::Verfallen(_)))
            .map(|b| (b.schluessel.clone(), format!("{} · {}.", b.titel, b.zustand.titel())))
            .collect();
        // KOD-06: Auch ohne Befund, etwa wenn die Leitung weggezogen ist.
        let anfragen = crate::durchbruch::verfallen(&self.doc, &self.book);
        jetzt.extend(anfragen.into_iter().map(|(id, text)| (crate::durchbruch::kennung(id), text)));
        // Beim ersten Ergebnis nach dem Öffnen ist noch nichts passiert.
        let erstes = self.kollision.gemeldet.replace(revision).is_none();
        let alt = std::mem::replace(&mut self.kollision.verfallen, jetzt.iter().map(|x| x.0.clone()).collect());
        if let Some((_, text)) = jetzt.into_iter().find(|x| !erstes && !alt.contains(&x.0)) {
            self.note(text, true);
        }
    }
    /// Wartet auf das Ergebnis zum heutigen Stand. Nur für Prüfbilder und Tests.
    pub(crate) fn kollision_abwarten(&mut self, geduld: Duration) {
        let (beginn, revision) = (Instant::now(), self.modellrevision());
        while self.kollision.dienst.takt(revision, &self.doc, &self.book) && beginn.elapsed() < geduld {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
