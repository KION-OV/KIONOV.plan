use super::*;
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Registry(pub(crate) BTreeMap<String, Drawing>);
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Drawing {
    pub title: String,
    pub floor: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub z: f64,
    pub shape: Profile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<auftrag::Origin>,
}
fn is_zero(v: &f64) -> bool {
    *v == 0.
}
impl Drawing {
    fn check(&self) -> R<Measure> {
        mass::height(self.z)?;
        if self.title.trim().is_empty()
            || self.title.chars().count() > 80
            || self.title.chars().any(char::is_control)
        {
            return Err("Einen Profilnamen mit bis zu 80 Zeichen angeben.".into());
        }
        if let Some(q) = &self.source {
            q.validate()?
        }
        inspect(&self.shape).map_err(cause)
    }
    pub(crate) fn level(&self, b: &Book) -> Option<usize> {
        (0..b.house.as_ref().map_or(1, |h| h.levels.len()))
            .find(|i| b.identity.part("storey", i) == self.floor)
    }
    pub(crate) fn report(&self) -> String {
        let text = match self.check() {
            Ok(m) => m.summary(),
            Err(e) => e,
        };
        let edges = self.shape.rings().map(|r| r.edges.len()).sum::<usize>();
        format!(
            "{} · {edges} Kanten · UK {} mm · {text}",
            self.title,
            mm(self.z)
        )
    }
}
impl Registry {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn validate(&self, b: &Book) -> R<()> {
        if self.0.len() > 4096
            || self
                .0
                .values()
                .map(|d| d.shape.rings().map(|r| r.edges.len()).sum::<usize>())
                .sum::<usize>()
                > 250_000
        {
            return Err("Grenze für Konstruktionen in dieser Projektversion erreicht.".into());
        }
        self.levels(b)?;
        for (key, d) in &self.0 {
            if !(3..=72).contains(&key.len())
                || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            {
                return Err("Ungültige Kennung der Konstruktionskurve.".into());
            }
            d.check()?;
        }
        Ok(())
    }
    pub(crate) fn levels(&self, b: &Book) -> R<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let levels: std::collections::BTreeSet<_> =
            (0..b.house.as_ref().map_or(1, |h| h.levels.len()))
                .map(|i| b.identity.part("storey", i))
                .collect();
        if let Some(c) = self.0.values().find(|f| !levels.contains(&f.floor)) {
            return Err(format!(
                "{} verweist auf ein fehlendes Geschoss. Profil vorher verschieben oder entfernen.",
                c.title
            ));
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Receipt {
    uid: String,
    revision: u64,
    floor: String,
    pub key: String,
    pub before: Option<Drawing>,
    pub after: Option<Drawing>,
    pub(super) result: Option<Measure>,
    pub effects: Vec<String>,
}
impl Receipt {
    pub fn preview(plan: &Plan, old: Option<&str>, after: Option<Drawing>) -> R<Self> {
        let floor = plan.book.identity.part("storey", plan.book.index());
        let before = if let Some(id) = old {
            Some(
                plan.book
                    .sketches
                    .0
                    .get(id)
                    .ok_or("Das gewählte Profil fehlt.")?
                    .clone(),
            )
        } else {
            None
        };
        if before == after {
            return Err("Keine Änderung am Profil.".into());
        }
        if before.as_ref().is_some_and(|v| v.floor != floor) {
            return Err("Zum Geschoss des Profils wechseln.".into());
        }
        let key = old
            .map(str::to_string)
            .unwrap_or_else(crate::baukoerper::uid);
        if after
            .as_ref()
            .is_some_and(|v| v.level(&plan.book).is_none())
        {
            return Err("Zielgeschoss fehlt.".into());
        }
        let result = after.as_ref().map(Drawing::check).transpose()?;
        let effects = plan
            .book
            .solids
            .consequences(&plan.book, &key, after.as_ref())?;
        Ok(Self {
            uid: plan.book.meta.uid.clone(),
            revision: plan.revision.current(),
            floor,
            key,
            before,
            after,
            result,
            effects,
        })
    }
    pub fn apply(&self, plan: &mut Plan) -> R<()> {
        if self.uid != plan.book.meta.uid
            || self.revision != plan.revision.current()
            || self.floor != plan.book.identity.part("storey", plan.book.index())
            || plan.book.sketches.0.get(&self.key) != self.before.as_ref()
            || plan.proposal.is_some()
            || plan.job.is_some()
        {
            return Err("Die Zeichnung hat sich geändert. Den Stand erneut prüfen.".into());
        }
        let mut book = plan.book.clone();
        if let Some(d) = &self.after {
            d.check()?;
            book.sketches.0.insert(self.key.clone(), d.clone());
        } else {
            book.sketches.0.remove(&self.key);
        }
        plan.try_commit_all(plan.doc.clone(), book, false)?;
        plan.out.local = None;
        plan.out.last_folder.clear();
        Ok(())
    }
}
