//! Aufträge für Treppen. Das Sprachmodell überträgt die Absicht in Parameter,
//! der Zeichenkern berechnet die Öffnung und prüft das gesamte Haus.
use crate::{
    app::{Plan, Tool},
    gebaeude::{House, Plate},
    kern::{Doc, Item, Kind, Pt},
    lokal::Backend,
    treppe::{Kennung, Log, Stair},
};
use eframe::egui::Context;
use serde::Deserialize;
use serde_json::json;
use std::{
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
    time::{Duration, Instant},
};
pub const BRIEF: &str =
    "Plane 19 Steigungen. Lass 2100 mm unter der Rohdecke frei und minimiere die Öffnung.";

/// Ein Modellvorschlag verändert nur Eingabemaße. Öffnung, Geländer und
/// Kollisionsprüfung werden danach ausschließlich lokal berechnet.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct TurnMeasures {
    pub form: String,
    pub steigungen: usize,
    pub auftritt_mm: u32,
    pub breite_mm: u32,
    pub freiraum_mm: u32,
    pub podest_mm: u32,
}
pub(crate) fn propose_turn(
    ctx: &Context,
    server: Option<Arc<Backend>>,
    t: &crate::baukoerper::Turn,
    height: f64,
    task: &str,
) -> Receiver<Result<TurnMeasures, String>> {
    let input = json!({"auftrag":task.trim().chars().take(640).collect::<String>(),
        "bestand":{"form":format!("{:?}",t.form),"steigungen":t.count,"auftritt_mm":(t.going*1000.).round(),
        "breite_mm":(t.width*1000.).round(),"freiraum_mm":(t.head*1000.).round(),"podest_mm":(t.landing*1000.).round(),
        "geschosshoehe_mm":(height*1000.).round()}});
    let (tx, rx) = mpsc::channel();
    let c = ctx.clone();
    std::thread::spawn(move || {
        let answer = (|| {
            let backend = if let Some(b) = server {
                b
            } else {
                Arc::new(Backend::launch()?)
            };
            let (port, mut model) = backend.connection();
            let deadline = Instant::now() + Duration::from_secs(240);
            if model.is_empty() {
                model = crate::agent::http(port, None, deadline)?["data"][0]["id"]
                    .as_str()
                    .ok_or("Kein lokales Modell geladen.")?
                    .to_owned();
            }
            let integer = json!({"type":"integer"});
            let names = [
                "form",
                "steigungen",
                "auftritt_mm",
                "breite_mm",
                "freiraum_mm",
                "podest_mm",
            ];
            let schema = json!({"type":"object","properties":{
                "form":{"type":"string","enum":["L","U","beide"]},"steigungen":integer,"auftritt_mm":integer,
                "breite_mm":integer,"freiraum_mm":integer,"podest_mm":integer},
                "required":names,"additionalProperties":false});
            let body = json!({"model":model,"temperature":0.0,"max_tokens":250,"stream":false,
                "response_format":{"type":"json_schema","json_schema":{"name":"Podesttreppe","strict":true,"schema":schema}},
                "messages":[{"role":"system","content":"Erzeuge Eingabemaße für eine Treppenvariante. Beachte den Auftrag exakt. Verwende für nicht genannte Maße den Bestand. Die Steigungen zählen über beide Läufe zusammen. Maße in ganzen Millimetern. Das Podest muss mindestens so breit wie der Lauf sein. form ist L, U oder beide. Der CAD-Kern berechnet danach Geometrie und Konflikte."},
                    {"role":"user","content":input.to_string()}]});
            let reply = crate::agent::http(port, Some(&body), deadline)?;
            let response = reply["choices"][0]["message"]["content"]
                .as_str()
                .ok_or("Keine Antwort des lokalen Modells.")?;
            serde_json::from_str::<TurnMeasures>(response)
                .map_err(|_| "Der Vorschlag enthält ungültige Maße.".into())
        })();
        let _ = tx.send(answer);
        c.request_repaint();
    });
    rx
}
#[derive(Clone, PartialEq)]
pub struct Base {
    pub ix: usize,
    /// BIM-27 · Nummer im Geschosspaar.
    pub nr: u32,
    pub was: Option<Stair>,
    pub z: f64,
    pub clear: f64,
    plates: [Plate; 2],
    walls: Vec<(usize, Item)>,
}
impl Base {
    pub fn kennung(&self) -> Kennung {
        Kennung { lower: self.ix, nr: self.nr }
    }
    pub fn from(h: &House, d: &Doc, k: impl Into<Kennung>) -> Self {
        let k = k.into();
        let ix = k.lower;
        Self {
            ix,
            nr: k.nr,
            was: h.treppe(k).cloned(),
            z: h.z(ix),
            clear: h.levels[ix].clear,
            plates: [h.levels[ix].plate.clone(), h.levels[ix + 1].plate.clone()],
            walls: (ix..=ix + 1)
                .flat_map(|i| {
                    h.doc(d, i)
                        .items
                        .iter()
                        .filter(|v| v.kind == Kind::Wall)
                        .map(move |v| (i, v.clone()))
                })
                .collect(),
        }
    }
    pub fn fresh(&self, h: &House, d: &Doc) -> bool {
        self.ix + 1 < h.levels.len() && Self::from(h, d, self.kennung()) == *self
    }
}
#[derive(Clone)]
pub struct Edit {
    pub base: Base,
    pub stair: Stair,
    pub suggested: Option<Stair>,
    pub text: String,
    pub question: String,
    pub goal: f64,
    pub remove: bool,
    pub upper: bool,
    pub place: bool,
    pub a: Option<Pt>,
}
impl Edit {
    pub fn changed(&self) -> bool {
        self.remove || self.base.was.as_ref() != Some(&self.stair)
    }
    pub fn check(&self, h: &House, doc: &Doc) -> Result<(), String> {
        if !self.base.fresh(h, doc) {
            return Err(
                "Modell inzwischen geändert. Entwurf verwerfen und am aktuellen Stand beginnen."
                    .into(),
            );
        }
        let mut next = h.clone();
        next.set_stair(self.base.kennung(), (!self.remove).then(|| self.stair.clone()));
        next.check_stairs(doc)
    }
    pub fn from(h: &House, d: &Doc, k: impl Into<Kennung>) -> Self {
        let base = Base::from(h, d, k);
        let ix = base.ix;
        let stair = base.was.clone().unwrap_or_else(|| {
            let ring = &h.levels[ix].plate.outline;
            let (mut a, mut b) = (ring[0], ring[0]);
            for &p in ring {
                a = crate::treppe::rect(a, p).0;
                b = crate::treppe::rect(b, p).1
            }
            let start = Pt::new(a.x + (b.x - a.x) * 0.20, (a.y + b.y) * 0.5);
            let mut s = Stair {
                lower: ix,
                nr: base.nr,
                start,
                end: Pt::new(start.x + ((b.x - a.x) * 0.60).clamp(1.0, 4.5), start.y),
                ..Stair::sample()
            };
            s.rises = (s.height(h) / 0.18).round().clamp(3., 48.) as usize;
            s.covered = 0;
            let _ = s.optimize(h, 2.1);
            s
        });
        Self {
            base,
            stair,
            suggested: None,
            text: String::new(),
            question: String::new(),
            goal: 2.1,
            remove: false,
            upper: false,
            place: false,
            a: None,
        }
    }
}
pub struct Work {
    pub when: Instant,
    rx: Receiver<Result<Answer, String>>,
    draft: Edit,
}
#[derive(Default)]
pub struct State {
    pub large: bool,
    pub open: bool,
    pub edit: Option<Edit>,
    pub job: Option<Work>,
    pub prompt: String,
    pub error: String,
    pub voice: bool,
    /// BIM-16 · Zeichenwerkzeug „Treppe“.
    pub(crate) zeichnen: crate::treppe::werkzeug::Zustand,
    /// Letzte Prüfung von Kopfhöhe und Deckenöffnungen je Treppe.
    pub(crate) befunde: Vec<crate::treppe::oeffnung::Befund>,
    pub(crate) befund_stand: Option<crate::treppe::werkzeug::Stand>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    steigungen: usize,
    luft_mm: u32,
    frage: String,
}
fn apply_answer(mut e: Edit, h: &House, doc: &Doc, answer: Answer) -> Result<Edit, String> {
    if !e.base.fresh(h, doc) {
        return Err("Treppenbezug hat sich geändert. Bitte neu beauftragen.".into());
    }
    if !(3..=48).contains(&answer.steigungen)
        || !(1000..=4500).contains(&answer.luft_mm)
        || answer.frage.trim().is_empty()
        || answer.frage.chars().count() > 300
    {
        return Err("Zielwerte oder Prüfpunkt der Antwort sind unbrauchbar.".into());
    }
    let was = e.stair.clone();
    e.stair.rises = answer.steigungen;
    e.goal = answer.luft_mm as f64 / 1000.;
    e.stair.optimize(h, e.goal)?;
    e.check(h, doc)?;
    if e.stair == was {
        return Err(
            "Der Auftrag ergibt dieselbe Treppe. Ändere das Ziel oder die Steigungszahl.".into(),
        );
    }
    e.suggested = Some(e.stair.clone());
    e.question = answer.frage;
    Ok(e)
}
fn ask(port: u16, mut model: String, e: &Edit) -> Result<Answer, String> {
    let deadline = Instant::now() + Duration::from_secs(240);
    if model.is_empty() {
        model = crate::agent::http(port, None, deadline)?["data"][0]["id"]
            .as_str()
            .ok_or("Kein Modell verfügbar.")?
            .to_owned()
    }
    let schema = json!({"type":"object","properties":{"steigungen":{"type":"integer"},"luft_mm":{"type":"integer"},"frage":{"type":"string"}},"required":["steigungen","luft_mm","frage"],"additionalProperties":false});
    let system="Übersetze den Treppenauftrag in JSON. steigungen ist die gewünschte Anzahl der Steigungen, luft_mm das angestrebte senkrechte freie Maß über dem letzten überdeckten Auftritt in Millimetern. Nutze bei fehlenden Werten den Bestand. Die Öffnung berechnet der CAD-Kern. frage ist eine kurze offene Detailfrage für den Planer zum Übergang zwischen oberster Trittstufe und Bodenbelag am Austritt. Keine Maße wiederholen, keine Normen oder Zusagen.";
    let input = json!({"bestand":{"steigungen":e.stair.rises,"luft_mm":(e.goal*1000.).round(),"lauf_mm":(e.stair.len()*1000.).round(),"hoehe_mm":((e.base.clear+e.base.plates[1].depth())*1000.).round()},"auftrag":e.text});
    let body = json!({"model":model,"temperature":0.0,"max_tokens":230,"stream":false,"response_format":{"type":"json_schema","json_schema":{"name":"Treppe","strict":true,"schema":schema}},"messages":[{"role":"system","content":system},{"role":"user","content":input.to_string()}]});
    let result = crate::agent::http(port, Some(&body), deadline)?;
    serde_json::from_str(
        result["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("Antwort fehlt.")?,
    )
    .map_err(|_| "Treppenauftrag nicht lesbar. Bitte erneut versuchen.".into())
}
impl Plan {
    pub fn sample_stair(&mut self) {
        self.sample_house();
        let s = Stair::sample();
        self.book.section = Some(s.line());
        let h = self.book.house.as_mut().unwrap();
        h.stairs.push(s);
        h.check(&self.doc).unwrap();
        *self.saved_book = self.book.clone();
        self.open_stair(0);
    }
    pub fn open_stair(&mut self, k: impl Into<Kennung>) {
        let k = k.into();
        let ix = k.lower;
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst den Planauftrag abschließen.", false);
            return;
        }
        let Some(h) = &self.book.house else { return };
        if ix + 1 >= h.levels.len() {
            return;
        }
        if self
            .st
            .edit
            .as_ref()
            .is_some_and(|e| e.base.kennung() != k && (e.changed() || self.st.job.is_some()))
        {
            self.note("Zuerst den offenen Treppenentwurf prüfen.", false);
            self.tool(Tool::Select);
            self.st.open = true;
            return;
        }
        if self.st.edit.as_ref().is_none_or(|e| {
            e.base.kennung() != k
                || (!e.changed() && self.st.job.is_none() && !e.base.fresh(h, &self.doc))
        }) {
            self.st.edit = Some(Edit::from(h, &self.doc, k));
            self.st.error.clear();
        }
        self.tool(Tool::Select);
        self.select(None);
        self.st.open = true;
        self.ng.agenda = false;
        if self.st.prompt.is_empty() {
            self.st.prompt = BRIEF.into()
        }
    }
    pub fn reset_stair(&mut self, k: impl Into<Kennung>) {
        let k = k.into();
        self.cancel_stair();
        if let Some(h) = &self.book.house {
            if k.lower + 1 < h.levels.len() {
                self.st.edit = Some(Edit::from(h, &self.doc, k));
                self.st.error.clear()
            }
        }
    }
    pub fn approve_stair(&mut self) -> Result<(), String> {
        let e = self.st.edit.as_ref().ok_or("Kein Entwurf.")?;
        let k = e.base.kennung();
        let mut next = self.book.clone();
        let h = next.house.as_mut().ok_or("Gebäude fehlt.")?;
        e.check(h, &self.doc)?;
        if !e.changed() {
            return Err("Keine Änderung.".into());
        }
        let result = (!e.remove).then(|| e.stair.clone());
        h.stair_log.push(Log {
            original: e.base.was.clone(),
            proposed: e.suggested.clone(),
            applied: result.clone(),
            task: e.text.clone(),
            question: e.question.clone(),
            height: e.stair.height(h),
            clear: e.base.clear,
        });
        if h.stair_log.len() > 100 {
            h.stair_log.remove(0);
        }
        h.set_stair(k, result);
        h.check(&self.doc)?;
        self.try_commit_all(self.doc.clone(), next, false)?;
        if self.book.house.as_ref().and_then(|h| h.treppe(k)).is_none() {
            self.cancel_stair();
            self.st.edit = None;
            self.tool(Tool::Select);
        } else {
            self.reset_stair(k);
        }
        self.note(
            "Treppe und Öffnung übernommen. Strg+Z nimmt beides zurück.",
            false,
        );
        Ok(())
    }
    pub fn cancel_stair(&mut self) {
        if self.st.job.take().is_some() {
            self.server = None;
            self.loading = None;
        }
    }
    pub fn start_stair(&mut self, c: &Context) -> Result<(), String> {
        if self.out.job.is_some()
            || self.ng.busy.is_some()
            || self.job.is_some()
            || self.st.job.is_some()
            || self.proposal.is_some()
        {
            return Err("Der lokale Agent ist gerade beschäftigt.".into());
        }
        let mut draft = self.st.edit.clone().ok_or("Keine Treppe ausgewählt.")?;
        if draft.remove || draft.suggested.is_some() {
            return Err("Bitte zuerst den offenen Entwurf abschließen.".into());
        }
        draft.check(
            self.book.house.as_ref().ok_or("Gebäudemodell fehlt.")?,
            &self.doc,
        )?;
        draft.text = self.st.prompt.trim().chars().take(800).collect();
        if draft.text.is_empty() {
            return Err("Bitte Steigungszahl und freies Maß angeben.".into());
        }
        let (tx, rx) = mpsc::channel();
        let (ready, out) = mpsc::sync_channel(1);
        let server = self.server.clone();
        let ctx = c.clone();
        self.st.error.clear();
        self.st.job = Some(Work {
            when: Instant::now(),
            rx,
            draft: draft.clone(),
        });
        self.loading = Some(out);
        std::thread::spawn(move || {
            let res = (|| {
                let b = if let Some(b) = server {
                    b
                } else {
                    let b = Arc::new(Backend::launch()?);
                    ready.send(b.clone()).map_err(|_| "Auftrag abgebrochen.")?;
                    b
                };
                let (port, model) = b.connection();
                drop(b);
                ask(port, model, &draft)
            })();
            let _ = tx.send(res);
            ctx.request_repaint()
        });
        Ok(())
    }
    pub fn watch_stair(&mut self, c: &Context) {
        self.treppen_nachpruefen();
        self.erschliessung_nachpruefen(); // BIM-16
        self.halle_nachpruefen(); // BIM-42
        self.aussenleitungen_nachpruefen(); // LAND-10
        crate::werkbereich::nachpruefen::<crate::keller::Bereich>(self); // BIM-37
        crate::werkbereich::nachpruefen::<crate::schornstein::Bereich>(self); // BIM-37
        crate::werkbereich::nachpruefen::<crate::fussbodenheizung::Bereich>(self); // HEI-03
        let Some(j) = self.st.job.as_ref() else {
            return;
        };
        c.request_repaint_after(Duration::from_millis(330));
        let answer = match j.rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Disconnected) => Err("Auftrag unterbrochen.".into()),
            _ => return,
        };
        let j = self.st.job.take().unwrap();
        let result = answer.and_then(|a| {
            if self.st.edit.as_ref().is_none_or(|d| {
                d.stair != j.draft.stair || d.remove || d.place || d.goal != j.draft.goal
            }) {
                return Err(
                    "Deine Handänderung hat Vorrang. Variante bei Bedarf erneut beauftragen."
                        .into(),
                );
            }
            apply_answer(
                j.draft,
                self.book.house.as_ref().ok_or("Gebäude fehlt.")?,
                &self.doc,
                a,
            )
        });
        match result {
            Ok(e) => {
                self.st.edit = Some(e);
                if !self.st.open {
                    self.note("Treppe zur Prüfung bereit. Mit G öffnen.", false)
                }
            }
            Err(msg) => {
                self.st.error = msg.clone();
                if !self.st.open {
                    self.note(msg, true)
                }
            }
        }
    }
}
