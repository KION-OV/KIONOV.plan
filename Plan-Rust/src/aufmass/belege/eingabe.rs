//! Der geprüfte Entwurf enthält genau den Quellenstand und alle betroffenen
//! Bauteile. Auch nach einer zwischenzeitlichen Korrektur neu rechnen.
use super::verlauf::{Entry, Evidence, Gauge};
use super::*;
use crate::kern::Op;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Observe,
    Change,
    Confirm,
    Reject,
    Assume,
}
impl Mode {
    pub fn title(self) -> &'static str {
        match self {
            Self::Observe => "Messung ergänzen",
            Self::Change => "Plan an Messung anpassen",
            Self::Confirm => "Planwert bestätigen",
            Self::Reject => "Angabe verwerfen",
            Self::Assume => "Annahme festhalten",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Edit {
    pub basis: Basis,
    pub previous: Option<String>,
    pub mode: Mode,
    pub instrument: Gauge,
    pub mm: f64,
    pub uncertainty: f64,
    pub note: String,
}
impl Edit {
    pub fn new(basis: &Basis, b: &Book, mode: Mode) -> Self {
        let last = b.sources.latest(basis);
        let mut edit = Self {
            basis: basis.clone(),
            previous: last.map(|x| x.digest.clone()),
            mode,
            instrument: Gauge::Laser,
            mm: 0.,
            uncertainty: 0.,
            note: String::new(),
        };
        // Ein neuer Messwert wird nie mit dem aktuellen Planwert vorbesetzt.
        if mode == Mode::Change {
            if let Some(e) = last.filter(|x| &x.basis == basis) {
                if let Evidence::Distance { how, um, sigma } = &e.action {
                    edit.instrument = *how;
                    edit.mm = *um as f64 / 1000.;
                    edit.uncertainty = *sigma as f64 / 1000.;
                    edit.note = e.note.clone()
                }
            } else if let Some(o) = basis
                .observation
                .as_ref()
                .filter(|o| basis.pinned() && matches!(o.source, Source::Laser | Source::Tape))
            {
                edit.instrument = if o.source == Source::Tape {
                    Gauge::Tape
                } else {
                    Gauge::Laser
                };
                edit.mm = o.measured_mm;
                edit.uncertainty = o.sigma_mm;
                edit.note = format!("{} · {}", o.id, o.evidence)
            }
        }
        edit
    }
    pub fn eligible(b: &Basis) -> bool {
        matches!(
            b.field,
            Property::Length | Property::Height | Property::Sill
        )
    }
    pub fn distance(&self) -> bool {
        matches!(self.mode, Mode::Observe | Mode::Change)
    }
    fn prepare(&self, p: &Plan) -> R<(Doc, Book, Preview)> {
        if p.proposal.is_some() || p.job.is_some() {
            return Err("Zuerst den laufenden Entwurf abschließen.".into());
        }
        let before = &self.basis;
        let item = find(&p.doc, before.subject.id)
            .ok_or("Das Bauteil liegt nicht im aktiven Geschoss.")?;
        let current = Instance::from_item(item, &p.doc, &p.book);
        if current.basis(before.field).as_ref() != Some(before)
            || p.book.sources.latest(before).map(|x| &x.digest) != self.previous.as_ref()
        {
            return Err("Bauteil oder Quelle inzwischen geändert. Den Stand erneut prüfen.".into());
        }
        let mut b = p.book.clone();
        let mut after = before.clone();
        let mut changes = vec![];
        let mut next;
        let how = self.instrument;
        let um = (self.mm * 1e3).round() as i64;
        let sigma = (self.uncertainty * 1e3).round() as i64;
        if self.distance()
            && (!self.mm.is_finite()
                || !self.uncertainty.is_finite()
                || self.mm < 0.
                || self.uncertainty <= 0.)
        {
            return Err("Bitte Messwert und positive Unsicherheit in Millimetern angeben.".into());
        }
        let action = if self.mode == Mode::Change {
            if !Self::eligible(before) {
                return Err("Aufbauten lassen sich im Bauteildetail ändern.".into());
            }
            Evidence::Distance { how, um, sigma }.validate(before)?;
            let n = um as f64 / 1e6;
            let mut item = item.clone();
            match before.field {
                Property::Length => item.b = item.a + (item.b - item.a) * (n / item.a.dist(item.b)),
                Property::Height => item.height = n,
                Property::Sill => item.sill = n,
                _ => unreachable!(),
            }
            next = p.checked_plan(crate::anschluss::apply(
                &p.doc,
                &[Op::Set { item }],
                p.linked,
            )?)?;
            b.sync(&next);
            crate::bindungen::follow(&p.doc, &p.book, &mut next, &mut b)?;
            b.sync(&next);
            if let Some(h) = &b.house {
                h.check(&next)?
            }
            for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
                let old = p.book.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, ix));
                let new = b.house.as_ref().map_or(&next, |h| h.doc(&next, ix));
                if old.items.len() != new.items.len() {
                    return Err(BAD.into());
                }
                for (a, z) in old.items.iter().zip(&new.items) {
                    if a.id != z.id {
                        return Err(BAD.into());
                    }
                    if a != z {
                        changes.push(Change {
                            old: a.clone(),
                            new: z.clone(),
                            level: b.level_name(ix),
                            key: key(&p.book, a.id),
                        })
                    }
                }
            }
            after = Instance::from_item(find(&next, before.subject.id).ok_or(BAD)?, &next, &b)
                .basis(before.field)
                .ok_or(BAD)?;
            Evidence::Adopt {
                how,
                um,
                sigma,
                before: Box::new(before.clone()),
            }
        } else {
            next = p.doc.clone();
            match self.mode {
                Mode::Observe => Evidence::Distance { how, um, sigma },
                Mode::Confirm => Evidence::Confirm,
                Mode::Assume => Evidence::Unknown,
                Mode::Reject => {
                    if self.previous.is_none() && before.observation.is_none() {
                        return Err("Es liegt noch keine Aussage zum Verwerfen vor.".into());
                    }
                    Evidence::Reject
                }
                Mode::Change => unreachable!(),
            }
        };
        b.sources
            .append(after, action, self.note.trim().to_owned())?;
        let result = Preview {
            entry: b.sources.0.last().unwrap().clone(),
            changes,
        };
        Ok((next, b, result))
    }
    pub fn preview(&self, p: &Plan) -> R<Preview> {
        self.prepare(p).map(|x| x.2)
    }
    pub fn commit(&self, p: &mut Plan, accepted: &Preview) -> R<()> {
        let (next, b, trial) = self.prepare(p)?;
        if *accepted != trial {
            return Err("Die Änderung weicht von der Vorschau ab. Erneut prüfen.".into());
        }
        p.commit_followed(next, b, !trial.changes.is_empty())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Change {
    pub old: Item,
    pub new: Item,
    pub level: String,
    key: String,
}
impl Change {
    pub fn description(&self) -> String {
        let mut t = vec![];
        let mut add = |name: &str, a: f64, z: f64| {
            if metres(a) != metres(z) {
                t.push(format!(
                    "{name}   {} → {} mm",
                    decimal(a * 1000., 3),
                    decimal(z * 1000., 3)
                ))
            }
        };
        let (a, z) = (&self.old, &self.new);
        add(
            if a.kind.is_opening() {
                "Breite"
            } else {
                "Länge"
            },
            a.a.dist(a.b),
            z.a.dist(z.b),
        );
        add("Höhe", a.height, z.height);
        add("Unterkante", a.sill, z.sill);
        add("Dicke", a.thick, z.thick);
        add("A · X", a.a.x, z.a.x);
        add("A · Y", a.a.y, z.a.y);
        add("B · X", a.b.x, z.b.x);
        add("B · Y", a.b.y, z.b.y);
        format!(
            "{} #{} · {}\n{}",
            crate::app::name(a.kind),
            a.id,
            self.level,
            t.join("\n")
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Preview {
    pub entry: Entry,
    pub changes: Vec<Change>,
}
