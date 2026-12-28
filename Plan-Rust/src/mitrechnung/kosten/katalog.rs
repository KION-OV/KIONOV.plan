//! Schmale Schnittstelle zum Preisverzeichnis. Die Kostenrechnung kennt nur
//! diese vier Fragen und keine Datei, keine Ausgabe und kein Jahr.
use crate::{detail::Book, mitrechnung::mengenliste::Einheit};
use std::sync::Arc;

/// Position mit Kodex ohne Jahrespräfix.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Position {
    pub kodex: String,
    pub text: String,
    /// `None` bei Einheiten, die sich aus dem Modell nicht ergeben, etwa Stunden.
    pub einheit: Option<Einheit>,
}

pub(crate) trait Katalog: Send + Sync {
    /// Name und Ausgabe, wie sie als Quelle am Preis stehen.
    fn quelle(&self) -> String;
    fn position(&self, kodex: &str) -> Option<Position>;
    /// Preis in Euro je `einheit`. Die Dicke in Metern dient der Umrechnung
    /// zwischen Fläche und Volumen. `Err` nennt den Grund in einfacher Sprache.
    fn preis(&self, kodex: &str, einheit: Einheit, dicke: Option<f64>) -> Result<f64, String>;
    /// Passende Positionen, die beste zuerst.
    fn suche(&self, text: &str, einheit: Option<Einheit>, hoechstens: usize) -> Vec<Position>;
}

/// Preisverzeichnis, mit dem dieses Projekt rechnet. Ohne Verzeichnis bleiben
/// Preise offen, eigene Preise gelten trotzdem. KOS-01 schließt hier an.
pub(crate) fn fuer(_: &Book) -> Option<Arc<dyn Katalog>> {
    None
}
