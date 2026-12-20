//! Nicht blockierende Bildaufträge. Die Vorschau behält den letzten Stand,
//! bis genau der neueste Kamerastand fertig und noch gültig ist.
use super::*;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc, Mutex,
};
pub(super) struct Job<T> {
    pub start: Instant,
    pub stop: Arc<AtomicBool>,
    progress: Arc<AtomicU32>,
    rx: mpsc::Receiver<R<T>>,
}
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
impl<T: Send + 'static> Job<T> {
    pub fn spawn(
        ctx: &Context,
        f: impl FnOnce(&AtomicBool, &AtomicU32) -> R<T> + Send + 'static,
    ) -> R<Self> {
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU32::new(0));
        let quit = stop.clone();
        let p = progress.clone();
        let mark = Instant::now();
        std::thread::Builder::new()
            .name("KIONOV · Bild".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&quit, &p)))
                    .unwrap_or_else(|_| {
                        Err(
                            "Bildauftrag unterbrochen. CPU-Vorschau wählen und erneut versuchen."
                                .into(),
                        )
                    });
                let _ = tx.send(r);
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            start: mark,
            stop,
            progress,
            rx,
        })
    }
    pub fn amount(&self) -> u32 {
        self.progress.load(Ordering::Relaxed)
    }
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Release)
    }
    pub fn take(&self, ctx: &Context) -> Option<R<T>> {
        match self.rx.try_recv() {
            Ok(v) => Some(v),
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err("Bildauftrag unerwartet beendet.".into()))
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(96));
                None
            }
        }
    }
}
pub(super) fn poll<T: Send + 'static>(work: &mut Option<Job<T>>, ctx: &Context) -> Option<R<T>> {
    let res = work.as_ref()?.take(ctx)?;
    *work = None;
    Some(res)
}
pub(super) struct Scene {
    pub m: Model,
    pub tree: Tree,
    pub hash: String,
    pub gpu: Mutex<Option<gpu::Gpu>>,
    pub adapter: Option<gpu::Device>,
}
impl Scene {
    pub fn new(
        source: &Source,
        scope: Scope,
        adapter: Option<gpu::Device>,
        stop: &AtomicBool,
    ) -> R<Self> {
        let m = source.geometry(scope, stop)?;
        let hash = m.hash();
        let tree = Tree::build(&m, stop)?;
        Ok(Self {
            m,
            tree,
            hash,
            gpu: Mutex::new(None),
            adapter,
        })
    }
    pub fn draw(
        &self,
        shot: &Shot,
        hardware: bool,
        stop: &AtomicBool,
        rows: &AtomicU32,
    ) -> R<(Raster, Route)> {
        shot.recipe.paint.surfaces.verify(&self.tree)?;
        if let (true, Some(d)) = (hardware, &self.adapter) {
            let mut slot = self
                .gpu
                .lock()
                .map_err(|_| "GPU-Auftrag fehlgeschlagen. CPU wählen.")?;
            if slot.is_none() {
                *slot = Some(gpu::Gpu::from(d.clone(), &self.tree)?)
            }
            bildkern::active(stop)?;
            let im = slot.as_ref().unwrap().render(shot, stop, rows)?;
            Ok((im, Route::Gpu))
        } else {
            Ok((shot.render(&self.tree, 3, stop, rows)?, Route::Cpu))
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Key {
    pub recipe: Recipe,
    pub long: u32,
    pub q: Quality,
    pub hardware: bool,
}
pub(super) struct Buffer {
    pub key: Key,
    pub texture: egui::TextureHandle,
    pub ms: f32,
    pub route: Route,
}
fn texture(c: &Context, r: Raster) -> egui::TextureHandle {
    c.load_texture(
        "Architekturbild",
        egui::ColorImage::from_rgba_unmultiplied([r.w as _, r.h as _], &r.rgba),
        egui::TextureOptions::LINEAR,
    )
}
#[derive(Default)]
pub(super) struct Preview {
    pub latest: Option<Buffer>,
    pub pinned: Option<Buffer>,
    ticket: Option<(Key, Job<(Raster, Route)>)>,
    pub waiting: bool,
    pub fail: Option<(Key, String)>,
    pub paused: bool,
}
impl Preview {
    pub fn status(&self, k: &Recipe) -> bool {
        !self.waiting
            && self.fail.is_none()
            && self
                .latest
                .as_ref()
                .is_some_and(|b| &b.key.recipe == k && b.key.q != Quality::Motion)
    }
    pub fn halt(&mut self) {
        if let Some((_, j)) = &self.ticket {
            j.cancel()
        }
        self.paused = true;
        self.waiting = false
    }
    pub fn update(&mut self, c: &Context, scene: &Arc<Scene>, request: Key) {
        if let Some((k, job)) = &self.ticket {
            if k.recipe != request.recipe && k.q != Quality::Motion
                || k.hardware != request.hardware
                || self.paused
            {
                job.cancel()
            }
            if let Some(r) = job.take(c) {
                if !job.stop.load(Ordering::Acquire) {
                    match r {
                        Ok((pixels, route)) => {
                            let ms = job.start.elapsed().as_secs_f32() * 1000.;
                            self.latest = Some(Buffer {
                                key: *k,
                                texture: texture(c, pixels),
                                ms,
                                route,
                            });
                            self.fail = None;
                        }
                        Err(e) => self.fail = Some((*k, e)),
                    }
                }
                self.ticket = None;
            }
        }
        let done = self.latest.as_ref().is_some_and(|b| b.key == request);
        self.waiting =
            !self.paused && !done && self.fail.as_ref().is_none_or(|(k, _)| *k != request);
        if self.ticket.is_none() && self.waiting {
            let s = scene.clone();
            match Job::spawn(c, move |stop, p| {
                let shot = Shot::new(&s.m, request.recipe, request.long, request.q)?;
                s.draw(&shot, request.hardware, stop, p)
            }) {
                Ok(job) => self.ticket = Some((request, job)),
                Err(e) => {
                    self.fail = Some((request, e));
                    self.waiting = false;
                }
            }
        }
    }
}
pub(super) struct Rendered {
    pub key: Key,
    pub image: Arc<Image>,
    pub saved: Option<PathBuf>,
    pub texture: egui::TextureHandle,
    pub ms: f32,
}
pub(super) enum ResultFile {
    Image(Box<Image>, Key),
    Path(PathBuf, bool),
}
pub(super) struct Output {
    pub job: Job<ResultFile>,
    pub total: u32,
    pub label: &'static str,
}
impl Session {
    pub fn ready(&self) -> R<Arc<Scene>> {
        self.scene
            .as_ref()
            .cloned()
            .ok_or("Das Modell wird vorbereitet.".into())
    }
    pub fn start_final(&mut self, c: &Context, dir: Option<PathBuf>) -> R<()> {
        if self.output.is_some() {
            return Err("Der vorige Auftrag läuft.".into());
        }
        if self.stale || self.voice {
            return Err("Der aktuelle Bildstand muss vorliegen.".into());
        }
        if dir.is_none() && self.final_view.as_ref().is_some_and(|v| v.saved.is_none()) {
            return Err("Das vorige Bild zuerst speichern oder verwerfen.".into());
        }
        if self.offer.is_some() || self.order.is_some() || self.remote.open() {
            return Err("Bitte zuerst die Bildänderungen entscheiden.".into());
        }
        let scene = self.ready()?;
        let key = self.output_key();
        let q = key.q;
        let s = Shot::new(&scene.m, key.recipe, key.long, q)?;
        let opt = bildkern::cycles::Options {
            samples: self.samples,
            clean: self.engine == Route::Neural,
            threads: 4,
        };
        let route = self.engine;
        let blend = dir.is_some();
        let base = if let Some(path) = dir {
            path
        } else if route.path_tracing() {
            local_cache()?
        } else {
            PathBuf::new()
        };
        let total = if blend || route.path_tracing() {
            100
        } else {
            s.params.output[1]
        };
        let label = if blend {
            "Blender-Szene"
        } else {
            route.label()
        };
        let job = Job::spawn(c, move |stop, progress| {
            if blend {
                let p = bildkern::cycles::studio(&base, &scene.m, &s, opt, stop, progress)?;
                return Ok(ResultFile::Path(p, false));
            }
            let image = match route {
                Route::Neural | Route::Cycles => {
                    bildkern::cycles::render(&base, &scene.m, &s, q, opt, stop, progress)?
                }
                _ => {
                    let (r, backend) = scene.draw(&s, key.hardware, stop, progress)?;
                    if route != backend {
                        return Err("Die ausgewählte Grafikkarte ist nicht verfügbar.".into());
                    }
                    bildkern::active(stop)?;
                    Image::from_raster(&scene.m, &s, route, q, r)?
                }
            };
            bildkern::active(stop)?;
            Ok(ResultFile::Image(Box::new(image), key))
        })?;
        self.output = Some(Output { job, total, label });
        self.error.clear();
        self.info.clear();
        Ok(())
    }
    pub fn save(&mut self, c: &Context, parent: PathBuf) -> R<()> {
        if self.output.is_some() {
            return Err("Der vorige Auftrag läuft.".into());
        }
        let image = self
            .final_view
            .as_ref()
            .ok_or("Zuerst ein Bild berechnen.")?
            .image
            .clone();
        let job = Job::spawn(c, move |stop, _| {
            image.save(&parent, stop).map(|p| ResultFile::Path(p, true))
        })?;
        self.output = Some(Output {
            job,
            total: 1,
            label: "Bild und Rezept",
        });
        self.error.clear();
        Ok(())
    }
    pub fn finish(&mut self, c: &Context) {
        let Some(t) = &self.output else { return };
        let Some(res) = t.job.take(c) else { return };
        let ms = t.job.start.elapsed().as_secs_f32() * 1000.;
        let quit = t.job.stop.load(Ordering::Acquire);
        self.output = None;
        match res {
            Ok(ResultFile::Path(p, save)) => {
                if save {
                    if let Some(r) = self.final_view.as_mut() {
                        r.saved = Some(p.clone())
                    }
                }
                self.info = if save {
                    "PNG und Bildrezept gespeichert."
                } else {
                    "Blender-Szene gespeichert."
                }
                .into();
                self.exported = Some(p);
            }
            Err(_) | Ok(_) if quit => self.info = "Auftrag abgebrochen.".into(),
            Err(e) => self.error = e,
            Ok(ResultFile::Image(i, key)) => {
                let texture = texture(c, i.raster.clone());
                self.final_view = Some(Rendered {
                    key,
                    image: Arc::from(i),
                    ms,
                    texture,
                    saved: None,
                });
                self.compare = Compare::After;
                self.final_mode = true;
                self.info =
                    "Renderbild prüfen und bei Bedarf als PNG mit Bildrezept sichern.".into();
            }
        }
    }
}
fn local_cache() -> R<PathBuf> {
    let d = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("Lokal").join("Bildcache")))
        .ok_or("Lokaler Arbeitsordner fehlt.")?;
    std::fs::create_dir_all(&d).map_err(|e| format!("Lokalen Bildcache anlegen · {e}"))?;
    Ok(d)
}
