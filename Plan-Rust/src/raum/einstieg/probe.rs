//! Windows- und Linux-Prüflauf über denselben Öffnungsauftrag wie in der App.
use super::*;
use eframe::{
    egui::{ColorImage, Event, Id, ViewportCommand},
    CreationContext,
};
use serde_json::{json, Value};
use std::{
    fs,
    sync::{Mutex, OnceLock},
};

fn big() -> Option<bool> {
    static RUN: OnceLock<Option<bool>> = OnceLock::new();
    *RUN.get_or_init(|| {
        std::env::args_os().skip(1).find_map(|s| match s.to_str()? {
            "--start-xxl" => Some(false),
            "--start-komplex" => Some(true),
            _ => None,
        })
    })
}
pub(crate) fn enabled() -> bool {
    big().is_some()
}
fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/GPU-08")
}
fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("Test/KER-09")
        .join(if big() == Some(true) {
            "Komplex-0.9.6"
        } else {
            "Speicher-0.9.6"
        })
        .join("Bueropark.kplan")
}
fn fail(message: &str) -> ! {
    let _ = fs::write(base().join("Fehler.txt"), message);
    eprintln!("{message}");
    std::process::exit(2)
}
struct Case {
    dir: PathBuf,
    records: Vec<Value>,
    device: Value,
    started: Instant,
    at: Option<Instant>,
    holding: usize,
    asked: Option<String>,
    sample: bool,
    final_view: bool,
    prepared: Option<f64>,
    previous: Option<f32>,
    first_live: Option<f64>,
}
type Shared = Arc<Mutex<Case>>;
fn id() -> Id {
    Id::new("KPLAN-Zeiten")
}
pub(crate) fn setup(p: &mut Plan, cc: &CreationContext<'_>) {
    let Some(w) = &cc.wgpu_render_state else {
        fail("Kein WGPU-Adapter vorhanden.")
    };
    let adapter = w.adapter.get_info();
    let device = json!({"name":adapter.name,"treiber":adapter.driver_info,"backend":format!("{:?}",adapter.backend),"typ":format!("{:?}",adapter.device_type)});
    let key = format!(
        "{}-{}",
        env!("CARGO_PKG_VERSION"),
        if big().unwrap() { "Komplex" } else { "XXL" }
    );
    let dir = (0..1000)
        .map(|i| {
            if i == 0 {
                base().join(&key)
            } else {
                base().join(format!("{key}-{i:02}"))
            }
        })
        .find(|p| !p.exists())
        .unwrap_or_else(|| fail("Prüfordner belegt."));
    if let Err(e) = fs::create_dir_all(&dir) {
        fail(&e.to_string())
    }
    if !file().is_file() {
        fail("Referenzdatei im lokalen Prüfarchiv fehlt.")
    }
    p.enable_files(dir.join("Arbeitsstaende"));
    p.open_entry();
    let scale = cc.egui_ctx.native_pixels_per_point().unwrap_or(1.);
    cc.egui_ctx
        .send_viewport_cmd(ViewportCommand::InnerSize(vec2(1920., 1200.) / scale));
    let case = Case {
        dir,
        records: vec![],
        device,
        started: Instant::now(),
        at: None,
        holding: 0,
        asked: None,
        sample: false,
        final_view: false,
        prepared: None,
        previous: None,
        first_live: None,
    };
    cc.egui_ctx
        .data_mut(|d| d.insert_temp(id(), Arc::new(Mutex::new(case))))
}
pub(crate) fn poll(p: &mut Plan, c: &Context) {
    let shared = c
        .data(|d| d.get_temp::<Shared>(id()))
        .unwrap_or_else(|| fail("Kein Prüfauftrag."));
    let mut run = shared.lock().unwrap();
    if let Err(e) = run.advance(p, c) {
        fail(&e)
    }
}
fn save_shot(path: &Path, image: &ColorImage) -> Result<()> {
    if image.size != [1920, 1200] {
        return Err(format!("Bildgröße {:?} statt 1920 × 1200.", image.size));
    }
    let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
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
    Ok(())
}
impl Case {
    fn ask(&mut self, c: &Context, title: &str) {
        self.asked = Some(format!("{:02}-{title}.png", self.records.len() + 1));
        c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
    }
    fn advance(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        if self.started.elapsed() > Duration::from_secs(680) {
            return Err("Zeitgrenze beim Öffnen.".into());
        }
        if self.records.len() >= 4 {
            return Ok(());
        }
        c.request_repaint();
        if self.asked.is_some() {
            if let Some(image) = c.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let file = self.asked.take().unwrap();
                save_shot(&self.dir.join(file), &image)?;
            } else {
                return Ok(());
            }
        }
        let Some(t) = self.at else {
            // Windows kann erst nach dem ersten Frame die effektive Skalierung liefern.
            let pp = c.pixels_per_point();
            let size = c.screen_rect().size() * pp;
            if size.x.round() != 1920. || size.y.round() != 1200. {
                if self.started.elapsed() > Duration::from_secs(30) {
                    return Err(format!(
                        "Fenstergröße {:.0} × {:.0} statt 1920 × 1200.",
                        size.x, size.y
                    ));
                }
                self.holding = 0;
                c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1920., 1200.) / pp));
                return Ok(());
            }
            self.holding += 1;
            if self.holding < 5 {
                return Ok(());
            }
            if p.dirty() {
                return Err("Unerwartete Modelländerung vor dem Test.".into());
            }
            self.at = Some(Instant::now());
            p.request_path(file());
            if !p.reading_file() {
                return Err("Die Anwendung hat die Projektdatei nicht asynchron geöffnet.".into());
            }
            return Ok(());
        };
        let elapsed = t.elapsed().as_secs_f64() * 1000.;
        let Some(timing) = p.opening_timing() else {
            return Err(format!(
                "Öffnen fehlgeschlagen · {:?}",
                p.notice.as_ref().map(|n| &n.0)
            ));
        };
        if p.reading_file() {
            if timing.rotated_ms.is_some() && !self.sample {
                self.sample = true;
                self.ask(c, "Vorschau")
            }
            return Ok(());
        }
        if self.first_live.is_none() {
            self.first_live = Some(elapsed)
        }
        if timing.first_ms.is_none()
            || timing.rotated_ms.is_none()
            || !self.sample
            || timing.disk != !self.records.is_empty()
        {
            return Err(format!(
                "Darstellung fehlt oder falscher Startpfad · {timing:?}"
            ));
        }
        if timing.objects != if big().unwrap() { 500000 } else { 107904 } {
            return Err(format!("Objektzahl {} stimmt nicht.", timing.objects));
        }
        if let Some(prev) = self.previous {
            if (timing.yaw_start.ok_or("Blickrichtung fehlt.")? - prev)
                .sin()
                .abs()
                > 0.00005
            {
                return Err(format!(
                    "Gespeicherte Ansicht wurde nicht geladen · erwartet {prev}, erhalten {:?}",
                    timing.yaw_start
                ));
            }
        }
        let (writing, _, problem) = p.saved_scene();
        if let Some(e) = problem {
            return Err(e.to_string());
        }
        if !p.view.renderer.settled() || !p.view.renderer.gpu_active() || writing {
            return Ok(());
        }
        if self.prepared.is_none() {
            self.prepared = Some(elapsed)
        }
        if !self.final_view {
            self.ask(c, "Modell");
            self.final_view = true;
            return Ok(());
        }
        // Die Nachlaufzeit für die kleine Kameradatei im normalen GUI-Pfad
        // abwarten. Die gespeicherte Orientierung wird beim nächsten Lauf verglichen.
        if elapsed - self.first_live.unwrap() < 1050. {
            return Ok(());
        }
        let address = Address::new(&self.dir.join("Arbeitsstaende"), &file())
            .ok_or("Darstellungsadresse fehlt.")?;
        let revision = p.files.revision().ok_or("Dateirevision fehlt.")?;
        let q = address
            .pose(revision)
            .ok_or("Gesicherte Kameraposition fehlt.")?;
        if (q.yaw - p.view.yaw).sin().abs() > 0.00005 {
            return Ok(());
        }
        if p.dirty() {
            return Err("Beim Öffnen wurde das Modell verändert.".into());
        }
        self.previous = Some(q.yaw);
        self.records.push(json!({"nummer":self.records.len()+1,"messung":timing,"uebernommen_ms":self.first_live,"details_und_cache_ms":self.prepared,"gespeicherte_richtung":q.yaw,"cache_bytes":address.file.metadata().map_err(|e|e.to_string())?.len(),"projekt_bytes":file().metadata().map_err(|e|e.to_string())?.len(),"revision":revision,"gpu_frames":p.view.renderer.gpu_frames()}));
        let out = json!({"version":env!("CARGO_PKG_VERSION"),"adapter":self.device,"pixel":[1920,1200],"laeufe":self.records});
        fs::write(
            self.dir.join("Messung.json"),
            serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if self.records.len() == 4 {
            p.allow_exit = true;
            c.send_viewport_cmd(ViewportCommand::Close);
        } else {
            p.request_empty();
            p.open_entry();
            self.at = None;
            self.holding = 0;
            self.sample = false;
            self.final_view = false;
            self.first_live = None;
            self.prepared = None;
        }
        Ok(())
    }
}
