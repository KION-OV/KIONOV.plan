//! Lastprobe im selben Panel und mit denselben GPU-Puffern wie bei echten Messungen.
use super::*;
use aufmasskern::kacheln::haus;
use eframe::{
    egui::{ColorImage, Event, Id, ViewportCommand},
    CreationContext,
};
use serde_json::{json, Value};
use std::path::Path;
use std::{
    fs,
    sync::{Mutex, OnceLock},
};

pub(crate) fn enabled() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| std::env::args_os().any(|a| a == "--wolken-test"))
}
fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/GPU-06")
}
fn fail(e: &str) -> ! {
    let _ = fs::write(base().join("Fehler.txt"), e);
    eprintln!("{e}");
    std::process::exit(2)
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
#[derive(Default)]
enum Step {
    #[default]
    Size,
    Open,
    Ready,
    Orbit,
    Zoom,
    Markers,
    Finish,
    Done,
}
type Shared = Arc<Mutex<Case>>;
fn id() -> Id {
    Id::new("KIONOV · Messhaus 100M")
}
struct Case {
    dir: PathBuf,
    device: Value,
    started: Instant,
    warmup: usize,
    seen: u64,
    shot: Option<String>,
    viewer: Viewer,
    stage: Step,
    at: Arc<OnceLock<Instant>>,
    stage_start: Instant,
    first: f64,
    turn: f64,
    zoom: f64,
    measure: f64,
    frames: Vec<f64>,
    sweep: Option<(u64, u64)>,
    pixel: Vec<[f32; 2]>,
}
pub(crate) fn setup(cc: &CreationContext<'_>) {
    let Some(w) = &cc.wgpu_render_state else {
        fail("GPU fehlt.")
    };
    let adapter = w.adapter.get_info();
    let device = json!({"name":adapter.name,"treiber":adapter.driver_info,"backend":format!("{:?}",adapter.backend),"typ":format!("{:?}",adapter.device_type)});
    let v = env!("CARGO_PKG_VERSION");
    let dir = (0..1000)
        .map(|i| {
            if i == 0 {
                base().join(v)
            } else {
                base().join(format!("{v}-{i:02}"))
            }
        })
        .find(|p| !p.exists())
        .unwrap_or_else(|| fail("Prüfordner belegt."));
    if let Err(e) = fs::create_dir_all(&dir) {
        fail(&e.to_string())
    }
    let scale = cc.egui_ctx.native_pixels_per_point().unwrap_or(1.);
    cc.egui_ctx
        .send_viewport_cmd(ViewportCommand::InnerSize(vec2(1920., 1200.) / scale));
    let case = Case {
        dir,
        device,
        started: Instant::now(),
        warmup: 0,
        seen: 0,
        shot: None,
        viewer: Viewer::default(),
        stage: Step::Size,
        at: Arc::default(),
        stage_start: Instant::now(),
        first: 0.,
        turn: 0.,
        zoom: 0.,
        measure: 0.,
        frames: vec![],
        sweep: None,
        pixel: Vec::new(),
    };
    cc.egui_ctx
        .data_mut(|d| d.insert_temp(id(), Arc::new(Mutex::new(case))))
}
pub(crate) fn poll(p: &mut Plan, c: &Context) {
    let shared = c
        .data(|d| d.get_temp::<Shared>(id()))
        .unwrap_or_else(|| fail("Prüfauftrag fehlt."));
    let mut run = shared.lock().unwrap();
    if let Err(e) = run.advance(p, c) {
        fail(&e)
    }
}
fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.
}
fn prepare(pr: &Progress, at: Arc<OnceLock<Instant>>) -> Result<PreparedCloud> {
    let s = haus::source();
    let path = base().join("Wohnblock.kpc");
    let cached = path.exists();
    if !cached {
        pr.start(haus::COUNT);
        let mut last = 0;
        cache::write_to(&path, &s, pr, |w| {
            haus::generate(w, |n| {
                pr.add((n - last) as usize);
                last = n;
                pr.check()
            })
        })?;
    }
    let _ = at.set(Instant::now());
    cache::open(&path, &s, cached)
}
impl Case {
    fn ask(&mut self, c: &Context, title: &str) {
        self.shot = Some(format!("{title}.png"));
        c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
    }
    fn stage(&mut self, next: Step) {
        self.stage_start = Instant::now();
        self.stage = next;
    }
    fn advance(&mut self, p: &mut Plan, c: &Context) -> Result<()> {
        if self.started.elapsed() > Duration::from_secs(700) {
            return Err("Zeitlimit bei der Punktwolke.".into());
        }
        c.request_repaint();
        if self.shot.is_some() {
            if let Some(im) = c.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let file = self.shot.take().unwrap();
                save_shot(&self.dir.join(file), &im)?;
            }
        }
        let pp = c.pixels_per_point();
        if matches!(self.stage, Step::Size) {
            let size = c.screen_rect().size() * pp;
            if size.x.round() != 1920. || size.y.round() != 1200. {
                if ms(self.started) > 35_000. {
                    return Err("Keine passende Fenstergröße.".into());
                }
                self.warmup = 0;
                c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1920., 1200.) / pp));
                return Ok(());
            }
            self.warmup += 1;
            if self.warmup < 6 {
                return Ok(());
            }
            let at = self.at.clone();
            self.viewer.launch(c, move |pr| prepare(pr, at));
            self.stage(Step::Open);
        }
        if matches!(self.stage, Step::Orbit) {
            self.viewer.view.yaw = -0.49 + self.stage_start.elapsed().as_secs_f64() * 0.55;
            self.viewer.view.pitch = 0.36 + 0.12 * (ms(self.stage_start) / 800.).sin();
        }
        egui::CentralPanel::default().show(c, |ui| {
            let w = ui.available_width();
            let h = ui.available_height() - 170.;
            ui.horizontal(|ui| {
                ui.label(crate::app::bold("KIONOV.plan", 20.));
                ui.separator();
                ui.label(crate::app::bold(
                    "Wohnblock · 100 Millionen Messpunkte",
                    16.,
                ));
            });
            ui.separator();
            self.viewer.show(ui, w, h, &Scene::default(), p);
        });
        if self.viewer.bad {
            return Err(self.viewer.note.clone());
        }
        let Some(s) = self.viewer.stream.as_ref() else {
            return Ok(());
        };
        let at = *self.at.get().ok_or("Keine Startzeit.")?;
        let sent = s.stats.frames.load(Ordering::Acquire);
        let draws = s.stats.uploads.load(Ordering::Acquire);
        let stats = s.stats.clone();
        let elapsed = ms(self.stage_start);
        if sent == 0 && ms(at) > 10000. {
            return Err("Kein Messpunkt auf der GPU.".into());
        }
        if self.shot.is_some() {
            return Ok(());
        }
        match self.stage {
            Step::Open if sent > 0 => {
                self.first = ms(at);
                self.seen = sent;
                self.viewer.view.yaw += 0.19;
                self.stage(Step::Ready);
            }
            Step::Ready if sent >= self.seen + 2 => {
                if self.turn == 0. {
                    self.turn = ms(at);
                    self.ask(c, "01-Uebersicht");
                } else {
                    *stats.trace.get_or_init(|| Mutex::new(None)).lock().unwrap() =
                        Some(Vec::with_capacity(1500));
                    self.sweep = Some((draws, draws));
                    self.stage(Step::Orbit)
                }
            }
            Step::Orbit if elapsed > 8000. => {
                self.sweep.as_mut().unwrap().1 = draws;
                let clocks = stats.trace.get().unwrap().lock().unwrap().take().unwrap();
                self.frames = clocks
                    .windows(2)
                    .map(|a| (a[1] - a[0]).as_secs_f64() * 1000.)
                    .collect();
                if self.frames.len() < 12 {
                    return Err("Zu wenige GPU-Bilder.".into());
                }
                self.viewer.view = View {
                    pitch: 0.,
                    yaw: 0.,
                    zoom: 67.,
                    pan: Vec2::ZERO,
                };
                self.stage(Step::Zoom);
            }
            Step::Zoom if elapsed > 160. && s.arrivals > 0 && s.desired.len() == s.blocks.len() => {
                let rect = self.viewer.last_rect.unwrap();
                let cam = Camera::new(self.viewer.view, s.source.bounds, rect);
                let full = s.current(&cam, false);
                let mut hits = vec![];
                let start = Instant::now();
                for q in haus::TEST_ROWS.map(haus::point) {
                    let pos = cam.map(q.xyz);
                    self.pixel.push([pos.x * pp, pos.y * pp]);
                    let hit =
                        dialog::pick(&cam, full.iter().flat_map(|b| b.points.iter()), pos, 3.4)
                            .ok_or("Ziel in der geladenen Punktwolke fehlt.")?;
                    if hit != q {
                        return Err(format!(
                            "Messpunkt #{} statt #{} an {pos:?}",
                            hit.row, q.row
                        ));
                    }
                    hits.push(hit)
                }
                self.measure = ms(start);
                for q in hits {
                    self.viewer.select(Some(q))
                }
                self.zoom = elapsed;
                self.seen = sent;
                self.stage(Step::Markers);
            }
            Step::Zoom if elapsed > 40000. => {
                return Err("Keine vollständigen Punktkacheln geladen.".into())
            }
            Step::Markers if sent >= self.seen + 4 => {
                self.ask(c, "02-Mass");
                self.stage(Step::Finish);
            }
            Step::Finish => {
                let d = Distance {
                    a: self.viewer.a.unwrap(),
                    b: self.viewer.b.unwrap(),
                };
                let active = s.current(
                    &Camera::new(
                        self.viewer.view,
                        s.source.bounds,
                        self.viewer.last_rect.unwrap(),
                    ),
                    false,
                );
                let count = active.iter().map(|b| b.points.len()).sum::<usize>();
                if count > BUDGET + OVERVIEW || d.metres() != 0.5 || d.height() != 0. {
                    return Err("Punktbudget oder Messwert stimmt nicht.".into());
                }
                let mut sorted = self.frames.clone();
                sorted.sort_by(f64::total_cmp);
                let q = |x: f64| sorted[(x * sorted.len() as f64).ceil() as usize - 1];
                let out = json!({
                   "version":env!("CARGO_PKG_VERSION"),"adapter":self.device,"pixel":[1920,1200],"quelldaten":s.source,
                   "datei_byte":s.bytes,"vorbereitet":s.cached,"aufbau_mit_start_ms":(at-self.started).as_secs_f64()*1000.,
                   "kacheln":s.pages.len(),"uebersicht":s.low.points.len(),"erste_ansicht_ms":self.first,"erste_drehung_ms":self.turn,
                   "orbit":{"upload_vor_nach":self.sweep,"bilder":self.frames.len()+1,"median_fps":1000./q(0.5),"p95_ms":q(0.95),"intervalle_ms":self.frames},
                   "detail":{"kacheln":s.blocks.keys().copied().collect::<Vec<_>>(),"punkte":count,"budget":BUDGET+OVERVIEW,"warten_ms":self.zoom,"uploads":draws,"eingereicht":s.stats.submitted.load(Ordering::Relaxed)},
                   "mass":{"punktnummern":[d.a.row,d.b.row],"orte":[d.a.xyz,d.b.xyz],"pixel":self.pixel,"abstand_m":d.metres(),"delta_z_m":d.height(),"auswahl_ms":self.measure}
                });
                fs::write(
                    self.dir.join("Messung.json"),
                    serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                fs::write(
                    self.dir.join("Messpunkte.csv"),
                    dialog::coords(&s.source, d),
                )
                .map_err(|e| e.to_string())?;
                self.stage(Step::Done);
                p.allow_exit = true;
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            _ => {}
        }
        Ok(())
    }
}
