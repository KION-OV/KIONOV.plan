use super::*;
pub(super) const DISPLAY: f64 = 0.002;
const PIECE: usize = 120_000;
pub(super) const ALL: usize = 480_000;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Registry(pub(crate) BTreeMap<String, Body>);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Purpose {
    #[default]
    Custom,
    Floor,
}
impl Purpose {
    fn custom(&self) -> bool {
        *self == Self::Custom
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Custom => "Freier Körper",
            Self::Floor => "Geschossdecke",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
    pub name: String,
    #[serde(default, skip_serializing_if = "Purpose::custom")]
    pub purpose: Purpose,
    pub sketch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<String>,
    pub form: Form,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) origin: Option<auftrag::Origin>,
}
pub(super) fn level_z(book: &Book, d: &Drawing) -> R<(usize, f64)> {
    let i = d
        .level(book)
        .ok_or("Das Geschoss des Querschnitts fehlt.")?;
    Ok((i, book.house.as_ref().map_or(0., |h| h.z(i))))
}
impl Body {
    pub(super) fn references(&self, k: &str) -> bool {
        self.sketch == k || self.guide.as_deref() == Some(k)
    }
    pub(super) fn source<'a>(&self, map: &'a crate::profil::Registry) -> R<&'a Drawing> {
        map.0
            .get(&self.sketch)
            .ok_or_else(|| "Das Quellprofil fehlt.".into())
    }
    pub(super) fn geometry<'a>(&self, map: &'a crate::profil::Registry) -> R<Solid<'a>> {
        let d = self.source(map)?;
        if !d.shape.outside.closed() {
            return Err("Die Außenkontur des Querschnitts schließen.".into());
        }
        let rail = if let Some(id) = &self.guide {
            if id == &self.sketch {
                return Err("Querschnitt und Leitweg getrennt zeichnen.".into());
            }
            let q = map.0.get(id).ok_or("Der Leitweg fehlt.")?;
            if d.floor != q.floor {
                return Err("Querschnitt und Leitweg müssen im selben Geschoss liegen.".into());
            }
            if !q.shape.holes.is_empty() {
                return Err("Der Leitweg muss eine einzelne offene Kurve sein.".into());
            }
            Some(&q.shape.outside)
        } else {
            None
        };
        GeometryKernel::construct(&d.shape, self.form, rail).map_err(explain)
    }
    fn check(&self, map: &crate::profil::Registry, budget: usize) -> R<(Quantities, usize)> {
        if self.purpose == Purpose::Floor && !matches!(self.form.motion, Motion::Extrude { .. }) {
            return Err("Eine Geschossdecke benötigt eine Extrusion. Für andere Formen „Freier Körper“ wählen.".into());
        }
        if self.name.trim().is_empty()
            || self.name.chars().count() > 80
            || self.name.chars().any(char::is_control)
        {
            return Err("Einen Bauteilnamen mit bis zu 80 Zeichen wählen.".into());
        }
        if let Some(q) = &self.origin {
            q.check()?
        }
        let shape = self.geometry(map)?;
        let count = shape
            .skin(DISPLAY, budget.min(PIECE))
            .map_err(explain)?
            .faces
            .len();
        Ok((shape.quantities, count))
    }
    pub(crate) fn report(&self) -> String {
        format!(
            "{} · {} · {} · {}",
            self.name,
            self.purpose.label(),
            label(self.form.motion),
            dimensions(self.form)
        )
    }
    pub(crate) fn plan<'a>(&'a self, b: &'a Book) -> R<(usize, f64, Solid<'a>)> {
        let g = self.geometry(&b.sketches)?;
        let (ix, z) = level_z(b, self.source(&b.sketches)?)?;
        Ok((ix, z, g))
    }
}
impl Registry {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn validate(&self, b: &Book) -> R<()> {
        if self.0.len() > 2048 {
            return Err("Mehr als 2.048 Profilkörper im Projekt.".into());
        }
        let mut left = ALL;
        for (k, v) in &self.0 {
            if !(3..=72).contains(&k.len())
                || !k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                || b.sketches.0.contains_key(k)
            {
                return Err("Ungültige Kennung des Profilkörpers.".into());
            }
            let (_, n) = v
                .check(&b.sketches, left)
                .map_err(|why| format!("{} · {why}", v.name))?;
            left = left.checked_sub(n).ok_or("Zu viele Flächen im Projekt.")?;
        }
        Ok(())
    }
    pub(crate) fn consequences(
        &self,
        b: &Book,
        key: &str,
        after: Option<&Drawing>,
    ) -> R<Vec<String>> {
        if !self.0.values().any(|v| v.references(key)) {
            return Ok(vec![]);
        }
        let mut profiles = b.sketches.clone();
        let mut messages = vec![];
        if let Some(d) = after {
            profiles.0.insert(key.to_owned(), d.clone());
        }
        let mut left = ALL;
        for item in self.0.values().filter(|v| v.references(key)) {
            let err = |why: String| format!("{} · {why}", item.name);
            let Some(replacement) = after else {
                return Err(err(
                    "Dieses Profil wird noch verwendet. Zuerst den Körper ändern oder entfernen."
                        .into(),
                ));
            };
            let original = b
                .sketches
                .0
                .get(key)
                .ok_or("Der alte Stand des Profils fehlt.")?;
            if replacement.floor != original.floor {
                return Err(err(
                    "Ein verwendetes Profil bleibt im Geschoss des Körpers.".into(),
                ));
            }
            let before = item.geometry(&b.sketches).map_err(&err)?.quantities;
            let (after, n) = item.check(&profiles, left).map_err(err)?;
            left -= n;
            messages.push(format!(
                "{} · {} → {} · Änderung {}",
                item.name,
                mass(before.volume),
                mass(after.volume),
                mass(after.volume - before.volume)
            ))
        }
        if !b.cuts.is_empty() {
            let mut next = b.clone();
            next.sketches = profiles;
            messages.extend(b.cuts.effects(b, &next)?);
        }
        Ok(messages)
    }
    pub(crate) fn mesh(&self, b: &Book, gap: f64, only: Option<usize>) -> Vec<Face> {
        let mut out = b.cuts.mesh(b, gap, only);
        for (key, v) in &self.0 {
            if b.cuts.contains(key) {
                continue;
            }
            let Ok((i, z, geometry)) = v.plan(b) else {
                continue;
            };
            if only.is_some_and(|j| j != i) {
                continue;
            }
            let Ok(skin) = geometry.skin(DISPLAY, PIECE) else {
                continue;
            };
            let base = z + gap * i as f64;
            out.extend(skin.faces.iter().map(|t| {
                let mut color = match v.form.motion {
                    Motion::Extrude { .. } => [130, 178, 183],
                    Motion::Revolve { .. } => [206, 154, 104],
                    Motion::Sweep { .. } => [81, 147, 168],
                };
                if matches!(t.side, Side::Inner(_)) {
                    color = [75, 109, 128]
                }
                // Die Y-Achse des Zeichenblatts wird beim Bildaufbau gespiegelt.
                Face {
                    points: skin.triangle(t).map(|[x, y, d]| (Pt::new(x, y), base + d)),
                    color,
                }
            }))
        }
        out
    }
}
/// Die Prüfung hält die tatsächlichen Quellen fest. Ein gleichnamiges Profil
/// eines anderen Projekts oder ein inzwischen geänderter Weg reicht nicht.
#[derive(Clone, Debug)]
pub(super) struct Receipt {
    uid: String,
    revision: u64,
    floor: String,
    inputs: BTreeMap<String, Drawing>,
    pub key: String,
    pub before: Option<Body>,
    pub after: Option<Body>,
    pub was: Option<Quantities>,
    pub will: Option<Quantities>,
    pub add: Vec<(String, Drawing)>,
    pub effects: Vec<String>,
}
impl Receipt {
    pub(super) fn prepare(
        plan: &Plan,
        old: Option<&str>,
        after: Option<Body>,
        extras: &[(String, Drawing)],
    ) -> R<Self> {
        let b = &plan.book;
        let floor = b.identity.part("storey", b.index());
        let key = old.map(str::to_owned).unwrap_or_else(uid);
        let before = b.solids.0.get(&key).cloned();
        if old.is_some() && before.is_none() {
            return Err("Der Körper ist nicht mehr im Projekt.".into());
        }
        if before == after {
            return Err("Die Maße sind unverändert.".into());
        }
        let mut profiles = b.sketches.clone();
        let mut inputs = BTreeMap::new();
        for (k, d) in extras {
            if d.floor != floor
                || profiles.0.insert(k.clone(), d.clone()).is_some()
                || !after.as_ref().is_some_and(|a| a.references(k))
            {
                return Err("Beispielprofile und Kennungen neu prüfen.".into());
            }
        }
        if !extras.is_empty() {
            profiles.validate(b)?
        }
        for item in before.iter().chain(after.iter()) {
            if item.source(&profiles)?.floor != floor {
                return Err("Das Geschoss des Körpers öffnen.".into());
            }
            for id in std::iter::once(&item.sketch).chain(item.guide.iter()) {
                if let Some(d) = b.sketches.0.get(id) {
                    inputs.insert(id.clone(), d.clone());
                }
            }
        }
        let was = before
            .as_ref()
            .map(|v| v.geometry(&b.sketches).map(|s| s.quantities))
            .transpose()?;
        let will = after
            .as_ref()
            .map(|v| v.check(&profiles, PIECE).map(|q| q.0))
            .transpose()?;
        let mut effects = vec![];
        if !b.cuts.is_empty() {
            let mut work = b.clone();
            work.sketches = profiles;
            if let Some(v) = &after {
                work.solids.0.insert(key.clone(), v.clone());
            } else {
                work.solids.0.remove(&key);
            }
            effects = b.cuts.effects(b, &work)?;
        }
        Ok(Self {
            effects,
            uid: b.meta.uid.clone(),
            revision: plan.revision.current(),
            floor,
            key,
            before,
            after,
            was,
            will,
            inputs,
            add: extras.to_vec(),
        })
    }
    pub(super) fn apply(&self, plan: &mut Plan) -> R<()> {
        if self.uid != plan.book.meta.uid
            || self.revision != plan.revision.current()
            || self.floor != plan.book.identity.part("storey", plan.book.index())
            || plan.book.solids.0.get(&self.key) != self.before.as_ref()
            || self
                .inputs
                .iter()
                .any(|(k, d)| plan.book.sketches.0.get(k) != Some(d))
            || plan.proposal.is_some()
            || plan.job.is_some()
            || plan.group_active()
        {
            return Err("Der Modellstand hat sich geändert. Den Körper neu prüfen.".into());
        }
        let mut b = plan.book.clone();
        for (k, d) in &self.add {
            if b.sketches.0.insert(k.clone(), d.clone()).is_some() {
                return Err("Die Kennung einer Zeichnung ist inzwischen vergeben.".into());
            }
        }
        if let Some(v) = &self.after {
            if Some(v.check(&b.sketches, PIECE)?.0) != self.will {
                return Err("Die Geometrie hat sich seit der Prüfung verändert.".into());
            }
            b.solids.0.insert(self.key.clone(), v.clone());
        } else {
            b.solids.0.remove(&self.key);
        }
        if self.effects != plan.book.cuts.effects(&plan.book, &b)? {
            return Err("Die verknüpften Körper haben sich geändert. Erneut prüfen.".into());
        }
        plan.try_commit_all(plan.doc.clone(), b, false)?;
        plan.out.local = None;
        plan.out.last_folder.clear();
        Ok(())
    }
}
