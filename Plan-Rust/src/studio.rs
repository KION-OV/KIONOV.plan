use crate::{
    app::{find, Plan, Tool},
    assistenz,
    detail::*,
    kern::*,
    lokal::Backend,
    raeume,
};
use eframe::egui::*;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
    time::{Duration, Instant},
};
pub(crate) fn automatic_request(window: bool, level: usize) -> &'static str {
    if window {
        "Detailliere das geänderte Fenster. Leite aus Höhe und Wandaufbau eine Variante für Rahmenposition, Montagefuge und Überdämmung ab. Behalte die Wanddicke bei. Nenne einen projektspezifischen Prüfpunkt."
    } else if level > 0 {
        "Detailliere den Geschossdeckenrand. Schlage eine Variante für Estrich und Trittschall vor. Wanddicke und Betondicke beibehalten."
    } else {
        assistenz::WALL
    }
}
pub struct Work {
    pub id: u32,
    pub start: Instant,
    pub rx: Receiver<Result<Draft, String>>,
    pub original: Draft,
}
pub struct Studio {
    pub id: u32,
    pub open: bool,
    pub tab: u8,
    pub cut: Cut,
    pub zoom: f32,
    pub pan: Vec2,
    pub original: bool,
    pub command: String,
    pub voice: bool,
    pub drafts: BTreeMap<u32, Draft>,
    pub busy: Option<Work>,
    pub auto: bool,
    pub queue: VecDeque<u32>,
    pub briefs: BTreeMap<u32, Draft>,
    pub(crate) tickets: BTreeMap<u32, crate::auftraege::Ticket>,
    pub paused: bool,
    pub(crate) single: Option<u32>,
    pub(crate) superseded: bool,
    pub last: Instant,
    pub agenda: bool,
    pub stamps: bool,
    pub room_cache: Option<(Doc, Vec<raeume::Raum>)>,
    pub focus_field: usize,
    pub picked: Option<(usize, f32)>,
    pub numeric: Option<(usize, String, Pos2, bool)>,
}
impl Studio {
    pub fn new() -> Self {
        Self {
            id: 18,
            open: true,
            tab: 0,
            cut: Cut::Sill,
            zoom: 1.,
            pan: Vec2::ZERO,
            original: false,
            command: String::new(),
            voice: false,
            drafts: Default::default(),
            busy: None,
            auto: false,
            queue: Default::default(),
            briefs: Default::default(),
            tickets: Default::default(),
            paused: false,
            single: None,
            superseded: false,
            last: Instant::now(),
            agenda: false,
            stamps: true,
            room_cache: None,
            focus_field: 0,
            picked: None,
            numeric: None,
        }
    }
    pub fn clear_queue(&mut self) {
        self.queue.clear();
        self.briefs.clear();
        self.single = None;
        self.trim_tickets();
    }
    pub fn changed(&mut self, old: &Doc, d: &Doc) {
        self.queue
            .retain(|id| find(old, *id).is_none() || Basis::read(d, *id).is_some());
        self.briefs.retain(|id, _| self.queue.contains(id));
        if !self.auto {
            return;
        }
        let old_index: std::collections::HashMap<_, _> =
            old.items.iter().map(|i| (i.id, i)).collect();
        let windows: std::collections::HashSet<_> = d
            .items
            .iter()
            .filter(|i| i.kind == Kind::Window)
            .map(|i| i.host)
            .collect();
        for i in d.items.iter().filter(|i| {
            matches!(i.kind, Kind::Wall | Kind::Window) && old_index.get(&i.id).copied() != Some(i)
        }) {
            if i.kind == Kind::Wall && (i.thick < 0.165 || windows.contains(&i.id)) {
                continue;
            }
            if i.kind == Kind::Window {
                self.queue.retain(|id| {
                    *id != i.host
                        || self.briefs.contains_key(id)
                            && !self.tickets.get(id).is_some_and(|t| t.automatic)
                })
            }
            if !self.queue.contains(&i.id)
                && !self.drafts.contains_key(&i.id)
                && self.busy.as_ref().is_none_or(|x| x.id != i.id)
            {
                self.queue.push_back(i.id);
            }
        }
        self.last = Instant::now()
    }
    pub fn view(&mut self, cut: Cut) {
        self.picked = None;
        self.numeric = None;
        self.cut = cut;
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.focus_field = if cut.opening() {
            if cut == Cut::Sill {
                9
            } else {
                5
            }
        } else if cut == Cut::Base {
            16
        } else {
            14
        };
    }
}
impl Plan {
    pub fn open_detail(&mut self, id: u32) {
        if self.proposal.is_some() {
            self.note("Bitte zuerst den Grundrissvorschlag abschließen.", false);
            return;
        }
        let level = self.book.level(id);
        if self.book.index() != level && !self.switch_floor(level) {
            return;
        }
        let Some(b) = Basis::read(&self.doc, id) else {
            self.note("Wand oder Fenster im Grundriss wählen.", false);
            return;
        };
        self.tool(Tool::Select);
        self.select(Some(id));
        self.ng.id = id;
        self.ng.open = true;
        self.ng.original = false;
        self.ng.tab = if self.ng.drafts.contains_key(&id) {
            1
        } else {
            0
        };
        self.ng.agenda = false;
        self.ng.command.clear();
        self.ng.view(if b.window() {
            Cut::Sill
        } else if level > 0 {
            Cut::Slab
        } else {
            Cut::Base
        });
    }
    pub fn detail_link(&mut self) {
        let target = self
            .sel
            .filter(|id| Basis::read(&self.doc, *id).is_some())
            .or_else(|| Basis::read(&self.doc, self.ng.id).map(|b| b.id))
            .or_else(|| {
                self.doc
                    .items
                    .iter()
                    .find(|i| matches!(i.kind, Kind::Window | Kind::Wall))
                    .map(|i| i.id)
            });
        if let Some(id) = target {
            self.open_detail(id)
        } else {
            self.note("Zeichne zuerst eine Wand oder einen Raum.", false)
        }
    }
    pub fn enqueue_now(&mut self, c: &Context, id: u32, text: String) {
        self.enqueue_detail(c, id, text, None)
    }
    pub fn enqueue_detail(
        &mut self,
        c: &Context,
        id: u32,
        text: String,
        plate_order: Option<(f32, f32)>,
    ) {
        if self.job.is_some()
            || self.proposal.is_some()
            || self.ng.busy.is_some()
            || self.st.job.is_some()
            || self.out.job.is_some()
        {
            self.note("Der lokale Agent bearbeitet bereits einen Auftrag.", false);
            return;
        }
        if self.ng.queue.contains(&id) {
            self.note(
                "Dieses Bauteil ist bereits vorgemerkt. Den Auftrag unter Detailaufträge prüfen.",
                false,
            );
            return;
        }
        if self.ng.drafts.contains_key(&id) {
            self.note(
                "Dieser Entwurf ist noch offen. Erst prüfen oder verwerfen.",
                true,
            );
            return;
        }
        let Some(b) = Basis::read(self.book.plan(&self.doc, id), id) else {
            return;
        };
        if (Spec::for_wall(b.thickness).total() - b.thickness).abs() > 0.05
            && !self.book.walls.contains_key(&b.wall)
        {
            self.note(
                "Für diese Wandstärke zuerst einen eigenen Schichtaufbau festlegen.",
                true,
            );
            return;
        }
        let mut d = Draft::new(&self.book, b);
        d.plate_order = plate_order;
        d.ai = true;
        d.request = if let Some((x, y)) = plate_order {
            self.plate_request(id, x, y)
        } else if text.trim().is_empty() {
            if d.base.window() {
                assistenz::WINDOW
            } else {
                assistenz::WALL
            }
            .to_string()
        } else {
            text.trim().chars().take(1700).collect()
        };
        let (tx, rx) = mpsc::channel();
        let (ready, out) = mpsc::sync_channel(1);
        let progress = self.ng.tickets.entry(id).or_default();
        progress.attempts = progress.attempts.saturating_add(1);
        self.ng.superseded = false;
        self.ng.busy = Some(Work {
            id,
            start: Instant::now(),
            rx,
            original: d.clone(),
        });
        self.ng.queue.retain(|v| *v != id);
        self.ng.briefs.remove(&id);
        self.loading = Some(out);
        self.notice = None;
        let ctx = c.clone();
        let server = self.server.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let backend = if let Some(b) = server {
                    b
                } else {
                    let b = Arc::new(Backend::launch()?);
                    ready.send(b.clone()).map_err(|_| "Auftrag abgebrochen.")?;
                    b
                };
                let (port, model) = backend.connection();
                drop(backend);
                assistenz::request(port, &model, &d)
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    pub fn watch_details(&mut self, c: &Context) {
        if self.ng.open && Basis::read(&self.doc, self.ng.id).is_none() {
            self.ng.open = false
        }
        if let Some(work) = &self.ng.busy {
            c.request_repaint_after(Duration::from_millis(330));
            let r = match work.rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Disconnected) => Err(crate::auftraege::INTERRUPTED.into()),
                _ => return,
            };
            let work = self.ng.busy.take().unwrap();
            if self.ng.superseded {
                self.ng.superseded = false;
                self.note("Die spätere KI-Antwort wurde verworfen. Deine manuelle Bearbeitung bleibt erhalten.",false);
                c.request_repaint();
                return;
            }
            let mut draft = match r {
                Ok(d) => d,
                Err(error) => {
                    let mut draft = work.original;
                    draft.error = if error.is_empty() {
                        "Der lokale Auftrag wurde unterbrochen.".into()
                    } else {
                        error
                    };
                    self.ng.paused = !self.ng.queue.is_empty();
                    draft
                }
            };
            let id = draft.base.id;
            if !draft.fresh(&self.doc, &self.book) {
                draft.error =
                    "Die Wandgruppe hat sich geändert. Erneut auf aktuellem Stand ausarbeiten."
                        .into()
            }
            if Basis::read(self.book.plan(&self.doc, id), id).is_none() {
                self.note(
                    "Detailauftrag beendet. Das zugehörige Bauteil wurde entfernt.",
                    false,
                )
            } else {
                let title = draft.base.title();
                let failed = !draft.error.is_empty();
                if self.ng.drafts.contains_key(&id) {
                    self.note("Dein manueller Entwurf bleibt bestehen. Den parallelen Vorschlag habe ich nicht eingespielt.",false)
                } else {
                    self.ng.drafts.insert(id, draft);
                    if self.ng.open && self.ng.id == id {
                        self.ng.tab = 1;
                        self.ng.original = false
                    }
                    if failed {
                        self.note(
                            format!("{title}   ·   Rückfrage in der Detailprüfung"),
                            true,
                        )
                    } else {
                        self.note(
                            format!("{title}   ·   Detailvorschlag ist zur Prüfung bereit."),
                            false,
                        )
                    }
                }
            }
        }
        if self.ng.busy.is_none()
            && self.out.job.is_none()
            && self.st.job.is_none()
            && self.job.is_none()
            && self.proposal.is_none()
            && !self.ng.queue.is_empty()
            && (!self.ng.paused
                || self
                    .ng
                    .single
                    .is_some_and(|id| self.ng.queue.front() == Some(&id)))
        {
            if self.ng.last.elapsed() < Duration::from_secs(2) {
                c.request_repaint_after(Duration::from_millis(360))
            } else if let Some(id) = self.ng.queue.pop_front() {
                self.ng.single = None;
                if self.ng.queue.is_empty() {
                    self.ng.paused = false;
                }
                let brief = self.ng.briefs.remove(&id);
                if !self.ng.drafts.contains_key(&id) {
                    if let Some(mut d) = brief {
                        if d.fresh(&self.doc, &self.book) {
                            self.enqueue_detail(c, id, d.request.clone(), d.plate_order);
                            if self.ng.busy.is_none() {
                                d.error="Der Auftrag konnte nicht starten. Bitte Wandaufbau und Bauteil prüfen.".into();
                                self.ng.drafts.insert(id, d);
                                self.ng.paused = !self.ng.queue.is_empty();
                            }
                        } else {
                            d.error="Vor dem Start hat sich die Baugruppe geändert. Bitte den Auftrag auf dem aktuellen Stand neu starten.".into();
                            self.ng.drafts.insert(id, d);
                            self.note("Geänderte Baugruppe. Prüfe den Auftrag im Detail.", true);
                        }
                    } else {
                        let text = automatic_request(
                            find(self.book.plan(&self.doc, id), id)
                                .is_some_and(|i| i.kind == Kind::Window),
                            self.book.level(id),
                        );
                        self.enqueue_now(c, id, text.to_owned());
                    }
                }
                c.request_repaint();
            }
        }
    }
    pub fn cancel_detail(&mut self) {
        if let Some(work) = self.ng.busy.take() {
            self.ng.interrupted(work.original);
            self.server = None;
            self.loading = None;
            self.note(
                "Detailauftrag abgebrochen. Ein erneuter Start ist in der Prüfung möglich.",
                false,
            );
        }
    }
    pub fn approve_detail(&mut self, id: u32) -> bool {
        if self.proposal.is_some() {
            return false;
        }
        let Some(pr) = self.ng.drafts.get(&id) else {
            return false;
        };
        match pr.checked(&self.doc, &self.book) {
            Ok((doc, book)) => {
                if let Err(e) = self.try_commit_all(doc, book, false) {
                    self.note(e, true);
                    return false;
                }
                self.ng.forget(id);
                self.ng.original = false;
                self.ng.tab = 2;
                self.ng.command.clear();
                self.select(Some(id));
                self.note(
                    "Konstruktionsstand übernommen. Strg+Z nimmt die Änderung zurück.",
                    false,
                );
                true
            }
            Err(e) => {
                self.note(e, true);
                false
            }
        }
    }
    pub fn edit_spec(&mut self, base: &Basis, s: Spec) {
        if self.ng.busy.as_ref().is_some_and(|w| w.id == base.id) {
            self.ng.superseded = true;
        }
        if self.ng.queue.contains(&base.id) {
            self.ng.queue.retain(|v| *v != base.id);
            self.ng.briefs.remove(&base.id);
            if self.ng.single == Some(base.id) {
                self.ng.single = None;
            }
            if self.ng.queue.is_empty() {
                self.ng.paused = false;
            }
        }
        let d = self
            .ng
            .drafts
            .entry(base.id)
            .or_insert_with(|| Draft::new(&self.book, base.clone()));
        if d.ai && d.suggested.is_none() {
            d.suggested = Some(d.spec.clone());
        }
        d.spec = s;
        d.edited = true;
        self.ng.original = false;
    }
    pub fn manual_detail(&self) -> Option<(Basis, Spec, String)> {
        let b = Basis::read(&self.doc, self.ng.id)?;
        let s = self.book.spec(&b);
        if let Some(p) = self.ng.drafts.get(&b.id).filter(|_| !self.ng.original) {
            if p.checked(&self.doc, &self.book).is_err() {
                return None;
            }
            return Some((b, p.spec.clone(), "Vorschlag · ungeprüft".to_owned()));
        }
        if s.validate(&b).is_err() || (s.total() - b.thickness).abs() > 0.01 {
            return None;
        }
        let status = if self.book.walls.contains_key(&b.wall)
            && (!b.window() || self.book.windows.contains_key(&b.id))
        {
            "Modellstand"
        } else {
            "Vorlage"
        };
        Some((b, s, status.into()))
    }
    pub fn export_cuts(&mut self) {
        let Some((mut b, s, state)) = self.manual_detail() else {
            self.note("Aufbau und Geometrie vor der Ausgabe abgleichen.", true);
            return;
        };
        self.book.locate(&mut b);
        if self.book.index() > 0 {
            let current = self.book.spec(&b);
            if let Some(ff) = &mut b.ff {
                *ff += s.floor() - current.floor()
            }
        }
        let cuts = self.book.menus(&b);
        let data = crate::papier::sheet(
            &format!(
                "{} · {}",
                self.title,
                self.book.level_name(self.book.index())
            ),
            &b,
            &s,
            &state,
            &cuts,
        );
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Detailserie", &["svg"])
            .set_file_name(format!("{} - {} - Anschlüsse.svg", self.title, b.code()))
            .save_file()
        {
            match crate::dateien::publish(&path, data.as_bytes(), |_| Ok(())) {
                Ok(_) => self.note("Detailserie als SVG gespeichert.", false),
                Err(e) => self.note(e.to_string(), true),
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn trial() -> (Doc, Book, Draft) {
        let d = crate::beispiel::haus();
        let book = Book::default();
        let mut draft = Draft::new(&book, Basis::read(&d, 18).unwrap());
        draft.spec.insulation = 180.;
        draft.spec.slope = 8.;
        (d, book, draft)
    }
    #[test]
    fn keeps_unrelated_work_and_updates_hosted_siblings() {
        let (d, book, pr) = trial();
        let d = kern_change(&d, 31);
        let (next, state) = pr.checked(&d, &book).unwrap();
        assert_eq!(find(&d, 31), find(&next, 31));
        for id in [6, 18, 19] {
            assert_eq!(find(&next, id).unwrap().thick, 0.38)
        }
        let s = state.spec(&Basis::read(&next, 19).unwrap());
        assert_eq!(s.insulation, 180.);
        assert_eq!(s.slope, 5.);
        assert_eq!(
            decode(encode(&next, &state).as_bytes()).unwrap(),
            (next, state)
        );
    }
    fn kern_change(d: &Doc, id: u32) -> Doc {
        crate::kern::apply(
            d,
            &[Op::Move {
                id,
                dx: 0.1,
                dy: 0.,
            }],
        )
        .unwrap()
    }
    #[test]
    fn conflict_never_overwrites_wall() {
        let (d, book, pr) = trial();
        assert!(pr.checked(&kern_change(&d, 6), &book).is_err());
        let mut different = book.clone();
        different.store(&pr.base, &pr.spec);
        assert!(pr.checked(&d, &different).is_err());
    }
    #[test]
    fn undo_detail_alone() {
        let c = Context::default();
        let mut p = Plan::new(&c);
        let (d, b, mut x) = trial();
        x.spec.insulation = 160.;
        p.ng.drafts.insert(18, x);
        assert!(p.approve_detail(18));
        assert_ne!(p.book, b);
        assert_eq!(p.doc, d);
        p.history(false);
        assert_eq!(p.book, b);
        p.history(true);
        assert_eq!(p.book.history.len(), 1);
    }
    #[test]
    fn linked_changes_auto_schedule() {
        let mut ng = Studio::new();
        ng.auto = true;
        let d = crate::beispiel::haus();
        ng.changed(&d, &kern_change(&d, 6));
        assert_eq!(ng.queue, [18, 19]);
    }
    #[test]
    fn compatibility() {
        let d = crate::beispiel::haus();
        assert_eq!(
            decode(&serde_json::to_vec(&d).unwrap()).unwrap(),
            (d, Book::default())
        );
    }
}
