use super::*;
use crate::app::Plan;
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Position {
    uid: String,
    revision: u64,
    epoch: u64,
    ix: usize,
    focus: Option<u32>,
}
impl Position {
    fn read(p: &Plan) -> Self {
        Self {
            uid: p.book.meta.uid.clone(),
            revision: p.revision.current(),
            epoch: p.revision.epoch(),
            ix: p.book.index(),
            focus: p.sel,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Work {
    anchor: Position,
    pub data: Set,
    pub plates: Vec<Body>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Change {
    pub item: Footing,
    pub previous: Option<Footing>,
    pub parent: String,
    pub z: f64,
    pub bottom: f64,
    pub volume: f64,
    pub difference: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Preview {
    pub draft: Work,
    pub rows: Vec<Change>,
    pub removed: Vec<Footing>,
    pub plates: Vec<(String, f64, f64, bool)>,
    pub detached: Vec<String>,
    pub prior: f64,
    pub total: f64,
    pub old_plates: f64,
    pub marked: f64,
    pub new_plate: f64,
}
pub(super) fn ready(p: &Plan) -> R<()> {
    if p.group_active()
        || p.edit
            .as_ref()
            .is_some_and(|t| crate::app::find(&p.doc, t.id) != Some(t))
        || p.proposal.is_some()
        || p.job.is_some()
        || p.anchor.is_some()
        || p.drag.is_some()
        || p.bau.inputs.is_some()
    {
        return Err("Aktuelle Bearbeitung vor der Gründung abschließen.".into());
    }
    Ok(())
}
impl Work {
    pub fn new(p: &Plan) -> Self {
        Self {
            anchor: Position::read(p),
            data: p.book.volumes.footings.clone(),
            plates: vec![],
        }
    }
    pub fn changed(&self, p: &Plan) -> bool {
        !self.plates.is_empty() || self.data != p.book.volumes.footings
    }
    pub fn matches(&self, p: &Plan) -> bool {
        self.anchor == Position::read(p)
    }
    pub fn mark(&mut self, base: &Base) {
        if !matches!(base, Base::Level { .. }) && !self.data.bases.contains(base) {
            self.data.bases.push(base.clone())
        }
    }
    pub fn unmark(&mut self, base: &Base) -> R<()> {
        if self.data.items.iter().any(|q| q.base == *base) {
            return Err("Zuerst die Fundamente dieser Platte löschen oder umhängen.".into());
        }
        self.data.bases.retain(|d| d != base);
        self.plates.retain(|p| Base::body(&p.id) != *base);
        Ok(())
    }
    pub fn add_plate(
        &mut self,
        b: &Book,
        i: usize,
        outline: Vec<Pt>,
        thick: f64,
        offset: f64,
    ) -> R<Base> {
        if i >= levels(b) {
            return Err("Geschoss fehlt.".into());
        }
        let mut v = Body::new(Kind::Slab, outline, b);
        v.depth = thick;
        v.z = offset;
        v.level = Some(b.identity.part("storey", i));
        v.label = format!(
            "Bodenplatte {:02}",
            1 + b
                .volumes
                .bodies
                .iter()
                .filter(|v| v.kind == Kind::Slab)
                .count()
                + self.plates.len()
        );
        v.check()?;
        let key = Base::body(&v.id);
        self.plates.push(v);
        self.mark(&key);
        Ok(key)
    }
    pub fn add(&mut self, base: &Base, form: Form, a: Pt, b: Pt) -> R<usize> {
        if self.data.items.len() >= 2048 {
            return Err("Die Gründung enthält bereits 2.048 Fundamente.".into());
        }
        let nr = (1..=2050)
            .find(|n| {
                !self
                    .data
                    .items
                    .iter()
                    .any(|f| f.label == format!("{} {n:02}", form.short()))
            })
            .ok_or("Keine freie Bezeichnung.")?;
        let mut next = Footing::new(
            base.clone(),
            form,
            a,
            b,
            format!("{} {nr:02}", form.short()),
        );
        if matches!(base, Base::Level { .. }) {
            next.drop = 0.33
        }
        next.check()?;
        self.mark(base);
        let id = self.data.items.len();
        self.data.items.push(next);
        Ok(id)
    }
    pub fn along(&mut self, b: &Book, base: &Base, w: &Item) -> R<usize> {
        let t = Tie::new(b, w.id);
        let (a, end) = t.anchors(b, w)?;
        let i = self.add(base, Form::Strip, a, end)?;
        self.data.items[i].tie = Some(t);
        Ok(i)
    }
    pub fn snapshot(&self, b: &Book) -> Book {
        let mut m = b.clone();
        m.volumes.bodies.extend(self.plates.iter().cloned());
        m.volumes.footings = self.data.clone();
        m
    }
    fn checked(&self, p: &Plan) -> R<Book> {
        ready(p)?;
        if !self.matches(p) {
            return Err("Plan, Geschoss oder Auswahl geändert. Den Entwurf erneut öffnen.".into());
        }
        if !self.changed(p) {
            return Err("Die Gründung ist unverändert.".into());
        }
        let b = self.snapshot(&p.book);
        b.volumes.validate()?;
        b.volumes.validate_levels(&b)?;
        b.volumes.footings.verify(&p.doc, &b)?;
        if !self.plates.is_empty() {
            koerper::new_plates(&b, &self.plates)?;
        }
        Ok(b)
    }
    pub fn prepare(&self, p: &Plan) -> R<Preview> {
        let b = self.checked(p)?;
        let old = &p.book.volumes.footings;
        let entries: BTreeMap<_, _> = old.items.iter().map(|q| (&q.id, q)).collect();
        let now: BTreeSet<_> = self.data.items.iter().map(|q| &q.id).collect();
        let removed = old
            .items
            .iter()
            .filter(|q| !now.contains(&q.id))
            .cloned()
            .collect();
        let mut rows = Vec::new();
        for f in &self.data.items {
            let previous = entries.get(&f.id).copied();
            if previous == Some(f) {
                continue;
            }
            let ref_plane = f.base.resolve(&b)?;
            let z = ref_plane.z - f.drop;
            rows.push(Change {
                item: f.clone(),
                previous: previous.cloned(),
                parent: ref_plane.title,
                z,
                bottom: z - f.lowest(),
                volume: f.volume(),
                difference: f.volume() - previous.map_or(0., Footing::volume),
            })
        }
        let mut plates = vec![];
        for key in &self.data.bases {
            let slab = key.resolve(&b)?;
            let volume = slab.concrete();
            if !old.bases.contains(key) {
                plates.push((
                    slab.title,
                    slab.z,
                    volume,
                    self.plates.iter().any(|q| Base::body(&q.id) == *key),
                ))
            }
        }
        let mut detached = vec![];
        for key in &old.bases {
            if !self.data.bases.contains(key) {
                detached.push(key.resolve(&p.book)?.title)
            }
        }
        let new_plate = self.plates.iter().map(|v| v.net() * v.depth).sum();
        Ok(Preview {
            draft: self.clone(),
            rows,
            removed,
            plates,
            detached,
            prior: old.total(),
            total: self.data.total(),
            old_plates: old.plates(&p.book)?,
            marked: self.data.plates(&b)?,
            new_plate,
        })
    }
    /// Synthetisches Haus mit bekannter Achslage. Der Assistent verwendet
    /// dieselben vier Konstruktionsbefehle wie die Einzelbearbeitung.
    pub fn reference(&mut self, p: &Plan) -> R<()> {
        if self.changed(p) || !self.data.is_empty() {
            return Err("Das Beispiel beginnt mit einer leeren Gründung.".into());
        }
        let b = &p.book;
        let floor = Base::floor(b, 0);
        let wall = plan(&p.doc, b, 0)
            .items
            .iter()
            .find(|q| {
                q.kind == Drawing::Wall
                    && q.a.x.abs() <= EPS
                    && q.b.x.abs() <= EPS
                    && q.a.y.min(q.b.y).abs() <= EPS
                    && (q.a.y.max(q.b.y) - 8.).abs() <= EPS
            })
            .ok_or("Die durchgehende Kellerachse im Übungshaus fehlt.")?;
        let slab = b
            .volumes
            .bodies
            .iter()
            .find(|v| v.kind == Kind::Slab && v.label == "Bodenplatte Anbau")
            .ok_or("Die Bodenplatte des Übungshauses fehlt.")?;
        let annex = Base::body(&slab.id);
        let side = plan(&p.doc, b, annex.resolve(b)?.level)
            .items
            .iter()
            .find(|q| q.id == 122 && q.kind == Drawing::Wall)
            .ok_or("Die Anbauwand des Übungshauses fehlt.")?;
        let mut proposal = self.clone();
        let kg = proposal.along(b, &floor, wall)?;
        let wing = proposal.along(b, &annex, side)?;
        let k = &mut proposal.data.items[kg];
        k.label = "SF 01 · Keller".into();
        k.width = 0.8;
        let t = &mut proposal.data.items[wing];
        t.label = "SF 02 · Anbau".into();
        t.width = 0.70;
        t.steps = vec![
            Step {
                at: 2.4,
                depth: 0.75,
            },
            Step {
                at: 4.2,
                depth: 0.45,
            },
        ];
        let pad = proposal.add(&annex, Form::Pad, Pt::new(13.3, 4.2), Pt::new(14.7, 4.2))?;
        let k = &mut proposal.data.items[pad];
        k.label = "EF 01 · Anbau".into();
        k.depth = 0.6;
        k.oriented(Pt::new(14., 4.2), 1.4, 18f64.to_radians());
        proposal.data.section = Some([Pt::new(-1., 4.2), Pt::new(17., 4.2)]);
        proposal.prepare(p)?;
        *self = proposal;
        Ok(())
    }
}
impl Preview {
    pub fn apply(&self, p: &mut Plan, draft: &Work) -> R<()> {
        if self.draft != *draft || draft.prepare(p)? != *self {
            return Err(
                "Nach der Prüfung wurden Maße oder Zuordnungen geändert. Bitte nochmals prüfen."
                    .into(),
            );
        }
        let b = draft.checked(p)?;
        p.try_commit_all(p.doc.clone(), b, true)?;
        Ok(())
    }
}
