//! Wandbegleitung im Grundriss. Der Versand eines Sprachabschnitts an
//! die OpenAI API ist unabhängig vom KI-Gespräch separat wählbar.
use crate::{
    app::*,
    detail::{Basis, Spec},
    kern::*,
};
use eframe::egui::*;
use crate::sprache::Phase;
mod diktatzeit;
#[cfg(windows)]
mod liveaudio;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver},
    Arc,
};

enum Event {
    #[cfg(windows)]
    Connected,
    #[cfg(windows)]
    Caption(bool,String),
    Ready,
    Quiet,
    Hearing,
    Stage(Option<Phase>, std::time::Instant),
    LostTarget(std::time::Instant),
    Speech(std::time::Instant, gespraech::Auftrag, Vec<u32>),
    Retry(std::time::Instant, String),
    #[cfg(test)]
    Text(String),
    Error(String),
}
#[derive(Default)]
struct Duplex {
    pause: Arc<AtomicBool>,
    closed: bool,
    played: bool,
    resume: Option<std::time::Instant>,
}
struct Mic {
    gate: Duplex,
    stop: Arc<AtomicBool>,
    events: Receiver<Event>,
}
impl Drop for Mic {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
impl Mic {
    fn start(ctx: &Context, italian: bool, prepared: crate::sprache::Preparation, api: bool) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (send, events) = mpsc::channel();
        let (input, output) = mpsc::sync_channel(6);
        let gate = Duplex::default();
        let pause = gate.pause.clone();
        let flag = stop.clone();
        let tx = send.clone();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let mut stream = crate::mikro::Stream::default();
            while !flag.load(Ordering::Acquire) {
                if pause.load(Ordering::Acquire) {
                    // Eine Vorleseanfrage kann auch zwischen zwei Sätzen eintreffen.
                    // Vor der Bestätigung alle wartenden Eingabepuffer freigeben.
                    stream = crate::mikro::Stream::default();
                    if tx.send(Event::Quiet).is_err() { break; }
                    c.request_repaint();
                    while pause.load(Ordering::Acquire) && !flag.load(Ordering::Acquire) {
                        std::thread::sleep(std::time::Duration::from_millis(25));
                    }
                    if tx.send(Event::Ready).is_err() { break; }
                    c.request_repaint();
                    continue;
                }
                match stream.sentence(&flag, &pause) {
                    Ok(None) => continue,
                    Ok(Some(crate::mikro::Recording::Gap(at))) => {
                        if tx.send(Event::Hearing).is_err() { break; }
                        let error = if italian { "Audio interrotto. Indica di nuovo gli oggetti e ripeti la frase." }
                            else { "Aufnahmelücke. Bitte erneut zeigen und den Satz wiederholen." };
                        if tx.send(Event::Retry(at,error.into())).is_err() { break; }
                        c.request_repaint();
                    }
                    Ok(Some(crate::mikro::Recording::Sentence(start,audio))) => {
                        if flag.load(Ordering::Acquire) {
                            break;
                        }
                        // Die Transkription darf den Zähler nicht vor der Aufnahme erreichen.
                        if tx.send(Event::Hearing).is_err() { break; }
                        if input.try_send((start,audio)).is_err() {
                            let _ = tx.send(Event::Retry(start,
                                "Diktat zu schnell. Bitte zuletzt Gesagtes wiederholen.".into(),
                            ));
                            c.request_repaint();
                            continue;
                        }
                        c.request_repaint();
                    }
                    Err(e) => {
                        let _ = tx.send(Event::Error(e));
                        c.request_repaint();
                        break;
                    }
                }
            }
        });
        let flag = stop.clone();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let mut session = match crate::sprache::Dialog::start(prepared,italian,api) {
                Ok(session) => session,
                Err(e) => {
                    flag.store(true, Ordering::Release);
                    let _ = send.send(Event::Error(e));
                    c.request_repaint();
                    return;
                }
            };
            while let Ok((start,audio)) = output.recv() {
                if flag.load(Ordering::Acquire) {
                    break;
                }
                let mut pointing = false;
                let result = session.hear_tracked(audio, &flag, |phase| {
                    pointing |= matches!(phase, Phase::Verify | Phase::Align);
                    let _ = send.send(Event::Stage(Some(phase), std::time::Instant::now()));
                    c.request_repaint();
                });
                let _ = send.send(Event::Stage(None, std::time::Instant::now()));
                if pointing && result.is_err() {
                    let _ = send.send(Event::LostTarget(start));
                }
                let event = match result {
                    Ok((words,marks)) => Event::Speech(start, words.into(), marks),
                    Err(e) if !session.failed => Event::Retry(start, e),
                    Err(e) => Event::Error(e),
                };
                let failed = matches!(event, Event::Error(_));
                if send.send(event).is_err() {
                    break;
                }
                c.request_repaint();
                if failed {
                    flag.store(true, Ordering::Release);
                    break;
                }
            }
        });
        Self { stop, events, gate }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Inside,
    Reverse,
    Materials,
}
fn parse(s: &str) -> Result<Vec<Step>, String> {
    let s = s
        .to_lowercase()
        .replace("innen wand", "innenwand")
        .replace("bezugs linie", "bezugslinie");
    let words = s.split(|c: char| !c.is_alphabetic()).collect::<Vec<_>>();
    if words.iter().any(|w| {
        matches!(
            *w,
            "keine"
                | "kein"
                | "nicht"
                | "außenwand"
                | "aussenwand"
                | "löschen"
                | "abbrechen"
                | "ohne"
                | "statt"
                | "entfernen"
                | "rückgängig"
        )
    }) {
        return Err("Mehrdeutig. Bitte Schritt unten direkt wählen.".into());
    }
    let mut steps = vec![];
    for w in &words {
        let step = match *w {
            "innenwand" | "trennwand" => Step::Inside,
            "bezugslinie" | "wandachse" | "bezugsachse"
                if s.contains("spiegel") || s.contains("umkehr") =>
            {
                Step::Reverse
            }
            "materialien" | "material" | "baustoffe" => Step::Materials,
            _ => continue,
        };
        if !steps.contains(&step) {
            steps.push(step)
        }
    }
    if steps.is_empty() {
        return Err("Unklarer Wandauftrag. Text korrigieren oder Schritt wählen.".into());
    }
    Ok(steps)
}
#[derive(Clone, PartialEq)]
struct Target {
    opening: Option<u32>,
    window_specs: Vec<(u32,Spec)>,
    base: Basis,
    key: String,
    floor: Option<crate::gebaeude::Reference>,
    ceiling: Option<crate::gebaeude::Plate>,
    foot: Option<crate::platte::boden::Foot>,
    stored: Option<Spec>,
    member_keys: Vec<String>,
    spec: Spec,
}
impl Target {
    fn selection(&self) -> u32 {
        self.opening.unwrap_or(self.base.wall)
    }
    fn label(&self) -> String {
        match self.opening {
            Some(id) => {
                let name = if self.base.members.iter().any(|i| i.id==id && i.kind==Kind::Window) { "Fenster" } else { "Tür" };
                format!("{name} #{id} · Wand #{}", self.base.wall)
            }
            None => format!("Wand #{} fixiert", self.base.wall),
        }
    }
    fn read(p: &Plan, selected: u32) -> Result<Self, String> {
        let plan = p.book.plan(&p.doc, selected);
        let item = plan.items.iter().find(|i| i.id == selected).ok_or("Ziel fehlt.")?;
        let opening = item.kind.is_opening().then_some(selected);
        let id = if opening.is_some() { item.host } else { selected };
        let base = Basis::read(plan, id)
            .filter(|b| b.wall == id)
            .ok_or("Bitte Wand, Tür oder Fenster wählen.")?;
        if base
            .members
            .iter()
            .any(|i| i.id != id && !i.kind.is_opening())
            || p.book.types.typed_wall(id).is_some()
        {
            return Err("Wand mit Öffnung oder Typbindung im Detail bearbeiten.".into());
        }
        Ok(Self {
            opening,
            window_specs: base.members.iter().filter(|i| i.kind == Kind::Window)
                .filter_map(|i| p.book.windows.get(&i.id).map(|s| (i.id,s.clone()))).collect(),
            key: p.book.identity.part("item", id),
            member_keys: base
                .members
                .iter()
                .map(|i| p.book.identity.part("item", i.id))
                .collect(),
            floor: p.book.reference(id),
            ceiling: p.book.house.as_ref().map(|h| {
                h.levels
                    .get(p.book.level(id) + 1)
                    .map_or_else(|| h.roof.clone(), |f| f.plate.clone())
            }),
            foot: p.book.feet.get(&id).copied(),
            stored: p.book.walls.get(&id).cloned(),
            spec: p.book.spec(&base),
            base,
        })
    }
}
struct ResultWall {
    item: Item,
    spec: Option<Spec>,
    summary: String,
}
fn analyse(target: Target, steps: Vec<Step>) -> Result<ResultWall, String> {
    let mut item = target
        .base
        .members
        .iter()
        .find(|i| i.id == target.base.wall)
        .ok_or("Wand fehlt.")?
        .clone();
    let mut spec = target.spec;
    let mut store = false;
    let mut reversed = false;
    let mut materials = false;
    for step in steps {
        match step {
            Step::Inside => {
                // Ein erneut genanntes Bauteil ist kein Auftrag, seinen
                // vorhandenen Kern oder die Putzstärken zurückzusetzen.
                if spec.partition() { continue; }
                spec.core = 115.;
                spec.inside = 15.;
                // Der Auftrag „Innenwand“ meint ohne weitere Angabe Mauerwerk.
                spec.kern_wechseln(crate::detail::material::System::Masonry);
                spec.set_partition(true);
                item.thick = spec.total() as f64 / 1000.;
                store = true;
            }
            Step::Reverse => {
                if target.base.members.len() > 1 {
                    return Err("Richtungswechsel mit Öffnung bitte im Detail bearbeiten.".into());
                }
                std::mem::swap(&mut item.a, &mut item.b);
                reversed = !reversed
            }
            Step::Materials => {
                if !spec.partition() {
                    return Err(
                        "Zuerst Innenwand wählen. Für Außenwände bitte den Detailauftrag nutzen."
                            .into(),
                    );
                }
                materials = true;
                store = true;
            }
        }
    }
    let (geometry, build) = std::thread::scope(|scope| {
        let geometry = scope.spawn(|| {
            crate::kern::validate(&Doc {
                items: vec![item.clone()],
            })?;
            Ok::<_, String>(format!(
                "{:.0} → {:.0} mm · Achse {}",
                target.base.thickness,
                item.thick * 1000.,
                if reversed {
                    "B → A (mittig)"
                } else {
                    "A → B"
                }
            ))
        });
        let build = if store {
            spec.validate(&target.base)?;
            let mut msg = format!(
                "{:.0} Putz / {:.0} {} / {:.0} Putz",
                spec.outside,
                spec.core,
                spec.core_name(),
                spec.inside
            );
            if materials {
                msg += &format!(
                    " · {:.2} m³ Kern + {:.2} m² Putz brutto",
                    target.base.area * spec.core / 1000.,
                    2. * target.base.area
                )
            }
            msg
        } else {
            "Aufbau unverändert".into()
        };
        Ok::<_, String>((
            geometry
                .join()
                .map_err(|_| "Geometrieprüfung abgebrochen.")??,
            build,
        ))
    })?;
    Ok(ResultWall {
        item,
        spec: store.then_some(spec),
        summary: format!("{geometry}   ·   {build}"),
    })
}
mod gespraech;
#[cfg(all(test,windows))]
pub(crate) use gespraech::zeigen::test_speech_sample;
#[derive(Default)]
pub(crate) struct Live {
    prepared: crate::sprache::Preparation,
    points: Box<gespraech::zeigen::Trace>,
    talk: gespraech::Talk,
    pub open: bool,
    mic: Option<Mic>,
    api_speech: bool,
    #[cfg(windows)]
    share_findings: bool,
    #[cfg(windows)]
    duplex: Option<liveaudio::Captions>,
    pending: usize,
    meter: diktatzeit::Meter,
    input: String,
    last: String,
    error: String,
    target: Option<Target>,
    steps: Vec<Step>,
    rx: Option<Receiver<Result<ResultWall, String>>>,
    preview: Option<ResultWall>,
}
impl Live {
    pub fn listening(&self) -> bool {
        self.mic.is_some()
    }
    pub fn stop(&mut self) {
        #[cfg(windows)]
        {self.duplex=None; self.share_findings=false;}
        self.prepared = Default::default();
        self.points = Default::default();
        self.talk.stop_audio();
        self.mic = None;
        self.meter = Default::default();
        self.pending = 0
    }
    fn run(&mut self, c: &Context) {
        self.schedule(Some(c.clone()))
    }
    fn schedule(&mut self, repaint: Option<Context>) {
        self.error.clear();
        self.preview = None;
        self.rx = None;
        if self.steps.is_empty() {
            return;
        }
        if let Some(t) = self.target.clone() {
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            let steps = self.steps.clone();
            std::thread::spawn(move || {
                let _ = tx.send(analyse(t, steps));
                if let Some(c) = repaint {
                    c.request_repaint()
                }
            });
        }
    }
    fn command(&mut self, c: &Context, line: String) {
        if self.talk.active {
            self.talk.submit(line);
            return;
        }
        self.last = line;
        match parse(&self.last) {
            Ok(mut steps) if steps.len() + self.steps.len() <= 12 => {
                self.steps.append(&mut steps);
                self.run(c)
            }
            Ok(_) => self.error = "Bitte diese Folge zuerst abschließen.".into(),
            Err(e) => self.error = e,
        }
    }
    fn poll(&mut self, _c: &Context) {
        while let Some(event) = self.mic.as_ref().and_then(|m| m.events.try_recv().ok()) {
            match event {
                #[cfg(windows)]
                Event::Connected => if let Some(d)=&mut self.duplex { d.connected=true; },
                #[cfg(windows)]
                Event::Caption(input,s) => if let Some(d)=&mut self.duplex {d.push(input,s);},
                Event::Ready => {
                    if let Some(m) = &mut self.mic {
                        m.gate.closed = false;
                    }
                }
                Event::Quiet => {
                    if let Some(m) = &mut self.mic {
                        m.gate.closed = true;
                    }
                }
                Event::Hearing => self.pending += 1,
                Event::Stage(phase, at) => self.meter.record(phase, at),
                Event::LostTarget(start) => self.points.lost_target(start),
                Event::Retry(start, e) => {
                    self.pending = self.pending.saturating_sub(1);
                    self.points.interrupt_pair(start);
                    if !e.starts_with("Keine Sprache") { self.error=e; }
                }
                Event::Speech(start,s,marks) => {
                    self.pending = self.pending.saturating_sub(1);
                    if self.points.inbox.len() >= 6 {
                        self.points.interrupt_pair(start);
                        self.points.lost_target(start);
                        self.error = format!("Diktat voll · nicht ausgeführt · {s}");
                        continue;
                    }
                    self.error.clear();
                    self.points.inbox.push_back((start,s,marks));
                }
                #[cfg(test)]
                Event::Text(s) => {
                    self.pending = self.pending.saturating_sub(1);
                    if !s.is_empty() {
                        self.spoken_command(_c, s.into());
                    }
                }
                Event::Error(e) => {
                    if self.talk.active { self.talk.hold(); }
                    self.stop();
                    self.error = e;
                }
            }
        }
        if let Some(out) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.rx = None;
            match out {
                Ok(w) => self.preview = Some(w),
                Err(e) => self.error = e,
            }
        }
    }
}
impl Plan {
    fn bind_live(&mut self, id: u32) {
        self.live.talk.clear_inspection();
        match Target::read(self, id) {
            Ok(t) => {
                self.live.target = Some(t);
                // Beim Setzen eines Endpunkts ist kein UI-Kontext nötig.
                self.live.schedule(None)
            }
            Err(e) => self.live.error = e,
        }
    }
    pub fn live_wall_placed(&mut self) {
        if self.live.open && self.live.target.is_none() && !self.slab_talk() {
            if let Some(i) = self.doc.items.last().filter(|i| i.kind == Kind::Wall) {
                self.bind_live(i.id)
            }
        }
    }
    fn request_live_detail(&mut self, c: &Context) -> Result<(), String> {
        let target = self
            .live
            .target
            .as_ref()
            .ok_or("Bitte zuerst eine Wand binden.")?;
        let id = target.base.wall;
        if Target::read(self, target.selection())? != *target {
            return Err("Wand geändert. Verwerfen und neu binden.".into());
        }
        let text = self.live.input.trim();
        if text.is_empty() || text.chars().count() > 1700 {
            return Err("Bitte 1 bis 1700 Zeichen für den Detailauftrag eingeben.".into());
        }
        if !self.live.steps.is_empty() {
            return Err("Bitte die Wandfolge erst übernehmen oder verwerfen.".into());
        }
        if !crate::lokal::available() {
            return Err("Lokales Sprachmodell fehlt. Wandregeln bleiben verfügbar.".into());
        }
        let request = text.to_owned();
        self.enqueue_now(c, id, request.clone());
        if self
            .ng
            .busy
            .as_ref()
            .is_some_and(|w| w.id == id && w.original.request == request)
        {
            self.live.last = format!("Detail #{id} · {request}");
            self.live.input.clear();
            self.live.error.clear();
        }
        Ok(())
    }
    fn apply_live(&mut self) -> Result<(), String> {
        let t = self.live.target.as_ref().ok_or("Wand fehlt.")?;
        let id = t.base.wall;
        let selection = t.selection();
        if &Target::read(self, selection)? != t {
            return Err("Wand geändert. Verwerfen und neu binden.".into());
        }
        let result = self.live.preview.as_ref().ok_or("Noch kein Vorschlag.")?;
        let d = crate::kern::apply(
            &self.doc,
            &[Op::Set {
                item: result.item.clone(),
            }],
        )?;
        let mut book = self.book.clone();
        if let Some(spec) = &result.spec {
            book.store(&t.base, spec)
        }
        let d = self.checked_plan(d)?;
        self.try_commit_all(d, book, true)?;
        self.live.steps.clear();
        self.live.preview = None;
        self.live.last = format!("Wand #{id} übernommen · Strg+Z macht den Schritt rückgängig");
        self.bind_live(selection);
        Ok(())
    }
    pub fn live_bar(&mut self, c: &Context) {
        self.live.poll(c);
        self.handle_pointer_speech(c);
        if self.live.rx.is_some() || self.live.listening() {
            c.request_repaint_after(std::time::Duration::from_millis(45))
        }
        let panel = TopBottomPanel::bottom("Wandbegleitung").frame(
            Frame::new()
                .fill(WHITE)
                .inner_margin(Margin::symmetric(12, 6)),
        );
        let leiste = panel.show(c, |ui| self.live_rows(ui, c)).response.rect;
        // UX-06: Die Leiste trägt ihren Namen als Reiter an der oberen Kante.
        // Nur gemalt: Höhe und Bedienung der Leiste bleiben unverändert.
        let pen = c.layer_painter(LayerId::new(Order::Middle, Id::new("Sprachbegleitung Reiter")));
        let g = pen.layout_no_wrap("Sprachbegleitung".to_owned(), sem(12.), INK);
        let feld = Rect::from_min_size(
            pos2(leiste.left() + 12., leiste.top() - g.size().y - 7.),
            g.size() + vec2(18., 8.),
        );
        pen.rect(feld, CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }, WHITE, Stroke::new(1f32, EDGE), StrokeKind::Inside);
        pen.hline(feld.x_range().shrink(1.), feld.bottom(), Stroke::new(2f32, WHITE));
        pen.galley(feld.min + vec2(9., 4.), g, INK);
        #[cfg(test)]
        c.data_mut(|d| d.insert_temp(Id::new("Sprachbegleitung Reiter"), feld));
    }
    pub fn activity_bar(&mut self, c: &Context) {
        if self.live.open {
            self.live_bar(c)
        } else if self.job.is_some()
            || self.ng.busy.is_some()
            || !self.ng.queue.is_empty()
            || !self.ng.drafts.is_empty()
        {
            TopBottomPanel::bottom("Agentenstatus")
                .frame(
                    Frame::new()
                        .fill(WHITE)
                        .inner_margin(Margin::symmetric(12, 5)),
                )
                .show(c, |ui| self.activity_row(ui));
        }
    }
    fn activity_row(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(if self.live.open {
                "Agenten · Wand lokal"
            } else {
                "Agenten"
            });
            let main = if self.job.is_some() {
                if self.konto.running() {
                    "KI-Agent arbeitet"
                } else {
                    "Lokales Modell arbeitet"
                }
            } else if self.proposal.is_some() {
                "Plan zur Prüfung"
            } else {
                "Plan frei"
            };
            ui.label(main);
            ui.separator();
            if let Some(w) = &self.ng.busy {
                ui.colored_label(
                    TEAL,
                    format!("Detail #{} · {} s", w.id, w.start.elapsed().as_secs()),
                );
            }
            let sequence = self
                .ng
                .queue
                .iter()
                .take(4)
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(" → ");
            let errors = self
                .ng
                .drafts
                .values()
                .filter(|d| !d.error.is_empty())
                .count();
            let mode = if self.ng.paused { "pausiert" } else { "warten" };
            let label = format!(
                "Details · {} {mode} {sequence} · {} bereit · {errors} Rückfragen",
                self.ng.queue.len(),
                self.ng.drafts.len() - errors
            );
            if ui.link(label).clicked() {
                self.ng.agenda = !self.ng.agenda;
            }
            if !self.live.open {
                return;
            }
            ui.separator();
            ui.colored_label(
                TEAL,
                if self.live.rx.is_some() {
                    "Parallel · Geometrie + Aufbau laufen"
                } else if self.live.preview.is_some() {
                    "Parallel · Geometrie + Aufbau geprüft"
                } else {
                    "Wand · lokale Regeln"
                },
            );
        });
    }
    fn live_rows(&mut self, ui: &mut Ui, c: &Context) {
        if self.live.talk.active {
            self.talk_ui(ui, c);
            return;
        }
        // Im normalen Testlauf niemals eine lokale Python-Laufzeit starten.
        if cfg!(all(windows, not(test))) && !self.live.listening() {
            self.live.prepared.prepare(self.live.talk.italian);
        }
        self.activity_row(ui);
        ui.horizontal_wrapped(|ui|{
            let free=self.live.steps.is_empty()&&!self.live.listening()&&self.dictation.is_none()&&self.proposal.is_none()&&self.job.is_none();
            if (self.house_mode() || self.section.open) && ui.button("Schließen").clicked() {
                self.live.stop();
                self.live.open=false;
                return;
            }
            let start=ui.add_enabled(free,Button::new(RichText::new("KI-Agent direkt").color(WHITE)).fill(crate::app::HAUPT)).clicked();
            let general=ui.add_enabled(free,Button::new("Nur Gespräch")).clicked();
            if ui.add_enabled(free,Button::new("Lokal direkt"))
                .on_hover_text("Feste Wandbefehle auf diesem Gerät. Direkte Änderungen mit Rücknahme.").clicked() {
                self.live.talk = self.live.talk.fresh();
                self.live.talk.use_local();
                self.live.error.clear();
            }
            ui.label(format!("{} · Text, letzte 5 Dialoge und ggf. Wand- und Öffnungsmaße · direkte Änderungen, Strg+Z zurück",self.konto.provider_label()));
            if start || general {
                self.begin_talk(general);
                if !self.talking() {
                    self.konto.astra_notice(std::mem::take(&mut self.live.error));
                }
            }
        });
        if self.live.talk.active {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let l = &mut self.live;
            ui.strong(l.target.as_ref().map_or("Nächste Wand".into(), |t| {
                t.label()
            }));
            let free = l.steps.is_empty() && !l.listening();
            let bind = ui
                .add_enabled(free && self.sel.is_some(), Button::new("Auswahl binden"))
                .clicked();
            if ui.add_enabled(free, Button::new("Nächste Wand")).clicked() {
                l.target = None;
                l.last.clear();
                l.error.clear()
            }
            if l.listening() {
                if ui
                    .button(RichText::new(format!("● Stopp · {} in Arbeit", l.pending)).color(RED))
                    .clicked()
                {
                    l.stop()
                }
            } else if ui
                .add_enabled(self.dictation.is_none(), Button::new("Zuhören"))
                .on_hover_text(
                    if l.talk.italian {"Microfono fino allo stop · italiano · Whisper locale · nessun invio"}
                    else {"Mikrofon bis Stopp · deutsche Sätze mit Pause · Whisper lokal · kein Versand"},
                )
                .clicked()
            {
                l.talk.use_local();
                l.api_speech=false;
                let it=l.talk.italian;
                l.mic = Some(Mic::start(c,it,l.prepared.claim(it).for_book(&self.book),false));
                l.error.clear()
            }
            let r = ui.add(
                TextEdit::singleline(&mut l.input)
                    .desired_width(212.)
                    .hint_text("Wandauftrag sprechen oder tippen"),
            );
            if ui.button("Einreihen").clicked()
                || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            {
                let s = std::mem::take(&mut l.input);
                l.command(c, s)
            }
            for text in ["Innenwand", "Achse spiegeln", "Materialien"] {
                if ui.button(text).clicked() {
                    l.command(
                        c,
                        if text == "Achse spiegeln" {
                            "Bezugslinie spiegeln"
                        } else {
                            text
                        }
                        .into(),
                    )
                }
            }
            let detail=ui.add_enabled(l.target.is_some() && l.steps.is_empty() && !l.input.trim().is_empty() && self.ng.busy.is_none(),
                Button::new("Detail-KI lokal")).on_hover_text("Text im Wandfeld mit dem lokalen Sprachmodell für die fixierte Wand ausarbeiten. Vorschlag unter Detailaufträge prüfen.").clicked();
            let inspect = l.target.is_some() && ui.add_enabled(free, Button::new("Anschluss prüfen")).clicked();
            if inspect {
                if let Err(e) = self.inspect_bound_wall() { self.live.error = e; }
            }
            if detail {if let Err(e)=self.request_live_detail(c){self.live.error=e}}
            if bind {
                if let Some(id) = self.sel {
                    self.bind_live(id)
                }
            }
        });
        if self.local_report_ui(ui) && self.live.steps.is_empty() && self.live.error.is_empty()
            && self.live.rx.is_none() && self.live.preview.is_none() && !self.live.listening() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let l = &mut self.live;
            let route = l
                .steps
                .iter()
                .map(|s| match s {
                    Step::Inside => "Innenwand",
                    Step::Reverse => "Spiegeln",
                    Step::Materials => "Material",
                })
                .collect::<Vec<_>>()
                .join(" → ");
            ui.colored_label(
                TEAL,
                if route.is_empty() {
                    "Seriell".into()
                } else {
                    route
                },
            );
            if !l.steps.is_empty() && ui.button("Letzten zurück").clicked() {
                l.steps.pop();
                l.run(c)
            }
            if ui.button("Verwerfen").clicked() {
                **l = Live {
                    open: true,
                    ..Default::default()
                }
            }
            ui.add(
                Label::new(if l.last.is_empty() {
                    "Wand zeichnen oder Wand, Tür oder Fenster binden."
                } else {
                    &l.last
                })
                .truncate(),
            )
            .on_hover_text(&l.last);
        });
        ui.horizontal_wrapped(|ui| {
            let l = &mut self.live;
            if !l.error.is_empty() {
                ui.colored_label(RED, &l.error);
                if !l.last.is_empty() && ui.button("Satz bearbeiten").clicked() {
                    l.input = l.last.clone();
                    l.error.clear();
                }
            } else if let Some(r) = &l.preview {
                ui.label(&r.summary);
                if ui
                    .add_enabled(
                        self.proposal.is_none() && l.pending == 0,
                        Button::new(RichText::new("Wand übernehmen").color(WHITE)).fill(crate::app::HAUPT),
                    )
                    .clicked()
                {
                    if let Err(e) = self.apply_live() {
                        self.live.error = e
                    }
                }
            } else if !l.steps.is_empty() {
                ui.label(if l.target.is_none() {
                    "Warte auf den Endpunkt der Wand …"
                } else {
                    "Prüfe Vorschlag …"
                });
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn wait(l: &mut Live, c: &Context) {
        for _ in 0..200 {
            l.poll(c);
            if l.rx.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10))
        }
        panic!("Zeitlimit")
    }
    #[test]
    fn wall_follow_up() {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(50., 50.));
        p.live
            .command(&c, "Nein, das soll eine Innenwand sein".into());
        p.place(Pt::new(54., 50.));
        let id = p.live.target.as_ref().unwrap().base.wall;
        p.place(Pt::new(54., 54.));
        let old = p.doc.clone();
        let anchor = p.anchor;
        p.live
            .command(&c, "Und Bezugslinie soll gespiegelt sein".into());
        p.live
            .command(&c, "Füge gleich richtige Materialien hinzu".into());
        wait(&mut p.live, &c);
        assert!(p.live.preview.as_ref().unwrap().summary.contains("m³"));
        assert_eq!(old, p.doc);
        p.apply_live().unwrap();
        assert_eq!(anchor, p.anchor);
        assert_eq!(p.doc.items.last(), old.items.last());
        let w = find(&p.doc, id).unwrap();
        assert_eq!(w.a, Pt::new(54., 50.));
        assert!((w.thick - 0.145).abs() < 0.00001);
        assert!(p.book.walls[&id].partition());
        let quantities = crate::schichten::mengen(&p.doc, &p.book);
        let layers: Vec<_> = quantities.iter().filter(|m| m.wall == id).collect();
        assert_eq!(layers.len(), 3);
        assert!(layers.iter().all(|m| m.area.is_finite() && m.volume > 0.));
        let data = crate::detail::encode(&p.doc, &p.book);
        let (d, b) = crate::detail::decode(data.as_bytes()).unwrap();
        assert_eq!(d, p.doc);
        assert!(b.walls[&id].partition());
        let exchange = crate::ifc::write(&d, &b, &b.meta).unwrap();
        assert!(exchange.contains("INTERIOR_PLASTER"));
        assert!(!exchange
            .lines()
            .any(|line| line.contains("IFCMATERIALLAYER(") && line.contains(",0.,")));
        let reopened = crate::schichten::mengen(&d, &b);
        assert_eq!(
            reopened
                .iter()
                .filter(|m| m.wall == id && m.area.is_finite() && m.volume > 0.)
                .count(),
            3
        );
        p.history(false);
        assert_eq!(old, p.doc);
    }
    #[test]
    fn speech_sequence_and_stop() {
        let c = Context::default();
        let mut l = Live::default();
        let (tx, events) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        l.mic = Some(Mic {
            gate: Duplex::default(),
            stop: stop.clone(),
            events,
        });
        for s in [
            "Nein, das soll eine Innenwand sein.",
            "Und Bezugslinie soll gespiegelt sein.",
            "Füge gleich richtige Materialien hinzu.",
        ] {
            tx.send(Event::Hearing).unwrap();
            tx.send(Event::Text(s.into())).unwrap();
        }
        l.poll(&c);
        assert_eq!(l.steps, [Step::Inside, Step::Reverse, Step::Materials]);
        assert_eq!(l.pending, 0);
        l.stop();
        assert!(stop.load(Ordering::Acquire));
        assert!(tx.send(Event::Text("Innenwand".into())).is_err());
    }
    #[test]
    fn stale() {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(50., 50.));
        p.place(Pt::new(54., 50.));
        p.live.command(&c, "Innenwand".into());
        wait(&mut p.live, &c);
        p.doc.items.last_mut().unwrap().height += 0.1;
        assert!(p.apply_live().is_err());
        p.live.input = "Ändere den Aufbau".into();
        assert!(p.request_live_detail(&c).is_err());
        assert!(p.ng.busy.is_none());
        assert!(parse("keine Innenwand").is_err());
        assert!(parse("Bezugslinie nicht spiegeln").is_err());
    }
}
