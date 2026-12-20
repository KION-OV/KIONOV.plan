//! Die Übernahme fügt nur neue, explizit gewählte Bauteile hinzu.
//! Vorherige Objekte dürfen weder wandern noch ihre Kennung ändern.
use super::*;
use crate::app::History;

impl Cut {
    pub(super) fn points(&self, w: &Wall, t: &Transform, thick: f64) -> [Pt; 2] {
        let a = t.map(w.a);
        let b = t.map(w.b);
        let u = (b - a) * (1. / a.dist(b).max(1e-12));
        let base = a + dy(a, b) * (thick * 0.5);
        [base + u * self.start, base + u * (self.start + self.width)]
    }
}
pub(super) struct Edit {
    pub data: Arc<Bundle>,
    pub proof: Arc<Proof>,
    pub recipe: Recipe,
    pub original: Record,
    pub start: Box<History>,
}
impl Edit {
    pub fn from(p: &Plan, record: Record, data: Bundle, proof: Proof) -> Result<Self> {
        if data.scan != record.reference || data.frame != record.frame || !record.frame.current(p) {
            return Err("Der Bezug der Aufnahme hat sich geändert. Erneut prüfen.".into());
        }
        let mut recipe = Recipe::new(p, &data)?;
        for (i, q) in recipe.rooms.iter_mut().enumerate() {
            q.keep = !p.book.stock.exists(&data, i, &p.book);
        }
        Ok(Self {
            data: Arc::new(data),
            recipe,
            proof: Arc::new(proof),
            original: record,
            start: Box::new(History {
                doc: p.doc.clone(),
                book: p.book.clone(),
                title: p.title.clone(),
            }),
        })
    }
    pub fn current(&self, p: &Plan) -> Result<()> {
        if p.title != self.start.title
            || p.doc != self.start.doc
            || p.book != self.start.book
            || p.job.is_some()
            || p.proposal.is_some()
            || !self.data.frame.current(p)
        {
            return Err("Der Projektstand hat sich geändert. Den Bezug mit dem aktuellen Modell neu prüfen.".into());
        }
        Ok(())
    }
    pub fn make(&self, p: &Plan) -> Result<Preview> {
        self.current(p)?;
        let b = &self.start.book;
        let d = &self.start.doc;
        let mut number = d
            .items
            .iter()
            .map(|i| i.id)
            .chain(b.house.iter().flat_map(|h| {
                h.levels
                    .iter()
                    .flat_map(|f| f.plan.items.iter().map(|i| i.id))
            }))
            .max()
            .unwrap_or(0);
        let mut next = || -> Result<u32> {
            number = number
                .checked_add(1)
                .ok_or("Keine weitere Objektkennung frei.")?;
            Ok(number)
        };
        let mut items = Vec::new();
        let mut plates = Vec::new();
        let t = &self.recipe.transform;
        t.check()?;
        let mut held = 0;
        let mut blocked = 0;
        let mut changed = 0;
        for (i, (r, q)) in self.data.rooms.iter().zip(&self.recipe.rooms).enumerate() {
            if !q.keep {
                continue;
            }
            if b.stock.exists(&self.data, i, b) {
                return Err(format!("{} wurde aus dieser Punktfolge in diesem Geschoss schon übernommen. Im Bestand prüfen.",q.name));
            }
            let dz = r.floor + t.z - height(b);
            if dz.abs() > 0.0200001 {
                return Err(format!("{} liegt um {:+.0} mm zum aktiven Geschoss versetzt. Z-Bezug, Bereich oder Geschoss prüfen.",q.name,mm(dz)));
            }
            let (adj, axes) = q.axes(r, t)?;
            for (j, (s, [a, c])) in q.walls.iter().zip(axes).enumerate() {
                if !s.create {
                    continue;
                }
                let host = next()?;
                let wall = Item {
                    id: host,
                    kind: Kind::Wall,
                    a,
                    b: c,
                    thick: s.thick,
                    height: q.height,
                    ..Default::default()
                };
                if s.offset != Pt::default() || m(r.height) != q.height {
                    changed += 1
                }
                items.push(Recorded {
                    room: i,
                    wall: j,
                    cut: None,
                    item: wall,
                    key: String::new(),
                    span: None,
                });
                for (k, cut) in s.cuts.iter().enumerate() {
                    if cut.label == Class::Blocked {
                        blocked += 1;
                        continue;
                    }
                    let Some(kind) = cut.label.kind() else {
                        held += 1;
                        continue;
                    };
                    let [a, b] = cut.points(&adj.walls[j], t, s.thick);
                    if let Some(g) = cut.source.and_then(|n| r.walls[j].gaps.get(n)) {
                        if cut.start != m(g.start * t.scale)
                            || cut.width != m(g.width() * t.scale)
                            || cut.height != m(g.height())
                            || cut.sill != m(g.sill)
                        {
                            changed += 1
                        }
                    } else {
                        changed += 1
                    }
                    let item = Item {
                        back_swing: false,
                        id: next()?,
                        kind,
                        a,
                        b,
                        host,
                        thick: s.thick,
                        sill: cut.sill,
                        height: cut.height,
                    };
                    items.push(Recorded {
                        room: i,
                        wall: j,
                        cut: Some(k),
                        item,
                        key: String::new(),
                        span: None,
                    })
                }
            }
            for (top, add, depth) in [(false, q.slab, q.lower), (true, q.ceiling, q.upper)] {
                if !add {
                    continue;
                }
                let mut v = Body::new(
                    BodyKind::Slab,
                    adj.ring().iter().map(|&a| t.map(a)).collect(),
                    b,
                );
                v.label = format!(
                    "{} · {}",
                    if top { "Decke" } else { "Boden" },
                    q.name.trim()
                );
                v.depth = depth;
                v.z = if top { q.height + depth } else { 0. };
                v.check()?;
                plates.push((i, top, v))
            }
        }
        if items.is_empty() {
            return Err("Mindestens einen neuen Bereich zur Übernahme wählen.".into());
        }
        let mut doc = d.clone();
        doc.items.extend(items.iter().map(|v| v.item.clone()));
        let mut after = b.clone();
        after.sync(&doc);
        after
            .volumes
            .bodies
            .extend(plates.iter().map(|v| v.2.clone()));
        crate::bindungen::follow(d, b, &mut doc, &mut after)?;
        if let Some(h) = &after.house {
            h.check(&doc)?
        } else {
            kern::validate(&doc)?
        }
        if doc.items.get(..d.items.len()) != Some(d.items.as_slice())
            || doc.items[d.items.len()..]
                .iter()
                .ne(items.iter().map(|i| &i.item))
        {
            return Err("Bestehende Geometrie würde sich ändern. Die Bindungen prüfen.".into());
        }
        crate::identitaet::reconcile(d, b, &doc, &mut after);
        after.references.bind_ids(&after.identity);
        for v in &mut items {
            v.key = key(&after, v.item.id);
        }
        after.volumes.validate()?;
        after.volumes.validate_levels(&after)?;
        let edges = vergleich::ranges(&doc, &after, &self.data, t, &items);
        for v in &mut items {
            v.span = edges.get(&v.item.id).copied();
            if v.cut.is_none() && v.span.is_none_or(|[x, y]| y <= x) {
                return Err("Innenfläche an der Ecke zu kurz. Wandstärken prüfen.".into());
            }
        }
        let snapshot = Snapshot {
            basis: (*self.data).clone(),
            recipe: self.recipe.clone(),
            items,
            plates,
            level: b.identity.part("storey", b.index()),
            elevation: height(b),
        };
        let receipt = Receipt::make(snapshot)?;
        Ok(Preview {
            receipt,
            doc,
            after,
            held,
            blocked,
            changed,
        })
    }
    pub fn materialize(
        &self,
        project: &Path,
        originals: &[Original],
        pr: &Progress,
    ) -> Result<Application> {
        Application::prepare(&self.data, &self.start.book.media, project, originals, pr)
    }
    pub fn apply(&self, p: &mut Plan, v: Preview, stage: Application) -> Result<u32> {
        self.current(p)?;
        stage.assets.check(p)?;
        let mut after = v.after;
        let stamp = &v.receipt.snapshot;
        if stamp.recipe != self.recipe
            || stamp.basis != *self.data
            || stage.proof != self.proof.digest()
        {
            return Err(
                "Auswahl, Messpunkte oder Parameter wurden seit der Vorschau geändert.".into(),
            );
        }
        let picked = stamp
            .items
            .first()
            .ok_or("Es fehlen die geprüften Wände.")?
            .item
            .id;
        self.data.validate(&self.proof)?;
        after.media = stage.assets.library;
        after.scans = after.scans.updated(self.original.clone());
        after.scans.validate(&after.media)?;
        after.stock.insert(v.receipt);
        after.stock.validate(&after.media)?;
        stage.assets.stage.publish()?;
        p.commit_identified(v.doc, after, false)?;
        p.select(Some(picked));
        Ok(picked)
    }
}
pub(super) struct Application {
    assets: Prepared,
    proof: String,
}
impl Application {
    pub fn prepare(
        data: &Bundle,
        m: &Library,
        path: &Path,
        files: &[Original],
        pr: &Progress,
    ) -> Result<Self> {
        let orig = files
            .iter()
            .find(|f| f.hash == data.scan.hash)
            .ok_or("Die Quelldatei fehlt.")?;
        let measured = data.read(orig, pr)?;
        pr.check()?;
        let assets = lokal::prepare(path, m, files, "Laserscans", pr)?;
        pr.check()?;
        Ok(Self {
            assets,
            proof: measured.digest(),
        })
    }
}
pub(super) struct Preview {
    pub receipt: Receipt,
    pub(super) doc: Doc,
    after: Book,
    pub held: usize,
    pub blocked: usize,
    pub changed: usize,
}
impl Preview {
    pub fn counts(&self) -> String {
        let v = &self.receipt.snapshot;
        let n = |kind| v.items.iter().filter(|z| z.item.kind == kind).count();
        let doors = n(Kind::Door);
        let w = n(Kind::Wall);
        let p = v.plates.len();
        format!(
            "{} {}   ·   {} Fenster   ·   {} {}   ·   {} {}",
            w,
            if w == 1 { "Wand" } else { "Wände" },
            n(Kind::Window),
            doors,
            if doors == 1 { "Tür" } else { "Türen" },
            p,
            if p == 1 { "Platte" } else { "Platten" }
        )
    }
}
