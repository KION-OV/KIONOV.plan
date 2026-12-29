//! Lokale Änderungsfolgen. Ein bestätigter Zustand ist ein Vergleichsstand,
//! keine baurechtliche Freigabe und kein Ersatz für die archivierte Ausgabe.
use crate::{
    app::{find, Plan},
    detail::{Book, Spec},
    kern::{Doc, Item, Kind},
    kosten::Position,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
mod berechnung;
mod bericht;
pub(crate) mod dialog;
pub(crate) mod probe;
#[cfg(test)]
mod tests;
type R<T> = Result<T, String>;
const METHOD: u16 = 1;
pub(crate) fn checksum<T: Serialize>(v: &T) -> R<String> {
    let a = serde_json::to_value(v).map_err(|e| e.to_string())?;
    let payload = serde_json::to_vec(&a).map_err(|e| e.to_string())?;
    Ok(crate::aufnahme::depot::digest(&payload))
}
fn key(b: &Book, id: u32) -> String {
    b.identity.key(&format!("item/{id}"))
}
fn valid_key(k: &str, id: u32) -> bool {
    id != 0
        && (k == format!("item/{id}")
            || (k.len() == 41
                && k.starts_with('k')
                && k.bytes()
                    .skip(1)
                    .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))))
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Drawing {
    pub page: usize,
    pub slot: usize,
    pub layout: String,
    pub direct: bool,
    pub id: Option<u32>,
    pub nr: String,
    pub index: String,
    pub label: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Opening {
    key: String,
    item: Item,
    range: [f64; 2],
    finish: Option<[f32; 5]>,
}
impl Opening {
    fn new(b: &Book, w: &Item, o: &Item, s: Option<&Spec>) -> Self {
        let u = (w.b - w.a) * w.a.dist(w.b).recip();
        let along = |a: crate::kern::Pt| {
            let v = a - w.a;
            u.x * v.x + u.y * v.y
        };
        let (a, t) = (along(o.a), along(o.b));
        let finish = if o.kind == Kind::Window {
            b.windows
                .get(&o.id)
                .or(s)
                .map(|p| [p.recess, p.frame, p.gap, p.overlap, p.projection])
        } else {
            None
        };
        Self {
            key: key(b, o.id),
            item: o.clone(),
            range: [a.min(t), a.max(t)],
            finish,
        }
    }
    fn area(&self) -> f64 {
        self.item.a.dist(self.item.b) * self.item.height
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Geometry {
    wall: Item,
    spec: Option<Spec>,
    saved: bool,
    holes: Vec<Opening>,
    limits: Vec<[f64; 2]>,
    band: (Option<bool>, Option<([f64; 3], bool)>),
    /// BIM-39: Raster einer Glastrennwand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    glas: Option<crate::glaswand::Glaswand>,
    /// KOD-06: Fläche der Durchbrüche in m².
    #[serde(default, skip_serializing_if = "keine_flaeche")]
    durchbruch: f64,
    /// BIM-48: Wandform. Sie bestimmt die Schichtmengen mit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    form: Option<crate::baukoerper::wandform::Profile>,
}
fn keine_flaeche(v: &f64) -> bool {
    *v == 0.
}
impl Geometry {
    /// Fläche aller Öffnungen in m².
    fn abzug(&self) -> f64 {
        self.holes.iter().map(Opening::area).sum::<f64>() + self.durchbruch
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    storey: String,
    name: String,
    z: f64,
    group: Option<(String, String)>,
    adjoining: [Vec<(u32, String)>; 2],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    method: u16,
    wall: String,
    at: Place,
    shape: Geometry,
    drawings: Vec<Drawing>,
    prices: Vec<Position>,
    gross: f64,
    deductions: f64,
    net: f64,
}
impl State {
    fn id(&self) -> u32 {
        self.shape.wall.id
    }
    fn check(&self) -> R<()> {
        let w = &self.shape.wall;
        if self.method == 0
            || self.method > METHOD
            || !valid_key(&self.wall, w.id)
            || w.kind != Kind::Wall
            || !(w.height > 0. && w.thick > 0. && w.a.dist(w.b) > 0.)
            || self.prices.len() > self.shape.holes.len() + 16
            || self.drawings.len() > 48 * 64
            || self.prices.iter().any(|r| !r.valid())
            || self.drawings.iter().any(|v| v.layout.len() != 64)
            || self.shape.limits.len() > 5
            || self.shape.limits.len() < 2
            || self.shape.holes.iter().any(|o| {
                o.item.host != w.id
                    || !o.item.kind.is_opening()
                    || !valid_key(&o.key, o.item.id)
                    || o.range[1] < o.range[0]
            })
            || self
                .at
                .adjoining
                .iter()
                .flatten()
                .any(|(i, k)| !valid_key(k, *i))
            || (self.gross - w.a.dist(w.b) * w.height).abs() > 1e-8
            || !(self.shape.durchbruch >= 0.)
            || (self.deductions - self.shape.abzug()).abs() > 1e-8
            || (self.net - (self.gross - self.deductions)).abs() > 1e-8
        {
            return Err(format!(
                "Der Rechenstand für Wand #{} ist widersprüchlich.",
                w.id
            ));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Signed {
    data: State,
    sum: String,
}
#[derive(Clone, Debug)]
struct Ref(Arc<Signed>);
impl PartialEq for Ref {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}
impl Serialize for Ref {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}
impl<'de> Deserialize<'de> for Ref {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Signed::deserialize(d).map(|x| Self(Arc::new(x)))
    }
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Archive(BTreeMap<String, Ref>);
impl Archive {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn validate(&self) -> R<()> {
        for (k, v) in &self.0 {
            let item = &v.0.data;
            item.check()?;
            if *k != item.wall || checksum(item)? != v.0.sum {
                return Err(format!("Der Rechenstand für Wand #{} konnte nicht bestätigt werden. Prüfsumme abweichend.",item.id()));
            }
        }
        Ok(())
    }
    fn get(&self, k: &str) -> Option<&State> {
        self.0.get(k).map(|r| &r.0.data)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
enum Scope {
    Wall(String),
    Wing(String),
    Level(String),
    Project,
}
impl Scope {
    fn matches(&self, id: &str, area: Option<&(String, String)>, level: &str) -> bool {
        match self {
            Self::Wall(k) => id == k,
            Self::Wing(k) => area.is_some_and(|(x, _)| x == k),
            Self::Level(k) => k == level,
            Self::Project => true,
        }
    }
    fn active(d: &Doc, b: &Book, id: Option<u32>) -> Option<u32> {
        let id = id?;
        let i = find(b.plan(d, id), id)?;
        if i.kind.is_opening() {
            Some(i.host)
        } else if i.kind == Kind::Wall {
            Some(id)
        } else {
            None
        }
    }
}
