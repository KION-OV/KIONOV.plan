//! LIVE-01 · Rechendienst im Hintergrund.
//!
//! Die Oberfläche ruft einmal je Bild [`Dienst::takt`]. Ein neuer Modellstand
//! bricht laufende Rechnungen sofort ab. Nach kurzer Ruhe entsteht eine Kopie
//! des Projekts, auf der alle Fächer getrennt rechnen, schnelle zuerst.
//!
//! Je Fach läuft höchstens eine Rechnung. Reagiert ein Fach langsam auf den
//! Abbruch, wartet nur dieses Fach. So sammeln sich keine alten Läufe an.
use super::{Abbruch, Fach, Kennwert, Modellstand, Rechner, Stand};
use crate::{detail::Book, kern::Doc};
use eframe::egui::Context;
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        mpsc::{channel, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};

/// Wartezeit nach dem letzten Schritt. Mehrere schnelle Schritte ergeben so
/// nur eine Kopie und einen Lauf.
const RUHE: Duration = Duration::from_millis(120);
/// Reserve für tief verschachtelte Geometrie. Belegt wird nur, was gebraucht wird.
const STAPEL: usize = 8 << 20;

pub(super) const ABSTURZ: &str = "Dieses Fach konnte den Stand nicht berechnen. Die übrigen Fächer rechnen weiter.";
const VORZEITIG: &str = "Die Rechnung endete ohne Ergebnis.";
const KEINE_ZAHL: &str = "Die Rechnung lieferte keinen gültigen Zahlenwert.";

/// Eindeutiger Modellstand. Beim Laden eines Projekts beginnt die
/// Bearbeitungsuhr von vorn, deshalb gehört die Projektnummer dazu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Marke {
    projekt: u64,
    /// KOS-02: Fassung der geladenen Preiskataloge.
    preise: u64,
    revision: [u64; 2],
}

struct Antwort {
    ergebnis: Result<Option<Stand>, String>,
    dauer: Duration,
}
enum Post {
    /// Erste Rückmeldung aus [`Rechner::sofort`]. Die Rechnung läuft weiter.
    Zwischen(Stand),
    Ende(Antwort),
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

#[derive(Clone, Debug)]
pub(crate) struct Ergebnis {
    marke: Marke,
    pub stand: Stand,
    pub dauer: Duration,
}

/// Ergebnis vor dem letzten Schritt als Bezug für „+3.200 €“.
#[derive(Clone, Debug)]
pub(crate) struct Vorher {
    pub werte: Vec<Kennwert>,
    /// Anzahl offener Angaben im früheren Ergebnis.
    pub offen: usize,
    /// So viele Schritte liegen zwischen beiden Ergebnissen.
    pub schritte: u64,
}

/// Was die Leiste über ein Fach sagen darf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lage {
    /// Noch kein Ergebnis zu diesem Projekt.
    Wartet,
    /// Ein früheres Ergebnis bleibt sichtbar, gilt aber nicht mehr.
    Veraltet,
    Aktuell,
    /// Die Rechnung zum heutigen Stand ist gescheitert.
    Fehler,
}

struct Platz {
    rechner: Arc<dyn Rechner>,
    lauf: Option<Lauf>,
    /// Stand, für den dieses Fach fertig ist, auch nach einem Fehler.
    erledigt: Option<Marke>,
    ergebnis: Option<Ergebnis>,
    /// Nur für den genannten Stand und nur, bis die Rechnung endet. Er ist
    /// kein Ergebnis und nie Bezug für eine Änderung.
    zwischen: Option<(Marke, Stand)>,
    vorher: Option<Vorher>,
    fehler: Option<String>,
}
fn gueltig(s: &Stand) -> bool {
    s.werte.iter().all(|w| w.wert.is_finite())
}
impl Platz {
    fn neu(rechner: Arc<dyn Rechner>) -> Self {
        Self { rechner, lauf: None, erledigt: None, ergebnis: None, zwischen: None, vorher: None, fehler: None }
    }
    /// Holt eine fertige Rechnung ab. `heute` ist der zuletzt gesehene Stand.
    fn abholen(&mut self, projekt: u64, heute: Option<Marke>) {
        let Some(l) = &self.lauf else { return };
        let mut post = l.post.try_recv();
        if let Ok(Post::Zwischen(s)) = post {
            if heute == Some(l.marke) && gueltig(&s) {
                self.zwischen = Some((l.marke, s));
            }
            post = l.post.try_recv();
        }
        let antwort = match post {
            Ok(Post::Ende(a)) => a,
            // Je Lauf gibt es höchstens eine erste Rückmeldung.
            Ok(Post::Zwischen(_)) => return,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Antwort { ergebnis: Err(ABSTURZ.into()), dauer: Duration::ZERO }
            }
        };
        let (marke, abgebrochen) = (l.marke, l.abbruch.gesetzt());
        self.lauf = None;
        self.zwischen = None;
        if marke.projekt != projekt {
            return;
        }
        let ergebnis = match antwort.ergebnis {
            Ok(None) if abgebrochen => return,
            Ok(None) => Err(VORZEITIG.to_owned()),
            Ok(Some(s)) if !gueltig(&s) => Err(KEINE_ZAHL.to_owned()),
            Ok(Some(s)) => Ok(s),
            Err(e) => Err(e),
        };
        match ergebnis {
            // Auch ein gerade überholtes Ergebnis zählt: Es ist neuer als das
            // bisherige und der richtige Bezug für den nächsten Schritt.
            Ok(stand) => self.uebernehmen(Ergebnis { marke, stand, dauer: antwort.dauer }),
            // Ein Fehler zu einem überholten Stand sagt nichts über den heutigen.
            Err(_) if heute != Some(marke) => return,
            Err(e) => self.fehler = Some(e),
        }
        self.erledigt = Some(marke);
    }
    fn uebernehmen(&mut self, neu: Ergebnis) {
        self.vorher = self.ergebnis.take().map(|alt| Vorher {
            offen: alt.stand.offen.len(),
            werte: alt.stand.werte,
            schritte: neu.marke.revision[0].abs_diff(alt.marke.revision[0]),
        });
        self.fehler = None;
        self.ergebnis = Some(neu);
    }
    fn starten(&mut self, marke: Marke, modell: Arc<Modellstand>, wecken: Option<Context>) {
        let (rechner, abbruch) = (self.rechner.clone(), Abbruch::default());
        let (tx, post) = channel();
        let halt = abbruch.clone();
        let faden = std::thread::Builder::new()
            .name(format!("mitrechnung-{:?}", rechner.fach()))
            .stack_size(STAPEL)
            .spawn(move || {
                let beginn = Instant::now();
                let wecken = || {
                    if let Some(c) = &wecken {
                        c.request_repaint();
                    }
                };
                let ergebnis = catch_unwind(AssertUnwindSafe(|| {
                    // Einen Fehler nennt danach die eigentliche Rechnung.
                    if let Ok(Some(s)) = rechner.sofort(&modell, &halt) {
                        let _ = tx.send(Post::Zwischen(s));
                        wecken();
                    }
                    rechner.rechne(&modell, &halt)
                }))
                    .unwrap_or_else(|_| Err(ABSTURZ.into()));
                let dauer = beginn.elapsed();
                // Die große Kopie noch hier freigeben, nicht in der Oberfläche.
                drop(modell);
                let _ = tx.send(Post::Ende(Antwort { ergebnis, dauer }));
                wecken();
            });
        match faden {
            Ok(_) => self.lauf = Some(Lauf { post, abbruch, marke }),
            Err(e) => {
                self.fehler = Some(format!("Die Rechnung startet nicht. {e}"));
                self.erledigt = Some(marke);
            }
        }
    }
}

pub(crate) struct Dienst {
    plaetze: Vec<Platz>,
    projekt: u64,
    preise: u64,
    /// Zuletzt gesehener Stand und Zeitpunkt, seit dem er unverändert ist.
    heute: Option<(Marke, Instant)>,
    kopie: Option<Arc<Modellstand>>,
    /// Gleichzeitige Rechnungen. Ein Prozessorkern bleibt der Oberfläche.
    parallel: usize,
    pub(super) ruhe: Duration,
    /// Dauer der letzten Kopie in der Oberfläche.
    kopierzeit: Option<Duration>,
}
impl Default for Dienst {
    fn default() -> Self {
        Self::mit(super::rechner())
    }
}
impl Dienst {
    pub(crate) fn mit(rechner: Vec<Arc<dyn Rechner>>) -> Self {
        let kerne = std::thread::available_parallelism().map_or(2, |n| n.get());
        Self {
            plaetze: rechner.into_iter().map(Platz::neu).collect(),
            projekt: 0,
            preise: 0,
            heute: None,
            kopie: None,
            parallel: kerne.saturating_sub(1).clamp(2, 4),
            ruhe: RUHE,
            kopierzeit: None,
        }
    }
    /// KOS-02: Mit einem neu geladenen Preiskatalog gilt kein früheres Ergebnis mehr.
    pub(super) fn preisstand(&mut self, fassung: u64) {
        self.preise = fassung;
    }
    /// Einmal je Bild. Kostet ohne Änderung nur einen Zahlenvergleich je Fach.
    pub(super) fn takt(&mut self, revision: [u64; 2], doc: &Doc, book: &Book, c: Option<&Context>) {
        let marke = Marke { projekt: self.projekt, preise: self.preise, revision };
        if self.heute.is_none_or(|(m, _)| m != marke) {
            self.heute = Some((marke, Instant::now()));
            self.kopie = None;
            for l in self.plaetze.iter().filter_map(|p| p.lauf.as_ref()) {
                if l.marke != marke {
                    l.abbruch.setzen();
                }
            }
        }
        for p in &mut self.plaetze {
            p.abholen(self.projekt, Some(marke));
        }
        let wartet = |p: &Platz| p.erledigt != Some(marke) && p.lauf.as_ref().is_none_or(|l| l.marke != marke);
        if !self.plaetze.iter().any(wartet) {
            self.kopie = None;
            return;
        }
        let rest = self.heute.map_or(Duration::ZERO, |(_, seit)| self.ruhe.saturating_sub(seit.elapsed()));
        if !rest.is_zero() {
            if let Some(c) = c {
                c.request_repaint_after(rest);
            }
            return;
        }
        let mut frei = self.parallel.saturating_sub(self.plaetze.iter().filter(|p| p.lauf.is_some()).count());
        for p in &mut self.plaetze {
            if frei == 0 {
                break;
            }
            // Ein abgebrochener Lauf räumt seinen Platz selbst und weckt das Bild.
            if p.lauf.is_some() || p.erledigt == Some(marke) {
                continue;
            }
            let kopierzeit = &mut self.kopierzeit;
            let modell = self.kopie.get_or_insert_with(|| {
                let beginn = Instant::now();
                let m = Arc::new(Modellstand { doc: doc.clone(), book: book.clone(), revision });
                *kopierzeit = Some(beginn.elapsed());
                m
            });
            p.starten(marke, modell.clone(), c.cloned());
            frei -= 1;
        }
        if !self.plaetze.iter().any(wartet) {
            self.kopie = None;
        }
    }
    /// Beendet laufende Rechnungen, etwa wenn die Leiste ausgeblendet ist.
    pub(super) fn ruhen(&mut self) {
        if self.heute.take().is_some() {
            self.kopie = None;
            for l in self.plaetze.iter().filter_map(|p| p.lauf.as_ref()) {
                l.abbruch.setzen();
            }
        }
    }
    /// Anderes Projekt: kein früherer Wert bleibt sichtbar oder dient als Bezug.
    pub(super) fn zuruecksetzen(&mut self) {
        self.ruhen();
        self.projekt += 1;
        for p in &mut self.plaetze {
            (p.erledigt, p.ergebnis, p.zwischen, p.vorher, p.fehler) = (None, None, None, None, None);
        }
    }
    fn platz(&self, fach: Fach) -> Option<&Platz> {
        self.plaetze.iter().find(|p| p.rechner.fach() == fach)
    }
    /// `revision` ist der Stand im Augenblick des Zeichnens. Ändert sich das
    /// Modell nach `takt` im selben Bild, gilt der Wert schon als veraltet.
    pub(crate) fn lage(&self, fach: Fach, revision: [u64; 2]) -> Lage {
        let marke = Marke { projekt: self.projekt, preise: self.preise, revision };
        match self.platz(fach) {
            Some(p) if p.erledigt == Some(marke) && p.fehler.is_some() => Lage::Fehler,
            Some(p) if p.ergebnis.as_ref().is_some_and(|e| e.marke == marke) => Lage::Aktuell,
            Some(p) if p.ergebnis.is_some() => Lage::Veraltet,
            _ => Lage::Wartet,
        }
    }
    /// Letztes Ergebnis. Ob es noch gilt, sagt nur [`Dienst::lage`].
    pub(crate) fn ergebnis(&self, fach: Fach) -> Option<&Ergebnis> {
        self.platz(fach)?.ergebnis.as_ref()
    }
    /// Erste Rückmeldung zum genannten Stand, solange die Rechnung läuft.
    pub(crate) fn zwischen(&self, fach: Fach, revision: [u64; 2]) -> Option<&Stand> {
        let marke = Marke { projekt: self.projekt, preise: self.preise, revision };
        self.platz(fach)?.zwischen.as_ref().filter(|(m, _)| *m == marke).map(|(_, s)| s)
    }
    pub(crate) fn vorher(&self, fach: Fach) -> Option<&Vorher> {
        self.platz(fach)?.vorher.as_ref()
    }
    pub(crate) fn fehler(&self, fach: Fach) -> Option<&str> {
        self.platz(fach)?.fehler.as_deref()
    }
    pub(crate) fn kopierzeit(&self) -> Option<Duration> {
        self.kopierzeit
    }
    /// Alle Fächer haben zum gezeigten Stand geantwortet.
    pub(crate) fn fertig(&self, revision: [u64; 2]) -> bool {
        let marke = Marke { projekt: self.projekt, preise: self.preise, revision };
        self.plaetze.iter().all(|p| p.erledigt == Some(marke))
    }
    pub(super) fn laeufe(&self) -> usize {
        self.plaetze.iter().filter(|p| p.lauf.is_some()).count()
    }
}
