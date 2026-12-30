//! KOS-01 · Südtiroler Landesrichtpreisverzeichnis als lokaler Preiskatalog.
//!
//! Der [`Katalog`] entsteht aus den beiden amtlichen XML-Dateien (Deutsch und
//! Italienisch) der Autonomen Provinz Bozen, Lizenz CC BY 3.0. Er liegt nur auf
//! dem Rechner und gehört nicht ins Repository. Amtliche Kodexe und Texte
//! bleiben unverändert.
//!
//! Für andere Fächer reichen diese Aufrufe, alle ohne Oberfläche:
//!
//! - [`Projektpreise::stand`] liefert den Katalog zur Ausgabe des Projekts.
//! - [`Katalog::position`] findet eine Position über ihren Kodex.
//! - [`Katalog::suche`] sucht nach Text, Kodex, Kapitel und Einheit.
//! - [`Katalog::preis`] nennt den Preis in der gewünschten Einheit.
//! - [`Katalog::bezug`] und [`Katalog::aufloesen`] halten eine Zuordnung über
//!   den Wechsel der Ausgabe hinweg. Im Projekt steht immer ein [`Bezug`].
//! - [`Fenster::waehlen`] lässt eine Position aussuchen, die Antwort holt der
//!   Aufrufer mit [`Fenster::antwort`] ab.
//!
//! Preise enthalten 15 % allgemeine Spesen und 10 % Gewinn, keine
//! Mehrwertsteuer. Ein fehlender Preis ist nie null, ein Prozentansatz nie ein
//! Preis.
#![allow(dead_code, unused_imports)]

mod ablage;
mod archiv;
mod beilage; // KOS-04
pub(crate) mod bestand;
mod bezug;
mod einlesen;
mod einrichten;
mod fachauftrag;
mod fenster;
mod katalog;
mod kodex;
mod preis;
// Auch für die Bilder der Fensterprobe, deshalb nicht nur in Tests.
pub(crate) mod probe;
mod projekt;
mod suche;
pub(crate) mod vorausgabe; // KOS-04
#[cfg(test)]
mod tests;

pub(crate) use bezug::{Aufloesung, Bezug};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::{Auswahl, Fenster};
pub(crate) use katalog::{Ebene, Katalog, Kopf, Position, Quelldatei, Sprache};
pub(crate) use kodex::{Ausgabe, Geltung, Gueltigkeit};
pub(crate) use preis::{Betrag, Einheitspreis, KeinPreis, Mass, Preis};
pub(crate) use projekt::{Auftrag, Projektpreise, Projektstand};
pub(crate) use suche::Frage;

type R<T> = Result<T, String>;
