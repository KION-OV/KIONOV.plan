//! Veränderliche Wände. Alle Längen bleiben Meter im lokalen Grundriss.
//! Station s folgt der echten Bogenlänge. Die Tiefenkoordinate q läuft
//! von der äußeren (0) zur inneren Wandoberfläche (1).
use super::{geometrie::Ridge, Body, Kind as BodyKind};
use crate::{
    detail::Book,
    kern::{Doc, Item, Kind, Pt},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
type R<T> = Result<T, String>;
const EPS: f64 = 1e-8;
mod aufmass;
mod bindung;
pub(crate) mod flanke; // BIM-48
mod koerper;
pub(crate) mod auftrag; // BIM-46
pub(crate) mod fachauftrag; // BIM-46
pub(crate) mod schichtung; // BIM-46
pub(crate) mod rand; // BIM-48
mod schnitt;
mod vorgang;
#[cfg(test)]
mod abnahme;
#[cfg(test)]
mod raumabnahme; // BIM-48
pub(crate) use aufmass::Measure;
pub(crate) use schnitt::Section;
pub(crate) use vorgang::Formwechsel;
pub(crate) use bindung::TOL;
use koerper::Axis;
pub(crate) use koerper::Point;
pub(crate) use koerper::{Geometry, Layer, Segment, Tri};
#[cfg(test)]
mod tests;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn flip(t: Pt) -> Pt {
    Pt::new(-t.y, t.x)
}
fn mix(a: f64, b: f64, q: f64) -> f64 {
    if q == 0. {
        a
    } else if q == 1. {
        b
    } else {
        a + (b - a) * q
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Finish {
    #[default]
    Plaster,
    Timber,
    Concrete,
    Brick,
}
impl Finish {
    pub const ALL: [Self; 4] = [Self::Plaster, Self::Timber, Self::Concrete, Self::Brick];
    pub fn label(self) -> &'static str {
        match self {
            Self::Plaster => "Putz",
            Self::Timber => "Holz",
            Self::Concrete => "Sichtbeton",
            Self::Brick => "Klinker",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Transition {
    pub at: f64,
    pub surface: Finish,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Head {
    pub roof: String,
    /// Senkrechter Abstand in Z von der Unterseite der Dachfläche.
    pub gap: f64,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Splay {
    /// Verbreiterung der Außenöffnung relativ zur inneren Achsbreite.
    pub start: f64,
    pub end: f64,
}
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile {
    pub key: String,
    /// Pfeilhöhe in Richtung der Innenseite. Null ist eine Gerade.
    pub bow: f64,
    /// Horizontaler Versatz der Wandmitte in Richtung innen pro Meter Höhe.
    pub lean: f64,
    pub end_depth: Option<f64>,
    pub end_height: Option<f64>,
    pub head: Option<Head>,
    pub face: Finish,
    pub change: Option<Transition>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub openings: BTreeMap<u32, Splay>,
}
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Profiles(pub BTreeMap<u32, Profile>);
impl Profiles {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn check(&self) -> R<()> {
        if self.0.len() > 4096 {
            return Err("Zu viele unterschiedliche Wandformen im Projekt.".into());
        }
        for (&id, p) in &self.0 {
            if id == 0 || p.key.is_empty() || p.key.len() > 192 || p.openings.len() > 512 {
                return Err("Unvollständige Wandkennung oder zu viele Laibungen.".into());
            }
            if !(p.bow.abs() <= 200. && p.lean.abs() <= 0.65)
                || p.end_depth.is_some_and(|x| !(0.025..=3.).contains(&x))
                || p.end_height.is_some_and(|x| !(0.05..=100.).contains(&x))
                || p.head.as_ref().is_some_and(|h| {
                    h.roof.is_empty()
                        || h.roof.len() > 80
                        || !(0.0..=2.).contains(&h.gap)
                        || p.end_height.is_some()
                })
                || p.change
                    .is_some_and(|c| !(0.001..=2000.).contains(&c.at) || c.surface == p.face)
                || p.openings
                    .iter()
                    .any(|(i, r)| *i == 0 || !(r.start.abs() <= 2. && r.end.abs() <= 2.))
            {
                return Err(format!(
                    "Wand #{id} hat ungültige Maße oder widersprüchliche Bezüge."
                ));
            }
        }
        Ok(())
    }
}
/// Das Volumenmodell verwendet die vier Eckstationen der Laibung.
/// Ein negativer Wert der Erweiterung lässt die freie Öffnung außen enger werden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Opening {
    pub id: u32,
    pub door: bool,
    pub left: [f64; 2],
    pub right: [f64; 2],
    pub sill: f64,
    pub top: f64,
}
impl Opening {
    pub fn interval(self, q: f64) -> [f64; 2] {
        [
            mix(self.left[0], self.left[1], q),
            mix(self.right[0], self.right[1], q),
        ]
    }
    pub fn width(self, q: f64) -> f64 {
        let [a, b] = self.interval(q);
        b - a
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plane {
    offset: f64,
    origin: Pt,
    gradient: Pt,
}
/// Eine Wand bleibt zur Achse desselben Zeichenobjekts und zu dessen
/// Öffnungen verknüpft. Die planaren Wandflächen werden nie mit der
/// Bildtriangulierung vermessen.
#[derive(Clone, Debug)]
pub(crate) struct Wall {
    pub id: u32,
    pub profile: Profile,
    pub axis: Axis,
    pub depths: [f64; 2],
    pub heights: [f64; 2],
    pub holes: Vec<Opening>,
    plane: Option<Plane>,
}
impl Wall {
    pub fn length(&self) -> f64 {
        self.axis.length
    }
    pub fn thickness(&self, s: f64) -> f64 {
        mix(self.depths[0], self.depths[1], s / self.length())
    }
    pub fn taper(&self) -> f64 {
        (self.depths[1] - self.depths[0]) / self.length()
    }
    pub fn offset(&self, s: f64, q: f64, z: f64) -> f64 {
        (q - 0.5) * self.thickness(s) + z * self.profile.lean
    }
    pub fn at(&self, s: f64, q: f64, z: f64) -> Point {
        let (p, v) = self.axis.station(s);
        (p + v * self.offset(s, q, z), z)
    }
    pub fn top(&self, s: f64, q: f64) -> f64 {
        if let Some(plane) = self.plane {
            let (p, v) = self.axis.station(s);
            let d = dot(plane.gradient, v);
            let h = plane.offset
                + dot(plane.gradient, p - plane.origin)
                + d * ((q - 0.5) * self.thickness(s));
            h / (1. - self.profile.lean * d)
        } else {
            mix(self.heights[0], self.heights[1], s / self.length())
        }
    }
    pub fn finish(&self, s: f64) -> Finish {
        self.profile
            .change
            .filter(|c| c.at <= s)
            .map_or(self.profile.face, |c| c.surface)
    }
    pub fn build(
        w: &Item,
        holes: &[&Item],
        profile: &Profile,
        roof: Option<(&Body, f64)>,
    ) -> R<Self> {
        if w.kind != Kind::Wall
            || w.id == 0
            || !((0.025..=3.).contains(&w.thick) && (0.05..=100.).contains(&w.height))
        {
            return Err("Wand mit zulässiger Anfangsdicke und Anfangshöhe wählen.".into());
        }
        let axis = Axis::new(w.a, w.b, profile.bow)?;
        let l = axis.length;
        let mut wall = Self {
            id: w.id,
            profile: profile.clone(),
            axis,
            depths: [w.thick, profile.end_depth.unwrap_or(w.thick)],
            heights: [w.height, profile.end_height.unwrap_or(w.height)],
            holes: vec![],
            plane: None,
        };
        let prefix = |x: &str| format!("Wand #{} · {x}", w.id);
        if !profile.lean.is_finite()
            || profile.lean.abs() > 0.65
            || !(0.025..=3.).contains(&wall.depths[1])
            || !(0.05..=100.).contains(&wall.heights[1])
        {
            return Err(prefix("Unzulässige Neigung, Endhöhe oder Enddicke."));
        }
        if let Some(head) = &profile.head {
            let (v, base) = roof
                .filter(|(v, _)| v.id == head.roof && v.kind == BodyKind::Roof)
                .ok_or_else(|| prefix("Die zugeordnete Dachfläche fehlt."))?;
            wall.tie(v, base, head.gap)?;
        }
        if holes.len() > 512 {
            return Err(prefix("Zu viele Öffnungen."));
        }
        for &o in holes {
            if o.host != w.id || !o.kind.is_opening() {
                return Err(prefix("Öffnungsbezug prüfen."));
            }
            let s = axis.fraction((o.a + o.b) * 0.5) * l;
            let d = o.a.dist(o.b) * 0.5;
            let k = profile.openings.get(&o.id).copied().unwrap_or_default();
            let cut = Opening {
                id: o.id,
                door: o.kind == Kind::Door,
                left: [s - d - k.start, s - d],
                right: [s + d + k.end, s + d],
                sill: o.sill,
                top: o.sill + o.height,
            };
            if !(cut.sill >= 0.
                && cut.top >= cut.sill + 0.001
                && cut.width(0.) >= 0.01
                && cut.width(1.) >= 0.01
                && k.start.abs() <= 2.
                && k.end.abs() <= 2.)
            {
                return Err(prefix(&format!(
                    "Öffnung #{} · Die Laibungen kreuzen sich oder Maße fehlen.",
                    o.id
                )));
            }
            wall.holes.push(cut)
        }
        wall.holes.sort_by(|x, y| x.left[1].total_cmp(&y.left[1]));
        let ids = wall.holes.iter().map(|h| h.id).collect::<BTreeSet<_>>();
        if ids.len() != holes.len() || profile.openings.keys().any(|id| !ids.contains(id)) {
            return Err(prefix("Die zugehörige Öffnung fehlt oder ist doppelt."));
        }
        if profile
            .change
            .is_some_and(|c| !(c.at > 0.001 && c.at < l - 0.001) || c.surface == profile.face)
        {
            return Err(prefix("Den Materialwechsel innerhalb der Wand setzen."));
        }
        for j in 0..2 {
            let mut last = 0.;
            for hole in &wall.holes {
                if hole.left[j] - last < 0.001 || l - hole.right[j] < 0.001 {
                    return Err(prefix(&format!(
                        "Bei {:.3} m fehlt Platz für die Laibung #{}.",
                        hole.left[j], hole.id
                    )));
                }
                last = hole.right[j]
            }
        }
        for h in &wall.holes {
            if let Some(c) = profile.change {
                for side in [h.left, h.right] {
                    if (side[0] - c.at).abs() < 0.0005 && (side[1] - c.at).abs() < 0.0005 {
                        continue;
                    }
                    if c.at + 0.0005 > side[0].min(side[1]) && c.at - 0.0005 < side[0].max(side[1])
                    {
                        return Err(prefix("Materialwechsel kreuzt eine schräge Laibung. Station außerhalb der Laibung wählen."));
                    }
                }
            }
        }
        wall.verify_clearance()?;
        Ok(wall)
    }
}
