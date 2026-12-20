//! Ein zusätzlicher Tiefenpass auf genau einen Bildpunkt. Die unveränderten
//! Gerätegeometrien, Glasflächen und Schichten benutzen dieselben Shader.
//! Die CPU bekommt asynchron nur die lokale u32-Kennung des ersten Treffers.
use super::*;
use std::sync::{atomic::AtomicUsize, mpsc};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::raum) struct Visual {
    pub lo: [f32; 4],
    pub hi: [f32; 4],
    pub keys: [u32; 4],
}
impl Default for Visual {
    fn default() -> Self {
        Self {
            lo: [0.; 4],
            hi: [0.; 4],
            keys: [0, 0, 0, 3],
        }
    }
}
impl Uniform {
    pub(super) fn with(mut self, mode: Visual) -> Self {
        self.lo = mode.lo;
        self.hi = mode.hi;
        self.keys = mode.keys;
        self
    }
    fn point(mut self, normalized: [f32; 2]) -> Self {
        for (row, size, x) in [
            (&mut self.right, self.pixels[0], 2. * normalized[0] - 1.),
            (&mut self.up, self.pixels[1], 1. - 2. * normalized[1]),
        ] {
            row[3] -= x;
            for v in row.iter_mut() {
                *v *= 2. / size
            }
        }
        self.pixels[0] = 2.;
        self.pixels[1] = 2.;
        self
    }
}
pub(in crate::raum) struct ResultPoint {
    pub id: Option<u32>,
    pub issued: Instant,
    pub received: Instant,
    pub parts: u64,
}
struct Request {
    serial: u64,
    normalized: [f32; 2],
    screen: [f32; 2],
    reply: mpsc::Sender<ResultPoint>,
    ctx: egui::Context,
}
#[derive(Default)]
pub(super) struct Picking {
    pending: Mutex<Option<Request>>,
    open: Arc<AtomicUsize>,
}
impl Stats {
    pub(in crate::raum) fn read(
        &self,
        ctx: &egui::Context,
        serial: u64,
        normalized: [f32; 2],
        screen: [f32; 2],
    ) -> Option<mpsc::Receiver<ResultPoint>> {
        if normalized.iter().any(|v| !(0.0..=1.0).contains(v))
            || screen.iter().any(|v| !v.is_finite() || *v < 1.)
        {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        *self.picking.pending.lock().ok()? = Some(Request {
            serial,
            normalized,
            screen,
            reply: tx,
            ctx: ctx.clone(),
        });
        ctx.request_repaint();
        Some(rx)
    }
    pub(in crate::raum) fn forget(&self) {
        if let Ok(mut k) = self.picking.pending.lock() {
            *k = None
        }
    }
}
const SIZE: w::Extent3d = w::Extent3d {
    width: 1,
    height: 1,
    depth_or_array_layers: 1,
};
pub(super) struct Pixel {
    texture: w::Texture,
    color: w::TextureView,
    depth: w::TextureView,
}
impl Pixel {
    fn new(d: &w::Device) -> Self {
        let target = |format, usage| {
            d.create_texture(&w::TextureDescriptor {
                label: Some("KIONOV · Ein Bildpunkt"),
                size: SIZE,
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format,
                usage: w::TextureUsages::RENDER_ATTACHMENT | usage,
                view_formats: &[],
            })
        };
        let texture = target(w::TextureFormat::R32Uint, w::TextureUsages::COPY_SRC);
        let color = texture.create_view(&Default::default());
        let depth = target(w::TextureFormat::Depth32Float, w::TextureUsages::empty())
            .create_view(&Default::default());
        Self {
            texture,
            color,
            depth,
        }
    }
}
impl Draw {
    pub(super) fn process(&self, device: &w::Device, queue: &w::Queue, p: &Pipelines, g: &Buffers) {
        if self.slot != 1 {
            return;
        }
        let pk = &self.stats.picking;
        if pk.open.load(Ordering::Acquire) > 0 {
            let _ = device.poll(w::Maintain::Poll);
        }
        let Some(task) = pk.pending.lock().ok().and_then(|mut slot| slot.take()) else {
            return;
        };
        if task.serial != self.number || pk.open.load(Ordering::Acquire) >= 3 {
            task.ctx.request_repaint();
            return;
        }
        let img = p.pixel.get_or_init(|| Pixel::new(device));
        let detail = g.detail.choose(
            &self.uniform,
            task.screen,
            1,
            self.stats.complete.load(Ordering::Relaxed),
        );
        let point = self.uniform.point(task.normalized);
        queue.write_buffer(&g.camera[2].buffer, 0, bytemuck::bytes_of(&point));
        let mut enc = device.create_command_encoder(&w::CommandEncoderDescriptor {
            label: Some("KIONOV · Bauteil unter dem Zeiger"),
        });
        let parts = {
            let mut pass = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("KIONOV · Kennung mit Tiefe"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &img.color,
                    resolve_target: None,
                    ops: w::Operations {
                        load: w::LoadOp::Clear(w::Color::TRANSPARENT),
                        store: w::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &img.depth,
                    depth_ops: Some(w::Operations {
                        load: w::LoadOp::Clear(1.),
                        store: w::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            super::zeichnen::issue(&mut pass, p, g, 2, &point, &detail, true).visible
        };
        let buf = Arc::new(device.create_buffer(&w::BufferDescriptor {
            label: Some("KIONOV · Treffer"),
            size: 4,
            usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        }));
        enc.copy_texture_to_buffer(
            w::TexelCopyTextureInfo {
                texture: &img.texture,
                mip_level: 0,
                origin: w::Origin3d::ZERO,
                aspect: w::TextureAspect::All,
            },
            w::TexelCopyBufferInfo {
                buffer: &buf,
                layout: w::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
            },
            SIZE,
        );
        let issued = Instant::now();
        queue.submit([enc.finish()]);
        let active = Arc::clone(&pk.open);
        active.fetch_add(1, Ordering::AcqRel);
        let src = Arc::clone(&buf);
        let wake = task.ctx.clone();
        buf.slice(..).map_async(w::MapMode::Read, move |r| {
            let id = r.ok().and_then(|_| {
                let value = src.slice(..).get_mapped_range();
                let word = value
                    .get(0..4)
                    .and_then(|x| <[u8; 4]>::try_from(x).ok())
                    .map(u32::from_ne_bytes);
                drop(value);
                src.unmap();
                word
            });
            let received = Instant::now();
            active.fetch_sub(1, Ordering::AcqRel);
            let _ = task.reply.send(ResultPoint {
                id,
                issued,
                received,
                parts,
            });
            task.ctx.request_repaint()
        });
        wake.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zeiger_entspricht_dem_urspruenglichen_pixel_auch_mit_pan_zoom() {
        let mut samples = 0;
        for (w, h) in [(640, 480), (1280, 720), (1247, 631)] {
            let mut cam = Camera::new(&super::super::tests::example(), 1.08, 0.27, w, h);
            cam.adjust(w, h, 3.8, [0.19, -0.07]);
            let u = Uniform::new(&cam, [w, h], 25., true);
            for (x, y) in [(0.01, 0.11), (0.5, 0.5), (0.90, 0.96)] {
                let pixel = u.point([x, y]);
                let pt = cam.right * ((x * w as f32 - cam.ox) / cam.scale)
                    + cam.down * ((y * h as f32 - cam.oy) / cam.scale);
                let test = |row: [f32; 4], d: V| V(row[0], row[1], row[2]).dot(d) + row[3];
                assert!(test(pixel.right, pt).abs() < 0.004 && test(pixel.up, pt).abs() < 0.004);
                assert!((test(pixel.right, pt + cam.right * (1. / cam.scale)) - 2.).abs() < 0.004);
                assert!((test(pixel.up, pt + cam.down * (1. / cam.scale)) + 2.).abs() < 0.004);
                assert_eq!(u.depth, pixel.depth);
                assert_eq!(u.keys, pixel.keys);
                assert_eq!(pixel.pixels[2], u.pixels[2]);
                samples += 1
            }
        }
        assert_eq!(samples, 9)
    }
    #[test]
    fn bildpunkt_zuletzt_gewaehlt_und_nur_innerhalb_des_fensters() {
        use std::sync::mpsc::TryRecvError;
        let c = egui::Context::default();
        let s = Stats::default();
        let ask = |x| s.read(&c, 1, [x, 0.5], [800., 510.]);
        assert!(ask(-0.2).is_none() && ask(1.3).is_none() && ask(f32::NAN).is_none());
        let a = ask(0.25).unwrap();
        let b = ask(0.1).unwrap();
        assert!(matches!(a.try_recv(), Err(TryRecvError::Disconnected)));
        assert!(matches!(b.try_recv(), Err(TryRecvError::Empty)));
        s.forget();
        assert!(matches!(b.try_recv(), Err(TryRecvError::Disconnected)));
    }
}
