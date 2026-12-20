//! Analytische Profile in Metern. Öffnungen werden entlang der gerichteten
//! Wandachse stationiert. Die Orientierung der eingegebenen Endpunkte bleibt
//! erhalten. Mengen sind einzelne Bauteilvolumina ohne Eckverschneidung.
use super::{Item, Kind, ObjectRef, Pt, Result};
use crate::{gebaeude::Plate, platte};
use serde::{Deserialize, Serialize};

pub struct GeometryKernel;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub origin: Pt,
    pub tangent: Pt,
    pub normal: Pt,
    pub length: f64,
}
impl Frame {
    pub fn to_local(self, p: Pt) -> Pt {
        let d = p - self.origin;
        Pt::new(
            d.x * self.tangent.x + d.y * self.tangent.y,
            d.x * self.normal.x + d.y * self.normal.y,
        )
    }
    pub fn world(self, u: f64, v: f64) -> Pt {
        self.origin + self.tangent * u + self.normal * v
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub host: ObjectRef,
    pub center: f64,
    pub width: f64,
    pub sill: f64,
    pub height: f64,
    pub reversed: bool,
    #[serde(default, skip_serializing_if = "crate::kern::normal_swing")]
    pub back_swing: bool,
}
impl Opening {
    pub fn area(&self) -> f64 {
        self.width * self.height
    }
    pub fn start(&self) -> f64 {
        self.center - self.width * 0.5
    }
    pub fn end(&self) -> f64 {
        self.center + self.width * 0.5
    }
    pub(crate) fn write(&self, wall: &Item, cut: &mut Item) -> Result<()> {
        let f = GeometryKernel::frame(wall)?;
        if !self.center.is_finite()
            || !self.width.is_finite()
            || self.width < 0.001 - 1e-8
            || self.start() < -1e-8
            || self.end() > f.length + 1e-8
            || !self.sill.is_finite()
            || self.sill < 0.
            || !self.height.is_finite()
            || self.height < 0.001
            || self.height + self.sill > wall.height + 1e-8
        {
            return Err(format!(
                "Öffnung {} passt mit diesen Maßen nicht in Wand {}.",
                cut.id, wall.id
            ));
        }
        let (a, b) = (f.world(self.start(), 0.), f.world(self.end(), 0.));
        (cut.a, cut.b) = if self.reversed { (b, a) } else { (a, b) };
        cut.sill = self.sill;
        cut.back_swing = self.back_swing;
        cut.height = self.height;
        cut.thick = wall.thick;
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct Wall {
    pub frame: Frame,
    pub profile: [Pt; 4],
    pub z: f64,
    pub height: f64,
    pub thickness: f64,
    pub openings: Vec<Opening>,
}
impl Wall {
    pub fn gross_volume(&self) -> f64 {
        self.frame.length * self.height * self.thickness
    }
    pub fn net_volume(&self) -> f64 {
        let voids = self.openings.iter().map(Opening::area).sum::<f64>();
        ((self.frame.length * self.height - voids) * self.thickness).max(0.)
    }
}
#[derive(Clone, Debug)]
pub struct PlateProfile {
    pub outline: Vec<Pt>,
    pub holes: Vec<(Pt, Pt)>,
    pub z: f64,
    pub depth: f64,
}
impl PlateProfile {
    pub fn area(&self) -> f64 {
        platte::flaeche(&self.outline)
            - self
                .holes
                .iter()
                .map(|(a, b)| (b.x - a.x) * (b.y - a.y))
                .sum::<f64>()
    }
    pub fn volume(&self) -> f64 {
        self.area() * self.depth
    }
}
impl GeometryKernel {
    pub fn frame(w: &Item) -> Result<Frame> {
        let length = w.b.dist(w.a);
        if w.kind != Kind::Wall || !length.is_finite() || length < 0.001 - 1e-8 {
            return Err("Für den lokalen Bezug ist eine gültige Wandachse nötig.".into());
        }
        let tangent = (w.b - w.a) * (1. / length);
        Ok(Frame {
            origin: w.a,
            tangent,
            normal: Pt::new(-tangent.y, tangent.x),
            length,
        })
    }
    pub(super) fn opening(w: &Item, i: &Item, host: ObjectRef) -> Result<Opening> {
        if i.host != w.id || !i.kind.is_opening() {
            return Err("Der Wandbezug der Öffnung ist ungültig.".into());
        }
        let f = Self::frame(w)?;
        let a = f.to_local(i.a);
        let b = f.to_local(i.b);
        if a.y.abs() > 1e-8 || b.y.abs() > 1e-8 {
            return Err("Die Öffnung verläuft außerhalb der Achse.".into());
        }
        Ok(Opening {
            host,
            center: (a.x + b.x) * 0.5,
            width: (a.x - b.x).abs(),
            sill: i.sill,
            height: i.height,
            reversed: a.x > b.x,
            back_swing: i.back_swing,
        })
    }
    pub(super) fn wall(w: &Item, z: f64, mut openings: Vec<Opening>) -> Result<Wall> {
        let f = Self::frame(w)?;
        let t = w.thick * 0.5;
        let profile = [
            f.world(0., -t),
            f.world(f.length, -t),
            f.world(f.length, t),
            f.world(0., t),
        ];
        openings.sort_by(|a, b| a.center.total_cmp(&b.center));
        Ok(Wall {
            frame: f,
            profile,
            z,
            height: w.height,
            thickness: w.thick,
            openings,
        })
    }
    pub(super) fn plate(p: &Plate, z: f64, holes: Vec<(Pt, Pt)>) -> Result<PlateProfile> {
        platte::pruefe(&p.outline)?;
        for &(lo, hi) in &holes {
            platte::loch_ok(&p.outline, lo, hi)?;
        }
        Ok(PlateProfile {
            outline: p.outline.clone(),
            holes,
            z,
            depth: p.slab,
        })
    }
}
