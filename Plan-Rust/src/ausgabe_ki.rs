use crate::{
    app::{Plan, Tool},
    ausgabe::{Change, Meta, LANG, SCALES, SIZES},
    detail::Book,
    ifc_check::Inventory,
    kern::Doc,
    lokal::Backend,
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
    "Bereite Index B auf Italienisch vor. Alle Geschosse auf A2 im Maßstab 1:50.";
pub struct Task {
    pub when: Instant,
    doc: Doc,
    book: Book,
    origin: Meta,
    text: String,
    rx: Receiver<Result<Reply, String>>,
}
pub struct Output {
    pub fix: Option<(crate::prueflauf::Issue, u32)>,
    pub package_open: bool,
    pub open: bool,
    pub tab: usize,
    pub preview: Option<Meta>,
    pub suggested: Option<Meta>,
    pub job: Option<Task>,
    pub text: String,
    pub brief: String,
    pub voice: bool,
    pub error: String,
    pub other: Option<(String, Inventory)>,
    pub local: Option<(Doc, Book, Meta, Result<Inventory, String>)>,
    pub zoom: f32,
    pub filter: String,
    pub approved_source: Option<(Doc, Book)>,
    pub last_folder: String,
    /// BIM-40: gewähltes Haus und gemerkte Liste.
    pub haeuser: crate::hausgruppe::mengen::Ablage,
}
impl Default for Output {
    fn default() -> Self {
        Self {
            package_open: false,
            haeuser: Default::default(), // BIM-40
            fix: None,
            open: false,
            tab: 0,
            preview: None,
            suggested: None,
            job: None,
            text: BRIEF.into(),
            brief: String::new(),
            voice: false,
            error: String::new(),
            other: None,
            local: None,
            zoom: 1.,
            filter: String::new(),
            approved_source: None,
            last_folder: String::new(),
        }
    }
}
impl Output {
    pub fn discard(&mut self) {
        self.preview = None;
        self.suggested = None;
        self.error.clear();
        self.brief.clear();
        self.approved_source = None;
        self.local = None;
    }
    pub fn stale(&self, d: &Doc, b: &Book) -> bool {
        self.approved_source
            .as_ref()
            .is_some_and(|(doc, book)| !book.equivalent(doc, b, d))
    }
    pub fn current(&self, b: &Book) -> Meta {
        self.preview.as_ref().unwrap_or(&b.meta).clone()
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    lang: String,
    paper: String,
    scale: u32,
    revision: String,
}
fn apply(r: Reply, origin: &Meta, doc: &Doc, b: &Book) -> Result<Meta, String> {
    let mut next = origin.clone();
    next.lang = LANG
        .iter()
        .position(|v| v.eq_ignore_ascii_case(&r.lang))
        .ok_or("Sprache wird nicht unterstützt.")?;
    next.format = SIZES
        .iter()
        .position(|v| v.eq_ignore_ascii_case(&r.paper))
        .ok_or("Blattformat wird nicht unterstützt.")?;
    if !SCALES.contains(&r.scale) {
        return Err("Maßstab nicht verfügbar.".into());
    }
    next.scale = r.scale;
    next.revision = r.revision;
    next.validate()?;
    if next == *origin {
        return Err("Die Eingabe ergibt denselben Planstand.".into());
    }
    crate::planblatt::pdf_all(doc, b, &next)?;
    Ok(next)
}
fn ask(port: u16, mut model: String, text: &str, m: &Meta) -> Result<Reply, String> {
    let until = Instant::now() + Duration::from_secs(250);
    if model.is_empty() {
        model = crate::agent::http(port, None, until)?["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell.")?
            .to_owned()
    }
    let schema = json!({"type":"object","properties":{"lang":{"type":"string","enum":LANG},"paper":{"type":"string","enum":SIZES},"scale":{"type":"integer","enum":SCALES},"revision":{"type":"string"}},"required":["lang","paper","scale","revision"],"additionalProperties":false});
    let system="Du bereitest eine Planausgabe vor. Lies Sprache, Blatt, Maßstab und Revisionsindex aus dem Auftrag und gib diese vier Werte als JSON aus. Unveränderte Felder aus Bestand übernehmen. lang ist der Sprachcode DE IT EN oder FR, paper ist das Format A3 A2 oder A1. scale ist der ganzzahlige Nenner des Maßstabs. revision ist nur die neue Indexbezeichnung ohne Präfix. Beispiel: Index D ergibt D.";
    let payload = json!({"bestand":{"lang":LANG[m.lang],"paper":SIZES[m.format],"scale":m.scale,"revision":m.revision},"auftrag":text});
    let body = json!({"model":model,"temperature":0.0,"max_tokens":150,"stream":false,"response_format":{"type":"json_schema","json_schema":{"name":"Planausgabe","strict":true,"schema":schema}},"messages":[{"role":"system","content":system},{"role":"user","content":payload.to_string()}]});
    let r = crate::agent::http(port, Some(&body), until)?;
    serde_json::from_str(
        r["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("Antwort fehlt.")?,
    )
    .map_err(|_| "Ungültiger Ausgabevorschlag.".into())
}
impl Plan {
    pub fn open_output(&mut self, tab: usize) {
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Bitte zuerst den Grundrissauftrag abschließen.", false);
            return;
        }
        self.tool(Tool::Select);
        self.ng.agenda = false;
        self.out.open = true;
        self.out.tab = tab.min(5);
    }
    pub fn sample_output(&mut self) {
        self.sample_stair();
        self.open_output(0);
    }
    pub fn approve_output(&mut self) -> Result<(), String> {
        if self.out.stale(&self.doc, &self.book) {
            return Err("Der Modellstand hat sich geändert. Bitte erneut beauftragen.".into());
        }
        let result = self.out.preview.clone().ok_or("Kein neuer Stand.")?;
        result.validate()?;
        self.require_evidence()?;
        if self.book.meta == result {
            return Err("Keine Änderung.".into());
        }
        let mut book = self.book.clone();
        let change = Change {
            prior: book.meta.clone(),
            result: result.clone(),
            suggested: self.out.suggested.clone(),
            request: self.out.brief.clone(),
        };
        book.releases.push(change);
        if book.releases.len() > 100 {
            book.releases.remove(0);
        }
        book.meta = result;
        self.try_commit_all(self.doc.clone(), book, false)?;
        self.out.discard();
        self.out.last_folder.clear();
        Ok(())
    }
    pub fn cancel_output(&mut self) {
        if self.out.job.take().is_some() {
            self.server = None;
            self.loading = None
        }
    }
    pub fn start_output(&mut self, c: &Context) -> Result<(), String> {
        if self.job.is_some()
            || self.ng.busy.is_some()
            || self.st.job.is_some()
            || self.out.job.is_some()
            || self.proposal.is_some()
        {
            return Err("Der lokale Agent ist beschäftigt.".into());
        }
        if self.out.suggested.is_some() {
            return Err("Bitte zuerst den Vorschlag prüfen.".into());
        }
        let origin = self.out.current(&self.book);
        origin.validate()?;
        let text = self.out.text.trim().chars().take(640).collect::<String>();
        if text.is_empty() {
            return Err("Bitte einen Auftrag eingeben.".into());
        }
        let (tx, rx) = mpsc::channel();
        let (ready, out) = mpsc::sync_channel(1);
        let c = c.clone();
        let server = self.server.clone();
        self.out.error.clear();
        self.loading = Some(out);
        self.out.job = Some(Task {
            when: Instant::now(),
            doc: self.doc.clone(),
            book: self.book.clone(),
            origin: origin.clone(),
            text: text.clone(),
            rx,
        });
        std::thread::spawn(move || {
            let result = (|| {
                let b = if let Some(b) = server {
                    b
                } else {
                    let b = Arc::new(Backend::launch()?);
                    ready.send(b.clone()).map_err(|_| "Auftrag beendet.")?;
                    b
                };
                let (port, model) = b.connection();
                drop(b);
                ask(port, model, &text, &origin)
            })();
            let _ = tx.send(result);
            c.request_repaint()
        });
        Ok(())
    }
    pub fn watch_output(&mut self, c: &Context) {
        let Some(j) = self.out.job.as_ref() else {
            return;
        };
        c.request_repaint_after(Duration::from_millis(330));
        let result = match j.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Disconnected) => Err("Auftrag unterbrochen.".into()),
            _ => return,
        };
        let j = self.out.job.take().unwrap();
        let r = result.and_then(|rep| {
            if !self.book.equivalent(&self.doc, &j.book, &j.doc)
                || j.origin != self.out.current(&self.book)
            {
                return Err("Stand inzwischen geändert. Deine Bearbeitung bleibt erhalten.".into());
            }
            apply(rep, &j.origin, &self.doc, &self.book)
        });
        match r {
            Ok(m) => {
                self.out.preview = Some(m.clone());
                self.out.suggested = Some(m);
                self.out.brief = j.text;
                self.out.approved_source = Some((j.doc, j.book));
                self.out.zoom = 1.;
                self.out.tab = 0;
                if !self.out.open {
                    self.note(
                        "Die Planausgabe liegt zur Prüfung bereit. Mit P öffnen.",
                        false,
                    )
                }
            }
            Err(msg) => {
                self.out.error = msg.clone();
                self.note(msg, true)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approve_only_reviewed_data() {
        let mut p = Plan::new(&Context::default());
        p.sample_output();
        let before = p.book.clone();
        let ans = Reply {
            lang: "IT".into(),
            paper: "A2".into(),
            scale: 50,
            revision: "B".into(),
        };
        let mut m = apply(ans, &before.meta, &p.doc, &p.book).unwrap();
        p.out.suggested = Some(m.clone());
        m.lang = 3;
        p.out.preview = Some(m.clone());
        p.out.approved_source = Some((p.doc.clone(), before.clone()));
        p.switch_floor(1);
        assert!(!p.out.stale(&p.doc, &p.book));
        p.approve_output().unwrap();
        assert_eq!(p.book.meta.lang, 3);
        assert_eq!(p.book.releases[0].suggested.as_ref().unwrap().lang, 1);
        p.history(false);
        assert_eq!(p.book.meta, before.meta);
        assert!(p.book.releases.is_empty());
    }
    #[test]
    fn stale_agent_data_cannot_replace_the_latest_model() {
        let mut p = Plan::new(&Context::default());
        p.sample_output();
        let mut draft = p.book.meta.clone();
        draft.revision = "C".into();
        p.out.approved_source = Some((p.doc.clone(), p.book.clone()));
        p.out.preview = Some(draft);
        let mut newer = p.book.clone();
        newer.meta.code = "A-202".into();
        p.commit_all(p.doc.clone(), newer.clone(), false);
        assert!(p.approve_output().is_err());
        assert_eq!(p.book, newer);
    }
}
