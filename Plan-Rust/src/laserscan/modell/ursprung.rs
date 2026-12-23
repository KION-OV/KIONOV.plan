//! Wiederauffindbare, nicht vervielfältigte Scanpunkte. Im Projekt bleiben
//! kurze Folgen von Quellnummern, der Flächenbezug und der ursprüngliche Einbau.
use super::*;
use aufmasskern::bestand::Surface;
use sha2::{Digest, Sha256};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Support {
    face: usize,
    spans: Vec<[u64; 2]>,
}
impl Support {
    fn new(face: usize, rows: &[u64]) -> Self {
        let mut spans = Vec::<[u64; 2]>::new();
        for &row in rows {
            if let Some(q) = spans
                .last_mut()
                .filter(|v| v[1].checked_add(1) == Some(row))
            {
                q[1] = row;
            } else {
                spans.push([row, row]);
            }
        }
        Self { face, spans }
    }
    fn rows(&self) -> impl Iterator<Item = u64> + '_ {
        self.spans.iter().flat_map(|&[a, b]| a..=b)
    }
}
fn surfaces(r: &Room) -> impl Iterator<Item = &Surface> {
    r.walls
        .iter()
        .map(|w| &w.plane)
        .chain(&r.base)
        .chain(&r.ceiling)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Bundle {
    pub scan: Scan,
    pub frame: Frame,
    pub tolerance: f64,
    pub count: usize,
    pub ignored: Vec<usize>,
    pub other: Vec<usize>,
    pub rooms: Vec<Room>,
    selected: Vec<Support>,
    points_sum: String,
}
#[derive(Clone, Default)]
pub(super) struct Proof {
    pub points: BTreeMap<usize, Vec<Point>>,
}
impl Proof {
    pub fn face(&self, id: usize) -> &[Point] {
        self.points.get(&id).map_or(&[], Vec::as_slice)
    }
    pub fn count(&self) -> usize {
        self.points.values().map(Vec::len).sum()
    }
    pub fn digest(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"Plan/Schnitt/v1");
        for (face, data) in &self.points {
            h.update((*face as u64).to_le_bytes());
            h.update((data.len() as u64).to_le_bytes());
            for p in data {
                h.update(p.row.to_le_bytes());
                h.update(p.scan.to_le_bytes());
                for x in p.xyz {
                    h.update(x.to_le_bytes());
                }
            }
        }
        format!("{:x}", h.finalize())
    }
    fn group(index: &BTreeMap<u64, usize>, points: &[Point]) -> Self {
        let mut p = Self::default();
        for &v in points {
            if let Some(face) = index.get(&v.row) {
                p.points.entry(*face).or_default().push(v)
            }
        }
        for v in p.points.values_mut() {
            v.sort_by_key(|p| p.row);
        }
        p
    }
}
impl Bundle {
    pub fn new(st: &Study, ignored: &BTreeSet<usize>, record: &Record) -> Result<(Self, Proof)> {
        if st.source != Source::from_scan(&record.reference.hash, &record.reference.info) {
            return Err("Für eine Ableitung aus B zuerst diesen Scan als Bezug A öffnen.".into());
        }
        let stock = bestand::derive(&st.sample, &st.found, ignored)?;
        let chosen = stock
            .rooms
            .iter()
            .flat_map(surfaces)
            .map(|p| p.face)
            .collect::<BTreeSet<_>>();
        let mut pack = Self {
            scan: record.reference.clone(),
            frame: record.frame.clone(),
            tolerance: st.tol,
            count: st.sample.len(),
            ignored: ignored.iter().map(|v| v + 1).collect(),
            other: stock.left_out,
            rooms: stock.rooms,
            points_sum: String::new(),
            selected: chosen
                .iter()
                .map(|&face| Support::new(face, &st.found[face - 1].rows))
                .collect(),
        };
        let index = pack.index()?;
        let proof = Proof::group(&index, &st.sample);
        pack.points_sum = proof.digest();
        pack.validate(&proof)?;
        Ok((pack, proof))
    }
    pub fn index(&self) -> Result<BTreeMap<u64, usize>> {
        let fail = "Unvollständige oder überlappende Messpunktfolgen.";
        self.frame.validate()?;
        self.scan.info.validate()?;
        if self.rooms.is_empty()
            || self.rooms.len() > 12
            || self.selected.len() > 24
            || self.count > 98304
            || !(0.00001..=0.25).contains(&self.tolerance)
        {
            return Err(fail.into());
        }
        let mut unique = BTreeSet::new();
        let mut ids = BTreeMap::new();
        for group in &self.selected {
            if group.face == 0
                || group.face > 24
                || group.spans.is_empty()
                || group.spans.len() > self.count
                || !unique.insert(group.face)
            {
                return Err(fail.into());
            }
            let mut last = 0;
            for &[a, b] in &group.spans {
                if a <= last
                    || b < a
                    || b > self.scan.info.records
                    || b - a >= self.count as u64
                    || ids.len() as u64 + (b - a + 1) > self.count as u64
                {
                    return Err(fail.into());
                }
                last = b;
                for row in a..=b {
                    if ids.insert(row, group.face).is_some() {
                        return Err(fail.into());
                    }
                }
            }
        }
        for r in &self.rooms {
            if !(2..=24).contains(&r.walls.len())
                || r.closed && r.walls.len() < 3
                || !r.height.is_finite()
                || r.height <= 0.
                || r.floor.abs() > 1e9
            {
                return Err(fail.into());
            }
            let belongs =
                |f: usize, p: &bestand::Witness| ids.get(&p.row) == Some(&f) && wolke::valid(p.xyz);
            for f in surfaces(r) {
                if !belongs(f.face, &f.reference)
                    || f.p95 < 0.
                    || f.p95 > self.tolerance + 0.000001
                    || !wolke::valid(f.origin)
                    || (f.normal.iter().map(|v| v * v).sum::<f64>() - 1.).abs() > 1e-6
                    || self
                        .selected
                        .iter()
                        .find(|q| q.face == f.face)
                        .map(|q| q.rows().count())
                        != Some(f.support)
                {
                    return Err(fail.into());
                }
            }
            for w in &r.walls {
                if w.length() < 0.01
                    || w.gaps.len() > 200
                    || !belongs(w.plane.face, &w.top)
                    || w.ends.iter().any(|e| !belongs(w.plane.face, e))
                {
                    return Err(fail.into());
                }
                for g in &w.gaps {
                    if g.width() <= 0.
                        || g.height() <= 0.
                        || g.evidence[0].is_none()
                        || g.evidence[1].is_none()
                        || g.evidence[3].is_none()
                        || g.evidence
                            .iter()
                            .flatten()
                            .any(|p| !belongs(w.plane.face, p))
                    {
                        return Err(fail.into());
                    }
                }
            }
        }
        Ok(ids)
    }
    pub fn validate(&self, p: &Proof) -> Result<()> {
        if p.digest() != self.points_sum || p.count() != self.index()?.len() {
            return Err("Die Punktfolge am Bauteil weicht vom geprüften Original ab.".into());
        }
        for r in &self.rooms {
            for f in surfaces(r) {
                let a = p.face(f.face);
                let witness = |w: &bestand::Witness| {
                    a.binary_search_by_key(&w.row, |v| v.row)
                        .ok()
                        .is_some_and(|i| bestand::Witness::from(&a[i]) == *w)
                };
                if a.len() != f.support
                    || !witness(&f.reference)
                    || a.iter().any(|q| {
                        (0..3)
                            .map(|j| (q.xyz[j] - f.origin[j]) * f.normal[j])
                            .sum::<f64>()
                            .abs()
                            > self.tolerance + 1e-6
                    })
                {
                    return Err("Messfläche und Originalaufnahme weichen voneinander ab.".into());
                }
                for w in r.walls.iter().filter(|s| s.plane.face == f.face) {
                    if !witness(&w.top)
                        || w.ends.iter().any(|p| !witness(p))
                        || w.gaps
                            .iter()
                            .flat_map(|g| g.evidence.iter().flatten())
                            .any(|p| !witness(p))
                    {
                        return Err("Eine Kante verweist auf einen anderen Messpunkt.".into());
                    }
                }
            }
        }
        Ok(())
    }
    // Liest auch große Eingaben stromweise. Höchstens 98 304 Messpunkte behalten.
    pub fn read(&self, source: &Original, pr: &Progress) -> Result<Proof> {
        if self.scan.hash != source.hash {
            return Err("Das Scanoriginal passt nicht zu diesem Bauteil.".into());
        }
        let index = self.index()?;
        let mut proof = Proof::default();
        let mut prev = 0;
        pr.start(self.scan.info.records);
        let info = wolke::read(
            source.input.reader()?,
            self.scan.info.format,
            self.scan.info.unit,
            |i, _| {
                pr.add(i.saturating_sub(prev) as usize);
                prev = i;
                pr.check()
            },
            |v| {
                if let Some(&face) = index.get(&v.row) {
                    proof.points.entry(face).or_default().push(v);
                }
                Ok(())
            },
        )?;
        if info != self.scan.info {
            return Err("Einheit oder Dateiaufbau wurden seit dem Einlesen geändert.".into());
        }
        self.validate(&proof)?;
        Ok(proof)
    }
    pub fn reopen(&self, path: &Path, m: &Library, pr: &Progress) -> Result<Proof> {
        self.scan.validate(m)?;
        let cap = lokal::find(m, &self.scan.hash).ok_or("Das Scanoriginal fehlt.")?;
        let src =
            Input::existing(path, cap, &self.scan.hash).inspect(pr, crate::aufnahme::MAX_MEDIA)?;
        self.read(&src, pr)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Recorded {
    pub room: usize,
    pub wall: usize,
    pub cut: Option<usize>,
    pub item: Item,
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<[f64; 2]>,
}
impl Recorded {
    pub fn live<'a>(&self, p: &'a Plan) -> Option<(&'a Item, f64)> {
        if key(&p.book, self.item.id) != self.key {
            return None;
        }
        let z = p
            .book
            .house
            .as_ref()
            .map_or(0., |h| h.z(h.position(self.item.id)));
        find(p.book.plan(&p.doc, self.item.id), self.item.id).map(|i| (i, z))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub basis: Bundle,
    pub recipe: Recipe,
    pub items: Vec<Recorded>,
    pub plates: Vec<(usize, bool, Body)>,
    pub level: String,
    pub elevation: f64,
}
impl Snapshot {
    fn validate(&self, m: &Library) -> Result<()> {
        self.basis.scan.validate(m)?;
        self.basis.index()?;
        self.recipe.transform.check()?;
        let err = "Bauteil und Messbezug sind widersprüchlich.";
        if self.level.is_empty()
            || self.items.is_empty()
            || self.items.len() > 5000
            || self.plates.len() > 24
            || self.recipe.rooms.len() != self.basis.rooms.len()
        {
            return Err(err.into());
        }
        if self
            .recipe
            .rooms
            .iter()
            .flat_map(|q| &q.walls)
            .flat_map(|w| &w.cuts)
            .any(|c| c.picture.as_ref().is_some_and(|p| !p.check()))
        {
            return Err("Der gespeicherte Bildbefund ist beschädigt.".into());
        }
        let mut keys = BTreeSet::new();
        let mut refs = BTreeSet::new();
        for r in &self.items {
            if r.key.is_empty() || !keys.insert(&r.key) || !refs.insert((r.room, r.wall, r.cut)) {
                return Err(err.into());
            }
        }
        let count = self
            .recipe
            .rooms
            .iter()
            .zip(&self.basis.rooms)
            .enumerate()
            .map(|(i, (q, r))| -> Result<usize> {
                if !q.keep {
                    return Ok(0);
                }
                let (adj, axes) = q.axes(r, &self.recipe.transform)?;
                let mut n = 0;
                for (j, w) in q.walls.iter().enumerate() {
                    if !w.create {
                        continue;
                    }
                    let host = self
                        .items
                        .iter()
                        .find(|it| it.room == i && it.wall == j && it.cut.is_none())
                        .ok_or(err)?;
                    let [a, b] = axes[j];
                    let item = &host.item;
                    if item.kind != Kind::Wall
                        || host.span.is_some_and(|[x, y]| {
                            !x.is_finite()
                                || !y.is_finite()
                                || y <= x
                                || x.abs() > 1e6
                                || y.abs() > 1e6
                        })
                        || item.a.dist(a) > 1e-6
                        || item.b.dist(b) > 1e-6
                        || item.thick != w.thick
                        || item.height != q.height
                    {
                        return Err(err.into());
                    }
                    n += 1;
                    for (k, c) in w.cuts.iter().enumerate() {
                        if c.source.is_some_and(|s| s >= r.walls[j].gaps.len()) {
                            return Err(err.into());
                        }
                        if let Some(kind) = c.label.kind() {
                            let o = &self
                                .items
                                .iter()
                                .find(|a| a.room == i && a.wall == j && a.cut == Some(k))
                                .ok_or(err)?
                                .item;
                            let [a, b] = c.points(&adj.walls[j], &self.recipe.transform, w.thick);
                            if o.host != item.id
                                || o.kind != kind
                                || o.a.dist(a) > 1e-6
                                || o.b.dist(b) > 1e-6
                                || o.thick != w.thick
                                || o.sill != c.sill
                                || o.height != c.height
                            {
                                return Err(err.into());
                            }
                            n += 1;
                        }
                    }
                }
                Ok(n)
            })
            .collect::<Result<Vec<_>>>()?
            .iter()
            .sum::<usize>();
        if count != self.items.len() {
            return Err(err.into());
        }
        kern::validate(&Doc {
            items: self.items.iter().map(|v| v.item.clone()).collect(),
        })?;
        let mut surfaces = BTreeSet::new();
        for (i, top, b) in &self.plates {
            b.check()?;
            if !surfaces.insert((*i, *top)) || b.kind != BodyKind::Slab {
                return Err(err.into());
            }
            let q = self.recipe.rooms.get(*i).ok_or(err)?;
            if !q.keep || !if *top { q.ceiling } else { q.slab } {
                return Err(err.into());
            }
            let adj = q.adjusted(&self.basis.rooms[*i], &self.recipe.transform)?;
            if b.ring.len() != adj.walls.len()
                || b.ring
                    .iter()
                    .zip(&adj.walls)
                    .any(|(p, w)| p.dist(self.recipe.transform.map(w.a)) > 1e-6)
                || b.depth != if *top { q.upper } else { q.lower }
                || (b.z - if *top { q.height + q.upper } else { 0. }).abs() > 1e-6
            {
                return Err(err.into());
            }
        }
        if surfaces.len()
            != self
                .recipe
                .rooms
                .iter()
                .filter(|v| v.keep)
                .map(|v| v.slab as usize + v.ceiling as usize)
                .sum::<usize>()
        {
            return Err(err.into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Receipt {
    pub snapshot: Snapshot,
    pub sum: String,
}
impl Receipt {
    pub fn make(v: Snapshot) -> Result<Self> {
        let sum = checksum(&v)?;
        Ok(Self { snapshot: v, sum })
    }
}
#[derive(Clone, Debug)]
struct Ref(Arc<Receipt>);
impl PartialEq for Ref {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}
impl Serialize for Ref {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}
impl<'de> Deserialize<'de> for Ref {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        Receipt::deserialize(d).map(|r| Self(Arc::new(r)))
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Archive(Vec<Ref>);
impl Archive {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn validate(&self, m: &Library) -> Result<()> {
        if self.0.len() > 2048 {
            return Err("Zu viele Bestandsbelege in diesem Projekt.".into());
        }
        let mut ids = BTreeSet::new();
        for v in &self.0 {
            v.0.snapshot.validate(m)?;
            if v.0.sum != checksum(&v.0.snapshot)?
                || v.0.snapshot.items.iter().any(|a| !ids.insert(&a.key))
            {
                return Err("Prüfsumme oder Kennung im Bestandsbeleg prüfen.".into());
            }
        }
        Ok(())
    }
    pub(super) fn insert(&mut self, v: Receipt) {
        self.0.push(Ref(Arc::new(v)))
    }
    pub(super) fn entries(&self) -> impl DoubleEndedIterator<Item = Arc<Receipt>> + '_ {
        self.0.iter().map(|q| q.0.clone())
    }
    pub(super) fn matching(&self, pack: &Bundle, b: &Book) -> Option<Transform> {
        self.0
            .iter()
            .rev()
            .map(|v| &v.0.snapshot)
            .find(|v| {
                v.basis.scan == pack.scan
                    && v.basis.frame == pack.frame
                    && v.level == b.identity.part("storey", b.index())
            })
            .map(|v| v.recipe.transform.clone())
    }
    /// AUF-15: Messkoordinate im Plan, wenn aus diesem Scan im aktiven
    /// Geschoss schon ein Raum übernommen wurde.
    pub(in crate::laserscan) fn lage(
        &self,
        scan: &str,
        frame: &Frame,
        b: &Book,
        [x, y, z]: Xyz,
    ) -> Option<Xyz> {
        self.0
            .iter()
            .rev()
            .map(|v| &v.0.snapshot)
            .find(|v| {
                v.basis.scan.hash == scan
                    && v.basis.frame == *frame
                    && v.level == b.identity.part("storey", b.index())
            })
            .map(|v| {
                let t = &v.recipe.transform;
                let p = t.map([x, y]);
                [p.x, p.y, z + t.z]
            })
    }
    pub(super) fn exists(&self, pack: &Bundle, i: usize, b: &Book) -> bool {
        let a = &pack.rooms[i];
        self.0.iter().map(|r| &r.0.snapshot).any(|s| {
            s.basis.scan == pack.scan
                && s.level == b.identity.part("storey", b.index())
                && s.basis.rooms.iter().enumerate().any(|(j, r)| {
                    s.recipe.rooms[j].keep
                        && r.walls.len() == a.walls.len()
                        && a.walls.iter().all(|w| {
                            r.walls
                                .iter()
                                .any(|p| p.plane.reference.row == w.plane.reference.row)
                        })
                })
        })
    }
    pub fn contains(&self, b: &Book, id: u32) -> bool {
        let token = key(b, id);
        self.0.iter().any(|v| {
            v.0.snapshot
                .items
                .iter()
                .any(|a| a.key == token && a.item.id == id)
        })
    }
}
