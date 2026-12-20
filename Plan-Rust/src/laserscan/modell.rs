//! Aufmaß in bearbeitbare Bauteile überführen. Jeder Vorschlag enthält
//! Messbezug, Korrekturen und die tatsächlich eingebauten Modellobjekte.
use super::befund::Study;
use super::*;
use crate::{
    app::find,
    baukoerper::{Body, Kind as BodyKind},
    detail::Book,
    folgen::checksum,
    kern::{self, Doc, Item, Kind, Pt},
};
use aufmasskern::{
    bestand::{self, Opening, Room, Wall, Xy},
    kacheln::Source,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
mod aenderung;
pub(crate) mod bild;
pub(super) mod dialog;
pub(crate) mod probe;
#[cfg(test)]
mod tests;
mod ursprung;
mod vergleich;
use aenderung::{Application, Edit, Preview};
pub(crate) use ursprung::Archive;
use ursprung::{Bundle, Proof, Receipt, Recorded, Snapshot};
use vergleich::Comparison;

fn key(b: &Book, id: u32) -> String {
    b.identity.key(&format!("item/{id}"))
}
fn height(b: &Book) -> f64 {
    b.house.as_ref().map_or(0., |h| h.z(h.active))
}
fn mm(x: f64) -> f64 {
    (x * 1000.).round()
}
fn m(x: f64) -> f64 {
    mm(x) * 0.001
}
fn dy(a: Pt, b: Pt) -> Pt {
    let d = b - a;
    Pt::new(d.y, -d.x) * (1. / a.dist(b).max(1e-12))
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn vec(a: Xy) -> Pt {
    Pt::new(a[0], a[1])
}
fn xy(a: Pt) -> Xy {
    [a.x, a.y]
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Transform {
    // Maßstab auf der horizontalen Ebene im CAD je Meter im Scan.
    scale: f64,
    origin: Xy,
    at: Pt,
    angle: f64,
    z: f64,
    aligned: bool,
}
impl Transform {
    fn map(&self, a: Xy) -> Pt {
        let d = vec(a) - vec(self.origin);
        let (s, c) = self.angle.to_radians().sin_cos();
        self.at + Pt::new(d.x * c - d.y * s, -d.x * s - d.y * c) * self.scale
    }
    fn inverse(&self, a: Pt) -> Xy {
        let v = (a - self.at) * (1. / self.scale);
        let (s, c) = self.angle.to_radians().sin_cos();
        [
            self.origin[0] + c * v.x - s * v.y,
            self.origin[1] - s * v.x - c * v.y,
        ]
    }
    fn for_plan(d: &Doc, b: &Book, frame: &Frame, rooms: &[Room]) -> Result<Self> {
        let floor = rooms[0].floor;
        let points = rooms
            .iter()
            .flat_map(|r| r.walls.iter().flat_map(|w| [w.a, w.b]));
        let origin = points.fold([f64::INFINITY, f64::NEG_INFINITY], |[x, y], v| {
            [x.min(v[0]), y.max(v[1])]
        });
        let at = frame.plan([origin[0], origin[1], 0.]);
        let mut v = Self {
            origin,
            at: Pt::new(0., 0.),
            scale: 1.,
            angle: 0.,
            z: height(b) - floor,
            aligned: at.is_some(),
        };
        if let Some([x, y, z]) = at {
            v.at = Pt::new(x, y);
            v.z = z;
            match frame {
                Frame::Grid { placement, .. } => {
                    v.scale = 1. / placement.scale;
                    v.angle = -placement.angle;
                }
                Frame::Local { angle, .. } => v.angle = *angle,
                _ => {}
            }
        } else {
            let last = d
                .items
                .iter()
                .flat_map(|i| [i.a.x + i.thick, i.b.x + i.thick])
                .chain(
                    b.volumes
                        .bodies
                        .iter()
                        .flat_map(|v| v.ring.iter().map(|p| p.x)),
                )
                .reduce(f64::max);
            v.at = Pt::new(last.map_or(0., |x| (x + 1.5).ceil()), 0.);
        }
        v.check()?;
        Ok(v)
    }
    fn check(&self) -> Result<()> {
        if self.at.x.abs() <= 100000.
            && self.at.y.abs() <= 100000.
            && self.z.abs() <= 1e9
            && self.origin.iter().all(|q| q.abs() <= 1e9)
            && (-360.0..=360.0).contains(&self.angle)
            && (0.90..=1.12).contains(&self.scale)
        {
            Ok(())
        } else {
            Err("Lage oder Bezug außerhalb des Zeichenbereichs. Lokalen Bezug prüfen.".into())
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
enum Class {
    Open,
    Window,
    Door,
    Blocked,
}
impl Class {
    fn label(self) -> &'static str {
        match self {
            Self::Open => "Ungeklärt",
            Self::Window => "Fenster",
            Self::Door => "Tür",
            Self::Blocked => "Verdeckt",
        }
    }
    fn kind(self) -> Option<Kind> {
        match self {
            Self::Window => Some(Kind::Window),
            Self::Door => Some(Kind::Door),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Cut {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture: Option<Box<bild::Decision>>,
    label: Class,
    // Werte relativ zur korrigierten Innenkante im Zeichenmaß.
    start: f64,
    width: f64,
    sill: f64,
    height: f64,
    source: Option<usize>,
}
impl Cut {
    fn sill_pair(source: Option<&Opening>) -> Option<[i64; 2]> {
        source
            .filter(|g| g.sill > 0.)
            .map(|g| [mm(g.sill) as i64, mm(g.height()) as i64])
    }
    fn switch_class(&mut self, choice: Class, observed: Option<[i64; 2]>) {
        if choice == self.label {
            return;
        }
        self.label = choice;
        if choice == Class::Door {
            self.height += self.sill;
            self.sill = 0.;
        } else if choice == Class::Window && self.sill == 0. {
            if let Some([s, h]) = observed {
                self.sill = s as f64 * 0.001;
                self.height = h as f64 * 0.001;
            }
        }
    }
    fn new(index: usize, o: &Opening, k: f64) -> Self {
        Self {
            label: Class::Open,
            start: m(o.start * k),
            width: m(o.width() * k),
            sill: m(o.sill),
            height: m(o.height()),
            source: Some(index),
            picture: None,
        }
    }
    fn check(&self, length: f64, h: f64) -> Result<()> {
        if self.label.kind().is_some()
            && (!(0.01..=100.).contains(&self.width)
                || self.start < 0.
                || self.start + self.width > length + 0.000001
                || !(0.01..=100.).contains(&self.height)
                || !(0.0..=100.).contains(&self.sill)
                || self.height + self.sill > h + 1e-6
                || (self.label == Class::Door && self.sill > 1e-6))
        {
            return Err(
                "Öffnung außerhalb der Wand. Abstand, Breite, Brüstung und Höhe prüfen.".into(),
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Shape {
    create: bool,
    offset: Pt,
    thick: f64,
    cuts: Vec<Cut>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Choice {
    keep: bool,
    name: String,
    height: f64,
    slab: bool,
    ceiling: bool,
    lower: f64,
    upper: f64,
    walls: Vec<Shape>,
    end: Pt,
}
impl Choice {
    fn new(index: usize, r: &Room, k: f64) -> Self {
        Self {
            keep: index == 0,
            name: format!("Bereich {}", index + 1),
            height: m(r.height),
            slab: r.closed && r.base.is_some(),
            ceiling: r.closed && r.ceiling.is_some(),
            lower: 0.20,
            upper: 0.18,
            end: Pt::default(),
            walls: r
                .walls
                .iter()
                .map(|w| Shape {
                    create: true,
                    offset: Pt::default(),
                    thick: 0.24,
                    cuts: w
                        .gaps
                        .iter()
                        .enumerate()
                        .map(|(i, g)| Cut::new(i, g, k))
                        .collect(),
                })
                .collect(),
        }
    }
    fn adjusted(&self, r: &Room, t: &Transform) -> Result<Room> {
        let n = self.walls.len();
        if n < 2
            || n != r.walls.len()
            || n > 24
            || self.name.trim().is_empty()
            || self.name.chars().count() > 38
            || self.name.chars().any(|c| c.is_control())
            || !(0.30..=100.).contains(&self.height)
        {
            return Err("Bezeichnung, Wandanzahl und Höhe prüfen.".into());
        }
        if (self.slab || self.ceiling) && (!r.closed || self.walls.iter().any(|q| !q.create)) {
            return Err("Platten benötigen eine geschlossene Raumkontur.".into());
        }
        if !self.walls.iter().any(|q| q.create) {
            return Err("Mindestens eine Wand zum Übernehmen wählen.".into());
        }
        let mut room = r.clone();
        let correct = |a: Xy, c: Pt| t.inverse(t.map(a) + c);
        for (i, w) in room.walls.iter_mut().enumerate() {
            let q = &self.walls[i];
            w.a = correct(w.a, q.offset);
            w.b = correct(
                w.b,
                if i + 1 < n {
                    self.walls[i + 1].offset
                } else if room.closed {
                    self.walls[0].offset
                } else {
                    self.end
                },
            );
            if !(0.05..=10000.).contains(&w.length()) || q.cuts.len() > 200 {
                return Err("Wand zu kurz oder zu viele Öffnungen.".into());
            }
            if q.create {
                for c in &q.cuts {
                    c.check(w.length() * t.scale, self.height)?
                }
            }
        }
        Ok(room)
    }
    fn axes(&self, r: &Room, t: &Transform) -> Result<(Room, Vec<[Pt; 2]>)> {
        let adj = self.adjusted(r, t)?;
        let thick = self
            .walls
            .iter()
            .map(|s| s.thick / t.scale)
            .collect::<Vec<_>>();
        let axes = adj
            .axes(&thick)?
            .into_iter()
            .map(|v| v.map(|p| t.map(p)))
            .collect::<Vec<_>>();
        Ok((adj, axes))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Recipe {
    transform: Transform,
    rooms: Vec<Choice>,
}
impl Recipe {
    fn new(p: &Plan, pack: &Bundle) -> Result<Self> {
        let mut transform = Transform::for_plan(&p.doc, &p.book, &pack.frame, &pack.rooms)?;
        if let Some(f) = p.book.stock.matching(pack, &p.book) {
            transform = f;
        }
        let rooms = pack
            .rooms
            .iter()
            .enumerate()
            .map(|(i, r)| Choice::new(i, r, transform.scale))
            .collect();
        Ok(Self { transform, rooms })
    }
}
