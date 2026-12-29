//! PLN-06 · Bewehrungs- und Montagepläne.
//!
//! Stäbe, Holzteile und Anschlüsse kommen aus dem Tragwerksstand, Stützen,
//! Träger, Balken und Sparren aus dem Modell. Hier wird gezeichnet und gezählt,
//! nichts bemessen. Ohne Bewehrung zeigt das Blatt den Beton und sagt, dass es
//! kein Bewehrungsplan ist.
//!
//! | Modul | Aufgabe |
//! |---|---|
//! | [`fachstand`] | Fachangaben zum gezeigten Modell mit Zwischenspeicher |
//! | [`tabelle`] | Tabellen und Vermerke auf dem Blatt |
//! | [`stahl`] | Stäbe eines Bauteils nach Positionen, Mengen je Durchmesser |
//! | [`bewehrung`] | Bewehrungsplan |
//! | [`biegeliste`] | Biegeformen und Stahlmenge |
//! | [`stueck`] | Bauteile aus Holz und Stahl für die Montage |
//! | [`montage`] | Montageplan und Stückliste |
//! | [`werkplan`] | Teile und Verbinder der Holzwerkplanung |
pub(crate) mod bewehrung;
pub(crate) mod biegeliste;
pub(crate) mod fachstand;
pub(crate) mod montage;
mod schnitt;
pub(crate) mod stahl;
pub(crate) mod stueck;
mod tabelle;
#[cfg(test)]
pub(crate) mod tests;
mod werkplan;

/// Zeilen einer Liste, die neben einer Zeichnung oder auf einem Listenblatt
/// Platz haben.
const ZEILEN: usize = 24;
