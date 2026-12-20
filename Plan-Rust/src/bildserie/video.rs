//! Lokaler Videoleser für MP4 und MOV. Nur die gewählte Spur wird als RGB abgerufen.
//! Die Protokollliste schließt Netzwerkzugriffe aus. Externe MOV-Referenzen bleiben aus.
use super::*;
use std::io::{BufRead, BufReader, Read};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
fn line(r: &mut impl BufRead) -> Result<Option<String>> {
    let mut s = String::new();
    let n = (&mut *r)
        .take(100)
        .read_line(&mut s)
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(None);
    }
    if n >= 100 || !s.ends_with('\n') {
        return Err("Unerwartetes Einzelbild im Videostrom.".into());
    }
    Ok(Some(s.trim().to_owned()))
}
fn frames(r: impl Read) -> Result<Vec<image::RgbImage>> {
    let mut out = vec![];
    let mut r = BufReader::new(r);
    let mut pixels = 0;
    while let Some(h) = line(&mut r)? {
        if h != "P6" || out.len() > MAX_IMAGES {
            return Err("Der Decoder liefert keine lesbare Bildfolge.".into());
        }
        let bad = "Ungültige Bildgröße im Video.";
        let n = line(&mut r)?.ok_or(bad)?;
        let sizes = n
            .split_ascii_whitespace()
            .map(|x| x.parse::<u32>())
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|_| bad)?;
        let &[w, h] = sizes.as_slice() else {
            return Err(bad.into());
        };
        if w.max(h) > 960 || w.min(h) < 72 || line(&mut r)?.as_deref() != Some("255") {
            return Err(bad.into());
        }
        let len = w as usize * h as usize;
        pixels += len;
        if pixels > 64_000_000 {
            return Err("Zu viele Videopixel. Einen kürzeren Ausschnitt wählen.".into());
        }
        let mut data = vec![0u8; len * 3];
        r.read_exact(&mut data)
            .map_err(|_| "Ein Videobild ist unvollständig.")?;
        out.push(image::RgbImage::from_raw(w, h, data).ok_or(bad)?);
    }
    Ok(out)
}
pub(super) fn read(
    input: &Input,
    clip: Clip,
    pr: &Progress,
) -> Result<(Vec<image::RgbImage>, [u32; 2], bool)> {
    clip.validate()?;
    let path = input.local_path()?;
    let _locked = crate::aufnahme::depot::checked_file(&path)?;
    let mut cmd = crate::kamera::bilder::command()?;
    let filter=format!("fps={}:start_time=0,showinfo=checksum=0,scale=w='min(iw,960)':h='min(ih,960)':force_original_aspect_ratio=decrease,setsar=1,format=rgb24",clip.fps);
    cmd.args([
        "-loglevel",
        "info",
        "-nostats",
        "-xerror",
        "-protocol_whitelist",
        "file,pipe",
        "-f",
        "mov",
        "-enable_drefs",
        "0",
        "-use_absolute_path",
        "0",
        "-ss",
    ])
    .arg(clip.start.to_string())
    .arg("-i")
    .arg(path)
    .args([
        "-map",
        "0:v:0",
        "-an",
        "-sn",
        "-dn",
        "-map_metadata",
        "-1",
        "-vf",
        &filter,
        "-frames:v",
        &(MAX_IMAGES + 1).to_string(),
        "-threads",
        "1",
        "-c:v",
        "ppm",
        "-f",
        "image2pipe",
        "pipe:1",
    ]);
    pr.check()?;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Lokaler Videodecoder konnte nicht starten. {e}"))?;
    let bytes = child.stdout.take().unwrap();
    let diag = child.stderr.take().unwrap();
    let failed = Arc::new(AtomicBool::new(false));
    let err = failed.clone();
    let reader = std::thread::spawn(move || {
        let r = frames(bytes);
        if r.is_err() {
            err.store(true, Ordering::Relaxed)
        }
        r
    });
    let meta = std::thread::spawn(move || {
        let mut v = vec![];
        let mut r = BufReader::new(diag);
        let mut b = Vec::new();
        loop {
            b.clear();
            if (&mut r)
                .take(4096)
                .read_until(b'\n', &mut b)
                .unwrap_or_default()
                == 0
            {
                break;
            }
            if v.len() > MAX_IMAGES + 4 {
                continue;
            }
            let s = String::from_utf8_lossy(&b);
            if !s.starts_with("[Parsed_showinfo_") || !s.contains("pts_time:") {
                continue;
            }
            let Some((x, y)) = s
                .split_ascii_whitespace()
                .find_map(|s| s.strip_prefix("s:"))
                .and_then(|v| v.split_once('x'))
            else {
                continue;
            };
            if let (Ok(x), Ok(y)) = (x.parse::<u32>(), y.parse::<u32>()) {
                v.push([x, y])
            }
        }
        v
    });
    let start = Instant::now();
    let ok = loop {
        if failed.load(Ordering::Relaxed)
            || pr.check().is_err()
            || start.elapsed() > Duration::from_secs(120)
        {
            let _ = child.kill();
            let _ = child.wait();
            break false;
        }
        match child.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let sizes = meta
        .join()
        .map_err(|_| "Keine Videoinformation erhalten.")?;
    let images = reader.join().map_err(|_| "Videoleser unterbrochen.")?;
    pr.check()?;
    let mut images = images?;
    if !ok || images.len() < 2 || sizes.len() < images.len() {
        return Err(
            "Video nicht vollständig lesbar. Startzeit, lokale MOV/MP4-Datei und Decoder prüfen."
                .into(),
        );
    }
    let first = sizes[0];
    if first[0].min(first[1]) < 72
        || u64::from(first[0]) * first[1] as u64 > 48_000_000
        || sizes.iter().any(|a| *a != first)
    {
        return Err("Bitte einen Abschnitt mit durchgehend gleicher Bildgröße wählen.".into());
    }
    let more = images.len() > MAX_IMAGES;
    images.truncate(MAX_IMAGES);
    Ok((images, first, more))
}
