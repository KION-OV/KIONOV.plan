//! Offene Detailarbeit gehört ausschließlich in die Wiederherstellung.
//! Kein Prozess, Kanal oder automatischer Start wird serialisiert.
use crate::{
    app::Plan,
    detail::{Basis, Book, Draft, Spec, FIELDS},
    gebaeude::Plate,
    studio::Studio,
    treppe::Stair,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const GROUP: usize = 16;
const CANCELLED: &str = "Auftrag abgebrochen. Zum Fortsetzen bitte neu starten.";
pub(crate) const INTERRUPTED: &str =
    "Beim Beenden unterbrochen. Der Auftrag wurde nicht automatisch gestartet.";
const CONFLICT: &str =
    "Bauteil oder Anschluss hat sich geändert. Den aktuellen Stand erneut prüfen.";

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Status {
    Waiting,
    Running,
    Ready,
    Edited,
    Failed,
    Cancelled,
    Interrupted,
    Conflict,
}

// Eine sichere Kopie des tatsächlichen Ausgangsstands, ohne das übrige Gebäude,
// die gesamte Historie oder eine vom Leser zu interpretierende Modellstruktur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    basis: Basis,
    ids: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    feet: BTreeMap<u32, crate::platte::boden::Foot>,
    walls: BTreeMap<u32, Spec>,
    windows: BTreeMap<u32, Spec>,
    floor: Option<(usize, f64, f64, Plate, Vec<Stair>)>,
    was: Spec,
}
impl Source {
    fn of(d: &Draft) -> Self {
        Self {
            basis: d.base.clone(),
            ids: d
                .base
                .members
                .iter()
                .map(|m| d.cache.identity.part("item", m.id))
                .collect(),
            feet: d.cache.feet.clone(),
            walls: d.cache.walls.clone(),
            windows: d.cache.windows.clone(),
            floor: d
                .reference
                .as_ref()
                .map(|r| (r.ix, r.ff, r.height, r.plate.clone(), r.stairs.clone())),
            was: d.was.clone(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Ticket {
    pub group: usize,
    pub attempts: u32,
    pub automatic: bool,
    stale: Option<Box<Source>>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    status: Status,
    group: usize,
    attempts: u32,
    automatic: bool,
    last_approval: Option<u64>,
    source: Source,
    spec: Spec,
    suggested: Option<Spec>,
    ai: bool,
    edited: bool,
    request: String,
    reason: String,
    check: String,
    error: String,
    plate_order: Option<(f32, f32)>,
}
fn last(book: &Book, id: u32) -> Option<u64> {
    book.history
        .iter()
        .rev()
        .find(|n| n.id == id)
        .map(|n| n.index)
}
impl Entry {
    fn capture(p: &Plan, d: &Draft, status: Status) -> Self {
        let id = d.base.id;
        let t = p.ng.tickets.get(&id);
        Self {
            status,
            group: t.map_or(0, |t| t.group),
            attempts: t.map_or(u32::from(status == Status::Running), |t| t.attempts),
            automatic: t.is_some_and(|t| t.automatic),
            last_approval: last(&p.book, id),
            source: t
                .and_then(|t| t.stale.as_deref())
                .cloned()
                .unwrap_or_else(|| Source::of(d)),
            spec: d.spec.clone(),
            suggested: d.suggested.clone(),
            ai: d.ai,
            edited: d.edited,
            request: d.request.clone(),
            reason: d.reason.clone(),
            check: d.check.clone(),
            error: d.error.clone(),
            plate_order: d.plate_order,
        }
    }
    fn safe(&self) -> bool {
        self.source.basis.id != 0
            && self.source.basis.members.len() <= 20_000
            && self.source.ids.len() == self.source.basis.members.len()
            && self.spec.range().is_ok()
            && self.source.was.range().is_ok()
            && self.suggested.as_ref().is_none_or(|s| s.range().is_ok())
            && self
                .plate_order
                .is_none_or(|(a, b)| (10.0..=100.0).contains(&a) && (35.0..=100.0).contains(&b))
            && self.request.chars().count() <= 1700
            && [&self.reason, &self.check, &self.error]
                .iter()
                .all(|s| s.len() <= 16_384)
            && self.group <= 160_000
            && (self.status != Status::Waiting && self.status != Status::Running
                || self.ai && !self.edited && self.error.is_empty() && self.spec == self.source.was)
    }
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    project: String,
    jobs: Vec<Entry>,
    paused: bool,
    selected: BTreeSet<u32>,
}
impl Snapshot {
    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }
    pub fn capture(p: &Plan) -> Self {
        if p.ng.drafts.is_empty() && p.ng.busy.is_none() && p.ng.queue.is_empty() {
            return Self::default();
        }
        let mut jobs = Vec::new();
        let mut seen = BTreeSet::new();
        // Eine Korrektur des Menschen überlebt auch dann, wenn noch eine
        // ältere Antwort für genau dasselbe Fenster unterwegs ist.
        for (&id, d) in &p.ng.drafts {
            if seen.insert(id) {
                jobs.push(Entry::capture(p, d, p.detail_state(id, d)));
            }
        }
        if let Some(w) = &p.ng.busy {
            if !p.ng.superseded && seen.insert(w.id) {
                jobs.push(Entry::capture(p, &w.original, Status::Running));
            }
        }
        for &id in &p.ng.queue {
            if !seen.insert(id) {
                continue;
            }
            if let Some(d) = p.ng.briefs.get(&id) {
                jobs.push(Entry::capture(p, d, Status::Waiting));
            } else if let Some(b) = Basis::read(p.book.plan(&p.doc, id), id) {
                let mut d = Draft::new(&p.book, b);
                d.ai = true;
                let mut e = Entry::capture(p, &d, Status::Waiting);
                e.automatic = true;
                jobs.push(e);
            }
        }
        if jobs.is_empty() {
            return Self::default();
        }
        Self {
            project: p.book.meta.uid.clone(),
            jobs,
            paused: p.ng.paused,
            selected: p.campaign.chosen.intersection(&seen).copied().collect(),
        }
    }
    pub fn restore(self, p: &mut Plan) {
        if self.is_empty() {
            return;
        }
        if self.project.is_empty() || self.project != p.book.meta.uid || self.jobs.len() > 160_000 {
            p.note(
                "Die Detailaufträge passen nicht zum wiederhergestellten Projekt.",
                true,
            );
            return;
        }
        // Nie den serialisierten Zustand 'läuft' übernehmen. Ein laufender
        // Auftrag bleibt als ausdrücklich neu zu startender Entwurf erhalten.
        if p.ng.busy.is_some() {
            p.cancel_detail();
        }
        p.ng.auto = false;
        p.ng.paused = true;
        p.ng.single = None;
        p.ng.superseded = false;
        let mut omitted = 0usize;
        let mut seen = BTreeSet::new();
        let mut duplicates = BTreeSet::new();
        for e in &self.jobs {
            if !seen.insert(e.source.basis.id) {
                duplicates.insert(e.source.basis.id);
            }
        }
        for e in self.jobs {
            let id = e.source.basis.id;
            if !e.safe()
                || duplicates.contains(&id)
                || p.ng.drafts.contains_key(&id)
                || p.ng.queue.contains(&id)
            {
                omitted += 1;
                continue;
            }
            let Some(b) = Basis::read(p.book.plan(&p.doc, id), id) else {
                omitted += 1;
                continue;
            };
            if b.window() != e.source.basis.window() {
                omitted += 1;
                continue;
            }
            let latest = last(&p.book, id);
            if latest != e.last_approval
                && p.book
                    .history
                    .iter()
                    .rev()
                    .find(|n| n.id == id)
                    .is_some_and(|n| {
                        n.source == e.source.basis && n.after == e.spec && n.request == e.request
                    })
            {
                omitted += 1;
                continue;
            }
            // Nur aus dem geprüften Projekt rekonstruierte Geometrie im
            // Zeichenbereich verwenden. Die alte Quelle dient dem Vergleich.
            let mut d = Draft::new(&p.book, b);
            let stale = e.status == Status::Conflict
                || latest != e.last_approval
                || Source::of(&d) != e.source;
            d.ai = e.ai;
            d.edited = e.edited;
            d.spec = e.spec;
            d.suggested = e.suggested;
            d.request = e.request;
            d.reason = e.reason;
            d.check = e.check;
            d.plate_order = e.plate_order;
            d.error = if stale {
                CONFLICT.into()
            } else {
                match e.status {
                    Status::Running | Status::Interrupted => INTERRUPTED.into(),
                    Status::Cancelled => CANCELLED.into(),
                    Status::Failed if e.error.is_empty() => "Auftrag ohne gültige Antwort.".into(),
                    _ => e.error,
                }
            };
            if stale {
                d.was = e.source.was.clone();
            }
            let waiting = !stale && e.status == Status::Waiting;
            p.ng.tickets.insert(
                id,
                Ticket {
                    group: e.group,
                    attempts: e.attempts,
                    automatic: e.automatic,
                    stale: stale.then(|| Box::new(e.source)),
                },
            );
            if waiting {
                p.ng.queue.push_back(id);
                p.ng.briefs.insert(id, d);
            } else {
                p.ng.drafts.insert(id, d);
            }
        }
        p.ng.paused = !p.ng.queue.is_empty();
        p.campaign.chosen = self
            .selected
            .into_iter()
            .filter(|id| p.ng.drafts.contains_key(id) || p.ng.queue.contains(id))
            .collect();
        p.campaign.review = !p.campaign.chosen.is_empty();
        p.ng.agenda = !p.ng.queue.is_empty() || !p.ng.drafts.is_empty();
        if omitted > 0 {
            p.note(format!("{omitted} Detailaufträge ausgelassen. Zuordnung, Ausgangsdaten oder Freigabestand prüfen."),true);
        }
    }
}

impl Studio {
    pub(crate) fn group_of(&self, id: u32) -> usize {
        self.tickets.get(&id).map_or(0, |t| t.group)
    }
    pub(crate) fn assign_groups(&mut self, ids: &[u32], automatic: bool) {
        let start = self
            .tickets
            .values()
            .map(|t| t.group)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        for (i, &id) in ids.iter().enumerate() {
            self.tickets.insert(
                id,
                Ticket {
                    group: start.saturating_add(i / GROUP),
                    automatic,
                    ..Default::default()
                },
            );
        }
    }
    pub(crate) fn forget(&mut self, id: u32) {
        if self.single == Some(id) {
            self.single = None;
        }
        self.drafts.remove(&id);
        self.briefs.remove(&id);
        self.queue.retain(|v| *v != id);
        self.tickets.remove(&id);
        if self.queue.is_empty() {
            self.paused = false;
        }
    }
    pub(crate) fn stop_automatic(&mut self) {
        self.queue.retain(|id| {
            self.briefs.contains_key(id) && !self.tickets.get(id).is_some_and(|t| t.automatic)
        });
        self.briefs.retain(|id, _| self.queue.contains(id));
        self.trim_tickets();
    }
    pub(crate) fn trim_tickets(&mut self) {
        self.tickets.retain(|id, _| {
            self.drafts.contains_key(id)
                || self.briefs.contains_key(id)
                || self.queue.contains(id)
                || self.busy.as_ref().is_some_and(|w| w.id == *id)
        });
        if self.queue.is_empty() {
            self.paused = false;
        }
    }
    pub(crate) fn interrupted(&mut self, mut d: Draft) {
        let id = d.base.id;
        if !self.superseded && !self.drafts.contains_key(&id) {
            d.error = CANCELLED.into();
            self.drafts.insert(id, d);
        }
        self.superseded = false;
        self.paused = !self.queue.is_empty();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        detail::{decode, encode},
        gebaeude::House,
        kern::{Kind, Op},
        studio::Work,
    };
    use eframe::egui::Context;
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };

    fn plan() -> Plan {
        let mut p = Plan::new(&Context::default());
        p.ng.auto = false;
        p
    }
    fn draft(p: &Plan, id: u32) -> Draft {
        let mut d = Draft::new(&p.book, Basis::read(p.book.plan(&p.doc, id), id).unwrap());
        d.ai = true;
        d.request = "Fensterbank neu bemessen.".into();
        d
    }
    fn running(p: &mut Plan, id: u32) -> mpsc::Sender<Result<Draft, String>> {
        let (tx, rx) = mpsc::channel();
        let original = draft(p, id);
        p.ng.busy = Some(Work {
            id,
            rx,
            start: Instant::now(),
            original,
        });
        tx
    }
    fn restart(p: &Plan) -> Plan {
        let json = serde_json::to_vec(&Snapshot::capture(p)).unwrap();
        let tasks: Snapshot = serde_json::from_slice(&json).unwrap();
        let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
        let mut out = plan();
        out.load_project(d, b, "Wiederanlauf");
        tasks.restore(&mut out);
        out
    }
    fn add_change(p: &mut Plan, id: u32) {
        let mut d = draft(p, id);
        d.spec.projection = 59.;
        d.suggested = Some(d.spec.clone());
        d.reason = "Geänderter Überstand.".into();
        d.check = "Gefälle kontrollieren.".into();
        p.ng.drafts.insert(id, d);
    }
    #[test]
    fn running_job_returns_interrupted_and_requires_an_explicit_restart() {
        let mut p = plan();
        let _sender = running(&mut p, 18);
        p.campaign.chosen.insert(21);
        p.stage_group(true).unwrap();
        let mut restored = restart(&p);
        assert_eq!(restored.job_label(18), "Unterbrochen");
        assert_eq!(restored.job_label(21), "Pausiert");
        assert_eq!(restored.ng.queue, [21]);
        restored.ng.last = Instant::now() - Duration::from_secs(8);
        restored.watch_details(&Context::default());
        assert!(
            restored.ng.busy.is_none() && restored.loading.is_none() && restored.server.is_none()
        );
        assert!(!restored.approve_detail(18));
        restored.restart_detail(18).unwrap();
        assert_eq!(restored.ng.queue, [18, 21]);
        assert!(restored.restart_detail(18).is_err());
        let again = restart(&restored);
        assert_eq!(again.ng.queue, [18, 21]);
        assert!(again.ng.paused && again.ng.single.is_none());
    }
    #[test]
    fn stopped_channel_and_cancel_do_not_advance_the_next_job() {
        let mut p = plan();
        drop(running(&mut p, 18));
        p.campaign.chosen.insert(21);
        p.stage_group(true).unwrap();
        p.ng.last = Instant::now() - Duration::from_secs(4);
        p.watch_details(&Context::default());
        assert!(p.ng.paused && p.ng.busy.is_none());
        assert_eq!(p.job_label(18), "Unterbrochen");
        let mut other = plan();
        let _sender = running(&mut other, 18);
        other.cancel_detail();
        let mut r = restart(&other);
        assert_eq!(r.job_label(18), "Abgebrochen");
        assert!(!r.approve_detail(18));
        assert_eq!(r.ng.drafts[&18].request, "Fensterbank neu bemessen.");
    }
    #[test]
    fn corrected_and_unmodified_results_survive_and_are_not_project_data() {
        let mut p = plan();
        let original = encode(&p.doc, &p.book);
        add_change(&mut p, 18);
        add_change(&mut p, 21);
        let first = Snapshot::capture(&p);
        let d = p.ng.drafts[&18].clone();
        let mut s = d.spec.clone();
        s.slope = 8.;
        p.edit_spec(&d.base, s);
        assert_ne!(first, Snapshot::capture(&p));
        assert_eq!(original, encode(&p.doc, &p.book));
        let r = restart(&p);
        assert_eq!(r.job_label(18), "Korrigiert");
        assert_eq!(r.job_label(21), "Zur Prüfung");
        assert_eq!(r.ng.drafts[&18].suggested, Some(d.spec));
        assert_eq!(r.ng.drafts[&18].spec.slope, 8.);
        assert!(r.ng.drafts[&18].checked(&r.doc, &r.book).is_ok());
        assert_eq!(r.ng.drafts[&21].reason, p.ng.drafts[&21].reason);
        assert_eq!(r.book, p.book);
    }
    #[test]
    fn late_answer_is_ignored_even_after_manual_acceptance() {
        let mut p = plan();
        let tx = running(&mut p, 18);
        let answer = draft(&p, 18);
        let mut manual = answer.was.clone();
        manual.projection = 63.;
        p.edit_spec(&answer.base, manual);
        assert_eq!(Snapshot::capture(&p).jobs.len(), 1);
        assert!(p.approve_detail(18));
        assert!(Snapshot::capture(&p).is_empty());
        tx.send(Ok(answer)).unwrap();
        p.watch_details(&Context::default());
        assert_eq!(p.book.history.len(), 1);
        assert_eq!(p.book.windows[&18].projection, 63.);
        assert!(p.ng.drafts.is_empty());
    }
    #[test]
    fn replay_after_acceptance_never_approves_twice() {
        let mut p = plan();
        add_change(&mut p, 18);
        let before = Snapshot::capture(&p);
        assert!(p.approve_detail(18));
        before.restore(&mut p);
        assert!(!p.approve_detail(18));
        assert!(p.ng.drafts.is_empty());
        assert_eq!(p.book.history.len(), 1);
    }
    #[test]
    fn conflict_retains_manual_delta_and_requires_recheck() {
        let mut p = plan();
        add_change(&mut p, 18);
        let old = p.ng.drafts[&18].clone();
        let mut s = old.spec.clone();
        s.slope = 7.5;
        p.edit_spec(&old.base, s);
        let snap = Snapshot::capture(&p);
        p.ng.drafts.clear();
        let mut item = crate::app::find(&p.doc, 18).unwrap().clone();
        item.sill = 1.05;
        assert!(p.execute(&[Op::Set { item }]));
        snap.restore(&mut p);
        assert_eq!(p.job_label(18), "Konflikt");
        assert!(!p.approve_detail(18));
        let mut p = restart(&p);
        assert_eq!(p.job_label(18), "Konflikt");
        p.restart_detail(18).unwrap();
        assert!(p.ng.busy.is_none() && p.ng.queue.is_empty());
        assert_eq!(p.ng.drafts[&18].spec.slope, 7.5);
        assert_eq!(p.ng.drafts[&18].base.sill, 1050.);
        assert!(p.approve_detail(18));
    }
    #[test]
    fn duplicates_invalid_values_and_changed_project_never_start_jobs() {
        let mut p = plan();
        add_change(&mut p, 18);
        let valid = Snapshot::capture(&p);
        p.ng.drafts.clear();
        let mut duplicate = valid.clone();
        duplicate.jobs.push(duplicate.jobs[0].clone());
        duplicate.restore(&mut p);
        let mut invalid = valid.clone();
        invalid.jobs[0].spec.frame = -9.;
        invalid.restore(&mut p);
        p.book.meta.uid.push_str("-anderes-projekt");
        valid.restore(&mut p);
        assert!(Snapshot::capture(&p).is_empty());
        assert!(p.ng.busy.is_none() && p.ng.queue.is_empty());
    }
    #[test]
    fn twenty_one_windows_are_grouped_and_remain_atomic() {
        let mut p = plan();
        let mut h = House::new(&p.doc).unwrap();
        h.add(&p.doc, true).unwrap();
        h.add(&p.doc, true).unwrap();
        let ids: BTreeSet<_> = (0..3)
            .flat_map(|i| h.doc(&p.doc, i).items.iter())
            .filter(|w| w.kind == Kind::Window)
            .map(|w| w.id)
            .collect();
        assert_eq!(ids.len(), 21);
        p.book.house = Some(h);
        p.campaign.chosen = ids;
        p.stage_group(true).unwrap();
        assert_eq!(p.ng.queue.len(), 21);
        let mut p = restart(&p);
        assert_eq!(p.ng.queue.len(), 21);
        assert!(p.ng.paused);
        assert_eq!(
            p.ng.queue
                .iter()
                .filter(|&&id| p.ng.group_of(id) == 1)
                .count(),
            16
        );
        assert_eq!(
            p.ng.queue
                .iter()
                .filter(|&&id| p.ng.group_of(id) == 2)
                .count(),
            5
        );
        p.ng.clear_queue();
        p.stage_group(false).unwrap();
        let mut p = restart(&p);
        assert_eq!(p.ng.drafts.len(), 21);
        p.take_group().unwrap();
        assert_eq!(p.book.history.len(), 21);
        assert!(p.take_group().is_err());
        assert!(Snapshot::capture(&p).is_empty());
        p.history(false);
        assert!(p.book.history.is_empty());
    }
}
impl Plan {
    fn detail_state(&self, id: u32, d: &Draft) -> Status {
        if !d.fresh(&self.doc, &self.book)
            || self.ng.tickets.get(&id).is_some_and(|t| t.stale.is_some())
        {
            Status::Conflict
        } else if d.error == CANCELLED {
            Status::Cancelled
        } else if d.error == INTERRUPTED {
            Status::Interrupted
        } else if !d.error.is_empty() {
            Status::Failed
        } else if d.edited {
            Status::Edited
        } else {
            Status::Ready
        }
    }
    pub(crate) fn job_label(&self, id: u32) -> &'static str {
        if let Some(d) = self.ng.drafts.get(&id) {
            match self.detail_state(id, d) {
                Status::Conflict => "Konflikt",
                Status::Failed => "Fehler",
                Status::Cancelled => "Abgebrochen",
                Status::Interrupted => "Unterbrochen",
                Status::Edited if d.ai => "Korrigiert",
                Status::Edited => "Manuell",
                _ => "Zur Prüfung",
            }
        } else if self.ng.busy.as_ref().is_some_and(|w| w.id == id) {
            "Läuft"
        } else if self.ng.paused {
            "Pausiert"
        } else {
            "Wartet"
        }
    }
    pub(crate) fn restart_detail(&mut self, id: u32) -> Result<(), String> {
        let old = self
            .ng
            .drafts
            .get(&id)
            .ok_or("Der Auftrag ist nicht mehr offen.")?;
        if old.error.is_empty() && old.fresh(&self.doc, &self.book) {
            return Err("Dieser Entwurf ist bereits zur Prüfung bereit.".into());
        }
        let b =
            Basis::read(self.book.plan(&self.doc, id), id).ok_or("Das Bauteil wurde entfernt.")?;
        let mut draft = Draft::new(&self.book, b);
        let source = self
            .ng
            .tickets
            .get(&id)
            .and_then(|t| t.stale.as_deref())
            .cloned()
            .unwrap_or_else(|| Source::of(old));
        let token = source
            .basis
            .members
            .iter()
            .position(|m| m.id == id)
            .and_then(|i| source.ids.get(i));
        if token != Some(&self.book.identity.part("item", id))
            || source.basis.window() != draft.base.window()
        {
            return Err("Diese Nummer gehört jetzt zu einem anderen Bauteil. Bitte einen eigenen Auftrag anlegen.".into());
        }
        draft.request = old.request.clone();
        draft.plate_order = old.plate_order;
        draft.ai = old.ai;
        let manual = old.edited || !old.ai;
        if manual {
            // Nur tatsächlich geänderte Felder mitnehmen. Neuere Änderungen
            // an anderen Parametern der Wandgruppe bleiben bestehen.
            for i in 0..FIELDS.len() {
                if old.was.get(i) != old.spec.get(i)
                    || old
                        .suggested
                        .as_ref()
                        .is_some_and(|s| s.get(i) != old.spec.get(i))
                {
                    *draft.spec.value(i) = old.spec.get(i)
                }
            }
            if old.was.wood != old.spec.wood
                || old
                    .suggested
                    .as_ref()
                    .is_some_and(|s| s.wood != old.spec.wood)
            {
                draft.spec.wood = old.spec.wood
            }
            if old.was.material() != old.spec.material()
                || old
                    .suggested
                    .as_ref()
                    .is_some_and(|s| s.material() != old.spec.material())
            {
                draft.spec.assign_material(old.spec.material())
            }
            draft.edited = true;
            draft.reason = old.reason.clone();
            draft.check = old.check.clone();
            draft.suggested = old.suggested.clone();
            draft.spec.validate(&draft.base)?;
        }
        if let Some(t) = self.ng.tickets.get_mut(&id) {
            t.stale = None;
            t.automatic = false;
        }
        if manual {
            self.ng.drafts.insert(id, draft);
        } else {
            self.ng.drafts.remove(&id);
            self.ng.briefs.insert(id, draft);
            self.ng.queue.push_front(id);
            self.ng.last = std::time::Instant::now() - std::time::Duration::from_secs(3);
            // Ein bewusster Einzelstart gibt keine weitere pausierte Serie frei.
            self.ng.single = Some(id);
        }
        self.ng.original = false;
        Ok(())
    }
}
