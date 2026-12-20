use super::*;
use super::{darstellung::View, modell::Receipt};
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
pub(super) mod eingabe;
mod fenster;
mod seite;
pub(super) use eingabe::Inputs;
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub voice: bool,
    pub(super) pad: Option<Box<Pad>>,
}
struct Job {
    rx: mpsc::Receiver<R<(Arc<crate::lokal::Backend>, auftrag::Origin)>>,
    stopped: Arc<AtomicBool>,
    begin: Instant,
    expected: Body,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release)
    }
}
enum Pending {
    New,
    Choose(String),
    Example(usize),
    Edit(Option<String>),
    Cut,
    Close,
}
pub(super) struct Pad {
    uid: String,
    revision: u64,
    pub floor: String,
    level: usize,
    pub profiles: crate::profil::Registry,
    pub key: Option<String>,
    pub draft: Inputs,
    initial: Inputs,
    extras: Vec<(String, Drawing)>,
    pub review: Option<Receipt>,
    pub view: View,
    pub prompt: bool,
    pub task: String,
    pub offer: Option<auftrag::Origin>,
    previous: bool,
    pub side: bool,
    narrow: bool,
    job: Option<Job>,
    voice: bool,
    stale: bool,
    error: String,
    info: String,
    pending: Option<Pending>,
    close: bool,
    draw: Option<Option<String>>,
    cut: bool,
}
impl Pad {
    pub(super) fn new(plan: &Plan, selected: Option<&str>) -> R<Self> {
        let b = &plan.book;
        let level = b.index();
        let floor = b.identity.part("storey", level);
        let profiles = crate::profil::Registry(
            b.sketches
                .0
                .iter()
                .filter(|(_, d)| d.floor == floor)
                .map(|(k, d)| (k.clone(), d.clone()))
                .collect(),
        );
        let first = |closed: bool| {
            profiles
                .0
                .iter()
                .find(|(_, d)| d.shape.outside.closed() == closed)
                .map(|(k, _)| k.clone())
        };
        let base = if let Some(key) = selected {
            let body = b.solids.0.get(key).ok_or("Das gewählte Bauteil fehlt.")?;
            body.source(&profiles)?;
            body.clone()
        } else {
            Body {
                name: "Profilkörper".into(),
                purpose: Purpose::default(),
                sketch: first(true).unwrap_or_default(),
                guide: None,
                form: {
                    let mut f = eingabe::initial(0);
                    if let Some(d) = first(true).and_then(|k| profiles.0.get(&k)) {
                        f.base = d.z
                    }
                    f
                },
                origin: None,
            }
        };
        let initial = Inputs::from(base);
        Ok(Self {
            uid: b.meta.uid.clone(),
            revision: plan.revision.current(),
            floor,
            level,
            profiles,
            key: selected.map(str::to_owned),
            draft: initial.clone(),
            initial,
            extras: vec![],
            review: None,
            view: View::default(),
            prompt: false,
            task: String::new(),
            offer: None,
            previous: false,
            side: false,
            narrow: false,
            job: None,
            voice: false,
            stale: false,
            error: String::new(),
            info: String::new(),
            pending: None,
            close: false,
            draw: None,
            cut: false,
        })
    }
    fn current(&self, plan: &Plan) -> bool {
        !self.stale
            && self.uid == plan.book.meta.uid
            && self.revision == plan.revision.current()
            && self.level == plan.book.index()
            && self.floor == plan.book.identity.part("storey", self.level)
    }
    pub(super) fn example(&mut self, i: usize) {
        let (v, list) = eingabe::example(i, &self.floor);
        self.key = None;
        for (k, _) in self.extras.drain(..) {
            self.profiles.0.remove(&k);
        }
        self.profiles.0.extend(list.clone());
        self.extras = list;
        self.draft = Inputs::from(v);
        self.review = None;
        self.offer = None;
        self.prompt = false;
        self.side = false;
        self.previous = false;
        self.view = Default::default();
        self.error.clear();
        self.info = "Beispiel · Die Konturen werden erst beim Übernehmen angelegt.".into()
    }
    fn dirty(&self) -> bool {
        self.draft != self.initial
            || !self.extras.is_empty()
            || self.job.is_some()
            || self.offer.is_some()
            || self.voice
            || self.review.is_some()
            || self.prompt && !self.task.trim().is_empty()
    }
    fn switch(&mut self, plan: &Plan, p: Pending) {
        self.pending = None;
        match p {
            Pending::Close => self.close = true,
            Pending::Cut => {
                self.close = true;
                self.cut = true;
            }
            Pending::Edit(k) => {
                self.close = true;
                self.draw = Some(k)
            }
            Pending::Example(i) => self.example(i),
            Pending::New | Pending::Choose(_) => {
                let key = if let Pending::Choose(k) = p {
                    Some(k)
                } else {
                    None
                };
                match Self::new(plan, key.as_deref()) {
                    Ok(next) => *self = next,
                    Err(e) => self.error = e,
                }
            }
        }
    }
    fn ask(&mut self, plan: &Plan, p: Pending) {
        if self.dirty() {
            self.pending = Some(p)
        } else {
            self.switch(plan, p)
        }
    }
    fn clear(&mut self) {
        self.info.clear();
        self.error.clear();
        self.previous = false
    }
    fn change(&mut self, kind: usize) {
        if kind == self.draft.mode() {
            return;
        }
        let mut v = self.draft.base.clone();
        let mut fm = eingabe::initial(kind);
        fm.base = self.draft.build().map_or(v.form.base, |q| q.form.base);
        v.form = fm;
        v.origin = None;
        v.guide = if kind == 2 {
            self.profiles
                .0
                .iter()
                .find(|(_, d)| !d.shape.outside.closed())
                .map(|(k, _)| k.clone())
        } else {
            None
        };
        self.draft = Inputs::from(v);
        self.view = View::default();
        self.clear()
    }
    pub(super) fn shown(&self) -> R<Body> {
        if let Some(q) = &self.review {
            if self.previous || q.after.is_none() {
                return q.before.clone().ok_or("Kein vorheriger Körper.".into());
            }
            return q.after.clone().ok_or("Der Körper wird entfernt.".into());
        }
        let mut item = self.draft.build()?;
        if let Some(v) = self.offer.as_ref().filter(|_| !self.previous) {
            item.form = v.request;
            item.origin = Some(v.clone())
        }
        if item.sketch.is_empty() {
            return Err("Zuerst einen geschlossenen Querschnitt wählen.".into());
        }
        Ok(item)
    }
    pub(super) fn receive(&mut self, v: auftrag::Origin) -> R<()> {
        v.check()?;
        let mut body = self.draft.build()?;
        if self.task != v.task || body.form != v.original || self.stale {
            return Err("Die Eingabe hat sich geändert. Den Auftrag erneut prüfen.".into());
        }
        body.form = v.request;
        body.geometry(&self.profiles)?
            .skin(modell::DISPLAY, 120000)
            .map_err(explain)?;
        self.clear();
        self.previous = false;
        self.offer = Some(v);
        self.side = true;
        self.prompt = true;
        self.view.fit();
        Ok(())
    }
    pub(super) fn direct(&mut self) -> R<()> {
        let fm = self.draft.build()?.form;
        self.receive(auftrag::direct(&self.task, fm)?)
    }
    pub(super) fn accept(&mut self) -> R<()> {
        let v = self.offer.as_ref().ok_or("Kein Maßvorschlag.")?;
        let mut item = self.draft.build()?;
        if v.task != self.task || self.stale || v.original != item.form {
            return Err("Den Vorschlag nach einer Änderung erneut prüfen.".into());
        }
        v.check()?;
        item.form = v.request;
        item.origin = self.offer.take();
        self.draft = Inputs::from(item);
        self.prompt = false;
        self.task.clear();
        self.side = false;
        self.clear();
        self.info = "Die Maße sind im Entwurf. Von Hand anpassen oder prüfen.".into();
        Ok(())
    }
    pub(super) fn prepare(&mut self, plan: &Plan, remove: bool) -> R<()> {
        if !self.current(plan) {
            return Err("Der Stand hat sich geändert. Bauteil neu öffnen.".into());
        }
        if self.offer.is_some() || self.job.is_some() || self.voice {
            return Err("Den Auftrag zuerst abschließen.".into());
        }
        let item = if remove {
            None
        } else {
            Some(self.draft.build()?)
        };
        let added = self
            .extras
            .iter()
            .filter(|(k, _)| item.as_ref().is_some_and(|v| v.references(k)))
            .cloned()
            .collect::<Vec<_>>();
        self.review = Some(Receipt::prepare(plan, self.key.as_deref(), item, &added)?);
        self.clear();
        self.side = true;
        Ok(())
    }
    fn submit(&mut self, plan: &mut Plan) -> R<()> {
        if !self.current(plan) {
            return Err("Geänderter Stand. Freigabe zurückgenommen.".into());
        }
        let change = self.review.as_ref().ok_or("Den Stand zuerst prüfen.")?;
        change.apply(plan)?;
        plan.note(
            if let Some(q) = change.will {
                format!(
                    "Profilkörper übernommen · {} · Strg+Z nimmt die Änderung zurück.",
                    mass(q.volume)
                )
            } else {
                "Körper entfernt. Die Zeichnungen bleiben erhalten.".to_owned()
            },
            false,
        );
        self.close = true;
        Ok(())
    }
    fn export(&mut self, plan: &Plan) -> R<()> {
        if !self.current(plan) || self.job.is_some() || self.offer.is_some() {
            return Err("Zuerst die Eingaben prüfen.".into());
        }
        let item = self.draft.build()?;
        let out = ausgabe::Output::new(
            &plan.book,
            &item,
            &self.profiles,
            self.view.fraction,
            self.view.eps(),
        )?;
        if let Some(t) = out.choose()? {
            self.info = t
        }
        Ok(())
    }
    fn local(&mut self, plan: &Plan, ctx: &Context) -> R<()> {
        let expected = self.draft.build()?;
        expected.source(&self.profiles)?;
        let form = expected.form;
        auftrag::request(&self.task, "local", form.motion)?;
        let text = self.task.clone();
        let server = plan.server.clone();
        let context = ctx.clone();
        let (tx, rx) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let cancelled = stopped.clone();
        std::thread::Builder::new()
            .name("Profilkörper · lokaler Auftrag".into())
            .spawn(move || {
                let result = auftrag::local(form, server, text, &cancelled);
                let _ = tx.send(result);
                context.request_repaint()
            })
            .map_err(|e| e.to_string())?;
        self.clear();
        self.job = Some(Job {
            rx,
            stopped,
            begin: Instant::now(),
            expected,
        });
        Ok(())
    }
    fn poll(&mut self, plan: &mut Plan, ctx: &Context) {
        self.stale = !self.current(plan);
        let Some(v) = &self.job else { return };
        let result = match v.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(150));
                return;
            }
            Err(_) => Err("Der lokale Auftrag wurde unterbrochen.".into()),
            Ok(v) => v,
        };
        let valid = self.draft.build().as_ref().ok() == Some(&v.expected) && !self.stale;
        self.job = None;
        match result {
            Ok((server, o)) if valid => {
                plan.server = Some(server);
                if let Err(err) = self.receive(o) {
                    self.error = err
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
        self.open && self.pad.as_ref().is_some_and(|p| p.dirty())
    }
    pub(crate) fn transcript(&mut self, r: R<String>) {
        self.voice = false;
        if let Some(v) = self.pad.as_mut() {
            v.voice = false;
            match r {
                Ok(s) => {
                    v.task = s;
                    v.info = "Diktat prüfen. Es wurde noch kein Maß geändert.".into()
                }
                Err(e) => v.error = e,
            }
        }
    }
}
impl Plan {
    pub(crate) fn form_from_profile(&mut self, profile: &str) -> R<Form> {
        let mut pad = Pad::new(self, None)?;
        let d = pad
            .profiles
            .0
            .get(profile)
            .ok_or("Bitte das Geschoss des Profils öffnen.")?;
        if !d.shape.outside.closed() {
            return Err("Einen geschlossenen Querschnitt wählen.".into());
        }
        let mut body = pad.draft.base.clone();
        body.sketch = profile.into();
        body.name = d.title.clone();
        body.form.base = d.z;
        let form = body.form;
        pad.initial = Inputs::from(body);
        pad.draft = pad.initial.clone();
        self.former = Editor {
            open: true,
            voice: false,
            pad: Some(Box::new(pad)),
        };
        Ok(form)
    }
    pub(crate) fn open_former(&mut self, task: &str) {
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
            self.note("Die laufende Änderung zuerst abschließen.", true);
            return;
        }
        let floor = self.book.identity.part("storey", self.book.index());
        let key = self
            .book
            .solids
            .0
            .iter()
            .rev()
            .find(|(_, v)| {
                v.source(&self.book.sketches)
                    .is_ok_and(|d| d.floor == floor)
                    && auftrag::procedure(task).is_none_or(|i| eingabe::kind(v.form) == i)
            })
            .map(|(k, _)| k.as_str());
        match Pad::new(self, key) {
            Ok(mut pad) => {
                if !task.is_empty() {
                    if let Some(i) = auftrag::procedure(task) {
                        pad.change(i)
                    }
                    pad.task = task.to_owned();
                    pad.prompt = true;
                    pad.side = true;
                    if let Err(e) = pad.direct() {
                        pad.error = e
                    }
                }
                self.former = Editor {
                    open: true,
                    voice: false,
                    pad: Some(Box::new(pad)),
                };
            }
            Err(e) => self.note(e, true),
        }
    }
    pub(crate) fn former_ui(&mut self, ctx: &Context) {
        let Some(mut q) = self.former.pad.take() else {
            self.former.open = false;
            return;
        };
        q.poll(self, ctx);
        q.show(self, ctx);
        if q.close {
            self.former = Editor::default();
            if q.voice {
                self.dictation = None
            }
            if q.cut {
                self.open_cut("");
            } else if let Some(id) = q.draw {
                self.open_profile_by_key(id.as_deref())
            }
        } else {
            self.former.voice = q.voice;
            self.former.pad = Some(q)
        }
    }
}
