use super::*;
const MAX_TARGETS: usize = 16;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Registry(pub(crate) BTreeMap<String, Link>);
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reference {
    pub target: String,
    pub key: EdgeKey,
    profiles: [String; 2],
    layout: [Vec<usize>; 2],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Link {
    pub name: String,
    pub tool: String,
    pub targets: Vec<String>,
    pub operation: Operation,
    /// Relativ zum unveränderten Werkzeugprofil, in Projektmetern.
    pub offset: Position,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) reference: Option<Reference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) origin: Option<eingabe::Order>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Outcome {
    pub id: String,
    pub name: String,
    pub floor: String,
    pub level: usize,
    pub original: f64,
    pub material: f64,
    pub overlap: f64,
    pub result: Boundary,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ResultSet {
    pub tool: String,
    pub tool_name: String,
    pub tool_volume: f64,
    pub targets: Vec<Outcome>,
    pub tracked: Option<Segment>,
}
impl Outcome {
    pub fn report(&self) -> String {
        format!(
            "{} · {} · {} → {} · Änderung {}",
            self.floor,
            self.name,
            mass(self.original),
            mass(self.material),
            mass(self.material - self.original)
        )
    }
    pub fn middle(&self) -> Option<f64> {
        self.result.bounds().map(|(a, b)| (a[2] + b[2]) * 0.5)
    }
}
impl ResultSet {
    pub fn volume(&self) -> f64 {
        self.targets.iter().map(|x| x.material).sum()
    }
    pub fn original(&self) -> f64 {
        self.targets.iter().map(|x| x.original).sum()
    }
    pub fn require_material(&self, op: Operation) -> R<()> {
        for q in &self.targets {
            if q.result.empty() {
                return Err(format!(
                    "{} · Es bleibt kein Material. Bitte Lage oder Verfahren ändern.",
                    q.name
                ));
            }
            if op == Operation::Difference && q.overlap <= 1e-12 {
                return Err(format!(
                    "{} · Das Werkzeug schneidet kein Volumen. Lage und Höhe prüfen.",
                    q.name
                ));
            }
        }
        Ok(())
    }
    fn count(&self) -> usize {
        self.targets.iter().map(|q| q.result.faces.len()).sum()
    }
}
impl Reference {
    pub fn at(book: &Book, target: &str, tool: &str, key: EdgeKey) -> R<Self> {
        let profiles = [
            part(book, target)?.sketch.clone(),
            part(book, tool)?.sketch.clone(),
        ];
        let count = |id: &str| -> R<Vec<usize>> {
            let d = book.sketches.0.get(id).ok_or("Das Bezugsprofil fehlt.")?;
            Ok(d.shape.rings().map(|r| r.edges.len()).collect())
        };
        let layout = [count(&profiles[0])?, count(&profiles[1])?];
        Ok(Self {
            target: target.to_owned(),
            key,
            profiles,
            layout,
        })
    }
}
impl Link {
    pub fn report(&self) -> String {
        format!(
            "{} · {} · {} Zielkörper · Δ {}",
            self.name,
            caption(self.operation),
            self.targets.len(),
            vector(self.offset)
        )
    }
    pub fn bodies(&self) -> impl Iterator<Item = &str> {
        self.targets
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(self.tool.as_str()))
    }
    pub fn displaced(&self, b: &Book) -> R<(Profile, Form)> {
        let (_, v) = place(b, &self.tool)?;
        let [dx, dy, dz] = self.offset;
        let mut f = v.form;
        f.base += dz;
        Ok((v.drawing.transform(|q| q + p(dx, dy)), f))
    }
    pub fn calculate(&self, b: &Book) -> R<ResultSet> {
        if self.name.trim().is_empty()
            || self.name.chars().count() > 80
            || self.name.chars().any(char::is_control)
        {
            return Err("Der Name darf bis zu 80 sichtbare Zeichen enthalten.".into());
        }
        if self.tool.is_empty() {
            return Err("Einen Profilkörper als Werkzeug auswählen.".into());
        }
        if self.targets.is_empty() || self.targets.len() > MAX_TARGETS {
            return Err("Einen bis 16 Zielkörper auswählen.".into());
        }
        if self.operation == Operation::Union && self.targets.len() > 1 {
            return Err("Für eine Vereinigung genau ein Ziel wählen. Das Werkzeug darf nur einmal zur Menge beitragen.".into());
        }
        if self.bodies().collect::<BTreeSet<_>>().len() != 1 + self.targets.len() {
            return Err("Ziele und Werkzeug müssen unterschiedliche Körper sein.".into());
        }
        if self.offset.iter().any(|d| !(d.abs() <= 1_000_000.)) {
            return Err("Der Werkzeugversatz ist ungültig.".into());
        }
        if let Some(q) = &self.origin {
            q.validate()?
        }
        let (draw, form) = self.displaced(b)?;
        let tool = Operand {
            drawing: &draw,
            form,
        };
        let tool_name = part(b, &self.tool)?.name.clone();
        let tool_volume = operand_volume(tool)?;
        let mut targets = Vec::new();
        let mut count = 0;
        for id in &self.targets {
            let (level, target) = place(b, id)?;
            let original = operand_volume(target)?;
            let name = part(b, id)?.name.clone();
            let result = GeometryKernel::combine(target, tool, self.operation)
                .map_err(|why| format!("{name} · {}", problem(why)))?;
            count += result.faces.len();
            if count > super::super::modell::ALL {
                return Err("Ergebnis enthält zu viele Flächen.".into());
            }
            let material = result.volume;
            let overlap = match self.operation {
                Operation::Union => original + tool_volume - material,
                Operation::Difference => original - material,
                Operation::Intersection => material,
            }
            .clamp(0., original.min(tool_volume));
            targets.push(Outcome {
                id: id.clone(),
                name,
                level,
                floor: b.level_name(level).to_owned(),
                original,
                material,
                overlap,
                result,
            });
        }
        let mut tracked = None;
        if let Some(r) = &self.reference {
            let message="Die gemerkte Kante ist nicht mehr eindeutig. Bezug lösen oder die Ausgangsform wiederherstellen.";
            if r != &Reference::at(b, &r.target, &self.tool, r.key)? {
                return Err(message.into());
            }
            let out = targets.iter().find(|q| q.id == r.target).ok_or(message)?;
            tracked = Some(
                *out.result
                    .edges
                    .iter()
                    .find(|s| s.key == r.key)
                    .ok_or(message)?,
            );
        }
        Ok(ResultSet {
            tool: self.tool.clone(),
            tool_name,
            tool_volume,
            targets,
            tracked,
        })
    }
    fn verified(&self, b: &Book) -> R<ResultSet> {
        let result = self.calculate(b)?;
        result.require_material(self.operation)?;
        Ok(result)
    }
}
impl Registry {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn contains(&self, id: &str) -> bool {
        self.0.values().any(|q| q.bodies().any(|k| k == id))
    }
    fn structure(&self, b: &Book) -> R<()> {
        if self.0.len() > 128 {
            return Err("Mehr als 128 Verschneidungen im Modell.".into());
        }
        let mut ids = BTreeSet::new();
        for (k, v) in &self.0 {
            if !(3..=72).contains(&k.len())
                || !k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                || b.solids.0.contains_key(k)
                || b.sketches.0.contains_key(k)
            {
                return Err("Ungültige Kennung einer Verschneidung.".into());
            }
            for body in v.bodies() {
                let item = part(b, body)?;
                if !ids.insert(body) {
                    return Err(format!("{} wird schon verwendet. Einem Werkzeug alle seine Ziele zusammen zuordnen.",item.name));
                }
            }
        }
        Ok(())
    }
    pub(crate) fn validate(&self, b: &Book) -> R<()> {
        self.structure(b)?;
        let mut remaining = super::super::modell::ALL;
        for link in self.0.values() {
            remaining = remaining
                .checked_sub(link.verified(b)?.count())
                .ok_or("Die Verschneidungen erzeugen zu viele Flächen.")?;
        }
        Ok(())
    }
    pub(crate) fn elevations_changed(&self, before: &Book, b: &Book) -> bool {
        self.0.values().flat_map(|v| v.bodies()).any(|id| {
            let level = |q: &Book| place(q, id).map(|(i, f)| (i, f.form.base)).ok();
            level(before) != level(b)
        })
    }
    pub(crate) fn effects(&self, before: &Book, after: &Book) -> R<Vec<String>> {
        let mut messages = vec![];
        self.structure(after)?;
        for link in self.0.values() {
            if !link.bodies().any(|k| {
                let a = place(before, k).ok();
                let b = place(after, k).ok();
                match (a, b) {
                    (Some((i, u)), Some((j, v))) => {
                        i != j || u.form != v.form || u.drawing != v.drawing
                    }
                    _ => true,
                }
            }) {
                continue;
            }
            let old = link.verified(before)?;
            let now = link.verified(after)?;
            for (prev, q) in old.targets.iter().zip(&now.targets) {
                if prev != q {
                    messages.push(format!(
                        "{} · {} · {} · nach Verschneidung {} → {} · Schnittbereich {}",
                        link.name,
                        q.name,
                        q.floor,
                        mass(prev.material),
                        mass(q.material),
                        if prev.result == q.result {
                            "gleich"
                        } else {
                            "geändert"
                        }
                    ))
                }
            }
            if let (Some(a), Some(b)) = (old.tracked, now.tracked) {
                if a != b {
                    messages.push(format!(
                        "Bezugskante · {} → {} · Anfang {}",
                        meter(length(&a)),
                        meter(length(&b)),
                        vector(b.start)
                    ))
                }
            }
        }
        Ok(messages)
    }
    pub(crate) fn mesh(&self, b: &Book, gap: f64, only: Option<usize>) -> Vec<Face> {
        let mut faces = Vec::new();
        for pair in self.0.values() {
            let Ok(results) = pair.verified(b) else {
                continue;
            };
            for row in results.targets {
                if only.is_some_and(|s| s != row.level) {
                    continue;
                }
                let dz = row.level as f64 * gap;
                faces.extend(row.result.faces.iter().map(|t| {
                    let points = row
                        .result
                        .triangle(t)
                        .map(|[x, y, z]| (Pt::new(x, y), z + dz));
                    let color = if t.source.tool {
                        [181, 122, 67]
                    } else {
                        [115, 173, 179]
                    };
                    Face { points, color }
                }));
            }
        }
        faces
    }
}
/// Zusätzliche Zeichnungen sind bis zur Übernahme ausschließlich Teil des
/// Entwurfs. Der Befehl erzeugt drei Körper und ihre Verknüpfung gemeinsam.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Seed {
    pub sketches: Vec<(String, Drawing)>,
    pub solids: Vec<(String, Body)>,
}
impl Seed {
    fn add(
        &mut self,
        book: &Book,
        i: usize,
        name: &str,
        shape: Profile,
        z: f64,
        height: f64,
        offset: Point,
    ) -> String {
        let sketch = uid();
        let k = uid();
        self.sketches.push((
            sketch.clone(),
            Drawing {
                title: format!("{name} · Kontur"),
                floor: book.identity.part("storey", i),
                z,
                shape,
                source: None,
            },
        ));
        self.solids.push((
            k.clone(),
            Body {
                name: name.into(),
                purpose: if name.ends_with("Decke") {
                    Purpose::Floor
                } else {
                    Purpose::Custom
                },
                sketch,
                guide: None,
                form: Form {
                    base: z,
                    motion: Motion::Extrude { height, offset },
                },
                origin: None,
            },
        ));
        k
    }
    pub fn for_link(&self, q: &Link) -> Self {
        let solids = self
            .solids
            .iter()
            .filter(|(k, _)| q.bodies().any(|id| k == id))
            .cloned()
            .collect::<Vec<_>>();
        let sketches = self
            .sketches
            .iter()
            .filter(|(k, _)| solids.iter().any(|(_, b)| b.references(k)))
            .cloned()
            .collect();
        Self { solids, sketches }
    }
    pub fn install(&self, b: &mut Book) -> R<()> {
        for (k, v) in &self.sketches {
            if b.sketches.0.insert(k.clone(), v.clone()).is_some() {
                return Err("Kennung des Profils schon vergeben.".into());
            }
        }
        for (k, v) in &self.solids {
            if b.solids.0.insert(k.clone(), v.clone()).is_some() {
                return Err("Kennung des Körpers schon vergeben.".into());
            }
        }
        Ok(())
    }
    pub fn example(book: &Book) -> R<(Self, Link)> {
        let mut seed = Seed::default();
        let (first, second, step, offset) =
            if let Some(h) = book.house.as_ref().filter(|h| h.levels.len() >= 2) {
                let first = book.index().min(h.levels.len() - 2);
                (first, first + 1, h.z(first + 1) - h.z(first), 0.)
            } else {
                (0, 0, 3.33, 3.33)
            };
        if !(0.7..=50.).contains(&step) {
            return Err("Für das Schachtbeispiel zwei benachbarte Geschosse wählen.".into());
        }
        let rectangle = |x: f64, y: f64, w: f64, h: f64| -> R<Path> {
            Path::polygon(&[p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)])
                .map_err(crate::profil::cause)
        };
        let plate = Profile {
            outside: rectangle(18., 1., 10., 7.)?,
            holes: vec![rectangle(19., 5., 1.35, 2.4)?],
        };
        let bottom = seed.add(
            book,
            first,
            "Untere Decke",
            plate.clone(),
            -0.26,
            0.26,
            p(0., 0.),
        );
        let top = seed.add(
            book,
            second,
            "Obere Decke",
            plate,
            offset - 0.22,
            0.22,
            p(0., 0.),
        );
        let q = Profile::new(rectangle(21., 2.8, 1.20, 0.80)?);
        let tool = seed.add(
            book,
            first,
            "Schräger Schacht",
            q,
            -0.6,
            step + 1.2,
            p(1.2, 0.5),
        );
        let link = Link {
            name: "Durchbruch in zwei Decken".into(),
            targets: vec![bottom, top],
            tool,
            operation: Operation::Difference,
            offset: [0.; 3],
            reference: None,
            origin: None,
        };
        Ok((seed, link))
    }
}
pub(super) fn ready(p: &Plan) -> R<()> {
    if p.proposal.is_some()
        || p.job.is_some()
        || p.group_active()
        || p.drag.is_some()
        || p.bau.inputs.is_some()
        || p.anchor.is_some()
        || p.edit
            .as_ref()
            .is_some_and(|v| crate::app::find(&p.doc, v.id) != Some(v))
    {
        return Err("Die aktuelle Änderung zuerst beenden.".into());
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Receipt {
    uid: String,
    revision: u64,
    floor: String,
    pub key: String,
    pub before: Option<Link>,
    pub after: Option<Link>,
    pub old: Option<ResultSet>,
    pub result: Option<ResultSet>,
    sources: Vec<(String, Body, Drawing)>,
    pub add: Seed,
}
impl Receipt {
    pub fn prepare(p: &Plan, key: String, after: Option<Link>, seed: &Seed) -> R<Self> {
        ready(p)?;
        let b = &p.book;
        let before = b.cuts.0.get(&key).cloned();
        if before == after {
            return Err("Die Verknüpfung ist unverändert.".into());
        }
        let mut work = b.clone();
        seed.install(&mut work)?;
        if !seed.solids.is_empty() {
            work.sketches.validate(&work)?;
            work.solids.validate(&work)?;
        }
        let old = before.as_ref().map(|x| x.verified(b)).transpose()?;
        if let Some(q) = &after {
            if seed.solids.iter().any(|(s, _)| !q.bodies().any(|k| k == s)) {
                return Err("Der Entwurf enthält eine nicht benötigte Ausgangsform. Bitte die Auswahl prüfen.".into());
            }
            work.cuts.0.insert(key.clone(), q.clone());
        } else {
            if before.is_none() || !seed.solids.is_empty() {
                return Err("Keine Verknüpfung zum Lösen.".into());
            }
            work.cuts.0.remove(&key);
        }
        work.cuts.structure(&work)?;
        let result = after.as_ref().map(|x| x.verified(&work)).transpose()?;
        let mut sources = vec![];
        for id in before
            .iter()
            .chain(after.iter())
            .flat_map(Link::bodies)
            .collect::<BTreeSet<_>>()
        {
            let v = part(&work, id)?;
            sources.push((id.to_owned(), v.clone(), v.source(&work.sketches)?.clone()))
        }
        Ok(Self {
            uid: b.meta.uid.clone(),
            revision: p.revision.current(),
            floor: b.identity.part("storey", b.index()),
            key,
            before,
            after,
            old,
            result,
            sources,
            add: seed.clone(),
        })
    }
    pub fn apply(&self, p: &mut Plan, current: Option<Link>) -> R<()> {
        if self.after != current
            || self.revision != p.revision.current()
            || self.uid != p.book.meta.uid
            || self.floor != p.book.identity.part("storey", p.book.index())
            || *self != Self::prepare(p, self.key.clone(), current, &self.add)?
        {
            return Err(
                "Ein Körper oder eine Eingabe hat sich seit der Prüfung geändert. Erneut prüfen."
                    .into(),
            );
        }
        let mut b = p.book.clone();
        self.add.install(&mut b)?;
        if let Some(v) = &self.after {
            b.cuts.0.insert(self.key.clone(), v.clone());
        } else {
            b.cuts.0.remove(&self.key);
        }
        p.try_commit_all(p.doc.clone(), b, false)?;
        p.out.local = None;
        p.out.last_folder.clear();
        Ok(())
    }
}
