use super::*;
use super::{
    darstellung::{Mode, Stage, View},
    eingabe::Order,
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
    expected: Link,
    text: String,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release)
    }
}
enum Pending {
    New,
    Choose(String),
    Example,
    Former,
    Close,
}
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Inputs {
    pub q: Link,
    pub delta: [String; 3],
}
impl Inputs {
    pub(super) fn numbers(x: Position) -> [String; 3] {
        x.map(|v| f(v * 1000., 8))
    }
    pub(super) fn new(q: Link) -> Self {
        Self {
            delta: Self::numbers(q.offset),
            q,
        }
    }
    pub(super) fn build(&self) -> R<Link> {
        let mut q = self.q.clone();
        q.name = q.name.trim().to_owned();
        for (k, v) in self.delta.iter().enumerate() {
            if *v == Self::numbers(q.offset)[k] {
                continue;
            }
            let raw = v.trim().replace('−', "-").replace(',', ".");
            let x = raw
                .parse::<f64>()
                .ok()
                .filter(|x| x.abs() <= 1e9)
                .ok_or_else(|| format!("{} in mm angeben.", ["X", "Y", "Z"][k]))?;
            q.offset[k] = x / 1000.;
        }
        Ok(q)
    }
}
pub(super) struct Pad {
    uid: String,
    revision: u64,
    level: usize,
    floor: String,
    stale: bool,
    pub key: String,
    pub seed: Seed,
    pub book: Book,
    pub draft: Inputs,
    initial: Inputs,
    pub previous: bool,
    pub view: View,
    pub task: String,
    pub prompt: bool,
    pub offer: Option<Order>,
    pub review: Option<Receipt>,
    job: Option<Job>,
    remote: crate::konto::massauftrag::Review,
    pending: Option<Pending>,
    pub side: bool,
    narrow: bool,
    pub error: String,
    info: String,
    voice: bool,
    close: bool,
    former: bool,
    active_edge: Option<EdgeKey>,
    search: String,
}
impl Pad {
    pub(super) fn new(plan: &Plan, selected: Option<&str>, example: bool) -> R<Self> {
        let mut book = plan.book.clone();
        let level = book.index();
        let floor = book.identity.part("storey", level);
        let mut key = uid();
        let mut seed = Seed::default();
        let item = if example {
            let (add, q) = Seed::example(&book)?;
            add.install(&mut book)?;
            seed = add;
            q
        } else if let Some(id) = selected {
            key = id.to_owned();
            book.cuts
                .0
                .get(id)
                .cloned()
                .ok_or("Die Verknüpfung fehlt.")?
        } else {
            Link {
                name: "Verschneidung".into(),
                tool: String::new(),
                targets: vec![],
                operation: Operation::Difference,
                offset: [0.; 3],
                reference: None,
                origin: None,
            }
        };
        let initial = Inputs::new(item);
        Ok(Self {
            uid: book.meta.uid.clone(),
            revision: plan.revision.current(),
            level,
            floor,
            stale: false,
            key,
            seed,
            book,
            draft: initial.clone(),
            initial,
            previous: false,
            view: View::default(),
            task: String::new(),
            prompt: false,
            offer: None,
            review: None,
            job: None,
            remote: Default::default(),
            pending: None,
            side: false,
            narrow: false,
            error: String::new(),
            info: String::new(),
            voice: false,
            close: false,
            former: false,
            active_edge: None,
            search: String::new(),
        })
    }
    fn current(&self, plan: &Plan) -> bool {
        !self.stale
            && self.revision == plan.revision.current()
            && self.uid == plan.book.meta.uid
            && self.level == plan.book.index()
            && self.floor == plan.book.identity.part("storey", self.level)
    }
    fn dirty(&self) -> bool {
        self.draft != self.initial
            || !self.seed.solids.is_empty()
            || self.job.is_some()
            || self.remote.open()
            || self.review.is_some()
            || self.offer.is_some()
            || self.voice
            || self.prompt && !self.task.trim().is_empty()
    }
    fn switch(&mut self, p: &Plan, q: Pending) {
        self.pending = None;
        let change = match q {
            Pending::Close => {
                self.close = true;
                return;
            }
            Pending::Former => {
                self.former = true;
                self.close = true;
                return;
            }
            Pending::Example => Self::new(p, None, true),
            Pending::New => Self::new(p, None, false),
            Pending::Choose(k) => Self::new(p, Some(&k), false),
        };
        match change {
            Ok(next) => *self = next,
            Err(e) => self.error = e,
        }
    }
    fn ask(&mut self, p: &Plan, q: Pending) {
        if self.dirty() {
            self.pending = Some(q)
        } else {
            self.switch(p, q)
        }
    }
    fn clear(&mut self) {
        self.info.clear();
        self.error.clear();
        self.previous = false
    }
    fn proposed(&self) -> R<Link> {
        let mut q = self.draft.build()?;
        if let Some(o) = &self.offer {
            o.validate()?;
            if self.task != o.task || o.initial != q.offset {
                return Err("Die Eingabe hat sich geändert. Auftrag erneut prüfen.".into());
            }
            q.offset = o.offset;
            q.operation = o.operation;
            q.origin = Some(o.clone());
        }
        Ok(q)
    }
    pub(super) fn shown(&self) -> R<Link> {
        if let Some(r) = &self.review {
            if r.after.is_none() {
                return r
                    .before
                    .clone()
                    .ok_or_else(|| "Keine Verknüpfung zum Lösen.".into());
            }
        }
        if self.previous {
            if self.offer.is_some() {
                return self.draft.build();
            }
            if let Some(q) = self.review.as_ref().and_then(|v| v.before.clone()) {
                return Ok(q);
            }
        }
        self.proposed()
    }
    pub(super) fn receive(&mut self, o: Order) -> R<()> {
        o.validate()?;
        let mut q = self.draft.build()?;
        if self.task != o.task || q.offset != o.initial || self.stale {
            return Err("Auftrag oder Ausgangsstand geändert.".into());
        }
        q.operation = o.operation;
        q.offset = o.offset;
        q.origin = Some(o.clone());
        q.calculate(&self.book)?;
        self.offer = Some(o);
        self.clear();
        self.view.stage = Stage::Result;
        self.view.shift = false;
        self.side = false;
        Ok(())
    }
    pub(super) fn direct(&mut self) -> R<()> {
        self.receive(Order::direct(&self.task, self.draft.build()?.offset)?)
    }
    pub(super) fn accept(&mut self) -> R<()> {
        if self.offer.is_none() {
            return Err("Zuerst einen Auftrag prüfen.".into());
        }
        let q = self.proposed()?;
        q.calculate(&self.book)?;
        self.draft = Inputs::new(q);
        self.offer = None;
        self.prompt = false;
        self.side = true;
        self.clear();
        self.info = "Versatz im Entwurf. Die Werte lassen sich noch korrigieren.".into();
        Ok(())
    }
    pub(super) fn target_edge(&mut self, k: EdgeKey) -> R<()> {
        let mut v = self.draft.build()?;
        let id = v.targets.get(self.view.index).ok_or("Ziel auswählen.")?;
        v.reference = Some(Reference::at(&self.book, id, &v.tool, k)?);
        v.calculate(&self.book)?;
        self.draft.q.reference = v.reference;
        self.view.stage = Stage::Result;
        self.active_edge = None;
        self.clear();
        Ok(())
    }
    pub(super) fn prepare(&mut self, plan: &Plan, remove: bool) -> R<()> {
        if !self.current(plan) {
            return Err("Stand geändert. Körper erneut öffnen.".into());
        }
        if self.remote.open() || self.job.is_some() || self.offer.is_some() || self.voice {
            return Err("Zuerst den Auftrag abgleichen.".into());
        }
        let next = if remove {
            None
        } else {
            Some(self.draft.build()?)
        };
        let additions = next
            .as_ref()
            .map(|q| self.seed.for_link(q))
            .unwrap_or_default();
        let r = Receipt::prepare(plan, self.key.clone(), next, &additions)?;
        self.clear();
        self.side = true;
        self.view.stage = if remove { Stage::Before } else { Stage::Result };
        self.view.shift = false;
        self.review = Some(r);
        Ok(())
    }
    pub(super) fn submit(&mut self, plan: &mut Plan) -> R<()> {
        if !self.current(plan) {
            return Err("Geänderter Stand. Freigabe zurückgenommen.".into());
        }
        let r = self.review.as_ref().ok_or("Zuerst den Stand prüfen.")?;
        let q = if r.after.is_some() {
            Some(self.draft.build()?)
        } else {
            None
        };
        r.apply(plan, q)?;
        let note = if let Some(v) = &r.result {
            format!(
                "{} · {} netto · Strg+Z nimmt die ganze Änderung zurück.",
                r.after.as_ref().unwrap().name,
                mass(v.volume())
            )
        } else {
            "Verknüpfung gelöst. Alle Ausgangskörper sind wieder einzeln sichtbar.".into()
        };
        plan.note(note, false);
        self.close = true;
        Ok(())
    }
    fn export(&mut self, plan: &Plan) -> R<()> {
        if !self.current(plan) || self.prompt || self.previous {
            return Err("Zur aktuellen Ergebnisform wechseln.".into());
        }
        let q = self.draft.build()?;
        let result = q.calculate(&self.book)?;
        let z = result
            .targets
            .get(self.view.index)
            .and_then(|v| v.result.bounds())
            .map(|(a, b)| a[2] + (b[2] - a[2]) * self.view.fraction)
            .ok_or("Eine gültige Schnitthöhe wählen.")?;
        let path = export::choose(&q, &result, self.view.index, z)?;
        self.clear();
        self.info = path.unwrap_or_default();
        Ok(())
    }

    fn packet(&self, p: &Plan) -> R<crate::konto::massauftrag::Packet> {
        if self.voice || self.job.is_some() || self.offer.is_some() || !self.current(p) {
            return Err("Einen aktuellen freien Auftrag verwenden.".into());
        }
        let q = self.draft.build()?;
        if q.targets.is_empty() || q.tool.is_empty() {
            return Err("Ziele und Werkzeug wählen.".into());
        }
        let mark = serde_json::to_string(&(&self.uid, self.revision, &self.floor, &self.key, &q))
            .map_err(|e| e.to_string())?;
        crate::konto::massauftrag::Packet::from_numbers(
            &eingabe::request(&self.task, "auswahl")?,
            mark,
        )
    }
    fn local(&mut self, plan: &Plan, ctx: &Context) -> R<()> {
        if self.remote.open() || self.job.is_some() || self.voice || !self.current(plan) {
            return Err("Einen aktuellen freien Auftrag verwenden.".into());
        }
        let expected = self.draft.build()?;
        if expected.targets.is_empty() || expected.tool.is_empty() {
            return Err("Ziele und Werkzeug wählen.".into());
        }
        eingabe::request(&self.task, "local")?;
        let text = self.task.clone();
        let server = plan.server.clone();
        let c = ctx.clone();
        let (tx, rx) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let cancelled = stopped.clone();
        let initial = expected.offset;
        std::thread::Builder::new()
            .name("Verschneidung · lokaler Auftrag".into())
            .spawn(move || {
                let r = eingabe::local(server, text, initial, &cancelled);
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
    fn poll(&mut self, plan: &mut Plan, c: &Context) {
        self.stale = !self.current(plan);
        if self.remote.open() {
            let q = self.packet(plan);
            if let Some(result) = self.remote.poll(&plan.konto, q, c) {
                let parsed = result.and_then(|(name, data)| {
                    eingabe::answer(&self.task, name, &data, self.draft.build()?.offset)
                });
                if let Err(e) = parsed.and_then(|o| self.receive(o)) {
                    self.error = e
                }
            }
            return;
        }
        let Some(v) = &self.job else { return };
        let result = match v.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(150));
                return;
            }
            Err(_) => Err("Der lokale Auftrag wurde unterbrochen.".into()),
            Ok(v) => v,
        };
        let valid = self.draft.build().as_ref().ok() == Some(&v.expected)
            && self.task == v.text
            && !self.stale;
        self.job = None;
        match result {
            Ok((server, o)) if valid => {
                plan.server = Some(server);
                if let Err(e) = self.receive(o) {
                    self.error = e
                }
            }
            Ok(_) => {
                self.error = "Modell oder Auftrag geändert. Die Antwort wurde verworfen.".into()
            }
            Err(e) => self.error = e,
        }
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
                    q.info = "Diktat prüfen. Die Lage bleibt noch unverändert.".into()
                }
                Err(e) => q.error = e,
            }
        }
    }
}
impl Plan {
    pub(crate) fn open_cut(&mut self, t: &str) {
        if let Err(e) = modell::ready(self) {
            self.note(e, true);
            return;
        }
        let key = self.book.cuts.0.keys().next_back().map(String::as_str);
        match Pad::new(self, key, false) {
            Ok(mut q) => {
                if !t.is_empty() {
                    q.task = t.to_owned();
                    q.side = true;
                    if key.is_some() {
                        q.prompt = true;
                        if let Err(e) = q.direct() {
                            q.error = e
                        }
                    } else {
                        q.info = "Ziele und Werkzeug auswählen und dann den Auftrag prüfen.".into()
                    }
                }
                self.cutter = Editor {
                    open: true,
                    voice: false,
                    pad: Some(Box::new(q)),
                }
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn cut_ui(&mut self, c: &Context) {
        let Some(mut q) = self.cutter.pad.take() else {
            self.cutter.open = false;
            return;
        };
        q.poll(self, c);
        q.show(self, c);
        if q.close {
            self.cutter = Editor::default();
            if q.voice {
                self.dictation = None
            }
            if q.former {
                self.open_former("")
            }
        } else {
            self.cutter.voice = q.voice;
            self.cutter.pad = Some(q)
        }
    }
}
