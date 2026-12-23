//! Schreibrecht für ein Fachmodell. Zwei Ebenen greifen ineinander:
//!
//! 1. Eine Dateisperre des Betriebssystems neben dem Projekt. Sie wird atomar
//!    vergeben und beim Ende des Programms freigegeben, auch nach einem Absturz.
//! 2. Eine fortlaufende Vergabenummer in der Projektdatei. Jeder Schreibzugriff
//!    vergleicht sie in seiner Transaktion. Ein abgelöster Inhaber kann damit
//!    selbst dann nichts mehr schreiben, wenn seine Sperre verloren ging.
use super::super::speicher::connect;
use crate::fachmodelle::Fachmodell;
use std::{
    fs::File,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub(super) enum Fehler {
    Belegt,
    Sonst(String),
}
pub(super) struct Sperre {
    datei: Option<File>,
    pfad: PathBuf,
}
fn sperrdatei(projekt: &Path, fach: Fachmodell) -> Option<PathBuf> {
    let name = projekt.file_name()?.to_string_lossy();
    Some(projekt.with_file_name(format!(".{name}.{}.schreibrecht", fach.kennung())))
}
fn belegt(e: &std::io::Error) -> bool {
    // ERROR_SHARING_VIOLATION und ERROR_LOCK_VIOLATION unter Windows.
    e.kind() == std::io::ErrorKind::WouldBlock
        || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)))
}
pub(super) fn sperren(projekt: &Path, fach: Fachmodell) -> Result<Sperre, Fehler> {
    let pfad = sperrdatei(projekt, fach)
        .ok_or_else(|| Fehler::Sonst("Der Projektname ist ungültig.".into()))?;
    let datei = crate::dateien::lock(&pfad).map_err(|e| {
        if belegt(&e) {
            Fehler::Belegt
        } else {
            Fehler::Sonst(format!(
                "Das Schreibrecht lässt sich in diesem Ordner nicht sichern. {e}"
            ))
        }
    })?;
    // Der vorige Inhaber kann die Datei zwischen Öffnen und Sperren entfernt
    // haben. Dann gilt die Sperre für eine Datei, die niemand mehr sieht.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let selbe = match (datei.metadata(), std::fs::metadata(&pfad)) {
            (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
            _ => false,
        };
        if !selbe {
            return Err(Fehler::Belegt);
        }
    }
    Ok(Sperre {
        datei: Some(datei),
        pfad,
    })
}
impl Drop for Sperre {
    fn drop(&mut self) {
        // Unter Windows lässt sich die Datei erst nach dem Schließen löschen.
        // Hält sie dann schon der Nächste, schlägt das Löschen folgenlos fehl.
        #[cfg(windows)]
        self.datei.take();
        let _ = std::fs::remove_file(&self.pfad);
        self.datei.take();
    }
}

/// Vergebenes Recht. Beim Verwerfen wird es in der Datei ausgetragen und erst
/// danach die Sperre gelöst. Der Arbeitsstand bleibt dabei erhalten.
pub(super) struct Schreibrecht {
    pub projekt: PathBuf,
    pub fach: Fachmodell,
    pub vergabe: u64,
    _sperre: Sperre,
}
impl Schreibrecht {
    pub fn neu(projekt: &Path, fach: Fachmodell, vergabe: u64, sperre: Sperre) -> Self {
        Self {
            projekt: projekt.into(),
            fach,
            vergabe,
            _sperre: sperre,
        }
    }
}
impl Drop for Schreibrecht {
    fn drop(&mut self) {
        // Scheitert das Austragen, erkennt der nächste Zugriff an der freien
        // Sperre, dass der eingetragene Inhaber nicht mehr arbeitet.
        if let Ok(db) = connect(&self.projekt, true) {
            let _ = db.execute(
                "UPDATE fachmodelle SET inhaber='' WHERE fach=?1 AND vergabe=?2",
                rusqlite::params![self.fach.kennung(), self.vergabe],
            );
        }
    }
}
