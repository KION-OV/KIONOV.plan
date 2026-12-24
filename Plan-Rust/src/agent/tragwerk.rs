//! STR-17 · Der KI-Agent bereitet Tragwerksangaben vor.
//!
//! Er schlägt Eingaben vor: Tragfunktion, Material, Nutzungskategorie,
//! Auflast, Lagerung und offene Fragen. Rechenwerte, Ausnutzung, Nachweis und
//! Freigabe nimmt [`eingabe`] nicht an. Übernommen wird nur, was eine Person
//! in der Vorschau bestätigt, siehe [`fachauftrag`].
//!
//! Eine Tragfunktion mit Quelle geht zu den belegten Tragangaben im Projekt.
//! Alles andere hält [`Tragwerksvorschlaege`] fest, bis STR-13 die Annahmen
//! des Tragwerks im Projekt speichert.
//!
//! [`zugang`] schließt den KI-Agenten der Bibliothek `tragwerk` an „KI und
//! Konto“ an. Einen anderen Weg zu einem Sprachmodell hat sie hier nicht.
mod eingabe;
mod fachauftrag;
mod speicher;
#[cfg(test)]
mod tests;
mod zugang;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(super) use fachauftrag::SAMMLUNG;
pub(crate) use speicher::Tragwerksvorschlaege;

type R<T> = Result<T, String>;

/// Zustand am offenen Projekt. Ein anderes Projekt beginnt leer.
#[derive(Default)]
pub(crate) struct Tragwerksagent {
    /// Von einer Person übernommen, noch nicht im Projekt gespeichert.
    pub(crate) vorschlaege: Tragwerksvorschlaege,
    schritte: Vec<speicher::Schritt>,
    zugang: zugang::Zugang,
}
