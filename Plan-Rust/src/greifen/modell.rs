use super::*;
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Basis {
    pub original: Item,
    pub wall: Item,
    pub floor: usize,
    pub label: String,
    pub z: f64,
    pub stable: String,
    pub prior: Size,
    pub length: f64,
    pub axis: Pt,
    pub normal: Pt,
    pub reverse: bool,
    pub neighbours: Vec<Item>,
    pub gap: f64,
    /// DET-05: Abstand des Stocks unten und oben.
    pub gaps: [f64; 2],
    pub recess: f64,
    pub frame: f64,
    pub family: Option<crate::typen::familie::Release>,
    pub uid: String,
    pub revision: u64,
    pub epoch: u64,
}
impl Basis {
    pub fn from(p: &Plan, id: u32) -> R<Self> {
        let b = &p.book;
        let original = find(&p.doc, id)
            .filter(|v| v.kind.is_opening())
            .cloned()
            .ok_or("Im aktiven Geschoss ein Fenster oder eine Tür wählen.")?;
        let wall = find(&p.doc, original.host)
            .filter(|v| v.kind == Kind::Wall)
            .cloned()
            .ok_or("Die zugehörige Wand fehlt.")?;
        let length = wall.a.dist(wall.b);
        if length < 0.001 {
            return Err("Die Wand ist zu kurz.".into());
        }
        let axis = (wall.b - wall.a) * (1. / length);
        let normal = Pt::new(-axis.y, axis.x);
        let x = dot(original.a - wall.a, axis);
        let y = dot(original.b - wall.a, axis);
        let prior = Size {
            left: x.min(y),
            width: original.a.dist(original.b),
            sill: original.sill,
            height: original.height,
        };
        let neighbours = p
            .doc
            .items
            .iter()
            .filter(|v| v.host == wall.id && v.id != id && v.kind.is_opening())
            .cloned()
            .collect::<Vec<_>>();
        let mut openings = neighbours.iter().collect::<Vec<_>>();
        openings.push(&original);
        let mesh = crate::schichten::einzelwand(&p.doc, b, &wall, &openings)
            .ok_or("Wandaufbau unklar.")?;
        let frame = mesh.rahmen.get(&id);
        let gap = frame.map_or(0., |f| f.fuge);
        let gaps = frame.map_or([0., 0.], |f| [f.unten, f.oben]);
        let recess = frame.map_or(0., |f| f.mitte);
        let frame = frame.map_or((wall.thick * 0.5).min(0.055), |f| f.halb);
        let floor = b.index();
        let label = b.level_name(floor).to_owned();
        let z = b.house.as_ref().map_or(0., |h| h.z(floor));
        Ok(Self {
            original,
            wall,
            floor,
            label,
            z,
            stable: b.identity.part("item", id),
            prior,
            length,
            axis,
            normal,
            reverse: x > y,
            neighbours,
            gap,
            gaps,
            recess,
            frame,
            family: b.types.opening_family(id).map(|(_, q, _)| q.clone()),
            uid: b.meta.uid.clone(),
            revision: p.revision.current(),
            epoch: p.revision.epoch(),
        })
    }
    pub fn position(&self, s: f64) -> Pt {
        self.wall.a + self.axis * s
    }
    pub fn range(&self, item: &Item) -> [f64; 2] {
        let a = dot(self.axis, item.a - self.wall.a);
        let b = dot(self.axis, item.b - self.wall.a);
        [a.min(b), a.max(b)]
    }
    pub fn valid(&self, s: Size) -> R<()> {
        if [s.left, s.width, s.sill, s.height]
            .into_iter()
            .any(|q| !q.is_finite())
        {
            return Err("Ungültiges Maß. Einheiten kontrollieren.".into());
        }
        let min = 0.001;
        if s.width < min || s.height < min {
            return Err("Breite und Höhe müssen mindestens 1 mm betragen.".into());
        }
        if s.left < -1e-8 || s.right() > self.length + 1e-8 {
            return Err(format!(
                "Öffnung reicht über das Wandende. Wandlänge {}.",
                mm(self.length)
            ));
        }
        if s.sill < 0. {
            return Err("Unterkante liegt unter der Bezugsebene. Höhe prüfen.".into());
        }
        if s.head() > self.wall.height + 1e-8 {
            return Err(format!(
                "Oberkante {} · Wand endet bei {}. Um {} reduzieren.",
                mm(s.head()),
                mm(self.wall.height),
                mm(s.head() - self.wall.height)
            ));
        }
        let hoch = self.gaps[0] + self.gaps[1];
        if s.width <= 2. * self.gap || s.height <= hoch {
            return Err(format!(
                "Die Montagefugen von je {} lassen keinen Platz für den Rahmen.",
                mm(self.gap)
            ));
        }
        if let Some(q) = &self.family {
            q.dimension(s.width, s.height, s.sill, self.gap)?;
        }
        if self.gap > 0.
            && (s.width <= 2. * (self.gap + 0.065) || s.height <= hoch + 0.13)
        {
            return Err(
                "Für Fuge und Rahmen bleibt zu wenig Platz. Rohbauöffnung vergrößern.".into(),
            );
        }
        for v in &self.neighbours {
            let [a, b] = self.range(v);
            if s.left < b - 1e-8 && s.right() > a + 1e-8 {
                return Err(format!(
                    "Überlappt {} #{} auf Wand #{} um {}. Lage oder Breite ändern.",
                    typ(v),
                    v.id,
                    self.wall.id,
                    mm(s.right().min(b) - s.left.max(a))
                ));
            }
        }
        Ok(())
    }
    pub fn item(&self, s: Size) -> R<Item> {
        self.valid(s)?;
        let mut v = self.original.clone();
        if (s.width - self.prior.width).abs() > 1e-11 || (s.left - self.prior.left).abs() > 1e-11 {
            v.a = self.position(s.left);
            v.b = self.position(s.right());
            if self.reverse {
                std::mem::swap(&mut v.a, &mut v.b)
            }
        }
        v.sill = s.sill;
        v.height = s.height;
        Ok(v)
    }
    pub fn preview(&self, p: &Plan, s: Size) -> R<Preview> {
        let mut replacement = self.item(s)?;
        let subjects = |item: &Item| -> R<Vec<Layer>> {
            let mut list = self.neighbours.iter().collect::<Vec<_>>();
            list.push(item);
            let wall = crate::schichten::einzelwand(&p.doc, &p.book, &self.wall, &list)
                .ok_or("Anschlüsse ergeben keine gültige Wand.")?;
            Ok(wall
                .mengen(self.wall.id)
                .into_iter()
                .map(|q| Layer {
                    material: q.material,
                    thickness_mm: q.mm,
                    volume: q.volume,
                    confirmed: q.confirmed,
                    edge_band: q.edge_band,
                })
                .collect())
        };
        let before = subjects(&self.original)?;
        replacement.thick = self.wall.thick;
        let after = subjects(&replacement)?;
        let delta = after.iter().map(|v| v.volume).sum::<f64>()
            - before.iter().map(|v| v.volume).sum::<f64>();
        Ok(Preview {
            item: replacement,
            size: s,
            area: s.area(),
            difference: s.area() - self.prior.area(),
            before,
            after,
            delta,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Layer {
    pub material: &'static str,
    pub thickness_mm: f64,
    pub volume: f64,
    pub confirmed: bool,
    pub edge_band: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Preview {
    pub item: Item,
    pub size: Size,
    pub area: f64,
    pub difference: f64,
    pub before: Vec<Layer>,
    pub after: Vec<Layer>,
    pub delta: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Receipt {
    pub basis: Basis,
    pub change: Preview,
    pub label: Option<String>,
    pub station: Station,
    pub hold: Hold,
    pub order: Option<auftrag::Order>,
}
impl Receipt {
    fn clean(p: &Plan, b: &Basis) -> R<()> {
        if p.sel != Some(b.original.id)
            || p.group_active()
            || p.proposal.is_some()
            || p.job.is_some()
            || p.bau.inputs.is_some()
            || p.drag.is_some()
            || p.anchor.is_some()
            || p.edit.as_ref().is_some_and(|v| v != &b.original)
            || *b != Basis::from(p, b.original.id)?
        {
            return Err("Auswahl, Wand oder Stand geändert. Öffnung erneut aufrufen.".into());
        }
        Ok(())
    }
    pub fn prepare(
        p: &Plan,
        b: &Basis,
        s: Size,
        station: Station,
        hold: Hold,
        order: Option<auftrag::Order>,
    ) -> R<Self> {
        Self::clean(p, b)?;
        if let Some(q) = &order {
            q.validate()?;
            q.check_kind(b.original.kind == Kind::Door)?;
        }
        if b.prior.same(&s) {
            return Err("Die Öffnung ist unverändert.".into());
        }
        let mut change = b.preview(p, s)?;
        let d = Self::proposed(p, b, &change)?;
        change.item = find(&d, b.original.id).ok_or("Die Öffnung fehlt.")?.clone();
        let label = p.book.types.label(b.original.id);
        Ok(Self {
            basis: b.clone(),
            change,
            label,
            station,
            hold,
            order,
        })
    }
    fn proposed(p: &Plan, b: &Basis, g: &Preview) -> R<Doc> {
        let mut d = p.doc.clone();
        let i = d
            .items
            .iter_mut()
            .find(|i| i.id == g.item.id)
            .ok_or("Die Öffnung fehlt.")?;
        *i = g.item.clone();
        crate::kern::validate(&d)?;
        let checked = p.checked_plan(d.clone())?;
        if checked != d {
            return Err(format!(
                "Weitere Bindungen an Wand #{} würden sich verändern. Die Maßbezüge zuerst klären.",
                b.wall.id
            ));
        }
        Ok(checked)
    }
    pub fn apply(&self, p: &mut Plan, s: Size) -> R<()> {
        let b = &self.basis;
        if *self != Self::prepare(p, b, s, self.station, self.hold, self.order.clone())? {
            return Err("Eingaben seit der Prüfung geändert. Erneut prüfen.".into());
        }
        let d = Self::proposed(p, b, &self.change)?;
        p.commit_drawing(d)?;
        p.select(Some(b.original.id));
        Ok(())
    }
}
