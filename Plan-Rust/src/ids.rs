//! IFC-12 · Anforderungen nach IDS 1.0 einlesen und an einer IFC-Datei prüfen.
//!
//! Geprüft werden Klasse, vordefinierter Typ, Attribute, Eigenschaften, Mengen,
//! Klassifikation, Material und die Zugehörigkeit zu einem Ganzen (`partOf`).
//! Alles andere bleibt als nicht unterstützte Regel in der Liste stehen und
//! zählt nie als erfüllt. Der Umfang steht in `Test/IFC-12/IDS.md`.
mod anforderung;
mod einheit;
mod leser;
mod modell;
mod muster;
mod pruefung;
mod sprung;
#[cfg(test)]
mod tests;
mod ui;
mod vergleich;
mod wert;

pub(crate) use modell::Modell;
pub(crate) use ui::{Aktion, Pruefung};

/// Unvertraute Texte für Meldungen kürzen. Verglichen wird immer der ganze Text.
fn kurz(s: &str) -> String {
    let mut t: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(80)
        .collect();
    if s.chars().nth(80).is_some() {
        t.push('…');
    }
    t
}
