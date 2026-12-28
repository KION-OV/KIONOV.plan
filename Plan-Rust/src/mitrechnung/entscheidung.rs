//! LIVE-04 · Was eine Entscheidung bewirkt: Satz nach jedem Schritt, Vergleich
//! der gemerkten Varianten und erprobte Vorschläge.
//!
//! Die Zahlen liefern ausschließlich die Fächer über [`super::Rechner`]. Hier
//! wird nur verglichen. Varianten sind Stände der Umbauakte.
pub(crate) mod antwort;
pub(crate) mod begriffe;
pub(crate) mod fachauftrag;
pub(crate) mod fenster;
pub(crate) mod lauf;
pub(crate) mod pruefrechner;
pub(crate) mod rat;
pub(crate) mod schritt;
pub(crate) mod tabelle;
#[cfg(test)]
mod tests;
pub(crate) mod vergleich;
pub(crate) mod vorgang;
pub(crate) mod zahl;

pub(crate) use fenster::Entscheidungen;

pub(crate) type R<T> = Result<T, String>;
