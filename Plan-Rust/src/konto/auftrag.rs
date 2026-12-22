use super::{netz, sitzung, Abbruch, Key, Plan, Resultat};
use crate::{
    app::{Job, ResponsePlan, Tool},
    ausschnitt::Snapshot,
    gruppenauftrag::Scope,
    kern::{Doc, Op},
};
use eframe::egui::Context;
use std::time::Instant;
const TEST: &str = "Kannst du das markierte Fenster bitte 125 mm nach rechts schieben?";
pub(super) fn test_input() -> Resultat<(String, String)> {
    crate::agent::prepare_online(&crate::beispiel::haus(), Some(21), TEST)
}
pub(super) fn check_test(answer: &str) -> Resultat<()> {
    let doc = crate::beispiel::haus();
    let ops = crate::agent::check_online(&doc, Some(21), TEST, answer)?;
    let next = crate::kern::apply(&doc, &ops)?;
    let manual = crate::kern::apply(
        &doc,
        &[Op::Move {
            id: 21,
            dx: 0.125,
            dy: 0.,
        }],
    )?;
    let before = crate::app::find(&doc, 21).ok_or("Testfenster fehlt.")?;
    let after = crate::app::find(&next, 21).ok_or("Testfenster entfernt.")?;
    // Die Projektion auf die Wandachse rechnet vom anderen Wandende zurück.
    // Gegen die Handbearbeitung gilt exakte Gleichheit. Gegen die unabhängige
    // Sollposition beider Enden tolerieren wir nur numerische Rundung (1 nm).
    let delta = crate::kern::Pt::new(0.125, 0.);
    if next != manual
        || after.a.dist(before.a + delta) > 1e-9
        || after.b.dist(before.b + delta) > 1e-9
        || !crate::ausschnitt::only_target(&doc, &next, Some(21))
    {
        return Err("Die Geometrie im Testauftrag stimmt nicht.".into());
    }
    Ok(())
}
pub(super) struct Pending {
    pub key: Option<Key>,
    pub server:Option<super::anbieter::Provider>,
    pub model: netz::Model,
    pub rules: String,
    pub payload: String,
    pub request: String,
    pub source: Option<u32>,
    pub focus: bool,
    pub base: Doc,
    pub linked: bool,
    pub storey: usize,
    pub uid: String,
    pub context: Option<Snapshot>,
    pub group: Option<Scope>,
    pub marked: Vec<u32>,
}
fn focused(doc: &Doc, source: Option<u32>, focus: bool) -> Option<Doc> {
    source
        .filter(|_| focus)
        .map(|id| crate::ausschnitt::scope(doc, id))
}
pub(super) fn check_reply(
    doc: &Doc,
    source: Option<u32>,
    focus: bool,
    request: &str,
    reply: &str,
) -> Resultat<Vec<Op>> {
    if let Some(part) = focused(doc, source, focus) {
        let actions = crate::agent::check_online(&part, source, request, reply)?;
        crate::ausschnitt::expand(doc, &part, &actions)
    } else {
        crate::agent::check_online(doc, source, request, reply)
    }
}
impl Plan {
    pub(crate) fn stage_cloud(
        &mut self,
        context: Option<Snapshot>,
        group: Option<Scope>,
        request: String,
    ) -> Resultat<()> {
        if self.konto.showing()
            || self.konto.work.is_some()
            || self.konto.running()
            || self.job.is_some()
            || self.proposal.is_some()
        {
            return Err("Bitte zuerst den laufenden Auftrag beenden.".into());
        }
        let server=self.konto.endpoint_provider().cloned();
        let (key,model)=if let Some(provider)=&server{
            (None,netz::Model{slug:provider.model.clone(),name:provider.model.clone()})
        }else{
            if !self.konto.remote || self.konto.manual(){return Err("Unter KI und Konto ein Modell wählen und für die Planung aktivieren.".into())}
            let (key,m)=self.konto.verified().ok_or("Bitte zuerst das Modell in „KI und Konto“ prüfen.")?;
            (Some(key),m)
        };
        if request.chars().count() > 4000 || request.trim().is_empty() {
            return Err("Auftrag bitte auf 1 bis 4000 Zeichen begrenzen.".into());
        }
        let source = self.sel;
        let focus = self.focus_selection;
        let (rules, payload) = if let Some(g) = &group {
            g.online(&request)
        } else {
            let part = focused(&self.doc, source, focus);
            crate::agent::prepare_online(part.as_ref().unwrap_or(&self.doc), source, &request)?
        };
        let marked = if group.is_some() {
            self.highlighted().to_vec()
        } else {
            vec![]
        };
        self.konto.pending = Some(Pending {
            server,
            key,
            model,
            rules,
            payload,
            source,
            focus,
            request,
            context,
            group,
            marked,
            base: self.doc.clone(),
            linked: self.linked,
            storey: self.book.index(),
            uid: self.book.meta.uid.clone(),
        });
        Ok(())
    }
    pub(super) fn check_consent(&self, p: &Pending) -> Resultat<()> {
        if self.konto.manual() || self.konto.endpoint_provider()!=p.server.as_ref()
            || (p.server.is_none() && (!self.konto.remote || p.key.is_none() || self.konto.verified() != p.key.clone().map(|k|(k,p.model.clone()))))
            || self.konto.work.is_some()
            || self.konto.running()
            || self.job.is_some()
            || self.proposal.is_some()
            || self.doc != p.base
            || self.linked != p.linked
            || self.book.index() != p.storey
            || self.sel != p.source
            || self.focus_selection != p.focus
            || self.prompt.trim() != p.request
            || self.book.meta.uid != p.uid
            || p.context.as_ref().is_some_and(|s| !s.current(self))
            || p.group.is_some() != self.group_active()
            || (p.group.is_some() && self.highlighted().to_vec() != p.marked)
        {
            return Err(
                "Plan, Auftrag oder Konto geändert. Nichts gesendet. Bitte erneut prüfen.".into(),
            );
        }
        Ok(())
    }
    pub(super) fn send_confirmed(&mut self, c: &Context) -> Resultat<()> {
        let p = self.konto.pending.take().ok_or("Keine Freigabe offen.")?;
        self.check_consent(&p)?;
        let (tx, rx) = std::sync::mpsc::channel();
        self.job = Some(Job {
            context: p.context.map(|s| s.with_model(&p.model.name)),
            linked: p.linked,
            base: p.base.clone(),
            rx,
            request: p.request.clone(),
            source: p.source,
            since: Instant::now(),
        });
        self.anchor = None;
        self.dist.clear();
        self.notice = None;
        self.tool = Tool::Select;
        let cancel = Abbruch::default();
        self.konto.active = Some(cancel.clone());
        let ctx = c.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let answer=if let Some(provider)=p.server{
                    provider.ask(&p.rules,&p.payload,&cancel)?.text
                }else{
                    let token=sitzung::access(p.key.as_ref().ok_or("Konto fehlt.")?,&cancel)?;
                    netz::stream(&token,&p.model.slug,&p.rules,&p.payload,&cancel)?
                };
                cancel.check()?;
                if let Some(g) = p.group {
                    return g.parse(&answer).map(ResponsePlan::Selection);
                }
                check_reply(&p.base, p.source, p.focus, &p.request, &answer)
                    .map(ResponsePlan::Drawing)
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        Ok(())
    }
}
