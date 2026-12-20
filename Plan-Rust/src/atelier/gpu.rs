//! Rust/WGSL-Bildberechnung. Eigene Puffer pro vorbereiteter Szene, nur die
//! Kameradaten ändern sich. Große Ausgaben werden in Zeilenblöcke geteilt.
use bildkern::{active, Raster, Shot, Tree, R};
use eframe::{egui, wgpu as w};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};
use w::util::DeviceExt;

fn id() -> egui::Id {
    egui::Id::new("KIONOV.plan/Bildkern/wgpu")
}
#[derive(Clone)]
pub(crate) struct Device {
    pub adapter: String,
    device: w::Device,
    queue: w::Queue,
}
pub(crate) fn install(cc: &eframe::CreationContext<'_>) {
    let Some(st) = &cc.wgpu_render_state else {
        return;
    };
    let limits = st.device.limits();
    let adapter = st.adapter.get_info();
    if adapter.device_type != w::DeviceType::Cpu
        && limits.max_storage_buffers_per_shader_stage >= 4
        && limits.max_compute_invocations_per_workgroup >= 64
        && limits.max_compute_workgroup_size_x >= 8
        && limits.max_compute_workgroup_size_y >= 8
    {
        let d = Device {
            device: st.device.clone(),
            queue: st.queue.clone(),
            adapter: adapter.name,
        };
        cc.egui_ctx.data_mut(|s| s.insert_temp(id(), d));
    }
}
pub(crate) fn device(ctx: &egui::Context) -> Option<Device> {
    ctx.data(|s| s.get_temp(id()))
}
pub(crate) struct Gpu {
    state: Device,
    pipeline: w::ComputePipeline,
    nodes: w::Buffer,
    triangles: w::Buffer,
    params: w::Buffer,
    terrain: std::sync::OnceLock<w::Buffer>,
    empty: w::Buffer,
}
impl Gpu {
    pub fn from(state: Device, tree: &Tree) -> R<Self> {
        let d = &state.device;
        let size = d
            .limits()
            .max_buffer_size
            .min(d.limits().max_storage_buffer_binding_size as u64);
        let upload = |label: &'static str, data: &[u8]| -> R<w::Buffer> {
            if data.is_empty() || data.len() as u64 > size {
                return Err("Das Netz übersteigt den verfügbaren Grafikpuffer.".into());
            }
            Ok(d.create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some(label),
                contents: data,
                usage: w::BufferUsages::STORAGE,
            }))
        };
        let nodes = upload(
            "Bild · Raumindex",
            bytemuck::cast_slice(tree.nodes.as_slice()),
        )?;
        let triangles = upload(
            "Bild · Flächen",
            bytemuck::cast_slice(tree.triangles.as_slice()),
        )?;
        let params = d.create_buffer(&w::BufferDescriptor {
            label: Some("Bild · Kamera"),
            size: std::mem::size_of::<bildkern::strahlen::Params>() as u64,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Bild · Licht und Sicht"),
            source: w::ShaderSource::Wgsl(bildkern::SHADER.into()),
        });
        let pipeline = d.create_compute_pipeline(&w::ComputePipelineDescriptor {
            label: Some("KIONOV · Rendern"),
            layout: None,
            module: &shader,
            entry_point: Some("render"),
            compilation_options: Default::default(),
            cache: None,
        });
        Ok(Self {
            state: state.clone(),
            pipeline,
            terrain: std::sync::OnceLock::new(),
            empty: upload("Bild · neutral", &[0; 16])?,
            nodes,
            triangles,
            params,
        })
    }
    pub fn render(&self, shot: &Shot, stop: &AtomicBool, rows: &AtomicU32) -> R<Raster> {
        active(stop)?;
        let d = &self.state.device;
        let q = &self.state.queue;
        let [w, h, passes, detail] = shot.params.output;
        if w == 0 || h == 0 || w > 8192 || h > 8192 || passes == 0 || passes > 16 {
            return Err("Ungültige Bildabmessungen oder Lichtproben.".into());
        }
        // Die Navigation bekommt zwischen den Blöcken Zeit auf dem Gerät.
        let budget = if detail < 2 { 360_000 } else { 245_760 };
        let chunk = (budget / w / passes / 8).clamp(1, 192) * 8;
        let cap = chunk.min(h);
        let size = (w as u64) * (cap as u64) * 4;
        if size > d.limits().max_storage_buffer_binding_size as u64 {
            return Err("Zu großer Bildspeicher für dieses Gerät.".into());
        }
        let buf = |label, usage| {
            d.create_buffer(&w::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let output = buf(
            "Bild · Vorschau",
            w::BufferUsages::STORAGE | w::BufferUsages::COPY_SRC,
        );
        let read = buf(
            "Bild · Übergabe",
            w::BufferUsages::MAP_READ | w::BufferUsages::COPY_DST,
        );
        let background = if shot.params.style[0] == 4 {
            let needed = 4 * (bildkern::umfeld::W * bildkern::umfeld::H) as u64;
            if needed > d.limits().max_storage_buffer_binding_size as u64
                || needed > d.limits().max_buffer_size
            {
                return Err(
                    "Die Kulisse überschreitet die Puffergröße dieser Grafikkarte. CPU wählen."
                        .into(),
                );
            }
            self.terrain.get_or_init(|| {
                d.create_buffer_init(&w::util::BufferInitDescriptor {
                    label: Some("Bild · Voralpen"),
                    contents: bytemuck::cast_slice(bildkern::umfeld::plate()),
                    usage: w::BufferUsages::STORAGE,
                })
            })
        } else {
            &self.empty
        };
        active(stop)?;
        let bindings = d.create_bind_group(&w::BindGroupDescriptor {
            label: Some("Bild · Szene"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: self.params.as_entire_binding(),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: self.nodes.as_entire_binding(),
                },
                w::BindGroupEntry {
                    binding: 2,
                    resource: self.triangles.as_entire_binding(),
                },
                w::BindGroupEntry {
                    binding: 3,
                    resource: output.as_entire_binding(),
                },
                w::BindGroupEntry {
                    binding: 4,
                    resource: background.as_entire_binding(),
                },
            ],
        });
        let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
        let mut from = 0;
        rows.store(0, Ordering::Relaxed);
        while from < h {
            active(stop)?;
            let n = (h - from).min(chunk);
            let mut args = shot.params;
            args.state[0] = from;
            args.state[1] = n;
            q.write_buffer(&self.params, 0, bytemuck::bytes_of(&args));
            let mut enc = d.create_command_encoder(&w::CommandEncoderDescriptor {
                label: Some("Bild · Bildzeilen"),
            });
            {
                let mut pass = enc.begin_compute_pass(&w::ComputePassDescriptor {
                    label: Some("Bild · Strahlen"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &bindings, &[]);
                pass.dispatch_workgroups(w.div_ceil(8), n.div_ceil(8), 1);
            }
            let bytes = n as u64 * w as u64 * 4;
            enc.copy_buffer_to_buffer(&output, 0, &read, 0, bytes);
            q.submit(Some(enc.finish()));
            let (tx, rx) = mpsc::channel();
            let part = read.slice(0..bytes);
            part.map_async(w::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            let mark = Instant::now();
            loop {
                let _ = d.poll(w::Maintain::Poll);
                match rx.recv_timeout(Duration::from_millis(1)) {
                    Ok(Ok(())) => break,
                    Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                        return Err("GPU konnte das Bild nicht übertragen.".into())
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if mark.elapsed() > Duration::from_secs(30) {
                            return Err("GPU antwortet nicht. CPU wählen.".into());
                        }
                    }
                }
            }
            pixels.extend_from_slice(&part.get_mapped_range());
            read.unmap();
            from += n;
            rows.store(from, Ordering::Relaxed);
        }
        active(stop)?;
        let raster = Raster { w, h, rgba: pixels };
        raster.validate()?;
        shot.finish(raster, stop)
    }
}
/// Unabhängige Messung desselben WGSL-Rechenwegs. Nur auf ausdrücklichen
/// Start von --render-gpu-test. Normale Ansichten verwenden die Gerätedaten
/// des bestehenden Anwendungsfensters.
pub(super) fn bench() -> R<Device> {
    fn wait<T>(f: impl std::future::Future<Output = T>) -> R<T> {
        let mut f = std::pin::pin!(f);
        let mut ctx = std::task::Context::from_waker(std::task::Waker::noop());
        let mark = Instant::now();
        loop {
            if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut ctx) {
                return Ok(v);
            }
            if mark.elapsed() > Duration::from_secs(60) {
                return Err("GPU-Start überschreitet eine Minute.".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let instance = w::Instance::default();
    let ad = wait(instance.request_adapter(&w::RequestAdapterOptions::default()))?
        .ok_or("Keine Grafikkarte")?;
    let info = ad.get_info();
    if info.device_type == w::DeviceType::Cpu {
        return Err("Die Messung erfordert eine echte Grafikkarte.".into());
    }
    let (device, queue) = wait(ad.request_device(&w::DeviceDescriptor::default(), None))?
        .map_err(|e| e.to_string())?;
    Ok(Device {
        device,
        queue,
        adapter: format!("{} · {:?}", info.name, info.backend),
    })
}
