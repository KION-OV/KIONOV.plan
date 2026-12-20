use super::*;
use std::fs;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{Read, Write};
const LIMIT: u64 = 192 * 1024;
const MAX_ENTRIES: usize = 2048;
#[derive(Clone, Debug)]
pub(super) struct Shelf {
    pub root: PathBuf,
}
#[derive(Clone, Debug)]
pub(super) struct Review {
    pub path: PathBuf,
    pub release: Release,
    pub previous: Option<Release>,
    pub same: bool,
}
fn regular(meta: &Metadata) -> bool {
    if meta.is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    true
}
fn directory(dir: &Path, create: bool) -> R<bool> {
    let meta = match fs::symlink_metadata(dir) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && create => {
            fs::create_dir(dir).map_err(|e| format!("Ordner kann nicht erstellt werden. {e}"))?;
            fs::symlink_metadata(dir).map_err(|e| e.to_string())?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("Ordner nicht erreichbar. {e}")),
    };
    if !regular(&meta) || !meta.is_dir() {
        return Err("Büroordner ist ein Verweis oder keine lokale Ablage.".into());
    }
    Ok(true)
}
pub(super) fn read(path: &Path) -> R<Release> {
    if path
        .extension()
        .and_then(|s| s.to_str())
        .is_none_or(|t| !t.eq_ignore_ascii_case("kfenster"))
    {
        return Err("Eine .kfenster-Datei wählen.".into());
    }
    let meta =
        fs::symlink_metadata(path).map_err(|e| format!("Bürostand nicht erreichbar. {e}"))?;
    if !regular(&meta) || !meta.is_file() || meta.len() > LIMIT {
        return Err("Keine reguläre Fensterdatei bis 192 KiB.".into());
    }
    let mut buffer = Vec::new();
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(LIMIT + 1)
        .read_to_end(&mut buffer)
        .map_err(|e| e.to_string())?;
    if buffer.len() as u64 > LIMIT || buffer.len() as u64 != meta.len() {
        return Err("Vorlage während des Lesens geändert.".into());
    }
    let s: Release = serde_json::from_slice(&buffer)
        .map_err(|_| "Vorlage beschädigt oder Versionsformat unbekannt.")?;
    s.validate()?;
    Ok(s)
}
fn save(path: &Path, s: &Release) -> R<()> {
    s.validate()?;
    let buf = serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?;
    if buf.len() as u64 > LIMIT {
        return Err("Version mit Historie zu groß.".into());
    }
    let dir = path.parent().ok_or("Zielordner fehlt.")?;
    directory(dir, false)?
        .then_some(())
        .ok_or("Zielordner fehlt.")?;
    let temp = dir.join(format!(".{}-fenster.tmp", uid()));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = (|| -> R<()> {
        file.write_all(&buf)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        // Der Name erscheint erst beim Einhängen der vollständig geschriebenen Datei.
        // Ein konkurrierendes Bürofenster kann einen vorhandenen Stand nie ersetzen.
        fs::hard_link(&temp, path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Dieser Stand existiert bereits. Bibliothek aktualisieren.".into()
            } else {
                format!("Neuer Stand konnte auf diesem Laufwerk nicht veröffentlicht werden. {e}")
            }
        })?;
        let verified = read(path)?;
        if verified != *s {
            return Err("Kontrolle der gesicherten Vorlage fehlgeschlagen.".into());
        }
        Ok(())
    })();
    let _ = fs::remove_file(temp);
    result
}
impl Shelf {
    fn dir(&self, create: bool) -> R<Option<PathBuf>> {
        let parent = self.root.parent().ok_or("Ablage nicht eingerichtet.")?;
        if !directory(parent, false)? || !directory(&self.root, create)? {
            return Ok(None);
        }
        Ok(Some(self.root.clone()))
    }
    fn path(&self, release: &Release) -> PathBuf {
        self.root.join(format!(
            "{}-V{:04}.kfenster",
            release.series(),
            release.revision()
        ))
    }
    pub fn all(&self, series: Option<&str>) -> R<Vec<Release>> {
        let Some(dir) = self.dir(false)? else {
            return Ok(vec![]);
        };
        let files = fs::read_dir(dir).map_err(|e| e.to_string())?;
        let mut versions = Vec::new();
        for (i, f) in files.enumerate() {
            if i >= MAX_ENTRIES {
                return Err("Zu viele Dateien im Büroordner. Ablage prüfen.".into());
            }
            let path = f.map_err(|e| e.to_string())?.path();
            if path.extension().is_none_or(|x| x != "kfenster") {
                continue;
            }
            let raw = path.file_name().unwrap_or_default().to_string_lossy();
            if series.is_some_and(|s| !raw.starts_with(s)) {
                continue;
            }
            let q = read(&path).map_err(|e| format!("{raw} · {e}"))?;
            if self.path(&q) != path {
                return Err(format!("Die Datei {raw} hat einen anderen Schlüssel."));
            }
            versions.push(q);
        }
        versions.sort_by(|a, b| (a.series(), a.revision()).cmp(&(b.series(), b.revision())));
        for two in versions.windows(2) {
            if two[0].series() == two[1].series() {
                two[1].admits(&two[0])?
            }
        }
        Ok(versions)
    }
    pub fn latest(&self, series: &str) -> R<Option<Release>> {
        Ok(self.all(Some(series))?.pop())
    }
    pub fn review(&self, r: &Release) -> R<Review> {
        r.validate()?;
        let path = self.path(r);
        let previous = self.latest(r.series())?;
        if let Some(q) = &previous {
            r.admits(q)?;
        }
        let same = previous.as_ref() == Some(r);
        Ok(Review {
            path,
            previous,
            same,
            release: r.clone(),
        })
    }
    pub fn publish(&self, request: &Review) -> R<PathBuf> {
        let fresh = self.review(&request.release)?;
        if fresh.previous != request.previous
            || fresh.path != request.path
            || fresh.same != request.same
        {
            return Err("Die Ablage hat sich geändert. Den Stand erneut prüfen.".into());
        }
        if fresh.same {
            return Err("Diesen Stand enthält die Bibliothek bereits.".into());
        }
        self.dir(true)?.ok_or("Büroordner fehlt.")?;
        save(&fresh.path, &fresh.release)?;
        Ok(fresh.path)
    }
    pub fn import_copy(&self, path: &Path) -> R<Release> {
        let r = read(path)?;
        if let Some(previous) = self.latest(r.series())? {
            r.admits(&previous)?
        }
        Ok(r)
    }
}
