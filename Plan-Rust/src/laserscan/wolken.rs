use super::*;
use aufmasskern::kacheln::{Bounds, Page, Reader, Source, OVERVIEW};
use eframe::egui::{self, vec2, Color32, Context, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use gpu::{Block, Stats};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};
mod bauteile; // AUF-15
mod cache;
mod dialog;
mod flaechen;
mod gpu;
pub(crate) use dialog::Viewer;
pub(crate) mod dauer;
pub(crate) mod probe;
#[cfg(test)]
mod tests;

pub(super) fn corner_sample(scene: &Scene, c: &Context) -> Result<Viewer> {
    let s = scene.base.as_ref().ok_or("Das Beispiel fehlt.")?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("Messraum");
    let ready = cache::prepare(s, &root, &Progress::default(), false)?;
    let study = super::befund::Study::make(
        ready.source.clone(),
        s.points.to_vec(),
        s.points.len() as u64,
        false,
        0.008,
        None,
        &Progress::default(),
    )?;
    let mut view = Viewer::default();
    view.stream = Some(Stream::new(ready, c.clone())?);
    view.surface.set(study);
    view.view.yaw = 0.57;
    view.view.pitch = 0.4;
    Ok(view)
}
pub(super) fn room_sample(scene: &Scene, c: &Context) -> Result<Viewer> {
    let s = scene.base.as_ref().ok_or("Das Beispiel fehlt.")?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("Messraum");
    let ready = cache::prepare(s, &root, &Progress::default(), false)?;
    let mut view = Viewer::default();
    view.stream = Some(Stream::new(ready, c.clone())?);
    view.view.yaw = -0.28;
    view.view.pitch = 0.15;
    for x in [1.2, 2.4] {
        let point = s
            .points
            .iter()
            .copied()
            .find(|p| {
                let v = delta(p.xyz, [x, -0.35, 1.5]);
                dot(v, v) < 1e-10
            })
            .ok_or("Laibung fehlt.")?;
        view.select(Some(point));
    }
    Ok(view)
}
const BUDGET: usize = 393_216;
const PER_FRAME: usize = 6;
const MAX_TILES: usize = 240;

struct PreparedCloud {
    reader: Reader,
    low: Arc<Block>,
    source: Source,
    bytes: u64,
    cached: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct View {
    yaw: f64,
    pitch: f64,
    zoom: f32,
    pan: Vec2,
}
impl Default for View {
    fn default() -> Self {
        Self {
            yaw: -0.49,
            pitch: 0.59,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }
}
#[derive(Clone, Copy, Debug)]
struct Camera {
    right: Xyz,
    up: Xyz,
    eye: Xyz,
    center: Xyz,
    origin: Pos2,
    scale: f64,
    rect: Rect,
    bounds: Bounds,
}
fn dot(a: Xyz, d: Xyz) -> f64 {
    a[0] * d[0] + a[1] * d[1] + a[2] * d[2]
}
fn delta(a: Xyz, b: Xyz) -> Xyz {
    std::array::from_fn(|k| a[k] - b[k])
}
impl Camera {
    fn new(v: View, bounds: Bounds, rect: Rect) -> Self {
        let (s, c) = v.yaw.sin_cos();
        let (h, d) = v.pitch.sin_cos();
        let right = [c, -s, 0.];
        let up = [s * h, c * h, d];
        let eye = [-s * d, -c * d, h];
        let size = bounds.size();
        let extent = |a: Xyz| dot(a.map(f64::abs), size).max(0.001);
        let scale = (rect.width() as f64 / extent(right)).min(rect.height() as f64 / extent(up))
            * 0.88
            * v.zoom as f64;
        Self {
            bounds,
            center: bounds.center(),
            origin: rect.center() + v.pan,
            rect,
            scale,
            right,
            up,
            eye,
        }
    }
    fn map(&self, p: Xyz) -> Pos2 {
        let d = delta(p, self.center);
        self.origin
            + vec2(
                (dot(d, self.right) * self.scale) as f32,
                (-dot(d, self.up) * self.scale) as f32,
            )
    }
    fn rank(&self, b: Bounds) -> Option<f32> {
        let c = b.center();
        let p = self.map(c);
        let span = b.size();
        let v = |a: Xyz| (dot(a.map(f64::abs), span) * self.scale) as f32;
        let size = vec2(v(self.right), v(self.up));
        let on = Rect::from_center_size(p, size)
            .expand(1.)
            .intersect(self.rect);
        if !on.is_positive() {
            return None;
        }
        let center = self.rect.center();
        let near = dot(delta(c, self.center), self.eye) / self.bounds.span().max(0.001);
        // Vorrang für die Mitte des aktuellen Ausschnitts und nahe Oberflächen.
        Some(
            on.distance_sq_to_pos(center).sqrt() + 0.18 * p.distance(center)
                - near as f32 * 0.075 * self.rect.height(),
        )
    }
    fn plan(&self, pages: &[Page], v: View) -> Vec<usize> {
        if self.bounds.span() == 0. || v.zoom < 1.6 {
            return Vec::new();
        }
        let mut order = pages
            .iter()
            .enumerate()
            .filter_map(|(id, p)| Some((self.rank(p.bounds)?, id)))
            .collect::<Vec<_>>();
        let mut n = 0;
        let mut picked = Vec::new();
        // Große Mengen an Treffern nicht vollständig sortieren.
        if order.len() > MAX_TILES {
            order.select_nth_unstable_by(MAX_TILES, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            order.truncate(MAX_TILES);
        }
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, id) in order {
            let cnt = pages[id].count as usize;
            if n + cnt <= BUDGET {
                picked.push(id);
                n += cnt
            }
            if n >= BUDGET {
                break;
            }
        }
        picked
    }
}
#[derive(Clone, Copy, Debug)]
struct Distance {
    a: Point,
    b: Point,
}
impl Distance {
    fn metres(&self) -> f64 {
        let d = delta(self.b.xyz, self.a.xyz);
        dot(d, d).sqrt()
    }
    fn height(&self) -> f64 {
        self.b.xyz[2] - self.a.xyz[2]
    }
    fn flat(&self) -> f64 {
        let [x, y, _] = delta(self.b.xyz, self.a.xyz);
        x.hypot(y)
    }
}

struct Stream {
    low: Arc<Block>,
    pages: Arc<Vec<Page>>,
    source: Source,
    bytes: u64,
    cached: bool,
    blocks: BTreeMap<usize, Arc<Block>>,
    desired: BTreeSet<usize>,
    tx: mpsc::Sender<(u64, Vec<usize>)>,
    rx: mpsc::Receiver<(u64, usize, Result<Arc<Block>>)>,
    version: Arc<AtomicU64>,
    stats: Arc<Stats>,
    arrivals: usize,
    scheduled: Option<(View, Rect)>,
    changed: Instant,
    last: Option<(View, Rect)>,
    error: Option<String>,
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.version.fetch_add(1, Ordering::Relaxed);
    }
}
impl Stream {
    fn new(prepared: PreparedCloud, c: Context) -> Result<Self> {
        let PreparedCloud {
            mut reader,
            source,
            low,
            bytes,
            cached,
        } = prepared;
        let pages = Arc::new(reader.pages().to_vec());
        let bounds = source.bounds;
        let version = Arc::new(AtomicU64::default());
        let token = version.clone();
        let (tx, requests) = mpsc::channel::<(u64, Vec<usize>)>();
        let (data, rx) = mpsc::sync_channel(10);
        std::thread::Builder::new()
            .name("Messpunkte".into())
            .spawn(move || {
                while let Ok((id, next)) = requests.recv() {
                    for k in next {
                        if token.load(Ordering::Acquire) != id {
                            break;
                        }
                        let block = reader.load(k).map(|p| Block::new(p, bounds));
                        let failed = block.is_err();
                        if data.send((id, k, block)).is_err() {
                            return;
                        }
                        c.request_repaint();
                        if failed {
                            break;
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            low,
            source,
            bytes,
            cached,
            pages,
            blocks: BTreeMap::new(),
            desired: BTreeSet::new(),
            tx,
            rx,
            version,
            stats: Arc::default(),
            arrivals: 0,
            scheduled: None,
            changed: Instant::now(),
            last: None,
            error: None,
        })
    }
    fn update(&mut self, cam: &Camera, v: View, c: &Context) -> bool {
        if self.error.is_some() {
            return false;
        }
        let key = (v, cam.rect);
        if self.last != Some(key) {
            self.last = Some(key);
            self.changed = Instant::now();
        }
        let moving = self.changed.elapsed() < Duration::from_millis(115);
        if self.source.points <= OVERVIEW as u64 {
            return moving;
        }
        if moving {
            c.request_repaint_after(Duration::from_millis(124));
        } else if self.scheduled != Some(key) {
            self.scheduled = Some(key);
            let order = cam.plan(&self.pages, v);
            let keep = order.iter().copied().collect::<BTreeSet<_>>();
            if keep != self.desired {
                let id = self.version.fetch_add(1, Ordering::Release) + 1;
                self.blocks.retain(|k, _| keep.contains(k));
                self.desired = keep;
                let need = order
                    .into_iter()
                    .filter(|k| !self.blocks.contains_key(k))
                    .collect::<Vec<_>>();
                if self.tx.send((id, need)).is_err() {
                    self.error = Some("Die Kachelanzeige wurde beendet.".into());
                }
            }
        }
        for _ in 0..PER_FRAME {
            match self.rx.try_recv() {
                Ok((id, k, result)) => {
                    if id != self.version.load(Ordering::Acquire) {
                        continue;
                    }
                    match result {
                        Ok(block) => {
                            self.arrivals += 1;
                            self.blocks.insert(k, block);
                        }
                        Err(e) => {
                            self.error = Some(e);
                            self.blocks.clear();
                            break;
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("Nachladen unterbrochen.".into());
                    break;
                }
                Err(_) => break,
            }
        }
        if self.blocks.len() < self.desired.len() && self.error.is_none() {
            c.request_repaint_after(Duration::from_millis(45))
        }
        moving
    }
    fn current(&self, cam: &Camera, moving: bool) -> Vec<Arc<Block>> {
        let mut list = vec![self.low.clone()];
        let mut n = 0;
        for (&idx, b) in &self.blocks {
            if moving && n >= 105_000 {
                break;
            }
            if cam.rank(self.pages[idx].bounds).is_some() {
                n += b.points.len();
                list.push(b.clone())
            }
        }
        list
    }
}
