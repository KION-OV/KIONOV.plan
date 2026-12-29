//! PLN-10 · Kostenfortschreibung.
//!
//! Vergleicht zwei Kostenstände und sagt je Position, was aus einer anderen
//! Menge, einem anderen Preis oder einem anderen Kurs kommt und was neu ist
//! oder entfällt. Mengen und Preise kommen fertig aus dem Leistungsverzeichnis
//! (PLN-09), hier wird nichts gemessen. Die Stände selbst liegen bei den
//! Angaben des Leistungsverzeichnisses. Dieses Modul speichert nur Budget und
//! Wechselkurse ([`Angaben`]).
pub(crate) mod angaben;
pub(crate) mod auftrag;
mod ausgabe;
mod bezug;
mod fachauftrag;
pub(crate) mod fenster;
#[cfg(test)]
mod tests;
mod vergleich;

pub(crate) use angaben::{Angaben, Kostenkopf, Kurse, Lage, Preisstand};
pub(crate) use bezug::einordnen;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Werkzeug;
