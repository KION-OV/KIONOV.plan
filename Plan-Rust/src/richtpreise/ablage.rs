//! Umgewandelte Kataloge auf dem Rechner, je Ausgabe eine Datei. Sie liegen im
//! Datenordner des Benutzerkontos, nie im Projekt und nie im Repository.
use super::{Ausgabe, Katalog, R};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

/// Kennung und Fassung des Dateiformats.
const KOPF: &[u8] = b"KIONOV-RPV-1\n";
const ENDUNG: &str = "richtpreise";
const MAX_DATEI: u64 = 64 * 1024 * 1024;
const MAX_INHALT: u64 = 256 * 1024 * 1024;
const KAPUTT: &str =
    "Der gespeicherte Preiskatalog ist beschädigt. Bitte die amtlichen Dateien neu einlesen.";

pub(super) fn ordner() -> R<PathBuf> {
    #[cfg(windows)]
    let daten = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let daten = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".local/share")));
    daten
        .filter(|p| p.is_absolute())
        .map(|p| p.join("KIONOV/Plan/Richtpreise"))
        .ok_or_else(|| "Der Datenordner des Benutzerkontos fehlt.".into())
}
fn name(a: &Ausgabe) -> String {
    format!("{}-{}-{}.{ENDUNG}", a.land, a.jahr, a.fassung)
}

pub(super) fn schreiben(k: &Katalog) -> R<Vec<u8>> {
    let inhalt = serde_json::to_vec(k).map_err(|e| e.to_string())?;
    let mut d = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    let gepackt = d
        .write_all(&inhalt)
        .and_then(|()| d.finish())
        .map_err(|e| e.to_string())?;
    let mut aus = KOPF.to_vec();
    aus.extend_from_slice(&Sha256::digest(&gepackt));
    aus.extend_from_slice(&gepackt);
    Ok(aus)
}
pub(super) fn lesen(bytes: &[u8]) -> R<Katalog> {
    let rest = bytes.strip_prefix(KOPF).filter(|r| r.len() > 32).ok_or(KAPUTT)?;
    let (summe, gepackt) = rest.split_at(32);
    if Sha256::digest(gepackt).as_slice() != summe {
        return Err(KAPUTT.into());
    }
    let mut inhalt = Vec::new();
    flate2::read::DeflateDecoder::new(gepackt)
        .take(MAX_INHALT)
        .read_to_end(&mut inhalt)
        .map_err(|_| KAPUTT)?;
    serde_json::from_slice::<Katalog>(&inhalt)
        .map_err(|_| KAPUTT)?
        .fertig()
}

/// Legt den Katalog ab und ersetzt dieselbe Ausgabe. Andere bleiben erhalten.
pub(super) fn sichern(ordner: &Path, k: &Katalog) -> R<PathBuf> {
    std::fs::create_dir_all(ordner)
        .map_err(|e| format!("Der Ordner für den Preiskatalog lässt sich nicht anlegen. {e}"))?;
    let ziel = ordner.join(name(&k.kopf.ausgabe));
    crate::dateien::publish(&ziel, &schreiben(k)?, |b| {
        if lesen(b)? == *k {
            Ok(())
        } else {
            Err("Der gesicherte Preiskatalog stimmt nicht überein.".into())
        }
    })?;
    Ok(ziel)
}
pub(super) fn laden(pfad: &Path) -> R<Katalog> {
    let mut bytes = Vec::new();
    std::fs::File::open(pfad)
        .and_then(|f| f.take(MAX_DATEI).read_to_end(&mut bytes))
        .map_err(|e| format!("Der Preiskatalog lässt sich nicht öffnen. {e}"))?;
    lesen(&bytes)
}
/// Alle abgelegten Kataloge. Ein fehlender Ordner ist kein Fehler.
pub(super) fn liste(ordner: &Path) -> Vec<PathBuf> {
    let Ok(eintraege) = std::fs::read_dir(ordner) else {
        return Vec::new();
    };
    let mut liste: Vec<PathBuf> = eintraege
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == ENDUNG))
        .collect();
    liste.sort();
    liste
}
