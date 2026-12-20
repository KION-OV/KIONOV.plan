//! Der lokale Cycles-Prozess erhält ein flaches Dreiecksnetz, Kameradaten
//! und reine Farbparameter. Keine Projektdateien, Bibliotheken oder Prompts.
//! Python-Code stammt ausschließlich aus der eingebauten, festen Brücke.
use super::{
    ausgabe::{new_dir, write, CyclesRecord},
    *,
};
use serde_json::json;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::time::{Duration, Instant};
const BRIDGE: &[u8] = include_bytes!("cycles.py");
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub clean: bool,
    pub samples: u32,
    pub threads: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            clean: true,
            samples: 12,
            threads: 4,
        }
    }
}
/// Nur Systeminstallationen. Pfade aus Projekten werden nie gestartet.
pub fn installed() -> Option<PathBuf> {
    #[cfg(windows)]
    let paths = [
        r"C:\Program Files\Blender Foundation\Blender 5.2\blender.exe",
        r"C:\Program Files\Blender Foundation\Blender 5.1\blender.exe",
        r"C:\Program Files\Blender Foundation\Blender 5.0\blender.exe",
        r"C:\Program Files\Blender Foundation\Blender 4.5\blender.exe",
        r"C:\Program Files\Blender Foundation\Blender 4.4\blender.exe",
    ];
    #[cfg(not(windows))]
    let paths = [
        "/usr/bin/blender",
        "/usr/local/bin/blender",
        "/opt/blender/blender",
    ];
    paths.iter().map(PathBuf::from).find(|p| p.is_file())
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        for name in [
            "Auftrag.json",
            "Geometrie.bin",
            "Umfeld.rgba",
            "Ausgabe.png",
            "Bericht.json",
            "Fehler.txt",
            "Verlauf.log",
            "Szene.blend",
        ] {
            let _ = std::fs::remove_file(self.0.join(name));
        }
        let _ = std::fs::remove_dir(&self.0);
    }
}
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
fn read(path: &Path, max: usize) -> R<Vec<u8>> {
    let mut bytes = Vec::new();
    let f = File::open(path).map_err(|e| format!("Cycles-Ausgabe fehlt · {e}"))?;
    f.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > max {
        return Err("Die Ausgabe des Renderers ist unplausibel groß.".into());
    }
    Ok(bytes)
}
fn log_progress(dir: &Path, samples: u32, p: &AtomicU32) {
    let Ok(data) = read(&dir.join("Verlauf.log"), 2 * 1024 * 1024) else {
        return;
    };
    for line in String::from_utf8_lossy(&data).lines().rev() {
        if let Some((_, n)) = line.rsplit_once("Sample ") {
            if let Some(at) = n
                .split('/')
                .next()
                .and_then(|s| s.trim().parse::<u32>().ok())
            {
                p.fetch_max(12 + at.min(samples) * 78 / samples, Ordering::Relaxed);
                break;
            }
        }
        if line.contains("Denoising") {
            p.fetch_max(93, Ordering::Relaxed);
            break;
        }
        if line.contains("KIONOV Kamera") {
            p.fetch_max(10, Ordering::Relaxed);
            break;
        }
    }
}
fn prepare(dir: &Path, m: &Model, s: &Shot, opt: Options, blend: bool, stop: &AtomicBool) -> R<()> {
    m.validate()?;
    s.recipe.validate()?;
    s.frame.validate()?;
    if !(1..=1024).contains(&opt.samples) || !(1..=8).contains(&opt.threads) {
        return Err("Lichtproben oder CPU-Budget ungültig.".into());
    }
    if m.faces.len() > 700_000 {
        return Err("Für Cycles einen Ausschnitt unter 700.000 Dreiecken wählen.".into());
    }

    // Verschiedene Anstriche erhalten getrennte Materialplätze, ohne die
    // ursprünglichen Bauteilkennungen und Sichtrollen umzunummerieren.
    let fields = s.recipe.paint.surfaces;
    let mut recipes = Vec::new();
    if !fields.is_empty() {
        let tree = Tree::build(m, stop)?;
        fields.verify(&tree)?;
        let mut selected = vec![0u8; m.faces.len()];
        for (i, coating) in fields.iter().enumerate() {
            let slot = Role::ALL.len() + i;
            let paint = Paint {
                plaster: coating.material,
                ..s.recipe.paint
            };
            recipes.push(json!({"field":coating.field,"band":coating.band,"name":coating.material,"linear":paint.linear(Role::Wall)}));
            for face in tree.triangles.iter().filter(|v| v.field == coating.field) {
                selected[face.id as usize] = slot as u8
            }
        }
        write(&dir.join("Oberflaechen.bin"), &selected)?;
    }
    let at = dir.join("Geometrie.bin");
    let mut file =
        BufWriter::with_capacity(256 * 1024, File::create_new(at).map_err(|e| e.to_string())?);
    let mut chunk = Vec::with_capacity(512 * 44);
    let mut witness = Vec::new();
    let step = (m.faces.len() / 192).max(1);
    for (i, f) in m.faces.iter().enumerate() {
        if i % 512 == 0 {
            active(stop)?;
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            chunk.clear()
        }
        chunk.extend_from_slice(&(f.material as u32).to_le_bytes());
        chunk.extend_from_slice(&f.object.to_le_bytes());
        for (j, v) in f.p.iter().enumerate() {
            for c in v.xyz() {
                chunk.extend_from_slice(&c.to_le_bytes())
            }
            if i % step == 0 {
                if let Some([x, y, z]) = s.frame.project(*v) {
                    if z > 0.005 && x.abs() < 4. && y.abs() < 4. {
                        witness.push((3 * i + j, x, y))
                    }
                }
            }
        }
    }
    file.write_all(&chunk)
        .and_then(|_| file.flush())
        .map_err(|e| e.to_string())?;
    if witness.len() < 3 {
        return Err("Keine Kontrollpunkte vor der Kamera. Bitte einpassen.".into());
    }
    let [w, h, _, _] = s.params.output;
    let backdrop = if s.params.style[0] == 4 {
        active(stop)?;
        let pixels = umfeld::plate();
        active(stop)?;
        write(&dir.join("Umfeld.rgba"), bytemuck::cast_slice(pixels))?;
        json!({"pixels":[umfeld::W,umfeld::H],"gain":umfeld::gain(s.params.style[1])})
    } else {
        serde_json::Value::Null
    };
    let data = json!({"backdrop":backdrop,"recipe":s.recipe,"frame":s.frame,"size":[w,h],"style":s.params.style,
        "well":s.params.well,"params":s.params.color,"sun":s.recipe.sky_vector(),"bounds":[m.lo,m.hi],
        "roles":Role::ALL,"finishes":recipes,"count":m.faces.len(),"samples":opt.samples,"threads":opt.threads,
        "clean":opt.clean,"witness":witness,"geometry":m.hash(),"blend":blend});
    write(
        &dir.join("Auftrag.json"),
        &serde_json::to_vec(&data).map_err(|e| e.to_string())?,
    )
}
fn execute(
    base: &Path,
    m: &Model,
    s: &Shot,
    opt: Options,
    blend: bool,
    stop: &AtomicBool,
    progress: &AtomicU32,
) -> R<(Temp, CyclesRecord)> {
    active(stop)?;
    let exe = installed().ok_or(
        "Kein lokales Blender ab Version 4.4 gefunden. KIONOV kann das Bild selbst rendern.",
    )?;
    let base = std::path::absolute(base).map_err(|e| e.to_string())?;
    let d = Temp(new_dir(
        &base,
        &format!("Bildauftrag-{}", std::process::id()),
    )?);
    let path = &d.0;
    progress.store(1, Ordering::Relaxed);
    prepare(path, m, s, opt, blend, stop)?;
    active(stop)?;
    let log = File::create_new(path.join("Verlauf.log")).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(exe.parent().ok_or("Programmordner fehlt.")?)
        .args([
            "--background",
            "--factory-startup",
            "--disable-autoexec",
            "--offline-mode",
            "--threads",
        ])
        .arg(opt.threads.to_string())
        .args([
            "--python-exit-code",
            "1",
            "--python-expr",
            "import sys;exec(compile(sys.stdin.buffer.read(),'<KIONOV>', 'exec'))",
            "--",
        ])
        .arg(path)
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .env("OMP_NUM_THREADS", opt.threads.to_string())
        .env("OPENBLAS_NUM_THREADS", "1")
        .stdin(Stdio::piped())
        .stderr(Stdio::from(log.try_clone().map_err(|e| e.to_string())?))
        .stdout(Stdio::from(log));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW, BELOW_NORMAL_PRIORITY_CLASS
        cmd.creation_flags(0x0800_4000);
    }
    let mut child = Running(cmd.spawn().map_err(|e| format!("Cycles starten · {e}"))?);
    let mut stdin = child
        .0
        .stdin
        .take()
        .ok_or("Lokaler Auftrag nicht erreichbar.")?;
    let transmit = std::thread::spawn(move || stdin.write_all(BRIDGE));
    progress.store(4, Ordering::Relaxed);
    let start = Instant::now();
    loop {
        active(stop)?;
        if let Some(state) = child.0.try_wait().map_err(|e| e.to_string())? {
            if !state.success() {
                let mut reason =
                    std::fs::read_to_string(path.join("Fehler.txt")).unwrap_or_default();
                if reason.is_empty() {
                    let bytes =
                        read(&path.join("Verlauf.log"), 2 * 1024 * 1024).unwrap_or_default();
                    let line = String::from_utf8_lossy(&bytes);
                    reason = line
                        .lines()
                        .rev()
                        .find(|l| {
                            l.contains("Error:")
                                || l.contains("Error in")
                                || l.contains("unknown argument")
                        })
                        .unwrap_or("Lokales Blender konnte diesen Auftrag nicht ausführen.")
                        .to_owned();
                }
                return Err(format!(
                    "Cycles · {}",
                    reason
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(350)
                        .collect::<String>()
                ));
            }
            break;
        }
        if start.elapsed() > Duration::from_secs(8 * 3600) {
            return Err("Lokaler Bildauftrag hat acht Stunden überschritten.".into());
        }
        log_progress(path, opt.samples, progress);
        std::thread::sleep(Duration::from_millis(115));
    }
    transmit
        .join()
        .map_err(|_| "Cycles-Brücke unterbrochen.")?
        .map_err(|e| format!("Cycles nicht gestartet · {e}"))?;
    progress.store(96, Ordering::Relaxed);
    active(stop)?;
    let record: CyclesRecord = serde_json::from_slice(&read(&path.join("Bericht.json"), 4096)?)
        .map_err(|e| format!("Kamerabericht · {e}"))?;
    record.check(m.faces.len(), opt.samples, opt.clean)?;
    Ok((d, record))
}
pub fn render(
    base: &Path,
    m: &Model,
    s: &Shot,
    q: Quality,
    opt: Options,
    stop: &AtomicBool,
    progress: &AtomicU32,
) -> R<Image> {
    let (d, record) = execute(base, m, s, opt, false, stop, progress)?;
    let max = s.params.output[0] as usize * s.params.output[1] as usize * 5 + 1_048_576;
    let png = read(&d.0.join("Ausgabe.png"), max)?;
    let raster = Raster::decode(&png)?;
    active(stop)?;
    let route = if opt.clean {
        Route::Neural
    } else {
        Route::Cycles
    };
    let img = Image::bind(m, s, route, q, raster, png, Some(record))?;
    progress.store(100, Ordering::Relaxed);
    Ok(img)
}
pub fn studio(
    parent: &Path,
    m: &Model,
    s: &Shot,
    opt: Options,
    stop: &AtomicBool,
    progress: &AtomicU32,
) -> R<PathBuf> {
    let (d, _) = execute(parent, m, s, opt, true, stop, progress)?;
    let dir = new_dir(parent, "Blender")?;
    let dest = dir.join("Szene.blend");
    let result = (|| -> R<()> {
        active(stop)?;
        let mut src = File::open(d.0.join("Szene.blend")).map_err(|e| e.to_string())?;
        let mut out = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&dest)
            .map_err(|e| e.to_string())?;
        let mut buf = [0u8; 65536];
        loop {
            active(stop)?;
            let n = src.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        }
        out.sync_all().map_err(|e| e.to_string())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&dest);
        let _ = std::fs::remove_dir(&dir);
        return Err(e);
    }
    progress.store(100, Ordering::Relaxed);
    Ok(dest)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uebergabe_nur_geometrie_und_bildparameter() {
        let mut m = Model::default();
        m.push([V::X, V::Z, V::Y], Role::Frame, 9).unwrap();
        let r = Shot::new(&m, Recipe::default(), 480, Quality::Still).unwrap();
        let t = Temp(new_dir(&std::env::temp_dir(), "kionov-bild-transfer").unwrap());
        prepare(
            &t.0,
            &m,
            &r,
            Options::default(),
            false,
            &AtomicBool::new(false),
        )
        .unwrap();
        let b = std::fs::read(t.0.join("Geometrie.bin")).unwrap();
        assert_eq!(b.len(), 44);
        assert_eq!(&b[..8], &[3, 0, 0, 0, 9, 0, 0, 0]);
        let text = std::fs::read_to_string(t.0.join("Auftrag.json")).unwrap();
        assert!(!text.contains("password") && !text.contains("path") && !text.contains("prompt"));
        let args: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(args["witness"].as_array().unwrap().len(), 3);
    }
}
