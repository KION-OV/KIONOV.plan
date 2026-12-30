//! LIVE-02 · Vordimensionierung und Auslastung beim Zeichnen.
//! LIVE-05 · Dazu Holzbalkendecken, Dächer, Stützen und Träger.
//! Berichte: Plan-Rust/Test/LIVE-02/Tragwerk.md und
//! Plan-Rust/Test/LIVE-05/Stuetzen-Holz-Dach.md
//!
//! Stufe 1 erkennt Auflager und Spannweiten, Stufe 2 überschlägt die
//! Bauteile mit dem vorhandenen Tragwerkskern. Beide lesen nur eine Kopie des Projekts.
//! Bestätigte Tragwerksangaben und gespeicherte Ergebnisse bleiben unberührt.
use super::{Abbruch, Fach, Modellstand, Rechner, Stand};
use crate::detail::Book;
use std::sync::{Mutex, OnceLock};
use tragwerk::ueberschlag::{self, Projektlasten, Speicher};

pub(crate) mod eingaben; // STR-09
mod meldungen;
pub(crate) mod standort; // LIVE-06
pub(super) use meldungen::HOECHSTENS;
#[cfg(test)]
mod tests;

pub(crate) struct Tragwerk;

/// Gelöste Decken bleiben über mehrere Zeichenschritte erhalten.
pub(crate) fn speicher() -> &'static Speicher {
    static S: OnceLock<Speicher> = OnceLock::new();
    S.get_or_init(Speicher::default)
}

/// Lasten aus dem gesicherten Tragwerksstand. Er kann groß sein und wird nur
/// nach einer Änderung neu gelesen.
fn projektlasten(book: &Book) -> Result<Projektlasten, String> {
    static LETZTE: Mutex<Option<(String, Projektlasten)>> = Mutex::new(None);
    let Some(f) = &book.tragwerksstand.stand else {
        return Ok(Projektlasten::default());
    };
    let mut letzte = LETZTE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, l)) = letzte.as_ref().filter(|(k, _)| k == f.pruefwert()) {
        return Ok(l.clone());
    }
    let l = ueberschlag::projektlasten(f.daten())?;
    *letzte = Some((f.pruefwert().to_owned(), l.clone()));
    Ok(l)
}

fn laufen(m: &Modellstand, abbruch: &Abbruch, speicher: Option<&Speicher>) -> Result<Option<Stand>, String> {
    if abbruch.gesetzt() {
        return Ok(None);
    }
    if m.book.house.is_none() {
        return Ok(Some(meldungen::ohne_decke()));
    }
    let stop = abbruch.zeichen();
    let plan = crate::modellkern::tragwerksabbild(&m.doc, &m.book).and_then(|b| ::tragwerk::Plan::lesen(&b, stop));
    if abbruch.gesetzt() {
        return Ok(None);
    }
    let plan = plan?;
    let e = eingaben::sammeln(m);
    let ergebnis = match speicher {
        Some(s) => ueberschlag::rechnen(&plan, &e.vorgaben, s, stop)?,
        None => ueberschlag::erkennen(&plan, &e.vorgaben, stop)?,
    };
    let Some(r) = ergebnis else { return Ok(None) };
    let mut stand = meldungen::stand(m, &plan, &e, &r, speicher.is_some());
    crate::tragwerksumbau::ergaenzen(&mut stand, m, &plan, &e, speicher, stop); // STR-09
    if speicher.is_some() {
        crate::stabmodell::ergaenzen(&mut stand, m, &plan, &r, abbruch); // STR-02
    }
    Ok((!abbruch.gesetzt()).then_some(stand))
}

impl Rechner for Tragwerk {
    fn fach(&self) -> Fach {
        Fach::Tragwerk
    }
    fn sofort(&self, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        laufen(m, abbruch, None)
    }
    fn rechne(&self, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        laufen(m, abbruch, Some(speicher()))
    }
}
