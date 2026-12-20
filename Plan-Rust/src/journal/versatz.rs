//! Gemeinsamer Versatz mehrerer Öffnungen, auch über Geschossgrenzen.
//! Der Modellkern legt den Versatz längs der Bezugswand aus.
use super::*;
use crate::{app::find, modellkern::BuildingModel};
use eframe::egui::Context;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{mpsc, Arc};
mod fenster;
mod sprache;
#[cfg(test)]
mod tests;
type R<T> = Result<T, String>;
const LIMIT: usize = 80;
const EXAMPLE: &str =
    "Versetze Fenster 125 um 125 mm zum Wandende und Fenster 57 um 175 mm zum Wandende.";
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    take: bool,
    id: String,
    number: String,
}
impl Line {
    fn new(id: Option<u32>) -> Self {
        Self {
            take: true,
            id: id.map(|v| v.to_string()).unwrap_or_default(),
            number: String::new(),
        }
    }
    fn key(&self) -> Option<u32> {
        let id = self.id.trim().strip_prefix('#').unwrap_or(self.id.trim());
        id.parse().ok().filter(|&n| n > 0)
    }
    fn amount(&self) -> R<f64> {
        let s = self.number.trim().replace(',', ".").replace('−', "-");
        let err = "Versatz in mm eingeben, bei Bedarf mit Minuszeichen.";
        if s.contains(['e', 'E']) {
            return Err(err.into());
        }
        let n = s.parse::<f64>().map_err(|_| err)?;
        if !n.is_finite() || n.abs() < 0.001 || n.abs() > 100_000_000.0 {
            return Err("Ein Versatz von mindestens 0,001 mm ist nötig.".into());
        }
        Ok(n / 1000.)
    }
}
#[derive(Clone)]
struct Slot {
    floor: usize,
    item: Item,
    center: f64,
    length: f64,
}
struct Basis {
    doc: Doc,
    book: Book,
    revision: u64,
    epoch: u64,
    next: u64,
    items: BTreeMap<u32, Slot>,
}
impl Basis {
    fn scan(p: &Plan) -> Self {
        let mut items = BTreeMap::new();
        let b = &p.book;
        for i in 0..delta::count(b) {
            let d = b.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, i));
            let walls = d
                .items
                .iter()
                .filter(|w| w.kind == crate::kern::Kind::Wall)
                .map(|w| (w.id, w))
                .collect::<std::collections::HashMap<_, _>>();
            for cut in d.items.iter().filter(|v| v.kind.is_opening()) {
                let Some(&w) = walls.get(&cut.host) else {
                    continue;
                };
                let length = w.a.dist(w.b);
                if length < 1e-8 {
                    continue;
                }
                let u = (w.b - w.a) * (1. / length);
                let offset = (cut.a + cut.b) * 0.5 - w.a;
                let center = offset.x * u.x + offset.y * u.y;
                items.insert(
                    cut.id,
                    Slot {
                        floor: i,
                        item: cut.clone(),
                        length,
                        center,
                    },
                );
            }
        }
        Self {
            items,
            doc: p.doc.clone(),
            book: p.book.clone(),
            revision: p.revision.current(),
            epoch: p.revision.epoch(),
            next: p.revision.high.saturating_add(1),
        }
    }
    fn check(&self, p: &Plan) -> R<()> {
        if self.doc != p.doc
            || self.book != p.book
            || self.revision != p.revision.current()
            || self.epoch != p.revision.epoch()
            || self.next != p.revision.high.saturating_add(1)
            || p.proposal.is_some()
            || p.job.is_some()
        {
            return Err("Der Plan hat sich geändert. Versatz neu öffnen und prüfen.".into());
        }
        Ok(())
    }
    fn run(&self, rows: &[Line]) -> R<Review> {
        if rows.len() > LIMIT {
            return Err(format!("Höchstens {LIMIT} Zeilen gemeinsam prüfen."));
        }
        let mut seen = BTreeSet::new();
        let mut changes = vec![];
        for (k, line) in rows.iter().enumerate().filter(|(_, r)| r.take) {
            let id = line
                .key()
                .ok_or_else(|| format!("Zeile {}   ·   Öffnungsnummer angeben.", k + 1))?;
            let off = line.amount().map_err(|e| format!("#{id}   ·   {e}"))?;
            let s = self
                .items
                .get(&id)
                .ok_or_else(|| format!("#{id} ist keine Öffnung im Modell."))?;
            if !seen.insert(id) {
                return Err(format!("#{id} nur einmal angeben."));
            }
            let edge = s.item.a.dist(s.item.b) * 0.5;
            if s.center + off < edge - 1e-8 || s.center + off > s.length - edge + 1e-8 {
                return Err(format!(
                    "#{id} ragt über Wand #{} hinaus. Versatz zwischen {:.1} und {:.1} mm wählen.",
                    s.item.host,
                    (edge - s.center) * 1000.,
                    (s.length - edge - s.center) * 1000.
                )
                .replace('.', ",")
                .replace(", Versatz", ". Versatz")
                .replace("wählen,", "wählen."));
            }
            changes.push((id, off));
        }
        if changes.is_empty() {
            return Err("Mindestens eine Zeile auswählen.".into());
        }
        let mut model = BuildingModel::new(&self.doc, &self.book)?;
        let mut tx = model.begin();
        for &(id, off) in &changes {
            tx.shift(&model.reference(id)?, off)?
        }
        model.commit(tx)?;
        let (doc, book) = model.into_parts();
        let mut book = Plan::checked_identified(&self.doc, &self.book, &doc, book)?;
        book.tech.sync(&doc, book.house.as_ref());
        book.types.sync(&doc, book.house.as_ref());
        book.types.sync_assemblies(&book.walls);
        for &(id, _) in &changes {
            let d = book.plan(&doc, id);
            let i = find(d, id).ok_or("Die neue Öffnung fehlt.")?;
            crate::serie::check_one(d, &book, i).map_err(|e| format!("#{id}   ·   {e}"))?;
        }
        let mut clock = Clock {
            current: self.revision,
            epoch: self.epoch,
            high: self
                .next
                .checked_sub(1)
                .ok_or("Kein freier Revisionsstand.")?,
        };
        let step = Step::record(&self.doc, &self.book, &doc, &book, "Versatz", &mut clock);
        if step.row_count() == 0 {
            return Err("Keine geometrische Änderung.".into());
        }
        Ok(Review {
            doc,
            book,
            step,
            rows: rows.to_vec(),
        })
    }
}
struct Review {
    doc: Doc,
    book: Book,
    step: Step,
    rows: Vec<Line>,
}
impl Review {
    fn apply(self, source: &Basis, p: &mut Plan, rows: &[Line]) -> R<usize> {
        source.check(p)?;
        if self.rows != rows {
            return Err("Zeilen geändert. Vorschau erneut berechnen.".into());
        }
        self.step.check(&p.doc, &p.book, p.revision.current(), 0)?;
        let n = self.step.row_count();
        p.install_ready(self.doc, self.book, true);
        p.out.local = None;
        p.out.last_folder.clear();
        Ok(n)
    }
}
pub(super) struct Sheet {
    base: Arc<Basis>,
    rows: Vec<Line>,
    check: Option<mpsc::Receiver<R<Box<Review>>>>,
    review: Option<Box<Review>>,
    pub(super) voice: bool,
    pub(super) text: String,
    error: String,
    picked: usize,
    expanded: bool,
    parsed: Option<String>,
    ask_replace: Option<(String, Vec<Line>)>,
}
impl Sheet {
    pub(super) fn open(p: &Plan, input: &str) -> R<Self> {
        if p.proposal.is_some() || p.job.is_some() {
            return Err("Zuerst den laufenden Auftrag abschließen.".into());
        }
        let base = Arc::new(Basis::scan(p));
        if base.items.is_empty() {
            return Err("Zuerst mindestens ein Fenster oder eine Tür zeichnen.".into());
        }
        let id = p.sel.filter(|id| base.items.contains_key(id));
        let mut s = Self {
            base,
            rows: vec![Line::new(id)],
            check: None,
            review: None,
            voice: false,
            text: input.to_string(),
            error: String::new(),
            picked: 0,
            expanded: !input.is_empty(),
            parsed: None,
            ask_replace: None,
        };
        if !input.is_empty() {
            s.read_order()
        }
        Ok(s)
    }
    fn begin(&mut self, c: &Context, p: &Plan) -> R<()> {
        self.base.check(p)?;
        let (tx, rx) = mpsc::channel();
        let ctx = c.clone();
        let lines = self.rows.clone();
        let source = self.base.clone();
        self.check = Some(rx);
        self.review = None;
        self.error.clear();
        std::thread::spawn(move || {
            let result = source.run(&lines).map(Box::new);
            let _ = tx.send(result);
            ctx.request_repaint()
        });
        Ok(())
    }
    fn poll(&mut self, p: &Plan, c: &Context) {
        let Some(rx) = self.check.as_ref() else {
            return;
        };
        let v = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Disconnected) => Err("Prüfung unterbrochen.".into()),
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(std::time::Duration::from_millis(150));
                return;
            }
        };
        self.check = None;
        match v.and_then(|v| {
            self.base.check(p)?;
            Ok(v)
        }) {
            Ok(v) => {
                self.review = Some(v);
                self.error.clear()
            }
            Err(m) => self.error = m,
        }
    }
    fn read_order(&mut self) {
        self.ask_replace = None;
        let s = self.text.trim();
        match sprache::parse(s, &self.base) {
            Ok(lines) => {
                self.error.clear();
                if self.rows.len() > 1
                    || !self.rows[0].number.trim().is_empty()
                    || self.parsed.is_some()
                {
                    self.ask_replace = Some((s.into(), lines));
                } else {
                    self.parsed = Some(s.into());
                    self.rows = lines;
                    self.picked = 0;
                    self.expanded = false
                }
            }
            Err(m) => self.error = m,
        }
    }
}
impl Sheet {
    pub(super) fn exercise(p: &Plan, review: bool) -> R<Self> {
        let mut s = Self::open(p, EXAMPLE)?;
        if review {
            s.review = Some(Box::new(s.base.run(&s.rows)?))
        }
        Ok(s)
    }
    pub(super) fn voice_received(&mut self, r: R<String>) {
        self.voice = false;
        self.ask_replace = None;
        match r {
            Ok(msg) => {
                if !self.text.trim().is_empty() {
                    self.text.push(' ')
                }
                self.text.push_str(&msg);
                self.error.clear();
            }
            Err(m) => self.error = m,
        }
        self.expanded = true;
    }
    #[cfg(test)]
    pub(super) fn is_busy(&self) -> bool {
        self.check.is_some()
    }
}
pub(super) fn multiple(s: &str) -> bool {
    s.len() <= 8000 && sprache::looks_like(s)
}
