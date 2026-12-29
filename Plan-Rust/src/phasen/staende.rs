//! Unveränderliche Teilmodelle. Dokumente, Medien und Kontodaten werden nicht kopiert.
use super::*;
use crate::{
    detail::Spec,
    identitaet::{Entry, Registry},
};
pub(super) type R<T> = Result<T, String>;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Role {
    Permit,
    Survey,
    Phase,
    #[default]
    Variant,
}
impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Self::Permit => "Genehmigungsplan",
            Self::Survey => "Aufmaß",
            Self::Phase => "Bauzustand",
            Self::Variant => "Variante",
        }
    }
    pub const ALL: [Self; 4] = [Self::Permit, Self::Survey, Self::Phase, Self::Variant];
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub role: Role,
    pub source: String,
    pub revision: u32,
    doc: Doc,
    house: Option<gebaeude::House>,
    volumes: crate::baukoerper::Volumes,
    site: crate::gelaende::Site,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    feet: BTreeMap<u32, crate::platte::boden::Foot>,
    walls: BTreeMap<u32, Spec>,
    windows: BTreeMap<u32, Spec>,
    rooms: crate::raumdaten::RoomBook,
    ids: Vec<Entry>,
    /// LIVE-04: Übrige Bauteile des Stands. Ältere Stände nennen sie nicht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    teile: Option<Box<super::varianten::Teile>>,
    /// BIM-47: Balkone des Stands. Ältere Stände nennen sie nicht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) balkone: Option<crate::balkon::Balkone>,
    /// KI-08: Wohnungen und Bewegungsflächen des Stands. Ältere Stände nennen
    /// sie nicht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    einheiten: Option<crate::einheiten::Einheiten>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    barrierefrei: Option<crate::barrierefrei::Bewegungsflaechen>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    left: u32,
    right: u32,
    key: String,
    choice: String,
    note: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Register {
    pub(super) states: Vec<Snapshot>,
    decisions: Vec<Decision>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) periods: Vec<bauzeit::Period>,
}
fn text_ok(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 96 && !s.chars().any(char::is_control)
}
impl Snapshot {
    pub fn capture(d: &Doc, b: &Book, role: Role, source: &str, revision: u32) -> R<Self> {
        if !text_ok(source) {
            return Err("Quelle oder Bezeichnung mit 1–96 Zeichen angeben.".into());
        }
        Ok(Self {
            role,
            source: source.trim().into(),
            revision,
            doc: d.clone(),
            house: b.house.clone(),
            volumes: b.volumes.clone(),
            site: b.site.clone(),
            feet: b.feet.clone(),
            walls: b.walls.clone(),
            windows: b.windows.clone(),
            rooms: b.rooms.clone(),
            ids: b.identity.entries(d, b),
            teile: Some(Box::new(super::varianten::Teile::aus(b))),
            balkone: Some(b.balkone.clone()),
            einheiten: Some(b.einheiten.clone()),
            barrierefrei: Some(b.barrierefrei.clone()),
        })
    }
    /// LIVE-04: Der Stand nennt alle Bauteile.
    pub(super) fn vollstaendig(&self) -> bool {
        self.teile.is_some()
    }
    /// LIVE-04: Der Stand mit den Projektdaten von heute, etwa Preisen und
    /// Klima. So wird er übernommen, und so wird er gerechnet.
    pub(super) fn im_projekt(&self, projekt: &Book) -> R<(Doc, Book)> {
        let (d, s) = self.model()?;
        let mut b = projekt.clone();
        b.house = s.house;
        b.site = s.site;
        b.volumes = s.volumes;
        b.walls = s.walls;
        b.windows = s.windows;
        b.identity = s.identity;
        b.rooms = s.rooms;
        if let Some(t) = &self.teile {
            b.feet = s.feet;
            t.setzen(&mut b);
        }
        if let Some(x) = &self.balkone {
            b.balkone = x.clone();
        }
        // KI-08
        if let Some(x) = &self.einheiten {
            b.einheiten = x.clone();
        }
        if let Some(x) = &self.barrierefrei {
            b.barrierefrei = x.clone();
        }
        b.sync(&d);
        Ok((d, b))
    }
    pub fn title(&self) -> String {
        format!(
            "R{} · {} · {}",
            self.revision,
            self.role.label(),
            self.source
        )
    }
    pub fn model(&self) -> R<(Doc, Book)> {
        let mut b = Book {
            house: self.house.clone(),
            volumes: self.volumes.clone(),
            site: self.site.clone(),
            feet: self.feet.clone(),
            walls: self.walls.clone(),
            windows: self.windows.clone(),
            rooms: self.rooms.clone(),
            balkone: self.balkone.clone().unwrap_or_default(),
            ..Default::default()
        };
        let d = &self.doc;
        kern::validate(d)?;
        if let Some(h) = &b.house {
            h.check(d)?
        }
        b.identity = Registry::read(self.ids.clone(), d, &b)?;
        b.volumes.validate()?;
        b.volumes.validate_levels(&b)?;
        b.site.validate()?;
        b.volumes.footings.validate(&b)?;
        b.balkone.pruefe(b.house.as_ref().map_or(1, |h| h.levels.len()))?;
        b.volumes.footings.verify(d, &b)?;
        if let Some(f) = &b.volumes.fit {
            f.check_doc(d, &b)?;
        }
        for s in b.walls.values().chain(b.windows.values()) {
            s.range()?;
        }
        Ok((d.clone(), b))
    }
    pub fn base(&self) -> R<Baseline> {
        let (d, b) = self.model()?;
        let mut result = Baseline::read(&d, &b);
        for f in &mut result.0 {
            f.source = format!("R{} {}", self.revision, self.source)
                .chars()
                .take(64)
                .collect();
            if self.balkone.is_none() {
                f.balkone = None;
            }
        }
        Ok(result)
    }
}
impl Register {
    pub(crate) fn validate(&self) -> R<()> {
        if self.states.len() > 48 || self.decisions.len() > 10000 {
            return Err("Umfang der Umbauakte prüfen.".into());
        }
        for (i, s) in self.states.iter().enumerate() {
            if !text_ok(&s.source) || s.revision != i as u32 + 1 {
                return Err("Ungültige Standfolge.".into());
            }
            s.model()?;
        }
        for period in &self.periods {
            period.check(self)?;
        }
        for d in &self.decisions {
            if d.left == d.right
                || [d.left, d.right]
                    .into_iter()
                    .any(|r| r == 0 || r as usize > self.states.len())
                || !text_ok(&d.note)
                || !text_ok(&d.key)
                || !["Übernehmen", "Beibehalten", "Nachmessen"].contains(&d.choice.as_str())
            {
                return Err("Abgleichentscheidung ohne gültige Revision oder Begründung.".into());
            }
        }
        Ok(())
    }
    pub(super) fn state(&self, revision: u32) -> R<&Snapshot> {
        self.states
            .iter()
            .find(|s| s.revision == revision)
            .ok_or("Modellstand fehlt.".into())
    }
    pub(super) fn last(&self, role: Role) -> u32 {
        self.states
            .iter()
            .rev()
            .find(|s| s.role == role)
            .map_or(0, |s| s.revision)
    }
    pub fn decision(&self, l: u32, r: u32, key: &str) -> Option<String> {
        self.decisions
            .iter()
            .rev()
            .find(|d| d.left == l && d.right == r && d.key == key)
            .map(|d| format!("{} · {}", d.choice, d.note))
    }
    pub fn csv(&self) -> String {
        let mut s = String::from("\u{feff}Von;Nach;Kennung;Entscheidung;Begründung\r\n");
        for d in &self.decisions {
            let _ = writeln!(
                s,
                "{};{};{};{};{}",
                d.left,
                d.right,
                crate::kosten::quote(&d.key),
                d.choice,
                crate::kosten::quote(&d.note)
            );
        }
        s
    }
}
impl Plan {
    pub(super) fn save_state(
        &mut self,
        role: Role,
        source: &str,
        from: Option<(&Doc, &Book)>,
    ) -> R<u32> {
        self.floor_change_ready()?;
        let (d, b) = from.unwrap_or((&self.doc, &self.book));
        let mut book = self.book.clone();
        let a = book.renovation.get_or_insert_with(Default::default);
        let rev = a.states.len() as u32 + 1;
        let snap = Snapshot::capture(d, b, role, source, rev)?;
        a.states.push(snap);
        a.validate()?;
        self.try_commit_all(self.doc.clone(), book, false)?;
        Ok(rev)
    }
    pub(super) fn state_base(&mut self, r: u32) -> R<()> {
        self.floor_change_ready()?;
        let mut b = self.book.clone();
        let s = b.renovation.as_ref().ok_or("Akte fehlt.")?.state(r)?;
        let base = s.base()?;
        base.validate()?;
        if base.0.iter().all(|f| f.doc.items.is_empty()) {
            return Err("Leere Referenz.".into());
        }
        b.phases = base;
        self.try_commit_all(self.doc.clone(), b, false)
    }
    pub(super) fn decide_state(
        &mut self,
        l: u32,
        r: u32,
        key: &str,
        choice: &str,
        note: &str,
    ) -> R<()> {
        self.floor_change_ready()?;
        let mut b = self.book.clone();
        let a = b.renovation.as_mut().ok_or("Akte fehlt.")?;
        let q = Report::compare(&a.state(l)?.base()?, &a.state(r)?.base()?);
        if !q
            .rows
            .iter()
            .any(|row| row.stage != Stock && row.key == key)
        {
            return Err("Die gewählte Abweichung fehlt.".into());
        }
        a.decisions.push(Decision {
            left: l,
            right: r,
            key: key.into(),
            choice: choice.into(),
            note: note.trim().into(),
        });
        a.validate()?;
        self.try_commit_all(self.doc.clone(), b, false)
    }
    pub(super) fn restore_state(&mut self, r: u32) -> R<()> {
        self.floor_change_ready()?;
        let akte = self.book.renovation.as_ref().ok_or("Akte fehlt.")?;
        let (d, mut b) = akte.state(r)?.im_projekt(&self.book)?;
        let a = b.renovation.as_mut().ok_or("Akte fehlt.")?;
        let backup = Snapshot::capture(
            &self.doc,
            &self.book,
            Role::Variant,
            &format!("Sicherung vor R{r}"),
            a.states.len() as u32 + 1,
        )?;
        a.states.push(backup);
        a.validate()?;
        let b = Self::checked_identified(&self.doc, &self.book, &d, b)?;
        crate::detail::validate_geometry_edit(&d, &b)?;
        self.commit_identified(d, b, false)?;
        self.select(None);
        self.fit = true;
        Ok(())
    }
}
