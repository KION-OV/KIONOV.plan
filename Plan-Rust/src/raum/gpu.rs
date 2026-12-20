//! Native 3D-Ansicht im egui-Renderpass. Die Geometrie gehört zur vorbereiteten
//! Szene, die Pipelines zum Gerät. Pro Blickrichtung ändert sich nur die
//! Kameramatrix. Nur beim Anklicken wird eine Objektkennung asynchron gelesen.
//! NativeOptions: 32 Bit Tiefe, kein Stencil, ein Sample.
use super::{navigation::Preview, Camera, Deck, Kind, Rgb, Scene, PETROL, V};
use bytemuck::{Pod, Zeroable};
use eframe::{egui, egui_wgpu as bridge, wgpu as w};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex, OnceLock,
};
use w::util::DeviceExt;

pub(super) mod cache;
pub(super) mod instanzen;
pub(super) mod kennung;
mod mesh;
mod sicht;
mod stufen;
mod teil;
mod zeichnen;
use mesh::Mesh;
pub(super) const BODY_STRIDE: usize = std::mem::size_of::<mesh::Body>();

#[derive(Clone, Copy)]
pub(super) struct Config {
    format: w::TextureFormat,
    max_bytes: u64,
    pub software: bool,
}
fn id() -> egui::Id {
    egui::Id::new("KIONOV.plan/3D/wgpu")
}
pub(crate) fn gpu_init(cc: &eframe::CreationContext<'_>) {
    if let Some(state) = &cc.wgpu_render_state {
        let config = Config {
            format: state.target_format,
            max_bytes: state.device.limits().max_buffer_size,
            software: state.adapter.get_info().device_type == w::DeviceType::Cpu,
        };
        cc.egui_ctx.data_mut(|d| d.insert_temp(id(), config));
    }
}
pub(crate) fn point_target(c: &egui::Context) -> Option<w::TextureFormat> {
    config(c).map(|cfg| cfg.format)
}
pub(super) fn config(c: &egui::Context) -> Option<Config> {
    c.data(|d| d.get_temp(id()))
}

#[derive(Default)]
pub(super) struct Stats {
    pub frames: AtomicU64,
    pub uploads: AtomicU64,
    pub updated: AtomicU64,
    pub bytes: AtomicU64,
    pub slices: AtomicU64,
    metrics: Mutex<[u64; 7]>,
    pub candidates: AtomicU64,
    pub submitted: AtomicU64,
    pub draws: AtomicU64,
    pub painted: AtomicU64,
    pub complete: std::sync::atomic::AtomicBool,
    pub lod: Mutex<[u64; 13]>,
    trace: OnceLock<Mutex<Option<Vec<std::time::Instant>>>>,
    marker: OnceLock<Mutex<Option<(u32, Option<std::time::Instant>)>>>,
    picking: kennung::Picking,
}
impl Stats {
    pub(super) fn amounts(&self) -> [u64; 7] {
        self.metrics.lock().map(|n| *n).unwrap_or_default()
    }
    fn store(&self, m: &Mesh) {
        use std::mem::{size_of, size_of_val};
        let common = size_of_val(m.faces.as_slice())
            + size_of_val(m.glass.as_slice())
            + size_of_val(m.overlays.as_slice());
        let solo = size_of_val(m.bodies.as_slice());
        let old = m.shared.original_count() * size_of::<mesh::Body>();
        let shared = m.shared.bytes();
        if let Ok(mut a) = self.metrics.lock() {
            *a = [
                (solo + old + common) as u64,
                (solo + shared + common) as u64,
                m.shared.groups.len() as u64,
                m.shared.placed.len() as u64,
                m.shared.original_count() as u64,
                old as u64,
                shared as u64,
            ];
        }
    }
    pub(super) fn watch(&self, id: u32) {
        *self.marker.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some((id, None));
    }
    pub(super) fn marked(&self) -> Option<std::time::Instant> {
        self.marker.get()?.lock().ok()?.take()?.1
    }
    fn mark(&self, id: u32) {
        if let Some(marker) = self.marker.get() {
            if let Some((goal, at)) = marker.lock().unwrap().as_mut() {
                if *goal == id && at.is_none() {
                    *at = Some(std::time::Instant::now());
                }
            }
        }
    }
    pub(super) fn begin(&self) {
        *self.trace.get_or_init(|| Mutex::new(None)).lock().unwrap() =
            Some(Vec::with_capacity(640));
    }
    pub(super) fn stamp(&self) {
        if let Some(trace) = self.trace.get() {
            if let Some(log) = trace.lock().unwrap().as_mut() {
                log.push(std::time::Instant::now());
            }
        }
    }
    pub(super) fn end(&self) -> Vec<std::time::Instant> {
        self.trace
            .get()
            .and_then(|t| t.lock().unwrap().take())
            .unwrap_or_default()
    }
}

/// Gleicher Bildausschnitt wie im CPU-Pfad. +z der CPU zeigt zum Auge,
/// +z in WebGPU in die entgegengesetzte Richtung. Reserve für den Linienversatz.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Uniform {
    right: [f32; 4],
    up: [f32; 4],
    depth: [f32; 4],
    pixels: [f32; 4],
    lo: [f32; 4],
    hi: [f32; 4],
    keys: [u32; 4],
}
impl Uniform {
    fn new(c: &Camera, [w, h]: [usize; 2], radius: f32, srgb: bool) -> Self {
        let (w, h) = (w.max(1) as f32, h.max(1) as f32);
        let row = |a: V, k: f32, d: f32| [a.0 * k, a.1 * k, a.2 * k, d];
        Self {
            right: row(c.right, 2. * c.scale / w, 2. * c.ox / w - 1.),
            up: row(c.down, -2. * c.scale / h, 1. - 2. * c.oy / h),
            depth: row(c.eye, -0.48 / radius.max(1.), 0.5),
            pixels: [2. / w, 2. / h, c.scale, if srgb { 1. } else { 0. }],
            lo: [0.; 4],
            hi: [0.; 4],
            keys: [0, 0, 0, 3],
        }
    }
}

pub(super) struct Model {
    config: Config,
    radius: f32,
    // Umwandlung der Szene im Hintergrund. Nach dem einmaligen Hochladen
    // bleiben außer der normalen CPU-Szene keine zweiten Geometriedaten im RAM.
    pending: Mutex<Option<Mesh>>,
    buffers: OnceLock<Buffers>,
}
impl Model {
    pub(super) fn new(sc: &Scene, fast: &Preview, config: Config) -> Option<Arc<Self>> {
        let radius = fast
            .camera_points
            .markers
            .iter()
            .map(|(p, _, _)| p.dot(*p))
            .fold(1_f32, f32::max)
            .sqrt();
        let data = Mesh::new(sc, fast, config.max_bytes)?;
        Some(Arc::new(Self {
            config,
            radius,
            pending: Mutex::new(Some(data)),
            buffers: OnceLock::new(),
        }))
    }
    // Der freie Bereich vor der Projekttiefe (0,02 .. 0,98) gehört der
    // zusätzlichen 3D-Ansicht im Dialog. Dieselbe Tiefenprüfung bleibt aktiv.
    pub(super) fn inset(
        self: &Arc<Self>,
        area: egui::Rect,
        camera: &Camera,
        size: [usize; 2],
        stats: Arc<Stats>,
    ) -> egui::PaintCallback {
        let mut uniform = Uniform::new(camera, size, self.radius, self.config.format.is_srgb());
        for v in &mut uniform.depth {
            *v *= 0.014
        }
        bridge::Callback::new_paint_callback(
            area,
            Draw {
                model: self.clone(),
                stats,
                number: 1,
                slot: 0,
                uniform,
            },
        )
    }
    pub(super) fn callback(
        self: &Arc<Self>,
        area: egui::Rect,
        camera: &Camera,
        size: [usize; 2],
        stats: Arc<Stats>,
        number: u64,
        big: bool,
        visual: kennung::Visual,
    ) -> egui::PaintCallback {
        bridge::Callback::new_paint_callback(
            area,
            Draw {
                model: self.clone(),
                stats,
                number,
                slot: usize::from(big),
                uniform: Uniform::new(camera, size, self.radius, self.config.format.is_srgb())
                    .with(visual),
            },
        )
    }
}

struct Batch {
    buffer: w::Buffer,
    count: u32,
}
impl Batch {
    fn new<T: Pod>(d: &w::Device, label: &str, data: &[T]) -> Option<Self> {
        if data.is_empty() {
            return None;
        }
        let buffer = d.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(data),
            usage: w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST,
        });
        Some(Self {
            buffer,
            count: data.len() as u32,
        })
    }
}
struct Bind {
    buffer: w::Buffer,
    group: w::BindGroup,
}
struct Buffers {
    detail: stufen::Levels,
    slots: teil::Slots,
    index: sicht::Index,
    camera: [Bind; 3],
    owners: zeichnen::Owners,
    bodies: Option<Batch>,
    prototype: Option<Batch>,
    placed: Option<Batch>,
    groups: Vec<instanzen::Family>,
    mesh: Option<Batch>,
    glass: Option<Batch>,
    overlays: Option<Batch>,
    // Sortiert nach dem kleinsten noch lesbaren Bildmaßstab; bei Zoom werden
    // Beschläge, Sprossen und Türnuten ohne erneuten Upload zugeschaltet.
    ranges: Vec<(f32, u32)>,
    strokes_at: [u32; 2],
}
impl Buffers {
    fn new(d: &w::Device, p: &Pipelines, mut m: Mesh) -> Self {
        let detail = stufen::Levels::from(&m);
        let slots = teil::Slots::from(&mut m);
        let camera = std::array::from_fn(|_| {
            let buffer = d.create_buffer(&w::BufferDescriptor {
                label: Some("KIONOV · Kamera"),
                size: std::mem::size_of::<Uniform>() as u64,
                usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = d.create_bind_group(&w::BindGroupDescriptor {
                label: Some("KIONOV · Projektion"),
                layout: &p.layout,
                entries: &[w::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            Bind { buffer, group }
        });
        Self {
            camera,
            slots,
            detail,
            owners: zeichnen::Owners::collect(&m),
            index: m.index,
            bodies: Batch::new(d, "KIONOV · Bauteile", &m.bodies),
            prototype: Batch::new(d, "KIONOV · Bauteilnetze", &m.shared.points),
            placed: Batch::new(d, "KIONOV · Einbauten", &m.shared.placed),
            groups: m.shared.groups,
            mesh: Batch::new(d, "KIONOV · Platten und Freiform", &m.faces),
            glass: Batch::new(d, "KIONOV · Glas", &m.glass),
            overlays: Batch::new(d, "KIONOV · Linien und Technik", &m.overlays),
            ranges: m.ranges,
            strokes_at: m.strokes_at,
        }
    }
}

struct Pipelines {
    layout: w::BindGroupLayout,
    cube: w::Buffer,
    picture: Group,
    ids: Group,
    masked: w::RenderPipeline,
    crop_family: w::RenderPipeline,
    faded: w::RenderPipeline,
    faded_family: w::RenderPipeline,
    pixel: OnceLock<kennung::Pixel>,
}
struct Group {
    prism: w::RenderPipeline,
    body: w::RenderPipeline,
    family: w::RenderPipeline,
    mesh: w::RenderPipeline,
    glass: w::RenderPipeline,
    overlay: w::RenderPipeline,
}
impl Pipelines {
    fn new(d: &w::Device, format: w::TextureFormat) -> Self {
        let shader = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("KIONOV · Architektur"),
            source: w::ShaderSource::Wgsl(include_str!("gpu/plan.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("KIONOV · Kamera"),
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX_FRAGMENT,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pl = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: Some("KIONOV · 3D"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |vertex: &str,
                        fragment: &str,
                        buf: &[w::VertexBufferLayout<'_>],
                        cull: bool,
                        blend: bool,
                        format: w::TextureFormat| {
            d.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&pl),
                vertex: w::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    buffers: buf,
                    compilation_options: Default::default(),
                },
                fragment: Some(w::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    targets: &[Some(w::ColorTargetState {
                        format,
                        blend: blend.then_some(w::BlendState::ALPHA_BLENDING),
                        write_mask: w::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: w::PrimitiveState {
                    front_face: w::FrontFace::Cw,
                    cull_mode: cull.then_some(w::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(w::DepthStencilState {
                    format: w::TextureFormat::Depth32Float,
                    depth_write_enabled: fragment != "reference",
                    depth_compare: w::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let cube = d.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("KIONOV · Profil"),
            contents: bytemuck::cast_slice(&instanzen::indices()),
            usage: w::BufferUsages::INDEX,
        });
        let view = |ids: bool| {
            let fmt = if ids {
                w::TextureFormat::R32Uint
            } else {
                format
            };
            let face = if ids { "object_id" } else { "surface" };
            Group {
                body: pipeline("body", face, &[mesh::Body::layout()], true, false, fmt),
                family: pipeline(
                    "family",
                    face,
                    &[mesh::Point::layout(), mesh::Placement::layout()],
                    true,
                    false,
                    fmt,
                ),
                prism: pipeline(
                    "cut_body",
                    if ids { "section_id" } else { "section" },
                    &[mesh::Body::layout()],
                    true,
                    false,
                    fmt,
                ),
                mesh: pipeline(
                    "triangle",
                    if ids { "block_id" } else { "plain" },
                    &[mesh::Point::layout()],
                    false,
                    false,
                    fmt,
                ),
                glass: pipeline(
                    "window",
                    if ids { "pane_id" } else { "glazing" },
                    &[mesh::Glass::layout()],
                    false,
                    !ids,
                    fmt,
                ),
                overlay: pipeline(
                    "symbol",
                    if ids { "symbol_id" } else { "ink" },
                    &[mesh::Symbol::layout()],
                    false,
                    !ids,
                    fmt,
                ),
            }
        };
        let masked = pipeline(
            "body",
            "clipped",
            &[mesh::Body::layout()],
            true,
            false,
            format,
        );
        let crop_family = pipeline(
            "family",
            "clipped",
            &[mesh::Point::layout(), mesh::Placement::layout()],
            true,
            false,
            format,
        );
        let faded = pipeline(
            "body",
            "reference",
            &[mesh::Body::layout()],
            true,
            true,
            format,
        );
        let faded_family = pipeline(
            "family",
            "reference",
            &[mesh::Point::layout(), mesh::Placement::layout()],
            true,
            true,
            format,
        );
        let picture = view(false);
        let ids = view(true);
        Self {
            layout,
            cube,
            pixel: OnceLock::new(),
            picture,
            ids,
            masked,
            crop_family,
            faded,
            faded_family,
        }
    }
}

struct Draw {
    model: Arc<Model>,
    stats: Arc<Stats>,
    uniform: Uniform,
    slot: usize,
    number: u64,
}
impl bridge::CallbackTrait for Draw {
    fn prepare(
        &self,
        device: &w::Device,
        queue: &w::Queue,
        _: &bridge::ScreenDescriptor,
        _: &mut w::CommandEncoder,
        r: &mut bridge::CallbackResources,
    ) -> Vec<w::CommandBuffer> {
        if r.get::<Pipelines>().is_none() {
            r.insert(Pipelines::new(device, self.model.config.format));
        }
        let p = r.get::<Pipelines>().unwrap();
        let gpu = self.model.buffers.get_or_init(|| {
            let data = self.model.pending.lock().unwrap().take().unwrap();
            self.stats.store(&data);
            let b = Buffers::new(device, p, data);
            self.stats.uploads.fetch_add(1, Ordering::Relaxed);
            b
        });
        gpu.slots.flush(gpu, queue, &self.stats);
        self.process(device, queue, p, gpu);
        queue.write_buffer(
            &gpu.camera[self.slot].buffer,
            0,
            bytemuck::bytes_of(&self.uniform),
        );
        Vec::new()
    }
    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut w::RenderPass<'static>,
        r: &bridge::CallbackResources,
    ) {
        let (Some(p), Some(g)) = (r.get::<Pipelines>(), self.model.buffers.get()) else {
            return;
        };
        let physical = info.viewport.size() * info.pixels_per_point;
        let full = self.stats.complete.load(Ordering::Relaxed);
        let q = g
            .detail
            .choose(&self.uniform, [physical.x, physical.y], self.slot, full);
        let zeichnen::Counts {
            original,
            instances,
            total,
            visible,
            batches,
        } = zeichnen::issue(pass, p, g, self.slot, &self.uniform, &q, false);
        if self.slot == 1 {
            self.stats.mark(self.uniform.keys[0])
        }
        self.stats.candidates.store(total, Ordering::Relaxed);
        self.stats.submitted.store(visible, Ordering::Relaxed);
        self.stats.draws.store(batches, Ordering::Relaxed);
        if self.slot == 1 {
            let glazing = g.glass.as_ref().map_or(0, |b| b.count) as u64;
            let log = [
                (q.rate * 1000.).round() as u64,
                original,
                total,
                visible,
                glazing,
                q.solo as u64,
                q.lines as u64,
                instances[0],
                instances[1],
                instances[2],
                instances[3],
                full as u64,
                (g.ranges.len() > 1 || g.groups.iter().any(|a| a.counts[0] != a.counts[3])) as u64,
            ];
            if let Ok(mut report) = self.stats.lod.lock() {
                *report = log;
            }
        }
        self.stats.frames.fetch_add(1, Ordering::Relaxed);
        self.stats.stamp();
        self.stats.painted.store(self.number, Ordering::Release);
    }
}
#[cfg(test)]
mod tests;
