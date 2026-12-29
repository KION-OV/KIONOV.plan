//! PLN-15 · Rohbaupläne: Fundamentplan, Schalplan je Decke und Aussparungsplan
//! mit Liste.
//!
//! Alles ist aus dem Modell abgeleitet, gespeichert wird nichts. Durchbrüche
//! und Zustimmungen kommen aus [`crate::durchbruch`]. Lage und Größe einer
//! Aussparung rechnet nur [`aussparungen`], darum stimmen alle Blätter überein.
//! Den Ausführungsgrundriss versorgt dieselbe Funktion.
mod aussparung;
mod aussparungsblatt;
pub(crate) mod beispiel;
mod blatt;
mod decke;
mod fundamentblatt;
mod gruendung;
mod plattenkante;
mod rohwand;
mod schalblatt;
#[cfg(test)]
mod tests;

pub(crate) use aussparungsblatt::BLATTART as AUSSPARUNGSPLAN;
pub(crate) use fundamentblatt::BLATTART as FUNDAMENTPLAN;
pub(crate) use schalblatt::BLATTART as SCHALPLAN;
#[allow(unused_imports)] // Schnittstelle für den Ausführungsgrundriss.
pub(crate) use aussparung::{aussparungen, Aussparung};
