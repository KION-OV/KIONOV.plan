//! Inhaltadressiertes, projektlokales Mediendepot. Kein Pfad stammt aus dem Manifest.
use super::{valid_hex, Capture, Library, Result, BLOCK};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use zeroize::Zeroizing;

#[derive(Default, Clone)]
pub struct Progress(Arc<Steps>);
#[derive(Default)]
struct Steps {
    stop: AtomicBool,
    done: AtomicU64,
    total: AtomicU64,
}
impl Progress {
    pub(crate) fn flag(&self) -> &AtomicBool {
        &self.0.stop
    }
    pub fn stop(&self) {
        self.0.stop.store(true, Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        if self.0.stop.load(Ordering::Relaxed) {
            Err("Vorgang abgebrochen. Das Modell ist unverändert.".into())
        } else {
            Ok(())
        }
    }
    pub fn start(&self, n: u64) {
        self.0.done.store(0, Ordering::Relaxed);
        self.0.total.store(n, Ordering::Relaxed)
    }
    pub fn add(&self, n: usize) {
        self.0.done.fetch_add(n as u64, Ordering::Relaxed);
    }
    pub fn counts(&self) -> (u64, u64) {
        (
            self.0.done.load(Ordering::Relaxed),
            self.0.total.load(Ordering::Relaxed),
        )
    }
}
pub fn io(e: std::io::Error) -> String {
    format!("Lokales Mediendepot · {e}")
}
fn unsafe_link(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Auch NTFS-Junctions und Platzhalter werden als unsicher behandelt.
        if m.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    m.is_symlink()
}
pub fn checked_file(path: &Path) -> Result<File> {
    let m = fs::symlink_metadata(path).map_err(io)?;
    if !m.is_file() || unsafe_link(&m) {
        return Err("Nur lokale, reguläre Belegdateien öffnen.".into());
    }
    let f = File::open(path).map_err(io)?;
    if !f.metadata().map_err(io)?.is_file() {
        return Err("Kein regulärer Beleg.".into());
    }
    Ok(f)
}
pub fn folder(project: &Path) -> PathBuf {
    let mut name = project.as_os_str().to_os_string();
    name.push(".Daten");
    name.into()
}
pub(crate) fn ensure(dir: &Path, create: bool) -> Result<()> {
    if create {
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut configured = builder;
            configured.mode(0o700);
            configured
        };
        if let Err(e) = builder.create(dir) {
            if e.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(io(e));
            }
        }
    }
    let m = fs::symlink_metadata(dir).map_err(io)?;
    if !m.is_dir() || unsafe_link(&m) {
        return Err("Das Depot muss ein lokaler Ordner ohne Umleitung sein.".into());
    }
    Ok(())
}
pub fn path(project: &Path, hash: &str) -> Result<PathBuf> {
    if !valid_hex(hash, 64) {
        return Err("Ungültige Kennung im Mediendepot.".into());
    }
    let dir = folder(project);
    ensure(&dir, false)?;
    Ok(dir.join(format!("{hash}.bin")))
}
pub fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
#[derive(Default)]
pub struct Hashes {
    bytes: Sha256,
    blocks: Sha256,
}
impl Hashes {
    pub fn update(&mut self, chunk: &[u8]) {
        self.bytes.update(chunk);
        self.blocks.update(Sha256::digest(chunk))
    }
    pub fn finish(self, f: &Capture) -> Result<String> {
        if format!("{:x}", self.blocks.finalize()) != f.checksum {
            return Err(format!("Blockprüfsumme von „{}“ stimmt nicht.", f.name));
        }
        Ok(format!("{:x}", self.bytes.finalize()))
    }
}
pub fn verify(project: &Path, f: &Capture, hash: &str, progress: &Progress) -> Result<()> {
    read_into(project, f, hash, progress, |_| Ok(()))
}
pub fn read_into(
    project: &Path,
    f: &Capture,
    hash: &str,
    progress: &Progress,
    mut use_data: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    progress.check()?;
    let file = checked_file(&path(project, hash)?)?;
    if file.metadata().map_err(io)?.len() != f.bytes {
        return Err(format!("Dateilänge von „{}“ stimmt nicht.", f.name));
    }
    let mut file = BufReader::new(file);
    let mut hashes = Hashes::default();
    let mut left = f.bytes;
    let mut buf = Zeroizing::new(vec![0u8; BLOCK.min(f.bytes as usize)]);
    while left > 0 {
        progress.check()?;
        let n = left.min(BLOCK as u64) as usize;
        file.read_exact(&mut buf[..n]).map_err(io)?;
        hashes.update(&buf[..n]);
        use_data(&buf[..n])?;
        left -= n as u64;
        progress.add(n);
    }
    if file.read(&mut [0]).map_err(io)? != 0 || hashes.finish(f)? != hash {
        return Err(format!("Prüfwert von „{}“ stimmt nicht.", f.name));
    }
    Ok(())
}
#[derive(Clone, Debug)]
pub struct Check {
    pub results: BTreeMap<String, Result<()>>,
    verified: BTreeMap<String, (u64, std::time::SystemTime)>,
}
fn stamp(project: &Path, hash: &str) -> Option<(u64, std::time::SystemTime)> {
    let path = path(project, hash).ok()?;
    let m = fs::symlink_metadata(path).ok()?;
    if unsafe_link(&m) || !m.is_file() {
        return None;
    }
    Some((m.len(), m.modified().ok()?))
}
impl Check {
    pub fn report(&self) -> String {
        let bad = self.results.values().filter(|v| v.is_err()).count();
        format!(
            "{} von {} Dateien intakt · {bad} gesperrt",
            self.results.len() - bad,
            self.results.len()
        )
    }
    pub fn valid(&self, hash: &str) -> bool {
        self.results.get(hash).is_some_and(|r| r.is_ok())
    }
    pub fn clear(&self) -> bool {
        self.results.values().all(|v| v.is_ok())
    }
    pub fn unchanged(&self, project: &Path, hash: &str) -> bool {
        self.valid(hash)
            && self
                .verified
                .get(hash)
                .is_some_and(|s| Some(*s) == stamp(project, hash))
    }
    pub fn current(&self, project: &Path) -> bool {
        self.clear() && self.results.keys().all(|h| self.unchanged(project, h))
    }
}
pub fn audit(project: &Path, m: &Library, progress: &Progress) -> Result<Check> {
    let mut results = BTreeMap::new();
    let mut verified = BTreeMap::new();
    m.validate()?;
    let unique = unique_files(m);
    let total = unique.values().map(|f| f.bytes).sum();
    progress.start(total);
    for (hash, f) in unique {
        let before = stamp(project, hash);
        let v = verify(project, f, hash, progress).and_then(|_| {
            let after = stamp(project, hash);
            if before.is_none() || before != after {
                return Err("Der Beleg hat sich während der Prüfung geändert.".into());
            }
            verified.insert(hash.clone(), after.unwrap());
            Ok(())
        });
        progress.check()?;
        results.insert(hash.clone(), v);
    }
    Ok(Check { results, verified })
}
fn unique_files(m: &Library) -> BTreeMap<&String, &Capture> {
    let mut files = BTreeMap::new();
    for s in m.entries() {
        for f in &s.data.captures {
            files.insert(&s.hashes[&f.id], f);
        }
    }
    files
}

/// Die temporären Namen sind unabhängig von der Quelle. Bei einem Fehler
/// werden ausschließlich die von dieser Instanz erzeugten Dateien entfernt.
pub struct Stage {
    project: PathBuf,
    temps: BTreeSet<PathBuf>,
    queue: BTreeMap<String, PathBuf>,
}
impl Drop for Stage {
    fn drop(&mut self) {
        for p in &self.temps {
            let _ = fs::remove_file(p);
        }
    }
}
impl Stage {
    pub fn new(project: &Path) -> Self {
        Self {
            project: project.into(),
            temps: BTreeSet::new(),
            queue: BTreeMap::new(),
        }
    }
    pub fn create(&mut self) -> Result<(PathBuf, File)> {
        use ring::rand::{SecureRandom, SystemRandom};
        let dir = folder(&self.project);
        ensure(&dir, true)?;
        let mut seed = [0u8; 32];
        SystemRandom::new()
            .fill(&mut seed)
            .map_err(|_| "Lokaler Zufallsgenerator nicht bereit.")?;
        let p = dir.join(format!(".aufnahme-{}.teil", digest(&seed)));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let file = opts.open(&p).map_err(io)?;
        self.temps.insert(p.clone());
        Ok((p, file))
    }
    pub fn schedule(
        &mut self,
        tmp: PathBuf,
        hash: &str,
        f: &Capture,
        progress: &Progress,
    ) -> Result<()> {
        if !self.temps.contains(&tmp) {
            return Err("Fremde Arbeitsdatei im Mediendepot.".into());
        }
        let dest = path(&self.project, hash)?;
        if dest.try_exists().map_err(io)? {
            verify(&self.project,f,hash,progress).map_err(|_|format!("Der vorhandene Beleg „{}“ ist verändert. Die fremde Datei bleibt erhalten. Das Original aus einer Sicherung wiederherstellen.",f.name))?;
        } else {
            self.queue.insert(hash.to_owned(), tmp);
        }
        Ok(())
    }
    pub fn publish(self) -> Result<usize> {
        let mut count = 0;
        for (hash, tmp) in &self.queue {
            let dest = path(&self.project, hash)?;
            // Ohne Überschreiben veröffentlichen. Bei konkurrierenden Importen
            // ist ein belegter Name immer ein Konflikt.
            crate::neu::install_new(tmp,&dest).map_err(|e|format!("Der Beleg konnte nicht sicher angelegt werden. Freien Speicher und Zugriffsrechte des lokalen Ordners prüfen. {e}"))?;
            count += 1;
        }
        Ok(count)
    }
}
pub fn copy_one(
    from: &Path,
    f: &Capture,
    hash: &str,
    dest: &Path,
    progress: &Progress,
) -> Result<()> {
    if dest.try_exists().map_err(io)?
        || !dest
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(f.ext.as_str()))
    {
        return Err("Für das Original einen neuen Dateinamen mit passender Endung wählen.".into());
    }
    let dir = dest.parent().ok_or("Das Ziel hat keinen Ordner.")?;
    let tmp = dir.join(format!(".aufnahme-{}.teil", crate::ausgabe::uid()));
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(io)?;
    progress.start(f.bytes);
    let status = read_into(from, f, hash, progress, |b| out.write_all(b).map_err(io))
        .and_then(|_| out.sync_all().map_err(io));
    drop(out);
    let result = status
        .and_then(|_| progress.check())
        .and_then(|_| crate::neu::install_new(&tmp, dest).map_err(io));
    let _ = fs::remove_file(&tmp);
    result
}
pub fn copy(from: &Path, to: &Path, m: &Library, progress: &Progress) -> Result<()> {
    if from == to || m.is_empty() {
        return Ok(());
    }
    m.validate()?;
    let unique = unique_files(m);
    progress.start(unique.values().map(|f| f.bytes).sum());
    let mut stage = Stage::new(to);
    for (hash, f) in unique {
        progress.check()?;
        let (tmp, mut file) = stage.create()?;
        read_into(from, f, hash, progress, |b| file.write_all(b).map_err(io))?;
        file.sync_all().map_err(io)?;
        drop(file);
        stage.schedule(tmp, hash, f, progress)?;
    }
    progress.check()?;
    stage.publish()?;
    Ok(())
}
