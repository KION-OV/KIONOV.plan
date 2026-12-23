//! --gpu-probe. Echte UI, synthetische Daten, kein Desktopzugriff.
//! Das Fenster liefert die Bilddateien. Zeitstempel im GPU-Callback und
//! nach Übernahme der CPU-Vorschau messen die Bildfolge in der Anwendung,
//! nicht die Monitorfrequenz oder die reine Ausführungszeit des Grafikchips.
use crate::app::Plan;
use eframe::{
    egui::{ColorImage, Context, Event, Id, ViewportCommand},
    CreationContext,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

mod aenderung;
pub(crate) mod dauerbetrieb;
pub(crate) mod sichtprobe;
mod stufen;
const BASE: f32 = -0.65;
const TURN: f32 = 0.235;
// Nur der Prüfmodus protokolliert Teilzeiten. Kein Dateizugriff im Zeichenpfad.
#[derive(Default)]
struct Abschnitte {
    seit: Option<Instant>,
    zeiten: std::collections::BTreeMap<&'static str, Vec<f64>>,
}
thread_local! {
    static MESSUNG: std::cell::RefCell<Abschnitte> = std::cell::RefCell::default();
}
pub(crate) fn mark(name: &'static str) {
    MESSUNG.with_borrow_mut(|m| {
        if let Some(t) = m.seit {
            let now = Instant::now();
            m.zeiten
                .entry(name)
                .or_default()
                .push(ms(now.duration_since(t)));
            m.seit = Some(now)
        }
    })
}
fn finish() -> Value {
    MESSUNG.with_borrow_mut(|m| {
        m.seit = None;
        Value::Object(
            std::mem::take(&mut m.zeiten)
                .into_iter()
                .map(|(name, v)| {
                    (
                        name.to_owned(),
                        json!({"p50":percentile(&v,0.50),"p95":percentile(&v,0.95)}),
                    )
                })
                .collect(),
        )
    })
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum TestMode {
    Pick,
    PickXXL,
    PickLarge,
    Delta,
    DeltaBig,
    Detail,
    DetailBig,
    Room,
    RoomComplex,
    Compare,
    Full,
    Complex,
    Long,
    Trial,
    Qa05,
}
fn mode() -> Option<TestMode> {
    static RUN: std::sync::OnceLock<Option<TestMode>> = std::sync::OnceLock::new();
    *RUN.get_or_init(|| {
        std::env::args_os().skip(1).find_map(|s| {
            Some(match s.to_str()? {
                "--gpu-treffer" => TestMode::Pick,
                "--gpu-treffer-xxl" => TestMode::PickXXL,
                "--gpu-treffer-komplex" => TestMode::PickLarge,
                "--gpu-aenderung" => TestMode::Delta,
                "--gpu-aenderung-komplex" => TestMode::DeltaBig,
                "--gpu-detail" => TestMode::Detail,
                "--gpu-detail-komplex" => TestMode::DetailBig,
                "--gpu-probe" => TestMode::Compare,
                "--gpu-referenz" => TestMode::Full,
                "--gpu-komplex" => TestMode::Complex,
                "--gpu-raum-xxl" => TestMode::Room,
                "--gpu-raum-komplex" => TestMode::RoomComplex,
                "--gpu-dauer" => TestMode::Long,
                "--gpu-dauer-kurz" => TestMode::Trial,
                "--qa05" => TestMode::Qa05,
                _ => return None,
            })
        })
    })
}
pub(crate) fn enabled() -> bool {
    mode().is_some()
}
/// QA-05 · Großmodelle und Dauerbetrieb, siehe `dauerbetrieb`.
pub(crate) fn qa05() -> bool {
    mode() == Some(TestMode::Qa05)
}
fn hits() -> bool {
    matches!(
        mode(),
        Some(TestMode::Pick | TestMode::PickXXL | TestMode::PickLarge)
    )
}
fn detail() -> bool {
    matches!(mode(), Some(TestMode::Detail | TestMode::DetailBig))
}
pub(crate) fn changes() -> bool {
    matches!(mode(), Some(TestMode::Delta | TestMode::DeltaBig))
}
pub(crate) fn full() -> bool {
    if hits() || changes() || detail() {
        return true;
    }
    matches!(
        mode(),
        Some(
            TestMode::Full
                | TestMode::Complex
                | TestMode::Room
                | TestMode::RoomComplex
                | TestMode::Long
                | TestMode::Trial
                | TestMode::Qa05
        )
    )
}
fn cases() -> usize {
    match mode() {
        Some(TestMode::Complex | TestMode::Room | TestMode::RoomComplex | TestMode::Trial) => 2,
        Some(TestMode::Long) => 120,
        _ => 8,
    }
}
fn seconds() -> f64 {
    match mode() {
        Some(TestMode::Long) => 60.,
        Some(TestMode::Trial) => 5.,
        Some(TestMode::Complex | TestMode::Room | TestMode::RoomComplex | TestMode::Full) => 8.,
        _ => 3.,
    }
}
pub(crate) fn work() -> bool {
    matches!(mode(), Some(TestMode::Long | TestMode::Trial | TestMode::Qa05))
}
fn room() -> bool {
    matches!(mode(), Some(TestMode::Room | TestMode::RoomComplex))
}
fn complex() -> bool {
    if matches!(
        mode(),
        Some(TestMode::PickLarge | TestMode::DeltaBig | TestMode::DetailBig)
    ) {
        return true;
    }
    matches!(mode(), Some(TestMode::Complex | TestMode::RoomComplex))
}
fn heavy() -> bool {
    work() || complex() || room()
}
fn root() -> PathBuf {
    if hits() {
        static OUT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        return OUT
            .get_or_init(|| {
                let stem = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
                    if std::env::args_os().any(|a| a == "--sprachzeiger" || a == "--schrank-3d") {
                        "target/Sprachzeiger"
                    } else { "Test/GPU-07" });
                let kind = match mode() {
                    Some(TestMode::PickXXL) => "XXL",
                    Some(TestMode::PickLarge) => "Komplex",
                    _ => "Haus",
                };
                let v = env!("CARGO_PKG_VERSION");
                (1..1000)
                    .map(|k| stem.join(format!("{v}-{kind}-{k:02}")))
                    .find(|d| !d.exists())
                    .expect("Messordner")
            })
            .clone();
    }
    if changes() || detail() {
        static FOLDER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        return FOLDER
            .get_or_init(|| {
                let version = env!("CARGO_PKG_VERSION");
                let size = if complex() { "Komplex" } else { "XXL" };
                let marked = if detail() {
                    "Detail"
                } else if std::env::args_os().any(|a| a == "--gpu-markiert") {
                    "Markiert"
                } else {
                    "Frei"
                };
                let stem = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(if detail() {
                    "Test/GPU-04"
                } else {
                    "Test/GPU-05"
                });
                (1..1000)
                    .map(|k| stem.join(format!("{version}-{size}-{marked}-{k:02}")))
                    .find(|d| !d.exists())
                    .expect("Messordner")
            })
            .clone();
    }
    if matches!(mode(), Some(TestMode::Complex | TestMode::RoomComplex))
        && std::env::args_os().any(|a| a == "--instanzvergleich")
    {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("Test/GPU-02")
            .join(env!("CARGO_PKG_VERSION"));
        // Die gemessenen Varianten bleiben auch nach einem neuen Stand lesbar.
        let path = match std::env::args_os().find_map(|s| {
            s.to_str()?
                .strip_prefix("--messreihe=")?
                .parse::<u16>()
                .ok()
        }) {
            Some(n) => path.with_file_name(format!("{}-{n:02}", env!("CARGO_PKG_VERSION"))),
            None => path,
        };
        return path.join(if room() { "Raum" } else { "Gesamt" }).join(
            if super::gpu::instanzen::enabled() {
                "Netze"
            } else {
                "Einzelteile"
            },
        );
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(match mode() {
        Some(TestMode::Complex) => "Test/GPU-03/Komplex",
        Some(TestMode::Room) => "Test/GPU-03/Zimmer-XXL",
        Some(TestMode::RoomComplex) => "Test/GPU-03/Zimmer-Komplex",
        Some(TestMode::Long) => "Test/GPU-03/Dauer",
        Some(TestMode::Trial) => "Test/GPU-03/Probelauf",
        Some(TestMode::Full) => "Test/GPU-03/Referenz",
        _ => "Test/GPU-03/Vergleich",
    })
}
// In der Dauerprobe rechnet genau ein zusätzlicher Arbeitsfaden an einem
// unabhängigen Grundriss. Der Messlauf braucht weder Anmeldung noch Netzwerk.
struct Check {
    stop: Arc<std::sync::atomic::AtomicBool>,
    count: Arc<std::sync::atomic::AtomicU64>,
    task: Option<std::thread::JoinHandle<()>>,
}
impl Check {
    fn new(d: &crate::kern::Doc) -> Result<Self> {
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        let count = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (done, n, plan) = (stop.clone(), count.clone(), d.clone());
        let task = std::thread::Builder::new()
            .name("CAD-Referenzgrundriss".into())
            .spawn(move || {
                while !done.load(Ordering::Acquire) {
                    let rooms = crate::raeume::erkennen(&plan);
                    if rooms.is_empty()
                        || !rooms
                            .iter()
                            .all(|r| r.flaeche.is_finite() && r.flaeche >= 0.)
                    {
                        break;
                    }
                    n.fetch_add(1, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(800));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            stop,
            count,
            task: Some(task),
        })
    }
}
impl Drop for Check {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
        if let Some(t) = self.task.take() {
            let _ = t.join();
        }
    }
}
fn id() -> Id {
    Id::new("KIONOV.plan/GPU-01/Prüflauf")
}
type State = Arc<Mutex<Probe>>;
type Result<T> = std::result::Result<T, String>;
fn fail(message: &str) -> ! {
    let _ = fs::create_dir_all(root());
    let _ = fs::write(root().join("Fehler.txt"), message);
    eprintln!("GPU-01 · {message}");
    std::process::exit(2)
}
pub(crate) fn setup(p: &mut Plan, cc: &CreationContext<'_>) {
    if qa05() {
        return dauerbetrieb::setup(p, cc);
    }
    let start = Instant::now();
    if let Err(e) = fs::create_dir_all(root()) {
        fail(&e.to_string());
    }
    if full() {
        let scale = cc.egui_ctx.native_pixels_per_point().unwrap_or(1.0);
        cc.egui_ctx.send_viewport_cmd(ViewportCommand::InnerSize(
            eframe::egui::vec2(1920., 1200.) / scale,
        ));
    }
    let Some(wgpu) = &cc.wgpu_render_state else {
        if hits() && std::env::args_os().any(|a| a == "--schrank-3d")
            && std::env::args_os().any(|a| a == "--cpu") {
            if let Err(e) = sichtprobe::setup(p, &cc.egui_ctx, json!({"backend":"CPU"})) {
                fail(&e)
            }
            return;
        }
        fail("Der Test erfordert ein WGPU-Fenster. Es ist kein WGPU-Adapter eingerichtet.");
    };
    let a = wgpu.adapter.get_info();
    let adapter = json!({"name":a.name,"treiber":a.driver,"treiberinfo":a.driver_info,
        "backend":format!("{:?}",a.backend),"typ":format!("{:?}",a.device_type),
        "hersteller_id":a.vendor,"geraet_id":a.device,"format":format!("{:?}",wgpu.target_format),
        "software":a.device_type==eframe::wgpu::DeviceType::Cpu});
    if hits() {
        if let Err(e) = sichtprobe::setup(p, &cc.egui_ctx, adapter) {
            fail(&e)
        }
        return;
    }
    if detail() {
        if let Err(e) = stufen::setup(p, &cc.egui_ctx, adapter) {
            fail(&e)
        }
        return;
    }
    if changes() {
        if let Err(e) = aenderung::setup(p, &cc.egui_ctx, adapter) {
            fail(&e)
        }
        return;
    }
    let mut run = Probe {
        start,
        adapter,
        first_ms: None,
        check: None,
        index: 0,
        stage: Stage::Settle,
        case_start: start,
        size_frames: 0,
        times: Vec::new(),
        costs: Vec::new(),
        meta: Value::Null,
        finished: false,
    };
    if let Err(e) = run.load(p).and_then(|_| run.save("läuft", None)) {
        fail(&e);
    }
    cc.egui_ctx
        .data_mut(|d| d.insert_temp(id(), Arc::new(Mutex::new(run))));
}
impl Plan {
    pub(crate) fn gpu_probe_end(&mut self, c: &Context, duration: Duration) {
        mark("Dialoge");
        MESSUNG.with_borrow_mut(|m| m.seit = None);
        if let Some(run) = c.data(|d| d.get_temp::<State>(id())) {
            let mut run = run.lock().unwrap();
            if matches!(run.stage, Stage::Orbit { .. }) {
                run.costs.push(ms(duration));
            }
        }
    }
    pub(crate) fn gpu_probe(&mut self, c: &Context) {
        if qa05() {
            return;
        }
        if hits() {
            if let Err(e) = sichtprobe::tick(self, c) {
                fail(&e)
            }
            return;
        }
        if detail() {
            if let Err(e) = stufen::tick(self, c) {
                fail(&e)
            }
            return;
        }
        if changes() {
            if let Err(e) = aenderung::tick(self, c) {
                fail(&e)
            }
            return;
        }
        let Some(run) = c.data(|d| d.get_temp::<State>(id())) else {
            fail("Prüflauf wurde nicht initialisiert.")
        };
        let mut run = run.lock().unwrap();
        if run.finished {
            return;
        }
        if let Err(e) = run.step(self, c) {
            let reason = format!("{} · {e}", run.name());
            let _ = run.save("Fehler", Some(&reason));
            fail(&reason);
        }
        if !run.finished {
            c.request_repaint();
        }
        if matches!(run.stage, Stage::Orbit { .. }) {
            MESSUNG.with_borrow_mut(|m| m.seit = Some(Instant::now()));
        }
    }
}

#[derive(Clone, Copy)]
enum Stage {
    Settle,
    Still,
    Orbit {
        since: Instant,
        frames: u64,
        uploads: u64,
        previews: u64,
    },
    Moving,
}
struct Probe {
    start: Instant,
    adapter: Value,
    first_ms: Option<f64>,
    check: Option<Check>,
    index: usize,
    stage: Stage,
    case_start: Instant,
    size_frames: usize,
    times: Vec<Value>,
    costs: Vec<f64>,
    meta: Value,
    finished: bool,
}
fn ms(t: Duration) -> f64 {
    t.as_secs_f64() * 1000.
}
fn percentile(values: &[f64], p: f64) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = (p * sorted.len() as f64).ceil() as usize;
    sorted.get(at.saturating_sub(1)).copied()
}
fn timing(times: &[Instant], since: Instant, elapsed: f64) -> Value {
    let intervals: Vec<_> = times
        .windows(2)
        .map(|p| ms(p[1].duration_since(p[0])))
        .collect();
    json!({"dauer_s":elapsed,"bilder":times.len(),"bilder_pro_s":times.len() as f64/elapsed,
        "erstes_bewegungsbild_ms":times.first().map(|t|ms(t.duration_since(since))),
        "kamera_p50_ms":percentile(&intervals,0.50),"kamera_p95_ms":percentile(&intervals,0.95),
        "kamera_max_ms":percentile(&intervals,1.),"abstaende_ms":intervals})
}
impl Probe {
    fn cpu(&self) -> bool {
        !heavy() && self.index % 2 == 1
    }
    fn zoom(&self) -> bool {
        if heavy() {
            self.index % 2 == 1
        } else {
            self.index % 4 >= 2
        }
    }
    fn xxl(&self) -> bool {
        heavy() || self.index >= 4
    }
    fn name(&self) -> String {
        format!(
            "{}-{}-{}",
            if complex() {
                "Komplex"
            } else if self.xxl() {
                "XXL"
            } else {
                "Haus"
            },
            if self.cpu() { "CPU" } else { "GPU" },
            if self.zoom() { "Zoom" } else { "Gesamt" }
        )
    }
    fn save(&self, status: &str, error: Option<&str>) -> Result<()> {
        let data = json!({"version":env!("CARGO_PKG_VERSION"),"stand":status,"fehler":error,
        "adapter":&self.adapter,"zeit_seit_ui_start_ms":ms(self.start.elapsed()),
        "erstbild_ab_ui_initialisierung_ms":self.first_ms,"durchlaeufe":&self.times,
        "hinweise":[
            "Alle Modelle wurden lokal erzeugt. Alle Fensterbilder stammen aus der Anwendung.",
            "Start ab Einrichtung des UI-Kontexts bis zur Bestätigung des ersten GPU-Bildes, ohne Prozessstart oder Gerätesuche.",
            "Erstansicht zeigt die erste navigierbare GPU-Geometrie. Ansicht bereit und die Messfahrt beziehen sich auf alle Details.",
            "Kamera-P95 ist das 95. Perzentil der Abstände zwischen GPU-Aufrufen im Renderpass bzw. übernommenen CPU-Vorschauen.",
            "Weder GPU-Hardwarezeit noch Bildfrequenz des Monitors. PNG-Aufnahmen und Schreiben liegen außerhalb des Zeitfensters.",
            "Der CPU-Vergleich verwendet dieselbe vorbereitete Szene. Ruhe zeigt das Detailbild, Bewegung die vereinfachte CPU-Vorschau.",
            "Zeit für Ansicht ab Kamera- oder Modellwechsel. Beim Modellwechsel einschließlich Erzeugung der synthetischen Datei im Arbeitsspeicher."
        ]});
        let bytes = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
        fs::write(root().join("Messung.json"), bytes).map_err(|e| e.to_string())
    }
    fn load(&mut self, p: &mut Plan) -> Result<()> {
        self.case_start = Instant::now();
        self.size_frames = 0;
        self.costs.clear();
        if self.index == 0 && heavy() {
            let (d, b) = if complex() {
                crate::messung::campus::complex()?
            } else {
                crate::messung::campus::example_xxl()?
            };
            if work() {
                self.check = Some(Check::new(&d)?);
            }
            p.load_project(
                d,
                b,
                if complex() {
                    "Komplexmodell"
                } else {
                    "Büropark XXL"
                },
            );
            p.bau.gap = 0.;
            p.bau.cap = !room();
            if room() {
                let top = p.book.house.as_ref().unwrap().levels.len() - 1;
                if !p.switch_floor(top) {
                    return Err("Das oberste Geschoss lässt sich nicht öffnen.".into());
                }
            }
        } else if self.index == 0 {
            p.sample_house();
            p.bau.gap = 1.15;
            p.bau.cap = false;
        } else if self.index == 4 {
            let (d, b) = crate::messung::campus::example_xxl()?;
            p.load_project(d, b, "Büropark XXL");
            p.bau.gap = 0.;
            p.bau.cap = true;
        }
        let house = p.book.house.as_ref().ok_or("Kein Haus geladen")?;
        let n: usize = (0..house.levels.len())
            .map(|i| house.doc(&p.doc, i).items.len())
            .sum();
        if n == 0 || (self.xxl() && n != if complex() { 500_000 } else { 107_904 }) {
            return Err(format!("Unerwartete Objektzahl {n}"));
        }
        p.perspective = true;
        p.ng.open = false;
        p.notice = None;
        p.view.renderer.set_cpu(self.cpu());
        p.view.yaw = BASE;
        let (zoom, pan, pitch) = match (self.xxl(), self.zoom()) {
            _ if room() => (1., [0., 0.], 0.56),
            (true, true) => (3., [0.10, -0.47], 0.40),
            (true, false) => (1., [0., 0.], 0.56),
            (false, true) => (2.25, [0.04, -0.22], 0.59),
            (false, false) => (1., [0., 0.], 0.61),
        };
        p.view.zoom = zoom;
        p.view.pitch = pitch;
        p.view.pan = pan;
        self.meta = json!({"fall":self.name(),"modell":if complex(){"Komplexmodell"}else if self.xxl(){"Büropark XXL"}else{"Haus am Hof"},
            "objekte":n,"geschosse":house.levels.len(),"dach":p.bau.cap,"abstand_m":p.bau.gap,
            "zoom":zoom,"pan":pan,"pitch":pitch,"yaw_start":BASE,"orbit_rad_pro_s":TURN,
            "pfad":if self.cpu(){"CPU"}else{"WGPU"}});
        if room() && self.zoom() {
            // Genau ein realer Schreibtischraum in der äußeren Reihe, mit
            // reproduzierbarem Mittelpunkt an der Leuchte im obersten Geschoss.
            let (cols, wings) = if complex() { (89, 16) } else { (80, 12) };
            let point = crate::kern::Pt::new(
                (cols - 3) as f64 * 4.5 + 2.25,
                (wings - 2) as f64 * 21. + 3.,
            );
            let id = p
                .doc
                .items
                .iter()
                .find(|i| i.kind == crate::kern::Kind::Light && i.a.dist(point) < 1e-8)
                .ok_or("Zielraum fehlt")?
                .id;
            p.view.target = Some(super::Target {
                point,
                height: 1.55,
                span: 9.6,
                part: 0.,
            });
            self.meta["zimmer"] = json!({"leuchte":id,"geschoss":house.active,"mitte_m":[point.x,point.y],"achsraster_m":[4.5,6.0]});
        }
        self.stage = Stage::Settle;
        Ok(())
    }
    fn shot(&mut self, p: &Plan, c: &Context, image: &ColorImage, kind: &str) -> Result<()> {
        if full() && image.size != [1920, 1200] {
            return Err(format!(
                "Die Bilddatei hat {} × {} Pixel. Der Referenzlauf erfordert 1920 × 1200.",
                image.width(),
                image.height()
            ));
        }
        let archive = !work() || self.index < 2 || self.index + 2 >= cases();
        let file = if work() {
            format!("Dauer-{:03}-{kind}.png", self.index + 1)
        } else {
            format!("{}-{kind}.png", self.name())
        };
        let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
        if archive {
            let path = root().join(&file);
            let mut encoder = png::Encoder::new(
                std::io::BufWriter::new(fs::File::create(path).map_err(|e| e.to_string())?),
                image.width() as u32,
                image.height() as u32,
            );
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
            writer.write_image_data(&bytes).map_err(|e| e.to_string())?;
            writer.finish().map_err(|e| e.to_string())?;
        }
        // Bildbeleg ohne Leisten und Hinweisfelder. Beide Projektionen müssen
        // unterhalb der Bedienelemente Modellinhalt zeigen.
        let pp = c.pixels_per_point();
        let r = p.area;
        let x0 = ((r.left() + 4.) * pp) as usize;
        let x1 = (((r.right() - 4.) * pp) as usize).min(image.width());
        let y0 = ((r.top() + 58.) * pp) as usize;
        let y1 = (((r.bottom() - 54.) * pp) as usize).min(image.height());
        if x1 <= x0 || y1 <= y0 {
            return Err("Modellfenster zu klein oder außerhalb der Aufnahme".into());
        }
        let mut hash = crc32fast::Hasher::new();
        let mut dark = 0;
        for y in y0..y1 {
            let from = 4 * (y * image.width() + x0);
            let row = &bytes[from..from + 4 * (x1 - x0)];
            hash.update(row);
            dark += row
                .chunks_exact(4)
                .filter(|px| px[0] < 202 || px[1] < 202 || px[2] < 195)
                .count();
        }
        if kind == "Bewegung" && room() && self.zoom() {
            let (distance, rate, zoom) = p
                .view
                .renderer
                .target_pixels(p, r.size(), pp)
                .ok_or("Zielaufnahme fehlt.")?;
            self.meta["ziel"] = json!({"abweichung_px":distance,"pixel_pro_meter":rate,"zoom":zoom,"breite_m":4.5,"tiefe_m":6.0});
            if distance > 1. || rate < 20. || zoom < 16. {
                return Err(format!(
                    "Zielraum verfehlt · {distance:.2} px · {rate:.2} px/m · {zoom:.1}×"
                ));
            }
        }
        let crc = hash.finalize();
        self.meta[kind] = json!({"datei":archive.then_some(&file),"bild_px":[image.width(),image.height()],
            "modellbereich_px":[x0,y0,x1,y1],"kontrastpunkte":dark,"crc32":crc});
        if dark < 100 {
            return Err(format!("Zu wenig Modellinhalt in {file}"));
        }
        if kind == "Bewegung" && self.meta["Ruhe"]["crc32"].as_u64() == Some(crc as u64) {
            return Err("Die Kamera hat das Fensterbild nicht geändert.".into());
        }
        Ok(())
    }
    fn step(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        let v = &p.view.renderer;
        if v.failed() {
            return Err("3D-Aufbau fehlgeschlagen".into());
        }
        if self.case_start.elapsed().as_secs() > seconds() as u64 + 130 {
            return Err("Zeitlimit für 3D-Aufbau oder Fensteraufnahme erreicht".into());
        }
        match self.stage {
            Stage::Settle => {
                // Im CreationContext meldet winit den Skalierungsfaktor unter Windows
                // teils noch als 1. Erst der aktive Viewport liefert echte Gerätepixel.
                if full() {
                    let actual = c.screen_rect().size() * c.pixels_per_point();
                    if actual.x.round() != 1920. || actual.y.round() != 1200. {
                        self.size_frames = 0;
                        if self.case_start.elapsed() > Duration::from_secs(30) {
                            return Err(format!(
                                "Auflösung {:.0} × {:.0} statt 1920 × 1200.",
                                actual.x, actual.y
                            ));
                        }
                        c.send_viewport_cmd(ViewportCommand::InnerSize(
                            eframe::egui::vec2(1920., 1200.) / c.pixels_per_point(),
                        ));
                        return Ok(());
                    }
                }
                // Die Größenänderung erreicht die Swapchain asynchron.
                // Ein früherer Bildbeleg darf nicht in diese Messfahrt gelangen.
                self.size_frames += 1;
                if full() && self.size_frames < 3 {
                    return Ok(());
                }
                if v.initial_visible() && self.meta.get("erstansicht_ms").is_none() {
                    self.meta["erstansicht_ms"] = json!(ms(self.case_start.elapsed()));
                    self.meta["erstansicht"] = json!("GPU · Wände, Öffnungen und Platten");
                    self.first_ms
                        .get_or_insert_with(|| ms(self.start.elapsed()));
                }
                if !v.settled() {
                    return Ok(());
                }
                if v.gpu_active() == self.cpu() {
                    return Err(
                        "Der aktive Renderpfad stimmt nicht mit dem Prüfauftrag überein.".into(),
                    );
                }
                self.first_ms
                    .get_or_insert_with(|| ms(self.start.elapsed()));
                self.meta["ansicht_bereit_ms"] = json!(ms(self.case_start.elapsed()));
                if self.meta.get("erstansicht_ms").is_none() {
                    self.meta["erstansicht_ms"] = self.meta["ansicht_bereit_ms"].clone();
                    self.meta["erstansicht"] = json!("Vollständig");
                }
                self.meta["gpu_uploads_bis_start"] = json!(v.gpu_uploads());
                let [before, after, types, parts, solids, former, changed, corners, surface] = v.amounts();
                self.meta["puffer"] = json!({"einzeln_stride":super::gpu::BODY_STRIDE,"vorher_bytes":before,"jetzt_bytes":after,"typen":types,"einbauten":parts,"teilkoerper":solids,"einzeln_bytes":former,"geteilt_bytes":changed,"flaechen_ecken":corners,"flaechen_bytes":surface,"index_bytes":64*30*2,"alter_index_bytes":30*2});
                self.stage = Stage::Still;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            Stage::Still | Stage::Moving => {
                let Some(image) = c.input(|i| {
                    i.events.iter().find_map(|e| {
                        if let Event::Screenshot { image, .. } = e {
                            Some(image.clone())
                        } else {
                            None
                        }
                    })
                }) else {
                    return Ok(());
                };
                if full() && matches!(self.stage, Stage::Still) && image.size != [1920, 1200] {
                    self.stage = Stage::Settle;
                    self.size_frames = 0;
                    if self.index == 0 {
                        self.first_ms = None;
                    }
                    self.meta.as_object_mut().unwrap().remove("erstansicht_ms");
                    c.send_viewport_cmd(ViewportCommand::InnerSize(
                        eframe::egui::vec2(1920., 1200.) / c.pixels_per_point(),
                    ));
                    return Ok(());
                }
                if matches!(self.stage, Stage::Still) {
                    self.shot(p, c, &image, "Ruhe")?;
                    let since = Instant::now();
                    v.begin_trace();
                    self.stage = Stage::Orbit {
                        since,
                        frames: v.gpu_frames(),
                        uploads: v.gpu_uploads(),
                        previews: v.previews,
                    };
                    p.view.yaw = BASE + 0.001;
                } else {
                    self.shot(p, c, &image, "Bewegung")?;
                    self.times.push(self.meta.take());
                    self.index += 1;
                    if self.index == cases() {
                        self.save("abgeschlossen", None)?;
                        self.finished = true;
                        p.allow_exit = true;
                        c.send_viewport_cmd(ViewportCommand::Close);
                    } else {
                        self.save("läuft", None)?;
                        self.load(p)?;
                    }
                }
            }
            Stage::Orbit {
                since,
                frames,
                uploads,
                previews,
            } => {
                let elapsed = since.elapsed().as_secs_f64();
                p.view.yaw = BASE + TURN * (elapsed.min(seconds()) as f32);
                if room() && self.zoom() {
                    let t = (elapsed / (seconds() * 0.8)).clamp(0., 1.) as f32;
                    let smooth = t * t * (3. - 2. * t);
                    p.view.target.as_mut().ok_or("Fehlender Zielpunkt")?.part = smooth;
                    p.view.pitch = 0.56 + 0.65 * smooth;
                    self.meta["pitch_ende"] = json!(p.view.pitch);
                } else if heavy() && self.zoom() {
                    let t = (elapsed / seconds()).clamp(0., 1.) as f32;
                    let smooth = t * t * (3. - 2. * t);
                    p.view.zoom = 1. + smooth * 9.;
                    p.view.pan = [0.1 * smooth, -1.1 * smooth];
                    self.meta["zoom_ende"] = json!(p.view.zoom);
                }
                if elapsed >= seconds() {
                    let times = v.end_trace();
                    let gpu = v.gpu_frames().saturating_sub(frames);
                    let cpu = v.previews.saturating_sub(previews);
                    let delta = v.gpu_uploads().saturating_sub(uploads);
                    self.meta["kamera"] = timing(&times, since, elapsed);
                    if let Some(check) = &self.check {
                        self.meta["kamera"]
                            .as_object_mut()
                            .unwrap()
                            .remove("abstaende_ms");
                        let n = check.count.load(std::sync::atomic::Ordering::Relaxed);
                        if n == 0 || check.task.as_ref().is_none_or(|t| t.is_finished()) {
                            return Err("Raumberechnung im Hintergrund nicht aktiv".into());
                        }
                        self.meta["lauf"] = json!(self.index + 1);
                        self.meta["raumlaeufe"] = json!(n);
                    }
                    self.meta["ui_abschnitte_ms"] = finish();
                    self.meta["ui_p50_ms"] = json!(percentile(&self.costs, 0.50));
                    self.meta["ui_p95_ms"] = json!(percentile(&self.costs, 0.95));
                    if !self.cpu() {
                        let [total, shown, draws] = v.submission();
                        self.meta["letztes_bild"] = json!({"instanzen_vor_sichttest":total,"instanzen_nach_sichttest":shown,"zeichenaufrufe_körper":draws});
                    }
                    self.meta["gpu_callbacks"] = json!(gpu);
                    self.meta["cpu_vorschauen"] = json!(cpu);
                    self.meta["uploads_im_orbit"] = json!(delta);
                    self.meta["yaw_ende"] = json!(p.view.yaw);
                    if delta != 0 {
                        return Err("Geometriepuffer während Kamerafahrt neu geladen".into());
                    }
                    if times.len() < 2
                        || (self.cpu() && (gpu != 0 || cpu != times.len() as u64))
                        || (!self.cpu() && (cpu != 0 || gpu != times.len() as u64))
                    {
                        return Err(format!(
                            "Bildfolge nicht belegbar. GPU {gpu}, CPU {cpu}, Zeitstempel {}",
                            times.len()
                        ));
                    }
                    self.stage = Stage::Moving;
                    c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn p95_uses_nearest_rank_on_intervals_only() {
        let v: Vec<_> = (1..=20).rev().map(|n| n as f64).collect();
        assert_eq!(percentile(&v, 0.95), Some(19.));
        assert_eq!(percentile(&[], 0.95), None);
        let start = Instant::now();
        let times = [2, 10, 14, 30].map(|t| start + Duration::from_millis(t));
        let result = timing(&times, start, 0.04);
        assert_eq!(result["kamera_p95_ms"], 16.);
        assert_eq!(result["bilder_pro_s"], 100.);
    }
}
