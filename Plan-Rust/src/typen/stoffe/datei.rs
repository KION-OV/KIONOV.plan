//! Einzelner unveränderlicher Baustoffstand. Dateien enthalten nur Material und Herkunft.
use super::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
const FORMAT: &str = "KIONOV.plan/Baustoff/1";
const LIMIT: u64 = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::typen) struct Card {
    schema: String,
    pub(in crate::typen) value: Material,
    digest: String,
}
impl Card {
    pub(super) fn scan(dir: &Path) -> R<(Vec<Self>, usize)> {
        let mut list = BTreeMap::new();
        let mut skipped = 0;
        let mut files = 0;
        for item in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
            let path = item.map_err(|e| e.to_string())?.path();
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("kmat"))
            {
                continue;
            }
            files += 1;
            if files > 512 {
                return Err("Mehr als 512 Baustoffdateien. Unterordner wählen.".into());
            }
            match Self::read(&path) {
                Ok(card) => {
                    list.insert((card.value.name.to_lowercase(), card.digest.clone()), card);
                }
                Err(_) => skipped += 1,
            }
        }
        Ok((list.into_values().collect(), skipped))
    }
    pub(in crate::typen) fn new(m: &Material) -> R<Self> {
        static TEMPLATE: std::sync::OnceLock<Entry> = std::sync::OnceLock::new();
        let mut sample = TEMPLATE
            .get_or_init(|| Library::examples().remove(0))
            .clone();
        let i = match m.role.as_str() {
            "EXTERIOR_RENDER" => 0,
            "MINERAL_WOOL" | "WOOD_FIBRE" => 1,
            "MASONRY" | "REINFORCED_CONCRETE" | "CLT" => 2,
            "INTERIOR_PLASTER" => 3,
            _ => return Err("Schichtrolle wird nicht unterstützt.".into()),
        };
        sample.materials[i] = m.clone();
        sample
            .check()
            .map_err(|_| "Name, Quelle und Kennwerte des Baustoffs prüfen.")?;
        let bytes = serde_json::to_vec(&(FORMAT, m)).map_err(|e| e.to_string())?;
        let digest = format!("{:x}", Sha256::digest(bytes));
        Ok(Self {
            schema: FORMAT.into(),
            value: m.clone(),
            digest,
        })
    }
    pub(super) fn stamp(&self) -> String {
        self.digest[..10].to_owned()
    }
    pub(super) fn key(&self) -> Key {
        Key {
            id: format!("KM-{}", self.digest),
            value: self.value.clone(),
        }
    }
    fn check(&self) -> R<()> {
        if self != &Self::new(&self.value)? {
            return Err(
                "Baustoffdatei hat eine unbekannte Version oder eine abweichende Prüfsumme.".into(),
            );
        }
        Ok(())
    }
    pub(super) fn read(file: &Path) -> R<Self> {
        let meta = std::fs::symlink_metadata(file).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > LIMIT {
            return Err("Reguläre Baustoffdatei bis 16 KiB wählen.".into());
        }
        let mut data = Vec::new();
        std::fs::File::open(file)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut data))
            .map_err(|e| e.to_string())?;
        if data.len() as u64 != meta.len() {
            return Err("Die Datei hat sich während des Lesens geändert.".into());
        }
        let card: Self =
            serde_json::from_slice(&data).map_err(|_| "Baustoffdatei nicht lesbar.")?;
        card.check()?;
        Ok(card)
    }
    pub(in crate::typen) fn save(&self, dir: &Path) -> R<PathBuf> {
        self.check()?;
        let name = self
            .value
            .name
            .chars()
            .take(36)
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect::<String>();
        let path = dir.join(format!("Baustoff-{name}-{}.kmat", self.stamp()));
        let tmp = dir.join(format!(".{}.tmp", crate::ausgabe::uid()));
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        let written = (|| -> R<()> {
            f.write_all(&bytes)
                .and_then(|_| f.sync_all())
                .map_err(|e| e.to_string())?;
            drop(f);
            if Self::read(&tmp)? != *self {
                return Err("Gespeicherte Daten weichen ab.".into());
            }
            std::fs::hard_link(&tmp, &path)
                .map_err(|e| format!("Baustoff konnte nicht gesichert werden. {e}"))?;
            Ok(())
        })();
        let _ = std::fs::remove_file(tmp);
        written?;
        Ok(path)
    }
    pub(in crate::typen) fn pick() -> Option<R<Self>> {
        let path = rfd::FileDialog::new()
            .add_filter("KIONOV Baustoff", &["kmat"])
            .pick_file()?;
        Some(Self::read(&path))
    }
    pub(in crate::typen) fn replace(&self, e: &Entry, i: usize) -> R<Entry> {
        self.check()?;
        if e.materials.get(i).is_none_or(|m| m.role != self.value.role) {
            return Err("Der Baustoff passt nicht zur gewählten Schichtrolle.".into());
        }
        if e.materials[i] == self.value {
            return Err("Dieser Baustoff ist bereits zugeordnet.".into());
        }
        let mut next = e.clone();
        next.materials[i] = self.value.clone();
        next.wall.layers[i] = self.key().id;
        next.wall.id = format!("CAD-{}", crate::ausgabe::uid());
        next.wall.name = format!(
            "Aufbau mit {}",
            self.value.name.chars().take(100).collect::<String>()
        );
        next.wall.revision = 1;
        next.wall.source = format!("Projektvariante · Baustoff {}", self.stamp());
        next.wall.r_db = None;
        next.wall.r_source = None;
        next.check()?;
        Ok(next)
    }
}
