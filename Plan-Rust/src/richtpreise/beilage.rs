//! KOS-04 · Richtpreise ohne Zutun. Liegen die amtlichen Dateien im Ordner
//! „Richtpreise“ neben dem Programm, liest PLAN sie beim ersten Start ein und
//! legt den fertigen Katalog im Benutzerkonto ab. Die Dateien selbst bleiben
//! unverändert und gehören nicht ins Repository. Aus dem Netz lädt PLAN nichts.
use super::{einlesen::Fortschritt, einrichten::umwandeln, Katalog, R};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

const ORDNER: &str = "Richtpreise";

/// Ordner neben dem laufenden Programm.
pub(super) fn ordner() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(ORDNER)).filter(|p| p.is_dir())
}
fn eintraege(ordner: &Path) -> Vec<PathBuf> {
    let mut liste: Vec<PathBuf> =
        std::fs::read_dir(ordner).map(|e| e.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    liste.sort();
    liste
}
/// Je Ausgabe die deutsche und die italienische Datei. Weitere Ausgaben liegen
/// in eigenen Unterordnern. Ein Ordner mit mehr oder weniger als zwei
/// Preisdateien ist nicht eindeutig und zählt nicht.
pub(super) fn paare(ordner: &Path) -> Vec<[PathBuf; 2]> {
    let unter = eintraege(ordner).into_iter().filter(|p| p.is_dir());
    std::iter::once(ordner.to_owned())
        .chain(unter)
        .filter_map(|o| {
            let passt = |p: &PathBuf| {
                p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("xml"))
            };
            eintraege(&o).into_iter().filter(passt).collect::<Vec<_>>().try_into().ok()
        })
        .collect()
}
/// Ob ein abgelegter Katalog aus genau diesen Dateien stammt.
fn bekannt(paar: &[PathBuf; 2], abgelegt: &[Arc<Katalog>]) -> bool {
    let summe = |p: &PathBuf| std::fs::read(p).ok().map(|b| format!("{:x}", Sha256::digest(b)));
    let [Some(a), Some(b)] = [summe(&paar[0]), summe(&paar[1])] else { return false };
    abgelegt.iter().any(|k| {
        let q = k.kopf.quellen.each_ref().map(|q| q.sha256.as_str());
        q == [a.as_str(), b.as_str()] || q == [b.as_str(), a.as_str()]
    })
}
/// Liest alle Beilagen, die noch nicht abgelegt sind.
pub(super) fn einlesen(beilage: &Path, ablage: &Path, abgelegt: &[Arc<Katalog>]) -> Vec<R<Katalog>> {
    paare(beilage)
        .iter()
        .filter(|p| !bekannt(p, abgelegt))
        .map(|p| umwandeln(p, ablage, &Fortschritt::default()))
        .collect()
}
