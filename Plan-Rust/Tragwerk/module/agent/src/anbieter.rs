//! STR-17 · Schmale Schnittstelle zum Programm, in das das Tragwerk eingebaut
//! ist. PLAN stellt Anmeldung, Modellwahl und Freigabe. Diese Bibliothek kennt
//! davon nur die [`Lage`] und reicht fertige Anfragen weiter.
use super::R;
use egui::{Context, Id};
use serde_json::Value;
use std::sync::{atomic::AtomicBool, Arc};

/// Wie die Antwort angefordert wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Sprachmodell auf diesem Rechner, Antwort nach JSON-Schema.
    Lokal,
    /// Externer Dienst. Genau zwei Textteile mit JSON-Schema, sichtbar vor dem
    /// Senden.
    Freigabe,
}

/// Was das Programm gerade vorgibt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lage {
    /// Anbieter für die Anzeige, etwa „Ohne KI“.
    pub titel: String,
    /// Kennung für die Herkunft eines Vorschlags.
    pub modell: String,
    pub format: Format,
    /// Größter Umfang eines Textteils in Bytes.
    pub text_bytes: usize,
    /// Warum gerade keine Anfrage möglich ist.
    pub sperre: Option<String>,
    /// Eine Freigabe wartet auf die Person.
    pub wartet: bool,
}

/// Stellt das Programm bereit. Einen anderen Weg zu einem Sprachmodell gibt es
/// im eingebauten Betrieb nicht.
pub trait Anbieter: Send + Sync {
    fn lage(&self) -> Lage;
    /// Läuft im Fachthread und wartet auf Freigabe und Antwort. Wird `aktiv`
    /// falsch, ist die Anfrage hinfällig und darf nicht mehr gesendet werden.
    fn senden(&self, ctx: &Context, auftrag: Value, aktiv: &Arc<AtomicBool>) -> R<Value>;
    /// Öffnet die Einrichtung des Programms, in PLAN „KI und Konto“.
    fn einrichten(&self);
}

#[derive(Clone)]
struct Eintrag(Arc<dyn Anbieter>);

fn id() -> Id {
    Id::new("KIONOV/tragwerk-anbieter")
}

/// Meldet den Anbieter für dieses Fenster an. Er ersetzt den vorigen.
pub fn anbieten(ctx: &Context, a: Arc<dyn Anbieter>) {
    ctx.data_mut(|d| d.insert_temp(id(), Eintrag(a)));
}

pub(super) fn aus(ctx: &Context) -> Option<Arc<dyn Anbieter>> {
    ctx.data(|d| d.get_temp::<Eintrag>(id())).map(|e| e.0)
}
