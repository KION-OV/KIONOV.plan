//! Präzise Änderungen mit Vorschau. Die Kennungen entstehen im Projekt,
//! der Geometriekern erhält ausschließlich Körperpunkte und Maßangaben.
use crate::{
    app::{find, name, Plan},
    detail::Book,
    kern::{self, Doc, Item, Kind, Pt},
};
use geometriekern::{umformen::Change, Point};
use serde::Serialize;
use std::collections::{BTreeMap as Map, BTreeSet as Set};
mod auftrag;
mod eingabe;
mod folge;
mod modell;
use eingabe::Inputs;
mod dialog;
mod probe;
#[cfg(test)]
mod tests;
mod zeichnung;
pub(crate) use auftrag::recognizes;
pub(crate) use dialog::Editor;
use modell::{Basis, Preview, Receipt};
pub(crate) use probe::{run, screen};
type R<T> = Result<T, String>;
const EPS: f64 = 1e-8;
fn xy(p: Pt) -> Point {
    Point::new(p.x, p.y)
}
fn pos(p: Point) -> Pt {
    Pt::new(p.x, p.y)
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn len(i: &Item) -> f64 {
    i.a.dist(i.b)
}
fn unit(i: &Item) -> Pt {
    (i.b - i.a) * (1. / len(i))
}
fn num(n: f64) -> String {
    let t = format!("{:.4}", n);
    let s = t.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.replace('.', ",")
    }
}
fn mm(m: f64) -> String {
    format!("{} mm", num(m * 1000.))
}
fn location(q: Pt) -> String {
    format!("{} / {}", num(q.x), num(q.y))
}
fn desc(i: &Item) -> String {
    format!("{} #{}", name(i.kind), i.id)
}
fn atom(i: &Item) -> bool {
    matches!(i.kind, Kind::Light | Kind::Air)
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "werkzeug")]
enum Act {
    Map { op: Change, copy: bool },
    Split { at: f64 },
    Extend { delta: f64, start: bool },
}
impl Act {
    fn copying(self) -> bool {
        matches!(self, Self::Map { copy: true, .. })
    }
    fn phrase(self) -> String {
        let prefix = if self.copying() { "Kopie · " } else { "" };
        let m = match self {
            Self::Map {
                op: Change::Rotate { center, angle },
                ..
            } => format!(
                "Um {}° um {} m drehen",
                num(angle.to_degrees()),
                location(pos(center))
            ),
            Self::Map {
                op: Change::Reflect { through, bearing },
                ..
            } => format!(
                "An {}° durch {} m spiegeln",
                num(bearing.to_degrees()),
                location(pos(through))
            ),
            Self::Map {
                op: Change::Stretch { a, b, delta },
                ..
            } => format!(
                "Im Rahmen {} bis {} m strecken · ΔX {} · ΔY {}",
                location(pos(a)),
                location(pos(b)),
                mm(delta.x),
                mm(delta.y)
            ),
            Self::Split { at } => format!("Bei {} ab A teilen", mm(at)),
            Self::Extend { delta, start } => format!(
                "An {} um {} {}",
                if start { "A" } else { "B" },
                mm(delta.abs()),
                if delta < 0. { "kürzen" } else { "verlängern" }
            ),
        };
        format!("{prefix}{m}")
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Request {
    act: Act,
    linked: bool,
}
