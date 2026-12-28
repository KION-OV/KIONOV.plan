//! BIM-35 · Raumbuchangaben an einer Stelle des Grundrisses.
use super::*;

/// Schlüssel und Angaben eines Raums. `eingetragen` unterscheidet das
/// Raumbuch vom bloßen Stempel.
pub(crate) struct Stelle {
    pub schluessel: String,
    pub angaben: Info,
    pub eingetragen: bool,
}
/// Räume um die Punkte. Leer, wo kein geschlossener Raum liegt.
pub(crate) fn stellen(d: &Doc, b: &Book, ix: usize, punkte: &[Pt]) -> Vec<Option<Stelle>> {
    if punkte.is_empty() {
        return Vec::new();
    }
    let raeume = places_auf(d, b, ix);
    let an = |p: &Pt| raeume.iter().find(|r| crate::gelaende::contains_path(&r.room.punkte, &[*p]));
    punkte
        .iter()
        .map(|p| {
            an(p).map(|r| Stelle {
                schluessel: r.stamp.key.clone(),
                angaben: r.stamp.info.clone(),
                eingetragen: r.stamp.custom,
            })
        })
        .collect()
}
/// Punkte aller Räume mit Eintrag im Raumbuch.
pub(crate) fn eingetragene(d: &Doc, b: &Book, ix: usize) -> Vec<Pt> {
    places_auf(d, b, ix).into_iter().filter(|r| r.stamp.custom).map(|r| r.room.mitte).collect()
}
