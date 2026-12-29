//! Eine Szene je Modellstand und je ein belegbarer Platz für Aufbau,
//! Bewegungsbild und Detailbild. Zwischenstände der Maus werden nicht gestapelt.
use super::{detail_image, gpu, navigation::Preview, prepare, Camera, Scene};
use crate::{app::Plan, detail::Book, kern::Doc};
use eframe::egui::{ColorImage, Context, PaintCallback, Rect, TextureHandle, Vec2};
use std::sync::{
    mpsc::{self, Receiver, TryRecvError},
    Arc,
};
use std::time::Duration;
pub(super) mod auswahl;
pub(super) mod schnitt;
#[cfg(test)]
mod tests;

/// Probe mit dem tatsächlich für die Fensteransicht gebildeten Auftrag.
/// Die verkürzte Kopie muss beim Aufbau exakt dieselben Dreiecke behalten.
pub(crate) fn check_cut_scene(p: &Plan) -> Result<serde_json::Value, String> {
    let s = Source::for_view(p, true);
    if s.book.cuts != p.book.cuts || p.book.cuts.is_empty() || !s.matches(p) {
        return Err("Verschneidung im Ansichtsauftrag unvollständig.".into());
    }
    let h = p.book.house.as_ref().ok_or("Das Haus fehlt.")?;
    let count = |single: bool| -> Result<[usize; 2], String> {
        let normal = super::storey_scene(
            &s.doc,
            h,
            None,
            s.gap,
            s.cap,
            &p.book,
            single,
            super::scene_at,
        );
        let mut reduced = Source::for_view(p, true);
        reduced.single = single;
        if single {
            reduced.cap = false
        }
        let draw = reduced.build(None);
        let got = &draw.scene.volumes[..draw.scene.volumes.len() - draw.scene.umfeld];
        let wanted = &normal.volumes;
        let check = |rows: &[([super::V; 3], [u8; 3])]| {
            rows.iter()
                .filter(|(_, shade)| *shade == [181, 122, 67] || *shade == [115, 173, 179])
                .count()
        };
        let same = got.len() == wanted.len()
            && got.iter().zip(wanted).all(|((first, t), (second, q))| {
                t == q
                    && first
                        .iter()
                        .zip(second)
                        .all(|(a, b)| a.0 == b.0 && a.1 == b.1 && a.2 == b.2)
            });
        let raw = p
            .book
            .cuts
            .mesh(&p.book, s.gap as f64, single.then_some(h.active));
        if !same || raw.is_empty() || raw.len() != check(got) {
            return Err(format!(
                "Abweichende Aussparung in 3D. {} Ergebnisflächen im Projekt, {} in der Ansicht.",
                raw.len(),
                check(got)
            ));
        }
        let edge = got.iter().filter(|(_, col)| *col == [181, 122, 67]).count();
        if edge == 0 {
            return Err("Die Schachtflächen fehlen in der Gesamtansicht.".into());
        }
        Ok([check(got), edge])
    };
    Ok(serde_json::json!({"haus":count(false)?,"geschoss":count(true)?}))
}
/// Szene des Fensters für Prüfungen der Umgebung.
#[cfg(test)]
pub(super) fn umfeldprobe(p: &Plan) -> Scene {
    Source::for_view(p, true).build(None).scene
}
pub(super) fn render_source(p:&Plan)->(Doc,Book){let s=Source::new(p);(s.doc,s.book)}
/// Zeigt ein Raum im Raumbuch seinen Belag? Nur dann teilt die Szene die Böden
/// nach Räumen und braucht Raumbuch, Bodenprofile und Bauteilkennungen.
fn raumbelag(b: &Book) -> bool {
    b.rooms.linked_labels().any(|(_, _, r)| !r.finish.is_empty())
}
struct Source {
    doc: Doc,
    book: Book,
    sel: Option<u32>,
    shader_selection: bool,
    gap: f32,
    cap: bool,
    single: bool,
    /// BIM-48: Ausgeblendetes Bauteil ohne Kennung in der Szene.
    aus: Option<u32>,
}
impl Source {
    fn new(p: &Plan) -> Self {
        let b = &p.book;
        let belag = raumbelag(b);
        // Nur die für scene_at und building_scene_with_book benötigten Daten behalten.
        // Jedes Feld hier gehört auch in `matches`. Neue Bauteile mit 3D-Körper
        // zusätzlich in den Test `jedes_feld_der_szene_steht_im_auftrag`.
        let book = Book {
            house: b.house.clone(),
            identity: if belag { b.identity.clone() } else { b.identity.for_levels() },
            rooms: if belag { b.rooms.clone() } else { Default::default() },
            thresholds: if belag { b.thresholds.clone() } else { Default::default() },
            feet: b.feet.clone(),
            walls: b.walls.clone(),
            windows: b.windows.clone(),
            types: b.types.clone(),
            volumes: b.volumes.clone(),
            network: b.network.clone(),
            sketches: if b.solids.is_empty() {
                Default::default()
            } else {
                b.sketches.clone()
            },
            solids: b.solids.clone(),
            cuts: b.cuts.clone(),
            site: b.site.clone(),
            decken: b.decken.clone(),
            fassaden: b.fassaden.clone(), // BIM-15
            glaswaende: b.glaswaende.clone(), // BIM-39
            blender: b.blender.sichtbare(), // CAD-12
            oeffnungen: b.oeffnungen.clone(),
            freiraeume: b.freiraeume.clone(), // DET-05
            ausbau: b.ausbau.clone(),
            tragwerk: b.tragwerk.clone(),
            solar: b.solar.clone(), // BIM-22
            dacheinbauten: b.dacheinbauten.clone(), // BIM-24
            vorbauten: b.vorbauten.clone(), // BIM-38
            dachsicherheit: b.dachsicherheit.clone(), // BIM-26
            hausgruppe: b.hausgruppe.clone(), // BIM-40
            flachdach: b.flachdach.clone(), // BIM-25
            // BIM-13: Nur Lage und Maße, die Regendaten braucht die Szene nicht.
            regenwasser: crate::regenwasser::Entwaesserung {
                rinnen: b.regenwasser.rinnen.clone(),
                fallrohre: b.regenwasser.fallrohre.clone(),
                ..Default::default()
            },
            teilebenen: b.teilebenen.clone(),
            erschliessung: b.erschliessung.clone(), // BIM-16
            achsen: b.achsen.clone(), // BIM-33
            hallenbau: b.hallenbau.clone(), // BIM-42
            balkone: b.balkone.clone(), // BIM-32
            aussenleitungen: b.aussenleitungen.clone(), // LAND-10
            durchbrueche: b.durchbrueche.clone(), // KOD-06
            keller: b.keller.clone(), // BIM-37
            schornsteine: b.schornsteine.clone(), // BIM-37
            fussbodenheizung: b.fussbodenheizung.clone(), // HEI-03
            ..Book::default()
        };
        Self {
            doc: p.current().clone(),
            book,
            sel: p.sel,
            shader_selection: false,
            gap: p.bau.gap,
            cap: p.bau.cap,
            single: p.view.single && p.book.house.is_some(),
            aus: None,
        }
    }
    fn for_view(p: &Plan, shader: bool) -> Self {
        let mut result = Self::new(p);
        if shader {
            result.sel = None;
            result.shader_selection = true;
        }
        result
    }
    fn matches(&self, p: &Plan) -> bool {
        let belag = raumbelag(&p.book);
        (self.shader_selection || self.sel == p.sel)
            && self.single == (p.view.single && p.book.house.is_some())
            && self.cap == p.bau.cap
            && self.gap == p.bau.gap
            && &self.doc == p.current()
            && self.book.house == p.book.house
            && self.book.feet == p.book.feet
            && self.book.walls == p.book.walls
            && self.book.windows == p.book.windows
            && self.book.types == p.book.types
            && self.book.volumes == p.book.volumes
            && self.book.network == p.book.network
            && self.book.solids == p.book.solids
            && self.book.cuts == p.book.cuts
            && (self.book.solids.is_empty() || self.book.sketches == p.book.sketches)
            && ((self.book.volumes.is_empty() && self.book.solids.is_empty() && self.book.blender.is_empty() && !self.book.network.has_pipes())
                || self.book.identity.same_levels(
                    &p.book.identity,
                    p.book.house.as_ref().map_or(1, |h| h.levels.len()),
                ))
            && self.book.site == p.book.site
            && self.book.decken == p.book.decken
            && self.book.fassaden == p.book.fassaden // BIM-15
            && self.book.glaswaende == p.book.glaswaende // BIM-39
            && self.book.blender.gleiche_ansicht(&p.book.blender) // CAD-12
            && self.book.oeffnungen == p.book.oeffnungen
            && self.book.freiraeume == p.book.freiraeume // DET-05
            && self.book.ausbau == p.book.ausbau
            && self.book.tragwerk == p.book.tragwerk
            && self.book.solar == p.book.solar // BIM-22
            && self.book.dacheinbauten == p.book.dacheinbauten // BIM-24
            && self.book.vorbauten == p.book.vorbauten // BIM-38
            && self.book.dachsicherheit == p.book.dachsicherheit // BIM-26
            && self.book.hausgruppe == p.book.hausgruppe // BIM-40
            && self.book.flachdach == p.book.flachdach // BIM-25
            && self.book.regenwasser.rinnen == p.book.regenwasser.rinnen // BIM-13
            && self.book.regenwasser.fallrohre == p.book.regenwasser.fallrohre
            && self.book.teilebenen == p.book.teilebenen
            && self.book.erschliessung == p.book.erschliessung // BIM-16
            && self.book.achsen == p.book.achsen // BIM-33
            && self.book.hallenbau == p.book.hallenbau // BIM-42
            && self.book.balkone == p.book.balkone // BIM-32
            && self.book.aussenleitungen == p.book.aussenleitungen // LAND-10
            && self.book.durchbrueche == p.book.durchbrueche // KOD-06
            && self.book.keller == p.book.keller // BIM-37
            && self.book.schornsteine == p.book.schornsteine // BIM-37
            && self.book.fussbodenheizung == p.book.fussbodenheizung // HEI-03
            && raumbelag(&self.book) == belag
            && (!belag
                || (self.book.rooms == p.book.rooms
                    && self.book.thresholds == p.book.thresholds
                    && self.book.identity == p.book.identity))
    }
    fn preview_worthwhile(&self) -> bool {
        if self.single {
            return false;
        }
        self.book.house.as_ref().is_some_and(|h| {
            self.doc.items.len() + h.levels.iter().map(|l| l.plan.items.len()).sum::<usize>()
                >= 60_000
        })
    }
    fn preview(&self, config: gpu::Config) -> Option<Arc<Prepared>> {
        let house = self.book.house.as_ref()?;
        let scene =
            super::erstbild::initial(&self.doc, house, self.sel, self.gap, self.cap, &self.book);
        let fast = Preview::projection(&scene);
        let gpu = Some(gpu::Model::new(&scene, &fast, config)?);
        Some(Arc::new(Prepared {
            scene,
            fast,
            gpu,
            cpu: Default::default(),
        }))
    }
    fn build(&self, config: Option<gpu::Config>) -> Prepared {
        let mut scene = if let Some(h) = self.book.house.as_ref().filter(|_| self.single) {
            super::storey_scene(
                &self.doc,
                h,
                self.sel,
                self.gap,
                false,
                &self.book,
                true,
                super::scene_at,
            )
        } else {
            prepare(&self.doc, &self.book, self.sel, self.gap, self.cap)
        };
        if let Some(id) = self.aus {
            scene.ohne_freie(id);
        }
        if !self.single {
            scene.add_umfeld(&self.doc, &self.book); // LAND-13
        }
        if let Some(config) = config {
            let fast = Preview::projection(&scene);
            if let Some(model) = gpu::Model::new(&scene, &fast, config) {
                return Prepared {
                    scene,
                    fast,
                    gpu: Some(model),
                    cpu: Default::default(),
                };
            }
        }
        let fast = Preview::new(&scene);
        Prepared {
            scene,
            fast,
            gpu: None,
            cpu: Default::default(),
        }
    }
}
struct Prepared {
    scene: Scene,
    fast: Preview,
    cpu: std::sync::OnceLock<Preview>,
    gpu: Option<Arc<gpu::Model>>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    epoch: u64,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: [f32; 2],
    size: [usize; 2],
    big: bool,
}
impl Frame {
    fn new(p: &Plan, epoch: u64, area: Vec2, big: bool) -> Self {
        let scale = if big {
            (1280. / area.x).min(1.35).min(1200. / area.y)
        } else {
            1.65_f32.min(1280. / area.x).min(1200. / area.y)
        };
        let size = [
            (area.x * scale).max(1.) as usize,
            (area.y * scale).max(1.) as usize,
        ];
        Self {
            epoch,
            yaw: p.view.yaw,
            pitch: p.view.pitch,
            zoom: if big { p.view.zoom } else { 1. },
            pan: if big { p.view.pan } else { [0.; 2] },
            size,
            big,
        }
    }
    fn paint(self, sc: &Prepared, quick: bool) -> ColorImage {
        let [w, h] = self.size;
        if quick {
            let k = (720. / w as f32).min(540. / h as f32).min(1.);
            let preview = if sc.gpu.is_none() {
                &sc.fast
            } else {
                sc.cpu.get_or_init(|| Preview::new(&sc.scene))
            };
            preview.render(
                self.yaw,
                self.pitch,
                (w as f32 * k).round().max(1.) as usize,
                (h as f32 * k).round().max(1.) as usize,
                self.zoom,
                self.pan,
            )
        } else {
            detail_image(&sc.scene, self.yaw, self.pitch, w, h, self.zoom, self.pan)
        }
    }
}
type Job<T> = Option<Receiver<T>>;
fn start<T: Send + 'static>(
    ctx: &Context,
    job: &mut Job<T>,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<(), ()> {
    let c = ctx.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("CAD-3D".into())
        .spawn(move || {
            if tx.send(f()).is_ok() {
                c.request_repaint();
            }
        })
        .map_err(|_| ())?;
    *job = Some(rx);
    Ok(())
}
fn poll<T>(job: &mut Job<T>) -> Result<Option<T>, ()> {
    let Some(rx) = job else { return Ok(None) };
    match rx.try_recv() {
        Ok(value) => {
            *job = None;
            Ok(Some(value))
        }
        Err(TryRecvError::Empty) => Ok(None),
        Err(TryRecvError::Disconnected) => {
            *job = None;
            Err(())
        }
    }
}
#[derive(Default)]
pub(crate) struct Viewport {
    source: Option<Arc<Source>>,
    delta: Option<crate::journal::SceneDelta>,
    epoch: u64,
    scene: Option<Arc<Prepared>>,
    build: Job<(u64, Arc<Prepared>)>,
    draft: Job<(u64, Option<Arc<Prepared>>)>,
    partial: bool,
    staged: bool,
    fast: Job<(Frame, ColorImage)>,
    full: Job<(Frame, ColorImage)>,
    desired: Option<Frame>,
    deadline: f64,
    shown: Option<(Frame, bool)>,
    image: Option<TextureHandle>,
    failed: bool,
    pub(crate) previews: u64,
    stats: Arc<gpu::Stats>,
    request: u64,
    cpu: bool,
    pub(in crate::raum) slice: schnitt::Slice,
    visual: gpu::kennung::Visual,
    click: Option<auswahl::Query>,
    speech: Option<auswahl::SpeechPick>,
    hit: Option<auswahl::Report>,
}
impl Viewport {
    pub(super) fn target_pixels(
        &self,
        p: &Plan,
        area: Vec2,
        scale: f32,
    ) -> Option<(f32, f32, f32)> {
        let sc = self.scene.as_ref()?;
        let f = self.desired?;
        let [w, h] = f.size;
        let mut cam = Camera::new(&sc.fast.camera_points, f.yaw, f.pitch, w, h);
        cam.adjust(w, h, f.zoom, f.pan);
        let at = cam.project(p.view.target?.position(p));
        let offset = Vec2::new(at.0 / w as f32 - 0.5, at.1 / h as f32 - 0.5) * area * scale;
        Some((
            offset.length(),
            cam.scale * area.x * scale / w as f32,
            f.zoom,
        ))
    }
    /// BIM-33: Bildpunkt eines Punkts im Plan mit seiner Höhe in Metern.
    pub(crate) fn bildpunkt(&self, p: &Plan, area: Rect, q: crate::kern::Pt, z: f64) -> Option<eframe::egui::Pos2> {
        let sc = self.scene.as_ref()?;
        let f = self.desired?;
        let [w, h] = f.size;
        let mut cam = Camera::new(&sc.fast.camera_points, f.yaw, f.pitch, w, h);
        cam.adjust(w, h, f.zoom, f.pan);
        let origin = super::fokus::origin(p.current(), &p.book);
        let at = cam.project(super::V::from(q - origin).z(z as f32));
        Some(area.min + area.size() * Vec2::new(at.0 / w as f32, at.1 / h as f32))
    }
    pub(super) fn detail_log(&self) -> [u64; 13] {
        self.stats.lod.lock().map(|v| *v).unwrap_or_default()
    }
    pub(crate) fn variable_detail(&self) -> bool {
        self.gpu_active() && self.detail_log()[12] != 0
    }
    pub(crate) fn full_detail(&self) -> bool {
        self.stats
            .complete
            .load(std::sync::atomic::Ordering::Relaxed)
    }
    pub(crate) fn set_detail(&self, full: bool) {
        self.stats
            .complete
            .store(full, std::sync::atomic::Ordering::Relaxed)
    }
    pub(super) fn amounts(&self) -> [u64; 9] {
        self.stats.amounts()
    }
    pub(super) fn submission(&self) -> [u64; 3] {
        use std::sync::atomic::Ordering::Relaxed;
        [
            self.stats.candidates.load(Relaxed),
            self.stats.submitted.load(Relaxed),
            self.stats.draws.load(Relaxed),
        ]
    }
    pub(super) fn watch(&self, id: u32) {
        self.stats.watch(id)
    }
    pub(super) fn marked(&self) -> Option<std::time::Instant> {
        self.stats.marked()
    }
    pub(super) fn begin_trace(&self) {
        self.stats.begin();
    }
    pub(super) fn end_trace(&self) -> Vec<std::time::Instant> {
        self.stats.end()
    }
    pub(crate) fn saved_frame(&self) -> Option<(f32, [f32; 2])> {
        self.desired.filter(|f| f.big).map(|f| (f.zoom, f.pan))
    }
    /// Dieselben residenten Puffer bis zur vollständigen Detailgeometrie
    /// weiterzeichnen. Beim ersten Fokussieren die fertige Szene abwarten.
    pub(super) fn from_cache(
        &mut self,
        c: &Context,
        p: &Plan,
        frame: Scene,
        model: Arc<gpu::Model>,
    ) {
        let Some(config) = gpu::config(c) else { return };
        if self.cpu {
            return;
        }
        self.invalidate();
        let mut source = Source::for_view(p, true);
        source.aus = self.slice.freies_bauteil(p);
        let source = Arc::new(source);
        let next = source.clone();
        let epoch = self.epoch;
        if start(c, &mut self.build, move || {
            (epoch, Arc::new(next.build(Some(config))))
        })
        .is_err()
        {
            return;
        }
        let mut fast = Preview::projection(&Scene::default());
        fast.camera_points = frame;
        self.source = Some(source);
        self.partial = true;
        self.staged = true;
        self.request = self.request.wrapping_add(1).max(1);
        self.scene = Some(Arc::new(Prepared {
            scene: Scene::default(),
            fast,
            gpu: Some(model),
            cpu: Default::default(),
        }));
    }
    pub(crate) fn slice_open(&self) -> bool {
        self.slice.open && self.gpu_active()
    }
    pub(crate) fn gpu_active(&self) -> bool {
        !self.cpu && !self.failed && self.scene.as_ref().is_some_and(|s| s.gpu.is_some())
    }
    pub(crate) fn gpu_frames(&self) -> u64 {
        self.stats.frames.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub(crate) fn gpu_uploads(&self) -> u64 {
        self.stats
            .uploads
            .load(std::sync::atomic::Ordering::Relaxed)
    }
    pub(crate) fn set_cpu(&mut self, cpu: bool) {
        if self.cpu != cpu {
            self.cpu = cpu;
            if self
                .source
                .as_ref()
                .is_some_and(|s| s.shader_selection == cpu)
            {
                self.invalidate()
            }
            self.cancel_click();
            self.shown = None;
            self.image = None;
            self.desired = None;
        }
    }
    pub(crate) fn cpu_requested(&self) -> bool {
        self.cpu
    }
    pub(crate) fn backend(&self, c: &Context) -> Option<&'static str> {
        let config = gpu::config(c)?;
        if self.scene.as_ref().is_some_and(|s| s.gpu.is_none()) {
            None
        } else if config.software {
            Some("WGPU · Software")
        } else {
            Some("GPU")
        }
    }
    #[cfg(test)]
    pub(crate) fn point_for_test(&self, area: Rect, q: [f32; 3]) -> eframe::egui::Pos2 {
        let sc = self.scene.as_ref().unwrap();
        let f = self.desired.unwrap();
        let [w, h] = f.size;
        let mut cam = Camera::new(&sc.scene, f.yaw, f.pitch, w, h);
        cam.adjust(w, h, f.zoom, f.pan);
        let pt = cam.project(super::V(q[0], q[1], q[2]));
        area.min + area.size() * Vec2::new(pt.0 / w as f32, pt.1 / h as f32)
    }
    pub(crate) fn pick(
        &self,
        p: &Plan,
        area: Rect,
        pos: eframe::egui::Pos2,
    ) -> Option<(usize, u32)> {
        self.surface(p,area,pos).and_then(super::Hit3d::element)
    }
    fn surface(&self,p:&Plan,area:Rect,pos:eframe::egui::Pos2)->Option<super::Hit3d>{
        let sc = self.scene.as_ref()?;
        let source = self.source.as_ref()?;
        if self.staged || !source.matches(p) || !area.contains(pos) {
            return None;
        }
        let f = self.desired?;
        if !f.big {
            return None;
        }
        let [w, h] = f.size;
        let points = if self.gpu_active() {
            &sc.fast.camera_points
        } else {
            &sc.scene
        };
        let mut camera = Camera::new(points, f.yaw, f.pitch, w, h);
        camera.adjust(w, h, f.zoom, f.pan);
        let point = (pos - area.min) / area.size();
        super::treffer::surface(
            p,
            &sc.scene,
            &camera,
            point.x * w as f32,
            point.y * h as f32,
            self.visual,
        )
    }
    pub(crate) fn callback(&self, area: Rect) -> Option<PaintCallback> {
        if !self.gpu_active() {
            return None;
        }
        let sc = self.scene.as_ref()?;
        let f = self.desired?;
        let [w, h] = f.size;
        let mut camera = Camera::new(&sc.fast.camera_points, f.yaw, f.pitch, w, h);
        camera.adjust(w, h, f.zoom, f.pan);
        Some(sc.gpu.as_ref()?.callback(
            area,
            &camera,
            f.size,
            self.stats.clone(),
            self.request,
            f.big,
            self.visual,
        ))
    }
    /// LAND-13 · Ebenen der Umgebung im gezeigten Bild.
    pub(crate) fn umfeld(&self) -> &[crate::grundstueck::umgebung::koerper::Ebenenbild] {
        match &self.scene {
            Some(s) => &s.scene.umfeldbild,
            None => &[],
        }
    }
    pub(crate) fn failed(&self) -> bool {
        self.failed
    }
    pub(crate) fn changed(&mut self, delta: Option<crate::journal::SceneDelta>) {
        if self.gpu_active()
            && !self.partial
            && !self.staged
            && self.delta.is_none()
            && delta.is_some()
        {
            self.delta = delta;
        } else {
            self.invalidate()
        }
    }
    pub(super) fn patches(&self) -> [u64; 3] {
        use std::sync::atomic::Ordering::Relaxed;
        [
            self.stats.updated.load(Relaxed),
            self.stats.slices.load(Relaxed),
            self.stats.bytes.load(Relaxed),
        ]
    }
    fn revise(&mut self, p: &Plan, edit: crate::journal::SceneDelta) -> Option<()> {
        if self.partial || self.staged || !self.gpu_active() || self.build.is_some() {
            return None;
        }
        let source = Arc::get_mut(self.source.as_mut()?)?;
        let i = edit.offset;
        if source.doc.items.get(i) != Some(&edit.before)
            || p.current().items.get(i) != Some(&edit.after)
        {
            return None;
        }
        // Die ebenso wichtigen Nebenbedingungen (Geometrie der übrigen Geschosse,
        // Typwechsel, Dach, Auswahltönung) müssen weiterhin exakt passen.
        source.doc.items[i] = edit.after.clone();
        if !source.matches(p) {
            return None;
        }
        let scene = Arc::get_mut(self.scene.as_mut()?)?;
        let update = super::aenderung::Change::build(
            &scene.scene,
            p.current(),
            &p.book,
            source.sel,
            p.bau.gap,
            &edit,
        )?;
        scene.gpu.as_ref()?.revise(&scene.scene, &update)?;
        update.replace(&mut scene.scene);
        scene.cpu = Default::default();
        self.epoch = self.epoch.wrapping_add(1);
        self.shown = None;
        self.image = None;
        self.desired = None;
        Some(())
    }
    pub(crate) fn invalidate(&mut self) {
        self.speech = None;
        self.cancel_click();
        self.delta = None;
        self.source = None;
        self.draft = None;
        self.partial = false;
        self.staged = false;
        self.scene = None;
        self.desired = None;
        self.shown = None;
        self.image = None;
        self.failed = false;
        self.epoch = self.epoch.wrapping_add(1);
    }
    pub(crate) fn initial_visible(&self) -> bool {
        self.partial
            && self.gpu_active()
            && self.request > 0
            && self
                .stats
                .painted
                .load(std::sync::atomic::Ordering::Acquire)
                == self.request
    }
    pub(crate) fn settled(&self) -> bool {
        if self.partial {
            return false;
        }
        if self.gpu_active() {
            return self.desired.is_some()
                && self.request != 0
                && self
                    .stats
                    .painted
                    .load(std::sync::atomic::Ordering::Acquire)
                    == self.request;
        }
        self.desired.is_some_and(|f| self.shown == Some((f, false)))
    }
    fn accept(&mut self, c: &Context, key: Frame, img: ColorImage, quick: bool) {
        let Some(target) = self.desired else { return };
        if key.epoch != target.epoch || key.size != target.size || key.big != target.big {
            return;
        }
        if quick {
            // Laufende Bewegung zeigen, aber nie ein passendes Zielbild verdrängen.
            if self.shown.is_some_and(|(k, _)| k == target) {
                return;
            }
            self.previews += 1;
        } else if key != target {
            return;
        }
        if let Some(texture) = &mut self.image {
            texture.set(img, Default::default())
        } else {
            self.image = Some(c.load_texture("Modell", img, Default::default()))
        }
        self.shown = Some((key, quick));
        if quick {
            self.stats.stamp();
        }
    }
    fn update(&mut self, c: &Context, p: &Plan, area: Vec2, big: bool) -> Result<(), ()> {
        let now = c.input(|i| i.time);
        if let Some(edit) = self.delta.take() {
            if self.revise(p, edit).is_none() {
                self.invalidate()
            }
        }
        let aus = self.slice.freies_bauteil(p); // BIM-48
        if !self.source.as_ref().is_some_and(|s| s.aus == aus && s.matches(p)) {
            self.invalidate();
            let mut source = Source::for_view(p, !self.cpu && gpu::config(c).is_some());
            source.aus = aus;
            self.source = Some(Arc::new(source));
        }
        super::messfenster::mark("Modellvergleich");
        if self.failed {
            return Err(());
        }
        if let Some((epoch, scene)) = poll(&mut self.build)? {
            if epoch == self.epoch {
                self.draft = None;
                self.partial = false;
                self.staged = false;
                self.request = self.request.wrapping_add(1).max(1);
                if scene.gpu.is_none() && self.source.as_ref().is_some_and(|s| s.shader_selection) {
                    // Oberhalb des Gerätelimits gehört die Farbe wieder zur CPU-Geometrie.
                    let mut source = Source::new(p);
                    source.aus = aus;
                    self.source = Some(Arc::new(source));
                    if p.sel.is_none() {
                        self.scene = Some(scene)
                    } else {
                        self.scene = None;
                        self.shown = None;
                        self.image = None;
                    }
                } else {
                    self.scene = Some(scene)
                }
            }
        } else if let Some((epoch, Some(scene))) = poll(&mut self.draft)? {
            if epoch == self.epoch && self.scene.is_none() && !self.cpu {
                self.partial = true;
                self.request = self.request.wrapping_add(1).max(1);
                self.scene = Some(scene);
            }
        }
        let mut target = Frame::new(p, self.epoch, area, big);
        if big {
            if let (Some(t), Some(sc)) = (p.view.target, self.scene.as_ref()) {
                (target.zoom, target.pan) = t.frame(p, &sc.fast.camera_points, target.size);
            }
        }
        self.synchronize(p, big);
        if self.desired != Some(target) {
            if self
                .desired
                .is_some_and(|k| k.big != big || k.size != target.size)
            {
                self.shown = None;
                self.image = None;
            }
            self.desired = Some(target);
            self.request = self.request.wrapping_add(1).max(1);
            self.deadline = now + if big { 0.14 } else { 0. };
        }
        if self.gpu_active() {
            // Bei Kamerabewegungen weder ein Vorschau- noch ein CPU-Detailbild rechnen.
            if self.initial_visible() {
                c.request_repaint_after(Duration::from_millis(32));
            } else if !self.settled() {
                c.request_repaint();
            }
            return Ok(());
        }
        // Keine Rasteraufträge für eine Zwischenstufe über den Wechsel zur
        // vollständigen Szene hinweg in der CPU-Warteschlange behalten.
        if self.partial {
            c.request_repaint_after(Duration::from_millis(32));
            return Ok(());
        }
        if let Some((f, img)) = poll(&mut self.full)? {
            self.accept(c, f, img, false);
        }
        if let Some((f, img)) = poll(&mut self.fast)? {
            self.accept(c, f, img, true);
        }
        if self.settled() {
            return Ok(());
        }
        if let Some(scene) = &self.scene {
            if big && self.fast.is_none() && !self.shown.is_some_and(|(f, _)| f == target) {
                let sc = scene.clone();
                start(c, &mut self.fast, move || (target, target.paint(&sc, true)))?;
            }
            if self.full.is_none() && now >= self.deadline {
                let sc = scene.clone();
                start(c, &mut self.full, move || {
                    (target, target.paint(&sc, false))
                })?;
            }
        } else if self.build.is_none() {
            let src = self.source.as_ref().unwrap().clone();
            let config = gpu::config(c).filter(|_| self.cpu || src.shader_selection);
            if let Some(config) = config.filter(|_| big && !self.cpu && src.preview_worthwhile()) {
                let draft = src.clone();
                start(c, &mut self.draft, move || {
                    (target.epoch, draft.preview(config))
                })?;
            }
            start(c, &mut self.build, move || {
                (target.epoch, Arc::new(src.build(config)))
            })?;
        }
        c.request_repaint_after(Duration::from_millis(40));
        Ok(())
    }
    pub(crate) fn texture(
        &mut self,
        c: &Context,
        p: &Plan,
        area: Vec2,
        big: bool,
    ) -> (Option<eframe::egui::TextureId>, Option<&'static str>) {
        if self.update(c, p, area, big).is_err() {
            self.failed = true;
        }
        if self.gpu_active() {
            return (
                None,
                if self.staged {
                    Some("Ansicht aktiv · Auswahl folgt mit Details")
                } else {
                    self.partial.then_some("Modell bedienbar · Details folgen")
                },
            );
        }
        let status = if self.failed {
            Some("3D nicht verfügbar · Doppelklick zum Wiederholen")
        } else if gpu::config(c).is_some() && self.scene.as_ref().is_some_and(|s| s.gpu.is_none()) {
            Some("CPU · Modell überschreitet das GPU-Pufferlimit")
        } else if self.settled() {
            None
        } else if self.image.is_none() {
            Some("3D wird aufgebaut …")
        } else if c.input(|i| i.time) < self.deadline {
            Some("Vorschau")
        } else {
            Some("Vorschau · Details werden berechnet")
        };
        (self.image.as_ref().map(TextureHandle::id), status)
    }
}
