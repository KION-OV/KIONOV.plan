//! GPU-08. Die Vorschau ist drehbar, aber bis zur Prüfung aller Quelldaten
//! gesperrt für Maße, Auswahl und jede fachliche Bearbeitung.
use super::{
    gpu::{self, cache::Ready},
    Camera, Scene,
};
use crate::{
    app::{self, Plan},
    detail::Book,
    kern::Doc,
    modellkern::{self, Loaded, Revision},
};
use eframe::egui::{self, vec2, Align, Context, Layout, Rect, RichText, Sense, TopBottomPanel};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::{Duration, Instant};
pub(crate) mod probe;
#[cfg(test)]
mod tests;
type Result<T> = std::result::Result<T, String>;
const THRESHOLD: u64 = 3 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::raum) struct View {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: [f32; 2],
    pub(in crate::raum) gap: f32,
    cap: bool,
    single: bool,
    level: usize,
}
impl Default for View {
    fn default() -> Self {
        Self {
            yaw: -0.65,
            pitch: 0.69,
            zoom: 1.,
            pan: [0.; 2],
            gap: 0.,
            cap: false,
            single: false,
            level: 0,
        }
    }
}
impl View {
    fn take(p: &Plan) -> Self {
        let mut v = Self::default();
        if let Some(h) = &p.book.house {
            v.level = h.active
        }
        if p.perspective {
            let (zoom, pan) = p
                .view
                .renderer
                .saved_frame()
                .filter(|_| p.view.target.is_some())
                .unwrap_or((p.view.zoom, p.view.pan));
            v.zoom = zoom;
            v.pan = pan;
            v.gap = p.bau.gap;
            v.cap = p.bau.cap;
            v.single = p.view.single;
            v.yaw = p.view.yaw.rem_euclid(std::f32::consts::TAU);
            v.pitch = p.view.pitch;
        }
        if v.valid() {
            v
        } else {
            Self::default()
        }
    }
    fn scope(&self, other: &Self) -> bool {
        self.single == other.single
            && self.level == other.level
            && self.gap == other.gap
            && self.cap == other.cap
    }
    pub(in crate::raum) fn valid(&self) -> bool {
        self.yaw.abs() <= 32.
            && (0.035..=1.58).contains(&self.pitch)
            && (0.01..=2048.).contains(&self.zoom)
            && self.pan.iter().all(|n| n.abs() <= 10000.)
            && (0.0..=50.).contains(&self.gap)
            && self.level < crate::gebaeude::MAX_LEVELS
    }
    fn install(self, p: &mut Plan) {
        if let Some(h) = p.book.house.as_mut() {
            h.switch(&mut p.doc, self.level);
            p.height = p.current_height()
        }
        p.perspective = true;
        p.view.target = None;
        p.view.yaw = self.yaw;
        p.view.pitch = self.pitch;
        p.view.zoom = self.zoom;
        p.view.pan = self.pan;
        p.view.single = self.single;
        p.bau.gap = self.gap;
        p.bau.cap = self.cap;
    }
}
/// Die Ableitung wird außerhalb des Projektordners unter den lokalen
/// Arbeitsständen gespeichert. Eine Datei pro Pfad, keine Projektdaten in
/// Dateinamen oder im Anwendungsprotokoll.
#[derive(Clone)]
struct Address {
    file: PathBuf,
    pose: PathBuf,
}
impl Address {
    fn new(root: &Path, path: &Path) -> Option<Self> {
        let id = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&path.canonicalize().ok()?).ok()?)
        );
        let folder = root.join("3D");
        Some(Self {
            file: folder.join(format!("{id}.kview")),
            pose: folder.join(format!("{id}.blick")),
        })
    }
    fn ensure(&self) -> Result<()> {
        let folder = self.file.parent().ok_or("Kein Darstellungsordner.")?;
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let meta = folder.symlink_metadata().map_err(|e| e.to_string())?;
        if !meta.is_dir() || meta.is_symlink() {
            return Err("Darstellungsordner ist ein Verweis.".into());
        }
        Ok(())
    }
    fn load(&self, r: &Revision) -> Option<Ready> {
        let mut result = Ready::decode(&regular(&self.file, gpu::cache::PACKED)?, r)?;
        if let Some(v) = self.pose(r).filter(|v| result.view.scope(v)) {
            result.view = v
        }
        Some(result)
    }
    fn pose(&self, r: &Revision) -> Option<View> {
        let data = regular(&self.pose, 4096)?;
        let (body, hash) = data.split_at_checked(data.len().checked_sub(32)?)?;
        if Sha256::digest(body)[..] != *hash {
            return None;
        }
        let (revision, v): (Revision, View) = serde_json::from_slice(body).ok()?;
        (v.valid() && revision == *r).then_some(v)
    }
    fn update(&self, r: &Revision, v: View) -> Result<()> {
        self.ensure()?;
        let mut data = serde_json::to_vec(&(r, v)).map_err(|e| e.to_string())?;
        let digest = Sha256::digest(&data);
        data.extend_from_slice(&digest);
        crate::dateien::publish(&self.pose, &data, |_| Ok(()))
    }
}
fn regular(p: &Path, max: usize) -> Option<Vec<u8>> {
    if p.parent()?.symlink_metadata().ok()?.is_symlink() {
        return None;
    }
    let m = p.symlink_metadata().ok()?;
    if m.is_symlink() || !m.is_file() || m.len() > max as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(m.len() as usize).ok()?;
    std::fs::File::open(p)
        .ok()?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() == m.len() as usize).then_some(bytes)
}
fn make(doc: &Doc, book: &Book, v: View) -> Option<Ready> {
    let house = book.house.as_ref()?;
    let sc = super::storey_scene(
        doc,
        house,
        None,
        v.gap,
        v.cap,
        book,
        v.single,
        super::erstbild::basic,
    );
    Ready::make(&sc, v)
}
struct Write {
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<usize>>,
}
impl Drop for Write {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
#[derive(Default)]
pub(crate) struct Composer {
    write: Option<Write>,
    last: Option<View>,
    waiting: Option<(View, Instant)>,
    pub(crate) bytes: Option<usize>,
    pub(crate) warning: Option<String>,
}
impl Composer {
    pub(crate) fn producing(&self) -> bool {
        self.write.is_some()
    }
    pub(crate) fn reset(&mut self) {
        *self = Default::default()
    }
    pub(crate) fn queue(&mut self, p: &Plan, root: &Path, path: &Path, rev: &Revision) {
        if !large(path) || p.book.house.is_none() {
            return;
        }
        let Some(address) = Address::new(root, path) else {
            return;
        };
        let revision = rev.clone();
        let doc = p.doc.clone();
        let book = Book {
            house: p.book.house.clone(),
            identity: p.book.identity.for_levels(),
            volumes: p.book.volumes.clone(),
            site: p.book.site.clone(),
            // BIM-11: Ohne die Bereiche wäre die Platte am Luftraum geschlossen.
            teilebenen: p.book.teilebenen.clone(),
            ..Default::default()
        };
        let v = View::take(p);
        self.last = Some(v);
        self.waiting = None;
        self.warning = None;
        self.bytes = None;
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.write = Some(Write {
            stop: stop.clone(),
            rx,
        });
        if std::thread::Builder::new().name("CAD-Ansicht speichern".into()).spawn(move||{
            let result=(||->Result<usize>{
                if stop.load(Ordering::Relaxed){return Ok(0)}
                let Some(scene)=make(&doc,&book,v)else{return Err("Die Darstellungsdaten überschreiten die Vorschaugrenze.".into())};
                if stop.load(Ordering::Relaxed){return Ok(0)}
                let data=scene.encode(&revision).ok_or("Die Vorlage ist zu groß für den schnellen Einstieg.")?;
                if stop.load(Ordering::Relaxed){return Ok(0)}
                address.ensure()?;
                crate::dateien::publish(&address.file,&data,|_|Ok(()))?;
                if !stop.load(Ordering::Relaxed){address.update(&revision,v)?}
                Ok(data.len())
            })();
            let _=tx.send(result);
        }).is_err(){self.warning=Some("Lokaler Auftrag konnte nicht gestartet werden.".into());self.write=None}
    }
    pub(crate) fn poll(
        &mut self,
        c: &Context,
        p: &Plan,
        root: &Path,
        path: &Path,
        revision: &Revision,
    ) {
        if let Some(job) = &self.write {
            match job.rx.try_recv() {
                Ok(Ok(bytes)) => self.bytes = Some(bytes),
                Ok(Err(err)) => self.warning = Some(err),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.warning = Some("Vorschau unterbrochen.".into())
                }
                Err(mpsc::TryRecvError::Empty) => {
                    c.request_repaint_after(Duration::from_millis(170));
                    return;
                }
            }
            self.write = None;
        }
        let Some(previous) = self.last else { return };
        if !p.perspective || self.warning.is_some() {
            return;
        }
        let v = View::take(p);
        if v == previous {
            self.waiting = None;
            return;
        }
        if self.waiting.is_none_or(|(a, _)| a != v) {
            self.waiting = Some((v, Instant::now()));
        }
        let Some((_, since)) = self.waiting else {
            return;
        };
        if since.elapsed() < Duration::from_millis(600) {
            c.request_repaint_after(Duration::from_millis(610));
            return;
        }
        self.waiting = None;
        if p.dirty() {
            return;
        }
        if !previous.scope(&v) {
            self.queue(p, root, path, revision);
            return;
        }
        let Some(address) = Address::new(root, path) else {
            return;
        };
        self.last = Some(v);
        let rev = revision.clone();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.write = Some(Write {
            stop: stop.clone(),
            rx,
        });
        let keep = self.bytes.unwrap_or_default();
        let _ = std::thread::Builder::new()
            .name("CAD-Blickrichtung".into())
            .spawn(move || {
                if !stop.load(Ordering::Relaxed) {
                    let _ = tx.send(address.update(&rev, v).map(|_| keep));
                }
            });
    }
}
pub(crate) fn large(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("kplan"))
        && path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() >= THRESHOLD)
}
struct Start {
    revision: Revision,
    count: usize,
    view: Option<Ready>,
    from_disk: bool,
    read_ms: f64,
}
struct Draw {
    frame: Scene,
    model: Arc<gpu::Model>,
    view: View,
    stats: Arc<gpu::Stats>,
}
impl Draw {
    fn connect(ready: Ready, c: &Context) -> Option<Self> {
        let view = ready.view;
        let (frame, model) = ready.into_gpu(gpu::config(c)?)?;
        Some(Self {
            view,
            frame,
            model,
            stats: Default::default(),
        })
    }
    fn paint(&mut self, ui: &mut egui::Ui, sequence: u64) {
        let size = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let v = &mut self.view;
        if response.double_clicked() {
            v.zoom = 1.;
            v.pan = [0.; 2];
        }
        if response.dragged() {
            let d = response.drag_delta();
            if response.dragged_by(egui::PointerButton::Secondary)
                || response.dragged_by(egui::PointerButton::Middle)
                || ui.input(|s| s.modifiers.shift)
            {
                v.pan[0] = (v.pan[0] + d.x / rect.width()).clamp(-1000., 1000.);
                v.pan[1] = (v.pan[1] + d.y / rect.height()).clamp(-1000., 1000.);
            } else {
                v.yaw = (v.yaw + d.x * 0.009).rem_euclid(std::f32::consts::TAU);
                v.pitch = (v.pitch + d.y * 0.009).clamp(0.06, 1.56)
            }
        }
        if response.hovered() {
            let scroll = ui.input(|s| s.smooth_scroll_delta.y);
            let f = ui.input(|s| s.zoom_delta());
            if scroll != 0. || f != 1. {
                let zoom = (v.zoom * (scroll * 0.0035).exp() * f).clamp(0.15, 1024.);
                let q = response.hover_pos().unwrap_or(rect.center());
                let d = (q - rect.center()) / rect.size();
                for (i, p) in [d.x, d.y].into_iter().enumerate() {
                    v.pan[i] = (p + (v.pan[i] - p) * zoom / v.zoom).clamp(-1000., 1000.)
                }
                v.zoom = zoom;
            }
        }
        let [w, h] = [
            (size.x * 1.25).clamp(1., 2800.) as usize,
            (size.y * 1.25).clamp(1., 2200.) as usize,
        ];
        let mut cam = Camera::new(&self.frame, v.yaw, v.pitch, w, h);
        cam.adjust(w, h, v.zoom, v.pan);
        let painter = ui.painter_at(rect);
        painter.add(self.model.callback(
            rect,
            &cam,
            [w, h],
            self.stats.clone(),
            sequence,
            true,
            Default::default(),
        ));
        let y = rect.top() + 14.;
        let label = Rect::from_min_size(egui::pos2(rect.left() + 16., y), vec2(180., 30.));
        painter.rect_filled(label, 5, app::NAVY);
        painter.text(
            label.center(),
            egui::Align2::CENTER_CENTER,
            "Vorschau · nur Ansicht",
            app::sem(13.),
            app::WHITE,
        );
    }
}
enum Message {
    Start(Start),
    Finish(Box<Result<Loaded>>),
}
#[derive(Default, Serialize, Clone, Debug)]
pub(crate) struct Timing {
    pub(crate) disk: bool,
    pub(crate) revision: u64,
    pub(crate) objects: usize,
    pub(crate) decode_ms: f64,
    pub(crate) first_ms: Option<f64>,
    pub(crate) rotated_ms: Option<f64>,
    pub(crate) checked_ms: Option<f64>,
    pub(crate) preview_frames: u64,
    pub(crate) yaw_start: Option<f32>,
    pub(crate) yaw_rotated: Option<f32>,
}
pub(crate) struct Open {
    pub(crate) path: PathBuf,
    pub(crate) keep: bool,
    started: Instant,
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<Message>,
    draw: Option<Draw>,
    startup: Option<View>,
    first: Option<Revision>,
    pub(crate) timing: Timing,
    /// Die gespeicherte Ansicht stammt aus einem älteren Schema.
    pub(crate) renew: bool,
    sequence: u64,
    rotate_at: Option<u64>,
    done: Option<Box<Result<Loaded>>>,
    pub(crate) cancel: bool,
}
impl Drop for Open {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Open {
    pub(crate) fn begin(root: &Path, path: &Path, keep: bool, gpu: bool) -> Result<Self> {
        let started = Instant::now();
        let (tx, rx) = mpsc::channel();
        let file = path.to_owned();
        let address = Address::new(root, &file);
        let stop = Arc::new(AtomicBool::new(false));
        let interrupt = stop.clone();
        std::thread::Builder::new()
            .name("CAD-Projekt öffnen".into())
            .spawn(move || {
                let result = modellkern::load_open(&file, &interrupt, |db, r, count| {
                    if interrupt.load(Ordering::Relaxed) {
                        return;
                    }
                    let mut from_disk = false;
                    let view = if !gpu {
                        None
                    } else if let Some(q) = address.as_ref().and_then(|a| a.load(r)) {
                        from_disk = true;
                        Some(q)
                    } else {
                        modellkern::initial_floors(db, &interrupt).and_then(|(d, b)| {
                            let level = b.house.as_ref()?.active;
                            make(
                                &d,
                                &b,
                                View {
                                    level,
                                    ..Default::default()
                                },
                            )
                        })
                    };
                    if interrupt.load(Ordering::Relaxed) {
                        return;
                    }
                    let first = Start {
                        revision: r.clone(),
                        count,
                        from_disk,
                        view,
                        read_ms: started.elapsed().as_secs_f64() * 1000.,
                    };
                    let _ = tx.send(Message::Start(first));
                });
                let _ = tx.send(Message::Finish(Box::new(result)));
            })
            .map_err(|e| format!("Das Projekt konnte nicht im Hintergrund geöffnet werden. {e}"))?;
        Ok(Self {
            path: path.to_owned(),
            keep,
            started,
            stop,
            rx,
            draw: None,
            startup: None,
            first: None,
            sequence: 0,
            rotate_at: None,
            timing: Default::default(),
            renew: false,
            done: None,
            cancel: false,
        })
    }
    fn ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.
    }
    fn incoming(&mut self, c: &Context) {
        if self.done.is_some() {
            return;
        }
        loop {
            match self.rx.try_recv() {
                Ok(Message::Start(v)) => {
                    self.timing.disk = v.from_disk;
                    self.timing.revision = v.revision.number;
                    self.timing.objects = v.count;
                    self.timing.decode_ms = v.read_ms;
                    self.renew = v.view.as_ref().is_some_and(|r| r.outdated);
                    self.first = Some(v.revision);
                    self.draw = v.view.and_then(|m| Draw::connect(m, c));
                    self.startup = self.draw.as_ref().map(|d| d.view);
                    self.timing.yaw_start = self.startup.map(|s| s.yaw);
                }
                Ok(Message::Finish(result)) => {
                    self.timing.checked_ms = Some(self.ms());
                    self.done = Some(result);
                    return;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.done = Some(Box::new(Err("Öffnen wurde unterbrochen.".into())));
                    return;
                }
            }
        }
    }
    pub(crate) fn poll(&mut self, c: &Context, p: &Plan) -> Option<Result<Loaded>> {
        self.incoming(c);
        self.sequence += 1;
        if let Some(d) = &self.draw {
            self.timing.preview_frames = d.stats.frames.load(Ordering::Acquire);
            let frame = d.stats.painted.load(Ordering::Acquire);
            if frame > 0 && self.timing.first_ms.is_none() {
                self.timing.first_ms = Some(self.ms())
            }
            if self.rotate_at.is_some_and(|seq| frame >= seq) && self.timing.rotated_ms.is_none() {
                self.timing.rotated_ms = Some(self.ms());
                self.timing.yaw_rotated = Some(d.view.yaw);
            }
        }
        if let Some(done) = self.done.take() {
            match *done {
                Err(e) => return Some(Err(e)),
                Ok(v) => {
                    if self.first.as_ref() != Some(&v.2) {
                        return Some(Err("Der Projektstand hat sich beim Öffnen geändert.".into()));
                    }
                    return Some(Ok(v));
                }
            }
        }
        let mut leave = c.input(|i| i.key_pressed(egui::Key::Escape));
        if c.input(|i| i.viewport().close_requested()) {
            c.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            leave = true;
        }
        let width = c.screen_rect().width();
        TopBottomPanel::top("Projekt wird geprüft")
            .exact_height(60.)
            .frame(
                egui::Frame::new()
                    .fill(app::WHITE)
                    .inner_margin(egui::Margin::symmetric(16, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    if p.workspace
                        .brand(ui, width < 1040.)
                        .on_hover_text("Öffnen abbrechen")
                        .clicked()
                    {
                        leave = true;
                    }
                    ui.add_space(16.);
                    let w = (ui.available_width() - 268.).max(100.);
                    ui.add_sized(
                        vec2(w, 36.),
                        egui::Label::new(app::bold(
                            self.path.file_stem().unwrap_or_default().to_string_lossy(),
                            16.,
                        ))
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if crate::detail_ui::button(ui, 111., "Abbrechen", false).clicked() {
                            leave = true
                        }
                        if let Some(d) = self.draw.as_mut() {
                            if crate::detail_ui::button(ui, 107., "Übersicht", false).clicked() {
                                d.view.zoom = 1.;
                                d.view.pan = [0.; 2];
                                d.view.yaw = -0.65;
                                d.view.pitch = 0.69;
                            }
                        }
                    });
                });
            });
        TopBottomPanel::bottom("Modellprüfung").exact_height(38.).frame(egui::Frame::new().fill(app::WHITE).inner_margin(egui::Margin::symmetric(16,0))).show(c,|ui|{
            ui.horizontal_centered(|ui|{
                ui.spinner();
                if self.first.is_some(){
                    ui.label(app::bold(format!("Revision {}   ·   {} Objekte werden geprüft",self.timing.revision,self.timing.objects),13.).color(app::INK));
                }else{ui.label(app::bold("Projektstand ermitteln …",13.));}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if self.draw.is_some(){
                        ui.label(app::txt(if width>=976.{"Ziehen   Drehen      ·      Umschalt + Ziehen   Verschieben      ·      Rad   Zoom"}else{"Ziehen   Drehen     ·     Rad   Zoom"}));
                    }
                });
            });
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(app::PAPER))
            .show(c, |ui| {
                if let Some(d) = &mut self.draw {
                    if probe::enabled()
                        && self.timing.first_ms.is_some()
                        && self.rotate_at.is_none()
                    {
                        d.view.yaw += 0.19;
                        self.rotate_at = Some(self.sequence);
                    }
                    if probe::enabled() && self.timing.rotated_ms.is_some() {
                        d.view.yaw = (d.view.yaw + 0.0015) % std::f32::consts::TAU
                    }
                    d.paint(ui, self.sequence);
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Geometrie und Projektstand werden geprüft …")
                                .color(app::SUB)
                                .size(15.),
                        )
                    });
                }
            });
        self.cancel = leave;
        c.request_repaint_after(Duration::from_millis(
            if self.draw.is_some() && self.timing.first_ms.is_some() && !probe::enabled() {
                65
            } else {
                8
            },
        ));
        None
    }
    pub(crate) fn install(&mut self, p: &mut Plan, c: &Context) {
        if let Some(d) = self.draw.take() {
            d.view.install(p);
            let mut viewport = std::mem::take(&mut p.view.renderer);
            viewport.from_cache(c, p, d.frame, d.model);
            p.view.renderer = viewport;
        } else if p.book.house.is_some() {
            p.perspective = true
        }
    }
    pub(crate) fn restore_pose(&self, draft: &mut Composer, p: &Plan) {
        draft.last = self.startup.or_else(|| Some(View::take(p)));
    }
}
