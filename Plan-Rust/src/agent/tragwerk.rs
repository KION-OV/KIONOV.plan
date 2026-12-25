//! STR-17 · Der KI-Agent bereitet Tragwerksangaben vor.
//!
//! Er schlägt Eingaben vor: Tragfunktion, Material, Nutzungskategorie,
//! Auflast, Lagerung und offene Fragen. Rechenwerte, Ausnutzung, Nachweis und
//! Freigabe nimmt [`eingabe`] nicht an. Übernommen wird nur, was eine Person
//! in der Vorschau bestätigt, siehe [`fachauftrag`].
//!
//! Eine Tragfunktion mit Quelle geht zu den belegten Tragangaben im Projekt.
//! Alles andere hält [`Tragwerksvorschlaege`] im Projekt fest, neben dem
//! Tragwerksstand und als Annahme erkennbar (STR-13). [`vorgaben`] reicht es an
//! das Tragwerk weiter. Dort wählt eine Person aus und sieht eine Vorschau.
//!
//! [`zugang`] schließt den KI-Agenten der Bibliothek `tragwerk` an „KI und
//! Konto“ an. Einen anderen Weg zu einem Sprachmodell hat sie hier nicht.
mod eingabe;
mod fachauftrag;
mod speicher;
#[cfg(test)]
pub(crate) mod tests;
mod zugang;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(super) use fachauftrag::SAMMLUNG;
pub(crate) use speicher::{annahmen, vorgaben, Tragwerksvorschlaege};

type R<T> = Result<T, String>;

/// Zustand am offenen Projekt. Ein anderes Projekt beginnt leer.
#[derive(Default)]
pub(crate) struct Tragwerksagent {
    zugang: zugang::Zugang,
}
