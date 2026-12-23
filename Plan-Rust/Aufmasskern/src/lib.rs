//! Gemeinsam verwendete Geometrie und lokale Dateiformate des Aufmaßes.
#![forbid(unsafe_code)]
pub type Result<T> = std::result::Result<T, String>;
pub mod bestand;
pub mod bildfolge;
pub mod dichte;
pub mod flaechen;
pub mod kacheln;
pub mod kandidaten;
pub mod optik;
pub mod passung;
pub mod raumlage;
pub mod uebergang;
pub mod wolke;
