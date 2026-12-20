use super::*;
use bytemuck::{Pod, Zeroable};
use eframe::{egui, egui_wgpu as bridge, wgpu as w};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex, OnceLock,
};
use w::util::DeviceExt;

#[derive(Default)]
pub(super) struct Stats {
    pub frames: AtomicU64,
    pub uploads: AtomicU64,
    pub submitted: AtomicU64,
    pub trace: OnceLock<Mutex<Option<Vec<Instant>>>>,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Pixel {
    xyz: [f32; 3],
    rgb: [u8; 4],
}
pub(super) struct Block {
    pub points: Vec<Point>,
    pixels: Mutex<Option<Vec<Pixel>>>,
    gpu: OnceLock<w::Buffer>,
}
pub(super) fn color(p: &Point, b: Bounds) -> [u8; 3] {
    p.rgb.unwrap_or_else(|| {
        let u = ((p.xyz[2] - b.min[2]) / (b.max[2] - b.min[2]).max(0.01)).clamp(0., 1.);
        [
            (16. + 32. * u) as u8,
            (58. + 100. * u) as u8,
            (96. + 80. * u) as u8,
        ]
    })
}
impl Block {
    pub(super) fn new(points: Vec<Point>, bounds: Bounds) -> Arc<Self> {
        let at = bounds.center();
        let pixels = points
            .iter()
            .map(|p| {
                let [r, g, b] = color(p, bounds);
                Pixel {
                    xyz: std::array::from_fn(|k| (p.xyz[k] - at[k]) as f32),
                    rgb: [r, g, b, 255],
                }
            })
            .collect::<Vec<_>>();
        Arc::new(Self {
            points,
            pixels: Mutex::new(Some(pixels)),
            gpu: OnceLock::new(),
        })
    }
}
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Lens {
    right: [f32; 4],
    up: [f32; 4],
    depth: [f32; 4],
    marks: [f32; 4],
}
struct Pipeline {
    shader: w::RenderPipeline,
    camera: w::Buffer,
    group: w::BindGroup,
}
impl Pipeline {
    fn new(d: &w::Device, format: w::TextureFormat) -> Self {
        let module = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("KIONOV · Messpunkte"),
            source: w::ShaderSource::Wgsl(include_str!("punkte.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("KIONOV · Blick auf die Punktwolke"),
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let camera = d.create_buffer(&w::BufferDescriptor {
            label: Some("KIONOV · Scanansicht"),
            size: std::mem::size_of::<Lens>() as u64,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = d.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let pl = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = d.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("KIONOV · Punktwolke"),
            layout: Some(&pl),
            vertex: w::VertexState {
                module: &module,
                entry_point: Some("point"),
                compilation_options: Default::default(),
                buffers: &[w::VertexBufferLayout {
                    array_stride: 16,
                    step_mode: w::VertexStepMode::Instance,
                    attributes: &w::vertex_attr_array![0=>Float32x3,1=>Unorm8x4],
                }],
            },
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some("paint"),
                targets: &[Some(w::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: w::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: w::PrimitiveState {
                topology: w::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(w::DepthStencilState {
                format: w::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: w::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        Self {
            shader,
            camera,
            group,
        }
    }
}
struct Draw {
    target: w::TextureFormat,
    blocks: Vec<Arc<Block>>,
    lens: Lens,
    stats: Arc<Stats>,
}
pub(super) fn paint(
    target: w::TextureFormat,
    blocks: Vec<Arc<Block>>,
    view: &Camera,
    stats: Arc<Stats>,
    radius: f32,
) -> egui::PaintCallback {
    let row = |a: Xyz, scale: f64, d: f32| {
        [
            (a[0] * scale) as f32,
            (a[1] * scale) as f32,
            (a[2] * scale) as f32,
            d,
        ]
    };
    let w = 2. / view.rect.width();
    let h = 2. / view.rect.height();
    let move_by = view.origin - view.rect.center();
    let lens = Lens {
        right: row(view.right, w as f64 * view.scale, move_by.x * w),
        up: row(view.up, h as f64 * view.scale, -move_by.y * h),
        depth: row(view.eye, -0.009 / view.bounds.span().max(0.001), 0.009),
        marks: [
            radius * w,
            radius * h,
            0.,
            if target.is_srgb() { 1. } else { 0. },
        ],
    };
    bridge::Callback::new_paint_callback(
        view.rect,
        Draw {
            target,
            blocks,
            lens,
            stats,
        },
    )
}
impl bridge::CallbackTrait for Draw {
    fn prepare(
        &self,
        d: &w::Device,
        q: &w::Queue,
        _: &bridge::ScreenDescriptor,
        _: &mut w::CommandEncoder,
        r: &mut bridge::CallbackResources,
    ) -> Vec<w::CommandBuffer> {
        if r.get::<Pipeline>().is_none() {
            r.insert(Pipeline::new(d, self.target));
        }
        let p = r.get::<Pipeline>().unwrap();
        q.write_buffer(&p.camera, 0, bytemuck::bytes_of(&self.lens));
        for b in &self.blocks {
            b.gpu.get_or_init(|| {
                let data = b.pixels.lock().unwrap().take().unwrap();
                self.stats.uploads.fetch_add(1, Ordering::Relaxed);
                d.create_buffer_init(&w::util::BufferInitDescriptor {
                    label: Some("KIONOV · Kachel"),
                    contents: bytemuck::cast_slice(&data),
                    usage: w::BufferUsages::VERTEX,
                })
            });
        }
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut w::RenderPass<'static>,
        r: &bridge::CallbackResources,
    ) {
        let Some(p) = r.get::<Pipeline>() else { return };
        pass.set_pipeline(&p.shader);
        pass.set_bind_group(0, &p.group, &[]);
        let mut count = 0;
        for b in &self.blocks {
            if let Some(buf) = b.gpu.get() {
                pass.set_vertex_buffer(0, buf.slice(..));
                pass.draw(0..4, 0..b.points.len() as u32);
                count += b.points.len();
            }
        }
        self.stats.submitted.store(count as u64, Ordering::Relaxed);
        self.stats.frames.fetch_add(1, Ordering::Relaxed);
        if let Some(trace) = self.stats.trace.get() {
            if let Some(log) = trace.lock().unwrap().as_mut() {
                log.push(Instant::now())
            }
        }
    }
}
