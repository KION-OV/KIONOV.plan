//! Schmale Schnittstelle zum Preisverzeichnis. Die Kostenrechnung kennt nur
//! diese vier Fragen und keine Datei, keine Ausgabe und kein Jahr.
use crate::mitrechnung::mengenliste::Einheit;
use std::sync::{Arc, RwLock};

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

static AKTIV: RwLock<Option<Arc<dyn Katalog>>> = RwLock::new(None);

/// Preisverzeichnis für alle folgenden Rechnungen.
pub(crate) fn setzen(k: Option<Arc<dyn Katalog>>) {
    *AKTIV.write().unwrap_or_else(|e| e.into_inner()) = k;
}
pub(crate) fn aktiv() -> Option<Arc<dyn Katalog>> {
    AKTIV.read().unwrap_or_else(|e| e.into_inner()).clone()
}
