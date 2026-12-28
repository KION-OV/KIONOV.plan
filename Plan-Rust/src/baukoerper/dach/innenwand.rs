//! BIM-13 · Innenwände, die das Dach selbst bis an seine Unterseite führt.
//!
//! Liegt eine Innenwand unter genau einer Dachfläche, genügt der
//! Dachanschluss aus BIM-10. Unter First, Grat und Kehle übernimmt das Dach
//! sie wie eine Außenwand, siehe `wand.rs`. Die Wand bleibt ein Bauteil.
use super::*;
use crate::kern::{Doc, Item, Kind as ItemKind};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Innenwand {
    pub dach: String,
    pub wand: u32,
}

fn alle(b: &Book) -> &[Innenwand] {
    b.volumes.fit.as_ref().map_or(&[][..], |f| f.innenwaende.as_slice())
}
pub(super) fn gefuehrt(b: &Book, dach: &str, wand: u32) -> bool {
    alle(b).iter().any(|i| i.wand == wand && i.dach == dach)
}
pub(super) fn eintragen(b: &mut Book, dach: &str, wand: u32) {
    if !gefuehrt(b, dach, wand) {
        let fit = b.volumes.fit.get_or_insert_with(Default::default);
        fit.innenwaende.push(Innenwand { dach: dach.into(), wand });
    }
}
/// Innenwände unter einem Dach mit ihrem Abschnitt. Sie laufen auf ganzer
/// Länge bis zum Dach.
pub(super) fn waende<'a>(doc: &'a Doc, book: &Book, d: &Dach) -> Vec<(&'a Item, Vec<(f64, f64)>)> {
    doc.items
        .iter()
        .filter(|w| w.kind == ItemKind::Wall && w.a.dist(w.b) > 1e-6 && gefuehrt(book, &d.id, w.id))
        .map(|w| (w, vec![(f64::NEG_INFINITY, f64::INFINITY)]))
        .collect()
}
pub(crate) fn pruefen(liste: &[Innenwand], dachliste: &[Dach]) -> R<()> {
    for (i, w) in liste.iter().enumerate() {
        if !dachliste.iter().any(|d| d.id == w.dach) || liste[..i].contains(w) {
            return Err(format!("Dachanschluss der Innenwand #{} prüfen.", w.wand));
        }
    }
    Ok(())
}

/// Entfernt Giebelöffnungen und Innenwandanschlüsse zu Wänden, die es nicht
/// mehr gibt. `doc` ist der Plan des aktiven Geschosses.
pub(crate) fn aufraeumen(doc: &Doc, book: &mut Book) {
    if alle(book).is_empty() && giebel::alle(book).is_empty() {
        return;
    }
    let mut da = BTreeSet::new();
    let mut sammeln = |d: &Doc| da.extend(d.items.iter().filter(|w| w.kind == ItemKind::Wall).map(|w| w.id));
    match &book.house {
        Some(h) => (0..h.levels.len()).for_each(|i| sammeln(h.doc(doc, i))),
        None => sammeln(doc),
    }
    if let Some(f) = &mut book.volumes.fit {
        f.innenwaende.retain(|i| da.contains(&i.wand));
        f.giebel.retain(|o| da.contains(&o.wand));
    }
}
