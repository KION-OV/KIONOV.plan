//! Auswertung im Hintergrund. Beim Zeichnen bleibt das letzte Ergebnis stehen,
//! bis der Rechendienst (LIVE-01) das neue liefert. Gerechnet wird nur, solange
//! die Zonen zu sehen sind.
use super::stand::{auswerten, Zonenstand};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::Doc;
use crate::mitrechnung::dienst::{Dienst, Lage};
use crate::mitrechnung::{Abbruch, Fach, Modellstand, Rechner, Stand};
use eframe::egui::Context;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Der Dienst unterscheidet Fächer nur über diese Kennung. Hier läuft genau
/// eines, die Kennzahlenleiste hat ihren eigenen Dienst.
const FACH: Fach = Fach::Energie;

type Ablage = Arc<Mutex<Option<Arc<Zonenstand>>>>;

struct ZonenRechner(Ablage);
impl Rechner for ZonenRechner {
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
        Self { dienst: Dienst::mit(vec![Arc::new(ZonenRechner(ablage.clone()))]), ablage }
    }
}

/// Was die Anzeige über das letzte Ergebnis wissen muss.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Zustand {
    Aktuell,
    /// Die Rechnung läuft. Ein älteres Ergebnis bleibt sichtbar.
    Laeuft,
    Fehler(String),
}

impl Hintergrund {
    fn takt(&mut self, sichtbar: bool, revision: [u64; 2], doc: &Doc, book: &Book, c: Option<&Context>) {
        if sichtbar {
            self.dienst.takt(revision, doc, book, c);
        } else {
            self.dienst.ruhen();
        }
    }
    pub fn stand(&self) -> Option<Arc<Zonenstand>> {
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
    /// Zonen sind im Plan zu sehen, weil das Fenster offen ist oder die Farben
    /// eingeschaltet sind.
    pub(crate) fn zonen_sichtbar(&self) -> bool {
        self.zonen.fenster || (self.book.zonen.sichtbar && !self.book.zonen.liste.is_empty())
    }
    /// Einmal je Bild.
    pub(crate) fn zonen_takt(&mut self, c: &Context) {
        let (sichtbar, revision) = (self.zonen_sichtbar(), self.modellrevision());
        self.zonen.hintergrund.takt(sichtbar, revision, &self.doc, &self.book, Some(c));
    }
    /// Rechnet ohne laufende Oberfläche bis zum heutigen Stand. Nur für
    /// Prüfbilder und Tests.
    pub(crate) fn zonen_abwarten(&mut self, geduld: Duration) {
        let (beginn, revision) = (Instant::now(), self.modellrevision());
        while !self.zonen.hintergrund.dienst.fertig(revision) && beginn.elapsed() < geduld {
            self.zonen.hintergrund.takt(true, revision, &self.doc, &self.book, None);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
