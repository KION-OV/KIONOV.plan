use super::*;
mod ausbau;
mod aufbau;
mod auskunft;
mod durchbruch;
mod platte;
mod fach;
mod voice;
mod rueckmeldung;
mod raumbezug;
pub(super) use rueckmeldung::{Auftrag, Befund};
mod monitor;
mod konflikt;
mod trasse;
mod folge;
mod direkt;
pub(super) mod zeigen;
mod oeffnung;
mod breite;
mod wandform;
mod fensterhoehe;
#[cfg(test)]
mod kuechenprobe;
use crate::konto::astra::{Account, Cancel, Reply};
use crate::moebel::{kueche,schrank};
use serde::Deserialize;
use serde_json::json;
use std::{collections::VecDeque, time::Instant};

#[derive(Debug, PartialEq, Default)]
struct Action {
    cabinet:Option<schrank::Change>,
    kitchen:Option<kueche::Change>,
    lintel: Option<(Option<u32>,[u16;2])>,
    slab: Option<platte::Change>,
    bis_uk_decke: bool,
    innenwand: bool,
    spiegeln: bool,
    material: bool,
    kern_mm: Option<u16>,
    putz_mm: Option<u16>,
    hoehe_mm: Option<u16>,
    tuer_mm: Option<u16>,
    tuer_lage: Option<oeffnung::Position>,
    tuer_aendern: Option<oeffnung::Edit>,
    fenster_aendern: Option<oeffnung::Edit>,
    fenster_neu: Option<oeffnung::Windows>,
    fensterdetail: Option<oeffnung::Connection>,
    tragend: bool,
    tragabsicht_aufheben: bool,
    ziegel: bool,
    anschluss: bool,
    auf_estrich: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeaderDimensions {
    hoehe_mm: u16,
    auflager_mm: u16,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    sturz: Option<HeaderDimensions>,
    #[serde(default)]
    bis_uk_decke: bool,
    antwort: String,
    innenwand: bool,
    spiegeln: bool,
    material: bool,
    kern_mm: Option<u16>,
    putz_mm: Option<u16>,
    hoehe_mm: Option<u16>,
    tuer_mm: Option<u16>,
    tuer_lage: Option<oeffnung::Position>,
    tuer_aendern: Option<oeffnung::Edit>,
    fenster_aendern: Option<oeffnung::Edit>,
    fenster_neu: Option<oeffnung::Windows>,
    fensterdetail: Option<oeffnung::Connection>,
    #[serde(default)]
    tragend: bool,
    #[serde(default)]
    tragabsicht_aufheben: bool,
    #[serde(default)]
    ziegel: bool,
    #[serde(default)]
    anschluss: bool,
    auf_estrich: Option<bool>,
}
struct Message {
    antwort: String,
    action: Action,
}
type R<T> = Result<T, String>;
fn decode(text: &str) -> R<Message> {
    let m: Wire =
        serde_json::from_str(text.trim()).map_err(|_| "Antwortformat unklar. Keine Änderung.")?;
    if m.antwort.trim().is_empty() || m.antwort.chars().count() > 2400 {
        return Err("Ungültige Antwort.".into());
    }
    Ok(Message {
        antwort: m.antwort,
        action: Action {
            cabinet:None,
            kitchen:None,
            lintel: m.sturz.as_ref().map(|h|(None,[h.hoehe_mm,h.auflager_mm])),
            slab: None,
            innenwand: m.innenwand,
            spiegeln: m.spiegeln,
            material: m.material,
            kern_mm: m.kern_mm,
            putz_mm: m.putz_mm,
            hoehe_mm: m.hoehe_mm,
            tuer_mm: m.tuer_mm,
            tuer_lage: m.tuer_lage,
            tuer_aendern: m.tuer_aendern,
            fenster_aendern: m.fenster_aendern,
            fenster_neu: m.fenster_neu,
            fensterdetail: m.fensterdetail,
            tragend: m.tragend,
            tragabsicht_aufheben: m.tragabsicht_aufheben,
            ziegel: m.ziegel,
            bis_uk_decke: m.bis_uk_decke,
            anschluss: m.anschluss || m.bis_uk_decke || m.sturz.is_some(),
            auf_estrich: m.auf_estrich,
        },
    })
}
fn proposal(t: &Target, a: &Action) -> R<ResultWall> {
    let mut steps = Vec::new();
    if a.innenwand {
        steps.push(Step::Inside)
    }
    if a.spiegeln {
        steps.push(Step::Reverse)
    }
    let mut w = analyse(t.clone(), steps)?;
    if a.material || a.kern_mm.is_some() || a.putz_mm.is_some() {
        let s = w.spec.get_or_insert_with(|| t.spec.clone());
        if !s.partition() {
            return Err("Material und Schichtmaße nur für Innenwände.".into());
        }
        if let Some(mm) = a.kern_mm {
            s.core = mm.into()
        }
        if let Some(mm) = a.putz_mm {
            s.outside = mm.into();
            s.inside = mm.into()
        }
        w.item.thick = s.total() as f64 / 1000.;
    }
    // Ziegel an einer Innenwand mit anderem Kern wechselt den Baustoff.
    let jetzt = w.spec.as_ref().unwrap_or(&t.spec);
    if a.ziegel && jetzt.partition() && !jetzt.gemauerte_innenwand() {
        w.spec.get_or_insert_with(|| t.spec.clone()).kern_wechseln(crate::detail::material::System::Masonry);
    }
    if a.bis_uk_decke && a.hoehe_mm.is_some() {
        return Err("Absolute Wandhöhe und Deckenbezug schließen sich aus.".into());
    }
    if let Some(mm) = a.hoehe_mm {
        if !(500..=6000).contains(&mm) {
            return Err("Höhe außerhalb des Direktbereichs.".into());
        }
        w.item.height = mm as f64 / 1000.;
    }
    let bearing = a.tragend || t.foot == Some(crate::platte::boden::Foot::Tragabsicht);
    let door = a.tuer_mm.is_some() || t.base.members.iter().any(|o| o.kind == Kind::Door);
    let spec = w.spec.as_ref().unwrap_or(&t.spec);
    if let Some((Some(door_id),mm)) = a.lintel {
        if !spec.partition() || !door { return Err("Sturzbereich benötigt eine Innenwand mit Tür.".into()); }
        w.spec.get_or_insert_with(|| t.spec.clone()).set_door_lintel(door_id,Some(mm));
    } else if bearing && door && (a.tragend || a.tuer_mm.is_some() || a.innenwand)
        && spec.gemauerte_innenwand() && spec.lintel_mm.is_none() && !a.tragabsicht_aufheben {
        // Platzhalter am Türkopf, ausdrücklich keine statische Dimensionierung.
        w.spec.get_or_insert_with(|| t.spec.clone()).lintel_mm = Some([200,150]);
    }
    let mut change = vec![];
    if let Some(s) = w.spec.as_ref() {
        s.dimensions((w.item.height * 1000.) as f32, None)?;
        change.push(format!(
            "{:.0} → {:.0} mm · {:.0}/{:.0}/{:.0} Putz/{}/Putz",
            t.base.thickness,
            s.total(),
            s.inside,
            s.core,
            s.outside,
            s.core_name()
        ));
    }
    if a.spiegeln {
        change.push("Achse B → A".into())
    }
    if a.hoehe_mm.is_some() {
        change.push(format!(
            "Höhe {:.0} → {:.0} mm",
            t.base.wall_height,
            w.item.height * 1000.
        ))
    }
    w.summary = change.join(" · ");
    Ok(w)
}
struct Job {
    cabinet:Option<Box<schrank::Target>>,
    kitchen:Option<Box<kueche::Target>>,
    checked_epoch: Option<u64>,
    _stop: Cancel,
    rx: Receiver<(usize, R<Reply>)>,
    answers: [Option<Message>; 2],
    tokens: u64,
    parallel: bool,
    line: Auftrag,
    start: Instant,
    base: Option<Target>,
}
#[derive(Default)]
pub(super) struct Talk {
    account: Option<Account>,
    local: bool,
    route: Option<Box<trasse::Running>>,
    layout: Option<(crate::moebel::LayoutJob, Auftrag, crate::moebel::LayoutRequest)>,
    routes: Vec<crate::netze::RouteUndo>,
    route_reply: Option<String>,
    width_question: Option<Box<breite::Question>>,
    preview: Option<Box<wandform::Preview>>,
    answers_due: VecDeque<String>,
    review: Option<Box<durchbruch::Review>>,
    undo: Vec<ausbau::Delta>,
    inspection: Option<(u32, fach::Report)>,
    inspection_epoch: u64,
    slab: Option<platte::Session>,
    above: Vec<(u64, Box<platte::Session>)>,
    joints: Vec<zeigen::Joint>,
    pub(super) italian: bool,
    voice: Option<voice::Voice>,
    read_wall: bool,
    auto_speak: bool,
    reply_due: bool,
    pub(super) active: bool,
    parallel: bool,
    general: bool,
    queue: VecDeque<Auftrag>,
    paused: bool,
    job: Option<Job>,
    history: VecDeque<(String, String)>,
    log: VecDeque<String>,
}
// Nur vollständige, eindeutige Sätze lösen eine lokale Rücknahme aus.
fn wall_undo(text: &str) -> Option<u32> {
    let line = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    let words = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let normalized = words.replace("ki-", "ki ").replace('’', "'");
    let number = normalized.strip_prefix("letzter ki schritt an wand ")
        .and_then(|s| s.strip_suffix(" zurück"))
        .or_else(|| normalized.strip_prefix("mach den letzten ki schritt an wand ")
            .and_then(|s| s.strip_suffix(" rückgängig")))
        .or_else(|| normalized.strip_prefix("annulla l'ultima modifica ia alla parete "))?;
    let digits = number.strip_prefix('#').unwrap_or(number);
    if !digits.bytes().all(|c| c.is_ascii_digit()) { return None; }
    digits.parse().ok().filter(|n| *n > 0)
}
fn spoken_undo(text: &str) -> bool {
    let line = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    let normalized = line.replace("ki-", "ki ").replace("ia-", "ia ");
    let words = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    matches!(words.as_str(),
        "letzten ki schritt zurück" | "ki schritt zurück" |
        "mach den letzten ki schritt rückgängig" | "mache den letzten ki schritt rückgängig" |
        "annulla l'ultima modifica ia" | "annulla l’ultima modifica ia" |
        "annulla l'ultima modifica dell'ia" | "annulla l’ultima modifica dell’ia" |
        "annulla l'ultimo intervento dell'ia")
}

impl Talk {
    // Beim Wechsel des Dienstes ist nur die Sprache eine Voreinstellung.
    pub(super) fn fresh(&self) -> Self {
        Self { italian: self.italian, ..Default::default() }
    }

    pub(super) fn clear_inspection(&mut self) {
        self.route_reply = None;
        if self.inspection.take().is_some() {
            self.reply_due = false;
            if !self.auto_speak { self.voice = None; }
        }
    }

    fn wait_for_wall(&mut self) {
        self.clear_dialog();
        self.note(if self.italian { "In attesa della prossima parete" }
            else { "Warte auf nächste Wand" }.into());
    }
    fn clear_dialog(&mut self) {
        self.preview = None;
        self.width_question = None;
        self.route_reply = None;
        self.inspection = None;
        // Eine bereits laufende Zwischenantwort gehört zur gestellten
        // Frage und darf auch beim automatischen Zielwechsel ausreden.
        if !self.auto_speak { self.voice = None; }
        self.read_wall = false;
        self.reply_due = false;
        self.history.clear();
    }
    fn note(&mut self, line: String) {
        if self.log.len() >= 16 {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }
    pub(super) fn submit(&mut self, line: String) {
        self.enqueue(line.into());
    }
    fn enqueue(&mut self, mut line: Auftrag) {
        line.text = line.trim().to_owned();
        if line.is_empty() {
            return;
        }
        if self.queue.len() >= 6 || line.chars().count() > 1600 {
            self.note(
                "Warteschlange voll oder Text über 1600 Zeichen. Bitte erneut eingeben.".into(),
            );
            return;
        }
        self.queue.push_back(line);
    }
    fn fail(&mut self, e: String) {
        self.hold();
        self.note(format!("Angehalten · {e}"));
    }
    fn launch(&mut self, c: &Context, target: Option<Target>, wall_command: Option<String>, kitchen:Option<Box<kueche::Target>>,cabinet:Option<Box<schrank::Target>>) {
        if self.paused || self.local { return; }
        let Some(account) = self.account.clone() else {
            return;
        };
        let Some(line) = self.queue.pop_front() else {
            return;
        };
        let wall=target.as_ref().map(|t|{
 let s=&t.spec;
 json!({"tragend_geplant":t.foot==Some(crate::platte::boden::Foot::Tragabsicht),"wandfuss":t.foot.map(|f| f.label()),"tueranzahl":t.base.members.iter().filter(|i|i.kind==Kind::Door).count(),
 "fensteranzahl":t.base.members.iter().filter(|i|i.kind==Kind::Window).count(),
 "tuer":oeffnung::context(t,Kind::Door),"fenster":oeffnung::context(t,Kind::Window),
 "tuer_fixiert":t.base.members.iter().any(|i|Some(i.id)==t.opening && i.kind==Kind::Door),
 "fenster_fixiert":t.base.members.iter().any(|i|Some(i.id)==t.opening && i.kind==Kind::Window),"lichte_geschosshoehe_mm":t.floor.as_ref().map(|r|r.height*1000.),"laenge_mm":t.base.length,"hoehe_mm":t.base.wall_height,"staerke_mm":t.base.thickness,
 "innenwand":s.partition(),"kern_mm":s.partition().then_some(s.core),"putz_mm":s.partition().then_some(s.inside)})
 });
        let data = json!({"sprache":if self.italian{"it"}else{"de"},"wand":wall,"verlauf":self.history,
            "auftrag":wall_command.as_deref().unwrap_or(&line.text)}).to_string();
        use crate::konto::astra::Subject;
        let (subject,data)=if let Some(k)=&cabinet {
            (Subject::Cabinet,k.payload())
        }else if let Some(k)=&kitchen {
            (Subject::Kitchen,k.payload())
        }else if let Some(s)=&self.slab {
            (Subject::Slab,json!({"sprache":if self.italian{"it"}else{"de"},"platte":s.context(),"verlauf":self.history,"auftrag":line.text}).to_string())
        }else{(Subject::Wall,data)};
        let (tx, rx) = mpsc::channel();
        let stop = Cancel::default();
        let worker = stop.worker();
        let parallel = self.parallel;
        let ctx = c.clone();
        std::thread::spawn(move || {
            if let Err(e) = account.ask(&worker, data, parallel, subject, |i, r| {
                let _ = tx.send((i, r));
                ctx.request_repaint()
            }) {
                let _ = tx.send((0, Err(e)));
                ctx.request_repaint();
            }
        });
        self.job = Some(Job {
            cabinet,
            kitchen,
            checked_epoch: None,
            _stop: stop,
            rx,
            answers: [None, None],
            tokens: 0,
            parallel,
            line,
            start: Instant::now(),
            base: target,
        })
    }
    fn receive(&mut self) -> R<Option<Job>> {
        let Some(j) = self.job.as_mut() else {
            return Ok(None);
        };
        loop {
            match j.rx.try_recv() {
                Ok((i, r)) => {
                    let r = r?;
                    j.tokens += r.tokens;
                    j.answers[i] = Some(if let Some(k)=&j.cabinet{
                        let change=schrank::Change::decode(&r.text)?;
                        Message{antwort:k.name(),action:Action{cabinet:Some(change),..Default::default()}}
                    }else if let Some(k)=&j.kitchen{
                        let change=kueche::Change::decode(&r.text)?;
                        Message{antwort:k.name(),action:Action{kitchen:Some(change),..Default::default()}}
                    }else if self.slab.is_some(){platte::decode_plate(&r.text)?}else{decode(&r.text)?});
                    if j.answers[0].is_some() && (!j.parallel || j.answers[1].is_some()) {
                        if j.parallel
                            && j.answers[0].as_ref().unwrap().action
                                != j.answers[1].as_ref().unwrap().action
                        {
                            if j.base.is_some() {
                                if let Some(command)=folge::assembly(&j.line,self.italian)? {
                                    for answer in j.answers.iter().flatten() {
                                        folge::validate(&command.wall,&answer.action,self.italian)?;
                                    }
                                    return Ok(self.job.take());
                                }
                            }
                            return Err(konflikt::difference(
                                &j.answers[0].as_ref().unwrap().action,
                                &j.answers[1].as_ref().unwrap().action,
                                self.italian,
                            ));
                        }
                        return Ok(self.job.take());
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return Ok(None),
                Err(_) => return Err("KI-Verbindung abgebrochen.".into()),
            }
        }
    }
}
impl Live {
    // Bei einer einzelnen unverständlichen Leitungsnummer weiter zuhören.
    // Bereits eingereihte oder abhängige Aufträge behalten die reguläre Pause.
    pub(super) fn spoken_command(&mut self, c: &Context, line: Auftrag) -> bool {
        let t = &mut self.talk;
        if t.active && !t.paused && !t.general && t.slab.is_none() && self.target.is_some()
            && self.pending == 0 && t.queue.is_empty() && t.job.is_none() && t.route.is_none()
        {
            let action = line.trim().trim_end_matches(['.', '!']).to_lowercase();
            if trasse::command(&action, t.italian).is_err() {
                let reply = if t.italian {
                    "Numero non chiaro. Ripeti il comando con un solo numero di linea."
                } else {
                    "Nummer unklar. Bitte den Auftrag mit einer einzigen Leitungsnummer wiederholen."
                };
                t.note(format!("{line} → {reply}"));
                t.route_reply = Some(reply.into());
                line.report(Befund(reply.into()));
                t.reply_due = t.auto_speak;
                c.request_repaint();
                return false;
            }
        }
        if t.active { t.enqueue(line); } else { self.command(c, line.text); }
        true
    }
}
impl Plan {
    pub(crate) fn room_design_case(&mut self) -> R<()> {
        self.replace(Doc::default(), "Raumentwurf");
        let (doc,book)=crate::entwurf::design_case(self)?;
        self.load_project(doc,book,"Wohnhaus am Hang · Raumentwurf");
        self.perspective=false;
        self.workspace.inspector=None;
        self.split_view(Some(2),false);
        self.tool(Tool::Select);
        self.live.open=true;
        self.live.talk.use_local();
        self.live.input=raumbezug::EXAMPLE.into();
        Ok(())
    }

    /// Eigenständige, synthetische Probe ohne Konto oder Mikrofon.
    #[cfg(test)]
    pub(crate) fn service_sample(&mut self, c: &Context) -> R<()> {
        self.service_case(c,false)
    }

    pub(crate) fn service_case(&mut self, c: &Context, multiple: bool) -> R<()> {
        self.service_ready(multiple, false)?;
        self.live.talk.submit("Tragende Innenwand mit 25 cm Ziegel; Tür mittig 90 cm; Wandanschluss prüfen".into());
        self.tick_talk(c)
    }

    pub(crate) fn sequence_case(&mut self, it: bool) -> R<()> {
        self.service_ready(false, it)?;
        self.live.input=folge::example(it).into();
        Ok(())
    }

    fn service_ready(&mut self,multiple:bool,it:bool)->R<()> {
        let (d,mut b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        crate::netze::sample_link(&mut b,1,if multiple {2.8} else {3.},1.15);
        if multiple { crate::netze::sample_link(&mut b,1,3.2,1.); }
        crate::netze::sample_link(&mut b,1,3.,2.2);
        crate::netze::sample_link(&mut b,2,3.,1.15);
        b.section=Some(crate::querschnitt::Axis{a:Pt::new(3.,-1.),b:Pt::new(3.,9.)});
        b.section_links.remove("");
        self.load_project(d,b,"Wohnhaus am Hang · Leitungsprobe");
        if !self.switch_floor(1) { return Err("EG fehlt.".into()); }
        self.tool(Tool::Draw(Kind::Wall));
        self.live.open = true;
        self.place(Pt::new(1.,1.5));
        self.place(Pt::new(5.,1.5));
        self.tool(Tool::Select);
        self.workspace.inspector = None;
        self.split_section();
        self.live.talk.italian = it;
        self.live.talk.use_local();
        Ok(())
    }

    pub(super) fn begin_talk(&mut self, general: bool) {
        match self.konto.astra_account() {
            Ok(account) => {
                self.live.error.clear();
                self.live.input.clear();
                self.live.talk = Talk {
                    active: true,
                    general,
                    account: Some(account),
                    ..self.live.talk.fresh()
                };
            }
            Err(e) => {
                self.live.error = e;
                self.konto.show();
            }
        }
    }
    pub(crate) fn talking(&self) -> bool {
        self.live.talk.active
    }
    pub(crate) fn end_talk(&mut self) {
        if self.live.talk.active {
            self.live.stop();
            self.live.talk = self.live.talk.fresh();
            self.live.api_speech = false;
            self.live.input.clear();
        }
    }
    fn furniture_report(&mut self,line:Auftrag,report:R<String>,source:String){
        let t=&mut self.live.talk;
        let text=report.unwrap_or_else(|e|e);
        t.note(format!("{source} · {text}"));
        let spoken=if text.contains(" · Spalte ")||text.contains(" · Colonna "){
            let it=text.contains(" · Colonna ");
            let spoken=text.split_once(" → ").map_or_else(||text.clone(),|(before,after)|{
                format!("{}. {}",before.split(" · ").take(3).collect::<Vec<_>>().join(", "),after)
            });
            spoken.replace(" · ",", ").replace(" → ",if it{" a "}else{" auf "}).replace(" mm",if it{" millimetri"}else{" Millimeter"})
        }else{kueche::readback(&text)};
        t.route_reply=Some(spoken.clone());
        if t.auto_speak && !line.requested() && self.live.mic.is_some(){
            t.answers_due.push_back(spoken);
        }
        line.report(Befund(text));
    }
    fn finish_turn(&mut self, mut j: Job) -> R<()> {
        let msg = j.answers[0].take().ok_or("Planung fehlt.")?;
        if let Some(k)=j.cabinet{
            let roles=match(k.it,j.parallel){
                (true,true)=>"Progetto + controllo",(true,false)=>"Progetto",
                (false,true)=>"Planung + Kontrolle",(false,false)=>"Planung",
            };
            let result=k.apply(self,msg.action.cabinet.ok_or("Schrankantwort fehlt.")?);
            self.furniture_report(j.line,result,format!("KI-Agent · {roles} · {} Tokens",j.tokens));
            return Ok(())
        }
        if let Some(k)=j.kitchen{
            let roles=match(k.it,j.parallel){
                (true,true)=>"Progetto + controllo",(true,false)=>"Progetto",
                (false,true)=>"Planung + Kontrolle",(false,false)=>"Planung",
            };
            let result=k.apply(self,msg.action.kitchen.ok_or("Küchenantwort fehlt.")?);
            self.furniture_report(j.line,result,format!("KI-Agent · {roles} · {} Tokens",j.tokens));
            return Ok(())
        }
        let roles = if j.parallel { "Planung + Kontrolle" } else { "Planung" };
        let before = self.revision.epoch();
        let assembly=if j.base.is_some(){folge::assembly(&j.line,self.live.talk.italian)?}else{None};
        if let Some(ref command)=assembly {
            folge::validate(&command.wall,&msg.action,self.live.talk.italian)?;
        }
        let follow=assembly.as_ref().map(|s|s.follow);
        self.apply_turn(msg, j.base.as_ref(), assembly.map(|s|s.wall).unwrap_or_else(||j.line.text.clone()), format!("{roles} · {} Tokens", j.tokens))?;
        self.after_wall(j.line,before,follow);
        Ok(())
    }
    fn apply_turn(&mut self, msg: Message, base: Option<&Target>, line: String, source: String) -> R<()> {
        self.apply_with_evidence(msg,base,line,source,None)
    }
    fn apply_with_evidence(&mut self, mut msg: Message, base: Option<&Target>, line: String, source: String,
        evidence: Option<String>) -> R<()> {
        let epoch = self.revision.epoch();
        let mut result = String::new();
        if let Some(change)=msg.action.slab {
            result=self.change_slab(change)?;
        } else if msg.action != Action::default() {
            let base = base.ok_or("Keine Wand gebunden.")?;
            if self.live.target.as_ref() != Some(base)
                || Target::read(self, base.selection())? != *base
                || self.proposal.is_some()
                || self.job.is_some()
            {
                return Err("Plan oder Wand geändert. Bitte neu binden.".into());
            }
            if let Some((number,mm))=msg.action.lintel {
                if number.is_some() && base.opening.is_some() && number!=base.opening {
                    return Err("Die Türnummer widerspricht der fixierten Öffnung.".into());
                }
                let door=oeffnung::resolve(&base.base.members,base.base.wall,number.or(base.opening),Kind::Door)
                    .ok_or(if self.live.talk.italian {"Indica la porta."} else {"Bitte eine Tür fixieren oder die Türnummer angeben."})?;
                if mm.contains(&0) {return Err("Positive Sturzmaße erforderlich.".into());}
                msg.action.lintel=Some((Some(door.id),mm));
            }
            let mut w = proposal(base, &msg.action)?;
            if let Some(text) = evidence { w.summary.push_str(" · "); w.summary.push_str(&text); }
            result = self.execute_package(base, &msg.action, w)?;
        }
        let t = &mut self.live.talk;
        t.inspection = None;
        t.route_reply = None;
        if !t.auto_speak { t.voice = None; }
        t.reply_due = t.auto_speak && self.live.mic.is_some();
        t.read_wall = self.revision.epoch() != epoch && msg.action.slab.is_none()
            && (t.local || msg.action.tragend || msg.action.tragabsicht_aufheben
                || msg.action.auf_estrich.is_some() || msg.action.anschluss || msg.action.tuer_mm.is_some()
                || t.undo.last().and_then(|d| d.report.as_ref()).is_some_and(|r| r.network.count > 0 || r.network.unresolved > 0));
        let answer = format!("{}{result}", msg.antwort);
        if t.history.len() >= 5 {
            t.history.pop_front();
        }
        t.history.push_back((line.clone(), msg.antwort));
        t.note(format!("{line} → {answer} · {source}"));
        Ok(())
    }
    pub(super) fn inspect_bound_wall(&mut self) -> R<()> {
        self.live.talk.inspection = None;
        self.live.talk.route_reply = None;
        let t = self.live.target.as_ref().ok_or("Bitte zuerst eine Wand binden.")?;
        if Target::read(self, t.selection())? != *t {
            return Err("Wand geändert. Bitte neu binden.".into());
        }
        let id = t.base.wall;
        let w = t.base.members.iter().find(|i| i.id == id).ok_or("Wand fehlt.")?;
        let mut openings = t.base.members.iter().filter(|i| i.kind.is_opening()).collect::<Vec<_>>();
        let mut report = fach::Report::run(&self.book, t, w, &t.spec, &mut openings)?;
        report.layers(self.book.plan(&self.doc,id),&self.book,w,&openings,t.foot);
        report.requests.capture(&self.doc,&self.book,id);
        report.base_contact(t, w, t.foot);
        let talk = &mut self.live.talk;
        talk.note(report.summary(id, talk.italian));
        if !talk.auto_speak { talk.voice = None; }
        talk.reply_due = talk.auto_speak && self.live.mic.is_some();
        talk.inspection = Some((id, report));
        talk.inspection_epoch = self.revision.epoch();
        self.live.error.clear();
        Ok(())
    }

    pub(super) fn local_report_ui(&mut self, ui: &mut Ui) -> bool {
        let Some((id, report)) = &self.live.talk.inspection else { return false };
        let epoch = self.revision.epoch();
        if !self.live.target.as_ref().is_some_and(|t| t.base.wall == *id
            && (epoch == self.live.talk.inspection_epoch || Target::read(self, t.selection()).as_ref() == Ok(t))) {
            self.live.talk.clear_inspection();
            return false;
        }
        if epoch != self.live.talk.inspection_epoch && (report.network.checked + report.network.unresolved > 0 || !self.book.network.is_empty()
            || !report.current_core(self,*id)) {
            self.live.talk.clear_inspection();
            return false;
        }
        self.live.talk.inspection_epoch = epoch;
        if let Some(link) = report.show(ui, *id, self.live.talk.italian, true) {
            if let Err(e) = self.opening_route(*id,link) { self.live.error = e; }
        }
        true
    }

    pub(crate) fn check_cabinet_preparation(&mut self, c:&Context) {
        if let Some(message)=self.poll_preparation(c){
            let t=&mut self.live.talk;
            t.note(message.clone());
            if t.active && t.auto_speak && self.live.mic.is_some() && !t.paused {
                t.answers_due.push_back(message);
            }
        }
    }
    fn tick_talk(&mut self, c: &Context) -> R<()> {
        self.check_cabinet_preparation(c);
        if self.live.talk.paused {
            return Ok(());
        }
        if let Some((job,order,request))=self.live.talk.layout.take(){
            let result=match job.poll(){
                Ok(None)=>{
                    self.live.talk.layout=Some((job,order,request));
                    return Ok(())
                }
                Ok(Some(comparison))=>comparison.optimise(self,request),
                Err(e)=>Err(e),
            };
            let report=result.unwrap_or_else(|e|e);
            self.live.talk.note(report.clone());
            order.report(Befund(report));
            c.request_repaint();
            return Ok(())
        }
        // Getippte Modellfragen beziehen sich auf das fixierte Objekt.
        // Sprachfragen werden schon beim Eingang mit der Zeigezeit aufgelöst.
        if !self.live.talk.general && self.live.talk.slab.is_none() {
            if let Some(q) = self.live.talk.queue.front().and_then(|line| auskunft::Question::parse(line)) {
                let line = self.live.talk.queue.pop_front().unwrap();
                let target = self.live.target.as_ref().and_then(|t| {
                    let id = t.selection();
                    t.base.members.iter().find(|i| i.id == id).map(|i| (i.clone(), self.book.level(id)))
                }).ok_or_else(|| if self.live.talk.italian { "Prima seleziona un oggetto.".into() }
                    else { "Bitte zuerst ein Bauteil binden.".into() });
                q.respond(self, line, target);
                c.request_repaint();
                return Ok(());
            }
        }
        if self.has_series() { return self.advance_series(c); }
        if self.live.talk.route.is_some() {
            return self.poll_route(c);
        }
        self.check_running_target()?;
        if let Some(j) = self.live.talk.receive()? {
            c.request_repaint();
            let line = j.line.original().to_owned();
            let checked = self.check_job_target(&j);
            if let Err(e) = checked.and_then(|_| self.finish_turn(j)) {
                self.live.talk.queue.push_front(line.into());
                return Err(e);
            }
        }
        if self.has_series() { return self.advance_series(c); }
        if self.live.talk.job.is_none() && self.live.talk.slab.is_none() {
            if let Some(text)=self.live.talk.queue.front().map(|o|o.text.clone()){
                // Ein direkt nachgereichtes Öffnen wartet auf den lokalen Zuschnitt.
                // Unabhängige Folgeaufträge können sofort weiterlaufen.
                if self.waiting_for_cut(&text) {
                    c.request_repaint_after(std::time::Duration::from_millis(32));
                    return Ok(());
                }
                let astra=!self.live.talk.local && self.live.talk.account.is_some();
                let pick=self.live.talk.queue.front().and_then(|o|o.cabinet_pick.clone());
                let cabinet=if pick.is_some(){self.cabinet_task_at(&text,astra,pick)}else{self.cabinet_task(&text,astra)};
                if let Some(task)=cabinet{
                    match task{
                        schrank::Task::Done(result)=>{
                            let line=self.live.talk.queue.pop_front().unwrap();
                            self.furniture_report(line,result,"CAD".into());
                        }
                        schrank::Task::Agent(k)=>self.live.talk.launch(c,None,None,None,Some(k))
                    }
                    c.request_repaint();
                    return Ok(())
                }
                if let Some(task)=self.kitchen_task(&text,astra){
                    match task{
                        kueche::Task::Done(result)=>{
                            let line=self.live.talk.queue.pop_front().unwrap();
                            self.furniture_report(line,result,"CAD".into());
                        }
                        kueche::Task::Agent(k)=>self.live.talk.launch(c,None,None,Some(k),None)
                    }
                    c.request_repaint();
                    return Ok(())
                }
            }
            if let Some(report) = self.live.talk.queue.front().and_then(|line| self.material_report(line)) {
                self.live.talk.note(report.clone());
                self.live.talk.queue.pop_front().unwrap().report(Befund(report));
                c.request_repaint();
                return Ok(());
            }
            if let Some((name,it)) = self.live.talk.queue.front().and_then(|line| aufbau::parse(line)) {
                let report=self.take_wall_stack(&name,it,true).unwrap_or_else(|e|e);
                self.live.talk.note(report.clone());
                self.live.talk.queue.pop_front().unwrap().report(Befund(report));
                c.request_repaint();
                return Ok(());
            }
            if let Some(it) = self.live.talk.queue.front().and_then(|line| crate::moebel::undo_command(line)) {
                let report=self.undo_layout(it).unwrap_or_else(|e|e);
                self.live.talk.note(report.clone());
                self.live.talk.queue.pop_front().unwrap().report(Befund(report));
                c.request_repaint();
                return Ok(());
            }
            if let Some(request) = self.live.talk.queue.front().and_then(|line| crate::moebel::optimise_command(line)) {
                let job=crate::moebel::LayoutJob::start(self,None,60,c)?;
                let order=self.live.talk.queue.pop_front().unwrap();
                self.live.talk.layout=Some((job,order,request));
                c.request_repaint();
                return Ok(());
            }
            if let Some(it)=self.live.talk.queue.front().and_then(|line|crate::moebel::house_command(line)){
                let report=self.furnish_house(it).unwrap_or_else(|e|e);
                self.live.talk.note(report.clone());
                self.live.talk.queue.pop_front().unwrap().report(Befund(report));
                c.request_repaint();
                return Ok(());
            }
            if let Some(italian) = self.live.talk.queue.front().and_then(|line| crate::moebel::command(line)) {
                let report = self.furnish_floor(italian)?;
                self.live.talk.note(report.clone());
                self.live.talk.queue.pop_front().unwrap().report(Befund(report));
                c.request_repaint();
                return Ok(());
            }
        }
        if self.prepare_named_wall()? {
            c.request_repaint();
            return Ok(());
        }
        if self.door_width_turn(c)? {
            c.request_repaint();
            return Ok(());
        }
        if self.review_command() {
            c.request_repaint();
            return Ok(());
        }
        let t = &self.live.talk;
        if let Some(line) = t.queue.front().filter(|_| t.job.is_none() && !t.general) {
            let next = matches!(line.trim().trim_end_matches(['.', '!']).to_lowercase().as_str(),
                "nächste wand" | "zur nächsten wand wechseln" | "prossima parete" | "passa alla prossima parete");
            let spoken = line.trim().trim_end_matches(['.', '!']).to_lowercase();
            let inspect = matches!(spoken.strip_prefix("bitte ").unwrap_or(&spoken),
                "prüfe den wandanschluss" | "wandanschluss prüfen" | "verifica i raccordi della parete"
                | "verifica il raccordo della parete"
                | "prüfe die leitungen" | "leitungen prüfen" | "verifica gli impianti");
            use trasse::Command::*;
            let action = spoken;
            if t.slab.is_none() {
                if let Some(minimum) = fensterhoehe::command(&action, t.italian)? {
                    let line = line.text.clone();
                    let finding=self.raise_window(minimum, line)?;
                    self.live.talk.queue.pop_front().unwrap().report(finding);
                    c.request_repaint();
                    return Ok(());
                }
                let follow = action.strip_prefix("und ").or_else(||action.strip_prefix("e ")).unwrap_or(&action);
                if crate::sprache::verbindung::center_door(follow.strip_prefix("bitte ").unwrap_or(follow)) {
                    let base = self.live.target.clone().ok_or("Bitte zuerst eine Wand oder Tür binden.")?;
                    let msg = Message {
                        antwort: if t.italian { "Porta al centro della parete" } else { "Tür in der Wandmitte" }.into(),
                        action: Action { tuer_aendern:Some(oeffnung::Edit::centered()), anschluss:true, ..Default::default() },
                    };
                    let before=self.revision.epoch();
                    self.apply_turn(msg,Some(&base),line.text.clone(),"CAD".into())?;
                    let order=self.live.talk.queue.pop_front().unwrap();
                    self.confirm_wall(order,before);
                    c.request_repaint();
                    return Ok(());
                }
                if matches!(action.as_str(),"verbindung zurück"|"wandverbindung zurück"|"annulla collegamento") {
                    self.undo_joint()?;
                    let t=&mut self.live.talk;
                    t.queue.pop_front().unwrap().report(Befund::status(t.italian,
                        "Wandverbindung zurückgenommen.","Collegamento annullato."));
                    c.request_repaint();
                    return Ok(());
                }
                if let Some(command)=platte::above_command(&action)? {
                    self.edit_above(command)?;
                    self.live.talk.queue.pop_front();
                    c.request_repaint();
                    return Ok(());
                }
                if let Some((number,mm)) = fach::lintel_command(&action)? {
                    let base = self.live.target.clone().ok_or("Bitte zuerst eine Wand binden.")?;
                    let msg = Message {
                        antwort: if t.italian { "Ingombro architrave" } else { "Sturzbereich" }.into(),
                        action: Action { lintel:Some((number,mm)), anschluss:true, ..Default::default() },
                    };
                    let before=self.revision.epoch();
                    self.apply_turn(msg,Some(&base),line.text.clone(),"CAD".into())?;
                    let order=self.live.talk.queue.pop_front().unwrap();
                    self.confirm_wall(order,before);
                    c.request_repaint();
                    return Ok(());
                }
            }
            let command = if t.slab.is_none() { trasse::command(&action, t.italian)? } else { None };
            let undo=matches!(command,Some(Restore(_))) || wall_undo(line).is_some() || spoken_undo(line);
            if let Some(Coordinate) = command {
                return self.coordinate_light(c);
            } else if let Some(Light(id)) = command {
                return self.start_routing(c,id,trasse::Mode::Light);
            } else if let Some(Beside(id)) = command {
                return self.start_routing(c,id,trasse::Mode::Beside);
            } else if let Some(BesideAll) = command {
                return self.route_all_beside(c);
            } else if let Some(Header) = command {
                self.inspect_bound_wall()?;
                let (_,r)=self.live.talk.inspection.as_ref().ok_or("Wandprüfung fehlt.")?;
                let [hit]=r.header_hits.hits.as_slice() else {
                    return Err(if self.live.talk.italian {"Indica un numero di linea dell’architrave."}
                        else {"Genau eine Leitung im Sturzbereich erforderlich."}.into());
                };
                return self.start_route(c,Some(hit.link));
            } else if let Some(Move(id)) = command {
                return self.start_route(c,id);
            } else if let Some(Restore(id)) = command {
                self.undo_route(id)?;
            } else if let Some(Preview(id)) = command {
                let it = t.italian;
                self.inspect_bound_wall()?;
                let (wall,report) = self.live.talk.inspection.as_ref().ok_or("Wandprüfung fehlt.")?;
                let link = trasse::select(report,id,it)?;
                let n = self.opening_route(*wall,link)?;
                self.live.talk.note(if it {
                    format!("Percorso #{link} · Alternative trovate {n} · Rete invariata")
                } else {
                    format!("Trasse #{link} · Gefundene Alternativen {n} · Netz unverändert")
                });
            } else if t.slab.is_none() && inspect {
                self.inspect_bound_wall()?;
                let t=&mut self.live.talk;
                let order=t.queue.pop_front().unwrap();
                if let Some((_, report))=&t.inspection {
                    order.report(Befund(report.finding(t.italian)));
                }
                c.request_repaint();
                return Ok(());
            } else if t.slab.is_none() && next {
                self.live.talk.wait_for_wall();
                self.live.target = None;
                self.live.error.clear();
            } else if let Some(id) = wall_undo(line) {
                self.undo_wall_step(id)?;
            } else if spoken_undo(line) {
                self.undo_package()?;
            } else {
                return self.launch_pending(c);
            }
            let t=&mut self.live.talk;
            let order=t.queue.pop_front().unwrap();
            if undo {order.report(Befund::status(t.italian,"Schritt zurückgenommen.","Modifica annullata."));}
            c.request_repaint();
            return Ok(());
        }
        self.launch_pending(c)
    }
    fn launch_pending(&mut self, c: &Context) -> R<()> {
        let l = &mut self.live;
        if l.talk.job.is_none()
            && !l.talk.queue.is_empty()
            && (l.talk.general || l.target.is_some() || l.talk.slab.is_some())
        {
            let base = if l.talk.general || l.talk.slab.is_some() {
                None
            } else {
                l.target.clone()
            };
            if let Some(t) = base.as_ref() {
                self.check_wall_target(t)?;
            }
            if let Some(s)=&self.live.talk.slab {s.check(self)?;}
            let assembly=if base.is_some(){
                folge::assembly(self.live.talk.queue.front().unwrap(),self.live.talk.italian)?
            }else{None};
            if self.live.talk.local {
                let before=self.revision.epoch();
                let follow=assembly.as_ref().map(|s|s.follow);
                let line = assembly.map(|s|s.wall).unwrap_or_else(||self.live.talk.queue.front().unwrap().text.clone());
                let msg = direkt::parse(&line, self.live.talk.italian)?;
                self.apply_turn(msg, base.as_ref(), line, "Lokale CAD-Regeln".into())?;
                let order=self.live.talk.queue.pop_front().unwrap();
                self.after_wall(order,before,follow);
                c.request_repaint();
            } else {
                self.live.talk.launch(c, base, assembly.map(|s|s.wall),None,None)
            }
        }
        if self.live.talk.job.is_some() {
            c.request_repaint_after(std::time::Duration::from_millis(180))
        }
        Ok(())
    }
    fn bind_talk_target(&mut self, id: u32) -> R<()> {
        let t = &self.live.talk;
        if !t.active || t.general || t.slab.is_some() || t.job.is_some()
            || !t.queue.is_empty() || self.live.mic.is_some() || !self.live.input.trim().is_empty() {
            return Err("Laufenden Auftrag zuerst abschließen.".into());
        }
        let target = Target::read(self, id)?;
        self.live.talk.clear_dialog();
        self.live.talk.note(target.label());
        self.live.target = Some(target);
        self.live.error.clear();
        Ok(())
    }
    pub(super) fn talk_ui(&mut self, ui: &mut Ui, c: &Context) {
        let mut end = false;
        let mut undo = false;
        let mut selective = false;
        let mut undo_wall = None;
        let mut bind_target = None;
        let mut refresh = false;
        let mut inspect = false;
        let mut preview = false;
        let has_rooms = !self.book.rooms.is_empty();
        let kitchen_step = self.kitchen_step();
        let cabinet_step = self.cabinet_step();
        let cabinet = self.perspective && self.cabinet_focus_name().is_some();
        let standalone = cabinet && self.furniture_without_bays();
        let selected_target = self.sel.and_then(|id| self.doc.items.iter()
            .find(|i| i.id == id && (i.kind == Kind::Wall || i.kind.is_opening())))
            .map(|i| (i.id, match i.kind {
                Kind::Wall => "Wand", Kind::Door => "Tür", _ => "Fenster",
            }));
        let l = &mut self.live;
        let t = &mut l.talk;
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(TEAL, match (t.italian,t.local,t.general) {
                (true,true,_) => "CAD · locale", (true,false,true) => "Agente IA · domande", (true,false,false) => "Agente IA · diretto",
                (false,true,_) => "CAD · lokal", (false,false,true) => "KI-Agent · Fragen", (false,false,false) => "KI-Agent · direkt",
            });
            if let Some(account) = &t.account {
                let label = if t.italian { "Account" } else { "Konto" };
                ui.small(account.endpoint_label().unwrap_or_else(||format!("{label} {}", account.number())));
            }
            ui.strong(if let Some(s)=&t.slab {
                s.label()
            } else if cabinet && l.target.is_none() {
                if t.italian { "Mobile" } else { "Möbel" }.into()
            } else if t.general {
                "Gespräch ohne Wand".into()
            } else {
                l.target
                    .as_ref()
                    .map_or("Warte auf nächste Wand".into(), |x| {
                        x.label()
                    })
            });
            if !t.general && t.slab.is_none() && l.target.is_some() && ui.add_enabled(
                t.job.is_none() && t.queue.is_empty() && l.mic.is_none() && l.input.trim().is_empty(),
                Button::new(if t.italian { "Prossima parete" } else { "Nächste Wand" }),
            ).on_hover_text("Die nächste gezeichnete Wand binden. Bisherige KI-Schritte bleiben rücknehmbar.").clicked() {
                t.wait_for_wall();
                l.error.clear();
                l.target = None;
            }
            if !t.general && t.slab.is_none() {
                if let Some(target) = &l.target {
                    let report = t.inspection.as_ref().filter(|(id,_)|*id == target.base.wall).map(|(_,r)|r)
                        .or_else(||t.undo.last().filter(|s|s.wall()==target.base.wall).and_then(|s|s.report.as_ref()));
                    if let Some(r) = report.filter(|r| (r.network.count>0 || r.header_hits.count>0) && r.network.unresolved==0) {
                        let idle = t.queue.is_empty() && t.job.is_none() && l.mic.is_none() && !t.paused && l.input.trim().is_empty();
                        if let Some(line) = trasse::move_button(ui,idle,r,t.italian) { t.submit(line); }
                    }
                    inspect = ui.add_enabled(t.job.is_none() && t.queue.is_empty(),
                        Button::new(if t.italian { "Verifica raccordi" } else { "Anschluss prüfen" }))
                        .on_hover_text("Lokale Prüfung von Wandkopf und Wandfuß ohne Modellaufruf").clicked();
                    preview = ui.button(if t.italian {"Forma parete"} else {"Wandform"})
                        .on_hover_text(if t.italian {"Superfici nette e variante 3D temporanea"} else {"Nettoflächen und temporäre 3D-Variante"}).clicked();
                }
                if t.paused && l.target.is_some() {
                    refresh=ui.button(if t.italian {"Aggiorna riferimento"} else {"Modellstand übernehmen"})
                        .on_hover_text("Aktuelle Maße derselben Wandgruppe einlesen. Offene Aufträge bleiben pausiert.").clicked();
                }
                if let Some((id,name)) = selected_target.filter(|(id,_)| l.target.as_ref().map(Target::selection) != Some(*id)) {
                    let idle = t.job.is_none() && t.queue.is_empty() && l.mic.is_none() && l.input.trim().is_empty();
                    if ui.add_enabled(idle, Button::new(format!("{name} #{id} binden"))).clicked() {
                        bind_target = Some(id);
                    }
                }
            }
            if t.slab.as_ref().is_some_and(|s|s.can_undo()) && ui.add_enabled(t.job.is_none()&&t.queue.is_empty()&&l.mic.is_none(),Button::new("KI-Aufbau zurück")).clicked() { selective=true; }
            let idle = t.job.is_none() && t.queue.is_empty() && !t.paused && l.mic.is_none() && l.input.trim().is_empty();
            if let Some(line) = trasse::restore_button(ui,idle,t) { t.submit(line); }
            if let Some((_,n))=cabinet_step {
                let label=match (n,t.italian) {
                    (0,true)=>"Annulla mobile".to_owned(),(0,false)=>"Möbel zurück".to_owned(),
                    (_,true)=>format!("Annulla colonna {n}"),(_,false)=>format!("Spalte {n} zurück"),
                };
                if ui.add_enabled(idle,Button::new(label)).clicked(){
                    t.submit(if t.italian {"Annulla modifica mobile"}else{"Möbel zurück"}.into());
                }
            }
            if let Some((_,n))=kitchen_step {
                let label=if t.italian {format!("Annulla cucina M{n:02}")}else{format!("Küche M{n:02} zurück")};
                if ui.add_enabled(idle,Button::new(label)).clicked(){
                    t.submit(if t.italian {"Annulla modifica cucina"}else{"Küche zurück"}.into());
                }
            }
            let count = self.book.network.requests().len();
            if count > 0 && ui.add_enabled(!t.paused, Button::new(
                format!("{} · {count}", if t.italian { "Fori" } else { "Durchbrüche" })
            )).clicked() {
                t.submit(if t.italian { "Mostrami il foro" } else { "Zeig mir den Durchbruch" }.into());
            }
            if !t.joints.is_empty() && ui.add_enabled(t.job.is_none() && t.route.is_none() && t.queue.is_empty() && !t.paused,Button::new(if t.italian {"Annulla collegamento"} else {"Verbindung zurück"})).clicked() {
                t.submit("Verbindung zurück".into());
            }
            if !t.above.is_empty() && ui.add_enabled(idle,Button::new(if t.italian {"Annulla soletta"} else {"Platte zurück"})).clicked() {
                t.submit("Platte darüber zurück".into());
            }
            if let Some(step)=t.undo.last(){
                if ui.add_enabled(t.job.is_none()&&t.queue.is_empty()&&l.mic.is_none(),Button::new(if step.local {format!("Lokal #{} zurück",step.wall())} else {format!("KI-Schritt #{} zurück",step.wall())})).on_hover_text("Nur die letzte Agentenänderung zurücknehmen. Spätere Änderungen an anderen Wänden bleiben erhalten.").clicked(){selective=true;}
            }
            if let Some(last) = t.undo.last() {
                if t.undo.iter().any(|d| d.wall() != last.wall()) {
                    ui.add_enabled_ui(t.job.is_none() && t.queue.is_empty() && l.mic.is_none(), |ui| {
                        ui.menu_button(if t.italian { "Altre pareti" } else { "Andere Wände" }, |ui| {
                            let mut seen = std::collections::BTreeSet::from([last.wall()]);
                            for d in t.undo.iter().rev().filter(|d| seen.insert(d.wall())) {
                                let id = d.wall();
                                let label = if d.local && t.italian { format!("Parete #{id} · Annulla modifica locale") }
                                    else if d.local { format!("Wand #{id} · Lokalen Schritt zurück") }
                                    else if t.italian { format!("Parete #{id} · Annulla ultima modifica IA") }
                                    else { format!("Wand #{id} · Letzten KI-Schritt zurück") };
                                if ui.button(label).on_hover_text(d.readback(t.italian)).clicked() {
                                    undo_wall = Some(id);
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                }
            }
            let can_switch = l.mic.is_none() && t.job.is_none() && t.route.is_none() && t.queue.is_empty();
            if ui.add_enabled(can_switch,Checkbox::new(&mut t.italian,"Italiano")).changed()
            {
                if l.input == folge::example(!t.italian) {
                    l.input = folge::example(t.italian).into();
                } else if l.input == raumbezug::with_route(!t.italian) {
                    l.input = raumbezug::with_route(t.italian);
                }
            }
            if l.mic.is_none() {
                let ready=crate::konto::transkription::available();
                if !ready { l.api_speech=false; }
                let label=if t.italian {"Audio a OpenAI · API"} else {"Audio an OpenAI · API"};
                ui.add_enabled(ready,Checkbox::new(&mut l.api_speech,label)).on_hover_text(
                    if !ready { "OPENAI_API_KEY fehlt / manca" }
                    else if t.italian {"GPT Transcribe · ogni frase fino allo stop · addebito API separato"}
                    else {"GPT Transcribe · jeder Satz bis Stopp · separate API-Abrechnung"});
                #[cfg(windows)]
                if !l.api_speech {l.share_findings=false;}
            } else if l.api_speech {
                #[cfg(windows)]
                let sharing=l.duplex.as_ref().is_some_and(|d|d.findings);
                #[cfg(not(windows))]
                let sharing=false;
                ui.colored_label(RED,if sharing {
                    if t.italian {"Audio + risultati CAD → OpenAI"} else {"Audio + CAD-Befunde → OpenAI"}
                } else {"Audio → OpenAI API"});
            }
            if l.mic.is_some() {
                ui.small(l.points.cabinets.label(t.italian).unwrap_or_else(||l.points.label()));
                l.points.waiting(ui, t.italian);
                #[cfg(windows)]
                let duplex=l.duplex.is_some();
                #[cfg(not(windows))]
                let duplex=false;
                if !duplex {
                ui.checkbox(&mut t.auto_speak, if t.italian { "Risposta vocale" } else { "Antworten hören" })
                    .on_hover_text(if t.italian { "Il microfono si ferma durante la risposta e poi riprende." }
                        else { "Mikrofon pausiert beim Vorlesen und hört danach automatisch weiter zu." });
                }
            }
            t.playback(ui,c,l.mic.is_some());
            if t.local {
                ui.menu_button(if t.italian { "Comandi" } else { "Befehle" }, |ui| {
                    if has_rooms {
                        let label=if t.italian {"Parete tra due locali …"} else {"Wand zwischen zwei Räumen …"};
                        let example=if t.italian {raumbezug::EXAMPLE_IT} else {raumbezug::EXAMPLE};
                        if ui.add_enabled(l.input.is_empty(),Button::new(label)).on_hover_text(example).clicked(){
                            l.input=example.into();
                            ui.close_menu();
                        }
                        let label=if t.italian {"Parete e linea accanto all’architrave …"} else {"Trennwand und Leitung neben Sturz …"};
                        let example=raumbezug::with_route(t.italian);
                        if ui.add_enabled(l.input.is_empty(),Button::new(label)).on_hover_text(&example).clicked(){
                            l.input=example;
                            ui.close_menu();
                        }
                        ui.separator();
                    }
                    let combine=matches!(platte::above_command(&l.input.to_lowercase()),Ok(None));
                    for &example in direkt::examples(t.italian) {
                        if ui.add_enabled(combine,Button::new(example)).clicked() {
                            if l.input.is_empty() { l.input = example.into(); }
                            else { l.input.push_str("; "); l.input.push_str(example); }
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    let window = l.target.as_ref().is_some_and(|target|
                        oeffnung::resolve(&target.base.members,target.base.wall,target.opening,Kind::Window).is_some());
                    if window {
                        let example = if t.italian { "Alza questa finestra ad almeno 90 cm sopra il terreno" }
                            else { "Hebe dieses Fenster auf mindestens 90 cm über dem Gelände an" };
                        if ui.add_enabled(l.input.is_empty(), Button::new(example)).clicked() {
                            l.input = example.into();
                            ui.close_menu();
                        }
                    }
                    let example=if t.italian {"Sposta la lampada e le linee elettriche"} else {"Leitungen umlegen und Leuchte versetzen"};
                    if ui.add_enabled(l.input.is_empty() && l.target.is_some(),Button::new(example)).clicked() {
                        l.input=example.into();
                        ui.close_menu();
                    }
                    let example=if t.italian {"Soletta sopra 24 cm quota fissa"} else {"Rohplatte darüber 24 cm Bodenhöhe fest"};
                    if ui.add_enabled(l.input.is_empty() && l.target.is_some(),Button::new(example)).clicked() {
                        l.input=example.into();
                        ui.close_menu();
                    }
                });
            } else {
                ui.add_enabled(t.job.is_none(), Checkbox::new(&mut t.parallel, "Parallel prüfen"))
                    .on_hover_text("Zweiter Modellaufruf je Satz. Nur übereinstimmende Aktionen werden ausgeführt.");
            }
            if !t.paused && ui.button(if t.italian {"Pausa"} else {"Anhalten"}).on_hover_text("Laufenden Auftrag abbrechen und mit allen Folgesätzen zur Korrektur behalten.").clicked() {
                t.hold();
                t.note(if t.italian {"In pausa · Richieste conservate in locale."} else {"Angehalten · Aufträge bleiben lokal."}.into());
            }
            if ui.button("Stopp").on_hover_text("Gespräch beenden und offene Aufträge verwerfen").clicked() {
                end = true
            }
            if !t.general && ui.button("Rückgängig · Strg+Z").on_hover_text("Gespräch beenden und letzten Planschritt zurücknehmen, auch manuelle Änderungen").clicked() {
                undo = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            #[cfg(windows)]
            if l.api_speech && l.mic.is_none() && !t.paused {
                ui.checkbox(&mut l.share_findings, if t.italian {"Risultati CAD a GPT-Live"} else {"CAD-Befunde an GPT-Live"})
                    .on_hover_text(if t.italian {"Solo per questa sessione Live. Condivide misure, esiti e numero di conflitti dei comandi vocali. Nessun file o ID."}
                        else {"Nur für diese Live-Sitzung. Sendet Maße, Prüfstatus und Konfliktzahlen zu Sprachaufträgen. Keine Dateien oder Objekt-IDs."});
                let label=if t.italian {"GPT-Live 1.1 · a pagamento"} else {"GPT-Live 1.1 · kostenpflichtig"};
                if ui.add_enabled(t.voice.is_none(),Button::new(label)).on_hover_text(if t.italian {
                    "Audio continuo a OpenAI e risposta vocale fino allo stop. Usa le cuffie. Tariffa API a tempo."
                } else {
                    "Sendet durchgehend Mikrofonton an OpenAI und spielt Antworten ab. API nach Laufzeit. Headset empfohlen."
                }).clicked() {
                    t.stop_audio();
                    l.error.clear();
                    l.points=Default::default();
                    l.meter=Default::default();
                    let findings=std::mem::take(&mut l.share_findings);
                    l.duplex=Some(liveaudio::Captions{findings,..Default::default()});
                    l.mic=Some(liveaudio::listen(c,t.italian,l.prepared.claim(t.italian),findings));
                }
            }
            if l.mic.is_some() {
                if ui
                    .button(RichText::new(if l.mic.as_ref().is_some_and(|m| m.gate.closed) {
                        if t.italian { "Microfono in pausa · Stop".into() } else { "Mikro pausiert · Aus".into() }
                    } else if t.italian {String::from("● Ascolto · Stop")}
                    else { String::from("● Höre zu · Stopp") }).color(RED))
                    .clicked()
                {
                    t.stop_audio();
                    l.mic = None;
                    #[cfg(windows)]
                    {l.duplex=None;}
                    l.meter = Default::default();
                    l.pending = 0;
                    l.points = Default::default();
                } else {
                    l.meter.show(ui, t.italian, l.pending);
                }
            } else if !t.paused && ui
                .add_enabled(t.voice.is_none(),Button::new(if l.api_speech {
                    if t.italian {"Ascolta · API a pagamento"} else {"Zuhören · API kostenpflichtig"}
                } else {"Zuhören"}))
                .on_hover_text(if l.api_speech {
                    if t.italian {"Ogni frase registrata viene inviata a OpenAI fino allo stop."}
                    else {"Jeder aufgenommene Satz geht bis Stopp an OpenAI. Die Mausspur bleibt lokal."}
                } else if t.local { "Whisper und CAD-Regeln auf diesem Gerät · direkte Änderungen" } else { "Whisper lokal · erkannte Sätze an den KI-Agenten · direkte CAD-Änderungen" })
                .clicked()
            {
                t.voice = None;
                #[cfg(windows)]
                { l.share_findings=false; }
                l.error.clear();
                l.points = Default::default();
                l.meter = Default::default();
                l.mic = Some(Mic::start(c, t.italian, l.prepared.claim(t.italian).for_book(&self.book),l.api_speech))
            }
            let r = ui.add(
                TextEdit::singleline(&mut l.input)
                    .desired_width((ui.available_size_before_wrap().x - if t.queue.is_empty() { 110. } else { 230. }).max(150.))
                    .hint_text(if standalone {
                        if t.italian { "Selezione 20 cm a sinistra" } else { "Auswahl 20 cm nach links" }
                    } else if cabinet {
                        if t.italian { "In questa colonna quattro ripiani e tre cassetti in basso" }
                        else { "In dieser Spalte vier Regalböden und drei Schubladen unten" }
                    } else if t.local { direkt::examples(t.italian)[0] } else if t.italian { "Fai una domanda o chiedi una modifica …" } else { "Frage stellen oder Änderung beauftragen …" }),
            );
            if !l.input.is_empty() {
                r.clone().on_hover_text(&l.input);
            }
            let available = t.queue.len()<6 && l.input.trim().chars().count()<=1600;
            if ui.add_enabled(available,Button::new(match (t.paused,t.italian) {(true,true)=>"Accoda",(false,true)=>"Invia",(true,false)=>"Einreihen",_=>"Senden"})).clicked()
                || available && r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            {
                t.submit(std::mem::take(&mut l.input));
                r.request_focus();
                c.request_repaint();
            }
            if !t.queue.is_empty() {
                ui.label(RichText::new(format!("Offen · {}", t.queue.len())).small());
            }
        });
        #[cfg(windows)]
        if let Some(d)=&l.duplex {
            ui.horizontal_wrapped(|ui|{
                ui.strong(if d.connected {"GPT-Live 1.1"} else if t.italian {"Connessione…"} else {"Verbinde…"});
                if !d.user.is_empty(){ui.label(format!("{} · {}",if t.italian {"Tu"} else {"Du"},d.user));}
                if !d.model.is_empty(){ui.colored_label(TEAL,format!("Live · {}",d.model));}
            });
        }
        if cfg!(all(windows, not(test))) && !t.paused && l.mic.is_none() && !end && !undo {
            l.prepared.prepare(t.italian);
        }
        if t.paused {
            #[cfg(windows)]
            {l.duplex=None;}
            l.prepared = Default::default();
            t.stop_audio();
            l.mic = None;
            l.meter = Default::default();
            l.points=Default::default();
            l.pending = 0;
        }
        let held = t.paused;
        if t.paused && !t.local && !t.general && t.slab.is_none() && t.job.is_none()
            && ui.button(if t.italian { "Continua in locale" } else { "Lokal weiterarbeiten" })
                .on_hover_text("Wechselt zu festen Wandbefehlen. Die Aufträge bleiben bis zum Fortsetzen pausiert.").clicked() {
            t.use_local();
        }
        t.monitor(ui);
        if held && !t.paused { l.error.clear(); }
        self.wall_preview(c, preview);
        if inspect {
            if let Err(e) = self.inspect_bound_wall() { self.live.error = e; }
        }
        if !self.local_report_ui(ui) {
            let t = &self.live.talk;
            if let Some(step) = t.undo.last() {
                if let Some(report) = &step.report {
                    if let Some(link) = report.show(ui, step.wall(), t.italian, step.local) {
                        if let Err(e) = self.opening_route(step.wall(),link) { self.live.error = e; }
                    }
                }
            }
        }
        let shown = self.live.talk.log.back().is_some_and(|s|self.preparation_displays(s));
        let l = &mut self.live;
        let t = &mut l.talk;
        if let Some(s) = t.log.back() {
            if !shown {
                ui.add(Label::new(RichText::new(s).color(TEAL)).truncate())
                    .on_hover_text(s);
            }
            ui.collapsing("Verlauf", |ui| {
                ScrollArea::vertical().max_height(120.).show(ui, |ui| {
                    for row in t.log.iter().rev() {
                        ui.label(row);
                    }
                });
            });
        }
        if !l.error.is_empty() {
            ui.colored_label(RED, &l.error);
        }
        if refresh {
            if let Err(e)=self.refresh_held_wall() {
                self.live.error=e;
            }
        }
        if let Some(id) = bind_target {
            if let Err(e) = self.bind_talk_target(id) {
                self.live.error = e;
            }
        }
        if selective || undo_wall.is_some() {
            if let Err(e) = match undo_wall.or_else(||self.live.talk.undo.last().map(|s|s.wall())) {
                Some(id) => self.undo_wall_step(id),
                None => self.undo_package(),
            } {
                self.live.talk.note(e)
            }
        }
        if undo {
            self.history(false);
        }
        if end || undo {
            self.end_talk();
        }
        if !end && !undo {
            if let Err(e) = self.tick_talk(c) {
                let l=&mut self.live;
                if l.listening() && l.talk.local && !l.talk.paused && l.talk.queue.len()==1 && l.talk.route.is_none() {
                    let line=l.talk.queue.pop_front().unwrap();
                    l.talk.note(format!("{line} → {e}"));
                    line.report(Befund::status(l.talk.italian,"Auftrag nicht bestätigt. Bitte den Hinweis in CAD prüfen.",
                        "Operazione non confermata. Controlla l’avviso in CAD."));
                } else {
                    l.talk.fail(e);
                    l.stop();
                }
                c.request_repaint();
            }
            self.live.audio_turn(c);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn question_and_limits() {
        let (_, mut p) = scene();
        let original = p.doc.clone();
        let mut j = job(&p, A);
        j.answers[0].as_mut().unwrap().action = Action::default();
        p.finish_turn(j).unwrap();
        assert_eq!(p.doc, original);
        let mut j = job(&p, A);
        j.answers[0].as_mut().unwrap().action.kern_mm = Some(900);
        assert!(p.finish_turn(j).is_err());
        assert_eq!(p.doc, original);
        let mut j = job(&p, A);
        j.base = None;
        assert!(p.finish_turn(j).is_err());
        assert_eq!(p.doc, original);
    }
    fn scene() -> (Context, Plan) {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(50., 50.));
        p.place(Pt::new(54., 50.));
        p.live.talk.active = true;
        p.live.talk.parallel = true;
        (c, p)
    }
    fn job(p: &Plan, s: &str) -> Job {
        Job {
            cabinet:None,
            kitchen:None,
            checked_epoch: None,
            _stop: Cancel::default(),
            rx: mpsc::channel().1,
            answers: [Some(decode(s).unwrap()), None],
            tokens: 0,
            parallel: false,
            line: "Test".into(),
            start: Instant::now(),
            base: p.live.target.clone(),
        }
    }
    const A: &str = r#"{"antwort":"Innenwand","innenwand":true,"spiegeln":false,"material":false}"#;
    const B: &str = r#"{"antwort":"Umkehren","innenwand":false,"spiegeln":true,"material":false}"#;
    #[test]
    fn moebel_local_dialog() -> R<()> {
        for (text, reply) in [("Richte das Geschoss ein.", "neue Möbel"), ("Arreda il piano!", "nuovi arredi")] {
            let c = Context::default();
            let mut p = Box::new(Plan::new(&c));
            p.room_design_case()?;
            let (tx, rx) = mpsc::sync_channel(1);
            p.live.talk.queue.push_back(Auftrag::live(text.into(),"einrichten".into(),tx));
            p.tick_talk(&c)?;
            let (_, result) = rx.try_recv().unwrap();
            assert!(result.0.contains(reply));
            assert!(p.live.talk.queue.is_empty() && p.live.talk.job.is_none());
            assert!(p.book.volumes.furniture.len() >= 10);
            assert_eq!(p.live.talk.log.back(), Some(&result.0));
        }
        Ok(())
    }

    #[test]
    fn stoffe_auskunft_waehrend_og_zeichnung() -> R<()> {
        let c=Context::default();
        let mut p=Box::new(Plan::new(&c));
        p.furniture_demo()?;
        p.furnishing.open=false;
        p.live.open=true;
        p.live.talk.active=true;
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1.,1.));
        p.place(Pt::new(2.,2.));
        let upper=(p.doc.clone(),p.book.clone(),p.sel,p.anchor,p.revision.epoch());
        for (line,word) in [("Wie viel Mineralwolle ist verbaut?","4 Wände"),("Dove usiamo la lana minerale?","4 pareti")]{
            let (tx,rx)=mpsc::sync_channel(1);
            p.live.talk.queue.push_back(Auftrag::live(line.into(),"baustoff".into(),tx));
            p.tick_talk(&c)?;
            let (_,reply)=rx.try_recv().unwrap();
            println!("{}",reply.0);
            assert!(reply.0.contains(word)&&reply.0.contains("9,062 m³")&&reply.0.contains("589,008 kg"));
            assert_eq!(upper,(p.doc.clone(),p.book.clone(),p.sel,p.anchor,p.revision.epoch()));
            assert!(p.live.talk.job.is_none()&&p.live.talk.queue.is_empty());
        }
        Ok(())
    }

    #[test]
    fn moebel_ziegel_im_eg_waehrend_og_zeichnung() -> R<()> {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.furniture_demo()?;
        p.furnishing.open = false;
        p.live.open = true;
        p.live.talk.active = true;
        let original = p.book.volumes.furniture.clone();
        let eg = p.doc.clone();
        let id = 9;
        p.live.target = Some(Target::read(&p, id)?);
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Wall));
        p.place(Pt::new(1.,1.));
        p.place(Pt::new(2.,2.));
        let upper = (p.doc.clone(),p.sel,p.anchor);
        p.furnishing.freeze = true;
        let error = p.take_wall_stack("Ziegel 25",false,true).unwrap_err();
        assert!(error.contains("Stellplatz"),"{error}");
        assert_eq!(p.book.volumes.furniture,original);
        assert_eq!(p.book.plan(&p.doc,id),&eg);
        p.furnishing.freeze = false;
        let (tx,rx) = mpsc::sync_channel(1);
        p.live.talk.queue.push_back(Auftrag::live("Kopiere den Aufbau Ziegel 25.".into(),"aufbau".into(),tx));
        p.tick_talk(&c)?;
        let (_,reply)=rx.try_recv().unwrap();
        assert!(reply.0.contains("3 Möbel verschoben"),"{}",reply.0);
        assert_eq!(p.book.walls[&id].core,250.);
        assert_eq!(upper,(p.doc.clone(),p.sel,p.anchor));
        let step=p.live.talk.undo.last().unwrap();
        assert!(step.readback(true).contains("3 mobili"));
        assert!(step.readback(true).contains("allacciamenti"));
        assert!(reply.0.contains("Anschlüsse prüfen"));
        assert!(step.finding(false).0.contains("3 Möbelstücke"));
        let changed=p.book.volumes.furniture.clone();
        let indices: Vec<_>=changed.iter().zip(&original).enumerate()
            .filter_map(|(i,(a,b))|(a!=b).then_some(i)).collect();
        assert_eq!(indices.len(),3);
        p.book.volumes.furniture[indices[0]].automatic=false;
        assert!(p.undo_wall_step(id).is_err());
        assert_eq!(p.book.walls[&id].core,250.);
        p.book.volumes.furniture[indices[0]].automatic=true;
        assert_eq!(p.book.volumes.furniture,changed);
        p.undo_wall_step(id)?;
        assert_eq!(p.book.plan(&p.doc,id),&eg);
        assert_eq!(p.book.volumes.furniture,original);
        assert_eq!(upper,(p.doc.clone(),p.sel,p.anchor));
        Ok(())
    }

    #[test]
    fn moebel_optimieren_waehrend_og_zeichnung() -> R<()> {
        for (it,compact) in [(false,false),(true,false),(false,true),(true,true)] {
            let c=Context::default();
            let mut p=Box::new(Plan::new(&c));
            p.room_design_case()?;
            p.furnish_floor(it)?;
            let before=p.book.volumes.furniture.clone();
            let (tx,rx)=mpsc::sync_channel(2);
            let optimise=match(it,compact){
                (true,true)=>"Ottimizza i percorsi con mobili compatti.",
                (false,true)=>"Optimiere die Laufwege mit kompakten Möbeln.",
                (true,false)=>"Ottimizza i percorsi.",
                (false,false)=>"Optimiere die Laufwege.",
            };
            p.live.talk.queue.push_back(Auftrag::live(optimise.into(),"wege".into(),tx.clone()));
            p.tick_talk(&c)?;
            assert!(p.live.talk.layout.is_some());
            assert!(p.switch_floor(2));
            p.tool(Tool::Draw(Kind::Wall));
            p.place(Pt::new(1.,1.));
            p.place(Pt::new(2.,2.));
            let upper=(p.doc.clone(),p.sel,p.anchor);
            let start=Instant::now();
            while p.live.talk.layout.is_some(){
                assert!(start.elapsed().as_secs()<20);
                std::thread::sleep(std::time::Duration::from_millis(5));
                p.tick_talk(&c)?;
            }
            let (_,reply)=rx.try_recv().unwrap();
            println!("{}",reply.0);
            let expected=match(it,compact){
                (true,true)=>"5 arredi ridimensionati",
                (false,true)=>"5 Maßänderungen",
                (true,false)=>"arredi spostati",
                (false,false)=>"Möbel verschoben",
            };
            assert!(reply.0.contains(expected));
            assert_ne!(p.book.volumes.furniture,before);
            assert_eq!(upper,(p.doc.clone(),p.sel,p.anchor));
            p.place(Pt::new(3.,2.));
            let after=(p.doc.clone(),p.sel,p.anchor);
            let undo=if it{"Annulla l’ottimizzazione dei percorsi."}else{"Wegeoptimierung zurücknehmen."};
            p.live.talk.queue.push_back(Auftrag::live(undo.into(),"undo".into(),tx));
            p.tick_talk(&c)?;
            let (_,reply)=rx.try_recv().unwrap();
            assert!(reply.0.contains(if it{"annullata"}else{"zurückgenommen"}));
            assert_eq!(p.book.volumes.furniture,before);
            assert_eq!(after,(p.doc.clone(),p.sel,p.anchor));
            assert_eq!(p.book.index(),2);
        }
        Ok(())
    }

    #[test]
    fn serial_undo() {
        let (_, mut p) = scene();
        let a = job(&p, A);
        p.place(Pt::new(54., 57.));
        let anchor = p.anchor;
        let before = p.doc.clone();
        p.finish_turn(a).unwrap();
        assert_eq!(anchor, p.anchor);
        let mid = p.doc.clone();
        assert_ne!(before, mid);
        p.finish_turn(job(&p, B)).unwrap();
        assert_ne!(mid, p.doc);
        assert_eq!(before.items.last(), p.doc.items.last());
        p.history(false);
        assert_eq!(p.doc, mid);
        assert!(!p.live.talk.active);
        p.history(false);
        assert_eq!(before, p.doc);
    }
    #[test]
    fn dissent_and_unknown() {
        let (_, mut p) = scene();
        let mut j = job(&p, A);
        j.parallel = true;
        let (tx, rx) = mpsc::channel();
        j.rx = rx;
        tx.send((
            1,
            Ok(Reply {
                text: B.into(),
                tokens: 0,
            }),
        ))
        .unwrap();
        p.live.talk.job = Some(j);
        assert!(p.live.talk.receive().is_err());
        assert!(decode(&A.replace("innenwand", "delete")).is_err());
        assert!(decode(&A.replace("true", "true,\"delete\":true")).is_err());
    }
    // Realer egui-Ereignispfad mit kontrollierbarer Reihenfolge der Modellantworten.
    fn draw(p: &mut Plan, c: &Context, size: Vec2, events: Vec<eframe::egui::Event>) -> FullOutput {
        c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                focused: true,
                events,
                ..Default::default()
            },
            |ctx| p.live_bar(ctx),
        )
    }
    fn click(p: &mut Plan, c: &Context, size: Vec2, text: &str) {
        for _ in 0..3 {
            draw(p, c, size, vec![]);
        }
        let out = draw(p, c, size, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| {
                let Shape::Text(t) = &s.shape else {
                    return None;
                };
                let pos = t.pos + t.galley.size() * 0.5;
                (t.galley.text() == text && s.clip_rect.contains(pos)).then_some(pos)
            })
            .unwrap_or_else(|| panic!("{text} fehlt bei {size:?}"));
        for pressed in [true, false] {
            draw(
                p,
                c,
                size,
                vec![
                    eframe::egui::Event::PointerMoved(pos),
                    eframe::egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    }
    pub(super) fn pending(p: &mut Plan) -> mpsc::Sender<(usize, R<Reply>)> {
        let (tx, rx) = mpsc::channel();
        let mut next = job(p, A);
        next.rx = rx;
        next.answers = [None, None];
        next.parallel = true;
        next.line = p.live.talk.queue.pop_front().unwrap();
        p.live.talk.job = Some(next);
        tx
    }
    pub(super) fn response(text: &str) -> R<Reply> {
        Ok(Reply {
            text: text.into(),
            tokens: 12,
        })
    }

    #[test]
    fn fachfolge_language_persists_but_session_is_closed() -> R<()> {
        let c=Context::default();
        let mut p=Box::new(Plan::new(&c));
        p.sequence_case(true)?;
        let size=vec2(1280.,720.);
        click(&mut p,&c,size,"Italiano");
        assert_eq!(p.live.input,folge::EXAMPLE);
        p.live.input="Eigene Änderung".into();
        click(&mut p,&c,size,"Italiano");
        assert!(p.live.talk.italian);
        assert_eq!(p.live.input,"Eigene Änderung");
        p.live.talk.note("frühere Sitzung".into());
        p.live.api_speech=true;
        #[cfg(windows)]
        {p.live.share_findings=true;}
        click(&mut p,&c,size,"Stopp");
        assert!(!p.talking() && p.live.talk.italian && p.live.talk.log.is_empty());
        assert!(p.live.input.is_empty() && p.live.mic.is_none() && !p.live.api_speech);
        #[cfg(windows)]
        assert!(!p.live.share_findings && p.live.duplex.is_none());
        click(&mut p,&c,size,"Lokal direkt");
        assert!(p.talking() && p.live.talk.italian && p.live.talk.local);
        assert_eq!(p.live.talk.log.len(),1);
        assert!(p.live.talk.log[0].starts_with("Comandi CAD"));
        assert!(p.live.mic.is_none() && p.live.talk.account.is_none());
        Ok(())
    }

    #[test]
    fn speech_api_is_opt_in_before_opening_microphone() {
        for size in [vec2(1440.,900.),vec2(1280.,720.),vec2(1024.,620.),vec2(720.,640.)] {
            let (c,mut p)=scene();
            assert!(!p.live.api_speech);
            click(&mut p,&c,size,"Audio an OpenAI · API");
            let enabled=crate::konto::transkription::available();
            assert_eq!(p.live.api_speech,enabled);
            assert!(p.live.mic.is_none());
            let out=draw(&mut p,&c,size,vec![]);
            let label=if enabled {"Zuhören · API kostenpflichtig"} else {"Zuhören"};
            #[cfg(windows)]
            if enabled {
                assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
                    if t.galley.text()=="GPT-Live 1.1 · kostenpflichtig" && s.clip_rect.contains(t.pos+t.galley.size()*0.5))));
                assert!(p.live.duplex.is_none());
                assert!(!p.live.share_findings);
                click(&mut p,&c,size,"CAD-Befunde an GPT-Live");
                assert!(p.live.share_findings && p.live.mic.is_none());
            }
            assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
                if t.galley.text()==label && s.clip_rect.contains(t.pos+t.galley.size()*0.5))));
            click(&mut p,&c,size,"Audio an OpenAI · API");
            assert!(!p.live.api_speech && p.live.mic.is_none());
            #[cfg(windows)]
            assert!(!p.live.share_findings);
        }
    }

    #[test]
    fn monitor_keeps_input_and_send_on_same_line() {
        for size in [vec2(1440.,900.),vec2(1024.,620.),vec2(720.,640.)] {
            let (c,mut p)=scene();
            for queued in [false,true] {
                if queued {p.live.talk.submit("Innenwand".into());}
                for _ in 0..3 {draw(&mut p,&c,size,vec![]);}
                let out=draw(&mut p,&c,size,vec![]);
                let y=|label:&str| out.shapes.iter().find_map(|s| {
                    let Shape::Text(t)=&s.shape else {return None;};
                    (t.galley.text()==label).then_some(t.pos.y)
                }).unwrap();
                assert!((y("Zuhören")-y("Senden")).abs()<8.,"{size:?}");
            }
        }
    }
    #[test]
    fn monitor_keeps_pending_work_and_drops_late_replies() {
        for size in [vec2(1440.,900.),vec2(1024.,620.),vec2(720.,640.)] {
            let (c,mut p)=scene();
            let original=p.doc.clone();
            p.live.talk.submit("Innenwand".into());
            p.live.talk.submit("Spiegeln".into());
            let tx=pending(&mut p);
            tx.send((1,response(A))).unwrap();
            draw(&mut p,&c,size,vec![]);
            click(&mut p,&c,size,"Anhalten");
            assert!(p.live.talk.paused);
            assert!(tx.send((0,response(A))).is_err());
            assert_eq!(p.live.talk.queue,["Innenwand","Spiegeln"]);
            click(&mut p,&c,size,"↓");
            assert_eq!(p.live.talk.queue,["Spiegeln","Innenwand"]);
            click(&mut p,&c,size,"Entfernen");
            assert_eq!(p.live.talk.queue,["Innenwand"]);
            p.live.talk.queue[0].text.clear();
            click(&mut p,&c,size,"Fortsetzen");
            assert!(p.live.talk.paused);
            p.live.talk.queue[0]="Innenwand".into();
            click(&mut p,&c,size,"Fortsetzen");
            assert!(!p.live.talk.paused);
            assert_eq!(p.doc,original);
            let retry=pending(&mut p);
            retry.send((0,response(A))).unwrap();
            retry.send((1,response(A))).unwrap();
            draw(&mut p,&c,size,vec![]);
            assert_ne!(p.doc,original);
            assert_eq!(p.live.talk.undo.len(),1);
        }
    }
    #[test]
    fn monitor_interrupts_only_on_affected_revision() {
        for it in [false,true] {
            let (c,mut p) = scene();
            let size = vec2(1280.,720.);
            p.live.talk.italian = it;
            p.live.talk.submit("Innenwand".into());
            p.live.talk.submit("Materialien".into());
            let tx = pending(&mut p);
            tx.send((0,response(A))).unwrap();
            draw(&mut p,&c,size,vec![]);
            let epoch = p.revision.epoch();
            let index = p.doc.items.len()-1;
            p.tool(Tool::Draw(Kind::Line));
            p.place(Pt::new(1.,1.));
            p.place(Pt::new(2.,2.));
            assert_ne!(p.revision.epoch(),epoch);
            draw(&mut p,&c,size,vec![]);
            assert!(p.live.talk.job.as_ref().unwrap().answers[0].is_some());
            let mut d = p.doc.clone();
            d.items[index].height = 2.83;
            p.commit(d);
            let manual = p.doc.clone();
            draw(&mut p,&c,size,vec![]);
            assert!(p.live.talk.paused && p.live.talk.job.is_none());
            assert!(tx.send((1,response(A))).is_err());
            assert_eq!(p.live.talk.queue,["Innenwand","Materialien"]);
            assert_eq!(p.doc,manual);
            let log = p.live.talk.log.back().unwrap();
            assert!(log.contains(if it {"Altezza"} else {"Höhe"}) && log.contains("→ 2830 mm"),"{log}");
        }
    }

    #[test]
    fn conflicting_door_sizes_show_both_values() {
        for it in [false, true] {
            let (c,mut p) = scene();
            let original = p.doc.clone();
            p.live.talk.italian = it;
            p.live.talk.submit("Tür mittig".into());
            let tx = pending(&mut p);
            for (idx,mm) in [(1,850),(0,900)] {
                tx.send((idx,response(&A.replace('}',&format!(",\"tuer_mm\":{mm}}}"))))).unwrap();
            }
            draw(&mut p,&c,vec2(1280.,720.),vec![]);
            assert_eq!(p.doc,original);
            assert!(p.live.talk.paused && p.live.talk.queue.len()==1);
            let log = p.live.talk.log.back().unwrap();
            assert!(log.contains(if it {"Larghezza porta"} else {"Türbreite"}) && log.contains("900 mm / 850 mm"),"{log}");
        }
    }

    #[test]
    fn monitor_refreshes_same_wall_without_sending() {
        let (c,mut p)=scene();
        let size=vec2(1024.,620.);
        p.live.talk.submit("Innenwand".into());
        let tx=pending(&mut p);
        p.doc.items.last_mut().unwrap().height=2.8;
        let manual=p.doc.clone();
        for role in 0..2 {tx.send((role,response(A))).unwrap();}
        draw(&mut p,&c,size,vec![]);
        assert!(p.live.talk.paused);
        assert_eq!(p.live.talk.queue,["Innenwand"]);
        click(&mut p,&c,size,"Modellstand übernehmen");
        assert!(p.live.talk.paused && p.live.talk.job.is_none());
        assert_eq!(p.doc,manual);
        assert_eq!(p.live.target.as_ref().unwrap().base.wall_height,2800.);
        p.live.target.as_mut().unwrap().key.push_str("-ersetzt");
        assert!(p.refresh_held_wall().is_err());
        assert!(p.live.talk.paused);
        assert_eq!(p.live.talk.queue,["Innenwand"]);
    }
    #[test]
    fn monitor_recovers_after_failure() {
        for mode in 0..3 {
            let (c,mut p)=scene();
            let original=p.doc.clone();
            p.live.talk.submit("Erster Satz".into());
            p.live.talk.submit("KI Schritt zurück".into());
            let tx=pending(&mut p);
            match mode {
                0=> tx.send((0,Err("Kontingent".into()))).unwrap(),
                1=> {
                    tx.send((0,response(A))).unwrap();
                    tx.send((1,response(B))).unwrap();
                }
                _=> {
                    let bad=A.replace("true","true,\"tuer_mm\":4800");
                    for role in 0..2 {tx.send((role,response(&bad))).unwrap();}
                }
            }
            for _ in 0..3 {draw(&mut p,&c,vec2(1024.,620.),vec![]);}
            assert!(p.live.talk.paused);
            assert_eq!(p.live.talk.queue,["Erster Satz","KI Schritt zurück"]);
            assert!(p.live.talk.job.is_none());
            assert_eq!(p.doc,original);
            assert!(p.live.talk.undo.is_empty());
        }
    }
    #[test]
    fn gespraech_diktatfehler_haelt_folgen_und_spaete_antworten_an() {
        use super::super::Event as Audio;
        let size=vec2(1024.,720.);
        let (c,mut p)=scene();
        let initial=p.doc.clone();
        let (tx,events)=mpsc::channel();
        let stop=Arc::new(AtomicBool::new(false));
        p.live.mic=Some(Mic{stop:stop.clone(),events,gate:Duplex::default()});
        p.live.talk.submit("Innenwand".into());
        let reply=pending(&mut p);
        p.live.talk.submit("Achse spiegeln".into());
        tx.send(Audio::Hearing).unwrap();
        tx.send(Audio::Error("Maße widersprüchlich".into())).unwrap();
        tx.send(Audio::Text("9, 60 Meter".into())).unwrap();
        draw(&mut p,&c,size,vec![]);
        assert!(stop.load(Ordering::Acquire));
        assert!(p.live.talk.paused && p.live.talk.job.is_none());
        assert_eq!(p.live.talk.queue,["Innenwand","Achse spiegeln"]);
        assert!(reply.send((0,response(A))).is_err());
        assert_eq!(p.live.error,"Maße widersprüchlich");
        assert_eq!(p.doc,initial);
        click(&mut p,&c,size,"Fortsetzen");
        assert!(p.live.error.is_empty() && !p.live.listening());
    }

    #[test]
    fn gespraech_wartet_auf_transkript_und_stoppt_bei_pause() {
        use super::super::Event as Audio;
        let size=vec2(1280.,720.);
        let (c,mut p)=scene();
        let (tx,events)=mpsc::channel();
        let stop=Arc::new(AtomicBool::new(false));
        let gate=Duplex::default();
        let pause=gate.pause.clone();
        p.live.mic=Some(Mic{stop:stop.clone(),events,gate});
        assert!(!p.live.talk.auto_speak);
        click(&mut p,&c,size,"Antworten hören");
        assert!(p.live.talk.auto_speak);
        p.live.talk.submit("Innenwand".into());
        let reply=pending(&mut p);
        tx.send(Audio::Hearing).unwrap();
        reply.send((0,response(A))).unwrap();
        reply.send((1,response(A))).unwrap();
        draw(&mut p,&c,size,vec![]);
        assert!(p.live.talk.reply_due);
        assert!(!pause.load(Ordering::Acquire));
        tx.send(Audio::Text("Jetzt die Achse spiegeln".into())).unwrap();
        draw(&mut p,&c,size,vec![]);
        assert!(!pause.load(Ordering::Acquire));
        let next=pending(&mut p);
        next.send((1,response(B))).unwrap();
        draw(&mut p,&c,size,vec![]);
        assert!(!pause.load(Ordering::Acquire));
        next.send((0,response(B))).unwrap();
        draw(&mut p,&c,size,vec![]);
        assert!(pause.load(Ordering::Acquire));
        assert!(p.live.talk.voice.is_none());
        assert_eq!(p.live.talk.readback().as_deref(),Some("Umkehren"));
        // Nach der Anforderung kommt noch eine bereits begonnene Aufnahme.
        tx.send(Audio::Hearing).unwrap();
        tx.send(Audio::Quiet).unwrap();
        draw(&mut p,&c,size,vec![]);
        assert!(!pause.load(Ordering::Acquire));
        assert!(p.live.talk.voice.is_none());
        tx.send(Audio::Ready).unwrap();
        click(&mut p,&c,size,"Anhalten");
        assert!(stop.load(Ordering::Acquire));
        assert!(!p.live.talk.reply_due && !p.live.talk.auto_speak);
        assert!(tx.send(Audio::Quiet).is_err());
        click(&mut p,&c,size,"Fortsetzen");
        assert!(!p.live.listening());
    }

    #[test]
    fn dictation_parallel_and_late_reply() {
        for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
            let (c, mut p) = scene();
            let (audio, events) = mpsc::channel();
            let stop = Arc::new(AtomicBool::new(false));
            p.live.mic = Some(Mic {
                gate: Duplex::default(),
                stop: stop.clone(),
                events,
            });
            for s in ["Mach eine Innenwand daraus", "Dreh die Achse um"] {
                audio.send(super::super::Event::Hearing).unwrap();
                audio.send(super::super::Event::Text(s.into())).unwrap();
            }
            draw(&mut p, &c, size, vec![]);
            assert_eq!(p.live.talk.queue.len(), 2);
            let tx = pending(&mut p);
            p.place(Pt::new(54., 56.));
            let original = p.doc.clone();
            let anchor = p.anchor;
            tx.send((1, response(A))).unwrap();
            draw(&mut p, &c, size, vec![]);
            assert_eq!(p.doc, original);
            assert_eq!(p.live.talk.queue.len(), 1);
            tx.send((0, response(A))).unwrap();
            draw(&mut p, &c, size, vec![]);
            assert_ne!(p.doc, original);
            assert_eq!(p.doc.items.last(), original.items.last());
            assert_eq!(p.anchor, anchor);
            let after = p.doc.clone();
            let late = pending(&mut p);
            late.send((0, response(B))).unwrap();
            click(&mut p, &c, size, "Stopp");
            assert!(stop.load(Ordering::Acquire));
            assert!(!p.talking());
            assert!(late.send((1, response(B))).is_err());
            draw(&mut p, &c, size, vec![]);
            assert_eq!(after, p.doc);
            p.history(false);
            assert_eq!(original, p.doc);
        }
    }

    #[test]
    fn undo_cancels_waiting_turn_and_discards_queued_answer() {
        let (c, mut p) = scene();
        let original = p.doc.clone();
        p.finish_turn(job(&p, A)).unwrap();
        p.live.talk.submit("Spiegeln".into());
        let late = pending(&mut p);
        late.send((1, response(B))).unwrap();
        click(&mut p, &c, vec2(1280., 720.), "Rückgängig · Strg+Z");
        assert!(!p.talking());
        assert!(late.send((0, response(B))).is_err());
        assert_eq!(original, p.doc);
        assert!(p.live.talk.queue.is_empty());
    }
    #[test]
    fn voice_undo_waits_for_matching_answers() {
        for command in ["Mach den letzten KI-Schritt rückgängig!", "Annulla l’ultima modifica IA."] {
            let (c, mut p) = scene();
            let original = p.doc.clone();
            p.live.talk.submit("Innenwand".into());
            let tx = pending(&mut p);
            p.live.command(&c, command.into());
            tx.send((0, response(A))).unwrap();
            p.tick_talk(&c).unwrap();
            assert!(p.live.talk.job.is_some());
            assert_eq!(p.live.talk.queue.len(), 1);
            tx.send((1, response(A))).unwrap();
            p.tick_talk(&c).unwrap();
            assert_eq!(p.doc, original);
            assert!(p.live.talk.undo.is_empty() && p.live.talk.queue.is_empty());
            assert!(p.live.talk.log.back().unwrap().contains("zurückgenommen"));
        }
        assert!(!spoken_undo("Mach den letzten KI-Schritt rückgängig?"));
        assert!(!spoken_undo("Bitte nicht den letzten KI-Schritt zurück"));
    }

    #[test]
    fn deckenauftrag_beim_weiterzeichnen() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d, b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        p.load_project(d, b, "Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1., 1.5));
        p.place(Pt::new(5., 1.5));
        let id = p.live.target.as_ref().unwrap().base.wall;
        let mut item = p.doc.items.iter().find(|i|i.id==id).unwrap().clone();
        item.height=2.65;
        let next=crate::kern::apply(&p.doc,&[Op::Set{item}])?;
        p.try_commit_all(next,p.book.clone(),false)?;
        let original=p.doc.clone();
        p.connect_top(id)?;
        let manual=p.doc.clone();
        assert_eq!(manual.items.iter().find(|i|i.id==id).unwrap().height,3.);
        p.history(false);
        assert_eq!(p.doc,original);
        p.live.target=Some(Target::read(&p,id)?);
        p.live.talk.active=true;
        let check=job(&p,r#"{"antwort":"Verifico","innenwand":false,"spiegeln":false,"material":false,"anschluss":true}"#);
        p.finish_turn(check)?;
        assert_eq!(p.doc,original);
        assert!(p.live.talk.log.back().unwrap().contains("+350 mm"));
        p.undo_package()?;
        let conflicting=job(&p,r#"{"antwort":"Wand","innenwand":false,"spiegeln":false,"material":false,"bis_uk_decke":true,"hoehe_mm":2900,"tuer_mm":900}"#);
        assert!(p.finish_turn(conflicting).is_err());
        assert_eq!(p.doc,original);
        let extend=job(&p,r#"{"antwort":"Intradosso","innenwand":false,"spiegeln":false,"material":false,"bis_uk_decke":true}"#);
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(2.,2.));
        p.place(Pt::new(3.,3.));
        let upper=p.doc.clone();
        let anchor=p.anchor;
        p.finish_turn(extend)?;
        assert_eq!(p.book.plan(&p.doc,id),&manual);
        assert_eq!(p.doc,upper);
        assert_eq!(p.anchor,anchor);
        assert!(p.live.talk.log.back().unwrap().contains("2650 → 3000 mm"));
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,id),&original);
        assert_eq!(p.doc,upper);
        let window=job(&p,r#"{"antwort":"Finestra","innenwand":false,"spiegeln":false,"material":false,"fenster_neu":{"anzahl":1,"breite_mm":1200,"hoehe_mm":1250,"bruestung_mm":850,"lage":{"art":"mittig"}}}"#);
        p.finish_turn(window)?;
        let focus=p.live.target.as_ref().unwrap().opening.unwrap();
        let lower=p.book.plan(&p.doc,id).clone();
        let item=lower.items.iter().find(|i|i.id==focus).unwrap();
        assert_eq!(item.host,id);
        assert_eq!(item.kind,Kind::Window);
        assert_eq!(item.sill,0.85);
        assert_eq!(item.height,1.25);
        assert!(p.live.talk.log.back().unwrap().contains(&format!("Fenster #{focus} · Rahmen außen 1176.0 × 1226.0 mm")));
        assert!(!p.doc.items.iter().any(|i|i.id==focus));
        let detail=job(&p,r#"{"antwort":"Giunto","innenwand":false,"spiegeln":false,"material":false,"fensterdetail":{"fuge_mm":15,"rahmentiefe_mm":86,"glas_mm":48,"ueberstand_mm":63,"neigung_grad":6.5}}"#);
        p.finish_turn(detail)?;
        let stored=&p.book.windows[&focus];
        assert_eq!((stored.gap,stored.frame,stored.glass,stored.projection,stored.slope),(15.,86.,48.,63.,6.5));
        assert_eq!(p.doc,upper);
        assert_eq!(p.book.plan(&p.doc,id),&lower);
        let wall=lower.items.iter().find(|i|i.id==id).unwrap();
        let frame=crate::schichten::rahmen_an(wall,&p.book,item).unwrap();
        assert_eq!(frame.fuge,0.015);
        assert_eq!(frame.halb,0.043);
        assert!(p.live.talk.log.back().unwrap().contains("1170.0 × 1220.0 mm"));
        let (doc,book)=crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
        assert_eq!(&book.windows[&focus],stored);
        let mut meta=crate::ausgabe::Meta::default();
        meta.uid="fenster-hanghaus".into();
        let ifc=crate::ifc::write(&doc,&book,&meta)?;
        for property in ["'ModeledInstallationGap',$,IFCLENGTHMEASURE(0.015)","'FrameOuterWidth',$,IFCLENGTHMEASURE(1.17)","'SillProjection',$,IFCLENGTHMEASURE(0.063)","'SillSlopeDegrees',$,IFCREAL(6.5)","'GlazingThickness',$,IFCLENGTHMEASURE(0.048)"] {
            assert!(ifc.contains(property),"{property}");
        }
        let single=job(&p,r#"{"antwort":"Fuge","innenwand":false,"spiegeln":false,"material":false,"fensterdetail":{"fuge_mm":17}}"#);
        p.finish_turn(single)?;
        assert_eq!(p.book.windows[&focus].gap,17.);
        assert_eq!(p.book.windows[&focus].projection,63.);
        assert_eq!(p.book.windows[&focus].slope,6.5);
        p.undo_package()?;
        assert_eq!(p.book.windows,book.windows);
        p.undo_package()?;
        assert!(!p.book.windows.contains_key(&focus));
        let follow=job(&p,r#"{"antwort":"Höher","innenwand":false,"spiegeln":false,"material":false,"fenster_aendern":{"bruestung_mm":950}}"#);
        p.finish_turn(follow)?;
        assert_eq!(p.book.plan(&p.doc,id).items.iter().find(|i|i.id==focus).unwrap().sill,0.95);
        assert_eq!(p.doc,upper);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,id),&lower);
        p.undo_package()?;
        assert_eq!(p.live.target.as_ref().unwrap().selection(),id);
        assert_eq!(p.book.plan(&p.doc,id),&original);
        assert_eq!(p.doc,upper);
        let package=job(&p,r#"{"antwort":"Wandgruppe","innenwand":true,"spiegeln":false,"material":false,"kern_mm":250,"tuer_mm":900,"ziegel":true,"tragend":true,"bis_uk_decke":true}"#);
        p.finish_turn(package)?;
        let lower=p.book.plan(&p.doc,id);
        assert_eq!(lower.items.iter().find(|w|w.id==id).unwrap().height,3.);
        assert_eq!(p.book.walls[&id].core,250.);
        assert_eq!(p.book.feet[&id],crate::platte::boden::Foot::Tragabsicht);
        assert!(p.live.talk.log.back().unwrap().contains("1550 / 900 / 1550"));
        let (doc,book)=crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
        assert_eq!(book.plan(&doc,id),lower);
        let prior=lower.clone();
        let door=lower.items.iter().find(|i|i.host==id).unwrap().clone();
        p.bind_talk_target(door.id)?;
        let wider=job(&p,r#"{"antwort":"Breiter","innenwand":false,"spiegeln":false,"material":false,"tuer_aendern":{"breite_mm":1000}}"#);
        p.finish_turn(wider)?;
        let wide=p.book.plan(&p.doc,id).clone();
        let current=wide.items.iter().find(|i|i.id==door.id).unwrap();
        assert!((current.a.dist(current.b)-1.).abs()<1e-8);
        assert!(p.live.talk.log.back().unwrap().contains("1500 / 1000 / 1500"));
        let move_door=job(&p,r#"{"antwort":"Spostata","innenwand":false,"spiegeln":false,"material":false,"tuer_aendern":{"mitte_mm":1700,"hoehe_mm":2150,"band_wechseln":true}}"#);
        p.finish_turn(move_door)?;
        let moved=p.book.plan(&p.doc,id);
        let current=moved.items.iter().find(|i|i.id==door.id).unwrap();
        let wall=moved.items.iter().find(|i|i.id==id).unwrap();
        assert!((current.opening_center(wall)-1.7).abs()<1e-8);
        assert_eq!(current.height,2.15);
        assert_ne!(door.back_swing,current.back_swing);
        assert_eq!(p.doc,upper);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,id),&wide);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,id),&prior);
        let shorter=job(&p,r#"{"antwort":"Niedriger","innenwand":false,"spiegeln":false,"material":false,"hoehe_mm":2500}"#);
        p.finish_turn(shorter)?;
        let short=p.book.plan(&p.doc,id).clone();
        let taller=job(&p,r#"{"antwort":"Höher","innenwand":false,"spiegeln":false,"material":false,"hoehe_mm":3000,"tuer_aendern":{"hoehe_mm":2600,"seite_wechseln":true}}"#);
        p.finish_turn(taller)?;
        let tall=p.book.plan(&p.doc,id).items.iter().find(|i|i.id==door.id).unwrap();
        assert_ne!(door.back_swing,tall.back_swing);
        assert_eq!(tall.height,2.6);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,id),&short);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,id),&prior);
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc,id),&original);
        assert_eq!(p.doc,upper);
        Ok(())
    }

    #[test]
    fn deckenauftrag_ohne_platte_aendert_nichts() {
        let (_,mut p)=scene();
        let before=(p.doc.clone(),p.book.clone());
        let request=job(&p,r#"{"antwort":"Wandgruppe","innenwand":true,"spiegeln":false,"material":false,"kern_mm":250,"tuer_mm":900,"bis_uk_decke":true}"#);
        assert!(p.finish_turn(request).is_err());
        assert_eq!(p.doc,before.0);
        assert_eq!(p.book,before.1);
        assert!(p.live.talk.undo.is_empty());
    }

    #[test]
    fn anschluss_lokal_ohne_konto_und_ohne_modellaenderung() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d, b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        p.load_project(d, b, "Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1., 1.5));
        p.place(Pt::new(5., 1.5));
        let id = p.live.target.as_ref().unwrap().selection();
        let before = (p.doc.clone(), p.book.clone(), p.revision.epoch());
        let size = vec2(1280.,720.);
        click(&mut p, &c, size, "Anschluss prüfen");
        assert!(p.live.talk.inspection.is_some());
        p.live.talk.active = true;
        for (it, line) in [(false,"Prüfe den Wandanschluss!"), (true,"Verifica i raccordi della parete.")] {
            p.live.talk.italian = it;
            p.live.talk.submit(line.into());
            p.tick_talk(&c)?;
            assert!(p.live.talk.job.is_none() && p.live.talk.queue.is_empty());
            assert!(p.live.talk.history.is_empty() && p.live.talk.undo.is_empty());
            assert!(p.live.talk.readback().unwrap().contains(if it {"Parete"} else {"Wand"}));
            let (wall, report) = p.live.talk.inspection.as_ref().unwrap();
            assert_eq!(*wall,id);
            assert!(report.lines.iter().any(|s| s.contains("Wandkopf · unter Platte")));
        }
        assert_eq!((p.doc.clone(), p.book.clone(), p.revision.epoch()), before);
        let mut doc = p.doc.clone();
        doc.items.iter_mut().find(|i| i.id == id).unwrap().height -= 0.02;
        p.try_commit_all(doc, p.book.clone(), false)?;
        draw(&mut p, &c, size, vec![]);
        assert!(p.live.talk.inspection.is_none());
        Ok(())
    }

    #[test]
    fn services_light_in_series_while_drawing() -> R<()> {
        for it in [false,true] {
            let c=Context::default();
            let mut p=Plan::new(&c);
            p.service_sample(&c)?;
            let eg=p.doc.clone();
            p.live.talk.italian=it;
            if it {
                assert!(p.live.spoken_command(&c,"Devia le linee e sposta la lampada.".into()));
            } else {
                p.live.talk.submit("Leitung umlegen.".into());
                p.live.talk.submit("Leitung 143 umlegen.".into());
            }
            p.tick_talk(&c)?;
            assert!(p.switch_floor(2));
            p.tool(Tool::Draw(Kind::Line));
            p.place(Pt::new(1.,2.));
            let start=Instant::now();
            while p.live.talk.routes.len()<2 {
                p.tick_talk(&c)?;
                assert!(start.elapsed().as_secs()<40);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            if it {p.tick_talk(&c)?;}
            else {click(&mut p,&c,vec2(1280.,720.),"Leuchte #31 versetzen");}
            assert!(p.live.talk.route.is_some());
            p.place(Pt::new(2.,3.));
            let upper=p.doc.clone();
            let anchor=p.anchor;
            while p.live.talk.route.is_some(){
                p.tick_talk(&c)?;
                assert!(start.elapsed().as_secs()<45);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let r=&p.live.talk.inspection.as_ref().unwrap().1;
            assert_eq!((r.header_hits.count,r.network.count),(0,0));
            assert_eq!(p.live.talk.routes.len(),3);
            let reply=p.live.talk.readback().unwrap();
            println!("{reply}");
            assert!(reply.contains("#31") && reply.contains("W-09"));
            assert_eq!(p.doc,upper);
            assert_eq!(p.anchor,anchor);
            assert_ne!(p.book.plan(&p.doc,208),&eg);
            p.live.talk.submit(if it {"Annulla deviazione 30"}else{"Umleitung 30 zurück"}.into());
            p.tick_talk(&c)?;
            assert_eq!(p.book.plan(&p.doc,208),&eg);
            let r=&p.live.talk.inspection.as_ref().unwrap().1;
            assert_eq!((r.header_hits.count,r.network.count),(1,0));
            assert_eq!(p.live.talk.routes.len(),2);
            p.undo_package()?;
            assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.header_hits.count,2);
            p.undo_package()?;
            assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,1);
            assert_eq!(p.doc,upper);
            assert_eq!(p.anchor,anchor);
        }
        Ok(())
    }

    #[test]
    fn services_automatic_route_and_undo_across_floors() -> R<()> {
        for it in [false,true] {
            let c = Context::default();
            let mut p = Plan::new(&c);
            p.service_sample(&c)?;
            let id=p.live.target.as_ref().unwrap().selection();
            let lower=p.doc.clone();
            let original=p.book.network.clone();
            p.live.talk.italian=it;
            if it {
                p.live.talk.submit("Devia la linea.".into());
                p.tick_talk(&c)?;
            } else {
                click(&mut p,&c,vec2(1440.,900.),"Leitung umlegen");
            }
            assert!(p.switch_floor(2));
            p.tool(Tool::Draw(Kind::Line));
            p.place(Pt::new(1.,2.));
            p.place(Pt::new(2.,3.));
            let upper=p.doc.clone();
            let anchor=p.anchor;
            let start=Instant::now();
            while p.live.talk.route.is_some() {
                p.tick_talk(&c)?;
                assert!(start.elapsed().as_secs()<30);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(p.live.talk.queue.is_empty() && !p.network.open);
            assert_ne!(original,p.book.network);
            assert_eq!(p.live.talk.routes.len(),1);
            let route=p.live.talk.routes.last().unwrap();
            assert!((route.before-1.2).abs()<0.001 && (route.after-5.84).abs()<0.01);
            assert!(p.live.talk.readback().unwrap().contains("5.84"));
            assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,0);
            assert_eq!(p.book.plan(&p.doc,id),&lower);
            assert_eq!(p.doc,upper);
            assert_eq!(p.anchor,anchor);
            let saved=crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
            assert_eq!(saved.1.network,p.book.network);
            p.place(Pt::new(3.,4.));
            let newer=p.doc.clone();
            if it {p.live.talk.submit("Annulla la deviazione".into());}
            else {p.live.talk.submit("Letzten KI Schritt zurück".into());}
            p.tick_talk(&c)?;
            assert_eq!(p.doc,newer);
            assert_eq!(p.book.plan(&p.doc,id),&lower);
            assert!(p.live.talk.routes.is_empty());
            assert!(p.live.talk.readback().unwrap().contains(if it {"Interferenze 1"} else {"Kollisionen 1"}));
            assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,1);
        }
        Ok(())
    }

    #[test]
    fn services_abort_and_change_while_routing() -> R<()> {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.service_sample(&c)?;
        let before=p.book.network.clone();
        p.live.talk.submit("Leitung umlegen".into());
        p.live.talk.submit("Leitungen prüfen".into());
        p.tick_talk(&c)?;
        assert!(p.live.talk.route.is_some());
        p.live.talk.hold();
        assert!(p.live.talk.route.is_none());
        assert_eq!(p.live.talk.queue,["Leitung umlegen","Leitungen prüfen"]);
        p.tick_talk(&c)?;
        assert_eq!(p.book.network,before);
        p.live.talk.resume();
        p.tick_talk(&c)?;
        crate::netze::sample_link(&mut p.book,1,6.,1.);
        let changed=p.book.network.clone();
        let start=Instant::now();
        loop {
            if let Err(e)=p.tick_talk(&c) {
                assert!(e.contains("Leitungsnetz geändert"),"{e}");
                p.live.talk.fail(e);
                break;
            }
            assert!(start.elapsed().as_secs()<30 && p.live.talk.route.is_some());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(p.book.network,changed);
        assert!(p.live.talk.paused && p.live.talk.routes.is_empty());
        assert_eq!(p.live.talk.queue.len(),2);
        Ok(())
    }

    #[test]
    fn services_demo_opens_route_without_account() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        p.service_sample(&c)?;
        assert!(p.live.talk.local && p.live.talk.account.is_none() && !p.live.listening());
        let net = &p.live.talk.undo.last().unwrap().report.as_ref().unwrap().network;
        assert_eq!(net.count,1);
        let id = net.hits[0].link;
        for size in [vec2(1440.,900.),vec2(1280.,720.)] {
            for _ in 0..4 { draw(&mut p,&c,size,vec![]); }
            let out = draw(&mut p,&c,size,vec![]);
            let y = out.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text()=="CAD · lokal" => Some(t.pos.y),
                _ => None,
            }).unwrap();
            assert!(y > size.y-330., "Bericht verdeckt die Zeichenfläche bei {size:?}, y={y}");
        }
        click(&mut p,&c,vec2(1280.,720.),&format!("Trasse #{id} prüfen"));
        assert!(p.network.open && !p.network.pending());
        Ok(())
    }

    #[test]
    fn services_numbered_commands() -> R<()> {
        use trasse::Command::*;
        assert_eq!(trasse::command("versetze die leuchte am sturz",false)?,Some(Light(None)));
        assert_eq!(trasse::command("sposta la lampada e le linee elettriche",true)?,Some(Coordinate));
        for line in ["leuchte nicht versetzen", "leitungsnummer 30", "sposta la lampada e non deviare le linee",
            "devi ad eline esposta la lampada", "leitungen umlegen und leuchte nicht versetzen"] {
            assert_eq!(trasse::command(line,false)?,None);
        }
        assert_eq!(trasse::command("lege die leitung nummer 140 um",false)?,Some(Move(Some(140))));
        assert_eq!(trasse::command("leg die leitung nr. 140 um",false)?,Some(Move(Some(140))));
        assert_eq!(trasse::command("leitung 143, umlegen",false)?,Some(Move(Some(143))));
        assert!(trasse::command("sposta la linea. cento più a ganta",true).is_err());
        assert!(trasse::command("leitung 143,5 umlegen",false).is_err());
        assert_eq!(trasse::command("verifica percorso #143",true)?,Some(Preview(Some(143))));
        assert_eq!(trasse::command("annulla la deviazione numero 140",true)?,Some(Restore(Some(140))));
        for s in ["leitung 0 umlegen", "leitung #3 und #4 umlegen", "devia la linea 99999999999", "umleitung -1 zurück"] {
            assert!(trasse::command(s,false).is_err());
        }
        assert_eq!(trasse::command("wand 140 zurück",false)?,None);
        Ok(())
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "Lokales Whisper Small und eSpeak NG, keine Kontonutzung"]
    fn spoken_numbered_routes() -> R<()> {
        let stop = AtomicBool::new(false);
        for it in [false,true] {
            let c=Context::default();
            let mut p=Plan::new(&c);
            p.service_case(&c,true)?;
            p.live.talk.italian=it;
            p.inspect_bound_wall()?;
            let hits=&p.live.talk.inspection.as_ref().unwrap().1.network.hits;
            let (a,b)=(hits[0].link,hits[1].link);
            let mut session=crate::sprache::Session::start(it,true)?;
            let mut sentences=if it {
                vec![format!("Devia la linea numero {b}."),format!("Sposta la linea {a}."),
                    format!("Annulla la deviazione numero {b}.")]
            } else {
                vec![format!("Leitung {b} umlegen."),format!("Lege die Leitung Nummer {a} um."),
                    format!("Umleitung {b} zurück.")]
            };
            assert!(p.switch_floor(2));
            p.tool(Tool::Draw(Kind::Line));
            p.place(Pt::new(1.,2.));
            p.place(Pt::new(2.,3.));
            let upper=p.doc.clone();
            let anchor=p.anchor;
            for index in 0..3 {
                let mut retry=false;
                loop {
                    let start=Instant::now();
                    let line=session.hear(voice::sample(it,&sentences[index]),&stop)?;
                    println!("{} → {line} · {:?}",sentences[index],start.elapsed());
                    let before=p.book.network.clone();
                    if !p.live.spoken_command(&c,line.into()) {
                        assert_eq!(before,p.book.network);
                        assert!(p.live.talk.job.is_none() && p.live.talk.route.is_none());
                        assert!(p.live.talk.queue.is_empty() && !p.live.talk.paused);
                        assert!(it && index==1 && !retry);
                        let reply=p.live.talk.readback().unwrap();
                        assert!(reply.starts_with("Numero non chiaro"));
                        println!("Rückfrage · {reply} · {} Bytes",voice::sample(it,&reply).len());
                        sentences[index]=format!("Devia la linea numero {a}.");
                        retry=true;
                        continue;
                    }
                    p.tick_talk(&c)?;
                    while p.live.talk.route.is_some() {
                        p.tick_talk(&c)?;
                        assert!(start.elapsed().as_secs()<90);
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    assert!(p.live.talk.queue.is_empty() && p.live.talk.job.is_none());
                    assert_eq!(p.live.talk.routes.iter().map(|r|r.link).collect::<Vec<_>>(),
                        [vec![b],vec![b,a],vec![a]][index]);
                    assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,[1,0,1][index]);
                    assert_eq!(p.doc,upper);
                    assert_eq!(p.anchor,anchor);
                    break;
                }
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "ChatGPT-Kontingent für zwei parallele Aufträge am synthetischen Hanghaus"]
    fn live_astra_lintel() -> R<()> {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.service_sample(&c)?;
        let id=p.live.target.as_ref().unwrap().base.wall;
        let door=p.doc.items.iter().find(|o|o.host==id && o.kind==Kind::Door).unwrap().id;
        p.live.talk=Talk {active:true, parallel:true,
            account:Some(crate::konto::astra::test_account(&p.konto)?),..Default::default()};
        p.bind_talk_target(door)?;
        p.live.talk.submit("Ändere über der fixierten Tür den Sturzbereich auf 24 cm Höhe. Links und rechts möchte ich jeweils 18 cm Auflager. Lass die Tür selbst unverändert.".into());
        p.tick_talk(&c)?;
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1.,2.));
        p.place(Pt::new(2.,3.));
        let upper=p.doc.clone();
        let start=Instant::now();
        while p.live.talk.job.is_some() || !p.live.talk.queue.is_empty() {
            p.tick_talk(&c)?;
            if start.elapsed().as_secs()>180 {return Err("Zeitlimit".into());}
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        println!("{:?}",p.live.talk.log);
        assert_eq!(p.book.walls[&id].lintel_for(door),Some([240,180]));
        assert!(p.live.talk.log.iter().any(|s|s.contains("Planung + Kontrolle") && s.contains("Sturzbereiche · 2 Kollisionen")));
        assert_eq!(upper,p.doc);
        p.undo_package()?;
        assert_eq!(p.book.walls[&id].lintel_for(door),Some([200,150]));
        assert_eq!(upper,p.doc);
        Ok(())
    }

    #[test]
    fn lintel_two_doors_independent_overrides_and_undo() -> R<()> {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.service_sample(&c)?;
        let id=p.live.target.as_ref().unwrap().base.wall;
        let mut d=p.doc.clone();
        let mut extra=d.items.iter().find(|o|o.host==id && o.kind==Kind::Door).unwrap().clone();
        let first=extra.id;
        let second=d.items.iter().map(|o|o.id).max().unwrap()+1;
        extra.id=second;
        extra.a=Pt::new(1.3,1.5);
        extra.b=Pt::new(2.1,1.5);
        extra.height=2.;
        d.items.push(extra);
        p.try_commit_all(d,p.book.clone(),false)?;
        let bodies=|p:&Plan| {
            let doc=p.book.plan(&p.doc,id);
            let wall=&crate::schichten::modell(doc,&p.book)[&id];
            let net=wall.mengen(id).iter().filter(|r| r.material=="Mauerwerk" || r.material.starts_with("Sturzbereich"))
                .map(|r|r.volume).sum::<f64>();
            assert!((net-(12.-0.9*2.1-0.8*2.)*0.25).abs()<1e-7);
            wall.teile.iter().filter_map(|s|s.tuer.map(|door|(door,((s.oben-s.unten)*1000.).round() as u16)))
                .collect::<std::collections::BTreeMap<_,_>>()
        };
        assert_eq!(bodies(&p),[(first,200),(second,200)].into());
        p.set_lintel(second,Some([240,180]))?;
        assert_eq!(bodies(&p),[(first,200),(second,240)].into());
        let before=p.book.clone();
        assert!(p.set_lintel(first,Some([200,300])).is_err());
        assert_eq!(p.book,before);
        p.bind_talk_target(id)?;
        p.live.talk.submit("Sturz 250 mm Auflager 200 mm".into());
        assert!(p.tick_talk(&c).is_err());
        p.live.talk.queue.clear();
        assert_eq!(p.book,before);
        let wire=r#"{"antwort":"Sturz","innenwand":false,"spiegeln":false,"material":false,"sturz":{"hoehe_mm":280,"auflager_mm":160}}"#;
        assert!(p.finish_turn(job(&p,wire)).is_err());
        p.bind_talk_target(second)?;
        p.finish_turn(job(&p,wire))?;
        assert_eq!(bodies(&p),[(first,200),(second,280)].into());
        p.undo_package()?;
        p.bind_talk_target(id)?;
        assert!(p.switch_floor(2));
        let upper=p.doc.clone();
        p.live.talk.submit(format!("Architrave porta #{first} 260 mm appoggio 180 mm"));
        p.tick_talk(&c)?;
        assert_eq!(bodies(&p),[(first,260),(second,240)].into());
        let (_,saved)=crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
        assert_eq!(saved.walls[&id],p.book.walls[&id]);
        p.undo_package()?;
        assert_eq!(bodies(&p),[(first,200),(second,240)].into());
        assert_eq!(upper,p.doc);
        assert!(p.switch_floor(1));
        p.set_lintel(second,None)?;
        assert_eq!(bodies(&p),[(first,200)].into());
        Ok(())
    }

    #[test]
    fn lintel_manual_and_agent_match_and_detect_overhead_line() -> R<()> {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.service_sample(&c)?;
        let id=p.live.target.as_ref().unwrap().base.wall;
        p.inspect_bound_wall()?;
        let r=&p.live.talk.inspection.as_ref().unwrap().1;
        assert_eq!((r.network.count,r.header_hits.count),(1,2));
        assert!(r.collision_status(false).contains("Sturzbereiche · 2 Kollisionen"));
        let header=r.header_hits.hits.iter().find(|h|(h.z-2.2).abs()<1e-6).unwrap().link;
        let other=r.header_hits.hits.iter().find(|h|h.link!=header).unwrap().link;
        assert_eq!((header,other),(143,30));
        let below=r.network.hits[0].link;
        assert_ne!(header,below);
        assert!(p.live.talk.readback().unwrap().contains(&header.to_string()));
        let original=p.book.network.clone();
        p.live.talk.submit(format!("Leitung {header} umlegen"));
        p.tick_talk(&c)?;
        let start=Instant::now();
        while p.live.talk.route.is_some() {
            p.tick_talk(&c)?;
            assert!(start.elapsed().as_secs()<30);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let r=&p.live.talk.inspection.as_ref().unwrap().1;
        assert_eq!((r.network.count,r.header_hits.count),(1,1));
        assert_eq!(r.header_hits.hits[0].link,other);
        assert_eq!(r.network.hits[0].link,below);
        p.undo_route(Some(header))?;
        assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.header_hits.count,2);
        let network_data=|net:&crate::netze::Network| {
            let mut value=serde_json::to_value(net).unwrap();
            value.as_object_mut().unwrap().remove("counter");
            value
        };
        assert_eq!(network_data(&p.book.network),network_data(&original));
        p.live.talk.submit("Sturz 250 mm Auflager 200 mm".into());
        p.tick_talk(&c)?;
        let agent=crate::schichten::modell(&p.doc,&p.book)[&id].mengen(id);
        p.undo_package()?;
        let door=p.doc.items.iter().find(|o|o.host==id && o.kind==Kind::Door).unwrap().id;
        p.set_lintel(door,Some([250,200]))?;
        let manual=crate::schichten::modell(&p.doc,&p.book)[&id].mengen(id);
        let rows=|m:&[crate::schichten::Menge]| m.iter().map(|r|(r.material,r.volume)).collect::<Vec<_>>();
        assert_eq!(rows(&agent),rows(&manual));
        assert!(p.set_lintel(door,Some([1000,200])).is_err());
        assert_eq!(p.book.walls[&id].lintel_for(door),Some([250,200]));
        p.set_lintel(door,None)?;
        assert!(crate::schichten::modell(&p.doc,&p.book)[&id].teile.iter().all(|t|t.lage!=crate::schichten::Lage::Sturz));
        Ok(())
    }

    #[test]
    fn lintel_follows_door_section_and_undo() -> R<()> {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.service_sample(&c)?;
        let id=p.live.target.as_ref().unwrap().base.wall;
        let verify=|p:&Plan,length:f64,height:f64| {
            use crate::schichten::{modell,Lage};
            let doc=p.book.plan(&p.doc,id);
            let model=modell(doc,&p.book);
            let wall=&model[&id];
            let pieces=wall.teile.iter().filter(|s|s.lage==Lage::Sturz).collect::<Vec<_>>();
            assert_eq!(pieces.len(),1);
            let s=pieces[0];
            assert!((s.volumen()-length*height*0.25).abs()<1e-8);
            assert!((s.unten-2.1).abs()<1e-8);
            let rows=wall.mengen(id);
            let core=rows.iter().filter(|r|r.material=="Mauerwerk" || r.material.starts_with("Sturzbereich"))
                .map(|r|r.volume).sum::<f64>();
            let door=doc.items.iter().find(|i|i.host==id && i.kind==Kind::Door).unwrap();
            assert!((core-(12.-door.a.dist(door.b)*2.1)*0.25).abs()<1e-7);
            for (x,expected) in [(3.,true),(3.+length*0.5-0.01,true),(3.+length*0.5+0.01,false)] {
                let cut=crate::schnitt::berechne(doc,Pt::new(x,0.),Pt::new(x,3.));
                let (bild,_)=crate::schnittbild::canvas(doc,&p.book,&cut,None);
                assert_eq!(bild.marks.iter().any(|m| matches!(m,crate::papier::Mark::Poly(_,0xc68945,_,_))),expected,"x={x}");
            }
        };
        verify(&p,1.2,0.2);
        assert!(p.live.talk.readback().unwrap().contains("Sturzbereich"));
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1.,2.));
        p.place(Pt::new(2.,3.));
        let upper=p.doc.clone();
        p.live.talk.submit("Architrave 240 mm appoggio 180 mm".into());
        p.tick_talk(&c)?;
        verify(&p,1.26,0.24);
        let original=p.book.clone();
        let saved=crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
        let door=p.book.plan(&p.doc,id).items.iter().find(|o|o.host==id && o.kind==Kind::Door).unwrap().id;
        assert_eq!(saved.1.walls[&id].lintel_for(door),Some([240,180]));
        for bad in ["Sturz 1100 mm Auflager 180 mm","Sturz 200 mm Auflager 1600 mm"] {
            p.live.talk.submit(bad.into());
            assert!(p.tick_talk(&c).is_err());
            assert_eq!(p.book,original);
            p.live.talk.queue.clear();
        }
        let cmd=r#"{"antwort":"Tür","innenwand":false,"spiegeln":false,"material":false,"tuer_aendern":{"breite_mm":1000}}"#;
        p.finish_turn(job(&p,cmd))?;
        verify(&p,1.36,0.24);
        p.undo_package()?;
        verify(&p,1.26,0.24);
        p.undo_package()?;
        verify(&p,1.2,0.2);
        assert_eq!(p.doc,upper);
        Ok(())
    }

    #[test]
    fn services_voice_retry_preserves_queue() -> R<()> {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.service_case(&c,true)?;
        p.live.talk.auto_speak=true;
        let original=p.book.network.clone();
        let unclear="Leitung 140 und 143 umlegen";
        assert!(!p.live.spoken_command(&c,unclear.into()));
        assert!(p.live.talk.reply_due && !p.live.talk.paused);
        assert!(p.live.talk.readback().unwrap().starts_with("Nummer unklar"));
        assert!(p.live.talk.queue.is_empty());
        p.live.talk.submit("Leitungen prüfen".into());
        assert!(p.live.spoken_command(&c,unclear.into()));
        assert_eq!(p.live.talk.queue,["Leitungen prüfen",unclear]);
        p.tick_talk(&c)?;
        assert!(p.tick_talk(&c).is_err());
        assert_eq!(p.live.talk.queue,[unclear]);
        assert_eq!(p.book.network,original);
        Ok(())
    }

    #[test]
    fn services_selective_route_queue_and_restore() -> R<()> {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.service_case(&c,true)?;
        p.inspect_bound_wall()?;
        let original=p.book.network.clone();
        let report=&p.live.talk.inspection.as_ref().unwrap().1;
        assert_eq!(report.network.count,2);
        let a=report.network.hits[0].link;
        let b=report.network.hits[1].link;
        assert!(report.network_voice(true).contains(&format!("{a}, {b}")));
        assert!(p.start_route(&c,None).is_err());
        assert!(p.start_route(&c,Some(99999)).is_err());
        assert_eq!(original,p.book.network);
        p.live.talk.submit(format!("Devia la linea numero {b}."));
        p.live.talk.submit(format!("Leitung #{a} umlegen"));
        p.tick_talk(&c)?;
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(1.,2.));
        p.place(Pt::new(2.,3.));
        let upper=p.doc.clone();
        let anchor=p.anchor;
        let start=Instant::now();
        while !p.live.talk.queue.is_empty() {
            p.tick_talk(&c)?;
            assert!(start.elapsed().as_secs()<30);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(p.live.talk.routes.iter().map(|r|r.link).collect::<Vec<_>>(),[b,a]);
        assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,0);
        let both=p.book.network.clone();
        assert!(p.undo_route(Some(99999)).is_err());
        assert_eq!(both,p.book.network);
        p.live.talk.submit(format!("Umleitung #{b} zurück"));
        p.tick_talk(&c)?;
        assert_eq!(p.live.talk.routes.len(),1);
        assert_eq!(p.live.talk.routes[0].link,a);
        let report=&p.live.talk.inspection.as_ref().unwrap().1;
        assert_eq!(report.network.count,1);
        assert_eq!(report.network.hits[0].link,b);
        assert!(p.start_route(&c,Some(a)).is_err());
        p.live.talk.submit(format!("Annulla percorso #{a}"));
        p.tick_talk(&c)?;
        assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,2);
        assert_eq!(p.doc,upper);
        assert_eq!(p.anchor,anchor);
        assert!(p.live.talk.routes.is_empty() && p.live.talk.job.is_none());
        Ok(())
    }

    #[test]
    fn multiple_services_require_route_selection() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d,mut b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        crate::netze::sample_link(&mut b,1,2.8,1.);
        crate::netze::sample_link(&mut b,1,3.2,1.15);
        p.load_project(d,b,"Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1.,1.5));
        p.place(Pt::new(5.,1.5));
        p.live.talk.active = true;
        p.finish_turn(job(&p,r#"{"antwort":"Tür","innenwand":false,"spiegeln":false,"material":false,"tuer_mm":900}"#))?;
        let original = p.book.network.clone();
        p.live.talk.submit("Suche eine Umleitung".into());
        draw(&mut p,&c,vec2(1280.,720.),vec![]);
        assert!(p.live.talk.paused && p.live.talk.job.is_none() && !p.network.open);
        assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,2);
        assert!(p.live.talk.log.back().unwrap().contains("Trasse im Bericht wählen"));
        assert_eq!(original,p.book.network);
        Ok(())
    }

    #[test]
    fn services_follow_door_across_floors() -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d,mut b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        let link = crate::netze::sample_link(&mut b,1,3.,1.15);
        crate::netze::sample_link(&mut b,1,3.,2.2);
        crate::netze::sample_link(&mut b,2,3.,1.15);
        p.load_project(d,b,"Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1.,1.5));
        p.place(Pt::new(5.,1.5));
        let id = p.live.target.as_ref().unwrap().selection();
        let original = p.doc.clone();
        let network = p.book.network.clone();
        p.live.talk.use_local();
        p.live.talk.submit("Tragende Innenwand mit 25 cm Ziegel; Tür mittig 90 cm".into());
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(2.,2.));
        p.place(Pt::new(3.,3.));
        let upper = p.doc.clone();
        p.tick_talk(&c)?;
        let report = p.live.talk.undo.last().unwrap().report.as_ref().unwrap();
        assert_eq!(report.network.count,1,"{:?}",report.network);
        assert!(report.network.checked>=3);
        assert_eq!(report.network.hits[0].link,link);
        assert!(report.network.hits[0].label(false).contains("A +2000 mm · z +1150 mm"));
        assert!(p.live.talk.readback().unwrap().contains("Kollisionen 1"));
        assert!(p.book.history.last().unwrap().changes.iter().any(|v|v.contains(&format!("Elektro #{link}"))));
        let saved=crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
        assert_eq!(saved.1.network,network);
        p.live.talk.submit("Leitungen prüfen".into());
        p.tick_talk(&c)?;
        assert!(p.live.talk.inspection.as_ref().unwrap().1.summary(id,true).contains("Interferenze 1"));
        click(&mut p,&c,vec2(1440.,900.),&format!("Trasse #{link} prüfen"));
        assert!(p.network.open && !p.network.pending());
        assert!(p.opening_route(id,link).is_err());
        p.network = Default::default();
        p.live.talk.italian = true;
        p.live.talk.submit("Cerca un percorso alternativo.".into());
        p.tick_talk(&c)?;
        assert!(p.network.open && !p.network.pending());
        p.network = Default::default();
        assert_eq!(p.book.network,network);
        p.undo_package()?;
        assert_eq!(p.doc,upper);
        assert_eq!(p.book.plan(&p.doc,id),&original);
        assert_eq!(p.book.network,network);
        assert!(p.opening_route(id,link).is_err());
        Ok(())
    }

    #[test]
    fn local_hanghaus() -> R<()> {
        for (it, line) in [
            (false, "Mach daraus eine tragende Innenwand mit 25 Zentimetern Ziegel. Setze mittig eine 90er-Tür ein. Prüfe den Anschluss an die Decke und arbeite die Details aus. Ich mache inzwischen im Obergeschoss weiter."),
            (true, "Parete interna portante in laterizio da 25 cm e porta centrale da 90 cm; verifica i raccordi della parete"),
        ] {
            let c = Context::default();
            let mut p = Plan::new(&c);
            let (d, b) = crate::gelaende::erdarbeit::hanghaus::project()?;
            p.load_project(d, b, "Wohnhaus am Hang");
            assert!(p.switch_floor(1));
            p.tool(Tool::Draw(Kind::Wall));
            p.live.open = true;
            click(&mut p, &c, vec2(1280.,720.), "Lokal direkt");
            assert!(p.live.talk.local && p.live.talk.account.is_none());
            p.live.talk.italian = it;
            p.live.talk.submit(line.into());
            p.tick_talk(&c)?;
            assert_eq!(p.live.talk.queue.len(), 1);
            p.place(Pt::new(1., 1.5));
            p.place(Pt::new(5., 1.5));
            let id = p.live.target.as_ref().unwrap().selection();
            let original = p.doc.clone();
            assert!(p.switch_floor(2));
            p.tool(Tool::Draw(Kind::Line));
            p.place(Pt::new(2.,2.));
            p.place(Pt::new(3.,3.));
            let upper = p.doc.clone();
            let anchor = p.anchor;
            p.tick_talk(&c)?;
            assert!(p.live.talk.queue.is_empty() && p.live.talk.job.is_none());
            assert_eq!(p.doc, upper);
            assert_eq!(p.anchor, anchor);
            assert_eq!(p.book.walls[&id].total(), 280.);
            assert_eq!(p.book.feet[&id], crate::platte::boden::Foot::Tragabsicht);
            let door = p.book.plan(&p.doc,id).items.iter().find(|i| i.host == id && i.kind == Kind::Door).unwrap();
            assert!((door.a.dist(door.b)-0.9).abs() < 1e-8);
            assert!(((door.a + door.b)*0.5).dist(Pt::new(3.,1.5)) < 1e-8);
            assert!(!p.book.history.last().unwrap().ai);
            let log = p.live.talk.log.back().unwrap();
            assert!(log.contains("4.000/4.000") && !log.contains("Tokens"), "{log}");
            assert!(p.live.talk.readback().is_some());
            p.undo_package()?;
            assert_eq!(p.book.plan(&p.doc,id), &original);
            assert_eq!(p.doc, upper);
        }
        Ok(())
    }

    #[test]
    fn local_recovery() {
        let (c,mut p) = scene();
        let size = vec2(1280.,720.);
        let original = p.doc.clone();
        p.live.talk.submit("Nein, das soll eine Innenwand sein".into());
        p.live.talk.submit("Und Bezugslinie soll gespiegelt sein".into());
        pending(&mut p).send((0,Err("Kontingent".into()))).unwrap();
        draw(&mut p,&c,size,vec![]);
        click(&mut p,&c,size,"Lokal weiterarbeiten");
        assert!(p.live.talk.local && p.live.talk.paused);
        assert_eq!(p.live.talk.queue.len(),2);
        assert_eq!(p.doc,original);
        click(&mut p,&c,size,"Fortsetzen");
        for _ in 0..3 { draw(&mut p,&c,size,vec![]); }
        assert!(p.live.talk.queue.is_empty() && p.live.talk.job.is_none());
        assert_eq!(p.live.talk.undo.len(),2);
        let doc = p.doc.clone();
        p.live.talk.submit("Tür mittig 90 cm; nicht spiegeln".into());
        draw(&mut p,&c,size,vec![]);
        assert!(p.live.talk.paused && p.live.talk.queue.len()==1);
        assert_eq!(p.doc,doc);
        for bad in ["Tür mittig 90 cm; Tür mittig 80 cm", "Tragend und Tragabsicht aufheben", "Putz -15 mm", "Putz 65536 cm"] {
            assert!(direkt::parse(bad,false).is_err());
        }
        for it in [true,false] { assert!(direkt::parse(&direkt::examples(it).join("; "),it).is_ok()); }
    }

    #[test]
    fn buero_hanghaus_aufbau_beim_zeichnen() -> R<()> {
        for it in [true,false] {
            let c=Context::default();
            let mut p=Box::new(Plan::new(&c));
            let (d,mut b)=crate::gelaende::erdarbeit::hanghaus::project()?;
            b.types.sample_stack();
            p.load_project(d,b,"Wohnhaus am Hang");
            assert!(p.switch_floor(1));
            p.tool(Tool::Draw(Kind::Wall));
            p.live.open=true;
            p.place(Pt::new(1.,1.5));
            p.place(Pt::new(5.,1.5));
            let id=p.live.target.as_ref().unwrap().selection();
            p.live.talk.active=true;
            let old=p.doc.clone();
            assert!(p.switch_floor(2));
            p.place(Pt::new(2.,2.));
            p.place(Pt::new(5.,2.));
            let upper=(p.doc.clone(),p.sel,p.anchor);
            assert_eq!(p.live.target.as_ref().unwrap().selection(),id);
            let (tx,rx)=mpsc::sync_channel(2);
            let line=if it{"Copia la stratigrafia Ziegel 25."}else{"Kopiere den Aufbau Ziegel 25."};
            p.live.talk.queue.push_back(Auftrag::live(line.into(),"aufbau".into(),tx));
            p.tick_talk(&c)?;
            let (_,reply)=rx.try_recv().unwrap();
            assert!(reply.0.contains("Ziegel 25"),"{}",reply.0);
            assert_eq!(p.book.walls[&id].core,250.);
            assert_eq!(p.book.walls[&id].total(),280.);
            assert_eq!(upper,(p.doc.clone(),p.sel,p.anchor));
            assert!(!p.book.history.last().unwrap().ai);
            assert_eq!(p.live.talk.undo.len(),1);
            let copied=p.book.plan(&p.doc,id).clone();
            p.finish_turn(job(&p,r#"{"antwort":"Tür und Anschluss","innenwand":false,"spiegeln":false,"material":false,"tuer_mm":900,"tragend":true,"anschluss":true}"#))?;
            let door=p.book.plan(&p.doc,id).items.iter().find(|i|i.host==id && i.kind==Kind::Door).unwrap();
            assert!((door.a.dist(door.b)-0.9).abs()<1e-8);
            assert!(((door.a+door.b)*0.5).dist(Pt::new(3.,1.5))<1e-8);
            assert_eq!(p.book.walls[&id].core,250.);
            let note=p.book.history.last().unwrap().changes.join(" ");
            assert!(note.contains("Tragend vorgesehen")&&note.contains("Sturz")&&note.contains("Decke"),"{note}");
            assert!(p.book.walls[&id].interior.is_some());
            p.live.talk.italian=it;
            let (tx,rx)=mpsc::sync_channel(1);
            let q=if it{"Quanto materiale serve per questa parete?"}else{"Welche Mengen hat diese Wand?"};
            p.live.talk.queue.push_back(Auftrag::live(q.into(),"mengen".into(),tx));
            p.tick_talk(&c)?;
            let (_,reply)=rx.try_recv().unwrap();
            println!("{}",reply.0);
            for term in if it{["Laterizio","Intonaco","architrave"]}else{["Ziegel","Putz beidseitig","Sturzbereich"]}{
                assert!(reply.0.contains(term),"{}",reply.0);
            }
            assert!(reply.0.contains("0,06 m³"));
            assert_eq!(p.live.talk.undo.len(),2);
            assert_eq!(upper,(p.doc.clone(),p.sel,p.anchor));
            p.undo_wall_step(id)?;
            assert_eq!(p.book.plan(&p.doc,id),&copied);
            assert_eq!(p.book.walls[&id].core,250.);
            p.undo_wall_step(id)?;
            assert_eq!(p.book.plan(&p.doc,id),&old);
            assert!(p.book.walls.get(&id).is_none_or(|s|s.interior.is_none()));
            assert_eq!(upper,(p.doc.clone(),p.sel,p.anchor));
        }
        Ok(())
    }

    #[test]
    fn wall_undo_across_floors() -> R<()> {
        for italian in [false, true] {
            let c = Context::default();
            let mut p = Plan::new(&c);
            let (d, b) = crate::gelaende::erdarbeit::hanghaus::project()?;
            p.load_project(d, b, "Wohnhaus am Hang");
            assert!(p.switch_floor(1));
            p.tool(Tool::Draw(Kind::Wall));
            p.live.open = true;
            p.place(Pt::new(1., 1.5));
            p.place(Pt::new(5., 1.5));
            p.live.talk.active = true;
            let first = p.live.target.as_ref().unwrap().selection();
            let original = p.doc.clone();
            p.finish_turn(job(&p, r#"{"antwort":"Wandgruppe","innenwand":true,"spiegeln":false,"material":false,"kern_mm":250,"tuer_mm":900,"ziegel":true,"tragend":true,"anschluss":true}"#))?;
            let size = vec2(1280.,720.);
            if italian {
                p.live.talk.submit("Passa alla prossima parete.".into());
                p.tick_talk(&c)?;
            } else {
                click(&mut p, &c, size, "Nächste Wand");
            }
            assert!(p.talking() && p.live.target.is_none() && p.live.talk.history.is_empty());
            assert!(p.switch_floor(2));
            p.tool(Tool::Draw(Kind::Wall));
            p.place(Pt::new(1., 2.));
            p.place(Pt::new(5., 2.));
            let second = p.live.target.as_ref().unwrap().selection();
            assert_ne!(first, second);
            let before = p.doc.clone();
            p.finish_turn(job(&p, A))?;
            let upper = p.doc.clone();
            let anchor = p.anchor;
            assert_ne!(upper, before);
            p.live.talk.submit("Nächste Wand!".into());
            p.tick_talk(&c)?;
            assert!(p.live.target.is_none());
            p.sel = Some(second);
            click(&mut p, &c, size, &format!("Wand #{second} binden"));
            assert_eq!(p.live.target.as_ref().unwrap().selection(), second);
            assert_eq!(p.live.talk.undo.len(), 2);
            if italian {
                p.live.talk.submit(format!("Annulla l’ultima modifica IA alla parete {first}."));
                p.tick_talk(&c)?;
            } else {
                click(&mut p, &c, size, "Andere Wände");
                click(&mut p, &c, size, &format!("Wand #{first} · Letzten KI-Schritt zurück"));
            }
            assert_eq!(p.live.talk.undo.len(), 1);
            assert_eq!(p.live.target.as_ref().unwrap().selection(), second);
            assert_eq!(p.book.plan(&p.doc, first), &original);
            assert!(!p.book.feet.contains_key(&first));
            assert_eq!(p.doc, upper);
            assert_eq!(p.anchor, anchor);
            assert!(p.undo_wall_step(first).is_err());
            assert_eq!(p.doc, upper);
            p.live.talk.submit(format!("Mach den letzten KI-Schritt an Wand #{second} rückgängig!"));
            p.tick_talk(&c)?;
            assert_eq!(p.doc, before);
            assert!(p.live.talk.undo.is_empty());
        }
        assert_eq!(wall_undo("Letzter KI-Schritt an Wand 23 zurück"), Some(23));
        for s in ["Letzter KI-Schritt an Wand 23 zurück?", "Nicht letzter KI-Schritt an Wand 23 zurück",
                  "Annulla l’ultima modifica IA alla parete 0", "Letzter KI-Schritt an Wand 1 und 2 zurück"] {
            assert_eq!(wall_undo(s), None);
        }
        Ok(())
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "Zwei synthetische Sprachaufträge über das ChatGPT-Kontingent und lokale Stimmen"]
    fn live_spoken_door() -> R<()> {
        for it in [false,true] {
            let c = Context::default();
            let mut p = Plan::new(&c);
            let (d,b) = crate::gelaende::erdarbeit::hanghaus::project()?;
            p.load_project(d,b,"Wohnhaus am Hang");
            assert!(p.switch_floor(1));
            p.tool(Tool::Draw(Kind::Wall));
            p.live.open = true;
            p.place(Pt::new(1.,1.5));
            p.place(Pt::new(5.,1.5));
            let original = p.doc.clone();
            let id = p.live.target.as_ref().unwrap().selection();
            let line = voice::spoken_door(it)?;
            p.live.talk.active = true;
            p.live.talk.italian = it;
            p.live.talk.account = Some(crate::konto::astra::test_account(&p.konto)?);
            p.live.command(&c,line);
            p.tick_talk(&c)?;
            assert!(p.live.talk.job.is_some());
            assert!(p.switch_floor(2));
            p.tool(Tool::Draw(Kind::Line));
            p.place(Pt::new(2.,2.));
            p.place(Pt::new(3.,3.));
            let upper = p.doc.clone();
            let start = Instant::now();
            while p.live.talk.job.is_some() {
                p.tick_talk(&c)?;
                if start.elapsed().as_secs()>180 {return Err("Zeitlimit".into());}
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            println!("{:?}",p.live.talk.log);
            let doors = p.book.plan(&p.doc,id).items.iter().filter(|i|i.host==id && i.kind==Kind::Door).collect::<Vec<_>>();
            assert_eq!(doors.len(),1);
            let door = doors[0];
            assert!((door.a.dist(door.b)-0.9).abs()<1e-8);
            assert!(((door.a+door.b)*0.5).dist(Pt::new(3.,1.5))<1e-8);
            let answer = p.live.talk.readback().ok_or("Keine Antwort")?;
            assert!(answer.contains(if it {"900 millimetri"} else {"900 Millimeter"}),"{answer}");
            println!("Antwort WAV · {} Bytes",voice::sample(it,&answer).len());
            p.undo_package()?;
            assert_eq!(p.book.plan(&p.doc,id),&original);
            assert_eq!(p.doc,upper);
        }
        Ok(())
    }

    #[test]
    fn hill_wall_and_door_across_floors() -> R<()> {
        hill_flow(false,false)
    }
    #[test]
    #[ignore = "Echte KI-Planung und Gegenprüfung am synthetischen Hanghaus"]
    fn live_hill() -> R<()> {
        hill_flow(true,false)
    }
    #[test]
    #[ignore = "KI-Planung und Gegenprüfung mit lokaler Folgeaufgabe im synthetischen Netz"]
    fn live_hill_with_route() -> R<()> {
        hill_flow(true,true)
    }
    fn hill_flow(live: bool, route:bool) -> R<()> {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d, mut b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        if route { crate::netze::sample_link(&mut b,1,3.,1.15); }
        p.load_project(d, b, "Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1., 1.5));
        p.place(Pt::new(5., 1.5));
        let id = p.live.target.as_ref().ok_or("Bindung fehlt")?.base.wall;
        let old = p.doc.clone();
        let site = p.book.site.clone();
        p.live.talk.active = true;
        let j = job(
            &p,
            r#"{"antwort":"Wandgruppe","innenwand":true,"spiegeln":false,"material":false,"kern_mm":250,"tuer_mm":900,"ziegel":true,"tragend":true,"anschluss":true}"#,
        );
        if live {
            p.live.talk.parallel = true;
            p.live.talk.account = Some(crate::konto::astra::test_account(&p.konto)?);
            p.live.talk.submit("Mach daraus eine tragende Innenwand mit 25 Zentimetern Ziegel. Setze mittig eine 90er-Tür ein. Prüfe den Anschluss an die Decke und arbeite die Details aus. Ich mache inzwischen im Obergeschoss weiter.".into());
            if route {p.live.talk.submit("Leitung umlegen".into());}
            p.tick_talk(&c)?;
        }
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(2., 2.));
        p.place(Pt::new(3., 3.));
        let manual = p.doc.clone();
        let anchor = p.anchor;
        if live {
            let start = Instant::now();
            while p.live.talk.job.is_some() || p.live.talk.route.is_some() || !p.live.talk.queue.is_empty() {
                p.tick_talk(&c)?;
                if start.elapsed().as_secs() > 180 {
                    return Err("Zeitlimit".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            println!("{:?}", p.live.talk.log);
        } else {
            p.finish_turn(j)?;
        }
        assert_eq!(p.book.index(), 2);
        assert_eq!(p.doc, manual);
        assert_eq!(anchor, p.anchor);
        let lower = p.book.plan(&p.doc, id);
        let added = lower
            .items
            .iter()
            .find(|i| i.host == id && i.kind == Kind::Door)
            .ok_or("Tür fehlt")?;
        assert!((added.a.dist(added.b) - 0.9).abs() < 1e-8);
        assert!(((added.a + added.b) * 0.5).dist(Pt::new(3., 1.5)) < 1e-8);
        assert_eq!(p.book.walls[&id].total(), 280.);
        assert_eq!(p.book.feet.get(&id),Some(&crate::platte::boden::Foot::Tragabsicht));
        let txt = p.live.talk.log.iter().find(|line|line.contains("Tokens")).unwrap();
        if route {
            assert!(txt.contains("Planung + Kontrolle") && txt.contains("1 Kollision"),"{txt}");
            assert_eq!(p.live.talk.routes.len(),1);
            assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,0);
        }
        assert!(
            txt.contains("Tragend vorgesehen") && txt.contains("Decke") && txt.contains("Sturz")
        );
        assert!(txt.contains("10.110 m²") && txt.contains("2.5275 m³"), "{txt}");
        assert!(txt.contains("1550 / 900 / 1550") && txt.contains("4.000/4.000"), "{txt}");
        let (d, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes())?;
        assert_eq!(b.plan(&d, id), lower);
        assert_eq!(b.feet,p.book.feet);
        assert_eq!(b.history, p.book.history);
        if !live {
            let size = vec2(1280., 720.);
            // Die bereits im Hanghaus vorhandene Leitung 30 berührt den Sturz.
            // Der Bericht muss ohne Klick offen sein und den Konflikt melden.
            let report=p.live.talk.undo.last().unwrap().report.as_ref().unwrap();
            assert_eq!(report.header_hits.hits[0].link,30);
            let title=format!("Letzter KI-Schritt · Wand #{id} · Haustechnik prüfen");
            let mut warned=false;
            let mut shown = false;
            for _ in 0..24 {
                let frame = draw(&mut p, &c, size, vec![]);
                warned |= frame.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text()==title));
                shown |= frame.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text().contains("Wandansicht von A nach B")));
            }
            assert!(warned && shown);
        }
        p.place(Pt::new(4., 4.));
        let newer = p.doc.clone();
        assert_ne!(manual, newer);
        if route {
            p.undo_package()?;
            assert_eq!(p.live.talk.inspection.as_ref().unwrap().1.network.count,1);
            assert_eq!(p.doc,newer);
        }
        p.undo_package()?;
        assert_eq!(p.book.plan(&p.doc, id), &old);
        assert!(!p.book.feet.contains_key(&id));
        assert_eq!(p.doc, newer);
        assert_eq!(p.book.site, site);
        Ok(())
    }
    #[test]
    fn wandfuss_tragabsicht_im_og_korrigieren() -> R<()> {
        use crate::platte::boden::Foot;
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d, b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        p.load_project(d, b, "Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1., 1.5));
        p.place(Pt::new(5., 1.5));
        let id = p.live.target.as_ref().unwrap().base.wall;
        p.live.talk.active = true;
        let make = r#"{"antwort":"Wand","innenwand":true,"spiegeln":false,"material":false,"kern_mm":250,"tuer_mm":900,"ziegel":true,"tragend":true,"anschluss":true}"#;
        let clear = r#"{"antwort":"Rettifica","innenwand":false,"spiegeln":false,"material":false,"tragabsicht_aufheben":true}"#;
        let screed = r#"{"antwort":"Estrich","innenwand":false,"spiegeln":false,"material":false,"auf_estrich":true}"#;
        assert!(p.finish_turn(job(&p,clear)).is_err());
        let request = job(&p,make);
        assert!(p.switch_floor(2));
        p.tool(Tool::Draw(Kind::Line));
        p.place(Pt::new(2.,2.));
        p.place(Pt::new(3.,3.));
        let manual = p.doc.clone();
        p.finish_turn(request)?;
        let export = |p:&Plan| {
            let mut meta = crate::ausgabe::Meta::default();
            meta.uid = "wandfuss-hanghaus".into();
            crate::ifc::write(&p.doc,&p.book,&meta)
        };
        let flag = "'BearingDesignIntent',$,IFCIDENTIFIER('PlannedUnverified')";
        assert!(export(&p)?.contains(flag));
        let spoken = p.live.talk.readback().unwrap();
        assert!(spoken.contains("250 Millimeter") && spoken.contains("900 Millimeter") && spoken.contains("ungeprüft"), "{spoken}");
        p.live.talk.italian = true;
        assert!(p.live.talk.readback().unwrap().contains("portante"));
        p.live.talk.italian = false;
        assert!(p.live.talk.log.back().unwrap().contains("0.8680 von 0.8680"));
        let original = p.book.clone();
        let lower = p.book.plan(&p.doc,id).clone();
        assert!(p.finish_turn(job(&p,screed)).is_err());
        let both = clear.replace(r#""tragabsicht_aufheben""#, r#""tragend":true,"tragabsicht_aufheben""#);
        assert!(p.finish_turn(job(&p,&both)).is_err());
        assert_eq!(p.book,original);
        p.finish_turn(job(&p,clear))?;
        assert_eq!(p.book.feet[&id],Foot::Rohdecke);
        assert!(!export(&p)?.contains(flag));
        assert!(p.live.talk.readback().unwrap().contains("Tragabsicht aufgehoben"));
        p.finish_turn(job(&p,screed))?;
        assert!(export(&p)?.contains("'WallBaseSurface',$,IFCIDENTIFIER('Screed')"));
        assert!(p.live.talk.log.back().unwrap().contains("15 mm unter OK FFB"));
        let (doc,book) = crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
        assert_eq!(book.feet[&id],Foot::Estrich);
        assert_eq!(book.plan(&doc,id),&lower);
        p.undo_package()?;
        assert_eq!(p.book.feet[&id],Foot::Rohdecke);
        p.undo_package()?;
        assert_eq!(p.book,original);
        assert!(p.live.talk.readback().is_none());
        assert_eq!(p.doc,manual);
        assert_eq!(p.book.index(),2);
        Ok(())
    }
    #[test]
    fn wandfuss_konflikt_und_gezieltes_undo() -> R<()> {
        use crate::platte::boden::Foot;
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d, b) = crate::gelaende::erdarbeit::hanghaus::project()?;
        p.load_project(d, b, "Wohnhaus am Hang");
        assert!(p.switch_floor(1));
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open = true;
        p.place(Pt::new(1., 1.5));
        p.place(Pt::new(5., 1.5));
        let id = p.live.target.as_ref().ok_or("Bindung fehlt")?.base.wall;
        p.live.talk.active = true;
        let line = r#"{"antwort":"Estrich","innenwand":false,"spiegeln":false,"material":false,"auf_estrich":true}"#;
        p.finish_turn(job(&p,line))?;
        assert_eq!(p.book.feet[&id],Foot::Estrich);
        let mut conflict = job(&p,A);
        conflict.answers[0].as_mut().unwrap().action.tragend = true;
        assert!(p.finish_turn(conflict).is_err());
        assert_eq!(p.book.feet[&id],Foot::Estrich);
        p.undo_package()?;
        assert!(!p.book.feet.contains_key(&id));
        let stale = job(&p,line);
        p.set_foot(id,Some(Foot::Tragabsicht))?;
        assert!(p.finish_turn(stale).is_err());
        assert_eq!(p.book.feet[&id],Foot::Tragabsicht);
        Ok(())
    }
    #[test]
    fn fensterauftrag_anschlussserie() -> R<()> {
        let (_,mut p)=scene();
        let before=(p.doc.clone(),p.book.clone());
        let command=r#"{"antwort":"Anschlüsse","innenwand":false,"spiegeln":false,"material":false,"fenster_neu":{"anzahl":3,"breite_mm":800,"hoehe_mm":1100,"bruestung_mm":800,"lage":{"art":"gleiche_abstaende"}},"fensterdetail":{"fuge_mm":16,"einrueckung_mm":50,"ueberstand_mm":60}}"#;
        for bad in [command.replace("16","55"),command.replace("50","600")] {
            assert!(p.finish_turn(job(&p,&bad)).is_err());
            assert_eq!(p.doc,before.0);
            assert_eq!(p.book,before.1);
        }
        p.finish_turn(job(&p,command))?;
        let wall=p.live.target.as_ref().unwrap().base.wall;
        let ids=p.doc.items.iter().filter(|i|i.host==wall).map(|i|i.id).collect::<Vec<_>>();
        assert_eq!(ids.len(),3);
        assert!(ids.iter().all(|id|p.book.windows[id].gap==16.));
        let change=r#"{"antwort":"Fuge","innenwand":false,"spiegeln":false,"material":false,"fensterdetail":{"fuge_mm":17}}"#;
        assert!(p.finish_turn(job(&p,change)).is_err());
        p.bind_talk_target(ids[1])?;
        p.finish_turn(job(&p,change))?;
        assert_eq!(p.book.windows[&ids[1]].gap,17.);
        assert_eq!(p.book.windows[&ids[0]].gap,16.);
        p.book.windows.get_mut(&ids[1]).unwrap().projection=72.;
        assert!(p.undo_package().is_err());
        assert_eq!(p.book.windows[&ids[1]].projection,72.);
        p.book.windows.get_mut(&ids[1]).unwrap().projection=60.;
        p.undo_package()?;
        p.undo_package()?;
        assert_eq!(p.book.windows,before.1.windows);
        assert_eq!(p.doc,before.0);
        let plain=command.split_once(r#","fensterdetail""#).unwrap().0.to_owned()+"}";
        p.finish_turn(job(&p,&plain))?;
        for id in ids {
            let item=p.doc.items.iter().find(|i|i.id==id).unwrap();
            let host=p.doc.items.iter().find(|i|i.id==wall).unwrap();
            assert_eq!(crate::schichten::rahmen_an(host,&p.book,item).unwrap().fuge,0.012);
        }
        p.undo_package()?;
        assert_eq!(p.doc,before.0);
        Ok(())
    }
    #[test]
    fn fensterauftrag_reihe_und_kollision() -> R<()> {
        let (_,mut p)=scene();
        let original=p.doc.clone();
        let wall=p.live.target.as_ref().unwrap().base.wall;
        let series=r#"{"antwort":"Reihe","innenwand":false,"spiegeln":false,"material":false,"fenster_neu":{"anzahl":3,"breite_mm":800,"hoehe_mm":1100,"bruestung_mm":800,"lage":{"art":"gleiche_abstaende"}}}"#;
        let axes=series.replace(r#""art":"gleiche_abstaende""#,r#""art":"achsen","erste_mitte_mm":600,"raster_mm":1200"#);
        for bad in [series.replace("800","1500"),series.replace("1100","4000"),axes.replace("1200","1501"),axes.replace("1200","500"),series.replace(r#""anzahl":3"#,r#""anzahl":0"#)] {
            assert!(p.finish_turn(job(&p,&bad)).is_err(),"{bad}");
            assert_eq!(p.doc,original);
            assert!(p.live.talk.undo.is_empty());
        }
        let flush=axes.replace("1200","1500");
        p.finish_turn(job(&p,&flush))?;
        assert!(p.live.talk.log.back().unwrap().contains("200 / 800 / 700 / 800 / 700 / 800 / 0 mm"));
        p.undo_package()?;
        assert_eq!(p.doc,original);
        p.finish_turn(job(&p,series))?;
        assert!(p.live.talk.log.back().unwrap().contains("400 / 800 / 400 / 800 / 400 / 800 / 400"));
        assert_eq!(p.live.target.as_ref().unwrap().selection(),wall);
        let (doc,_)=crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
        assert_eq!(doc,p.doc);
        p.undo_package()?;
        assert_eq!(p.doc,original);
        p.finish_turn(job(&p,&axes))?;
        assert!(p.live.talk.log.back().unwrap().contains("200 / 800 / 400 / 800 / 400 / 800 / 600"));
        p.undo_package()?;
        let door=r#"{"antwort":"Tür","innenwand":false,"spiegeln":false,"material":false,"tuer_mm":900}"#;
        p.finish_turn(job(&p,door))?;
        let before=(p.doc.clone(),p.book.clone());
        assert!(p.finish_turn(job(&p,series)).is_err());
        assert_eq!(before,(p.doc.clone(),p.book.clone()));
        p.undo_package()?;
        assert_eq!(p.doc,original);
        Ok(())
    }
    #[test]
    fn fensterauftrag_gemischte_wand() -> R<()> {
        let (_,mut p)=scene();
        let wall=p.live.target.as_ref().unwrap().base.wall;
        let mut ids=Vec::new();
        // Entgegen der Maßkettenrichtung anlegen, um die Zuordnung zu prüfen.
        for (x,kind) in [(53.,Kind::Window),(51.,Kind::Door)] {
            let item=crate::kern::opening(&p.doc,wall,Pt::new(x,50.),kind,0.9)?;
            let doc=crate::kern::apply(&p.doc,&[Op::Add{item}])?;
            p.try_commit_all(doc,p.book.clone(),false)?;
            ids.push(p.doc.items.last().unwrap().id);
        }
        let initial=p.doc.clone();
        let book=p.book.clone();
        let cmd=r#"{"antwort":"Finestra","innenwand":false,"spiegeln":false,"material":false,"fenster_aendern":{"breite_mm":1200,"hoehe_mm":1250,"bruestung_mm":850}}"#;
        p.bind_talk_target(ids[1])?;
        assert!(p.finish_turn(job(&p,cmd)).is_err());
        p.bind_talk_target(ids[0])?;
        let stale=job(&p,cmd);
        let mut detail=p.live.target.as_ref().unwrap().spec.clone();
        detail.gap+=1.;
        p.book.windows.insert(ids[0],detail);
        assert!(p.finish_turn(stale).is_err());
        assert_eq!(initial,p.doc);
        p.book=book.clone();
        for invalid in [cmd.replace("850","2400"),cmd.replace("1200","150"),cmd.replace("1200","3800"),cmd.replace("fenster_aendern","tuer_aendern")] {
            assert!(p.finish_turn(job(&p,&invalid)).is_err());
            assert_eq!(p.doc,initial);
            assert_eq!(p.book,book);
        }
        p.finish_turn(job(&p,cmd))?;
        let t=p.live.target.as_ref().unwrap();
        assert_eq!(oeffnung::context(t,Kind::Window).unwrap()["bruestung_mm"],850.);
        assert!(oeffnung::context(t,Kind::Door).is_none());
        let report=&p.live.talk.undo.last().unwrap().report.as_ref().unwrap().lines;
        assert!(report[1].contains("Öffnungen 3.390 m²"),"{report:?}");
        let h=initial.items.iter().find(|i|i.id==wall).unwrap().height;
        assert!(report[1].contains(&format!("netto {:.3} m²",4.*h-3.39)));
        assert!(report[2].contains("550 / 900 / 950 / 1200 / 400"));
        assert!(report[3].starts_with(&format!("Tür #{}",ids[1])));
        assert!(report[4].starts_with(&format!("Fenster #{} · Brüstung 850 mm · 1200 × 1250",ids[0])));
        let (doc,_)=crate::detail::decode(crate::detail::encode(&p.doc,&p.book).as_bytes())?;
        assert_eq!(doc,p.doc);
        p.undo_package()?;
        assert_eq!(p.doc,initial);
        p.bind_talk_target(ids[1])?;
        let door=r#"{"antwort":"Tür","innenwand":false,"spiegeln":false,"material":false,"tuer_aendern":{"breite_mm":1000}}"#;
        p.finish_turn(job(&p,door))?;
        assert_eq!(p.doc.items.iter().find(|i|i.id==ids[0]),initial.items.iter().find(|i|i.id==ids[0]));
        p.undo_package()?;
        assert_eq!(p.doc,initial);
        Ok(())
    }
    #[test]
    fn tuerkorrektur_auswahl_bei_zwei_tueren() -> R<()> {
        let (_,mut p)=scene();
        let wall=p.live.target.as_ref().unwrap().base.wall;
        let mut ids=Vec::new();
        for x in [51.,53.] {
            let item=crate::kern::opening(&p.doc,wall,Pt::new(x,50.),Kind::Door,0.9)?;
            let doc=crate::kern::apply(&p.doc,&[Op::Add{item}])?;
            p.try_commit_all(doc,p.book.clone(),false)?;
            ids.push(p.doc.items.last().unwrap().id);
        }
        let initial=p.doc.clone();
        let cmd=r#"{"antwort":"Breiter","innenwand":false,"spiegeln":false,"material":false,"tuer_aendern":{"breite_mm":1000}}"#;
        p.bind_live(wall);
        assert!(oeffnung::context(p.live.target.as_ref().unwrap(),Kind::Door).is_none());
        assert!(p.finish_turn(job(&p,cmd)).is_err());
        p.bind_talk_target(ids[0])?;
        let stale=job(&p,cmd);
        p.live.talk.queue.push_back("Warte".into());
        assert!(p.bind_talk_target(ids[1]).is_err());
        p.live.talk.queue.clear();
        p.bind_talk_target(ids[1])?;
        assert!(p.finish_turn(stale).is_err());
        assert_eq!(initial,p.doc);
        let bound=p.live.target.as_ref().unwrap();
        assert_eq!(oeffnung::context(bound,Kind::Door).unwrap()["mitte_mm"],3000.);
        p.sel=Some(ids[0]);
        p.finish_turn(job(&p,cmd))?;
        let width=|doc:&Doc,id| {
            let i=doc.items.iter().find(|i|i.id==id).unwrap();
            i.a.dist(i.b)
        };
        assert_eq!(width(&p.doc,ids[0]),width(&initial,ids[0]));
        assert_eq!(width(&p.doc,ids[1]),1.);
        assert_eq!(p.live.target.as_ref().unwrap().opening,Some(ids[1]));
        let wide=p.doc.clone();
        assert!(p.finish_turn(job(&p,&cmd.replace(r#""breite_mm":1000"#,r#""mitte_mm":1200"#))).is_err());
        assert_eq!(p.doc,wide);
        p.finish_turn(job(&p,&cmd.replace("1000","1100")))?;
        p.bind_talk_target(ids[0])?;
        assert!(p.live.talk.history.is_empty());
        p.undo_package()?;
        assert_eq!(p.doc,wide);
        assert_eq!(p.live.target.as_ref().unwrap().opening,Some(ids[0]));
        p.undo_package()?;
        assert_eq!(p.doc,initial);
        assert_eq!(p.live.target.as_ref().unwrap().opening,Some(ids[0]));
        Ok(())
    }
    #[test]
    fn laibung_fenster_schraeg() -> R<()> {
        let c=Context::default();
        let mut p=Plan::new(&c);
        p.tool(Tool::Draw(Kind::Wall));
        p.live.open=true;
        p.place(Pt::new(54.,53.));
        p.place(Pt::new(50.,50.));
        p.live.talk.active=true;
        let id=p.live.target.as_ref().unwrap().base.wall;
        let item=crate::kern::opening(&p.doc,id,Pt::new(52.,51.5),Kind::Window,1.2)?;
        let doc=crate::kern::apply(&p.doc,&[Op::Add{item}])?;
        p.try_commit_all(doc,p.book.clone(),false)?;
        p.bind_live(id);
        let old=p.doc.clone();
        let line=r#"{"antwort":"Finestra","innenwand":false,"spiegeln":false,"material":false,"fenster_aendern":{"lage":{"art":"ab_start","abstand_mm":350}}}"#;
        p.finish_turn(job(&p,line))?;
        let check=|p:&Plan| {
            let item=p.doc.items.last().unwrap();
            let start=Pt::new(53.72,52.79);
            assert!(item.a.dist(start).min(item.b.dist(start)) < 1e-8);
        };
        check(&p);
        let line=r#"{"antwort":"Finestra","innenwand":false,"spiegeln":false,"material":false,"fenster_aendern":{"breite_mm":1500,"lage":{"art":"start_halten"}}}"#;
        p.finish_turn(job(&p,line))?;
        check(&p);
        p.undo_package()?;
        p.undo_package()?;
        assert_eq!(p.doc,old);
        Ok(())
    }

    #[test]
    fn laibung_bezug_und_versatz() -> R<()> {
        let (_,mut p)=scene();
        let initial=p.doc.clone();
        let cmd=|fields:&str| format!(r#"{{"antwort":"Porta","innenwand":false,"spiegeln":false,"material":false,{fields}}}"#);
        for fields in [
            r#""tuer_lage":{"art":"mittig"}"#,
            r#""tuer_mm":900,"tuer_lage":{"art":"ende_halten"}"#,
            r#""tuer_mm":900,"tuer_lage":{"art":"ab_ende","abstand_mm":3500}"#,
        ] {
            assert!(p.finish_turn(job(&p,&cmd(fields))).is_err());
            assert_eq!(p.doc,initial);
        }
        let create=cmd(r#""tuer_mm":900,"tuer_lage":{"art":"ab_ende","abstand_mm":250}"#);
        p.finish_turn(job(&p,&create))?;
        let read=|p:&Plan| oeffnung::context(p.live.target.as_ref().unwrap(), Kind::Door).unwrap();
        assert_eq!(read(&p)["ab_ende_mm"],250.);
        assert_eq!(read(&p)["ab_start_mm"],2850.);
        let first=p.doc.clone();
        let wider=cmd(r#""tuer_aendern":{"breite_mm":1100,"lage":{"art":"ende_halten"},"band_wechseln":true}"#);
        p.finish_turn(job(&p,&wider))?;
        assert_eq!(read(&p)["ab_ende_mm"],250.);
        assert_eq!(read(&p)["ab_start_mm"],2650.);
        let wide=p.doc.clone();
        for fields in [
            r#""tuer_aendern":{"mitte_mm":1500,"lage":{"art":"mittig"}}"#,
            r#""tuer_aendern":{"lage":{"art":"versatz","delta_mm":251}}"#,
        ] {
            assert!(p.finish_turn(job(&p,&cmd(fields))).is_err());
            assert_eq!(p.doc,wide);
        }
        let shift=cmd(r#""tuer_aendern":{"lage":{"art":"versatz","delta_mm":-150}}"#);
        p.finish_turn(job(&p,&shift))?;
        assert_eq!(read(&p)["ab_ende_mm"],400.);
        assert_eq!(read(&p)["band_am_wandstart"],false);
        for expected in [wide,first,initial] {
            p.undo_package()?;
            assert_eq!(p.doc,expected);
        }
        Ok(())
    }

    #[test]
    fn tuerkorrektur_ist_atomar() -> R<()> {
        let (_,mut p)=scene();
        let cmd=r#"{"antwort":"Tür","innenwand":false,"spiegeln":false,"material":false,"tuer_aendern":{"breite_mm":1000}}"#;
        assert!(p.finish_turn(job(&p,cmd)).is_err());
        let mut j=job(&p,A);
        j.answers[0].as_mut().unwrap().action.tuer_mm=Some(900);
        p.finish_turn(j)?;
        let before=(p.doc.clone(),p.book.clone());
        for invalid in [cmd.replace("1000","4000"), cmd.replace(r#""breite_mm":1000"#,r#""mitte_mm":1"#), cmd.replace(r#""breite_mm":1000"#,""), cmd.replace(r#""tuer_aendern""#,r#""tuer_mm":900,"tuer_aendern""#)] {
            assert!(p.finish_turn(job(&p,&invalid)).is_err());
            assert_eq!(p.doc,before.0);
            assert_eq!(p.book,before.1);
        }
        Ok(())
    }
    #[test]
    fn reject_oversized_door_and_modified_group() {
        let (_, mut p) = scene();
        let old = p.doc.clone();
        let mut j = job(&p, A);
        j.answers[0].as_mut().unwrap().action.tuer_mm = Some(4800);
        assert!(p.finish_turn(j).is_err());
        assert_eq!(old, p.doc);
        let mut j = job(&p, A);
        j.answers[0].as_mut().unwrap().action.tuer_mm = Some(900);
        p.finish_turn(j).unwrap();
        p.doc.items.last_mut().unwrap().back_swing = true;
        let manual = p.doc.clone();
        assert!(p.undo_package().is_err());
        assert_eq!(p.doc, manual);
    }
    /// BIM-27: Eine Betoninnenwand bleibt Beton, bis Ziegel verlangt sind.
    #[test]
    fn betoninnenwand_wird_nur_auf_wunsch_gemauert() {
        use crate::detail::material::System;
        let (_, p) = scene();
        let mut t = p.live.target.clone().unwrap();
        t.spec.set_partition(true);
        t.spec.assign_material(System::Reinforced);
        let w = proposal(&t, &Action { innenwand: true, ..Default::default() }).unwrap();
        assert!(w.spec.is_none());
        let w = proposal(&t, &Action { kern_mm: Some(200), ..Default::default() }).unwrap();
        assert!(w.summary.contains("Putz/Stahlbeton/Putz"), "{}", w.summary);
        assert_eq!(w.spec.unwrap().material(), System::Reinforced);
        let w = proposal(&t, &Action { innenwand: true, ziegel: true, ..Default::default() }).unwrap();
        assert!(w.spec.unwrap().gemauerte_innenwand());
    }
    #[test]
    fn conflict() {
        let (_, mut p) = scene();
        let j = job(&p, A);
        p.doc.items.last_mut().unwrap().height += 0.1;
        assert!(p.finish_turn(j).is_err());
    }
    #[test]
    #[ignore = "Live-Test mit synthetischer Wand und ChatGPT-Kontingent"]
    fn live_astra() -> R<()> {
        let (c, mut p) = scene();
        let id = p.live.target.as_ref().unwrap().base.wall;
        let before = p.doc.clone();
        p.live.talk.account = Some(crate::konto::astra::test_account(&p.konto)?);
        p.live
            .talk
            .submit("Das soll eine Innenwand sein, bitte mit dem Standardaufbau.".into());
        p.live
            .talk
            .submit("Und jetzt bitte nur ihre Bezugslinie spiegeln.".into());
        let start = Instant::now();
        while p.live.talk.job.is_some() || !p.live.talk.queue.is_empty() {
            p.tick_talk(&c)?;
            if start.elapsed().as_secs() > 180 {
                return Err("Zeitlimit".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        for row in &p.live.talk.log {
            println!("{row}")
        }
        assert_eq!(p.live.talk.history.len(), 2);
        assert!(p.book.walls[&id].partition());
        assert_eq!(find(&p.doc, id).unwrap().a, Pt::new(54., 50.));
        p.history(false);
        p.history(false);
        assert_eq!(before, p.doc);
        Ok(())
    }
}
