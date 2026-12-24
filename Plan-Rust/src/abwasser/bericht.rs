//! Lesbarer Bericht mit Befunden, Ergebnissen, Zwischenwerten und Quellen.
use super::auswerten;
use crate::trinkwasser::nachweis;
use crate::{ausgabe::Files, detail::Book, kern::Doc};

/// Datei für das Ausgabepaket. Leer, solange keine Kennwerte eingetragen sind.
pub(crate) fn dateien(d: &Doc, b: &Book) -> Files {
    if b.abwasser.is_empty() {
        return vec![];
    }
    let mut t = format!(
        "Schmutzwasser · {} · Planindex {} · Eingaben r{}\n\n",
        b.meta.project, b.meta.revision, b.abwasser.revision
    );
    for a in auswerten(d, b) {
        t.push_str(&format!("{}\n", a.netz.name));
        t.push_str(&nachweis::text(a.stand.as_ref(), &a.meldungen));
        t.push('\n');
    }
    t.push_str(
        "Vorbemessung mit eingetragenen Kennwerten. Keine fachliche Freigabe und kein Nachweis nach einer bestimmten Norm.\n",
    );
    vec![("Schmutzwasser.txt".into(), t.into_bytes())]
}
