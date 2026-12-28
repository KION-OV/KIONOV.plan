//! Gründungen im selben Modell wie Platten und Geschosse. Ein Plattenbezug
//! besitzt keine eigene Geometrie, sondern kennzeichnet den vorhandenen Körper.
use super::{Body, Face, Kind, Span};
use crate::{
    detail::Book,
    kern::{Doc, Item, Kind as Drawing, Pt},
    platte,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
type R<T> = Result<T, String>;
const EPS: f64 = 1e-7;
mod auftrag;
mod blatt;
mod dialog;
mod koerper;
mod liste;
mod probe;
pub(crate) mod serie; // BIM-20
#[cfg(test)]
mod tests;
/// STR-18 · Fundamente aus dem Änderungsauftrag des Tragwerks.
pub(crate) mod tragwerk;
mod vorgang;
pub(crate) use auftrag::recognizes;
pub(crate) use dialog::Editor;
pub(crate) use probe::{run, screen};
use vorgang::{Preview, Work};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
pub(crate) enum Base {
    /// OK Fertigboden. Keine Zuordnung einer Bodenplatte.
    Level { key: String },
    /// Tatsächliche Unterseite der Rohdecke.
    Floor { key: String },
    /// Tatsächliche Unterseite einer eigenen Platte.
    Body { key: String },
}
#[derive(Clone, Debug)]
pub(crate) struct Datum {
    pub key: Base,
    pub level: usize,
    pub title: String,
    pub z: f64,
    pub perimeter: Vec<Pt>,
    pub thick: f64,
    pub area: f64,
}
impl Datum {
    fn holes(&self, b: &Book) -> Vec<[Pt; 4]> {
        let rect = |a: Pt, d: Pt| [a, Pt::new(d.x, a.y), d, Pt::new(a.x, d.y)];
        match &self.key {
            Base::Floor { .. } => self
                .level
                .checked_sub(1)
                .and_then(|i| b.house.as_ref()?.stair(i))
                .map(|s| s.hole())
                .into_iter()
                .map(|(a, d)| rect(a, d))
                .collect(),
            Base::Body { key } => b
                .volumes
                .bodies
                .iter()
                .find(|q| q.id == *key)
                .map(|v| v.cuts.iter().map(|q| rect(q.lo, q.hi)).collect())
                .unwrap_or_default(),
            _ => vec![],
        }
    }
    fn triangles(&self, b: &Book) -> R<Vec<[Pt; 3]>> {
        Ok(match &self.key {
            Base::Floor { .. } => {
                if let Some([a, _, d, _]) = self.holes(b).first().copied() {
                    platte::mit_loch(&self.perimeter, a, d)
                } else {
                    platte::dreiecke(&self.perimeter)
                }
            }
            Base::Body { key } => b
                .volumes
                .bodies
                .iter()
                .find(|q| q.id == *key)
                .ok_or("Bezug fehlt.")?
                .triangles(),
            _ => vec![],
        })
    }
    pub fn is_plate(&self) -> bool {
        self.thick > 0.
    }
    fn concrete(&self) -> f64 {
        self.area * self.thick
    }
}
fn levels(book: &Book) -> usize {
    book.house.as_ref().map_or(1, |h| h.levels.len())
}
fn plan<'a>(d: &'a Doc, b: &'a Book, i: usize) -> &'a Doc {
    b.house.as_ref().map_or(d, |h| h.doc(d, i))
}
pub(crate) fn elevation(b: &Book, i: usize) -> f64 {
    b.house.as_ref().map_or(0., |h| h.z(i))
}
impl Base {
    fn token(&self) -> &str {
        match self {
            Self::Level { key } | Self::Floor { key } | Self::Body { key } => key,
        }
    }
    pub fn storey(b: &Book, index: usize) -> Self {
        Self::Level {
            key: b.identity.part("storey", index),
        }
    }
    pub fn floor(b: &Book, index: usize) -> Self {
        Self::Floor {
            key: b.identity.part("slab", index),
        }
    }
    pub fn body(id: &str) -> Self {
        Self::Body { key: id.to_owned() }
    }
    fn usable(&self) -> bool {
        let t = self.token();
        !t.is_empty()
            && t.len() <= 128
            && t.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"/-_.:".contains(&c))
    }
    pub fn resolve(&self, b: &Book) -> R<Datum> {
        let ix = |name: &str| {
            (0..levels(b))
                .find(|&i| b.identity.part(name, i) == self.token())
                .ok_or("Das Bezugsgeschoss der Gründung fehlt. Zuerst den Bezug ändern.")
        };
        let (level, title, z, perimeter, thick, area) = match self {
            Self::Level { .. } => {
                let i = ix("storey")?;
                (
                    i,
                    format!("{} · Fertigboden", b.level_name(i)),
                    elevation(b, i),
                    vec![],
                    0.,
                    0.,
                )
            }
            Self::Floor { .. } => {
                let i = ix("slab")?;
                let h = b
                    .house
                    .as_ref()
                    .ok_or("Die Geschossplatte der Gründung fehlt.")?;
                let p = &h.levels[i].plate;
                let hole = i.checked_sub(1).and_then(|n| h.stair(n)).map_or(0., |s| {
                    let (u, v) = s.hole();
                    (v.x - u.x) * (v.y - u.y)
                });
                (
                    i,
                    format!("{} · Rohplatte", b.level_name(i)),
                    h.z(i) - p.depth(),
                    p.outline.clone(),
                    p.slab,
                    platte::flaeche(&p.outline) - hole,
                )
            }
            Self::Body { key } => {
                let body = b
                    .volumes
                    .bodies
                    .iter()
                    .find(|q| q.id == *key && q.kind == Kind::Slab)
                    .ok_or(
                        "Die zugeordnete freie Bodenplatte fehlt. Zuerst die Gründung umhängen.",
                    )?;
                let i = body.ix(b).unwrap_or(0);
                (
                    i,
                    body.label.clone(),
                    body.z(b) - body.depth,
                    body.ring.clone(),
                    body.depth,
                    body.net(),
                )
            }
        };
        if !z.is_finite() || thick < 0. || area < 0. {
            return Err("Ungültiges Auflagerniveau.".into());
        }
        Ok(Datum {
            key: self.clone(),
            level,
            title,
            z,
            perimeter,
            thick,
            area,
        })
    }
}
pub(super) fn choices(b: &Book) -> Vec<Datum> {
    let mut refs: Vec<_> = (0..levels(b))
        .filter_map(|i| Base::floor(b, i).resolve(b).ok())
        .collect();
    refs.extend(
        b.volumes
            .bodies
            .iter()
            .filter(|v| v.kind == Kind::Slab)
            .filter_map(|v| Base::body(&v.id).resolve(b).ok()),
    );
    refs.extend((0..levels(b)).filter_map(|i| Base::storey(b, i).resolve(b).ok()));
    refs
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tie {
    pub number: u32,
    pub token: String,
    /// Abstände entlang der Wandachse, positiv nach innen, und
    /// Querversatz in Richtung der positiven Plan-Normalen.
    pub start: f64,
    pub end: f64,
    pub side: f64,
}
fn normal(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
impl Tie {
    pub(crate) fn new(b: &Book, id: u32) -> Self {
        Self {
            number: id,
            token: b.identity.part("item", id),
            start: 0.,
            end: 0.,
            side: 0.,
        }
    }
    fn anchors(&self, b: &Book, i: &Item) -> R<(Pt, Pt)> {
        if i.kind != Drawing::Wall
            || i.id != self.number
            || b.identity.part("item", i.id) != self.token
        {
            return Err("Die verknüpfte Wand wurde entfernt oder ausgetauscht.".into());
        }
        let length = i.a.dist(i.b);
        if length < EPS || length - self.start - self.end < 0.1 - EPS {
            return Err("Die Wand ist für die beiden Randabstände zu kurz.".into());
        }
        let u = (i.b - i.a) * length.recip();
        let delta = normal(u) * self.side;
        Ok((i.a + u * self.start + delta, i.b - u * self.end + delta))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Step {
    pub at: f64,
    pub depth: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Form {
    Strip,
    Pad,
}
impl Form {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Strip => "Streifenfundament",
            Self::Pad => "Einzelfundament",
        }
    }
    pub(crate) fn short(self) -> &'static str {
        match self {
            Self::Strip => "SF",
            Self::Pad => "EF",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Footing {
    pub id: String,
    pub label: String,
    pub base: Base,
    pub form: Form,
    pub a: Pt,
    pub b: Pt,
    pub width: f64,
    pub depth: f64,
    pub drop: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<Tie>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
}
impl Footing {
    pub(crate) fn new(base: Base, form: Form, a: Pt, b: Pt, label: String) -> Self {
        Self {
            id: super::uid(),
            label,
            base,
            form,
            a,
            b,
            width: if form == Form::Strip { 0.65 } else { 1.2 },
            depth: 0.5,
            drop: 0.,
            tie: None,
            steps: vec![],
        }
    }
    fn check(&self) -> R<()> {
        if !super::valid_id(&self.id)
            || self.label.trim() != self.label
            || self.label.is_empty()
            || self.label.chars().count() > 68
            || self.label.chars().any(|c| c.is_control())
            || !self.base.usable()
        {
            return Err(
                "Fundament braucht eine Kennung, einen Namen und einen gültigen Bezug.".into(),
            );
        }
        if ![self.a.x, self.a.y, self.b.x, self.b.y]
            .into_iter()
            .all(|v| v.abs() <= 1_000_000.)
            || !(0.1 - EPS..=5_000.).contains(&self.length())
        {
            return Err("Anfang und Ende brauchen einen Abstand von 0,10 bis 5.000 m.".into());
        }
        if !(0.08..=100.).contains(&self.width)
            || !(0.08..=50.).contains(&self.depth)
            || !(0.0..=200.).contains(&self.drop)
        {
            return Err("Breite oder Höhe außerhalb des modellierbaren Bereichs. Der Abstand unter dem Bezug muss positiv oder null sein.".into());
        }
        if self.form == Form::Pad && (!self.steps.is_empty() || self.tie.is_some()) {
            return Err("Ein Einzelfundament hat eine eigene Achse und eine ebene Sohle.".into());
        }
        if let Some(t) = &self.tie {
            if t.number == 0
                || t.token.len() > 128
                || t.token.is_empty()
                || [t.side, t.start, t.end]
                    .into_iter()
                    .any(|v| !(-100.0..=5000.0).contains(&v))
            {
                return Err("Fehlerhafte Anbindung an die Wandachse.".into());
            }
        }
        if self.steps.len() > 48 {
            return Err("Eine Achse unterstützt bis zu 48 Abtreppungen.".into());
        }
        let (mut prev, mut height) = (0., self.depth);
        for (i, s) in self.steps.iter().enumerate() {
            if !(prev + 0.05 - EPS..=self.length() - 0.05 + EPS).contains(&s.at) {
                return Err(format!(
                    "Stufe {} braucht mindestens 50 mm Abstand zu den benachbarten Stationen.",
                    i + 1
                ));
            }
            if !(0.08..=50.).contains(&s.depth) || (s.depth - height).abs() < 0.001 - EPS {
                return Err(format!(
                    "Stufe {} braucht eine neue Höhe mit mindestens 1 mm Unterschied.",
                    i + 1
                ));
            }
            prev = s.at;
            height = s.depth;
        }
        let section = self.profile();
        platte::pruefe(&section)?;
        if platte::dreiecke(&section).len() + 2 != section.len() {
            return Err("Die Sohle lässt sich nicht verlustfrei triangulieren.".into());
        }
        Ok(())
    }
    fn relink(&mut self, doc: &Doc, b: &Book) -> R<()> {
        if let Some(t) = &self.tie {
            let i = self.base.resolve(b)?.level;
            let w = plan(doc, b, i)
                .items
                .iter()
                .find(|v| v.id == t.number)
                .ok_or_else(|| {
                    format!(
                        "{} · Wand #{} fehlt im Bezugsgeschoss. Zuerst die Wandbindung lösen.",
                        self.label, t.number
                    )
                })?;
            (self.a, self.b) = t.anchors(b, w)?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Set {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bases: Vec<Base>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Footing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<[Pt; 2]>,
}
impl Set {
    fn mark(&mut self, base: &Base) {
        if !matches!(base, Base::Level { .. }) && !self.bases.contains(base) {
            self.bases.push(base.clone())
        }
    }
    fn add(&mut self, base: &Base, form: Form, a: Pt, b: Pt) -> R<usize> {
        if self.items.len() >= 2048 {
            return Err("Die Gründung enthält bereits 2.048 Fundamente.".into());
        }
        let nr = (1..=2050)
            .find(|n| {
                !self
                    .items
                    .iter()
                    .any(|f| f.label == format!("{} {n:02}", form.short()))
            })
            .ok_or("Keine freie Bezeichnung.")?;
        let mut next = Footing::new(
            base.clone(),
            form,
            a,
            b,
            format!("{} {nr:02}", form.short()),
        );
        if matches!(base, Base::Level { .. }) {
            next.drop = 0.33
        }
        next.check()?;
        self.mark(base);
        let id = self.items.len();
        self.items.push(next);
        Ok(id)
    }
    pub fn is_empty(&self) -> bool {
        self.bases.is_empty() && self.items.is_empty() && self.section.is_none()
    }
    pub fn is_base(&self, base: &Base) -> bool {
        self.bases.contains(base)
    }
    pub fn check(&self) -> R<()> {
        if let Some([a, e]) = self.section {
            if (self.bases.is_empty() && self.items.is_empty())
                || !(0.02..=10_000.).contains(&a.dist(e))
                || ![a.x, a.y, e.x, e.y]
                    .into_iter()
                    .all(|n| n.abs() <= 1_001_000.)
            {
                return Err("Für den Gründungsschnitt zwei verschiedene Punkte und mindestens ein Bauteil wählen.".into());
            }
        }
        if self.items.len() > 2048 || self.bases.len() > 512 {
            return Err("Die Gründung überschreitet die Größe des aktuellen Prüfbereichs.".into());
        }
        let mut keys = BTreeSet::new();
        let mut bases = BTreeSet::new();
        for r in &self.bases {
            if matches!(r, Base::Level { .. }) || !r.usable() || !bases.insert(r) {
                return Err("Eine Bodenplatte fehlt oder ist mehrfach zugeordnet.".into());
            }
        }
        for f in &self.items {
            f.check().map_err(|why| format!("{} · {why}", f.label))?;
            if !keys.insert(&f.id) {
                return Err("Zwei Fundamenten ist dieselbe Kennung zugeordnet.".into());
            }
            if !matches!(&f.base, Base::Level { .. }) && !bases.contains(&f.base) {
                return Err(format!(
                    "{} · Die Bezugsebene muss als Bodenplatte markiert sein.",
                    f.label
                ));
            }
        }
        Ok(())
    }
    pub fn validate(&self, b: &Book) -> R<()> {
        if self.is_empty() {
            return Ok(());
        }
        self.check()?;
        for anchor in &self.bases {
            anchor.resolve(b)?;
        }
        self.collisions(b)?;
        Ok(())
    }
    pub fn verify(&self, d: &Doc, b: &Book) -> R<()> {
        if self.is_empty() {
            return Ok(());
        }
        for f in self.items.iter().filter(|q| q.tie.is_some()) {
            let mut clone = f.clone();
            clone.relink(d, b)?;
            if clone.a.dist(f.a) > EPS || clone.b.dist(f.b) > EPS {
                return Err(format!(
                    "{} entspricht nicht mehr der gebundenen Wandachse.",
                    f.label
                ));
            }
        }
        Ok(())
    }
    pub fn bind(d: &Doc, b: &mut Book) -> R<()> {
        // BIM-10 · Jede Modelländerung prüft auch die lokalen Wandformen
        // gegen Achse, Öffnungen, Dach und gebundene Streifenfundamente.
        b.volumes.forms.verify(d, b)?;
        if b.volumes.footings.items.iter().all(|q| q.tie.is_none()) {
            return Ok(());
        }
        let mut next = b.volumes.footings.items.clone();
        for f in &mut next {
            f.relink(d, b)?
        }
        b.volumes.footings.items = next;
        Ok(())
    }
    pub fn total(&self) -> f64 {
        self.items.iter().map(Footing::volume).sum()
    }
    pub fn area(&self) -> f64 {
        self.items.iter().map(|q| q.width * q.length()).sum()
    }
    pub fn plates(&self, b: &Book) -> R<f64> {
        self.bases
            .iter()
            .map(|r| Ok(r.resolve(b)?.concrete()))
            .sum()
    }
}
