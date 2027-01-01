//! Berechnung im Hintergrund. Die Oberfläche ruft einmal je Bild
//! [`Plan::offenliste_takt`]. Gerechnet wird auf einer Kopie des Projekts, nach
//! kurzer Ruhe und nur, solange jemand die Liste braucht.
//!
//! Zuerst kommt die Liste mit den Angaben am Modell. Die Blätter brauchen
//! länger und folgen im zweiten Schritt.
use super::{rechnen::Speicher, Liste};
use crate::{
    app::Plan,
    detail::Book,
    kern::Doc,
    mitrechnung::{Abbruch, Modellstand},
};
use eframe::egui::Context;
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        mpsc::{channel, Receiver, TryRecvError},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// Wartezeit nach dem letzten Schritt. Länger als in der Mitrechnung, weil die
/// Blätter mehr Rechenzeit brauchen.
const RUHE: Duration = Duration::from_millis(400);
/// Reserve für tief verschachtelte Geometrie wie in der Mitrechnung.
const STAPEL: usize = 8 << 20;
const FEHLER: &str = "Die Offenliste ließ sich für diesen Stand nicht berechnen.";

/// Planstand und Fassung der Preiskataloge.
type Marke = ([u64; 2], u64);

enum Post {
    Zwischen(Liste),
    /// `None` nach einem Abbruch.
    Ende(Result<Option<Liste>, ()>),
}
struct Lauf {
    post: Receiver<Post>,
    abbruch: Abbruch,
    marke: Marke,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.abbruch.setzen();
    }
}

#[derive(Default)]
pub(crate) struct Offenliste {
    pub open: bool,
    /// Der Agent arbeitet die Liste ab, auch wenn sie nicht zu sehen ist.
    beobachtet: bool,
    speicher: Arc<Mutex<Speicher>>,
    lauf: Option<Lauf>,
    /// Zuletzt gesehener Stand und seit wann er unverändert ist.
    heute: Option<(Marke, Instant)>,
    /// Stand, für den die Rechnung zu Ende ist, auch nach einem Fehler.
    erledigt: Option<Marke>,
    liste: Option<(Marke, Arc<Liste>)>,
    fehler: bool,
    pub(super) auswahl: super::fenster::Auswahl,
}
impl Offenliste {
    /// Fertige Liste genau zu diesem Planstand.
    pub(crate) fn liste(&self, revision: [u64; 2]) -> Option<&Liste> {
        let marke = (revision, crate::richtpreise::bestand::fassung());
        self.liste.as_ref().filter(|(m, l)| *m == marke && !l.vorlaeufig).map(|(_, l)| l.as_ref())
    }
    pub(crate) fn aufnahme(&self, revision: [u64; 2]) -> Option<Arc<Liste>> {
        self.liste(revision)?;
        self.liste.as_ref().map(|(_, l)| l.clone())
    }
    pub(crate) fn wiederholen(&mut self) {
        if self.fehler { self.erledigt = None; self.fehler = false; }
    }
    /// Letzte Liste, auch wenn sie nicht mehr zum heutigen Stand gehört.
    pub(super) fn letzte(&self) -> Option<&Liste> {
        self.liste.as_ref().map(|(_, l)| l.as_ref())
    }
    pub(crate) fn fehler(&self) -> Option<&'static str> {
        self.fehler.then_some(FEHLER)
    }
    /// Rechnet mit, auch wenn die Ansicht zu ist. Für KI-15.
    pub(crate) fn beobachten(&mut self, an: bool) {
        self.beobachtet = an;
    }
    /// Anderes Projekt: Nichts vom vorigen bleibt sichtbar.
    pub(crate) fn zuruecksetzen(&mut self) {
        *self = Self { beobachtet: self.beobachtet, ..Self::default() };
    }
    fn abholen(&mut self) {
        while let Some(l) = &self.lauf {
            let marke = l.marke;
            match l.post.try_recv() {
                Ok(Post::Zwischen(liste)) => self.liste = Some((marke, Arc::new(liste))),
                Err(TryRecvError::Empty) => return,
                Ok(Post::Ende(Ok(liste))) => {
                    self.lauf = None;
                    // Ein abgebrochener Lauf gilt nicht als erledigt.
                    if let Some(liste) = liste {
                        (self.liste, self.erledigt, self.fehler) = (Some((marke, Arc::new(liste))), Some(marke), false);
                    }
                }
                Ok(Post::Ende(Err(()))) | Err(TryRecvError::Disconnected) => {
                    self.lauf = None;
                    (self.erledigt, self.fehler) = (Some(marke), true);
                }
            }
        }
    }
    /// Einmal je Bild. Kostet ohne Änderung nur einen Zahlenvergleich.
    pub(super) fn takt(&mut self, revision: [u64; 2], doc: &Doc, book: &Book, c: Option<&Context>) {
        self.abholen();
        if !self.open && !self.beobachtet {
            if self.heute.take().is_some() {
                self.lauf.iter().for_each(|l| l.abbruch.setzen());
            }
            return;
        }
        let marke = (revision, crate::richtpreise::bestand::fassung());
        if self.heute.is_none_or(|(m, _)| m != marke) {
            self.heute = Some((marke, Instant::now()));
            self.lauf.iter().filter(|l| l.marke != marke).for_each(|l| l.abbruch.setzen());
        }
        // Ein abgebrochener Lauf räumt seinen Platz selbst und weckt das Bild.
        if self.lauf.is_some() || self.erledigt == Some(marke) {
            return;
        }
        // Die erste Liste braucht keine Ruhe, vor ihr gab es noch keinen Schritt.
        let ruhe = if self.liste.is_none() { Duration::ZERO } else { RUHE };
        let rest = self.heute.map_or(Duration::ZERO, |(_, seit)| ruhe.saturating_sub(seit.elapsed()));
        if !rest.is_zero() {
            if let Some(c) = c {
                c.request_repaint_after(rest);
            }
            return;
        }
        self.starten(marke, Arc::new(Modellstand { doc: doc.clone(), book: book.clone(), revision }), c.cloned());
    }
    fn starten(&mut self, marke: Marke, modell: Arc<Modellstand>, wecken: Option<Context>) {
        let (tx, post) = channel();
        let abbruch = Abbruch::default();
        let (halt, speicher) = (abbruch.clone(), self.speicher.clone());
        let faden = std::thread::Builder::new().name("offenliste".into()).stack_size(STAPEL).spawn(move || {
            let senden = |p: Post| {
                let _ = tx.send(p);
                if let Some(c) = &wecken {
                    c.request_repaint();
                }
            };
            let mut s = speicher.lock().unwrap_or_else(|e| e.into_inner());
            let ergebnis = catch_unwind(AssertUnwindSafe(|| {
                senden(Post::Zwischen(s.modellteil(&modell, &halt)?));
                s.mit_blaettern(&modell, &halt)
            }));
            if ergebnis.is_err() {
                // Nach einem Absturz beginnt der nächste Lauf von vorn.
                *s = Speicher::default();
            }
            drop(s);
            drop(modell);
            senden(Post::Ende(ergebnis.map_err(|_| ())));
        });
        match faden {
            Ok(_) => self.lauf = Some(Lauf { post, abbruch, marke }),
            Err(_) => (self.erledigt, self.fehler) = (Some(marke), true),
        }
    }
}

impl Plan {
    pub(crate) fn offenliste_takt(&mut self, c: Option<&Context>) {
        let revision = self.modellrevision();
        self.offenliste.takt(revision, &self.doc, &self.book, c);
    }
}
