//! Auswertung im Hintergrund, nur solange das Fenster offen ist. Beim Zeichnen
//! bleibt das letzte Ergebnis stehen, bis der Rechendienst (LIVE-01) das neue
//! liefert.
use super::stand::{auswerten, Huellstand};
use crate::app::Plan;
use crate::mitrechnung::dienst::{Dienst, Lage};
use crate::mitrechnung::{Abbruch, Fach, Modellstand, Rechner, Stand};
use eframe::egui::Context;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Eigener Dienst mit genau einem Fach, wie bei den thermischen Zonen.
const FACH: Fach = Fach::Energie;

type Ablage = Arc<Mutex<Option<Arc<Huellstand>>>>;

struct Huellrechner(Ablage);
impl Rechner for Huellrechner {
    fn fach(&self) -> Fach {
        FACH
    }
    fn rechne(&self, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        if abbruch.gesetzt() {
            return Ok(None);
        }
        let neu = Arc::new(auswerten(&m.doc, &m.book)?);
        // Ein überholtes Ergebnis darf ein neueres nicht ersetzen.
        if abbruch.gesetzt() {
            return Ok(None);
        }
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(neu);
        Ok(Some(Stand::default()))
    }
}

pub(super) struct Hintergrund {
    dienst: Dienst,
    ablage: Ablage,
}
impl Default for Hintergrund {
    fn default() -> Self {
        let ablage = Ablage::default();
        Self { dienst: Dienst::mit(vec![Arc::new(Huellrechner(ablage.clone()))]), ablage }
    }
}

/// Was die Anzeige über das letzte Ergebnis wissen muss.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Zustand {
    Aktuell,
    Laeuft,
    Fehler(String),
}

impl Hintergrund {
    pub fn stand(&self) -> Option<Arc<Huellstand>> {
        self.ablage.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn zustand(&self, revision: [u64; 2]) -> Zustand {
        match self.dienst.lage(FACH, revision) {
            Lage::Aktuell => Zustand::Aktuell,
            Lage::Fehler => Zustand::Fehler(self.dienst.fehler(FACH).unwrap_or("Die Auswertung scheiterte.").to_owned()),
            Lage::Wartet | Lage::Veraltet => Zustand::Laeuft,
        }
    }
}

impl Plan {
    /// Einmal je Bild.
    pub(crate) fn huelle_takt(&mut self, c: &Context) {
        let revision = self.modellrevision();
        let dienst = &mut self.gebaeudehuelle.hintergrund.dienst;
        if self.gebaeudehuelle.fenster {
            dienst.takt(revision, &self.doc, &self.book, Some(c));
        } else {
            dienst.ruhen();
        }
    }
    /// Rechnet ohne laufende Oberfläche bis zum heutigen Stand. Nur für
    /// Prüfbilder und Tests.
    pub(crate) fn huelle_abwarten(&mut self, geduld: Duration) {
        let (beginn, revision) = (Instant::now(), self.modellrevision());
        while !self.gebaeudehuelle.hintergrund.dienst.fertig(revision) && beginn.elapsed() < geduld {
            self.gebaeudehuelle.hintergrund.dienst.takt(revision, &self.doc, &self.book, None);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
