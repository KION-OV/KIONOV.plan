//! Varianten ändern nur automatisch aufgestellte Stücke. Die Objektkennung bleibt erhalten.
use super::{
    wege::{Grid, Paths},
    *,
};
use eframe::egui::Context;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
    Arc,
};

pub(crate) struct Job {
    rx: Receiver<Result<Box<Comparison>, String>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
}
impl Job {
    pub fn start(p: &Plan, key: Option<String>, width: u16, c: &Context) -> Result<Self, String> {
        let epoch = p.revision.epoch();
        let book = p.book.clone();
        let doc = p.doc.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let ctx = c.clone();
        std::thread::Builder::new()
            .name("Einrichtung".into())
            .spawn(move || {
                let answer = compare(&doc, book, epoch, key.as_deref(), width, &stop);
                let _ = tx.send(answer);
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { rx, cancel })
    }
    pub fn poll(&self) -> Result<Option<Box<Comparison>>, String> {
        match self.rx.try_recv() {
            Ok(answer) => answer.map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err("Variantenprüfung abgebrochen.".into()),
        }
    }
}

#[derive(Default)]
pub(in crate::moebel) struct OptionSet {
    pub resized: usize,
    pub items: Vec<Piece>,
    pub paths: Paths,
    pub changes: usize,
}
pub(crate) struct Comparison {
    original_doc: Doc,
    epoch: u64,
    pub(in crate::moebel) width: u16,
    pub(in crate::moebel) preview: Book,
    pub(in crate::moebel) choices: Vec<OptionSet>,
    pub(in crate::moebel) selected: usize,
    pub(in crate::moebel) trials: usize,
}
impl Comparison {
    pub fn current(&self, p: &Plan) -> bool {
        p.revision.epoch() == self.epoch
            && self.original_doc == p.doc
            && self.preview.index() == p.book.index()
            && self.choices[0].items == p.book.volumes.furniture
    }
    // Bei laufendem Sprachauftrag darf der Planer in einem anderen Geschoss
    // weiterzeichnen. Nur die tatsächlich benutzten Eingaben müssen gleich sein.
    fn unchanged_floor(&self, p: &Plan) -> bool {
        let ix = self.preview.index();
        let (Some(a), Some(b)) = (&self.preview.house, &p.book.house) else {
            return false;
        };
        let level = self.preview.identity.part("storey", ix);
        if b.active == ix
            || b.levels.len() <= ix
            || level != p.book.identity.part("storey", ix)
            || self.preview.meta.uid != p.book.meta.uid
            || a.levels[ix].clear != b.levels[ix].clear
            || a.levels[ix].plate != b.levels[ix].plate
            || a.z(ix) != b.z(ix)
            || a.stairs != b.stairs
            || b.doc(&p.doc, ix) != &self.original_doc
        {
            return false;
        }
        let r = crate::raeume::mit_oeffnung(&self.original_doc, Some(a), ix);
        let before = crate::raumdaten::stamps(&self.preview, ix, &r);
        let after = crate::raumdaten::stamps(&p.book, ix, &r);
        before
            .iter()
            .zip(after)
            .all(|(a, b)| a.key == b.key && a.info == b.info)
            && self.choices[0]
                .items
                .iter()
                .filter(|v| v.level == level)
                .eq(p.book.volumes.furniture.iter().filter(|v| v.level == level))
    }
    pub(in crate::moebel) fn select(&mut self, i: usize) {
        self.selected = i;
        self.preview
            .volumes
            .furniture
            .clone_from(&self.choices[i].items);
    }
    pub fn apply(&self, p: &mut Plan, index: usize, it: bool) -> Result<String, String> {
        self.install(p, index, it, None)
    }
    fn install(
        &self,
        p: &mut Plan,
        index: usize,
        it: bool,
        agent: Option<LayoutRequest>,
    ) -> Result<String, String> {
        if !self.current(p) && !(agent.is_some() && self.unchanged_floor(p)) {
            return Err(if it {
                "Planimetria modificata. Ricalcola le varianti."
            } else {
                "Grundriss geändert. Varianten neu berechnen."
            }
            .into());
        }
        let change = self.choices.get(index).ok_or("Variante nicht gefunden.")?;
        if agent.is_some_and(|r| !r.compact) && change.resized > 0 {
            return Err("Eine reine Wegeoptimierung darf Möbelmaße nicht ändern.".into());
        }
        let original = &self.choices[0];
        let before = original.paths.blocked.len();
        let after = change.paths.blocked.len();
        if index == 0 || change.changes == 0 {
            return Ok(if it {
                "Nessuna variante migliore."
            } else {
                "Keine bessere Variante gefunden."
            }
            .into());
        }
        if after > before {
            return Err("Mehr blockierte Ziele als im Ausgangsstand.".into());
        }
        let mut items = p.book.volumes.furniture.clone();
        let mut moves = Vec::new();
        for (f, g) in original
            .items
            .iter()
            .zip(&change.items)
            .filter(|(a, b)| a != b)
        {
            let item = items
                .iter_mut()
                .find(|i| i.id == f.id)
                .ok_or("Möbel nicht mehr vorhanden.")?;
            if item != f || !item.automatic {
                return Err("Möbel inzwischen bearbeitet.".into());
            }
            moves.push((f.clone(), g.clone()));
            *item = g.clone();
        }
        p.set_pieces(items)?;
        if agent.is_some() {
            p.furnishing.moves = moves;
        }
        if change.resized > 0 {
            if it {
                return Ok(format!(
                    "{} arredi ridimensionati. Obiettivi non raggiungibili da {before} a {after}.",
                    change.resized
                ));
            }
            return Ok(format!(
                "Kompakt · {} Maßänderungen · offene Ziele {before} → {after}",
                change.resized
            ));
        }
        Ok(if it {
            format!(
                "{} arredi spostati. Obiettivi non raggiungibili da {before} a {after}.",
                change.changes
            )
        } else {
            format!(
                "{} Möbel verschoben · offene Ziele {before} → {after} · {} cm Wegbreite",
                change.changes, self.width
            )
        })
    }
    pub fn optimise(&self, p: &mut Plan, request: LayoutRequest) -> Result<String, String> {
        let before = &self.choices[0].paths;
        let best = self
            .choices
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, v)| request.compact || v.resized == 0)
            .filter(|(_, v)| {
                v.paths.blocked.len() < before.blocked.len()
                    || (v.paths.blocked.len() == before.blocked.len()
                        && v.paths.length + 0.1 < before.length)
            })
            .min_by_key(|(_, v)| {
                (
                    v.paths.blocked.len(),
                    (v.paths.length * 100.).round() as usize,
                )
            })
            .map_or(0, |(i, _)| i);
        self.install(p, best, request.it, Some(request))
    }
}
struct Trial {
    resized: usize,
    pieces: Vec<Piece>,
    paths: Paths,
}
fn same(a: &Piece, b: &Piece) -> bool {
    a.size == b.size
        && a.centre.dist(b.centre) < 0.001
        && a.axis().dist(b.axis()) < 0.0001
        && (a.offset - b.offset).abs() < 0.001
}
fn better(x: &Paths, y: &Paths, prefer_area: bool) -> bool {
    let key = |p: &Paths| {
        let area = std::cmp::Reverse(p.cells);
        let length = (p.length * 100.).round() as usize;
        (
            p.blocked.len(),
            if prefer_area { 0 } else { length },
            area,
            length,
        )
    };
    key(x) < key(y)
}
pub(in crate::moebel) fn compare(
    d: &Doc,
    b: Book,
    epoch: u64,
    key: Option<&str>,
    width: u16,
    stop: &AtomicBool,
) -> Result<Box<Comparison>, String> {
    if !(50..=120).contains(&width) {
        return Err("Wegbreite von 50 bis 120 cm wählen.".into());
    }
    let rooms = spaces(d, &b);
    let rooms: Vec<_> = rooms
        .iter()
        .filter(|r| key.is_none_or(|k| k == r.key))
        .collect();
    if rooms.is_empty() || rooms.len() > 64 {
        return Err("Ein bis 64 geschlossene Räume auswählen.".into());
    }
    let level = b.identity.part("storey", b.index());
    let saved = &b.volumes.furniture;
    let active: Vec<_> = saved
        .iter()
        .enumerate()
        .filter(|(_, f)| f.level == level)
        .collect();
    if !active
        .iter()
        .any(|(_, f)| rooms.iter().any(|s| s.contains(f.centre)))
    {
        return Err("Zuerst Möbel einsetzen oder automatisch einrichten.".into());
    }
    let mut plans: Vec<_> = (0..5)
        .map(|_| OptionSet {
            items: saved.clone(),
            ..Default::default()
        })
        .collect();
    let mut trials = 0;
    for s in rooms {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen".into());
        }
        let mut indices = Vec::new();
        let mut initial = Vec::new();
        for &(i, f) in &active {
            if s.contains(f.centre) {
                initial.push(f.clone());
                indices.push(i);
            }
        }
        if initial.len() > 128 {
            return Err(format!(
                "{} · Maximal 128 Möbel je Raum vergleichen.",
                s.title()
            ));
        }
        let grid = Grid::new(s, d, &b, width)?;
        let base = grid.trace(s, &initial);
        let mut options = vec![Trial {
            resized: 0,
            pieces: initial.clone(),
            paths: base,
        }];
        let movable: Vec<_> = initial
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.automatic.then_some(i))
            .collect();
        if !movable.is_empty() && options[0].paths.doors > 0 {
            let profiles = if !options[0].paths.blocked.is_empty()
                && movable.iter().any(|i| initial[*i].family == Bed)
            {
                3
            } else {
                1
            };
            for profile in 0..profiles {
                for seed in 0..=(s.room.punkte.len() * 5).min(24) {
                    if stop.load(Ordering::Relaxed) {
                        return Err("Abgebrochen".into());
                    }
                    let mut next = initial.clone();
                    let mut placed: Vec<_> =
                        initial.iter().filter(|f| !f.automatic).cloned().collect();
                    let mut sequence = movable.clone();
                    if seed > 0 && seed % 2 == 0 {
                        sequence.sort_by_key(|i| match next[*i].family {
                            Bed | Single | Sofa | Kitchen => 0,
                            Night | Coffee | Fridge => 1,
                            _ => 2,
                        });
                    }
                    for &i in &sequence {
                        let item = &mut next[i];
                        item.offset = s.info.offset;
                        if profile > 0 {
                            if let Some(size) = item.family.compact(profile) {
                                for (v, limit) in item.size.iter_mut().zip(size) {
                                    *v = v.min(limit)
                                }
                            }
                        }
                        let paired = matches!(item.family, Coffee | Night | Fridge);
                        let bias = if paired || seed == 0 { 0 } else { seed + i % 3 };
                        if !s.arrange(item, d, &b, &placed, bias) {
                            break;
                        }
                        placed.push(item.clone());
                    }
                    if placed.len() != initial.len()
                        || options
                            .iter()
                            .any(|v| v.pieces.iter().zip(&next).all(|(a, b)| same(a, b)))
                    {
                        continue;
                    }
                    if next.iter().any(|f| !s.fits(f, d, &b, &next, false)) {
                        continue;
                    }
                    let paths = grid.trace(s, &next);
                    trials += 1;
                    // Kein bisher erreichbares Ziel opfern, auch nicht bei kürzeren Wegen.
                    if paths.blocked.iter().any(|(_, label)| {
                        !options[0]
                            .paths
                            .blocked
                            .iter()
                            .any(|(_, name)| name == label)
                    }) {
                        continue;
                    }
                    options.push(Trial {
                        resized: initial
                            .iter()
                            .zip(&next)
                            .filter(|(a, b)| a.size != b.size)
                            .count(),
                        pieces: next,
                        paths,
                    });
                }
            }
        }
        let choose = |area: bool, skip: usize| {
            let mut best = 0;
            for (i, v) in options.iter().enumerate().skip(1) {
                if v.resized == 0 && i != skip && better(&v.paths, &options[best].paths, area) {
                    best = i
                }
            }
            best
        };
        let short = choose(false, usize::MAX);
        let wide = choose(true, usize::MAX);
        let alt = options
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(i, v)| v.resized == 0 && *i != short && *i != wide)
            .min_by_key(|(_, v)| (v.paths.blocked.len(), (v.paths.length * 100.) as usize))
            .map_or(short, |(i, _)| i);
        let compact = options
            .iter()
            .enumerate()
            .filter(|(_, v)| {
                v.resized > 0 && v.paths.blocked.len() < options[short].paths.blocked.len()
            })
            .min_by_key(|(_, v)| {
                (
                    v.paths.blocked.len(),
                    v.resized,
                    (v.paths.length * 100.) as usize,
                )
            })
            .map_or(short, |(i, _)| i);
        for (plan, i) in plans.iter_mut().zip([0, short, wide, alt, compact]) {
            let candidate = &options[i];
            plan.resized += candidate.resized;
            plan.paths.merge(candidate.paths.clone());
            for (&j, f) in indices.iter().zip(&candidate.pieces) {
                if !same(f, &saved[j]) {
                    plan.items[j] = f.clone();
                    plan.changes += 1;
                }
            }
        }
    }
    let mut choices = Vec::<OptionSet>::new();
    for plan in plans {
        if !choices.iter().any(|old| old.items == plan.items) {
            choices.push(plan)
        }
    }
    Ok(Box::new(Comparison {
        original_doc: d.clone(),
        epoch,
        width,
        preview: b,
        choices,
        selected: 0,
        trials,
    }))
}
