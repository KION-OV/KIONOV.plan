//! Gemeinsamer Maßentwurf für Öffnungen in allen vier Ansichten.
//! Die Kamera projiziert nur die Griffe. Die Geometrie rechnet in Projektmetern.
use crate::{
    app::{find, Plan},
    kern::{Doc, Item, Kind, Pt},
};
use serde::{Deserialize, Serialize};
mod ansicht;
mod auftrag;
mod dialog;
mod modell;
mod probe;
#[cfg(test)]
mod tests;
pub(crate) use auftrag::recognizes;
pub(crate) use dialog::Editor;
use modell::{Basis, Receipt};
pub(crate) use probe::{run, screen};
type R<T> = Result<T, String>;
fn pretty(x: f64) -> String {
    let q = format!("{x:.6}");
    let q = q.trim_end_matches('0').trim_end_matches('.');
    if q == "-0" {
        "0".into()
    } else {
        q.replace('.', ",")
    }
}
fn mm(x: f64) -> String {
    format!("{} mm", pretty(x * 1000.))
}
fn mm_value(x: f64) -> String {
    pretty(x * 1000.)
}
fn m(x: f64) -> String {
    format!("{} m", pretty(x))
}
fn typ(i: &Item) -> &'static str {
    if i.kind == Kind::Door {
        "Tür"
    } else {
        "Fenster"
    }
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Station {
    Start,
    #[default]
    Center,
    End,
}
impl Station {
    const ALL: [Self; 3] = [Self::Start, Self::Center, Self::End];
    fn caption(self) -> &'static str {
        match self {
            Self::Start => "Anfang",
            Self::Center => "Mitte",
            Self::End => "Ende",
        }
    }
    fn share(self) -> f64 {
        match self {
            Self::Start => 0.,
            Self::Center => 0.5,
            Self::End => 1.,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Hold {
    #[default]
    Height,
    Head,
}
impl Hold {
    fn caption(self) -> &'static str {
        match self {
            Self::Height => "Höhe fest",
            Self::Head => "Sturz fest",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Axis {
    Width,
    Along,
    Lower,
    Upper,
}
impl Axis {
    const ALL: [Self; 4] = [Self::Width, Self::Along, Self::Lower, Self::Upper];
    fn index(self) -> usize {
        match self {
            Self::Width => 0,
            Self::Along => 1,
            Self::Lower => 2,
            Self::Upper => 3,
        }
    }
    fn vertical(self) -> bool {
        matches!(self, Self::Lower | Self::Upper)
    }
    fn label(self, station: Station, door: bool) -> &'static str {
        match self {
            Self::Width => "Breite",
            Self::Along => match station {
                Station::Start => "Anfang ab A",
                Station::Center => "Mitte ab A",
                Station::End => "Ende ab A",
            },
            Self::Lower => {
                if door {
                    "Schwelle"
                } else {
                    "Brüstung"
                }
            }
            Self::Upper => "Oberkante",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Size {
    left: f64,
    width: f64,
    sill: f64,
    height: f64,
}
impl Size {
    fn right(&self) -> f64 {
        self.left + self.width
    }
    fn x(&self, a: Station) -> f64 {
        self.left + a.share() * self.width
    }
    fn head(&self) -> f64 {
        self.sill + self.height
    }
    fn area(&self) -> f64 {
        self.width * self.height
    }
    fn get(&self, axis: Axis, s: Station) -> f64 {
        match axis {
            Axis::Width => self.width,
            Axis::Along => self.x(s),
            Axis::Lower => self.sill,
            Axis::Upper => self.head(),
        }
    }
    fn with(&self, axis: Axis, value: f64, station: Station, hold: Hold) -> Self {
        let mut v = *self;
        match axis {
            Axis::Width => {
                v.width = value;
                v.left = self.x(station) - station.share() * value
            }
            Axis::Along => v.left = value - station.share() * v.width,
            Axis::Lower => {
                v.sill = value;
                if hold == Hold::Head {
                    v.height = self.head() - value
                }
            }
            Axis::Upper => v.height = value - v.sill,
        }
        v
    }
    fn same(&self, v: &Self) -> bool {
        Axis::ALL
            .into_iter()
            .all(|a| (self.get(a, Station::Start) - v.get(a, Station::Start)).abs() <= 1e-9)
    }
}
fn value(text: &str) -> R<f64> {
    let s = text
        .trim()
        .to_lowercase()
        .replace('−', "-")
        .replace(',', ".");
    let (n, scale) = if let Some(v) = s.strip_suffix("mm") {
        (v, 0.001)
    } else if let Some(v) = s.strip_suffix("cm") {
        (v, 0.01)
    } else if let Some(v) = s.strip_suffix('m') {
        (v, 1.)
    } else {
        (&s[..], 0.001)
    };
    let n = n.trim();
    if n.bytes()
        .any(|q| !q.is_ascii_digit() && !matches!(q, b'+' | b'-' | b'.'))
    {
        return Err("Maß in mm, cm oder m angeben.".into());
    }
    n.parse::<f64>()
        .ok()
        .map(|x| x * scale)
        .filter(|x| x.abs() <= 200_000.)
        .ok_or_else(|| "Maß in mm, cm oder m angeben.".into())
}
