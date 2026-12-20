//! Frei wählbarer Höhenbezug, Geschossbezeichnungen und zusätzliche Arbeitsebenen.
//! Die geometrische Reihenfolge bleibt aufsteigend. Das EG ist der feste Bezug,
//! auch wenn am darunterliegenden Keller die lichte Höhe geändert wird.
use super::{Book, House};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub(crate) const MAX_LEVELS: usize = 512;
pub(crate) const MAX_ELEMENTS: usize = 1_000_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Datum {
    pub ground: usize,
    /// Höhe OK Fertigfußboden EG gegenüber dem lokalen Projektnull.
    pub offset: f64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<usize, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub planes: Vec<Plane>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plane {
    pub label: String,
    /// Ohne Anker bleibt der Bezug absolut zu Projektnull. Sonst folgt
    /// er der FFB-Höhe des bezeichneten Geschosses.
    pub anchor: Option<usize>,
    pub offset: f64,
}
fn clean(s: &str, n: usize) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.chars().count() <= n
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn localized(ix: usize, ground: usize, language: usize, full: bool) -> String {
    if ix == ground {
        return match language {
            1 => "Piano terra",
            2 => "Ground floor",
            3 => "Rez-de-chaussée",
            _ if full => "Erdgeschoss",
            _ => "EG",
        }
        .into();
    }
    if ix < ground {
        let n = ground - ix;
        match language {
            1 => format!("Interrato {n}"),
            2 => format!("Basement {n}"),
            3 => format!("Sous-sol {n}"),
            _ if full => format!("{n}. Untergeschoss"),
            _ => format!("{n}. UG"),
        }
    } else {
        let n = ix - ground;
        match language {
            1 => format!("Piano {n}"),
            2 => format!("Level {n}"),
            3 => format!("Étage {n}"),
            _ if full => format!("{n}. Obergeschoss"),
            _ => format!("{n}. OG"),
        }
    }
}
impl Datum {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn label(&self, ix: usize, language: usize, full: bool) -> String {
        self.names
            .get(&ix)
            .cloned()
            .unwrap_or_else(|| localized(ix, self.ground, language, full))
    }
    pub fn validate(&self, count: usize) -> Result<(), String> {
        if self.ground >= count || !(-10_000.0..=10_000.).contains(&self.offset) {
            return Err("Erdgeschoss oder Höhenbezug außerhalb des Gebäudes.".into());
        }
        if self.names.len() > count || self.names.iter().any(|(&i, s)| i >= count || !clean(s, 24))
        {
            return Err(
                "Geschossbezeichnung prüfen. Maximal 24 Zeichen ohne Zeilenumbruch verwenden."
                    .into(),
            );
        }
        if self.planes.len() > 4096 {
            return Err("Zu viele Bezugsebenen.".into());
        }
        let mut used = HashSet::new();
        for i in 0..count {
            let name = self.label(i, 0, false).to_lowercase();
            if !used.insert(name)
                || self
                    .names
                    .get(&i)
                    .is_some_and(|s| s.eq_ignore_ascii_case("EG") && i != self.ground)
            {
                return Err("Jedes Geschoss braucht einen eindeutigen Namen. EG bezeichnet das Erdgeschoss.".into());
            }
        }
        for p in &self.planes {
            if !clean(&p.label, 36)
                || p.anchor.is_some_and(|i| i >= count)
                || !(-100_000.0..=100_000.).contains(&p.offset)
                || !used.insert(p.label.to_lowercase())
            {
                return Err("Name, Höhe oder Geschossbezug der Arbeitsebene prüfen. Jeder Name darf nur einmal vorkommen.".into());
            }
        }
        Ok(())
    }
    pub fn truncate(&mut self, len: usize) -> Result<(), String> {
        if self.ground >= len {
            return Err("Das Erdgeschoss gibt den Höhenbezug vor. Erst eine verbleibende Ebene als EG festlegen.".into());
        }
        if let Some(p) = self
            .planes
            .iter()
            .find(|p| p.anchor.is_some_and(|i| i >= len))
        {
            return Err(format!(
                "Die Bezugsebene „{}“ folgt diesem Geschoss. Vor dem Löschen den Bezug ändern.",
                p.label
            ));
        }
        self.names.retain(|i, _| *i < len);
        Ok(())
    }
}
impl House {
    pub fn name(&self, i: usize) -> String {
        self.datum.label(i, 0, false)
    }
    pub fn plane_z(&self, p: &Plane) -> f64 {
        p.anchor.map_or(0., |i| self.z(i)) + p.offset
    }
    pub fn z(&self, ix: usize) -> f64 {
        let origin = self.datum.ground;
        let dz: f64 = (ix.min(origin)..ix.max(origin))
            .map(|j| self.levels[j].clear + self.levels[j + 1].plate.depth())
            .sum();
        self.datum.offset + if ix >= origin { dz } else { -dz }
    }
}
impl Book {
    pub fn level_xml(&self, i: usize) -> String {
        self.level_name(i)
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    pub fn level_name(&self, i: usize) -> String {
        self.house
            .as_ref()
            .map_or_else(|| super::name(i), |h| h.name(i))
    }
    pub fn level_label(&self, i: usize, language: usize, full: bool) -> String {
        self.house.as_ref().map_or_else(
            || localized(i, 0, language, full),
            |h| h.datum.label(i, language, full),
        )
    }
}
