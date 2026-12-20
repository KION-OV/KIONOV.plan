use super::*;
use super::{auftrag::Order, zeichnung::View};
use crate::{
    app::{bold, txt, EDGE, INK, NAVY, RED, SUB, TEAL, WHITE},
    detail_ui::button,
};
use eframe::egui::{
    self, vec2, Align, Button, Context, Id, Label, Layout, Modal, ScrollArea, Sense, TextEdit, Ui,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::{Duration, Instant};
mod feld;
mod fenster;
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub voice: bool,
    pub(super) pad: Option<Box<Pad>>,
    picker: Option<Picker>,
}
#[derive(Default)]
struct Picker {
    ids: Set<u32>,
    query: String,
    task: String,
    error: String,
}
struct Job {
    rx: mpsc::Receiver<R<(Arc<crate::lokal::Backend>, Order)>>,
    stopped: Arc<AtomicBool>,
    begin: Instant,
    original: Inputs,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release)
    }
}
pub(super) struct Pad {
    pub b: Basis,
    pub input: Inputs,
    base: Inputs,
    pub side: bool,
    narrow: bool,
    pub task: String,
    pub asking: bool,
    pub offer: Option<Order>,
    pub source: Option<Order>,
    pub review: Option<Receipt>,
    job: Option<Job>,
    voice: bool,
    view: View,
    error: String,
    close: bool,
    stale: bool,
    discard: bool,
    last: Option<Request>,
    last_v: R<Preview>,
}
impl Pad {
    pub fn new(p: &Plan, b: Basis) -> Self {
        let mode = if b.roots.len() == 1 && matches!(b.first().kind, Kind::Line | Kind::Wall) {
            3
        } else {
            0
        };
        let input = Inputs::from(&b, p.linked, mode);
        Self {
            b,
            input: input.clone(),
            base: input,
            side: false,
            narrow: false,
            task: String::new(),
            asking: false,
            source: None,
            offer: None,
            review: None,
            job: None,
            voice: false,
            view: View::default(),
            error: String::new(),
            close: false,
            stale: false,
            discard: false,
            last: None,
            last_v: Err("Maße eingeben.".into()),
        }
    }
    fn pending(&self) -> bool {
        self.input != self.base
            || self.review.is_some()
            || self.offer.is_some()
            || self.job.is_some()
            || self.voice
            || self.source.is_some()
    }
    fn editing(&self) -> bool {
        !self.asking && self.review.is_none() && !self.discard && !self.stale
    }
    fn back(&mut self) {
        self.error.clear();
        if self.discard {
            self.discard = false;
            return;
        }
        if self.review.take().is_some() {
            self.side = false;
            self.view.previous = false;
            return;
        }
        if self.voice {
            self.error = "Bitte das Diktat abschließen.".into();
            return;
        }
        if self.job.take().is_some() {
            return;
        }
        if self.offer.take().is_some() {
            self.side = true;
            self.view.fit();
            self.view.previous = false;
            return;
        }
        if self.asking {
            self.asking = false;
            self.side = false;
            self.view.fit();
            return;
        }
        if self.pending() {
            self.discard = true
        } else {
            self.close = true
        }
    }
    fn mode(&mut self, k: usize) {
        if k == self.input.mode {
            return;
        }
        let mut next = Inputs::from(&self.b, self.input.linked, k);
        if k <= 1 && self.input.mode <= 1 {
            next.fields[1] = self.input.fields[1].clone();
            next.fields[2] = self.input.fields[2].clone();
            next.copy = self.input.copy
        }
        self.input = next;
        self.error.clear();
        self.side = false;
        self.view.fit();
        self.view.previous = false;
    }
    fn fields(&self) -> Inputs {
        let mut shown = self.input.clone();
        if let Some(v) = &self.offer {
            shown.adopt(v.act)
        }
        shown
    }
    pub fn receive(&mut self, v: Order) -> R<()> {
        if v.task != self.task {
            return Err("Der Auftrag hat sich geändert. Nochmals auswerten.".into());
        }
        self.asking = true;
        self.error.clear();
        self.offer = Some(v);
        self.side = false;
        self.view.fit();
        self.view.previous = false;
        Ok(())
    }
    pub fn direct(&mut self) -> R<()> {
        self.receive(auftrag::direct(&self.task)?)
    }
    pub fn accept(&mut self) -> R<()> {
        let v = self
            .offer
            .take()
            .ok_or("Bitte den Auftrag zuerst auswerten.")?;
        if v.task != self.task {
            return Err("Der Auftrag wurde geändert.".into());
        }
        self.input.adopt(v.act);
        self.source = Some(v);
        self.asking = false;
        self.side = self.narrow;
        self.view.previous = false;
        self.error.clear();
        Ok(())
    }
    pub fn prepare(&mut self, p: &Plan) -> R<()> {
        if self.asking || self.voice || self.job.is_some() || self.offer.is_some() {
            return Err("Zuerst den Vorschlag prüfen oder verwerfen.".into());
        }
        self.review = Some(Receipt::prepare(p, &self.b, self.input.request()?)?);
        self.view.previous = false;
        self.view.fit();
        self.side = true;
        self.error.clear();
        Ok(())
    }
    pub fn commit(&mut self, p: &mut Plan) -> R<()> {
        self.review
            .as_ref()
            .ok_or("Bitte zuerst die Änderung prüfen.")?
            .apply(p, &self.b, self.input.request()?)?;
        if self
            .source
            .as_ref()
            .is_some_and(|o| o.task.trim() == p.prompt.trim())
        {
            p.prompt.clear()
        }
        self.close = true;
        Ok(())
    }
    fn local(&mut self, plan: &Plan, ctx: &Context) -> R<()> {
        auftrag::request(&self.task, "local")?;
        self.b.check(plan)?;
        let text = self.task.clone();
        let server = plan.server.clone();
        let context = ctx.clone();
        let (tx, rx) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let cancelled = stopped.clone();
        std::thread::Builder::new()
            .name("Umformen · lokale Maßzuordnung".into())
            .spawn(move || {
                let result = auftrag::local(server, text, &cancelled);
                let _ = tx.send(result);
                context.request_repaint()
            })
            .map_err(|e| e.to_string())?;
        self.error.clear();
        self.job = Some(Job {
            rx,
            stopped,
            begin: Instant::now(),
            original: self.input.clone(),
        });
        Ok(())
    }
    fn poll(&mut self, p: &mut Plan, ctx: &Context) {
        self.stale = self.b.check(p).is_err();
        let Some(v) = &self.job else { return };
        let result = match v.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(150));
                return;
            }
            Err(_) => Err("Der lokale Auftrag wurde unterbrochen.".into()),
            Ok(v) => v,
        };
        let valid = self.input == v.original && !self.stale;
        self.job = None;
        match result {
            Ok((server, o)) if valid => {
                p.server = Some(server);
                if let Err(err) = self.receive(o) {
                    self.error = err
                }
            }
            Ok(_) => {
                self.error =
                    "Lage oder Modell wurde inzwischen geändert. Die Antwort wurde verworfen."
                        .into()
            }
            Err(e) => self.error = e,
        }
    }
}
impl Editor {
    #[cfg(test)]
    pub(crate) fn selection_check(&self) -> Option<Vec<u32>> {
        self.picker
            .as_ref()
            .map(|q| q.ids.iter().copied().collect())
    }
    pub(crate) fn pending(&self) -> bool {
        self.open && self.pad.as_ref().is_some_and(|q| q.pending())
    }
    pub(crate) fn transcript(&mut self, r: R<String>) {
        self.voice = false;
        if let Some(pad) = &mut self.pad {
            pad.voice = false;
            match r {
                Ok(s) => {
                    if !pad.task.is_empty() {
                        pad.task.push(' ')
                    }
                    pad.task.push_str(&s);
                    pad.error.clear()
                }
                Err(e) => pad.error = e,
            }
        }
    }
}
impl Plan {
    pub(crate) fn open_reshape(&mut self, task: &str) {
        if let Err(e) = modell::editable(self) {
            self.note(e, true);
            return;
        }
        if self.doc.items.is_empty() {
            self.note("Zuerst eine Wand oder Linie zeichnen.", false);
            return;
        }
        if !self.group_active() && self.sel.is_none() {
            self.reshape = Editor {
                open: true,
                picker: Some(Picker {
                    task: task.into(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            return;
        }
        match Basis::selected(self) {
            Ok(b) => {
                let mut q = Pad::new(self, b);
                if !task.is_empty() {
                    q.task = task.into();
                    q.asking = true;
                    q.side = true;
                    if let Err(e) = q.direct() {
                        q.error = e
                    }
                }
                self.reshape = Editor {
                    open: true,
                    pad: Some(Box::new(q)),
                    ..Default::default()
                };
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn reshape_ui(&mut self, ctx: &Context) {
        if let Some(mut picker) = self.reshape.picker.take() {
            let (ok, close) = picker.show(self, ctx);
            if close {
                self.reshape = Default::default();
                return;
            }
            if ok {
                let ids = picker.ids.iter().copied().collect::<Vec<_>>();
                if ids.len() == 1 {
                    self.tool(crate::app::Tool::Select);
                    self.select(ids.first().copied())
                } else {
                    self.start_group(&ids)
                }
                self.open_reshape(&picker.task);
            } else {
                self.reshape.picker = Some(picker)
            }
            return;
        }
        let Some(mut pad) = self.reshape.pad.take() else {
            self.reshape.open = false;
            return;
        };
        pad.poll(self, ctx);
        pad.show(self, ctx);
        if pad.close {
            self.reshape = Default::default();
            if pad.voice {
                self.dictation = None
            }
        } else {
            self.reshape.voice = pad.voice;
            self.reshape.pad = Some(pad)
        }
    }
}
