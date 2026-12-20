//! Architekturvisualisierung. Bildaufträge lesen eine unveränderliche Kopie der
//! CAD-Geometrie. Der Sitzungsverlauf umfasst nur den Bildeindruck.
use crate::{
    app::{bold, txt, Plan, EDGE, INK, NAVY, PAPER, RED, SUB, TEAL, WHITE},
    lokal::Backend,
    raum::studio::{Scope, Source},
};
use bildkern::{Card, Image, Lens, Light, Model, Quality, Raster, Recipe, Route, Shot, Tree, R};
use eframe::egui::{self, vec2, Context, Ui};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
mod anstrich;
mod auftrag;
mod dialog;
mod gpu;
mod jobs;
mod probe;
mod standort;
pub(crate) use auftrag::recognizes;
use auftrag::Offer;
pub(crate) use gpu::install;
use jobs::{Job, Key, Output, Preview, Rendered, Scene};
pub(crate) use probe::{record, run, screen};

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub voice: bool,
    session: Option<Box<Session>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Camera,
    Finish,
    Agent,
    File,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Compare {
    Before,
    After,
    Split,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
struct Anchor {
    uid: String,
    revision: u64,
    epoch: u64,
    level: usize,
}
impl Anchor {
    fn read(p: &Plan) -> Self {
        Self {
            uid: p.book.meta.uid.clone(),
            revision: p.revision.current(),
            epoch: p.revision.epoch(),
            level: p.book.index(),
        }
    }
}
struct Session {
    anchor: Anchor,
    source: Arc<Source>,
    scope: Scope,
    recipe: Recipe,
    origin: Recipe,
    undo: Vec<Recipe>,
    redo: Vec<Recipe>,
    last_drag: Option<Recipe>,
    scene: Option<Arc<Scene>>,
    prepare: Option<Job<Arc<Scene>>>,
    preview: Preview,
    hardware: bool,
    output: Option<Output>,
    final_view: Option<Rendered>,
    final_mode: bool,
    exported: Option<PathBuf>,
    engine: Route,
    size: u32,
    samples: u32,
    detail: bool,
    fixed: bool,
    task: String,
    voice: bool,
    order: Option<Job<(Arc<Backend>, Offer)>>,
    offer: Option<Offer>,
    accepted: Option<Offer>,
    remote: crate::konto::massauftrag::Review,
    compare: Compare,
    split: f32,
    modified: Instant,
    area: egui::Rect,
    map_area: egui::Rect,
    finish: anstrich::Choice,
    map: Option<standort::Map>,
    drag: bool,
    side: bool,
    panel: Panel,
    stale: bool,
    error: String,
    info: String,
    close: bool,
    minimize: bool,
    confirm: bool,
    retry: bool,
    reload: bool,
    drop_result: bool,
}
impl Session {
    fn new(p: &Plan, instruction: &str) -> R<Self> {
        if p.proposal.is_some() || p.group.previewing() {
            return Err("Modellvorschlag zuerst übernehmen oder verwerfen.".into());
        }
        let source = Arc::new(Source::new(p)?);
        if source.doc.items.is_empty()
            && source.book.house.is_none()
            && source.book.solids.is_empty()
            && source.book.volumes.is_empty()
        {
            return Err("Für ein Bild zuerst eine Wand oder einen Baukörper zeichnen.".into());
        }
        let mut recipe = Recipe::default();
        if p.perspective {
            recipe.camera.yaw = (p.view.yaw.to_degrees() + 180.).rem_euclid(360.) - 180.;
            recipe.camera.pitch = p.view.pitch.to_degrees().clamp(0., 89.99);
        }
        let scope = if p.view.single && p.book.house.is_some() {
            Scope::Level
        } else if p.perspective && !p.bau.cap && p.book.house.is_some() {
            Scope::Open
        } else {
            Scope::House
        };
        source.setup(scope, &mut recipe);
        let ai = !instruction.is_empty();
        Ok(Self {
            anchor: Anchor::read(p),
            source,
            scope,
            recipe,
            origin: recipe,
            undo: vec![],
            redo: vec![],
            last_drag: None,
            scene: None,
            prepare: None,
            preview: Preview::default(),
            hardware: true,
            output: None,
            final_view: None,
            final_mode: false,
            exported: None,
            engine: Route::Gpu,
            size: 1920,
            samples: 24,
            detail: false,
            fixed: true,
            task: if instruction == "KI" {
                String::new()
            } else {
                instruction.into()
            },
            voice: false,
            order: None,
            offer: None,
            accepted: None,
            remote: Default::default(),
            compare: Compare::After,
            split: 0.5,
            modified: Instant::now(),
            area: egui::Rect::NOTHING,
            map_area: egui::Rect::NOTHING,
            finish: Default::default(),
            map: None,
            drag: false,
            side: ai,
            panel: if ai { Panel::Agent } else { Panel::Finish },
            stale: false,
            error: String::new(),
            info: String::new(),
            close: false,
            minimize: false,
            confirm: false,
            retry: true,
            reload: false,
            drop_result: false,
        })
    }
    fn landscape(&mut self) {
        if self.scope == Scope::House {
            self.recipe.paint.site = bildkern::licht::Site::Park;
            self.origin = self.recipe;
        }
    }
    fn uncommitted(&self) -> bool {
        self.order.is_some()
            || self.voice
            || self.remote.open()
            || self.offer.is_some()
            || self.output.is_some()
            || self
                .final_view
                .as_ref()
                .is_some_and(|im| im.saved.is_none())
    }
    fn check(&mut self, answer: R<()>) {
        match answer {
            Ok(()) => self.error.clear(),
            Err(e) => self.error = e,
        }
    }
    fn reset_scope(&mut self, scope: Scope) {
        self.finish = Default::default();
        self.recipe.paint.surfaces = Default::default();
        self.map = None;
        self.recipe.camera.foot = None;
        self.scope = scope;
        self.scene = None;
        self.final_view = None;
        self.exported = None;
        self.prepare = None;
        self.preview = Preview::default();
        self.retry = true;
        self.source.setup(scope, &mut self.recipe);
        self.recipe.camera.reset();
        if scope == Scope::House {
            self.recipe.camera.lens = Lens::Straight
        }
        self.origin = self.recipe;
        self.undo.clear();
        self.redo.clear();
        self.accepted = None;
        self.touch(false);
    }
    fn keep_before(&mut self) {
        if let Some(b) = &self.preview.latest {
            if b.key.recipe == self.recipe && b.key.q != Quality::Motion {
                self.preview.pinned = Some(jobs::Buffer {
                    key: b.key,
                    texture: b.texture.clone(),
                    ms: b.ms,
                    route: b.route,
                });
                return;
            }
        }
        self.preview.pinned = None;
    }
    fn touch(&mut self, drag: bool) {
        self.modified = Instant::now();
        self.drag = drag;
        self.error.clear();
        self.info.clear();
        self.final_mode = false;
        self.compare = Compare::After;
        self.preview.paused = false;
        self.preview.fail = None;
    }
    fn remember(&mut self, r: Recipe) {
        if self.undo.last() != Some(&r) {
            self.undo.push(r)
        }
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    fn edit(&mut self, before: Recipe, drag: bool) {
        if self
            .offer
            .as_ref()
            .is_some_and(|o| !o.contains(&self.recipe))
        {
            self.recipe = before;
            self.error =
                "Für diesen Auftrag ist nur die bestätigte Materialauswahl freigegeben.".into();
            return;
        }
        if self.recipe == before {
            return;
        }
        if let Err(e) = self.recipe.validate() {
            self.recipe = before;
            self.error = e;
            return;
        }
        if self
            .offer
            .as_ref()
            .is_some_and(|o| o.fixed && !auftrag::same_camera(&self.recipe, &o.before))
        {
            self.recipe = before;
            self.error = "Für diesen Vorschlag ist die Kamera gesperrt.".into();
            return;
        }
        if self.offer.is_none() {
            if drag {
                if self.last_drag.is_none() {
                    self.last_drag = Some(before);
                    self.remember(before);
                }
            } else {
                self.last_drag = None;
                self.remember(before)
            }
        }
        self.touch(drag)
    }
    fn history(&mut self, redo: bool) {
        if self.offer.is_some() {
            return;
        }
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(r) = from.pop() {
            to.push(self.recipe);
            self.recipe = r;
            if let Some(k) = self
                .finish
                .field
                .filter(|id| self.recipe.paint.surfaces.get(*id).is_some())
            {
                self.finish.band = self.recipe.paint.surfaces.band(k);
            }
            self.touch(false)
        }
    }
    fn decide(&mut self, accept: bool) -> R<()> {
        let proposal = self.offer.clone().ok_or("Kein Bildvorschlag.")?;
        if accept {
            if self.stale
                || self.task != proposal.task
                || self.finish.field != proposal.field
                || self.finish.band != proposal.band
                || !proposal.contains(&self.recipe)
                || proposal.fixed && !auftrag::same_camera(&self.recipe, &proposal.before)
            {
                return Err("Bildstand geändert. Bitte den Auftrag neu stellen.".into());
            }
            if proposal.field.is_some() {
                self.recipe.paint.surfaces.verify(&self.ready()?.tree)?;
            }
            self.recipe.validate()?;
            if self.recipe == proposal.before {
                return Err("Keine Änderungen übrig. Vorschlag verwerfen.".into());
            }
            self.remember(proposal.before);
            self.accepted = Some(proposal);
            self.info = "Bildänderungen übernommen. Das Gebäudemodell bleibt unverändert.".into();
        } else {
            self.recipe = proposal.before;
            self.info = "Vorschlag verworfen.".into();
        }
        self.offer = None;
        self.compare = Compare::After;
        self.final_mode = false;
        self.error.clear();
        self.side = false;
        self.preview.paused = false;
        Ok(())
    }
    fn output_key(&self) -> Key {
        Key {
            recipe: self.recipe,
            long: self.size,
            q: if self.detail {
                Quality::Detail
            } else {
                Quality::Still
            },
            hardware: self.engine == Route::Gpu,
        }
    }
    fn load(&mut self, path: &Path) -> R<()> {
        let card = Card::read(path)?;
        if !card.matches(&self.ready()?.m)? {
            return Err(
                "Dieses Bildrezept gehört zu einem anderen Gebäudestand oder Ausschnitt.".into(),
            );
        }
        self.remember(self.recipe);
        self.finish = Default::default();
        self.recipe = card.recipe;
        self.engine = if card.engine == Route::Gpu
            && self.scene.as_ref().is_none_or(|s| s.adapter.is_none())
        {
            Route::Cpu
        } else {
            card.engine
        };
        self.size = card.pixels[0].max(card.pixels[1]);
        self.detail = card.quality == Quality::Detail;
        if let Some(r) = card.cycles {
            self.samples = r.samples
        }
        self.touch(false);
        self.info = "Kamera, Materialien und Licht aus dem Bildrezept geladen.".into();
        Ok(())
    }
    fn update(&mut self, p: &mut Plan, c: &Context, visible: bool) {
        if self.anchor != Anchor::read(p) || p.proposal.is_some() {
            self.stale = true;
            self.order = None;
            self.remote.cancel();
            self.preview.halt();
        }
        self.finish(c);
        self.poll_agent(p, c);
        if !visible || self.stale {
            return;
        }
        let mut next = self.recipe;
        let loading = next.paint.site == bildkern::licht::Site::Park
            && self.scene.as_ref().is_none_or(|s| !s.m.has_site)
            && !self.preview.paused
            && !self.final_mode
            && !bildkern::umfeld::prepare();
        if loading {
            next.paint.site = bildkern::licht::Site::Grass;
            c.request_repaint_after(Duration::from_millis(60));
        }
        if self.retry {
            let s = self.source.clone();
            let scope = self.scope;
            let adapter = gpu::device(c);
            if adapter.is_none() {
                self.hardware = false;
                if self.engine == Route::Gpu {
                    self.engine = Route::Cpu
                }
            }
            self.retry = false;
            match Job::spawn(c, move |stop, _| {
                Scene::new(&s, scope, adapter, stop).map(Arc::new)
            }) {
                Ok(t) => self.prepare = Some(t),
                Err(e) => self.error = e,
            }
        }
        if let Some(res) = jobs::poll(&mut self.prepare, c) {
            match res {
                Ok(s) => self.scene = Some(s),
                Err(e) => self.error = e,
            }
        }
        if let Some(s) = self.scene.as_ref() {
            let elapsed = self.modified.elapsed();
            let moving = loading || self.drag && elapsed < Duration::from_millis(180);
            if elapsed > Duration::from_millis(210) {
                self.last_drag = None;
                self.drag = false
            }
            if moving {
                c.request_repaint_after(Duration::from_millis(46))
            }
            let long = if moving {
                if self.hardware {
                    512
                } else {
                    240
                }
            } else if self.hardware {
                1024
            } else {
                672
            };
            let q = if moving {
                Quality::Motion
            } else {
                Quality::Preview
            };
            if !self.final_mode || self.offer.is_some() {
                let key = Key {
                    recipe: next,
                    long,
                    q,
                    hardware: self.hardware,
                };
                self.preview.update(c, s, key);
                if self.preview.fail.as_ref().is_some_and(|(k, _)| k.hardware) {
                    self.hardware = false;
                    self.info =
                        "Vorschau läuft auf der CPU. Grafikkarte erneut unter Ausgabe anwählen."
                            .into();
                    c.request_repaint();
                }
            }
        }
    }
}
impl Editor {
    pub(crate) fn landscape(&mut self) {
        if let Some(q) = &mut self.session {
            q.landscape();
        }
    }
    pub(crate) fn pending(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.uncommitted())
    }
    #[cfg(test)]
    pub(crate) fn map_rect(&self) -> egui::Rect {
        self.session
            .as_ref()
            .map_or(egui::Rect::NOTHING, |s| s.map_area)
    }
    #[cfg(test)]
    pub(crate) fn probe_values(&self) -> (Recipe, egui::Rect, bool, bool) {
        let s = self.session.as_ref().unwrap();
        (s.recipe, s.area, s.offer.is_some(), s.final_mode)
    }
    #[cfg(test)]
    pub(crate) fn probe_offer(&mut self) {
        let s = self.session.as_mut().unwrap();
        let o = auftrag::fixture(&s.task, s.recipe).unwrap();
        s.receive(o).unwrap();
    }
    #[cfg(test)]
    pub(crate) fn point_on_image(&self, x: f32, y: f32, z: f32) -> egui::Pos2 {
        let s = self.session.as_ref().unwrap();
        let view = s.preview.latest.as_ref().unwrap();
        let shot = Shot::new(&s.ready().unwrap().m, s.recipe, view.key.long, view.key.q).unwrap();
        let [w, h, _, _] = shot.params.output;
        let space = s.area.shrink2(egui::vec2(0., 2.));
        let scale = (space.width() / w as f32).min(space.height() / h as f32);
        let [u, v, _] = shot.frame.project(bildkern::V(x, y, z)).unwrap();
        space.center() + egui::vec2((u - 0.5) * w as f32 * scale, (v - 0.5) * h as f32 * scale)
    }
    #[cfg(test)]
    pub(crate) fn probe_field(
        &self,
    ) -> (
        Option<u32>,
        Option<bildkern::fassade::Band>,
        usize,
        bool,
        bool,
    ) {
        let s = self.session.as_ref().unwrap();
        (
            s.finish.field,
            s.finish.band,
            s.finish.stencil.vertices(),
            s.finish.pick,
            s.finish.crop,
        )
    }
    pub(crate) fn busy(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.output.is_some())
    }
    pub(crate) fn settled(&self) -> bool {
        self.session.as_ref().is_some_and(|s| {
            s.output.is_none()
                && (!s.area.is_positive()
                    || s.panel != Panel::Finish
                    || s.finish.hide
                    || s.compare != Compare::After
                    || s.final_mode
                    || s.finish.stencil.work.is_none())
                && (s.preview.status(&s.recipe)
                    || s.final_mode
                    || !s.error.is_empty()
                    || s.preview.fail.is_some())
        })
    }
    pub(crate) fn transcript(&mut self, result: R<String>) {
        self.voice = false;
        if let Some(s) = self.session.as_mut() {
            s.voice = false;
            match result {
                Ok(t) => {
                    s.task = t;
                    s.info = "Bitte das Diktat vor dem Senden prüfen.".into()
                }
                Err(e) => s.error = e,
            }
        }
    }
}
impl Plan {
    pub(crate) fn open_studio(&mut self, t: &str) {
        let current = Anchor::read(self);
        if let Some(q) = self.studio.session.as_mut() {
            if q.anchor == current || q.uncommitted() {
                self.studio.open = true;
                q.preview.paused = false;
                if !t.is_empty() && !q.uncommitted() {
                    q.task = if t == "KI" { String::new() } else { t.into() };
                    q.panel = Panel::Agent;
                    q.side = true
                }
                return;
            }
        }
        match Session::new(self, t) {
            Ok(q) => {
                self.studio = Editor {
                    open: true,
                    voice: false,
                    session: Some(Box::new(q)),
                }
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn atelier_ui(&mut self, c: &Context) {
        let Some(mut q) = self.studio.session.take() else {
            return;
        };
        q.update(self, c, self.studio.open);
        if self.studio.open {
            q.show(self, c)
        }
        if q.close {
            if q.voice {
                self.dictation = None
            }
            self.studio = Editor::default();
        } else {
            if q.minimize {
                self.studio.open = false;
                q.minimize = false;
                q.preview.halt()
            }
            self.studio.voice = q.voice;
            self.studio.session = Some(q);
        }
    }
}
