use super::*;
use crate::{
    app::{bold, txt, INK, RED, SUB, TEAL},
    detail_ui::button,
    konto::bild::{Approval, Flight},
};
use eframe::egui::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};
mod beleg;
mod leinwand;
pub(in crate::laserscan::modell) use beleg::ProofView;
enum Asset {
    Image(Original),
    Crop(Clip),
    Local(Reply, Method, Arc<crate::lokal::Backend>),
}
struct Job {
    rx: mpsc::Receiver<Result<Asset>>,
    stop: Arc<AtomicBool>,
    name: &'static str,
    started: Instant,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Area,
    Review,
    Send,
    Result,
}
pub(in crate::laserscan::modell) struct Editor {
    target: Target,
    initial: Cut,
    state: Page,
    original: Option<Arc<Original>>,
    selection: Option<Bounds>,
    clip: Option<Clip>,
    tex: Option<(bool, TextureHandle)>,
    start: Option<[f32; 2]>,
    job: Option<Job>,
    ticket: Option<Approval>,
    flight: Option<(Flight, String)>,
    proposal: Option<Proposal>,
    choice: Class,
    approved: bool,
    prior: Option<Box<Decision>>,
    issue: String,
    info: String,
    pane: bool,
}
impl Editor {
    pub(in crate::laserscan::modell) fn new(
        ix: [usize; 3],
        c: &Cut,
        source: Option<&Opening>,
    ) -> Self {
        Self {
            target: Target::new(ix, c).observed(Cut::sill_pair(source)),
            initial: c.clone(),
            state: Page::Area,
            original: None,
            selection: None,
            clip: None,
            tex: None,
            start: None,
            job: None,
            ticket: None,
            flight: None,
            proposal: None,
            choice: c.label,
            approved: false,
            prior: c.picture.clone(),
            issue: String::new(),
            info: String::new(),
            pane: false,
        }
    }
    #[cfg(test)]
    pub(in crate::laserscan::modell) fn busy(&self) -> bool {
        self.job.is_some() || self.flight.is_some()
    }
    fn reset(&mut self) {
        self.ticket = None;
        self.proposal = None;
        self.flight = None;
        self.job = None;
        self.approved = false;
        self.pane = false;
        self.issue.clear();
        self.info.clear();
    }
    pub(in crate::laserscan::modell) fn escape(&mut self) -> bool {
        if self.job.is_some() || self.flight.is_some() {
            self.abort();
            return false;
        }
        if self.state != Page::Area {
            self.back();
            return false;
        }
        self.reset();
        true
    }
    fn abort(&mut self) {
        let sent = self.flight.is_some();
        self.reset();
        if sent {
            self.state = Page::Review;
            self.info="Antwort verworfen. Eine bereits übermittelte Anfrage kann trotzdem Kontingent verbrauchen.".into()
        } else {
            self.info = "Prüfung beendet. Spätere Ergebnisse werden verworfen.".into()
        }
    }
    fn back(&mut self) {
        self.reset();
        if self.state == Page::Review {
            self.state = Page::Area;
            self.clip = None
        } else {
            self.state = Page::Review
        }
    }
    fn image(&mut self, source: Original) {
        self.reset();
        self.start = None;
        self.selection = None;
        self.tex = None;
        self.clip = None;
        self.state = Page::Area;
        if let Some(proof) = self.prior.as_ref() {
            if proof.proof.source == source.sha {
                self.selection = Some(proof.proof.bounds);
                self.info =
                    "Die Originaldatei stimmt. Der gespeicherte Bereich ist markiert.".into();
            } else {
                self.info = "Andere Aufnahme als im bisherigen Beleg.".into()
            }
        }
        if source.example && self.selection.is_none() {
            self.selection = Some(probe::AREA)
        }
        self.original = Some(Arc::new(source))
    }
    fn crop(&mut self, c: Clip) {
        self.reset();
        if let Some(prev) = self
            .prior
            .as_ref()
            .filter(|v| v.proof.bounds == c.trace.bounds && v.proof.source == c.trace.source)
        {
            if prev.proof.rgb == c.trace.rgb {
                self.info =
                    "Der gewählte Ausschnitt stimmt pixelgenau mit dem Beleg überein.".into()
            } else {
                self.issue =
                    "Die Bildpixel im Ausschnitt weichen vom gespeicherten Beleg ab.".into()
            }
        }
        self.state = Page::Review;
        self.tex = None;
        self.clip = Some(c);
    }
    fn suggest(&mut self, response: Reply, method: Method) {
        self.reset();
        self.choice = response.klasse.label();
        self.proposal = Some(Proposal {
            response,
            target: self.target.clone(),
            method,
            trace: self.clip.as_ref().unwrap().trace.clone(),
        });
        self.state = Page::Result;
        self.pane = true;
    }
    fn launch<F>(&mut self, ctx: &Context, name: &'static str, work: F)
    where
        F: FnOnce(&AtomicBool) -> Result<Asset> + Send + 'static,
    {
        self.reset();
        let c = ctx.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (tx, rx) = mpsc::channel();
        self.job = Some(Job {
            rx,
            stop,
            name,
            started: Instant::now(),
        });
        std::thread::spawn(move || {
            let result = work(&flag);
            let _ = tx.send(result);
            c.request_repaint()
        });
    }
    fn poll(&mut self, p: &mut Plan, e: &mut Edit) -> Result<()> {
        if let Some(j) = self.job.as_ref() {
            let val = match j.rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
                Err(_) => Err("Bildprüfung unterbrochen.".into()),
            };
            self.job = None;
            match val? {
                Asset::Image(o) => self.image(o),
                Asset::Crop(c) => self.crop(c),
                Asset::Local(reply, method, backend) => {
                    self.recheck(e, p)?;
                    p.server.get_or_insert(backend);
                    self.suggest(reply, method)
                }
            }
        }
        if let Some((flight, _)) = &self.flight {
            if let Some(result) = flight.poll(&p.konto) {
                let (_, slug) = self.flight.take().unwrap();
                self.state = Page::Review;
                self.recheck(e, p)?;
                let answer = Reply::parse(&result?)?;
                self.suggest(answer, Method::Account(slug));
            }
        }
        Ok(())
    }
    fn recheck(&self, e: &mut Edit, p: &Plan) -> Result<()> {
        e.current(p)?;
        if *self.target.current(e)? != self.initial {
            return Err("Die Zuordnung der Öffnung hat sich geändert. Erneut prüfen.".into());
        }
        Ok(())
    }
    fn prepare(&mut self, p: &Plan, e: &mut Edit) -> Result<()> {
        self.recheck(e, p)?;
        let c = self
            .clip
            .as_ref()
            .ok_or("Erst einen Bildausschnitt wählen.")?;
        let ticket = p
            .konto
            .stage_image(RULES, self.target.task(), c.png.clone())?;
        self.reset();
        self.ticket = Some(ticket);
        self.state = Page::Send;
        Ok(())
    }
    fn transfer(&mut self, p: &Plan, e: &mut Edit, ctx: &Context) -> Result<()> {
        if !self.approved {
            return Err("Zuerst den Inhalt der Freigabe prüfen.".into());
        }
        self.recheck(e, p)?;
        let permit = self.ticket.take().ok_or("Freigabe fehlt.")?;
        self.state = Page::Review;
        self.approved = false;
        let slug = permit.profile().2.to_owned();
        let job = permit.send(
            &p.konto,
            &self.target.task(),
            &self.clip.as_ref().ok_or("Ausschnitt fehlt.")?.png,
            ctx,
        )?;
        self.flight = Some((job, slug));
        Ok(())
    }
    fn apply(&mut self, p: &Plan, e: &mut Edit) -> Result<()> {
        self.recheck(e, p)?;
        let proposal = self.proposal.as_ref().ok_or("Vorschlag fehlt.")?;
        proposal.apply(
            self.target.current(e)?,
            self.clip.as_ref().ok_or("Ausschnitt fehlt.")?,
            self.choice,
        )
    }
    pub(in crate::laserscan::modell) fn sample(&mut self, k: usize) -> Result<()> {
        if k == 65 {
            self.image(probe::sample()?);
        } else if k == 66 {
            self.crop(self.original.as_ref().unwrap().crop(probe::AREA)?);
        } else if k == 67 {
            let clip = self.clip.as_ref().unwrap();
            self.suggest(Reply::local(&clip.hints, self.target.mm[2]), Method::Edges)
        } else if k == 68 {
            self.suggest(probe::fake()?, Method::Example);
            self.choice = Class::Window;
        }
        Ok(())
    }
}
