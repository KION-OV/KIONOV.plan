//! Geladene Kataloge für alle Fächer. Ein Katalog wird einmal gelesen und
//! danach geteilt. Rechnungen im Hintergrund greifen ohne Oberfläche zu.
use super::{Ausgabe, Katalog};
use std::sync::{Arc, RwLock};

static GELADEN: RwLock<Vec<Arc<Katalog>>> = RwLock::new(Vec::new());

/// Katalog genau dieser Ausgabe. `None`, solange er nicht geladen ist.
pub(crate) fn fuer(ausgabe: &Ausgabe) -> Option<Arc<Katalog>> {
    alle().into_iter().find(|k| k.kopf.ausgabe == *ausgabe)
}
/// Neueste geladene Ausgabe, für Projekte ohne eigene Festlegung.
pub(crate) fn neueste() -> Option<Arc<Katalog>> {
    alle().pop()
}
/// Alle geladenen Ausgaben, die neueste zuletzt.
pub(crate) fn alle() -> Vec<Arc<Katalog>> {
    GELADEN.read().unwrap_or_else(|e| e.into_inner()).clone()
}
/// Nimmt einen Katalog auf und ersetzt dieselbe Ausgabe.
pub(super) fn aufnehmen(k: Arc<Katalog>) {
    let mut liste = GELADEN.write().unwrap_or_else(|e| e.into_inner());
    liste.retain(|a| a.kopf.ausgabe != k.kopf.ausgabe);
    liste.push(k);
    liste.sort_by_key(|k| (k.kopf.ausgabe.jahr, k.kopf.ausgabe.fassung));
}
