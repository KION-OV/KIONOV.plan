//! Lokale Quelle eines Referenzstands: Fingerabdruck, Ablageort und
//! Vermessungsbezug. Hier wird nur gelesen.
use super::super::{ausrichtung::Toleranz, Result};
use crate::{modellkern::load, vermessung::System};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
};

const MAX_QUELLE: u64 = 2 * 1024 * 1024 * 1024;
const MAX_BERICHT: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Art {
    /// SHA-256 über alle Bytes.
    Datei,
    /// Prüfwert der freigegebenen Dateirevision. Ein vergebenes Schreibrecht
    /// ändert die Bytes einer .kplan-Datei, aber nicht ihren Inhalt.
    Projekt,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Datei {
    pub art: Art,
    pub name: String,
    /// Relativ zum Projektordner, wenn die Datei darin liegt.
    pub pfad: String,
    pub fingerabdruck: String,
    pub bytes: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Quelle {
    pub datei: Datei,
    /// Eigener Vermessungsbericht, wenn die Quelle den Bezug nicht selbst enthält.
    pub bericht: Option<Datei>,
    pub bezug: System,
    pub toleranz: Toleranz,
}
pub(crate) fn ist_projekt(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("kplan"))
}
fn groesse(path: &Path, max: u64) -> Result<u64> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let m = std::fs::symlink_metadata(path)
        .map_err(|e| format!("„{name}“ lässt sich nicht lesen. {e}"))?;
    if !m.is_file() || m.len() > max {
        return Err(format!(
            "„{name}“ ist keine gewöhnliche Datei oder größer als {} MiB.",
            max / 1024 / 1024
        ));
    }
    Ok(m.len())
}
fn sha256(path: &Path, max: u64) -> Result<(String, u64)> {
    groesse(path, max)?;
    let lesefehler = |e: std::io::Error| format!("Die Quelle lässt sich nicht lesen. {e}");
    let mut f = File::open(path).map_err(lesefehler)?.take(max + 1);
    let mut h = Sha256::new();
    let mut puffer = vec![0u8; 1024 * 1024];
    let mut bytes = 0u64;
    loop {
        let n = f.read(&mut puffer).map_err(lesefehler)?;
        if n == 0 {
            break;
        }
        h.update(&puffer[..n]);
        bytes += n as u64;
    }
    if bytes > max {
        return Err("Die Quelle ist während der Prüfung zu groß geworden.".into());
    }
    Ok((format!("{:x}", h.finalize()), bytes))
}
fn ablegen(projekt: &Path, path: &Path) -> Result<(String, String)> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Der Name der Quelle ist nicht lesbar.")?;
    let innen = projekt
        .parent()
        .and_then(|ordner| path.strip_prefix(ordner).ok())
        .filter(|p| p.is_relative());
    let pfad = match innen {
        Some(p) => p
            .iter()
            .map(|t| t.to_str())
            .collect::<Option<Vec<_>>>()
            .map(|t| t.join("/")),
        None => path.to_str().map(str::to_string),
    };
    Ok((
        name.into(),
        pfad.ok_or("Der Pfad der Quelle ist nicht lesbar.")?,
    ))
}
impl Datei {
    fn lesen(projekt: &Path, path: &Path) -> Result<(Self, Option<System>)> {
        let (name, pfad) = ablegen(projekt, path)?;
        if !ist_projekt(path) {
            let (fingerabdruck, bytes) = sha256(path, MAX_QUELLE)?;
            let art = Art::Datei;
            return Ok((
                Self {
                    art,
                    name,
                    pfad,
                    fingerabdruck,
                    bytes,
                },
                None,
            ));
        }
        let bytes = groesse(path, MAX_QUELLE)?;
        let (_, book, revision) = load(path)?;
        Ok((
            Self {
                art: Art::Projekt,
                name,
                pfad,
                fingerabdruck: revision.digest,
                bytes,
            },
            book.coordinates,
        ))
    }
    fn ort(&self, projekt: &Path) -> PathBuf {
        projekt
            .parent()
            .unwrap_or(Path::new(""))
            .join(Path::new(&self.pfad))
    }
    /// Liegt die Datei unterhalb des Projektordners? Nur dann wird sie ohne
    /// Zutun geöffnet. Ein fremdes Projekt kann so keinen Netzwerkpfad aufrufen.
    pub(super) fn innen(&self) -> bool {
        Path::new(&self.pfad)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    }
    fn unveraendert(&self, projekt: &Path) -> Result<bool> {
        let path = self.ort(projekt);
        match self.art {
            Art::Datei => Ok(groesse(&path, MAX_QUELLE)? == self.bytes
                && sha256(&path, MAX_QUELLE)?.0 == self.fingerabdruck),
            Art::Projekt => Ok(load(&path)?.2.digest == self.fingerabdruck),
        }
    }
}
impl Quelle {
    /// Liest Fingerabdruck und Vermessungsbezug. Eine .kplan-Quelle bringt den
    /// Bezug mit. Jede andere braucht den Bericht aus Grundstück → Vermessung.
    pub fn lesen(
        projekt: &Path,
        path: &Path,
        bericht: Option<&Path>,
        toleranz: Toleranz,
    ) -> Result<Self> {
        toleranz.pruefen()?;
        if matches!((projekt.canonicalize(), path.canonicalize()), (Ok(a), Ok(b)) if a == b) {
            return Err("Das ist dieses Projekt. Dafür ist keine externe Quelle nötig.".into());
        }
        let (datei, enthalten) = Datei::lesen(projekt, path)?;
        let (bericht, bezug) = if datei.art == Art::Projekt {
            let bezug = enthalten.ok_or_else(|| {
                format!(
                    "In „{}“ ist kein Vermessungsbezug freigegeben. Ohne ihn lässt sich der Nullpunkt nicht zuordnen.",
                    datei.name
                )
            })?;
            (None, bezug)
        } else {
            let path =
                bericht.ok_or("Zur Quelle fehlt der Vermessungsbericht „Vermessung.json“.")?;
            let (beleg, bezug) = bericht_lesen(projekt, path)?;
            (Some(beleg), bezug)
        };
        bezug.validate()?;
        Ok(Self {
            datei,
            bericht,
            bezug,
            toleranz,
        })
    }
    pub fn innen(&self) -> bool {
        self.datei.innen() && self.bericht.as_ref().is_none_or(Datei::innen)
    }
}
fn bericht_lesen(projekt: &Path, path: &Path) -> Result<(Datei, System)> {
    #[derive(Deserialize)]
    struct Bericht {
        version: u32,
        bezug: System,
    }
    let bytes = groesse(path, MAX_BERICHT)?;
    let mut inhalt = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_BERICHT + 1).read_to_end(&mut inhalt))
        .map_err(|e| format!("Der Vermessungsbericht lässt sich nicht lesen. {e}"))?;
    let b: Bericht = serde_json::from_slice(&inhalt)
        .map_err(|e| format!("Kein Vermessungsbericht aus Grundstück → Vermessung. {e}"))?;
    if b.version != 1 {
        return Err("Diese Fassung des Vermessungsberichts wird nicht unterstützt.".into());
    }
    if inhalt.len() as u64 != bytes {
        return Err("Der Vermessungsbericht wurde gerade geändert. Bitte neu prüfen.".into());
    }
    let (name, pfad) = ablegen(projekt, path)?;
    Ok((
        Datei {
            art: Art::Datei,
            name,
            pfad,
            fingerabdruck: format!("{:x}", Sha256::digest(&inhalt)),
            bytes,
        },
        b.bezug,
    ))
}
/// Vergleich der verknüpften Dateien mit ihrem heutigen Inhalt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Quellzustand {
    Gleich,
    /// Name der Datei, deren Fingerabdruck abweicht.
    Abweichend(String),
    NichtLesbar(String),
}
pub(crate) fn quelle_pruefen(projekt: &Path, q: &Quelle) -> Quellzustand {
    for d in [Some(&q.datei), q.bericht.as_ref()].into_iter().flatten() {
        match d.unveraendert(projekt) {
            Ok(true) => {}
            Ok(false) => return Quellzustand::Abweichend(d.name.clone()),
            Err(e) => return Quellzustand::NichtLesbar(e),
        }
    }
    Quellzustand::Gleich
}
