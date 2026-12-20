use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Mode {
    Keep,
    Follow,
    Adopt,
}
impl Mode {
    pub const ALL: [Self; 3] = [Self::Keep, Self::Follow, Self::Adopt];
    pub fn label(self) -> &'static str {
        match self {
            Self::Keep => "Eigene Maße",
            Self::Follow => "Typ mit Ausnahmen",
            Self::Adopt => "Alle Typmaße",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Draft {
    pub token: String,
    pub base: Option<Release>,
    pub config: Config,
    pub selected: BTreeMap<u32, Mode>,
    pub note: Option<auftrag::Order>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Change {
    pub id: u32,
    pub token: String,
    pub floor: String,
    pub wall: u32,
    pub prior_title: Option<String>,
    pub prior: [f64; 3],
    pub next: [f64; 3],
    pub mode: Mode,
    pub local: u8,
    pub gap_mm: f64,
    pub initial: Option<Division>,
    pub result: Division,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Receipt {
    uid: String,
    revision: u64,
    epoch: u64,
    active: usize,
    focus: Option<u32>,
    pub number: u32,
    pub previous: Option<Release>,
    pub release: Release,
    pub rows: Vec<Change>,
    pub removed: Vec<u32>,
    pub delta_area: f64,
    pub delta_volume: f64,
    pub order: Option<auftrag::Order>,
}
fn source<'a>(b: &'a Book, series: &str) -> Option<(u32, &'a Release)> {
    b.types.definitions.iter().find_map(|(&k, q)| {
        let r = q.family.as_ref()?;
        (r.series() == series).then_some((k, r))
    })
}
pub(super) fn ready(p: &Plan) -> R<()> {
    if p.group_active()
        || p.edit
            .as_ref()
            .is_some_and(|t| find(&p.doc, t.id) != Some(t))
        || p.proposal.is_some()
        || p.job.is_some()
        || p.anchor.is_some()
        || p.drag.is_some()
        || p.bau.inputs.is_some()
    {
        return Err("Aktuelle Bearbeitung vor dem Öffnen der Familie abschließen.".into());
    }
    Ok(())
}
impl Draft {
    pub fn new(p: &Plan, focus: Option<u32>) -> Self {
        let mut selected = BTreeMap::new();
        if let Some(id) = focus {
            selected.insert(id, Mode::Keep);
        }
        let mut config = Config::default();
        for n in 1..=1001 {
            if !p
                .book
                .types
                .definitions
                .values()
                .any(|q| q.kind == Kind::Window && q.name.eq_ignore_ascii_case(&config.name))
            {
                break;
            }
            config.name = format!("Hof · Zweiflügelig {n:02}")
        }
        Self {
            token: uid(),
            base: None,
            config,
            selected,
            note: None,
        }
    }
    pub fn use_release(p: &Plan, r: &Release, focus: Option<u32>) -> R<Self> {
        r.validate()?;
        let mut selected = BTreeMap::new();
        if let Some((id, v)) = source(&p.book, r.series()) {
            r.admits(v)?;
            for (&n, row) in &p.book.types.links {
                if row.source == id {
                    selected.insert(n, Mode::Follow);
                }
            }
        }
        if let Some(id) = focus {
            selected.entry(id).or_insert(Mode::Keep);
        }
        Ok(Self {
            token: r.series().into(),
            base: Some(r.clone()),
            config: r.entry.config.clone(),
            selected,
            note: None,
        })
    }
    pub fn reopen(p: &Plan, focus: Option<u32>) -> R<Self> {
        if let Some((id, (_, r, _))) =
            focus.and_then(|id| p.book.types.opening_family(id).map(|u| (id, u)))
        {
            return Self::use_release(p, r, Some(id));
        }
        if focus.is_none() {
            if let Some(r) = p
                .book
                .types
                .definitions
                .values()
                .find_map(|q| q.family.as_ref())
            {
                return Self::use_release(p, r, None);
            }
        }
        Ok(Self::new(p, focus))
    }
    pub fn release(&self) -> R<Release> {
        self.config.validate()?;
        match &self.base {
            Some(q) if q.series() != self.token => Err("Abweichende Familienkennung.".into()),
            Some(q) if self.config == q.entry.config => {
                q.validate()?;
                Ok(q.clone())
            }
            Some(q) => q.successor(self.config.clone()),
            None => Entry::initial(self.token.clone(), self.config.clone()).seal(),
        }
    }
    pub fn prepare(&self, p: &Plan) -> R<Receipt> {
        Ok(self.plan(p)?.0)
    }
    fn plan(&self, p: &Plan) -> R<(Receipt, Doc, Book)> {
        ready(p)?;
        let release = self.release()?;
        let src = source(&p.book, &self.token);
        if let Some((_, prev)) = src {
            release.admits(prev)?
        }
        if self.selected.is_empty() {
            return Err("Mindestens ein Fenster auswählen.".into());
        }
        if self.selected.len() > 4096 {
            return Err("Bis zu 4096 Fenster pro geprüftem Vorgang.".into());
        }
        if let Some(n) = &self.note {
            n.validate()?
        }
        let mut edit = Edit::start(&p.doc, &p.book, Kind::Window, src.map(|q| q.0), None);
        edit.def = Definition {
            kind: Kind::Window,
            name: self.config.name.clone(),
            mm: self.config.dims(),
            assembly: None,
            family: Some(release.clone()),
            office: None,
        };
        let mut removed = Vec::new();
        let mut found = 0;
        for r in &mut edit.rows {
            let prior = p.book.types.links.get(&r.item.id).copied();
            let Some(mode) = self.selected.get(&r.item.id) else {
                if src.is_some_and(|(id, _)| prior.is_some_and(|l| l.source == id)) {
                    removed.push(r.item.id)
                }
                r.selected = false;
                continue;
            };
            r.selected = true;
            found += 1;
            r.local = match mode {
                Mode::Keep => 7,
                Mode::Follow => prior.map_or(0, |t| t.local),
                Mode::Adopt => 0,
            };
        }
        if found != self.selected.len() {
            return Err("Ein gewähltes Fenster fehlt oder ist keine Fensteröffnung.".into());
        }
        let mut target = edit.trial(&p.doc, &p.book)?;
        let doc = &mut target.doc;
        let book = &mut target.book;
        let projected = doc.clone();
        let levels = book.house.clone();
        crate::bindungen::follow(&p.doc, &p.book, doc, book)?;
        if *doc != projected || book.house != levels {
            return Err(
                "Weitere Maßbezüge würden sich ändern. Die betroffenen Bindungen vorab prüfen."
                    .into(),
            );
        }
        book.sync(doc);
        book.types.validate(doc, book.house.as_ref())?;
        book.types.validate_families(doc, book)?;
        let mut rows = Vec::new();
        for ix in 0..floors(book.house.as_ref()) {
            let level = floor(doc, book.house.as_ref(), ix);
            let visible: BTreeMap<_, _> = level.items.iter().map(|q| (q.id, q)).collect();
            for r in edit.rows.iter().filter(|r| r.selected && r.ix == ix) {
                let id = r.item.id;
                let next = visible.get(&id).ok_or("Das Ziel fehlt.")?;
                let wall = visible.get(&next.host).ok_or("Bezugswand fehlt.")?;
                let gap = crate::schichten::rahmen_an(wall, book, next)
                    .ok_or("Rahmen passt nicht in den Wandaufbau.")?
                    .fuge;
                let initial = p.book.types.division(&r.item, gap);
                let result = release.layout(next, gap)?;
                rows.push(Change {
                    id,
                    token: p.book.identity.part("item", id),
                    floor: book.level_name(ix).into(),
                    wall: wall.id,
                    prior_title: p.book.types.label(id),
                    prior: mm(&r.item),
                    next: mm(next),
                    mode: self.selected[&id],
                    local: r.local,
                    gap_mm: gap * 1000.,
                    initial,
                    result,
                })
            }
        }
        if *doc == p.doc && *book == p.book {
            return Err("Dieses Projekt verwendet den gewählten Stand bereits.".into());
        }
        let r = Receipt {
            uid: p.book.meta.uid.clone(),
            revision: p.revision.current(),
            epoch: p.revision.epoch(),
            active: p.book.index(),
            focus: p.sel,
            number: edit.id,
            previous: src.map(|q| q.1.clone()),
            release,
            rows,
            removed,
            delta_area: target.changes.area,
            delta_volume: target.changes.volume,
            order: self.note.clone(),
        };
        Ok((r, target.doc, target.book))
    }
}
impl Receipt {
    pub fn apply(&self, p: &mut Plan, d: &Draft) -> R<()> {
        if self.uid != p.book.meta.uid
            || self.revision != p.revision.current()
            || self.epoch != p.revision.epoch()
            || self.focus != p.sel
            || self.active != p.book.index()
        {
            return Err("Projekt, Auswahl oder Modellstand geändert. Familie erneut prüfen.".into());
        }
        let (r, doc, b) = d.plan(p)?;
        if &r != self {
            return Err("Der Familienentwurf wurde seit der Prüfung geändert.".into());
        }
        p.commit_followed(doc, b, true)?;
        if let Some(id) = self.focus {
            p.select(Some(id))
        }
        Ok(())
    }
}
