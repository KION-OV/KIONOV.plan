use super::*;
use super::{
    ansicht::{Mode, View},
    auftrag::Order,
};
use crate::{
    app::{bold, txt, EDGE, INK, NAVY, RED, SUB, TEAL},
    detail_ui::button,
};
use eframe::egui::{
    self, vec2, Align, Button, Color32, Context, Id, Label, Layout, Modal, ScrollArea, Sense,
    TextEdit, Ui,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::{Duration, Instant};
mod fenster;
mod seite;

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub voice: bool,
    pub(super) pad: Option<Box<Pad>>,
}
struct Job {
    rx: mpsc::Receiver<R<(Arc<crate::lokal::Backend>, Order)>>,
    stopped: Arc<AtomicBool>,
    begin: Instant,
    expected: Draft,
    text: String,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release)
    }
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub(super) struct Draft {
    pub size: Size,
    pub station: Station,
    pub hold: Hold,
}
#[derive(Clone, Copy)]
enum Pending {
    Close,
    Select(u32),
}
pub(super) struct Pad {
    pub basis: Basis,
    pub draft: Draft,
    pub view: View,
    pub review: Option<Receipt>,
    pub prompt: bool,
    pub task: String,
    pub offer: Option<Order>,
    pub previous: bool,
    pub source: Option<Order>,
    pub focus: Axis,
    pub field: String,
    pub info: String,
    pub error: String,
    pub side: bool,
    pub editing: bool,
    focus_next: bool,
    close: bool,
    voice: bool,
    stale: bool,
    narrow: bool,
    pending: Option<Pending>,
    job: Option<Job>,
    remote: crate::konto::massauftrag::Review,
    catalogue: Vec<(u32, String)>,
    search: String,
    scroll_top: bool,
}
fn list(p: &Plan) -> Vec<(u32, String)> {
    p.doc
        .items
        .iter()
        .filter(|v| v.kind.is_opening())
        .map(|v| (v.id, format!("{} #{} · Wand #{}", typ(v), v.id, v.host)))
        .collect()
}
fn ready(p: &Plan) -> R<()> {
    if p.proposal.is_some()
        || p.job.is_some()
        || p.group_active()
        || p.drag.is_some()
        || p.bau.inputs.is_some()
        || p.anchor.is_some()
        || p.edit
            .as_ref()
            .is_some_and(|v| find(&p.doc, v.id) != Some(v))
    {
        return Err("Die aktuelle Änderung zuerst beenden.".into());
    }
    Ok(())
}
impl Pad {
    pub(super) fn new(p: &Plan, id: u32) -> R<Self> {
        ready(p)?;
        let basis = Basis::from(p, id)?;
        let draft = Draft {
            size: basis.prior,
            station: Station::Center,
            hold: Hold::Height,
        };
        Ok(Self {
            basis,
            draft,
            view: View::default(),
            review: None,
            prompt: false,
            task: String::new(),
            offer: None,
            source: None,
            previous: false,
            focus: Axis::Width,
            field: mm_value(draft.size.width),
            info: String::new(),
            error: String::new(),
            side: false,
            editing: false,
            focus_next: false,
            close: false,
            voice: false,
            stale: false,
            narrow: false,
            pending: None,
            job: None,
            remote: Default::default(),
            catalogue: list(p),
            search: String::new(),
            scroll_top: true,
        })
    }
    fn current(&self, p: &Plan) -> bool {
        p.revision.current() == self.basis.revision
            && p.revision.epoch() == self.basis.epoch
            && p.book.meta.uid == self.basis.uid
            && p.book.index() == self.basis.floor
            && p.sel == Some(self.basis.original.id)
            && ready(p).is_ok()
            && find(&p.doc, self.basis.original.id) == Some(&self.basis.original)
            && find(&p.doc, self.basis.wall.id) == Some(&self.basis.wall)
    }
    fn dirty(&self) -> bool {
        self.prompt
            || self.voice
            || self.review.is_some()
            || self.editing
            || !self.draft.size.same(&self.basis.prior)
    }
    fn clear(&mut self) {
        self.error.clear();
        self.info.clear();
    }
    fn ask(&mut self, p: &mut Plan, q: Pending) {
        if self.dirty() {
            self.pending = Some(q);
            self.clear()
        } else {
            self.choose(p, q)
        }
    }
    fn choose(&mut self, p: &mut Plan, k: Pending) {
        self.pending = None;
        match k {
            Pending::Close => self.close = true,
            Pending::Select(id) => match Self::new(p, id) {
                Ok(mut v) => {
                    p.select(Some(id));
                    v.view.mode = self.view.mode;
                    v.view.step = self.view.step;
                    v.view.ghost = self.view.ghost;
                    *self = v
                }
                Err(e) => self.error = e,
            },
        }
    }
    fn door(&self) -> bool {
        self.basis.original.kind == Kind::Door
    }
    fn current_value(&self, a: Axis) -> f64 {
        self.draft.size.get(a, self.draft.station)
    }
    pub(super) fn fill(&mut self, a: Axis, edit: bool) {
        self.focus = a;
        self.field = mm_value(self.current_value(a));
        self.editing = edit;
        self.focus_next = edit;
        self.clear()
    }
    pub(super) fn edit_value(&mut self) -> R<()> {
        let n = value(&self.field)?;
        self.draft.size = self
            .draft
            .size
            .with(self.focus, n, self.draft.station, self.draft.hold);
        self.fill(self.focus, false);
        self.basis.valid(self.draft.size)
    }
    fn reset(&mut self) {
        self.source = None;
        self.draft.size = self.basis.prior;
        self.fill(self.focus, false);
        self.clear();
    }
    fn display(&self) -> Draft {
        if self.previous {
            if self.offer.is_some() {
                return self.draft;
            }
            return Draft {
                size: self.basis.prior,
                ..self.draft
            };
        }
        self.offer
            .as_ref()
            .map(|o| Draft {
                size: o.size,
                station: o.station,
                hold: o.hold,
            })
            .unwrap_or(self.draft)
    }
    fn editable(&self) -> bool {
        !self.prompt && self.pending.is_none() && self.review.is_none() && !self.stale
    }
    pub(super) fn receive(&mut self, o: Order) -> R<()> {
        if o.task != self.task || o.prior != self.draft.size {
            return Err("Die Maße beziehen sich auf einen früheren Entwurf.".into());
        }
        o.validate()?;
        o.check_kind(self.door())?;
        if o.size.same(&self.draft.size) {
            return Err("Der Auftrag ändert kein Maß.".into());
        }
        self.basis.valid(o.size)?;
        self.previous = false;
        self.offer = Some(o);
        self.side = false;
        self.scroll_top = true;
        self.clear();
        Ok(())
    }
    pub(super) fn direct(&mut self) -> R<()> {
        self.receive(Order::direct(
            &self.task,
            self.draft.size,
            self.draft.station,
            self.draft.hold,
        )?)
    }
    pub(super) fn accept(&mut self) -> R<()> {
        let o = self.offer.as_ref().ok_or("Kein Vorschlag.")?;
        o.check_kind(self.door())?;
        if self.previous || self.stale || o.task != self.task || o.prior != self.draft.size {
            return Err("Aktuellen Vorschlag anzeigen und prüfen.".into());
        }
        self.draft = Draft {
            size: o.size,
            station: o.station,
            hold: o.hold,
        };
        self.source = self.offer.take();
        self.prompt = false;
        self.previous = false;
        self.fill(self.focus, false);
        self.side = false;
        self.scroll_top = true;
        self.info = "Entwurf übernommen. Griffe und Maße bleiben bearbeitbar.".into();
        Ok(())
    }
    pub(super) fn prepare(&mut self, p: &Plan) -> R<()> {
        if self.editing || !self.editable() {
            return Err("Die Eingabe zuerst abschließen.".into());
        }
        let d = self.draft;
        self.review = Some(Receipt::prepare(
            p,
            &self.basis,
            d.size,
            d.station,
            d.hold,
            self.source.clone(),
        )?);
        self.scroll_top = true;
        self.side = true;
        self.previous = false;
        self.clear();
        Ok(())
    }
    pub(super) fn submit(&mut self, p: &mut Plan) -> R<()> {
        let q = self.review.as_ref().ok_or("Maße zuerst prüfen.")?;
        if self.previous
            || q.basis != self.basis
            || q.station != self.draft.station
            || q.hold != self.draft.hold
            || q.order != self.source
        {
            return Err("Aktuellen Entwurf erneut prüfen.".into());
        }
        q.apply(p, self.draft.size)?;
        let i = &self.basis.original;
        p.note(
            format!(
                "{} #{} · {} × {} · Strg+Z macht beide Maße und die Lage rückgängig.",
                typ(i),
                i.id,
                mm(self.draft.size.width),
                mm(self.draft.size.height)
            ),
            false,
        );
        self.close = true;
        Ok(())
    }
    fn packet(&self, p: &Plan) -> R<crate::konto::massauftrag::Packet> {
        if self.voice
            || self.job.is_some()
            || self.offer.is_some()
            || !self.current(p)
            || !self.prompt
            || self.editing
        {
            return Err("Einen aktuellen freien Auftrag verwenden.".into());
        }
        let mark = serde_json::to_string(&(
            &self.basis.uid,
            self.basis.revision,
            self.basis.epoch,
            &self.basis.stable,
            self.basis.floor,
            self.basis.original.id,
            self.draft,
        ))
        .map_err(|e| e.to_string())?;
        crate::konto::massauftrag::Packet::from_numbers(
            &auftrag::request(&self.task, "auswahl")?,
            mark,
        )
    }
    fn local(&mut self, p: &Plan, ctx: &Context) -> R<()> {
        if self.remote.open() {
            return Err("ChatGPT-Freigabe zuerst schließen.".into());
        }
        self.packet(p)?;
        let expected = self.draft;
        let text = self.task.clone();
        let server = p.server.clone();
        let c = ctx.clone();
        let (tx, rx) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let cancelled = stopped.clone();
        std::thread::Builder::new()
            .name("Öffnungsmaße · lokaler Auftrag".into())
            .spawn(move || {
                let r = auftrag::local(
                    server,
                    text,
                    expected.size,
                    expected.station,
                    expected.hold,
                    &cancelled,
                );
                let _ = tx.send(r);
                c.request_repaint()
            })
            .map_err(|e| e.to_string())?;
        self.clear();
        self.job = Some(Job {
            rx,
            stopped,
            begin: Instant::now(),
            expected,
            text: self.task.clone(),
        });
        Ok(())
    }
    fn poll(&mut self, p: &mut Plan, c: &Context) {
        self.stale = !self.current(p);
        if self.remote.open() {
            let q = self.packet(p);
            if let Some(result) = self.remote.poll(&p.konto, q, c) {
                let d = self.draft;
                if let Err(e) = result
                    .and_then(|(name, data)| {
                        auftrag::answer(&self.task, name, &data, d.size, d.station, d.hold)
                    })
                    .and_then(|o| self.receive(o))
                {
                    self.error = e
                }
            }
            return;
        }
        let Some(v) = &self.job else { return };
        if self.draft != v.expected || self.task != v.text || self.stale {
            self.job = None;
            self.error = "Stand oder Auftrag geändert. Lokale Antwort verworfen.".into();
            return;
        }
        match v.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(150));
                return;
            }
            Err(_) => self.error = "Lokaler Auftrag wurde unterbrochen.".into(),
            Ok(Err(e)) => self.error = e,
            Ok(Ok((server, o))) => {
                p.server = Some(server);
                if let Err(e) = self.receive(o) {
                    self.error = e
                }
            }
        }
        self.job = None;
    }
}
impl Editor {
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
                    q.info = "Diktat prüfen. Die Öffnung bleibt unverändert.".into()
                }
                Err(e) => q.error = e,
            }
        }
    }
}
impl Plan {
    pub(crate) fn open_grips(&mut self, t: &str) {
        if let Err(e) = ready(self) {
            self.note(e, true);
            return;
        }
        let chosen = self
            .sel
            .filter(|id| find(&self.doc, *id).is_some_and(|v| v.kind.is_opening()));
        let Some(id) = chosen.or_else(|| {
            self.doc
                .items
                .iter()
                .find(|i| i.kind.is_opening())
                .map(|q| q.id)
        }) else {
            self.note(
                "In diesem Geschoss zuerst ein Fenster oder eine Tür zeichnen.",
                false,
            );
            return;
        };
        match Pad::new(self, id) {
            Ok(mut q) => {
                self.select(Some(id));
                if !t.is_empty() {
                    q.task = t.into();
                    q.prompt = true;
                    q.side = true;
                    if chosen.is_some() {
                        if let Err(e) = q.direct() {
                            q.error = e
                        }
                    } else {
                        q.info = "Bitte zuerst die passende Öffnung prüfen.".into()
                    }
                } else if chosen.is_none() {
                    q.info =
                        "Die erste Öffnung ist markiert. Links oben kannst du eine andere wählen."
                            .into()
                }
                self.grips = Editor {
                    open: true,
                    voice: false,
                    pad: Some(Box::new(q)),
                }
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn grip_ui(&mut self, c: &Context) {
        let Some(mut q) = self.grips.pad.take() else {
            self.grips.open = false;
            return;
        };
        q.poll(self, c);
        q.show(self, c);
        if q.close {
            self.grips = Editor::default();
            if q.voice {
                self.dictation = None
            }
        } else {
            self.grips.voice = q.voice;
            self.grips.pad = Some(q)
        }
    }
}
#[cfg(test)]
impl Editor {
    pub(crate) fn mark(&self, i: usize) -> (egui::Pos2, egui::Pos2, egui::Vec2, f64) {
        let q = &self.pad.as_ref().expect("Maßdialog").view.marks;
        let (_, a, b, v, f) = q.iter().find(|row| row.0.index() == i).expect("Maßgriff");
        (*a, *b, *v, *f)
    }
}
