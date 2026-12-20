use super::{
    modell::Receipt,
    skizze::{Handle, Sketch, Tool},
    *,
};
use crate::{
    app::{bold, txt, EDGE, INK, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::{
    self, vec2, Align, Button, Color32, Context, Id, Key, Label, Layout, Modal, ScrollArea,
    TextEdit, Ui,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::{Duration, Instant};
mod ansicht;
pub(in crate::profil) mod ausformung;
mod masse;
mod werte;
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub voice: bool,
    pub(super) pad: Option<Box<Pad>>,
}
#[derive(Clone, PartialEq)]
pub(super) struct Snapshot {
    pub sketch: Sketch,
    pub title: String,
    pub floor: String,
    pub z: f64,
    pub source: Option<auftrag::Origin>,
}
impl Snapshot {
    pub(super) fn candidate(&self) -> R<Drawing> {
        self.sketch.result().map_err(cause)?;
        Ok(Drawing {
            shape: self
                .sketch
                .geom
                .clone()
                .ok_or("Erst die Kontur zeichnen.")?,
            title: self.title.trim().into(),
            floor: self.floor.clone(),
            z: self.z,
            source: self.source.clone(),
        })
    }
}
enum Pending {
    New,
    Choose(String),
    Example,
    Discard,
}
struct Job {
    rx: mpsc::Receiver<R<(Arc<crate::lokal::Backend>, auftrag::Origin)>>,
    stop: Arc<AtomicBool>,
    start: Instant,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
#[derive(Default, Clone)]
struct Coordinates {
    handle: Option<Handle>,
    old: Point,
    x: String,
    y: String,
}
impl Coordinates {
    fn new(h: Handle, old: Point) -> Self {
        Self {
            handle: Some(h),
            old,
            x: mm(old.x),
            y: mm(old.y),
        }
    }
    fn dirty(&self) -> bool {
        self.handle.is_some() && (self.x != mm(self.old.x) || self.y != mm(self.old.y))
    }
    fn values(&self) -> R<Point> {
        let read = |s: &str, t| {
            if self.handle.is_some() && s == mm(t) {
                Ok(t)
            } else {
                number(s)
            }
        };
        Ok(p(read(&self.x, self.old.x)?, read(&self.y, self.old.y)?))
    }
}
pub(super) struct Pad {
    uid: String,
    revision: u64,
    level: usize,
    key: Option<String>,
    old: Option<Drawing>,
    pub state: Snapshot,
    back: Vec<Snapshot>,
    future: Vec<Snapshot>,
    pub view: super::zeichnung::View,
    pub result: std::result::Result<Measure, Issue>,
    pub check: Option<Receipt>,
    pub error: String,
    pub info: String,
    pub side: bool,
    pub prompt: bool,
    pub text: String,
    pub voice: bool,
    job: Option<Job>,
    replace: Option<Pending>,
    pub offer: Option<auftrag::Origin>,
    next: Coordinates,
    fields: Vec<Coordinates>,
    pub expired: bool,
    pub drag: Option<(Index, Handle, Snapshot)>,
    pub moving: bool,
    pub narrow: bool,
    pub close: bool,
    pub pointer: String,
    pub aim: zeichnung::praezision::Aim,
    pub sheet: Option<masse::Sheet>,
    pub last_mode: mass::Mode,
    pub direction: String,
    pub trim: ausformung::Edit,
}
impl Pad {
    pub(super) fn new(plan: &Plan, key: Option<&str>) -> R<Self> {
        let level = plan.book.index();
        let floor = plan.book.identity.part("storey", level);
        let old = if let Some(id) = key {
            Some(
                plan.book
                    .sketches
                    .0
                    .get(id)
                    .ok_or("Profil nicht gefunden.")?
                    .clone(),
            )
        } else {
            None
        };
        let state = if let Some(a) = &old {
            if a.floor != floor {
                return Err("Das Profil liegt auf einem anderen Geschoss.".into());
            }
            Snapshot {
                sketch: Sketch::existing(a.shape.clone()),
                title: a.title.clone(),
                z: a.z,
                floor,
                source: a.source.clone(),
            }
        } else {
            Snapshot {
                sketch: Sketch::default(),
                title: format!("Profil {}", plan.book.sketches.0.len() + 1),
                z: 0.,
                floor,
                source: None,
            }
        };
        let mut v = Self {
            uid: plan.book.meta.uid.clone(),
            revision: plan.revision.current(),
            level,
            key: key.map(str::to_owned),
            old,
            state,
            back: vec![],
            future: vec![],
            view: Default::default(),
            result: Err(Issue::new(Problem::Empty)),
            check: None,
            error: String::new(),
            info: String::new(),
            side: false,
            prompt: false,
            text: String::new(),
            voice: false,
            job: None,
            replace: None,
            offer: None,
            next: Default::default(),
            fields: vec![],
            expired: false,
            drag: None,
            moving: false,
            narrow: false,
            close: false,
            pointer: String::new(),
            aim: Default::default(),
            sheet: None,
            last_mode: mass::Mode::Polar,
            direction: String::new(),
            trim: Default::default(),
        };
        v.refresh();
        Ok(v)
    }
    pub(super) fn fields_dirty(&self) -> bool {
        self.uncommitted()
    }
    pub(super) fn key_value(&self) -> Option<&str> {
        self.key.as_deref()
    }
    fn uncommitted(&self) -> bool {
        self.fields.iter().any(Coordinates::dirty)
    }
    fn guard(&self) -> R<()> {
        if self.sheet.is_some() {
            return Err("Zuerst die Maßzeile abschließen oder abbrechen.".into());
        }
        if self.uncommitted() {
            return Err("Geänderte Koordinaten zuerst anwenden oder zurücksetzen.".into());
        }
        if self.expired {
            return Err("Modell inzwischen geändert. Werkzeug schließen und erneut öffnen.".into());
        }
        Ok(())
    }
    fn dirty(&self) -> bool {
        if self.trim.active
            || self.sheet.is_some()
            || self.uncommitted()
            || !self.state.sketch.pending.is_empty()
        {
            return true;
        }
        if let Some(q) = &self.old {
            self.state.title != q.title
                || self.state.floor != q.floor
                || self.state.z != q.z
                || self.state.sketch.geom.as_ref() != Some(&q.shape)
                || self.state.source != q.source
        } else {
            self.state.sketch.geom.is_some()
        }
    }
    pub(super) fn refresh(&mut self) {
        if self.state.sketch.selected.is_none() || self.state.sketch.tool != Tool::Select {
            self.trim.active = false
        }
        self.result = self.state.sketch.result();
        self.fields = self
            .state
            .sketch
            .selected
            .map(|i| {
                self.state
                    .sketch
                    .handles(i)
                    .into_iter()
                    .map(|(h, q)| Coordinates::new(h, q))
                    .collect()
            })
            .unwrap_or_default();
        self.error.clear();
        self.info.clear();
    }
    pub(super) fn remember(&mut self, before: Snapshot) {
        if before != self.state {
            if self.back.len() >= 64 {
                self.back.remove(0);
            }
            self.back.push(before);
            self.future.clear();
        }
        self.refresh()
    }
    pub(super) fn edit(&mut self, apply: impl FnOnce(&mut Sketch) -> R<()>) -> bool {
        if let Err(m) = self.guard() {
            self.error = m;
            return false;
        }
        let before = self.state.clone();
        match apply(&mut self.state.sketch) {
            Ok(()) => {
                self.remember(before);
                true
            }
            Err(e) => {
                self.state = before;
                self.error = e;
                false
            }
        }
    }
    fn step(&mut self, redo: bool) {
        if let Err(e) = self.guard() {
            self.error = e;
            return;
        }
        let (from, to) = if redo {
            (&mut self.future, &mut self.back)
        } else {
            (&mut self.back, &mut self.future)
        };
        if let Some(q) = from.pop() {
            to.push(std::mem::replace(&mut self.state, q));
            self.refresh()
        }
    }
    pub(super) fn prepare(&mut self, plan: &Plan, remove: bool) -> R<()> {
        if self.trim.active {
            return Err("Zuerst die Kantenbearbeitung anwenden oder schließen.".into());
        }
        self.guard()?;
        if self.job.is_some() || self.voice || self.offer.is_some() {
            return Err("Zuerst den offenen Auftrag abschließen.".into());
        }
        if self.uid != plan.book.meta.uid
            || self.revision != plan.revision.current()
            || self.level != plan.book.index()
        {
            self.expired = true;
            self.guard()?
        }
        let after = if remove {
            None
        } else {
            Some(self.state.candidate()?)
        };
        let r = Receipt::preview(plan, self.key.as_deref(), after)?;
        if r.before != self.old {
            return Err("Das Ergebnis kann nicht mehr sicher zugeordnet werden.".into());
        }
        self.check = Some(r);
        self.side = self.narrow;
        self.error.clear();
        self.prompt = false;
        self.info.clear();
        self.view.fit = true;
        Ok(())
    }
    pub(super) fn load_example(&mut self) {
        self.state.sketch = Sketch::existing(niche());
        self.state.sketch.select(Some(Index::new(0, 5)));
        self.state.source = None;
        self.state.title = "Altbaunische".into();
        self.view.fit = true;
        self.view.background = false;
        self.refresh();
    }
    fn switch(&mut self, plan: &Plan, p: Pending) {
        if matches!(p, Pending::Discard) {
            self.close = true;
            return;
        }
        let k = if let Pending::Choose(id) = &p {
            Some(id.as_str())
        } else {
            None
        };
        match Self::new(plan, k) {
            Ok(mut form) => {
                if matches!(p, Pending::Example) {
                    form.load_example()
                }
                *self = form
            }
            Err(e) => self.error = e,
        }
    }
    fn ask(&mut self, plan: &Plan, p: Pending) {
        if self.voice || self.job.is_some() {
            self.error = "Erst den laufenden Auftrag beenden.".into();
            return;
        }
        if self.dirty() {
            self.replace = Some(p)
        } else {
            self.switch(plan, p)
        }
    }
    fn run(&mut self, plan: &Plan, ctx: &Context) {
        if let Err(e) = auftrag::request(&self.text, "local") {
            self.error = e;
            return;
        }
        let context = ctx.clone();
        let text = self.text.clone();
        let server = plan.server.clone();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        self.error.clear();
        self.info.clear();
        self.offer = None;
        self.job = Some(Job {
            rx,
            stop,
            start: Instant::now(),
        });
        std::thread::spawn(move || {
            let result = auftrag::local(server, text, &cancelled);
            let _ = tx.send(result);
            context.request_repaint()
        });
    }
    fn poll(&mut self, plan: &mut Plan, c: &Context) {
        self.expired = self.expired
            || self.uid != plan.book.meta.uid
            || self.revision != plan.revision.current()
            || self.level != plan.book.index();
        let Some(j) = self.job.as_ref() else { return };
        let r = match j.rx.try_recv() {
            Ok(q) => q,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Lokaler Auftrag wurde unterbrochen.".into())
            }
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(150));
                return;
            }
        };
        self.job = None;
        match r {
            Ok((b, v)) if v.task == self.text && !self.expired => {
                plan.server = Some(b);
                self.offer = Some(v);
                self.view.fit = true;
                self.prompt = true;
                self.side = true;
                self.error.clear()
            }
            Ok(_) => self.error = "Auftrag oder Zeichnung geändert. Antwort verworfen.".into(),
            Err(m) => self.error = m,
        }
    }
    pub(super) fn accept_offer(&mut self) -> R<()> {
        self.guard()?;
        let source = self.offer.as_ref().ok_or("Kein Angebot.")?;
        source.validate()?;
        let g = source.recipe.profile()?;
        let z = source.recipe.placement.map(|p| p.z);
        let state = self.state.clone();
        self.state.sketch = Sketch::existing(g);
        if let Some(z) = z {
            self.state.z = z
        }
        self.state.source = self.offer.take();
        self.prompt = false;
        self.side = false;
        self.view.fit = true;
        self.remember(state);
        Ok(())
    }
}
impl Editor {
    pub(crate) fn pending(&self) -> bool {
        self.open
            && self.pad.as_ref().is_some_and(|v| {
                v.dirty()
                    || v.job.is_some()
                    || v.offer.is_some()
                    || v.voice
                    || v.check.is_some()
                    || !v.text.trim().is_empty()
            })
    }
    pub(crate) fn transcript(&mut self, r: R<String>) {
        self.voice = false;
        if let Some(v) = &mut self.pad {
            v.voice = false;
            v.offer = None;
            match r {
                Ok(t) => {
                    if !v.text.trim().is_empty() {
                        v.text.push(' ')
                    }
                    v.text.push_str(&t);
                    v.info = "Diktat prüfen und Auswertung wählen.".into()
                }
                Err(e) => v.error = e,
            }
        }
    }
}
impl Plan {
    pub(crate) fn open_profiles(&mut self, task: &str) {
        if self.proposal.is_some()
            || self.job.is_some()
            || self.group_active()
            || self.drag.is_some()
            || self.bau.inputs.is_some()
            || self
                .edit
                .as_ref()
                .is_some_and(|i| crate::app::find(&self.doc, i.id) != Some(i))
        {
            self.note("Die laufende Bearbeitung zuerst abschließen.", true);
            return;
        }
        let floor = self.book.identity.part("storey", self.book.index());
        let chosen = if task.is_empty() {
            self.book
                .sketches
                .0
                .iter()
                .rev()
                .find(|(_, d)| d.floor == floor)
                .map(|(id, _)| id.as_str())
        } else {
            None
        };
        match Pad::new(self, chosen) {
            Ok(mut pad) => {
                if !task.is_empty() {
                    pad.prompt = true;
                    pad.text = task.into();
                    pad.side = true;
                    match auftrag::direct(task) {
                        Ok(v) => pad.offer = Some(v),
                        Err(m) => pad.error = m,
                    }
                }
                self.profiler = Editor {
                    open: true,
                    pad: Some(Box::new(pad)),
                    voice: false,
                };
            }
            Err(m) => self.note(m, true),
        }
    }
    pub(crate) fn preview_profile_change(&mut self, key: &str, r: Receipt) -> R<()> {
        let mut pad = Pad::new(self, Some(key))?;
        let d = r.after.as_ref().ok_or("Das geänderte Profil fehlt.")?;
        pad.state.sketch = Sketch::existing(d.shape.clone());
        pad.state.title = d.title.clone();
        pad.view.background = false;
        pad.refresh();
        pad.prepare(self, false)?;
        if pad.check.as_ref().is_none_or(|q| q.effects != r.effects) {
            return Err("Änderungsfolgen abweichend.".into());
        }
        pad.side = true;
        self.profiler = Editor {
            open: true,
            pad: Some(Box::new(pad)),
            voice: false,
        };
        Ok(())
    }
    pub(crate) fn open_profile_by_key(&mut self, key: Option<&str>) {
        match Pad::new(self, key) {
            Ok(pad) => {
                self.profiler = Editor {
                    open: true,
                    pad: Some(Box::new(pad)),
                    voice: false,
                }
            }
            Err(m) => self.note(m, true),
        }
    }
    pub(crate) fn profiles_ui(&mut self, c: &Context) {
        let Some(mut pad) = self.profiler.pad.take() else {
            self.profiler.open = false;
            return;
        };
        pad.poll(self, c);
        pad.show(c, self);
        if pad.close {
            if pad.voice {
                self.dictation = None
            }
            self.profiler = Default::default()
        } else {
            self.profiler.voice = pad.voice;
            self.profiler.pad = Some(pad);
        }
    }
}
