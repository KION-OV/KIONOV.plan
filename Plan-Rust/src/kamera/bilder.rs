//! Die Analyse arbeitet auf orientierten Bilddaten im lokalen Prozess.
//! HEIC wird an den explizit konfigurierten oder lokal installierten
//! FFmpeg-Decoder über anonyme Pipes übergeben. Weder Dateipfade noch
//! Netzwerkprotokolle werden als Eingabe an den Codec durchgereicht.
use super::{
    messfeld::{self, Candidate},
    Photo, Result,
};
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageFormat, ImageReader, Limits};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
const MAX_FILE: usize = 64 * 1024 * 1024;

pub(crate) fn ffmpeg() -> Result<PathBuf> {
    let mut paths = Vec::new();
    if let Some(p) = std::env::var_os("KIONOV_FFMPEG") {
        paths.push(p.into())
    }
    #[cfg(windows)]
    {
        if let Some(p) = std::env::var_os("LOCALAPPDATA") {
            paths.push(PathBuf::from(p).join("Microsoft/WinGet/Links/ffmpeg.exe"));
        }
        paths.push(PathBuf::from("C:/Program Files/ffmpeg/bin/ffmpeg.exe"));
    }
    #[cfg(not(windows))]
    for p in [
        "/usr/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/opt/homebrew/bin/ffmpeg",
    ] {
        paths.push(PathBuf::from(p));
    }
    paths.into_iter().find(|p|p.is_absolute()&&p.is_file())
        .ok_or("Für HEIC und Videos wird ein lokaler FFmpeg-Decoder benötigt. Den vollständigen Pfad über KIONOV_FFMPEG setzen und die App erneut öffnen.".into())
}
pub(crate) fn command() -> Result<Command> {
    let mut cmd = Command::new(ffmpeg()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.env_remove("FFREPORT").args([
        "-hide_banner",
        "-nostdin",
        "-loglevel",
        "error",
        "-max_alloc",
        "268435456",
        "-filter_threads",
        "1",
        "-threads",
        "2",
        "-max_pixels",
        "48000000",
    ]);
    Ok(cmd)
}
pub(super) fn timed(
    mut cmd: Command,
    bytes: Vec<u8>,
    max: usize,
    stop: &AtomicBool,
) -> Result<Vec<u8>> {
    if stop.load(Ordering::Relaxed) {
        return Err("Vorgang abgebrochen.".into());
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Der lokale Decoder konnte nicht starten. {e}"))?;
    let mut stream = child.stdin.take().ok_or("Eingang des Decoders fehlt.")?;
    let out = child.stdout.take().ok_or("Ausgang des Decoders fehlt.")?;
    let start = Instant::now();
    let writer = std::thread::spawn(move || {
        let _ = stream.write_all(&bytes);
    });
    let reader = std::thread::spawn(move || {
        let mut v = vec![];
        out.take(max as u64 + 1).read_to_end(&mut v).map(|_| v)
    });
    let done = loop {
        if stop.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            let _ = child.wait();
            break Err(
                "Lokale Bildverarbeitung abgebrochen oder Zeitlimit überschritten.".to_owned(),
            );
        }
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status.success()),
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(e.to_string());
            }
        }
    };
    let _ = writer.join();
    let data = reader
        .join()
        .map_err(|_| "Bildverarbeitung unterbrochen.")?
        .map_err(|e| e.to_string())?;
    if !done? || data.len() > max || data.is_empty() {
        return Err("Diese Bildvariante lässt sich nicht vollständig dekodieren. Als unverändertes PNG oder JPEG erneut versuchen.".into());
    }
    Ok(data)
}
fn heif(b: &[u8]) -> bool {
    if b.len() < 16 || &b[4..8] != b"ftyp" {
        return false;
    }
    let n = u32::from_be_bytes(b[0..4].try_into().unwrap()) as usize;
    (16..=b.len().min(4096)).contains(&n)
        && b[8..n]
            .chunks_exact(4)
            .enumerate()
            .any(|(i, f)| i != 1 && matches!(f, b"heic" | b"heix" | b"hevc" | b"hevx"))
}
pub(crate) fn decode(bytes: Vec<u8>, stop: &AtomicBool) -> Result<DynamicImage> {
    if bytes.is_empty() || bytes.len() > MAX_FILE {
        return Err("Leere Bilddatei oder mehr als 64 MiB.".into());
    }
    let (b, fmt) = if heif(&bytes) {
        let mut cmd = command()?;
        cmd.args([
            "-protocol_whitelist",
            "pipe",
            "-f",
            "mov",
            "-i",
            "pipe:0",
            "-map",
            "0:v:0",
            "-frames:v",
            "1",
            "-an",
            "-sn",
            "-dn",
            "-map_metadata",
            "-1",
            "-pix_fmt",
            "rgb24",
            "-threads",
            "1",
            "-c:v",
            "png",
            "-f",
            "image2pipe",
            "pipe:1",
        ]);
        (
            timed(cmd, bytes, 160 * 1024 * 1024, stop)?,
            ImageFormat::Png,
        )
    } else {
        let Ok(fmt @ (ImageFormat::Jpeg | ImageFormat::Png)) = image::guess_format(&bytes) else {
            return Err("Eine JPEG-, PNG- oder HEIC-Aufnahme wählen.".into());
        };
        (bytes, fmt)
    };
    let mut r = ImageReader::with_format(Cursor::new(b), fmt);
    let mut limits = Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(256 * 1024 * 1024);
    r.limits(limits);
    let mut decoder = r
        .into_decoder()
        .map_err(|e| format!("Bild nicht lesbar. {e}"))?;
    let (w, h) = decoder.dimensions();
    if w.min(h) < 32 || u64::from(w) * u64::from(h) > 48_000_000 {
        return Err("Die Auflösung liegt außerhalb des Bildbereichs.".into());
    }
    let orientation = decoder
        .orientation()
        .map_err(|_| "Bildorientierung nicht lesbar.")?;
    let mut image =
        DynamicImage::from_decoder(decoder).map_err(|e| format!("Das Bild ist beschädigt. {e}"))?;
    image.apply_orientation(orientation);
    Ok(image)
}
#[derive(Clone)]
pub(super) struct Source {
    pub photo: Photo,
    pub marks: Vec<Candidate>,
    pub thumbnail: Arc<eframe::egui::ColorImage>,
    pub error: String,
    pub active: bool,
}
impl Source {
    pub fn from_bytes(name: &str, bytes: Vec<u8>, stop: &AtomicBool) -> Result<Self> {
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let image = decode(bytes, stop)?;
        if stop.load(Ordering::Relaxed) {
            return Err("Vorgang abgebrochen.".into());
        }
        let (w, h) = image.dimensions();
        let size = [w, h];
        let gray = if w.max(h) > 2048 {
            image.thumbnail(2048, 2048).into_luma8()
        } else {
            image.to_luma8()
        };
        let mut photo = Photo {
            name: name.to_owned(),
            digest,
            size,
            centers: vec![],
        };
        let thumb = image.thumbnail(1140, 840).to_rgba8();
        let thumbnail = Arc::new(eframe::egui::ColorImage::from_rgba_unmultiplied(
            [thumb.width() as usize, thumb.height() as usize],
            thumb.as_raw(),
        ));
        let marks = messfeld::candidates(&gray, size)?;
        let error = messfeld::auto(&mut photo, &marks).err().unwrap_or_default();
        let active = error.is_empty();
        Ok(Self {
            photo,
            marks,
            error,
            thumbnail,
            active,
        })
    }
    pub fn from_file(path: &Path, stop: &AtomicBool) -> Result<Self> {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Bildname nicht lesbar.")?;
        let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > MAX_FILE as u64 {
            return Err("Lokale Bilddatei bis 64 MiB wählen.".into());
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::from_bytes(name, bytes, stop)
    }
}

pub(super) fn examples(stop: &AtomicBool) -> Result<Vec<Source>> {
    let files: [(&str, &[u8]); 8] = [
        (
            "Feld-01.png",
            include_bytes!("../../Test/AUF-05/Messfeld/Feld-01.png"),
        ),
        (
            "Feld-02.png",
            include_bytes!("../../Test/AUF-05/Messfeld/Feld-02.png"),
        ),
        (
            "Feld-03.png",
            include_bytes!("../../Test/AUF-05/Messfeld/Feld-03.png"),
        ),
        (
            "Feld-04.png",
            include_bytes!("../../Test/AUF-05/Messfeld/Feld-04.png"),
        ),
        (
            "Feld-05.png",
            include_bytes!("../../Test/AUF-05/Messfeld/Feld-05.png"),
        ),
        (
            "Feld-06.png",
            include_bytes!("../../Test/AUF-05/Messfeld/Feld-06.png"),
        ),
        (
            "Feld-07.png",
            include_bytes!("../../Test/AUF-05/Messfeld/Feld-07.png"),
        ),
        (
            "Feld-08.png",
            include_bytes!("../../Test/AUF-05/Messfeld/Feld-08.png"),
        ),
    ];
    files
        .into_iter()
        .map(|(name, data)| Source::from_bytes(name, data.to_vec(), stop))
        .collect()
}
pub(super) fn from_depot(
    path: &Path,
    capture: &crate::aufnahme::Capture,
    hash: &str,
    stop: &AtomicBool,
) -> Result<Source> {
    use crate::aufnahme::depot::{read_into, Progress};
    if capture.bytes > MAX_FILE as u64 {
        return Err("Foto über 64 MiB.".into());
    }
    let mut buffer = Vec::with_capacity(capture.bytes as usize);
    let pr = Progress::default();
    read_into(path, capture, hash, &pr, |b| {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        buffer.extend_from_slice(b);
        Ok(())
    })?;
    Source::from_bytes(&capture.name, buffer, stop)
}
