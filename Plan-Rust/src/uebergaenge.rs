//! Gemeinsamer Bezug für Bildreihen, Scans und einzeln gemessene Marken.
//! Die Stationen sind die Quelle. Die Lage wird immer neu abgeleitet.
use crate::{app::Plan, aufnahme::depot::Progress, detail::Book};
use aufmasskern::{
    passung::{distance, Role},
    uebergang::{self as kernel, Network, Station, Tie},
    wolke::{Unit, Xyz},
    Result,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
mod bericht;
pub(crate) mod dialog;
mod liste;
pub(crate) mod probe;
#[cfg(test)]
mod tests;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) enum Binding {
    Project,
    Note(String),
    Example,
    Photo { id: String, state: String },
    Scan { hash: String, unit: Unit },
}
impl Binding {
    fn display(&self) -> String {
        match self {
            Self::Project => "Projektachsen · X rechts · Y oben im Plan · Z Höhe".into(),
            Self::Note(s) => format!("Manuell · {s}"),
            Self::Example => "Synthetische Messreihe".into(),
            Self::Photo { id, .. } => {
                format!("Bildfolge · {} …", id.chars().take(12).collect::<String>())
            }
            Self::Scan { hash, unit } => format!(
                "Scan in {} · {} …",
                unit.label(),
                hash.chars().take(12).collect::<String>()
            ),
        }
    }
    fn bound(&self) -> bool {
        matches!(self, Self::Photo { .. } | Self::Scan { .. })
    }
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Photo { id, .. }, Self::Photo { id: b, .. }) => id == b,
            (Self::Scan { hash, .. }, Self::Scan { hash: b, .. }) => hash == b,
            _ => false,
        }
    }
}
#[derive(Clone)]
pub(crate) enum Points {
    Photo(Arc<BTreeMap<u32, Xyz>>),
    Scan(crate::laserscan::Scan),
}
#[derive(Clone)]
pub(crate) struct InputSet {
    pub binding: Binding,
    pub title: String,
    pub relative: bool,
    pub points: Points,
}
fn choices(book: &Book) -> Result<Vec<InputSet>> {
    let mut list = vec![];
    crate::bildserie::anschluss::attachments(book, &mut list)?;
    crate::laserscan::anschluss::attachments(book, &mut list);
    Ok(list)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Atlas {
    nodes: Vec<Station>,
    bindings: Vec<Binding>,
}
impl Atlas {
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.bindings.is_empty()
    }
    fn project() -> Self {
        Self {
            nodes: vec![Station {
                label: "Projektachsen".into(),
                ..Default::default()
            }],
            bindings: vec![Binding::Project],
        }
    }
    fn example() -> Self {
        let nodes = kernel::beispiel::tour();
        let mut bindings = vec![Binding::Example; nodes.len()];
        bindings[0] = Binding::Project;
        Self { nodes, bindings }
    }
    pub fn validate(&self) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        if self.nodes.len() != self.bindings.len()
            || self.bindings.first() != Some(&Binding::Project)
        {
            return Err("Bereiche und Belege stimmen nicht überein.".into());
        }
        kernel::validate(&self.nodes)?;
        let hash = |v: &str| v.len() == 64 && v.bytes().all(|c| c.is_ascii_hexdigit());
        for (i, (b, s)) in self.bindings.iter().zip(&self.nodes).enumerate() {
            let valid = match b {
                Binding::Project => i == 0,
                Binding::Example => true,
                Binding::Photo { id, state } => hash(id) && hash(state),
                Binding::Scan { hash: v, .. } => hash(v) && !s.relative,
                Binding::Note(note) => {
                    kernel::name(note) && !matches!(note.as_str(), "Projekt" | "Beispiel")
                }
            };
            if !valid
                || self.bindings[..i].iter().any(|q| q.same(b))
                || s.ties.iter().any(|p| b.bound() != p.point.is_some())
            {
                return Err(format!(
                    "{} · Die Herkunft der Punkte ist nicht eindeutig.",
                    s.label
                ));
            }
        }
        Ok(())
    }
    fn add(&mut self, label: String, b: Binding, relative: bool) -> Result<usize> {
        let mut trial = self.clone();
        let k = trial.nodes.len();
        trial.nodes.push(Station {
            label,
            relative,
            ties: vec![],
        });
        trial.bindings.push(b);
        trial.validate()?;
        *self = trial;
        Ok(k)
    }
    fn put(&mut self, node: usize, replace: Option<usize>, p: Tie) -> Result<()> {
        let mut trial = self.clone();
        let s = trial.nodes.get_mut(node).ok_or("Bereich fehlt.")?;
        if let Some(k) = replace {
            *s.ties.get_mut(k).ok_or("Punkt fehlt.")? = p;
        } else {
            s.ties.push(p)
        }
        trial.validate()?;
        *self = trial;
        Ok(())
    }
    fn drop_station(&mut self, k: usize) -> Result<()> {
        if k == 0 || k >= self.nodes.len() {
            return Err("Der Projektbezug bleibt erhalten.".into());
        }
        self.bindings.remove(k);
        self.nodes.remove(k);
        Ok(())
    }
    fn available(&self, sources: &[InputSet]) -> Vec<bool> {
        self.nodes
            .iter()
            .zip(&self.bindings)
            .map(|(station, b)| {
                if !b.bound() {
                    return true;
                }
                let Some(sensor) = sources
                    .iter()
                    .find(|q| q.binding == *b && q.relative == station.relative)
                else {
                    return false;
                };
                station.ties.iter().all(|p| {
                    let Some(id) = p.point else { return false };
                    match &sensor.points {
                        Points::Photo(values) => values
                            .get(&id)
                            .is_some_and(|&xyz| distance(xyz, p.at) < 1e-8),
                        Points::Scan(v) => {
                            id as u64 <= v.info.records
                                && (0..3).all(|k| {
                                    p.at[k] >= v.info.min[k] - 1e-7
                                        && p.at[k] <= v.info.max[k] + 1e-7
                                })
                        }
                    }
                })
            })
            .collect()
    }
    fn solve(&self, sources: &[InputSet]) -> Result<Network> {
        self.validate()?;
        kernel::solve(&self.nodes, &self.available(sources))
    }
    fn same_input(&self, b: &Book, other: &Book) -> bool {
        b.bridges == other.bridges
            && (!self.bindings.iter().any(Binding::bound)
                || b.images == other.images && b.scans == other.scans && b.media == other.media)
    }
}
impl Plan {
    fn commit_atlas(&mut self, old: &Book, atlas: &Atlas) -> Result<()> {
        if !atlas.same_input(old, &self.book) || self.proposal.is_some() || self.job.is_some() {
            return Err("Der Aufnahmestand hat sich geändert. Übergänge erneut öffnen.".into());
        }
        atlas.validate()?;
        let mut book = self.book.clone();
        book.bridges = atlas.clone();
        self.try_commit_all(self.doc.clone(), book, false)
    }
}
