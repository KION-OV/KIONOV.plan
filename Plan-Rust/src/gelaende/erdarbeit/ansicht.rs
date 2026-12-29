use super::*;
use bilanz::{number, partial, plain};
use eframe::egui::Context;
mod flaeche;
mod werte;
#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub voice: bool,
    pub(super) process: Option<Box<Pad>>,
}
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Input {
    pub(super) stock: Option<Terrain>,
    pub(super) plane: [String; 5],
    pub(super) second: Option<Terrain>,
    pub(super) source: Option<Trace>,
    pub(super) levels: String,
    pub(super) datum: String,
    pub(super) stage: Stage,
    pub(super) lines: bool,
    pub(super) design_3d: bool,
    pub(super) show: bool,
}
fn strings(g: Grade) -> [String; 5] {
    [g.x, g.y, g.z, g.sx, g.sy].map(plain)
}
fn initial(t: &Terrain) -> Grade {
    let first = &t.points[0];
    Grade {
        x: first.p.x,
        y: first.p.y,
        z: first.z,
        sx: 0.,
        sy: 0.,
    }
}
impl Input {
    fn start(s: &Site) -> Self {
        let work = s.work.as_deref();
        let (g, second) = match work.map(|v| &v.design) {
            Some(Target::Plane(h)) => (*h, None),
            other => (
                s.land.as_ref().map(initial).unwrap_or_default(),
                other.and_then(|m| {
                    if let Target::Points(q) = m {
                        Some(q.clone())
                    } else {
                        None
                    }
                }),
            ),
        };
        Self {
            stock: s.land.clone(),
            plane: strings(g),
            second,
            source: work.and_then(|w| w.origin.clone()),
            levels: work
                .map(|w| plain(w.interval))
                .unwrap_or_else(|| "0,5".into()),
            datum: plain(s.datum),
            stage: work.map(|w| w.display).unwrap_or_default(),
            lines: work.map(|w| w.lines).unwrap_or(true),
            design_3d: work.is_some_and(|w| w.design_3d),
            show: s.show_land,
        }
    }
    pub(super) fn stock(&self) -> R<&Terrain> {
        self.stock
            .as_ref()
            .ok_or_else(|| "Zuerst den Bestand einlesen oder den Geländekeil laden.".into())
    }
    pub(super) fn grade(&self) -> R<Grade> {
        let [x, y, z, sx, sy] = self.plane.each_ref().map(|x| number(x));
        let h = Grade {
            x: x?,
            y: y?,
            z: z?,
            sx: sx?,
            sy: sy?,
        };
        h.valid()?;
        Ok(h)
    }
    fn target(&self) -> R<Target> {
        match &self.second {
            Some(t) => Ok(Target::Points(t.clone())),
            None => Ok(Target::Plane(self.grade()?)),
        }
    }
    pub(super) fn step(&self) -> R<f64> {
        number(&self.levels).and_then(|x| {
            if (0.005..=250.).contains(&x) {
                Ok(x)
            } else {
                Err("Der Höhenabstand muss zwischen 0,005 m und 250 m liegen.".into())
            }
        })
    }
    fn inputs(&self) -> R<Calculation> {
        let z = number(&self.datum)?;
        if z.abs() > 10_000. {
            return Err("Das Projektnull muss zwischen −10.000 und 10.000 m liegen.".into());
        }
        self.step()?;
        Calculation::build(self.stock()?, &self.target()?)
    }
    pub(super) fn saved(&self, base: &Site, q: &Calculation) -> R<Site> {
        let mut s = base.clone();
        s.land = self.stock.clone();
        s.datum = number(&self.datum)?;
        s.show_land = self.show;
        let design = self.target()?;
        let forms = base.work.as_ref().and_then(|w| w.forms.clone());
        if forms.is_some() && (base.land != s.land || (base.datum-s.datum).abs()>1e-8
            || base.work.as_ref().is_some_and(|w| w.design != design)) {
            return Err("Die Geländeformen sind an diesen Stand gebunden. Vor einem Wechsel der Messung oder Planung die Formen im 3D-Editor zurücksetzen.".into());
        }
        let w = Work {
            version: VER,
            source: code(self.stock()?),
            design,
            forms,
            origin: self.source.clone(),
            interval: self.step()?,
            lines: self.lines,
            display: self.stage,
            design_3d: self.design_3d,
            totals: q.result.totals,
        };
        s.work = Some(Box::new(w));
        s.validate()?;
        Ok(s)
    }
}
pub(super) struct Pad {
    pub(super) uid: String,
    revision: u64,
    pub(super) base: Site,
    pub(super) initial: Input,
    pub(super) form: Input,
    pub(super) calc: Option<Calculation>,
    pub(super) contours: Vec<Isoline>,
    pub(super) pinned: Option<Point>,
    pub(super) pointer: Option<Point>,
    pub(super) error: String,
    pub(super) info: String,
    pub(super) invalid: String,
    pub(super) side: bool,
    pub(super) task: String,
    pub(super) ask: bool,
    pub(super) proposal: Option<Trace>,
    pub(super) previous: bool,
    pub(super) proposal_image: Option<(Calculation, Vec<Isoline>)>,
    pub(super) reading: bool,
    pub(super) discard: bool,
    pub(super) close: bool,
    pub(super) confirm: Option<Site>,
    pub(super) failure: bool,
    pub(super) accepted_gap: bool,
    pub(super) show_edges: bool,
    controls: Option<R<Vec<hanghaus::Control>>>,
    pub(super) scale: f32,
    pub(super) pan: eframe::egui::Vec2,
}
impl Pad {
    pub(super) fn new(p: &Plan) -> Self {
        let base = p.book.site.clone();
        let form = Input::start(&base);
        let mut s = Self {
            uid: p.book.meta.uid.clone(),
            revision: p.revision.current(),
            base,
            initial: form.clone(),
            form,
            calc: None,
            contours: vec![],
            pinned: None,
            pointer: None,
            error: String::new(),
            info: String::new(),
            invalid: String::new(),
            side: false,
            task: String::new(),
            ask: false,
            proposal: None,
            proposal_image: None,
            previous: false,
            reading: false,
            discard: false,
            close: false,
            confirm: None,
            failure: false,
            accepted_gap: false,
            show_edges: false,
            controls: None,
            scale: 1.,
            pan: eframe::egui::Vec2::ZERO,
        };
        s.recalc();
        s
    }
    pub(super) fn pending(&self) -> bool {
        self.initial != self.form
            || self.proposal.is_some()
            || self.confirm.is_some()
            || !self.task.trim().is_empty()
            || self.reading
    }
    fn fit(&mut self) {
        self.scale = 1.;
        self.pan = eframe::egui::Vec2::ZERO;
        self.pinned = None
    }
    pub(super) fn recalc(&mut self) {
        self.error.clear();
        self.info.clear();
        self.confirm = None;
        self.invalid.clear();
        self.calc = None;
        self.accepted_gap = false;
        self.contours.clear();
        if self.form.stock.is_none() {
            return;
        }
        match self.form.inputs() {
            Ok(c) => {
                if self.form.lines {
                    match self
                        .form
                        .step()
                        .and_then(|step| c.lines(self.form.stage, step))
                    {
                        Ok(lines) => self.contours = lines,
                        Err(e) => self.invalid = e,
                    }
                }
                self.calc = Some(c)
            }
            Err(e) => self.invalid = e,
        }
    }
    pub(super) fn stock(&mut self, t: Terrain) {
        let g = initial(&t);
        self.form.plane = strings(g);
        self.form.stock = Some(t);
        self.controls = None;
        self.form.source = None;
        self.form.second = None;
        self.form.show = true;
        self.fit();
        self.recalc()
    }
    pub(super) fn example(&mut self) -> R<()> {
        self.stock(Terrain::parse(KEIL, "Keil · Bestand.csv".into())?);
        self.form.datum = "129".into();
        self.form.plane = strings(Grade {
            z: 129.,
            ..Grade::default()
        });
        self.form.stage = Stage::Earth;
        self.form.lines = true;
        self.form.levels = "0,5".into();
        self.form.design_3d = false;
        self.recalc();
        self.info = "Beispiel · 12 × 8 m mit 3 m Höhenunterschied.".into();
        self.valid().map(|_| ())
    }
    pub(super) fn partial(&mut self) -> R<()> {
        self.set_second(Terrain::parse(TEIL, "Teilfläche · Planung.csv".into())?);
        self.valid().map(|_| ())
    }
    fn set_second(&mut self, t: Terrain) {
        self.form.second = Some(t);
        self.form.source = None;
        self.form.stage = Stage::Earth;
        self.fit();
        self.recalc()
    }
    pub(super) fn read(&mut self, second: bool, path: &Path) -> R<()> {
        // Eine Zielfläche im Landessystem liegt am Nullpunkt des Bestands.
        let mut vorgabe = self.base.vorgabe(false);
        if let (true, None, Some(t)) = (second, vorgabe.lage, &self.form.stock) {
            vorgabe.lage = einlesen::nullpunkt(&t.source).map(|l| (l, None));
        }
        let e = einlesen::datei(path, &vorgabe)?;
        let t = e.land;
        if second {
            self.set_second(t)
        } else {
            self.stock(t)
        }
        self.info = "Neue Höhen eingelesen. Bezugshöhe und Höhenlinien prüfen.".into();
        for h in e.meldungen {
            self.info.push('\n');
            self.info.push_str(&h);
        }
        Ok(())
    }
    pub(super) fn order(&mut self, text: &str) -> R<()> {
        self.task = text.trim().to_owned();
        self.ask = true;
        self.side = true;
        self.proposal = None;
        self.proposal_image = None;
        self.previous = false;
        if self.form.second.is_some() {
            return Err("Zum Planum wechseln. Eine zweite Messfläche wird nicht verändert.".into());
        }
        self.valid()?;
        let quote = Trace::create(self.form.stock()?, self.form.grade()?, &self.task)?;
        let preview = Calculation::build(self.form.stock()?, &Target::Plane(quote.request))?;
        let lines = if self.form.lines {
            preview.lines(self.form.stage, self.form.step()?)?
        } else {
            vec![]
        };
        self.proposal = Some(quote);
        self.proposal_image = Some((preview, lines));
        self.error.clear();
        self.info.clear();
        Ok(())
    }
    pub(super) fn accept(&mut self) -> R<()> {
        let receipt = self.proposal.as_ref().ok_or("Vorschlag fehlt.")?;
        let land = self.form.stock()?;
        receipt.verify(land)?;
        if receipt.initial != self.form.grade()?
            || self.form.second.is_some()
            || self.task.trim() != receipt.task
        {
            return Err("Die Eingabe hat sich geändert. Auftrag erneut auswerten.".into());
        }
        self.form.plane = strings(receipt.request);
        self.form.source = self.proposal.take();
        self.proposal_image = None;
        self.ask = false;
        self.task.clear();
        self.side = false;
        self.recalc();
        self.valid()?;
        self.info = "Höhe und Neigung im Entwurf. Die Werte lassen sich weiter anpassen.".into();
        Ok(())
    }
    pub(super) fn valid(&self) -> R<&Calculation> {
        if !self.invalid.is_empty() {
            return Err(self.invalid.clone());
        }
        self.calc
            .as_ref()
            .ok_or_else(|| "Zuerst ein Gelände einlesen.".into())
    }
    pub(super) fn current(&self, p: &Plan) -> R<()> {
        if self.base != p.book.site
            || self.uid != p.book.meta.uid
            || self.revision != p.revision.current()
            || p.proposal.is_some()
            || p.job.is_some()
        {
            return Err("Der Projektstand hat sich geändert. Erdarbeiten neu öffnen.".into());
        }
        Ok(())
    }
    pub(super) fn prepare(&mut self, p: &Plan, remove: bool) -> R<()> {
        self.current(p)?;
        if self.ask || self.proposal.is_some() || self.reading {
            return Err("Erst den Auftrag abschließen.".into());
        }
        let s = if remove {
            if self.base.work.is_none() {
                return Err("Keine Übernahme vorhanden.".into());
            }
            let mut s = self.base.clone();
            s.work = None;
            s
        } else {
            self.form.saved(&self.base, self.valid()?)?
        };
        if s == self.base {
            return Err("Die Geländeplanung ist unverändert.".into());
        }
        self.confirm = Some(s);
        self.accepted_gap = false;
        self.error.clear();
        self.info.clear();
        self.side = true;
        Ok(())
    }
    pub(super) fn apply(&mut self, p: &mut Plan) -> R<()> {
        let s = self
            .confirm
            .as_ref()
            .ok_or("Zuerst die Geländeplanung prüfen.")?;
        self.current(p)?;
        if let Some(q) = s.work.as_ref() {
            if partial(q.totals) && !self.accepted_gap {
                return Err("Zuerst die nicht erfassten Ränder prüfen.".into());
            }
            if *s != self.form.saved(&self.base, self.valid()?)? {
                return Err("Die Höhen haben sich geändert. Bilanz neu prüfen.".into());
            }
        }
        s.validate()?;
        let mut b = p.book.clone();
        b.site = s.clone();
        p.try_commit_all(p.doc.clone(), b, false)?;
        p.view.renderer.invalidate();
        p.section.cache = None;
        p.out.local = None;
        p.out.last_folder.clear();
        p.note(
            if s.work.is_some() {
                "Erdarbeiten übernommen. Strg+Z nimmt die Änderung zurück."
            } else {
                "Geländeplanung entfernt. Bestand bleibt erhalten."
            },
            false,
        );
        self.close = true;
        Ok(())
    }
}
impl Editor {
    pub(crate) fn pending(&self) -> bool {
        self.open && self.process.as_ref().is_some_and(|v| v.pending())
    }
    pub(crate) fn transcript(&mut self, r: R<String>) {
        self.voice = false;
        if let Some(v) = self.process.as_mut() {
            v.reading = false;
            match r {
                Ok(s) => {
                    v.task = s;
                    v.info = "Transkription vor der Berechnung prüfen.".into()
                }
                Err(e) => v.error = e,
            }
        }
    }
}
impl Plan {
    pub(crate) fn open_earthwork(&mut self, s: &str) {
        if self.grading.open || !self.aussenbereich_offen() {
            return;
        }
        let mut desk = Pad::new(self);
        if !s.trim().is_empty() {
            if let Err(e) = desk.order(s) {
                desk.error = e
            }
        }
        self.grading = Editor {
            open: true,
            voice: false,
            process: Some(Box::new(desk)),
        }
    }
    pub(crate) fn grading_ui(&mut self, c: &Context) {
        let mut st = std::mem::take(&mut self.grading);
        if let Some(mut v) = st.process.take() {
            v.failure = v.current(self).is_err();
            v.show(c, self);
            st.voice = v.reading;
            if !v.close {
                st.process = Some(v);
                self.grading = st
            }
        }
    }
}
