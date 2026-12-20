//! Auch direkt ausgewählte Dateien werden erst auf ausdrückliche Übernahme
//! in das prüfsummengebundene Mediendepot des Projekts geschrieben.
use super::{
    depot::{self, io, Progress, Stage},
    *,
};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) trait Reader: Read + Seek + Send + Sync {}
impl<T: Read + Seek + Send + Sync> Reader for T {}
#[derive(Clone)]
enum Origin {
    File(PathBuf),
    Example(Arc<[u8]>),
    Existing {
        project: PathBuf,
        capture: Capture,
        hash: String,
    },
}
#[derive(Clone)]
pub(crate) struct Input {
    pub name: String,
    pub ext: String,
    origin: Origin,
}
#[derive(Clone)]
pub(crate) struct Original {
    pub input: Input,
    pub hash: String,
    pub capture: Capture,
}
fn id(s: &str) -> String {
    depot::digest(s.as_bytes())[..32].to_owned()
}
fn stamp(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1)
        .clamp(1, 8640000000000000)
}
impl Input {
    pub fn file(path: PathBuf) -> Result<Self> {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Dateiname kann nicht gelesen werden.")?
            .to_owned();
        if !label(&name, 255) {
            return Err("Einen eindeutigen, kurzen Dateinamen wählen.".into());
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        Ok(Self {
            name,
            ext,
            origin: Origin::File(path),
        })
    }
    pub fn example(name: &str, bytes: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            ext: name.rsplit('.').next().unwrap_or("").to_ascii_lowercase(),
            origin: Origin::Example(bytes.into()),
        }
    }
    pub fn existing(project: &Path, f: &Capture, hash: &str) -> Self {
        Self {
            name: f.name.clone(),
            ext: f.ext.clone(),
            origin: Origin::Existing {
                project: project.into(),
                capture: f.clone(),
                hash: hash.to_owned(),
            },
        }
    }
    pub fn available(project: &Path, library: &Library, exts: &[&str]) -> Vec<(String, Self)> {
        let mut files = Vec::new();
        let mut seen = BTreeSet::new();
        for entry in library.entries().iter().rev() {
            for f in &entry.data.captures {
                if !exts.contains(&f.ext.as_str()) {
                    continue;
                }
                let Some(hash) = entry.hashes.get(&f.id) else {
                    continue;
                };
                if seen.insert(hash) {
                    files.push((
                        format!("{} · {}", entry.data.name, entry.data.place(&f.area)),
                        Self::existing(project, f, hash),
                    ));
                }
            }
        }
        files
    }
    fn open(&self) -> Result<(Box<dyn Reader>, u64, u64)> {
        match &self.origin {
            Origin::Example(bytes) => Ok((
                Box::new(Cursor::new(bytes.clone())),
                bytes.len() as u64,
                stamp(SystemTime::now()),
            )),
            Origin::File(path) => {
                let file = depot::checked_file(path)?;
                let m = file.metadata().map_err(io)?;
                Ok((
                    Box::new(file),
                    m.len(),
                    stamp(m.modified().unwrap_or_else(|_| SystemTime::now())),
                ))
            }
            Origin::Existing {
                project,
                capture,
                hash,
            } => {
                let file = depot::checked_file(&depot::path(project, hash)?)?;
                let size = file.metadata().map_err(io)?.len();
                if size != capture.bytes {
                    return Err("Die Beleggröße weicht vom Projekt ab.".into());
                }
                Ok((Box::new(file), size, capture.captured))
            }
        }
    }
    pub fn local_path(&self) -> Result<PathBuf> {
        let path = match &self.origin {
            Origin::Existing { project, hash, .. } => depot::path(project, hash)?,
            Origin::File(path) => path.clone(),
            Origin::Example(_) => return Err("Für Video eine lokale Datei wählen.".into()),
        };
        let path = std::path::absolute(path).map_err(io)?;
        #[cfg(windows)]
        if !matches!(path.components().next(),Some(std::path::Component::Prefix(x)) if matches!(x.kind(),std::path::Prefix::Disk(_)|std::path::Prefix::VerbatimDisk(_)))
        {
            return Err("Für Videos ein lokales Laufwerk auswählen.".into());
        }
        Ok(path)
    }
    pub fn reader(&self) -> Result<Box<dyn Reader>> {
        Ok(self.open()?.0)
    }
    pub fn inspect(self, p: &Progress, max: u64) -> Result<Original> {
        let (_, n, _) = self.open()?;
        p.start(n);
        self.hash_while_copying(p, max, &mut std::io::sink())
    }
    pub fn bytes(self, p: &Progress, max: u64) -> Result<(Original, Vec<u8>)> {
        let mut buf = Vec::new();
        let f = self.hash_while_copying(p, max, &mut buf)?;
        Ok((f, buf))
    }
    fn hash_while_copying(&self, p: &Progress, max: u64, mut out: impl Write) -> Result<Original> {
        let (mut reader, bytes, captured) = self.open()?;
        if bytes == 0 || bytes > MAX_MEDIA.min(max) {
            return Err(format!(
                "„{}“ ist leer oder überschreitet die Dateigröße für diese Prüfung.",
                self.name
            ));
        }
        let (mut sha, mut checks) = (Sha256::new(), Sha256::new());
        let mut buf = vec![0u8; BLOCK.min(bytes as usize)];
        let mut left = bytes;
        while left > 0 {
            p.check()?;
            let n = buf.len().min(left as usize);
            let block = &mut buf[..n];
            reader.read_exact(block).map_err(io)?;
            out.write_all(block).map_err(io)?;
            sha.update(&*block);
            checks.update(Sha256::digest(&*block));
            left -= n as u64;
            p.add(n);
        }
        if reader.read(&mut [0]).map_err(io)? != 0 {
            return Err("Die Aufnahme änderte sich beim Einlesen.".into());
        }
        let hash = format!("{:x}", sha.finalize());
        let checksum = format!("{:x}", checks.finalize());
        let capture = if let Origin::Existing {
            hash: expected,
            capture,
            ..
        } = &self.origin
        {
            if expected != &hash || capture.checksum != checksum {
                return Err("Der Inhalt stimmt nicht mit dem Projektbeleg überein.".into());
            }
            capture.clone()
        } else {
            Capture {
                id: id(&format!("aufnahme:{hash}")),
                area: String::new(),
                side: Side::Unknown,
                name: self.name.clone(),
                ext: self.ext.clone(),
                bytes,
                checksum,
                captured,
                source: Source::File,
                width: 0,
                height: 0,
                sharpness: None,
                motion: vec![],
            }
        };
        Ok(Original {
            input: self.clone(),
            hash,
            capture,
        })
    }
}
pub(crate) struct Prepared {
    pub library: Library,
    pub stage: Stage,
    pub project: PathBuf,
    pub before: Library,
}
impl Prepared {
    pub fn check(&self, p: &crate::app::Plan) -> Result<()> {
        if p.files.project_path() != Some(self.project.as_path())
            || p.book.media != self.before
            || p.proposal.is_some()
            || p.job.is_some()
        {
            return Err("Der Projektstand hat sich geändert. Die Aufnahme erneut prüfen.".into());
        }
        Ok(())
    }
}
pub fn find<'a>(library: &'a Library, hash: &str) -> Option<&'a Capture> {
    library.entries().iter().rev().find_map(|s| {
        s.data
            .captures
            .iter()
            .find(|f| s.hashes.get(&f.id).is_some_and(|h| h == hash))
    })
}
pub fn prepare(
    project: &Path,
    library: &Library,
    inputs: &[Original],
    title: &str,
    p: &Progress,
) -> Result<Prepared> {
    let mut stage = Stage::new(project);
    let mut files = Vec::<Capture>::new();
    let mut hashes = BTreeMap::new();
    let mut seen = BTreeSet::new();
    p.start(inputs.iter().map(|f| f.capture.bytes).sum());
    for x in inputs {
        p.check()?;
        if !seen.insert(&x.hash) {
            continue;
        }
        if let Some(old) = find(library, &x.hash) {
            if old.bytes != x.capture.bytes
                || old.checksum != x.capture.checksum
                || old.ext != x.capture.ext
            {
                return Err("Ein vorhandener Beleg hat widersprüchliche Dateiangaben.".into());
            }
            depot::verify(project, old, &x.hash, p)?;
            continue;
        }
        let (temp, mut file) = stage.create()?;
        let proof = x.input.hash_while_copying(p, x.capture.bytes, &mut file)?;
        if proof.hash != x.hash || proof.capture.checksum != x.capture.checksum {
            return Err(format!(
                "„{}“ wurde nach der Prüfung verändert. Neu einlesen.",
                x.capture.name
            ));
        }
        file.sync_all().map_err(io)?;
        drop(file);
        stage.schedule(temp, &x.hash, &x.capture, p)?;
        let mut f = x.capture.clone();
        f.id = id(&format!("aufnahme:{}", x.hash));
        hashes.insert(f.id.clone(), x.hash.clone());
        files.push(f);
    }
    let next = if files.is_empty() {
        library.clone()
    } else {
        let code = hashes.values().cloned().collect::<String>();
        let tag = id(&format!("ort:{code}"));
        let changed = files.iter().map(|f| f.captured).max().unwrap_or(1);
        for f in &mut files {
            f.area = tag.clone()
        }
        let manifest = Manifest {
            version: 1,
            id: id(&format!("projekt:{code}")),
            revision: 1,
            changed,
            name: title.to_owned(),
            areas: vec![Place {
                id: tag,
                name: "Lokale Auswahl".into(),
                kind: Kind::Site,
                parent: None,
                to: None,
            }],
            captures: files,
            controls: Vec::new(),
        };
        library
            .with(Study {
                data: manifest,
                hashes,
            })?
            .0
    };
    p.check()?;
    Ok(Prepared {
        library: next,
        stage,
        project: project.into(),
        before: library.clone(),
    })
}
