//! Eine unveränderte Aufnahme ist die Quelle. Die örtliche Punktdatei ist
//! jederzeit daraus wiederherstellbar und gehört nicht zur Projektfreigabe.
use super::*;
use crate::aufnahme::depot::{self, io};
use aufmasskern::kacheln::{Reader, Writer};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
pub(super) fn write_to(
    path: &Path,
    source: &Source,
    progress: &Progress,
    emit: impl FnOnce(&mut Writer<File>) -> Result<()>,
) -> Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut current = None;
    for _ in 0..50 {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_extension(format!("{}-{id}.teil", std::process::id()));
        match OpenOptions::new().create_new(true).write(true).open(&temp) {
            Ok(f) => {
                current = Some((Temp(temp), f));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(io(e)),
        }
    }
    let (guard, f) = current.ok_or("Kein freier Arbeitsname für die Punktkacheln.")?;
    let mut w = Writer::new(f, source.clone())?;
    emit(&mut w)?;
    progress.check()?;
    w.finish()?.sync_all().map_err(io)?;
    let mut ready = Reader::open(&guard.0, source)?;
    ready.overview()?;
    drop(ready);
    progress.check()?;
    // Nur den abgeleiteten Cache im eigenen Arbeitsordner ersetzen.
    if path.exists() {
        drop(depot::checked_file(path)?)
    }
    std::fs::rename(&guard.0, path).map_err(io)
}

pub(super) fn prepare(
    s: &Loaded,
    root: &Path,
    pr: &Progress,
    rebuild: bool,
) -> Result<PreparedCloud> {
    let source = Source::from_scan(&s.scan.hash, &s.scan.info);
    depot::ensure(root, true)?;
    let path = root.join(source.name()?);
    if path.exists() && !rebuild {
        return open(&path, &source, true);
    }
    if pr.check().is_err() {
        return Err("Aufbau abgebrochen.".into());
    }
    write_to(&path, &source, pr, |w| {
        let info = &s.scan.info;
        pr.start(info.records);
        let mut last = 0;
        let got = wolke::read(
            s.original.input.reader()?,
            info.format,
            info.unit,
            |count, _| {
                pr.add(count.saturating_sub(last) as usize);
                last = count;
                pr.check()
            },
            |p| w.push(p),
        )?;
        if got != *info {
            return Err(
                "Die Punktdatei hat sich seit der Auswahl geändert. Den Scan erneut öffnen.".into(),
            );
        }
        // Die Formatleser dürfen Datensätze überspringen oder zurückspringen.
        // Prüfsumme getrennt am vollständigen Original prüfen.
        let check = s
            .original
            .input
            .clone()
            .inspect(pr, crate::aufnahme::MAX_MEDIA)?;
        if check.hash != source.hash {
            return Err("Die Originaldatei hat sich geändert. Den Scan erneut öffnen.".into());
        }
        pr.check()
    })?;
    open(&path, &source, false)
}
pub(super) fn open(path: &Path, source: &Source, cached: bool) -> Result<PreparedCloud> {
    let file = depot::checked_file(path)?;
    let bytes = file.metadata().map_err(io)?.len();
    let mut reader = Reader::new(file, source)?;
    let first = reader.overview()?;
    let low = Block::new(first, source.bounds);
    Ok(PreparedCloud {
        reader,
        low,
        source: source.clone(),
        bytes,
        cached,
    })
}
