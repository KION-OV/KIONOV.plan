//! Gemeinsamer Arbeitsstand für manuelles Zeichnen und KI-Maße.
//! Erst die bestätigte Vorschau ändert das Projekt.
use super::auftrag::Order;
use super::*;
use crate::app::Plan;
use crate::konto::massauftrag::{Packet, Review as Consent};
use crate::{
    app::{bold, txt, EDGE, NAVY, RED, SUB, TEAL, WHITE},
    detail_ui::button,
};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Button, Color32, Context, DragValue, Id, Label, Layout, Modal,
    Rect, ScrollArea, Sense, Stroke, TextEdit, Ui,
};
use egui::{FontId, Painter, Pos2, StrokeKind, Vec2};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::{Duration, Instant};
mod eingabe;
mod fenster;
mod pruefen;
mod zeichnung;
fn title(ui: &mut Ui, t: &str) {
    ui.add_space(3.);
    ui.label(bold(t, 15.));
}
fn hint(ui: &mut Ui, s: impl Into<String>) {
    ui.label(txt(s.into()).size(13.).color(SUB));
}
fn mm(q: f64) -> String {
    let n = q * 1000.;
    if (n - n.round()).abs() < 1e-5 {
        format!("{n:.0} mm")
    } else {
        format!("{n:.2} mm").replace('.', ",")
    }
}
fn vol(q: f64) -> String {
    format!("{q:.4} m³").replace('.', ",")
}
fn height(q: f64) -> String {
    format!("{q:+.3} m").replace('.', ",")
}
fn xy(p: Pt) -> String {
    format!("({:.3} / {:.3})", p.x, p.y).replace('.', ",")
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub voice: bool,
    pub(super) pad: Option<Box<Pad>>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Draw,
    Measures,
    Agent,
}
struct Job {
    rx: mpsc::Receiver<R<(Arc<crate::lokal::Backend>, Order)>>,
    cancel: Arc<AtomicBool>,
    begin: Instant,
    expected: Work,
    selected: Option<usize>,
    task: String,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum View {
    Plan,
    Section,
    Long,
    Sheet,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tool {
    Move,
    Plate,
    Strip,
    Tie,
    Pad,
    Axis,
}
#[derive(Clone, Copy, Debug)]
enum Grip {
    Head,
    End,
    Center,
    Step(usize),
}
#[derive(Clone, Debug)]
struct Handle {
    kind: Grip,
    original: Footing,
    from: Pt,
}
#[derive(Clone, PartialEq)]
struct Save {
    draft: Work,
    base: Base,
    selected: Option<usize>,
    orders: Vec<Order>,
}
pub(super) struct Pad {
    original: Work,
    pub draft: Work,
    pub backing: Book,
    pub base: Base,
    pub selected: Option<usize>,
    pub orders: Vec<Order>,
    tab: usize,
    pub view: View,
    pub page: Page,
    pub tool: Tool,
    pub first: Option<Pt>,
    mouse: Option<Pt>,
    pub zoom: f32,
    pan: Vec2,
    fit: Option<(Pt, f32, Vec2)>,
    drag: Option<Handle>,
    undo: Vec<Save>,
    redo: Vec<Save>,
    last: Option<Save>,
    pub receipt: Option<Preview>,
    pub previous: bool,
    pub task: String,
    job: Option<Job>,
    remote: Consent,
    pub offer: Option<Order>,
    pub error: String,
    pub info: String,
    stale: bool,
    pub close: bool,
    pub side: bool,
    narrow: bool,
    pub voice: bool,
    pending: bool,
    top: bool,
    pub plate_depth: f64,
    pub offset: f64,
    guide: bool,
    pub focus: Option<Pos2>,
}
impl Pad {
    pub fn new(p: &Plan, t: &str) -> R<Self> {
        vorgang::ready(p)?;
        let draft = Work::new(p);
        let selected = draft
            .data
            .items
            .iter()
            .position(|q| q.tie.as_ref().is_some_and(|w| Some(w.number) == p.sel))
            .or_else(|| {
                draft.data.items.iter().position(|q| {
                    q.base
                        .resolve(&p.book)
                        .is_ok_and(|d| d.level == p.book.index())
                })
            })
            .or_else(|| (!draft.data.items.is_empty()).then_some(0));
        let base = selected
            .map(|i| draft.data.items[i].base.clone())
            .or_else(|| draft.data.bases.first().cloned())
            .or_else(|| {
                choices(&p.book)
                    .into_iter()
                    .find(|u| u.is_plate() && u.level == p.book.index())
                    .map(|r| r.key)
            })
            .unwrap_or_else(|| Base::storey(&p.book, p.book.index()));
        base.resolve(&p.book)?;
        let voiced = !t.trim().is_empty();
        Ok(Self {
            original: draft.clone(),
            draft,
            selected,
            base,
            backing: p.book.clone(),
            orders: vec![],
            tab: 0,
            view: View::Plan,
            page: if voiced { Page::Agent } else { Page::Draw },
            tool: Tool::Move,
            first: None,
            mouse: None,
            zoom: 1.,
            pan: Vec2::ZERO,
            fit: None,
            drag: None,
            undo: vec![],
            redo: vec![],
            last: None,
            receipt: None,
            previous: false,
            task: t.to_owned(),
            job: None,
            remote: Default::default(),
            offer: None,
            error: String::new(),
            info: String::new(),
            stale: false,
            close: false,
            side: voiced,
            narrow: false,
            voice: false,
            pending: false,
            top: true,
            plate_depth: 0.25,
            offset: 0.,
            guide: true,
            focus: None,
        })
    }
    fn save(&self) -> Save {
        Save {
            draft: self.draft.clone(),
            selected: self.selected,
            base: self.base.clone(),
            orders: self.orders.clone(),
        }
    }
    fn reset_camera(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.fit = None
    }
    fn locked(&self) -> bool {
        self.voice || self.remote.open() || self.job.is_some()
    }
    fn editable(&self) -> bool {
        !self.locked()
            && !self.stale
            && self.receipt.is_none()
            && !self.pending
            && self.offer.is_none()
    }
    fn dirty(&self) -> bool {
        self.locked() || self.offer.is_some() || self.draft != self.original
    }
    fn clear(&mut self) {
        self.error.clear();
        self.info.clear()
    }
    fn reset_touch(&mut self) {
        self.tool = Tool::Move;
        self.first = None;
        self.drag = None;
        self.mouse = None
    }
    pub(super) fn choose(&mut self, ix: usize) {
        if let Some(q) = self.draft.data.items.get(ix) {
            self.base = q.base.clone();
            self.selected = Some(ix);
            self.drag = None;
            self.clear();
            self.top = true;
        }
    }
    fn restore(&mut self, p: &Plan, forward: bool) {
        if !self.editable() {
            return;
        }
        self.record(false);
        if let Some(r) = if forward {
            self.redo.pop()
        } else {
            self.undo.pop()
        } {
            let now = self.save();
            if forward {
                self.undo.push(now)
            } else {
                self.redo.push(now)
            }
            self.draft = r.draft;
            self.selected = r.selected;
            self.base = r.base;
            self.orders = r.orders;
            self.refresh(p);
            self.reset_touch();
            self.clear();
            self.top = true;
            if self.selected.is_none() {
                self.page = Page::Draw;
                if self.view == View::Long || self.draft.data.is_empty() {
                    self.view = View::Plan
                }
            }
        }
    }
    fn refresh(&mut self, p: &Plan) {
        self.backing
            .volumes
            .bodies
            .truncate(p.book.volumes.bodies.len());
        self.backing
            .volumes
            .bodies
            .extend(self.draft.plates.iter().cloned());
        if self.base.resolve(&self.backing).is_err() {
            self.base = Base::storey(&p.book, p.book.index())
        }
        self.reset_camera();
    }
    // Ein Ziehen oder eine numerische Eingabe bildet genau einen Schritt.
    fn record(&mut self, held: bool) {
        if held {
            return;
        }
        if let Some(v) = self.last.take() {
            if self.draft != v.draft {
                self.undo.push(v);
                self.redo.clear();
                if self.undo.len() > 48 {
                    self.undo.remove(0);
                }
            }
        }
    }
    fn active(&self) -> R<&Footing> {
        self.selected
            .and_then(|i| self.draft.data.items.get(i))
            .ok_or_else(|| "Zuerst ein Fundament wählen oder zeichnen.".into())
    }
    pub(super) fn receive(&mut self, q: Order) -> R<()> {
        if !self.editable() || self.active()? != &q.before || self.task != q.task {
            return Err("Das Fundament oder der Auftrag hat sich geändert.".into());
        }
        q.validate()?;
        self.clear();
        self.offer = Some(q);
        self.top = true;
        self.side = true;
        self.previous = false;
        self.view = View::Long;
        self.reset_touch();
        Ok(())
    }
    pub fn accept(&mut self) -> R<()> {
        let order = self.offer.as_ref().ok_or("Kein Vorschlag.")?;
        let ix = self.selected.ok_or("Kein Fundament gewählt.")?;
        order.apply(
            self.draft
                .data
                .items
                .get_mut(ix)
                .ok_or("Fundament fehlt.")?,
        )?;
        self.orders.retain(|v| v.after.id != order.after.id);
        self.orders.push(order.clone());
        self.offer = None;
        self.previous = false;
        self.page = Page::Measures;
        self.clear();
        self.info = "Maße im Entwurf. Vor der Übernahme prüfen.".into();
        self.top = true;
        Ok(())
    }
    pub fn review(&mut self, p: &Plan) -> R<()> {
        if !self.editable() {
            return Err("Entwurf vor der Prüfung abschließen.".into());
        }
        let result = self.draft.prepare(p)?;
        self.clear();
        self.receipt = Some(result);
        self.reset_touch();
        self.previous = false;
        self.side = true;
        self.top = true;
        Ok(())
    }
    fn visible(&self) -> std::borrow::Cow<'_, Set> {
        if self.previous && self.receipt.is_some() {
            return std::borrow::Cow::Borrowed(&self.original.data);
        }
        if !self.previous {
            if let (Some(v), Some(i)) = (&self.offer, self.selected) {
                let mut out = self.draft.data.clone();
                if let Some(f) = out.items.get_mut(i) {
                    *f = v.after.clone();
                }
                return std::borrow::Cow::Owned(out);
            }
        }
        std::borrow::Cow::Borrowed(&self.draft.data)
    }
    fn visible_id(&self, set: &Set) -> Option<usize> {
        let id = &self.active().ok()?.id;
        set.items.iter().position(|v| &v.id == id)
    }
    fn packet(&self, p: &Plan) -> R<Packet> {
        if self.voice
            || self.job.is_some()
            || self.offer.is_some()
            || self.page != Page::Agent
            || !self.draft.matches(p)
        {
            return Err("Kein aktueller Auftrag.".into());
        }
        let mark =
            serde_json::to_string(&(&self.draft, self.selected)).map_err(|e| e.to_string())?;
        Packet::from_numbers(&auftrag::request(&self.task, "auswahl")?, mark)
    }
    fn local(&mut self, p: &Plan, c: &Context) -> R<()> {
        if !self.editable() || !self.draft.matches(p) {
            return Err("Auftrag nicht bereit.".into());
        }
        auftrag::request(&self.task, "local")?;
        let (tx, rx) = mpsc::channel();
        let server = p.server.clone();
        let task = self.task.clone();
        let config = self.active()?.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancelled = cancel.clone();
        let ctx = c.clone();
        std::thread::Builder::new()
            .name("KIONOV · Gründungsauftrag".into())
            .spawn(move || {
                let result = auftrag::local(server, task, config, &cancelled);
                let _ = tx.send(result);
                ctx.request_repaint()
            })
            .map_err(|e| e.to_string())?;
        self.clear();
        self.job = Some(Job {
            rx,
            cancel,
            begin: Instant::now(),
            expected: self.draft.clone(),
            selected: self.selected,
            task: self.task.clone(),
        });
        Ok(())
    }
    fn poll(&mut self, p: &mut Plan, c: &Context) {
        self.stale = !self.draft.matches(p);
        if self.stale {
            self.job = None;
            self.offer = None;
            self.receipt = None;
            self.remote.cancel();
            self.error = "Geänderter Projektstand. Gründung neu öffnen.".into();
            return;
        }
        if self.remote.open() {
            let q = self.packet(p);
            if let Some(r) = self.remote.poll(&p.konto, q, c) {
                let result = r
                    .and_then(|(name, data)| {
                        auftrag::answer(&self.task, name, &data, self.active()?.clone())
                    })
                    .and_then(|o| self.receive(o));
                if let Err(e) = result {
                    self.error = e
                }
            }
            return;
        }
        let Some(j) = &self.job else { return };
        if j.expected != self.draft || j.selected != self.selected || j.task != self.task {
            self.job = None;
            self.error = "Entwurf geändert. Die Antwort wird verworfen.".into();
            return;
        }
        let result = match j.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(150));
                return;
            }
            Err(_) => Err("KI-Auftrag unterbrochen.".into()),
            Ok(r) => r,
        };
        self.job = None;
        match result {
            Err(e) => self.error = e,
            Ok((server, o)) => {
                p.server = Some(server);
                if let Err(e) = self.receive(o) {
                    self.error = e
                }
            }
        }
    }
}
impl Editor {
    #[cfg(test)]
    pub(crate) fn summary(&self) -> Option<(Option<Pos2>, usize, f64)> {
        let v = self.pad.as_ref()?;
        Some((v.focus, v.draft.data.items.len(), v.draft.data.total()))
    }
    pub(crate) fn pending(&self) -> bool {
        self.open && self.pad.as_ref().is_some_and(|q| q.dirty())
    }
    pub(crate) fn transcript(&mut self, r: R<String>) {
        self.voice = false;
        if let Some(q) = self.pad.as_mut() {
            q.voice = false;
            match r {
                Ok(t) => {
                    q.task = t;
                    q.info = "Transkript prüfen und Auftrag starten.".into()
                }
                Err(e) => q.error = e,
            }
        }
    }
}
impl Plan {
    pub(crate) fn open_footing(&mut self, t: &str) {
        match Pad::new(self, t) {
            Ok(pad) => {
                self.footing = Editor {
                    open: true,
                    voice: false,
                    pad: Some(Box::new(pad)),
                }
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn footing_ui(&mut self, c: &Context) {
        let Some(mut pad) = self.footing.pad.take() else {
            self.footing.open = false;
            return;
        };
        pad.poll(self, c);
        pad.show(self, c);
        if pad.close {
            self.footing = Editor::default();
            if pad.voice {
                self.dictation = None
            }
        } else {
            self.footing.voice = pad.voice;
            self.footing.pad = Some(pad);
        }
    }
}
