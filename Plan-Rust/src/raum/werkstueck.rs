//! Eigenes Modell für die große, drehbare Konstruktionsvorschau.
//! Projekt- und Dialogkamera behalten voneinander unabhängige GPU-Puffer.
use super::{gpu, navigation::Preview, Camera, Scene, Segment, V};
use eframe::egui::{self, Color32, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions};
use geometriekern::koerper::{Position, Side, Skin};
use std::sync::Arc;
pub(crate) struct Piece {
    scene: Scene,
    origin: Position,
    extent: Scene,
    model: Option<Arc<gpu::Model>>,
    stats: Arc<gpu::Stats>,
    raster: Option<([usize; 2], [f32; 5], TextureHandle)>,
}
fn local(v: Position, o: Position) -> V {
    V(
        (v[0] - o[0]) as f32,
        (v[1] - o[1]) as f32,
        (v[2] - o[2]) as f32,
    )
}
impl Piece {
    pub(crate) fn concept(
        ctx: &Context,
        doc: &crate::kern::Doc,
        book: &crate::detail::Book,
        selected: Option<u32>,
        ab_eg: bool,
    ) -> Self {
        let o = super::drawing_origin(doc);
        // Erst nach der Geschosswahl entstehen CPU-Szene und GPU-Puffer.
        // Die Geschosskennungen, Höhen und Dachbezüge des Modells bleiben erhalten.
        let scene = match book.house.as_ref() {
            Some(h) if ab_eg => super::geschoss_szene(
                doc, h, selected, 0., true, book, super::Ebenenwahl::AbErdgeschoss, super::scene_at,
            ),
            _ => super::prepare(doc, book, selected, 0., true),
        };
        Self::from_scene(ctx, scene, [o.x, o.y, 0.])
    }
    #[cfg(test)]
    pub(crate) fn plattenhoehen(&self) -> Vec<f32> {
        self.scene.decks.iter().map(|d| d.top).collect()
    }
    pub(crate) fn new(ctx: &Context, skin: &Skin) -> Self {
        Self::build(ctx, skin, false)
    }
    pub(crate) fn cut(ctx: &Context, skin: &Skin) -> Self {
        Self::build(ctx, skin, true)
    }
    fn build(ctx: &Context, skin: &Skin, cut: bool) -> Self {
        let mut lo = skin.points[0];
        let mut hi = lo;
        for pt in &skin.points {
            for i in 0..3 {
                lo[i] = lo[i].min(pt[i]);
                hi[i] = hi[i].max(pt[i])
            }
        }
        let origin = std::array::from_fn(|i| (hi[i] + lo[i]) * 0.5);
        let points = skin
            .points
            .iter()
            .map(|&v| local(v, origin))
            .collect::<Vec<_>>();
        let mut scene = Scene::default();
        let mut borders = std::collections::BTreeMap::new();
        for face in &skin.faces {
            let [p, q, r] = face.nodes.map(|i| points[i as usize]);
            let d = q - p;
            let e = r - p;
            let n = V(
                d.1 * e.2 - d.2 * e.1,
                d.2 * e.0 - d.0 * e.2,
                d.0 * e.1 - d.1 * e.0,
            );
            let n = n * (1. / n.len().max(1e-14));
            let tone = match face.side {
                Side::Inner(_) if cut => [217, 127, 59],
                Side::Inner(_) => [79, 151, 160],
                Side::Begin | Side::End => {
                    if n.2.abs() < 0.65 {
                        [219, 158, 92]
                    } else {
                        [168, 216, 220]
                    }
                }
                Side::Outer => [113, 188, 198],
            };
            scene.volumes.push(([p, q, r], tone));
            let [a, b, c] = face.nodes;
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let key = (i.min(j), i.max(j));
                if let Some((other, m)) = borders.remove(&key) {
                    if other != face.side || n.dot(m) < 0.935 {
                        scene.lines.push(Segment {
                            owner: 0,
                            a: points[i as usize],
                            b: points[j as usize],
                            color: [32, 85, 99],
                            weight: 1.15,
                        })
                    }
                } else {
                    borders.insert(key, (face.side, n));
                }
            }
        }
        Self::from_scene(ctx, scene, origin)
    }
    pub(crate) fn opening(
        ctx: &Context,
        doc: &crate::kern::Doc,
        book: &crate::detail::Book,
        host: &crate::kern::Item,
        item: &crate::kern::Item,
        other: &[crate::kern::Item],
    ) -> Result<Self, String> {
        let mut cuts = other.iter().collect::<Vec<_>>();
        cuts.push(item);
        let layers = crate::schichten::einzelwand(doc, book, host, &cuts)
            .ok_or("Ungültige Wandanschlüsse.")?;
        let mut scene = Scene::default();
        super::wall(&mut scene, host, &cuts, host.a, Some(item.id), &layers);
        if scene.bricks.is_empty() && scene.panes.is_empty() {
            return Err("Leere Wand. Aufbau und Rohbaumaße prüfen.".into());
        }
        Ok(Self::from_scene(ctx, scene, [host.a.x, host.a.y, 0.]))
    }
    fn from_scene(ctx: &Context, scene: Scene, origin: Position) -> Self {
        let fast = Preview::projection(&scene);
        let model = gpu::config(ctx)
            .filter(|c| !c.software && !std::env::args_os().any(|a| a == "--cpu"))
            .and_then(|cfg| gpu::Model::new(&scene, &fast, cfg));
        Self {
            scene,
            origin,
            extent: fast.camera_points,
            model,
            stats: Arc::default(),
            raster: None,
        }
    }
    pub(crate) fn hardware(&self) -> bool {
        self.model.is_some()
    }
    // Exakt dieselbe Kamera wie beim Zeichnen. Nur wenige Ankerpunkte
    // werden auf der CPU projiziert, das Modell bleibt im GPU-Puffer.
    pub(crate) fn screen<const N: usize>(
        &self,
        r: Rect,
        view: [f32; 5],
        rows: [Position; N],
    ) -> [Pos2; N] {
        let cam = self.camera(r, view);
        rows.map(|p| {
            let v = cam.project(local(p, self.origin));
            Pos2::new(r.left() + v.0, r.top() + v.1)
        })
    }
    fn camera(&self, r: Rect, view: [f32; 5]) -> Camera {
        let [yaw, pitch, zoom, dx, dy] = view;
        let w = r.width().round().max(1.) as usize;
        let h = r.height().round().max(1.) as usize;
        let mut cam = Camera::new(
            if self.hardware() {
                &self.extent
            } else {
                &self.scene
            },
            yaw,
            pitch,
            w,
            h,
        );
        cam.adjust(w, h, zoom, [dx, dy]);
        cam
    }
    pub(crate) fn paint(
        &mut self,
        pen: &Painter,
        r: Rect,
        view: [f32; 5],
        path: &[Vec<Position>],
    ) -> f32 {
        let [yaw, pitch, zoom, dx, dy] = view;
        let size = [
            r.width().round().max(1.) as usize,
            r.height().round().max(1.) as usize,
        ];
        let [w, h] = size;
        let cam = self.camera(r, view);
        if let Some(m) = &self.model {
            pen.add(egui::Shape::Callback(m.inset(
                r,
                &cam,
                size,
                self.stats.clone(),
            )));
        } else {
            if self
                .raster
                .as_ref()
                .is_none_or(|(q, t, _)| *q != size || *t != view)
            {
                let img = super::detail_image(&self.scene, yaw, pitch, w, h, zoom, [dx, dy]);
                let t = pen
                    .ctx()
                    .load_texture("Körper · Vorschau", img, TextureOptions::LINEAR);
                self.raster = Some((size, view, t))
            }
            let id = self.raster.as_ref().unwrap().2.id();
            pen.image(
                id,
                r,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                Color32::WHITE,
            );
        }
        for chain in path {
            let pts: Vec<_> = chain
                .iter()
                .map(|&v| {
                    let t = cam.project(local(v, self.origin));
                    Pos2::new(r.left() + t.0, r.top() + t.1)
                })
                .collect();
            if pts.len() > 1 {
                pen.add(egui::Shape::line(
                    pts.clone(),
                    egui::Stroke::new(3.2_f32, Color32::from_white_alpha(220)),
                ));
                pen.add(egui::Shape::line(
                    pts,
                    egui::Stroke::new(1.7_f32, Color32::from_rgb(183, 86, 22)),
                ));
            }
        }
        cam.scale
    }
}
