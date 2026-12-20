use super::*;

/// Konfiguration in ganzen Millimetern. Das Projekt kann einzelne Maße auch
/// mit Nachkommastellen führen. Die Teilung gilt von Wandanfang A nach B.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::typen) struct Config {
    pub name: String,
    pub size: [u32; 3],
    pub low: [u32; 3],
    pub high: [u32; 3],
    pub frame: u32,
    pub post: u32,
    pub share: u32,
    pub minimum: [u32; 2],
    pub primary: Leaf,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::typen) enum Leaf {
    Left,
    Right,
}
impl Leaf {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Left => "Links",
            Self::Right => "Rechts",
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "A",
            Self::Right => "B",
        }
    }
}
/// Teilung im fertig eingebauten Rahmen. Alle Längen sind Projektmeter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Division {
    pub rim: f64,
    pub post: f64,
    pub from_frame: f64,
    pub left: f64,
    pub right: f64,
    pub height: f64,
    pub active_a: bool,
}
impl Division {
    pub fn glass_area(self) -> f64 {
        (self.left + self.right) * self.height
    }
    pub fn frame_width(self) -> f64 {
        2. * self.rim + self.left + self.right + self.post
    }
    pub fn frame_height(self) -> f64 {
        self.height + 2. * self.rim
    }
    pub fn start(self, reverse: bool) -> f64 {
        if reverse {
            self.frame_width() - self.from_frame
        } else {
            self.from_frame
        }
    }
}
impl Default for Config {
    fn default() -> Self {
        Self {
            name: "Hof · Zweiflügelig".into(),
            size: [1750, 1580, 720],
            low: [1050, 900, 0],
            high: [3100, 2650, 1800],
            frame: 70,
            post: 92,
            share: 500,
            minimum: [325, 425],
            primary: Leaf::Left,
        }
    }
}
impl Config {
    pub fn dims(&self) -> [f64; 3] {
        self.size.map(f64::from)
    }
    pub fn layout(&self, actual: [f64; 3], gap: f64) -> R<Division> {
        let fields = ["Breite", "Höhe", "Brüstung"];
        for i in 0..3 {
            let lo = self.low[i] as f64;
            let hi = self.high[i] as f64;
            let x = actual[i];
            if !(lo - super::super::EPS..=hi + super::super::EPS).contains(&x) {
                return Err(format!(
                    "{} {} außerhalb des Bereichs {} bis {} mm.",
                    fields[i],
                    mm_fmt(x),
                    self.low[i],
                    self.high[i]
                ));
            }
        }
        if !(0.0..=0.25).contains(&gap) {
            return Err("Die Montagefuge ist ungültig.".into());
        }
        let rim = self.frame as f64 * 0.001;
        let post = self.post as f64 * 0.001;
        let width = actual[0] * 0.001 - 2. * (gap + rim) - post;
        let left = width * self.share as f64 * 0.001;
        let right = width - left;
        let height = actual[1] * 0.001 - 2. * (gap + rim);
        if left.min(right) * 1000. + 1e-7 < self.minimum[0] as f64
            || height * 1000. + 1e-7 < self.minimum[1] as f64
        {
            return Err(format!(
                "Die Glaslichte fällt unter {} × {} mm. Fuge, Teilung oder Rohbaumaß ändern.",
                self.minimum[0], self.minimum[1]
            ));
        }
        Ok(Division {
            rim,
            post,
            from_frame: rim + left + post * 0.5,
            left,
            right,
            height,
            active_a: self.primary == Leaf::Left,
        })
    }
    pub fn validate(&self) -> R<()> {
        if self.name.is_empty()
            || self.name.trim() != self.name
            || self.name.chars().count() > 40
            || self
                .name
                .chars()
                .any(|c| c.is_control() || matches!(c, '/' | '\\' | '|' | '<' | '>'))
        {
            return Err("Für die Familie einen kurzen Namen mit bis zu 40 Zeichen wählen.".into());
        }
        for i in 0..3 {
            let minimum = if i == 2 { 0 } else { 250 };
            if self.low[i] < minimum
                || self.low[i] > self.size[i]
                || self.size[i] > self.high[i]
                || self.high[i] > 15_000
            {
                return Err(format!(
                    "{} · Mindestmaß, Vorgabe und Höchstmaß in dieser Reihenfolge angeben.",
                    ["Breite", "Höhe", "Brüstung"][i]
                ));
            }
        }
        if !(20..=300).contains(&self.frame)
            || !(20..=450).contains(&self.post)
            || !(100..=900).contains(&self.share)
            || self.minimum.iter().any(|q| !(25..=5_000).contains(q))
        {
            return Err("Rahmen 20 bis 300 mm, Stulp 20 bis 450 mm, Teilung 10 bis 90 % und positive Glaslichten wählen.".into());
        }
        self.layout(self.dims(), 0.)?;
        // Kein Eintrag darf schon ohne Montagefugen unmöglich sein.
        self.layout(self.low.map(f64::from), 0.)?;
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::typen) struct Entry {
    pub schema: u8,
    pub series: String,
    pub revision: u32,
    pub predecessors: Vec<String>,
    pub config: Config,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Release {
    pub(in crate::typen) entry: Entry,
    pub digest: String,
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|v| v.is_ascii_digit() || matches!(v, b'a'..=b'f'))
}
impl Entry {
    pub fn initial(series: String, config: Config) -> Self {
        Self {
            schema: 1,
            series,
            revision: 1,
            predecessors: Vec::new(),
            config,
        }
    }
    fn validate(&self) -> R<()> {
        if self.schema != 1
            || !hex(&self.series, 32)
            || self.revision == 0
            || self.revision > 1024
            || self.revision as usize != self.predecessors.len() + 1
            || self.predecessors.iter().any(|q| !hex(q, 64))
            || self.predecessors.iter().collect::<BTreeSet<_>>().len() != self.predecessors.len()
        {
            return Err("Ungültige Kennung, Dateiversion oder Versionsfolge.".into());
        }
        self.config.validate()
    }
    pub fn seal(self) -> R<Release> {
        self.validate()?;
        let digest = hash(&serde_json::to_vec(&self).map_err(|e| e.to_string())?);
        Ok(Release {
            entry: self,
            digest,
        })
    }
}
impl Release {
    pub fn validate(&self) -> R<()> {
        self.entry.validate()?;
        let actual = hash(&serde_json::to_vec(&self.entry).map_err(|e| e.to_string())?);
        if self.digest != actual || self.entry.predecessors.contains(&self.digest) {
            return Err(
                "Die Prüfsumme der Fensterfamilie stimmt nicht. Diese Version bleibt gesperrt."
                    .into(),
            );
        }
        Ok(())
    }
    pub fn name(&self) -> &str {
        &self.entry.config.name
    }
    pub fn series(&self) -> &str {
        &self.entry.series
    }
    pub fn revision(&self) -> u32 {
        self.entry.revision
    }
    pub fn title(&self) -> String {
        format!("{} · V{}", self.name(), self.revision())
    }
    pub fn active(&self) -> &'static str {
        self.entry.config.primary.code()
    }
    pub fn share(&self) -> u32 {
        self.entry.config.share
    }
    pub(super) fn successor(&self, config: Config) -> R<Self> {
        self.validate()?;
        if self.entry.config == config {
            return Err("Die Familie ist unverändert.".into());
        }
        let mut next = self.entry.clone();
        next.config = config;
        next.predecessors.push(self.digest.clone());
        next.revision += 1;
        next.seal()
    }
    pub fn admits(&self, prior: &Self) -> R<()> {
        self.validate()?;
        prior.validate()?;
        if self == prior {
            return Ok(());
        }
        let n = prior.revision() as usize;
        if self.series() == prior.series()
            && self.revision() > prior.revision()
            && self.entry.predecessors.get(n - 1) == Some(&prior.digest)
            && self
                .entry
                .predecessors
                .starts_with(&prior.entry.predecessors)
        {
            return Ok(());
        }
        Err("Der Bürostand ist älter oder gehört zu einer abweichenden Versionsfolge.".into())
    }
    pub fn dimension(&self, width: f64, height: f64, sill: f64, gap: f64) -> R<Division> {
        self.entry
            .config
            .layout([width * 1000., height * 1000., sill * 1000.], gap)
    }
    pub fn layout(&self, i: &Item, gap: f64) -> R<Division> {
        self.entry.config.layout(mm(i), gap)
    }
}
impl TypeBook {
    pub(crate) fn uses_families(&self) -> bool {
        self.definitions.values().any(|d| d.family.is_some())
    }
    pub(crate) fn opening_family(&self, id: u32) -> Option<(u32, &Release, u8)> {
        let link = self.links.get(&id)?;
        let def = self.definitions.get(&link.source)?;
        Some((link.source, def.family.as_ref()?, link.local))
    }
    pub(crate) fn division(&self, i: &Item, gap: f64) -> Option<Division> {
        self.opening_family(i.id)?.1.layout(i, gap).ok()
    }
    pub(crate) fn validate_families(&self, doc: &Doc, b: &Book) -> R<()> {
        if !self.definitions.values().any(|v| v.family.is_some()) {
            return Ok(());
        }
        let mut keys = BTreeSet::<&str>::new();
        for d in self.definitions.values() {
            if let Some(q) = &d.family {
                if !keys.insert(q.series()) {
                    return Err(
                        "Je Fensterfamilie einen gemeinsamen Projektstand verwenden.".into(),
                    );
                }
            }
        }
        for index in 0..floors(b.house.as_ref()) {
            let level = floor(doc, b.house.as_ref(), index);
            let walls = level
                .items
                .iter()
                .filter(|v| v.kind == Kind::Wall)
                .map(|v| (v.id, v))
                .collect::<BTreeMap<_, _>>();
            for i in &level.items {
                let Some((_, release, _)) = self.opening_family(i.id) else {
                    continue;
                };
                let w = walls
                    .get(&i.host)
                    .ok_or("Die Wand des Familienfensters fehlt.")?;
                let r = crate::schichten::rahmen_an(w, b, i).ok_or_else(|| {
                    format!(
                        "Fenster #{} · Montagefuge und Wandprofil zuerst klären.",
                        i.id
                    )
                })?;
                release
                    .layout(i, r.fuge)
                    .map_err(|e| format!("Fenster #{} · {e}", i.id))?;
            }
        }
        Ok(())
    }
}
