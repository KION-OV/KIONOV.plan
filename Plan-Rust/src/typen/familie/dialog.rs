//! Gemeinsamer Arbeitsstand für manuelle Eingabe, Sprachauftrag und Freigabe.
use super::*;
use super::{
    auftrag::Order,
    bibliothek::{Review, Shelf},
    profil::Leaf,
};
use crate::konto::massauftrag::{Packet, Review as Consent};
use crate::{
    app::{bold, txt, EDGE, INK, NAVY, RED, SUB, TEAL, WHITE},
    detail_ui::button,
};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Button, Color32, Context, DragValue, Id, Label, Layout, Modal,
    Rect, ScrollArea, Sense, Stroke, TextEdit, Ui,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::{Duration, Instant};
mod ablage;
mod ansicht;
mod fenster;
mod werte;

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub voice: bool,
    pub(super) pad: Option<Box<Pad>>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Profile,
    Bounds,
    List,
    Library,
    Agent,
}
struct Job {
    rx: mpsc::Receiver<R<(Arc<crate::lokal::Backend>, Order)>>,
    cancel: Arc<AtomicBool>,
    begin: Instant,
    expected: Draft,
    task: String,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release)
    }
}
enum Pending {
    Close,
    Switch(Box<Draft>),
    Publish(Review),
}
#[derive(Clone, Debug)]
struct Candidate {
    id: u32,
    wall: u32,
    floor: String,
    own: [f64; 3],
    gap: Option<f64>,
    latest: Option<(String, String)>,
    local: u8,
}
impl Candidate {
    fn dimensions(&self, config: &Config, mode: Mode) -> [f64; 3] {
        let d = config.dims();
        std::array::from_fn(|i| {
            if mode == Mode::Keep || mode == Mode::Follow && self.local & (1 << i) != 0 {
                self.own[i]
            } else {
                d[i]
            }
        })
    }
}
pub(super) struct Pad {
    anchor: (String, u64, u64, usize, Option<u32>),
    catalogue: Vec<Candidate>,
    focus: Option<u32>,
    pub shown: Option<u32>,
    pub draft: Draft,
    basis: Draft,
    pub receipt: Option<Receipt>,
    pub(super) shelf: Option<Shelf>,
    pub versions: Option<Vec<Release>>,
    job: Option<Job>,
    remote: Consent,
    pub offer: Option<Order>,
    pub task: String,
    pub page: Page,
    pub error: String,
    pub info: String,
    stale: bool,
    pub side: bool,
    narrow: bool,
    pub voice: bool,
    pending: Option<Pending>,
    pub close: bool,
    pub(super) search: String,
    pub previous: bool,
    top: bool,
    pub handle: Option<egui::Pos2>,
}
fn anchor(p: &Plan) -> (String, u64, u64, usize, Option<u32>) {
    (
        p.book.meta.uid.clone(),
        p.revision.current(),
        p.revision.epoch(),
        p.book.index(),
        p.sel,
    )
}
fn enumerate(p: &Plan) -> Vec<Candidate> {
    let mut list = Vec::new();
    for ix in 0..floors(p.book.house.as_ref()) {
        let d = floor(&p.doc, p.book.house.as_ref(), ix);
        let walls = d
            .items
            .iter()
            .filter(|v| v.kind == Kind::Wall)
            .map(|w| (w.id, w))
            .collect::<BTreeMap<_, _>>();
        for i in d.items.iter().filter(|i| i.kind == Kind::Window) {
            let b = &p.book;
            let gap = walls
                .get(&i.host)
                .and_then(|w| crate::schichten::rahmen_an(w, b, i))
                .map(|r| r.fuge);
            list.push(Candidate {
                id: i.id,
                wall: i.host,
                floor: b.level_name(ix).to_owned(),
                own: mm(i),
                gap,
                latest: b
                    .types
                    .opening_family(i.id)
                    .map(|(_, f, _)| (f.series().to_owned(), f.title())),
                local: b.types.links.get(&i.id).map_or(0, |t| t.local),
            })
        }
    }
    list
}
impl Pad {
    pub(super) fn new(p: &Plan, t: &str) -> R<Self> {
        entwurf::ready(p)?;
        let catalogue = enumerate(p);
        let focus = p.sel.filter(|id| catalogue.iter().any(|q| q.id == *id));
        let draft = Draft::reopen(p, focus)?;
        let shown = focus.or_else(|| draft.selected.keys().next().copied());
        let mut me = Self {
            anchor: anchor(p),
            catalogue,
            focus,
            shown,
            basis: draft.clone(),
            draft,
            receipt: None,
            shelf: p.files.window_root().map(|root| Shelf { root }),
            versions: None,
            job: None,
            remote: Consent::default(),
            offer: None,
            task: t.to_owned(),
            error: String::new(),
            info: String::new(),
            page: Page::Profile,
            stale: false,
            side: false,
            narrow: false,
            voice: false,
            pending: None,
            close: false,
            search: String::new(),
            previous: false,
            top: true,
            handle: None,
        };
        if !t.is_empty() {
            me.goto(Page::Agent);
            me.offer = Order::direct(t, me.draft.config.clone()).ok();
            if me.offer.is_none() {
                me.info = "Text prüfen und die Zuordnung starten.".into()
            }
        }
        Ok(me)
    }
    fn clear(&mut self) {
        self.info.clear();
        self.error.clear()
    }
    fn goto(&mut self, tab: Page) {
        self.page = tab;
        self.top = true;
        self.side = true;
        self.previous = false;
        self.clear()
    }
    fn dirty(&self) -> bool {
        self.draft != self.basis || self.locked() || self.pending.is_some()
    }
    fn locked(&self) -> bool {
        self.voice
            || self.remote.open()
            || self.job.is_some()
            || self.offer.is_some()
            || self.receipt.is_some()
    }
    fn editable(&self) -> bool {
        !self.stale && self.pending.is_none() && !self.locked()
    }
    pub(super) fn receive(&mut self, o: Order) -> R<()> {
        if self.stale || o.prior != self.draft.config || o.task != self.task {
            return Err("Die Vorlage hat sich geändert. Auftrag erneut prüfen.".into());
        }
        o.validate()?;
        self.clear();
        self.offer = Some(o);
        self.previous = false;
        self.side = true;
        self.top = true;
        Ok(())
    }
    pub(super) fn accept(&mut self) -> R<()> {
        if self.previous {
            return Err("Vor der Übernahme die Vorschau ansehen.".into());
        }
        let Some(o) = self.offer.as_ref() else {
            return Err("Kein ausstehender Vorschlag.".into());
        };
        o.validate()?;
        if o.prior != self.draft.config || self.stale || o.task != self.task {
            return Err("Der Auftrag passt nicht mehr zum Entwurf.".into());
        }
        self.draft.config = o.config.clone();
        self.draft.note = self.offer.take();
        self.goto(Page::Profile);
        self.info = "Im Entwurf. Du kannst die Werte noch ändern.".into();
        Ok(())
    }
    pub(super) fn examine(&mut self, p: &Plan) -> R<()> {
        if !self.editable() || self.anchor != anchor(p) {
            return Err("Modellstand oder Auswahl hat sich geändert.".into());
        }
        let review = self.draft.prepare(p)?;
        self.clear();
        self.receipt = Some(review);
        self.previous = false;
        self.side = true;
        self.top = true;
        Ok(())
    }
    pub(super) fn apply(&mut self, p: &mut Plan) -> R<()> {
        if self.previous {
            return Err("Vor der Übernahme die Vorschau ansehen.".into());
        }
        let Some(receipt) = &self.receipt else {
            return Err("Vorschau fehlt.".into());
        };
        receipt.apply(p, &self.draft)?;
        p.note(
            format!(
                "{} · {} Fenster im Projekt aktualisiert.",
                receipt.release.title(),
                receipt.rows.len()
            ),
            false,
        );
        self.close = true;
        Ok(())
    }
    fn packet(&self, p: &Plan) -> R<Packet> {
        if self.voice
            || self.job.is_some()
            || self.offer.is_some()
            || self.page != Page::Agent
            || self.anchor != anchor(p)
        {
            return Err("Kein aktueller Auftrag.".into());
        }
        let mark =
            serde_json::to_string(&(&self.anchor, &self.draft)).map_err(|e| e.to_string())?;
        Packet::from_numbers(&auftrag::request(&self.task, "auswahl")?, mark)
    }
    fn local(&mut self, p: &Plan, c: &Context) -> R<()> {
        if !self.editable() || self.anchor != anchor(p) {
            return Err("Auftrag nicht bereit.".into());
        }
        auftrag::request(&self.task, "local")?;
        let (tx, rx) = mpsc::channel();
        let server = p.server.clone();
        let task = self.task.clone();
        let config = self.draft.config.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancelled = cancel.clone();
        let ctx = c.clone();
        std::thread::Builder::new()
            .name("KIONOV · Fensterteilungsauftrag".into())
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
            task: self.task.clone(),
        });
        Ok(())
    }
    fn poll(&mut self, p: &mut Plan, c: &Context) {
        self.stale = self.anchor != anchor(p);
        if self.stale {
            self.job = None;
            self.offer = None;
            self.receipt = None;
            self.remote.cancel();
            self.error = "Geänderter Projektstand. Fensterfamilie neu öffnen.".into();
            return;
        }
        if self.remote.open() {
            let q = self.packet(p);
            if let Some(r) = self.remote.poll(&p.konto, q, c) {
                let result = r
                    .and_then(|(name, data)| {
                        auftrag::answer(&self.task, name, &data, self.draft.config.clone())
                    })
                    .and_then(|o| self.receive(o));
                if let Err(e) = result {
                    self.error = e
                }
            }
            return;
        }
        let Some(j) = &self.job else { return };
        if j.expected != self.draft || j.task != self.task {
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
    #[cfg(test)]
    pub(crate) fn handle(&self) -> Option<egui::Pos2> {
        self.pad.as_ref()?.handle
    }
}
impl Plan {
    pub(crate) fn open_families(&mut self, t: &str) {
        match Pad::new(self, t) {
            Ok(pad) => {
                self.families = Editor {
                    open: true,
                    voice: false,
                    pad: Some(Box::new(pad)),
                }
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn family_ui(&mut self, c: &Context) {
        let Some(mut pad) = self.families.pad.take() else {
            self.families.open = false;
            return;
        };
        pad.poll(self, c);
        pad.show(self, c);
        if pad.close {
            self.families = Editor::default();
            if pad.voice {
                self.dictation = None
            }
        } else {
            self.families.voice = pad.voice;
            self.families.pad = Some(pad);
        }
    }
}
