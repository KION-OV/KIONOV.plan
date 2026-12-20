//! Profilkörper ohne Abhängigkeit vom Darstellungsnetz.
//! Alle Längen in m. Die Profilzeichnung verwendet X rechts und Y nach unten.
//! Ein waagerechtes Profil bleibt bei einer Extrusion im Grundriss.
//! Für Drehung und Führung wird seine unterste Zeichnungskante zur Basishöhe.
use super::{Curve, Edge, GeometryKernel, Issue, Path, Point, Profile, Properties, GAP, LIMIT};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
mod bahn;
mod mesh;
mod section;
pub use mesh::{Face, Side, Skin};
#[cfg(test)]
mod tests;
pub type Position = [f64; 3];
type R<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Profile(Issue),
    Parameters,
    Axis,
    MissingRail,
    ExtraRail,
    ClosedRail,
    CurvedRail(usize),
    Corner(usize),
    InsideBend(usize),
    Crossing(Issue),
    Empty,
    Limit,
    Section,
    Tessellation,
}
impl From<Issue> for Error {
    fn from(v: Issue) -> Self {
        Self::Profile(v)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, tag = "operation", rename_all = "snake_case")]
pub enum Motion {
    /// Gleiche Profile in parallelen XY-Ebenen, auch schräg.
    Extrude { height: f64, offset: Point },
    /// Senkrechte Drehachse. Winkel im Bogenmaß. Innenabstand positiv.
    Revolve {
        axis: Point,
        inner: f64,
        start: f64,
        angle: f64,
    },
    /// Waagerechter Leitweg. Positiver Versatz entlang der lokalen X-Achse.
    Sweep { offset: f64 },
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    pub base: f64,
    pub motion: Motion,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quantities {
    pub section_area: f64,
    pub section_perimeter: f64,
    pub full_area: f64,
    pub travel: f64,
    pub effective_length: f64,
    pub height: f64,
    pub z0: f64,
    pub z1: f64,
    pub gross: f64,
    pub deduction: f64,
    pub volume: f64,
}
/// Querschnitt in einem kartesischen Bezugssystem. Auch beim schiefen
/// Prisma bleibt die Schnittebene parallel zum gezeichneten Profil.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub at: Position,
    pub u: Position,
    pub v: Position,
    pub anchor: Point,
}
impl Frame {
    pub fn place(&self, q: Point) -> Position {
        let delta = q - self.anchor;
        std::array::from_fn(|i| self.at[i] + self.u[i] * delta.x + self.v[i] * delta.y)
    }
}
pub struct Solid<'a> {
    drawing: &'a Profile,
    form: Form,
    stats: Properties,
    rail: Option<bahn::Guide>,
    pub quantities: Quantities,
}
fn bounded(z: f64) -> bool {
    z.is_finite() && z.abs() <= LIMIT
}
impl GeometryKernel {
    pub fn construct<'a>(drawing: &'a Profile, form: Form, guide: Option<&Path>) -> R<Solid<'a>> {
        let stats = drawing.measure()?;
        if !bounded(form.base) {
            return Err(Error::Parameters);
        }
        if !matches!(form.motion, Motion::Sweep { .. }) && guide.is_some() {
            return Err(Error::ExtraRail);
        }
        let bounds = stats.bounds;
        let size = bounds.size();
        let mut rail = None;
        // Der lokale Weg ist affine Funktion der Abszisse des Querschnitts.
        // Deshalb genügen die ersten Flächenmomente für jede Öffnung und den Rest.
        let (height, travel, distance, turn, reference) = match form.motion {
            Motion::Extrude { height, offset } => {
                if !offset.valid()
                    || !height.is_finite()
                    || height < GAP
                    || !(bounds.lo + offset).valid()
                    || !(bounds.hi + offset).valid()
                {
                    return Err(Error::Parameters);
                }
                (height, height.hypot(offset.length()), height, 0., 0.)
            }
            Motion::Revolve {
                axis,
                inner,
                start,
                angle,
            } => {
                let r = inner + size.x;
                if !axis.valid()
                    || !bounded(inner)
                    || inner < GAP
                    || axis.x.abs() + r > LIMIT
                    || axis.y.abs() + r > LIMIT
                {
                    return Err(Error::Axis);
                }
                if !start.is_finite()
                    || start.abs() > TAU * 1e4
                    || !angle.is_finite()
                    || angle.abs() > TAU
                    || angle.abs() * inner < GAP
                {
                    return Err(Error::Parameters);
                }
                if angle.abs() < TAU && (TAU - angle.abs()) * inner < GAP {
                    return Err(Error::Parameters);
                }
                let theta = angle.abs();
                (size.y, theta * inner, theta * inner, theta, bounds.lo.x)
            }
            Motion::Sweep { offset } => {
                if !bounded(offset) {
                    return Err(Error::Parameters);
                }
                let path = guide.ok_or(Error::MissingRail)?;
                let refx = bounds.middle().x - offset;
                let stations = bahn::Guide::new(path, bounds.lo.x - refx, bounds.hi.x - refx)?;
                let length = stations.length;
                let delta = stations.turn;
                rail = Some(stations);
                (size.y, length, length, delta, refx)
            }
        };
        let area = stats.area;
        let factor = |x: f64| distance + turn * (x - reference);
        let effective_length = factor(stats.center.x);
        let volume = effective_length * area;
        let gross = factor(stats.rings[0].center.x) * stats.gross;
        let deduction = stats.rings[1..]
            .iter()
            .map(|q| q.signed_area.abs() * factor(q.center.x))
            .sum::<f64>();
        if !bounded(form.base + height)
            || !gross.is_finite()
            || volume <= 0.
            || !volume.is_finite()
            || !deduction.is_finite()
            || (gross - volume - deduction).abs() > 1e-8 * gross.max(1.)
        {
            return Err(Error::Parameters);
        }
        let quantities = Quantities {
            section_area: area,
            section_perimeter: stats.length,
            full_area: stats.gross,
            travel,
            effective_length,
            height,
            z0: form.base,
            z1: form.base + height,
            gross,
            deduction,
            volume,
        };
        Ok(Solid {
            drawing,
            form,
            stats,
            rail,
            quantities,
        })
    }
}
impl Solid<'_> {
    pub fn frame(&self, station: f64) -> R<Frame> {
        if !(0.0..=1.0).contains(&station) {
            return Err(Error::Section);
        }
        let b = self.stats.bounds;
        let base = self.form.base;
        match self.form.motion {
            Motion::Extrude { height, offset } => Ok(Frame {
                at: [
                    offset.x * station,
                    offset.y * station,
                    base + height * station,
                ],
                u: [1., 0., 0.],
                v: [0., 1., 0.],
                anchor: Point::default(),
            }),
            Motion::Revolve {
                axis,
                inner,
                start,
                angle,
            } => {
                let t = if station == 1. && angle.abs() == TAU {
                    start
                } else {
                    start + angle * station
                };
                let (s, c) = t.sin_cos();
                Ok(Frame {
                    at: [axis.x, axis.y, base],
                    u: [c, s, 0.],
                    v: [0., 0., -1.],
                    anchor: Point::new(b.lo.x - inner, b.hi.y),
                })
            }
            Motion::Sweep { offset } => {
                let rail = self.rail.as_ref().ok_or(Error::MissingRail)?;
                let (loc, u) = rail.position(station);
                Ok(Frame {
                    at: [loc.x, loc.y, base],
                    u: [u.x, u.y, 0.],
                    v: [0., 0., -1.],
                    anchor: Point::new(b.middle().x - offset, b.hi.y),
                })
            }
        }
    }
    pub fn profile(&self) -> &Profile {
        self.drawing
    }
    pub fn operation(&self) -> Form {
        self.form
    }
    pub fn properties(&self) -> &Properties {
        &self.stats
    }
    fn periodic(&self) -> bool {
        matches!(self.form.motion,Motion::Revolve{angle,..}if angle.abs()==TAU)
    }
}
