use super::befehl::{parse, Action, Measure};
use super::*;
use crate::{
    app::{find, Proposal, Tool},
    kern::{Item, Op},
};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

#[derive(Default)]
pub struct Voice {
    pub open: bool,
    text: String,
    italian: bool,
    message: String,
    rx: Option<Receiver<Result<String, String>>>,
    review: Option<Review>,
    focus: Option<u32>,
    discard: bool,
}
struct Review {
    input: String,
    plan: Doc,
    book: Book,
    source: Option<u32>,
    command: Action,
    next: Option<(Doc, Op)>,
    info: Vec<String>,
}
fn subject(i: &Item, it: bool) -> String {
    let (n, c) = match (i.kind, it) {
        (Kind::Window, false) => ("Fenster", "F"),
        (Kind::Window, true) => ("Finestra", "F"),
        (Kind::Door, false) => ("Tür", "T"),
        (Kind::Door, true) => ("Porta", "T"),
        (Kind::Wall, false) => ("Wand", "W"),
        (Kind::Wall, true) => ("Parete", "W"),
        _ => ("ID", ""),
    };
    format!("{n} {c}{:02}", i.id)
}
fn target(s: &Action) -> Option<u32> {
    match s {
        Action::Size(id, ..) | Action::Select(id) => Some(*id),
        _ => None,
    }
}
fn show_plan(ui: &mut Ui, d: &Doc, id: Option<u32>, ids: &[u32], height: f32) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 6, PAPER);
    let mut bounds = Rect::NOTHING;
    for item in &d.items {
        for v in [item.a, item.b] {
            bounds.extend_with(pos2(v.x as f32, v.y as f32));
        }
    }
    if d.items.is_empty() {
        return;
    }
    let k = ((area.width() - 36.) / bounds.width().max(1.))
        .min((height - 34.) / bounds.height().max(1.))
        .max(0.00001);
    let o = area.center() - bounds.center().to_vec2() * k;
    crate::planbild::draw(&p, d, o, k, id, ids, None);
    if let Some(q) = id.and_then(|id| find(d, id)) {
        let m = (q.a + q.b) * 0.5;
        let pos = o + vec2(m.x as f32, m.y as f32) * k;
        p.circle_stroke(pos, 13., Stroke::new(1.8_f32, TEAL));
    }
}
impl Review {
    fn prepare(p: &Plan, text: &str, it: bool) -> Result<Self, String> {
        let cmd = parse(text, p)?;
        let mut next = None;
        let mut info = vec![];
        let t = |de: &'static str, ita: &'static str| if it { ita } else { de };
        let floor = p.book.level_name(p.book.index());
        if let Some(id) = target(&cmd) {
            let i = find(&p.doc, id).ok_or("Bauteil fehlt.")?;
            let parent = if i.host > 0 {
                format!("   ·   W{:02}", i.host)
            } else {
                String::new()
            };
            info.push(format!("{}   ·   {floor}{parent}", subject(i, it)));
        }
        match &cmd {
            Action::Select(_) => info.push(
                t(
                    "Nur auswählen. Geometrie unverändert.",
                    "Solo selezione. Geometria invariata.",
                )
                .into(),
            ),
            Action::Details(ids) => {
                info.push(format!(
                    "{}   ·   {}",
                    t("Detailgruppe", "Gruppo dettagli"),
                    ids.len()
                ));
                for ix in 0..p.book.house.as_ref().map_or(1, |h| h.levels.len()) {
                    let floor = p.book.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, ix));
                    let list = floor
                        .items
                        .iter()
                        .filter(|v| ids.contains(&v.id))
                        .map(|v| format!("F{:02}", v.id))
                        .collect::<Vec<_>>();
                    if !list.is_empty() {
                        info.push(format!(
                            "{}   ·   {}",
                            p.book.level_name(ix),
                            list.join(", ")
                        ));
                    }
                }
                info.push(t("Auswahl in der Detailserie öffnen. Den Auftrag dort festlegen und starten.","Apri la selezione nei dettagli. Imposta e avvia il lavoro nella scheda.").into());
            }
            Action::Output(meta) => {
                if p.out.preview.is_some() || p.out.suggested.is_some() || p.out.job.is_some() {
                    return Err(t(
                        "Zuerst den offenen Ausgabevorschlag abschließen.",
                        "Completare prima la proposta di stampa.",
                    )
                    .into());
                }
                let label = |m: &Meta| {
                    format!(
                        "{} · {} · 1:{} · {} {}",
                        LANG[m.lang],
                        SIZES[m.format],
                        m.scale,
                        t("Index", "Indice"),
                        m.revision
                    )
                };
                info.push(t("Planausgabe", "Tavole").into());
                info.push(format!("{}   →   {}", label(&p.book.meta), label(meta)));
                info.push(
                    t(
                        "Die Ausgabe öffnet sich zur Prüfung. Es wird keine Datei geschrieben.",
                        "Si apre l’anteprima. Nessun file verrà scritto.",
                    )
                    .into(),
                );
            }
            Action::Size(id, field, value) => {
                let mut i = find(&p.doc, *id).ok_or("Objekt fehlt.")?.clone();
                let (name, old) = match field {
                    Measure::Width => {
                        let old = i.a.dist(i.b);
                        let m = (i.a + i.b) * 0.5;
                        let arm = (i.b - i.a) * (0.5 * value / old);
                        i.a = m - arm;
                        i.b = m + arm;
                        (t("Breite", "Larghezza"), old)
                    }
                    Measure::Height => {
                        let old = i.height;
                        i.height = *value;
                        (t("Höhe", "Altezza"), old)
                    }
                    Measure::Sill => {
                        let old = i.sill;
                        i.sill = *value;
                        (t("Brüstung", "Davanzale"), old)
                    }
                };
                if (old - *value).abs() < 1e-8 {
                    return Err(t("Maß unverändert.", "Misura invariata.").into());
                }
                let op = Op::Set { item: i };
                let d = p.checked_plan(crate::anschluss::apply(
                    &p.doc,
                    std::slice::from_ref(&op),
                    p.linked,
                )?)?;
                let mm = |x: f64| p.book.office.length(x * 1000.);
                info.push(format!("{name}    {}   →   {}", mm(old), mm(*value)));
                let linked: Vec<_> = d
                    .items
                    .iter()
                    .filter(|i| i.id != *id && find(&p.doc, i.id) != Some(i))
                    .map(|i| subject(i, it))
                    .collect();
                if !linked.is_empty() {
                    info.push(format!(
                        "{}   {}",
                        t("Auch betroffen", "Anche interessati"),
                        linked.join(", ")
                    ));
                }
                info.push(t("Im Grundriss kontrollieren und dort übernehmen, korrigieren oder verwerfen.","Verificare in pianta, poi applicare, correggere o scartare.").into());
                next = Some((d, op));
            }
        }
        Ok(Self {
            input: text.to_owned(),
            plan: p.doc.clone(),
            book: p.book.clone(),
            source: p.sel,
            command: cmd,
            next,
            info,
        })
    }
    fn transfer(&self, p: &mut Plan, text: &str) -> Result<(), String> {
        if self.input != text
            || p.sel != self.source
            || p.doc != self.plan
            || p.book != self.book
            || p.job.is_some()
            || p.proposal.is_some()
        {
            return Err(
                "Kontext geändert. Neu prüfen. / Contesto cambiato. Verificare di nuovo.".into(),
            );
        }
        match &self.command {
            Action::Select(id) => {
                p.tool(Tool::Select);
                p.select(Some(*id));
                p.fit = true;
            }
            Action::Size(id, ..) => {
                let (doc, op) = self.next.as_ref().ok_or("Entwurf fehlt.")?;
                let trial = p.checked_plan(crate::anschluss::apply(
                    &p.doc,
                    std::slice::from_ref(op),
                    p.linked,
                )?)?;
                if trial != *doc {
                    return Err("Das Prüfergebnis hat sich geändert.".into());
                }
                p.proposal = Some(Proposal {
                    scope_info: None,
                    request: text.into(),
                    next: doc.clone(),
                    altered: false,
                    original: serde_json::to_string_pretty(std::slice::from_ref(op))
                        .map_err(|e| e.to_string())?,
                    source: self.source,
                });
                p.swap = false;
                p.tool(Tool::Select);
                p.select(Some(*id));
                p.fit = true;
            }
            Action::Details(ids) => {
                p.campaign.chosen = ids.clone();
                p.open_campaign();
            }
            Action::Output(m) => {
                if p.out.preview.is_some() || p.out.suggested.is_some() || p.out.job.is_some() {
                    return Err("Ausgabe noch offen. / Anteprima già aperta.".into());
                }
                p.open_output(0);
                p.out.preview = Some(m.clone());
                p.out.suggested = Some(m.clone());
                p.out.brief = text.into();
                p.out.approved_source = Some((p.doc.clone(), p.book.clone()));
                p.out.zoom = 1.;
            }
        }
        Ok(())
    }
}
impl Voice {
    pub fn pending(&self) -> bool {
        self.open && (!self.text.trim().is_empty() || self.rx.is_some())
    }
    fn capture(&mut self, c: &Context) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.review = None;
        self.message.clear();
        let it = self.italian;
        let context = c.clone();
        std::thread::spawn(move || {
            let result = crate::sprache::aufnehmen_mit_sprache(it);
            let _ = tx.send(result);
            context.request_repaint();
        });
    }
    fn poll(&mut self, c: &Context) {
        if let Some(r) = &self.rx {
            match r.try_recv() {
                Ok(Ok(text)) => {
                    self.text = text;
                    self.message.clear();
                }
                Ok(Err(e)) => self.message = e,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.message = "Aufnahme unterbrochen.".into()
                }
                Err(mpsc::TryRecvError::Empty) => {
                    c.request_repaint_after(Duration::from_millis(150));
                    return;
                }
            }
            self.rx = None;
        }
    }
}
impl Plan {
    pub fn open_voice(&mut self) {
        if self.voice.open {
            return;
        }
        if self.job.is_some() || self.proposal.is_some() || self.dictation.is_some() {
            self.note("Bitte zuerst den laufenden Auftrag abschließen.", false);
            return;
        }
        *self.voice = Voice {
            open: true,
            italian: self.book.meta.lang == 1,
            focus: self.sel,
            ..Default::default()
        };
    }
    pub fn sample_voice(&mut self) {
        self.sample_workshop();
        self.open_voice();
        self.voice.text = "Dieses Fenster auf 1,80 m Breite setzen".into();
        self.voice.review = Review::prepare(self, &self.voice.text, false).ok();
    }
    pub fn voice_ui(&mut self, c: &Context) {
        if !self.voice.open {
            return;
        }
        let mut v = std::mem::take(&mut self.voice);
        v.poll(c);
        let mut keep = true;
        let mut close = false;
        let mut transfer = false;
        let it = v.italian;
        let t = |de: &'static str, ita: &'static str| if it { ita } else { de };
        let w = (c.screen_rect().width() - 72.).clamp(694., 940.);
        let h = (c.screen_rect().height() - 88.).clamp(411., 572.);
        let r=Modal::new(Id::new("lokale-werkzeuge")).frame(Frame::new().fill(WHITE).inner_margin(17).corner_radius(14)).show(c,|ui|{
            ui.set_width(w);
            ui.horizontal(|ui|{
                ui.label(bold(t("Sprachsteuerung","Comandi vocali"),22.));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    ui.add_enabled_ui(v.rx.is_none(),|ui|{
                        ui.selectable_value(&mut v.italian,true,"IT");
                        ui.selectable_value(&mut v.italian,false,"DE");
                    });
                    ui.label(txt(t("Diktat auf diesem Gerät","Dettatura locale")));
                });
            });
            ui.separator();
            ui.columns(2,|cols|{
                ScrollArea::vertical().id_salt("voice-left").auto_shrink([false,false]).max_height(h-104.).show(&mut cols[0],|ui|{
                    let focus=v.focus.and_then(|id|find(&self.doc,id)).map(|i|subject(i,it)).unwrap_or_else(||t("Keine Auswahl","Nessuna selezione").into());
                    ui.label(bold(format!("{}   ·   {}   ·   {focus}",t("Bezug","Riferimento"),self.book.level_name(self.book.index())),15.).color(TEAL));
                    ui.label(txt(t("Auftrag eintippen oder einmalig bis zu 8 s diktieren.","Scrivi un comando o detta una volta per 8 s al massimo.")));
                    ui.add_space(6.);
                    if ui.add_enabled(v.rx.is_none(),TextEdit::multiline(&mut v.text).desired_rows(3).desired_width(f32::INFINITY).char_limit(750).hint_text(t("Was soll sich ändern?","Cosa vuoi modificare?"))).changed(){
                        v.review=None;v.message.clear();v.discard=false;
                    }
                    ui.horizontal(|ui|{
                        let recording=v.rx.is_some();
                        let label=if recording{t("Diktat läuft …","Dettatura …")}else{t("Diktieren","Detta")};
                        if ui.add_enabled(!recording&&self.dictation.is_none(),Button::new(label).min_size(vec2(90.,31.))).on_hover_text(t("Neues Diktat ersetzt den Text.","La dettatura sostituisce il testo.")).clicked(){v.capture(c);}
                        if ui.add_enabled(!recording&&!v.text.trim().is_empty(),Button::new(bold(t("Auftrag prüfen","Verifica"),13.).color(WHITE)).fill(crate::app::HAUPT).min_size(vec2(117.,31.))).clicked(){
                            v.message.clear();
                            v.review=if self.sel!=v.focus{v.message=t("Auswahl geändert. Dialog neu öffnen.","Selezione cambiata. Riaprire.").into();None}
                            else{match Review::prepare(self,&v.text,it){Ok(q)=>Some(q),Err(e)=>{v.message=e;None}}};
                        }
                    });
                    ui.add_space(8.);
                    if !v.message.is_empty(){ui.label(txt(&v.message).color(RED));}
                    ui.separator();
                    ui.label(bold(t("Beispiele zum Anpassen","Esempi da adattare"),14.));
                    let id=self.doc.items.iter().find(|i|i.kind==Kind::Window).map_or(21,|i|i.id);
                    for s in [
                        if it{format!("Seleziona la finestra {id}")}else{format!("Wähle Fenster {id}")},
                        t("Dieses Fenster 1,80 m breit","Questa finestra larga 1,80 m").to_string(),
                        t("Brüstung dieses Fensters auf 85 cm","Davanzale di questa finestra a 85 cm").to_string(),
                        t("Details für alle Fenster","Dettagli per tutte le finestre").to_string(),
                        t("Planausgabe Italienisch A2 1:50","Tavola in tedesco A2 1:50").to_string(),
                    ]{
                        if ui.add_enabled(v.rx.is_none(),Button::new(txt(&s)).fill(PAPER).min_size(vec2(80.,25.))).clicked(){
                            v.text=s;v.message.clear();v.review=None;
                        }
                    }
                });
                ScrollArea::vertical().id_salt("voice-result").auto_shrink([false,false]).max_height(h-104.).show(&mut cols[1],|ui|{
                    let r=v.review.as_ref();
                    let d=r.and_then(|q|q.next.as_ref()).map_or(&self.doc,|pair|&pair.0);
                    let ids=if let Some(Action::Details(ids))=r.map(|q|&q.command){ids.iter().copied().collect::<Vec<_>>()}else{vec![]};
                    let focus=if let Some(q)=r{target(&q.command)}else{v.focus};
                    ui.label(bold(if r.is_some(){t("Vorschau","Anteprima")}else{t("Aktuelle Auswahl","Selezione attuale")},16.));
                    show_plan(ui,d,focus,&ids,(h-239.).clamp(163.,280.));
                    if let Some(q)=r{
                        for (n,s) in q.info.iter().enumerate(){if n==0{ui.label(bold(s,16.).color(TEAL));}else{ui.label(txt(s));}}
                    }else{ui.label(txt(t("„Dieses Fenster“ bezieht sich auf die Auswahl im aktiven Geschoss.","“Questa finestra” indica la selezione al piano attivo.")));}
                });
            });
            ui.separator();
            ui.horizontal(|ui|{
                if ui.add_enabled(v.rx.is_none(),Button::new(t("Schließen","Chiudi"))).clicked(){close=true;}
                if v.discard{
                    if ui.button(t("Verwerfen","Scarta")).clicked(){keep=false;}
                    if ui.button(t("Zurück","Indietro")).clicked(){v.discard=false;}
                }else if v.review.is_some()&&ui.button(t("Vorschau verwerfen","Scarta anteprima")).clicked(){v.review=None;}
                if let Some(q)=&v.review{
                    let label=match q.command{
                        Action::Select(_)=>t("Auswählen","Seleziona"),
                        Action::Size(..)=>t("Im Grundriss prüfen","Verifica in pianta"),
                        Action::Details(_)=>t("Detailserie öffnen","Apri serie dettagli"),
                        Action::Output(_)=>t("Zur Ausgabevorschau","Anteprima tavole"),
                    };
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if ui.add(Button::new(bold(label,13.).color(WHITE)).fill(crate::app::HAUPT).min_size(vec2(166.,32.))).clicked(){transfer=true;}
                    });
                }
            });
        });
        if transfer {
            if let Some(q) = &v.review {
                match q.transfer(self, &v.text) {
                    Ok(()) => keep = false,
                    Err(e) => {
                        v.message = e;
                        v.review = None;
                    }
                }
            }
        } else if (close || r.should_close()) && v.rx.is_none() {
            if v.pending() {
                v.discard = true
            } else {
                keep = false
            }
        }
        if keep {
            self.voice = v;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Plan {
        let mut p = Plan::new(&Context::default());
        p.sample_voice();
        assert_eq!(p.sel, Some(21));
        assert!(p.voice.review.is_some());
        p
    }
    #[test]
    fn je_zehn_deutsche_und_italienische_transkripte_ohne_mikrofon() {
        let p = sample();
        let doc = p.doc.clone();
        let cases = [
            (
                "Wähle Fenster 22",
                "Seleziona la finestra 22",
                Action::Select(22),
            ),
            (
                "Tür T-13 auswählen",
                "Seleziona porta T13",
                Action::Select(13),
            ),
            (
                "Dieses Fenster 1,80 m breit",
                "Questa finestra larga 1,80 m",
                Action::Size(21, Measure::Width, 1.8),
            ),
            (
                "Brüstung dieses Fensters auf 85 cm",
                "Davanzale di questa finestra a 85 centimetri",
                Action::Size(21, Measure::Sill, 0.85),
            ),
            (
                "Fenster 21 Höhe 1200 mm",
                "Finestra 21 altezza 1200 mm",
                Action::Size(21, Measure::Height, 1.2),
            ),
            (
                "Stelle die Breite von Fenster 22 auf eins Komma zwei Meter ein",
                "Imposta la larghezza della finestra 22 a uno virgola due metri",
                Action::Size(22, Measure::Width, 1.2),
            ),
            (
                "Dieses Fenster 1,20 m breit, nein 160 cm",
                "Questa finestra larga 1,20 m, anzi 160 cm",
                Action::Size(21, Measure::Width, 1.6),
            ),
            (
                "Details für Fenster 21 und 57",
                "Dettagli per le finestre 21 e 57",
                Action::Details([21, 57].into_iter().collect()),
            ),
            (
                "Details für alle Fenster im aktiven Geschoss",
                "Dettagli per tutte le finestre al piano attivo",
                Action::Details((18..=24).collect()),
            ),
            (
                "Planausgabe Italienisch A2 1:100 Index B",
                "Tavola in italiano A2 scala 1 a 100 indice B",
                Action::Output(Meta {
                    lang: 1,
                    format: 1,
                    scale: 100,
                    revision: "B".into(),
                    ..p.book.meta.clone()
                }),
            ),
        ];
        for (de, it, want) in cases {
            for (s, italian) in [(de, false), (it, true)] {
                let review =
                    Review::prepare(&p, s, italian).unwrap_or_else(|e| panic!("{s} · {e}"));
                assert_eq!(review.command, want, "{s}");
            }
        }
        assert_eq!(p.doc, doc);
        assert!(p.proposal.is_none());
    }
    #[test]
    fn unklare_oder_widerspruechliche_objekte_und_masse_kommen_nicht_zur_vorschau() {
        let mut p = sample();
        for s in [
            "Dieses Fenster 1,8 breit",
            "Finestra 21 larga 180",
            "Fenster 21 Breite 1,20 oder 1,50 m",
            "Dieses Fenster 1,5 m",
            "Fenster 21 180 cm breit und 140 cm hoch",
            "Questa porta larga 100 cm",
            "Wähle Fenster 13",
            "Wähle Fenster 57",
            "Fenster 21 Höhe 17 m",
            "Fenster 21 Höhe -1 m",
            "Fenster 21 Höhe 1 m mm",
            "Dieses Fenster 22 Breite 1,8 m",
            "Diese Fenster 1,7 m breit, nein 1,6",
            "Details für Türen",
            "Details für alle Fenster 21",
            "Tavola A2 A3",
            "Planausgabe A2 1:37",
            "Seleziona finestra 21 e 22",
            "Wähle Wand 1,2",
            "Wähle Fenster 21 nicht",
        ] {
            assert!(Review::prepare(&p, s, false).is_err(), "{s}");
        }
        p.select(None);
        assert!(Review::prepare(&p, "Questa finestra larga 1,70 m", true).is_err());
    }
    #[test]
    fn bezug_und_text_sind_gebunden_und_vorschlag_bleibt_verwerfbar() {
        let mut p = sample();
        let doc = p.doc.clone();
        let q = p.voice.review.take().unwrap();
        p.select(Some(22));
        assert!(q.transfer(&mut p, &q.input).is_err());
        p.select(Some(21));
        assert!(q.transfer(&mut p, "Dieses Fenster 2,10 m breit").is_err());
        q.transfer(&mut p, &q.input).unwrap();
        assert_eq!(p.doc, doc);
        assert_ne!(p.current(), &doc);
        p.resolve(false);
        assert_eq!(p.doc, doc);
        q.transfer(&mut p, &q.input).unwrap();
        p.resolve(true);
        assert_ne!(p.doc, doc);
        p.history(false);
        assert_eq!(p.doc, doc);
    }
    #[test]
    fn plaene_und_details_oeffnen_genau_den_auftrag_ohne_ausgabe_oder_agentenstart() {
        let mut p = sample();
        let q = Review::prepare(&p, "Details für alle Fenster", false).unwrap();
        q.transfer(&mut p, &q.input).unwrap();
        assert!(p.campaign.open);
        assert_eq!(p.campaign.chosen.len(), 15);
        assert!(p.ng.busy.is_none() && p.ng.queue.is_empty());
        p.campaign.open = false;
        let original = p.book.meta.clone();
        let q = Review::prepare(&p, "Tavola in italiano A2 1:50", true).unwrap();
        q.transfer(&mut p, &q.input).unwrap();
        assert!(p.out.open);
        assert_eq!(p.out.preview.as_ref().unwrap().lang, 1);
        assert_eq!(p.book.meta, original);
        assert!(q.transfer(&mut p, &q.input).is_err());
    }
}
