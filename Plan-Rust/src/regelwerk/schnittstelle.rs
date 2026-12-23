//! Anschluss an den Rechenstand (RECH-01) für die Fachpakete.
//!
//! 1. Regel aus dem eingefrorenen Stand holen: `stand.regel("kennung")?`.
//! 2. Diese Regelversion beim Rechenschritt eintragen, wie heute eine eigene:
//!    `modell.schritt(name, methode, (&r.regelwerk, &r.stand), …)`.
//! 3. Zur Freigabe [`ergebnis_freigeben`] statt `Rechenstand::freigeben` rufen.
//!
//! Der Lauf speichert seine Regelversion selbst. Nach einem Profilwechsel
//! bleibt er deshalb unverändert und wiederholbar. Der betroffene Schritt
//! gilt im Rechenstand als veraltet, sobald das Modell die neue Regel nennt.
#![cfg_attr(not(test), allow(dead_code))]
use super::*;
use crate::rechnung::{Akteur, Rechenstand};

/// Der Schritt und alle Schritte, deren Ergebnisse er liest.
fn mit_vorstufen(r: &Rechenstand, schritt: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut offen = vec![schritt.to_string()];
    while let Some(k) = offen.pop() {
        let Some(s) = r.modell.schritte.get(&k) else {
            continue;
        };
        if !out.insert(k) {
            continue;
        }
        for e in &s.eingaben {
            if r.modell.eingaben.contains_key(e) {
                continue;
            }
            if let Some((vor, _)) = e.rsplit_once('.') {
                offen.push(vor.to_string());
            }
        }
    }
    out
}

/// Warum ein Rechenergebnis nach diesem Regelstand nicht fachlich
/// freigegeben werden kann. Vorstufen zählen mit, denn ihr Ergebnis geht ein.
pub(crate) fn sperren_fuer_schritt(
    stand: &Regelstand,
    r: &Rechenstand,
    schritt: &str,
) -> Vec<String> {
    let mut out: Vec<String> = stand.sperren().iter().map(Sperre::zeile).collect();
    if out.is_empty() && !stand.freigegeben() {
        out.push(format!(
            "Regelstand {} ist nicht fachlich freigegeben.",
            stand.nummer
        ));
    }
    let schritte = mit_vorstufen(r, schritt);
    if schritte.is_empty() {
        out.push(format!("Rechenschritt {schritt} fehlt."));
    }
    for k in &schritte {
        let s = &r.modell.schritte[k];
        match stand.profile.iter().find(|p| p.regelversion() == s.regel) {
            None => out.push(format!(
                "{k} rechnet nach „{} · {}“. Diese Regel gehört nicht zu Regelstand {}.",
                s.regel.regelwerk, s.regel.stand, stand.nummer
            )),
            Some(p) if p.pruefmethode.as_ref() != Some(&s.methode) => out.push(format!(
                "{k} rechnet mit „{}“ Version {}. {} sieht eine andere Prüfmethode vor.",
                s.methode.name,
                s.methode.version,
                p.schluessel()
            )),
            Some(_) => {}
        }
    }
    out
}

/// Ergebnis freigeben, wenn der Regelstand es trägt. Zustand des Ergebnisses,
/// Person und Datum prüft weiterhin der Rechenstand.
pub(crate) fn ergebnis_freigeben(
    stand: &Regelstand,
    r: &mut Rechenstand,
    schritt: &str,
    wer: &Akteur,
    datum: &str,
    vermerk: &str,
) -> R<()> {
    let offen = sperren_fuer_schritt(stand, r, schritt);
    if !offen.is_empty() {
        return Err(offen.join(" "));
    }
    r.freigeben(schritt, wer, datum, vermerk)
}
