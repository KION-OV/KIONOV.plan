use super::*;
impl Profile {
    pub fn from_wall(w: &Item, b: &Book) -> Self {
        Self {
            key: b.identity.part("item", w.id),
            ..Self::default()
        }
    }
    pub fn straight(&self) -> bool {
        self.bow.abs() < EPS
    }
    pub fn build(&self, b: &Book, w: &Item, holes: &[&Item]) -> R<Wall> {
        let id = w.id;
        if self.key != b.identity.part("item", id) {
            return Err(format!("Die Bezugskante der Wand #{id} wurde ersetzt."));
        }
        self.am_dach(b, w, holes)
    }
    /// Ohne Abgleich der Bauteilkennung. Die 3D-Ansicht arbeitet mit einem
    /// Auszug des Projekts, in dem nur die Kennungen der Geschosse stehen.
    pub fn am_dach(&self, b: &Book, w: &Item, holes: &[&Item]) -> R<Wall> {
        let id = w.id;
        let roof = self.head.as_ref().and_then(|head| {
            let f = b.volumes.bodies.iter().find(|f| f.id == head.roof)?;
            let z = b.house.as_ref().map_or(0., |h| h.z(b.level(id)));
            Some((f, f.z(b) - z))
        });
        Wall::build(w, holes, self, roof)
    }
    pub fn from_plan(&self, d: &Doc, b: &Book, id: u32) -> R<Wall> {
        let d = b.plan(d, id);
        let item = d
            .items
            .iter()
            .find(|w| w.id == id && w.kind == Kind::Wall)
            .ok_or_else(|| format!("Wand #{id} fehlt."))?;
        let holes = d
            .items
            .iter()
            .filter(|o| o.host == id && o.kind.is_opening())
            .collect::<Vec<_>>();
        self.build(b, item, &holes)
    }
}
impl Profiles {
    pub fn verify(&self, d: &Doc, b: &Book) -> R<()> {
        if self.is_empty() {
            return Ok(());
        }
        self.check()?;
        let mut found = BTreeSet::new();
        let mut count = 0usize;
        for i in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
            let doc = b.house.as_ref().map_or(d, |h| h.doc(d, i));
            let mut cuts = BTreeMap::new();
            for w in doc
                .items
                .iter()
                .filter(|w| w.kind.is_opening() && self.0.contains_key(&w.host))
            {
                cuts.entry(w.host).or_insert_with(Vec::new).push(w)
            }
            for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
                let Some(profile) = self.0.get(&w.id) else {
                    continue;
                };
                if !found.insert(w.id) {
                    return Err(format!("Wand #{} kommt mehrfach vor.", w.id));
                }
                let wall =
                    profile.build(b, w, cuts.get(&w.id).map(Vec::as_slice).unwrap_or_default())?;
                let faces = wall.estimate(TOL);
                if faces > 1_200_000 {
                    return Err(format!("Wand #{} hat zu viele Teilflächen.", w.id));
                }
                count = count.saturating_add(faces);
                if count > 2_500_000 {
                    return Err(
                        "Die Auflösung der Wandformen überschreitet das Projektbudget.".into(),
                    );
                }
                if !profile.straight()
                    && b.volumes
                        .footings
                        .items
                        .iter()
                        .any(|f| f.tie.as_ref().is_some_and(|t| t.number == w.id))
                {
                    return Err(format!("Wand #{} ist mit einem geraden Streifenfundament verbunden. Bindung zuerst prüfen und lösen.",w.id));
                }
            }
        }
        if let Some(id) = self.0.keys().find(|id| !found.contains(*id)) {
            return Err(format!(
                "Wand #{id} fehlt. Vor dem Löschen die Wandform lösen."
            ));
        }
        Ok(())
    }
}
impl Wall {
    /// Eine glatte Darstellung hat keine offenen Kanten. Für Schnitt,
    /// IFC und Bild nutzen wir dasselbe Ziel für den Stich der Achse.
    pub fn net(&self) -> R<Geometry> {
        self.mesh(TOL)
    }
    pub fn elevation(&self, b: &Book) -> f64 {
        b.house.as_ref().map_or(0., |h| h.z(b.level(self.id)))
    }
}
pub(crate) const TOL: f64 = 0.00015;
