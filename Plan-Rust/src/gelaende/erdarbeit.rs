//! Zweistufige Geländemengen. Rohpunkte und Planungsparameter sind maßgeblich.
//! Die nachgerechnete Bilanz gilt nur für die genau benannten Messflächen.
use super::{
    dialog::{read_local, write_local},
    *,
};
use geometriekern::{
    erdarbeit::{Earthwork, Fault, Isoline, Kind as Soil, Surface, Totals},
    Point,
};
use sha2::{Digest, Sha256};
use std::path::Path;
mod ansicht;
pub(crate) mod entwurfsort;
pub(crate) mod auftrag;
mod bilanz;
mod datei;
mod karte;
mod keller;
pub(crate) mod profil; // BIM-37
pub(crate) mod hanghaus;
pub(crate) mod probe;
#[cfg(test)]
mod tests;
pub(crate) use ansicht::Editor;

type R<T> = Result<T, String>;
const KEIL: &str = "P;A;0;0;127.5\nP;B;12;0;130.5\nP;C;12;8;130.5\nP;D;0;8;127.5\nG;A;B;C;D\n";
const TEIL: &str = "P;N1;8;-3;129\nP;N2;16;-3;129\nP;N3;16;6;129\nP;N4;8;6;129\nG;N1;N2;N3;N4\n";
const VER: u16 = 1;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Stock,
    Design,
    #[default]
    Earth,
}
impl Stage {
    fn text(self) -> &'static str {
        match self {
            Self::Stock => "Bestand",
            Self::Design => "Planung",
            Self::Earth => "Erdarbeiten",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Grade {
    x: f64,
    y: f64,
    z: f64,
    sx: f64,
    sy: f64,
}
impl Grade {
    fn surface(&self, g: &Terrain) -> R<Terrain> {
        self.valid()?;
        let mut out = g.clone();
        for n in &mut out.points {
            n.z = self.elevation(n.p.x, n.p.y);
        }
        out.source = "Planum".into();
        Ok(out)
    }
    fn valid(&self) -> R<()> {
        if ![self.x, self.y, self.z]
            .into_iter()
            .all(|n| n.is_finite() && n.abs() <= 1e5)
            || ![self.sx, self.sy]
                .into_iter()
                .all(|n| n.is_finite() && n.abs() <= 500.)
        {
            return Err("Bezugspunkt, Bezugshöhe und Neigung in Prozent prüfen.".into());
        }
        Ok(())
    }
    fn elevation(&self, x: f64, y: f64) -> f64 {
        self.z + (x - self.x) * (self.sx / 100.) + (y - self.y) * (self.sy / 100.)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Target {
    Plane(Grade),
    Points(Terrain),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Trace {
    task: String,
    request: Grade,
    balance: bool,
    initial: Grade,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Work {
    version: u16,
    source: String,
    design: Target,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin: Option<Trace>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    forms: Option<Box<hanghaus::formen::Forms>>,
    interval: f64,
    lines: bool,
    display: Stage,
    design_3d: bool,
    totals: Totals,
}
impl Work {
    /// KOS-02 · Abtrag und Auftrag in m³. Der dritte Wert ist wahr, wenn
    /// Gelände und Planung sich nur teilweise überdecken.
    pub(super) fn massen(&self) -> (f64, f64, bool) {
        (self.totals.cut, self.totals.fill, bilanz::partial(self.totals))
    }
}
fn code(t: &Terrain) -> String {
    format!("{:x}", Sha256::digest(t.csv().as_bytes()))
}
fn fault(e: Fault) -> String {
    match e {
        Fault::Empty => "Das Gelände enthält keine Dreiecke.".into(),
        Fault::Value => "Die Koordinaten oder Höhen sind ungültig.".into(),
        Fault::Sliver(i) => format!("Geländedreieck {} ist zu schmal.", i + 1),
        Fault::Overlap(i, j) => format!("Dreiecke {} und {} überdecken sich.", i + 1, j + 1),
        Fault::Conflict(i, j) => format!(
            "Dreiecke {} und {} widersprechen sich an ihrer Kante.",
            i + 1,
            j + 1
        ),
        Fault::Coverage => {
            "Die Gelände haben keine sicher vergleichbare Fläche. Lage und Einheit prüfen.".into()
        }
        Fault::Level => "Einen gültigen Abstand für die Höhenlinien angeben.".into(),
        Fault::Budget => {
            "Zu viele Schnitte. Höhenabstand vergrößern oder Gelände eingrenzen.".into()
        }
    }
}
pub(super) fn surface(t: &Terrain) -> R<Surface> {
    let rows = t
        .triangulate()?
        .into_iter()
        .map(|tri| t.xyz(tri))
        .collect::<Vec<_>>();
    Surface::from_triangles(&rows).map_err(fault)
}
struct Calculation {
    before: Surface,
    after: Surface,
    result: Earthwork,
    design: Terrain,
}
impl Calculation {
    fn build(t: &Terrain, d: &Target) -> R<Self> {
        let before = surface(t)?;
        let design = match d {
            Target::Plane(g) => g.surface(t)?,
            Target::Points(p) => p.clone(),
        };
        let after = surface(&design)?;
        let result = Earthwork::compare(&before, &after).map_err(fault)?;
        Ok(Self {
            before,
            after,
            result,
            design,
        })
    }
    fn at(&self, p: Point) -> (Option<f64>, Option<f64>) {
        (self.before.height(p), self.after.height(p))
    }
    fn lines(&self, stage: Stage, step: f64) -> R<Vec<Isoline>> {
        if !(0.005..=250.).contains(&step) {
            return Err("Abstand zwischen 5 mm und 250 m wählen.".into());
        }
        let g = if stage == Stage::Design {
            &self.after
        } else {
            &self.before
        };
        if (g.high - g.low) / step > 2048. {
            return Err("Mehr als 2.048 Höhenstufen. Größeren Abstand wählen.".into());
        }
        let mut v = g.contours(step, 0.).map_err(fault)?;
        if v.len() > 15000 {
            return Err("Mehr als 15.000 Abschnitte. Größeren Abstand wählen.".into());
        }
        v.sort_by(|a, b| a.height.total_cmp(&b.height));
        Ok(v)
    }
}
impl Work {
    pub(super) fn in_model(&self) -> String {
        format!(
            "3D · {}   |   Abtrag {} · Auftrag {}",
            if self.design_3d { "Planung" } else { "Bestand" },
            bilanz::mass(self.totals.cut),
            bilanz::mass(self.totals.fill)
        )
    }
    fn verify(&self, t: &Terrain) -> R<Calculation> {
        if self.version != VER || self.source != code(t) {
            return Err("Der Höhenbezug der Erdarbeiten passt nicht zum Bestand.".into());
        }
        let q = Calculation::build(t, &self.design)?;
        if !bilanz::close(self.totals, q.result.totals) {
            return Err("Die gespeicherte Massenbilanz weicht von der Neuberechnung ab.".into());
        }
        if !(0.005..=250.).contains(&self.interval) {
            return Err("Abstand der Höhenlinien ungültig.".into());
        }
        if let Some(o) = &self.origin {
            o.verify(t)?;
            if !matches!(self.design, Target::Plane(_)) {
                return Err("Auftrag gehört zu einem Planum.".into());
            }
        }
        if self.lines {
            q.lines(self.display, self.interval)?;
        }
        Ok(q)
    }
}
impl Site {
    pub(super) fn check_work(&self) -> R<()> {
        if let Some(w) = &self.work {
            let t = self.land.as_ref().ok_or("Das Ausgangsgelände fehlt.")?;
            w.verify(t)?;
            self.check_forms()?;
        }
        Ok(())
    }
    pub(super) fn visible_surface(&self) -> Option<Terrain> {
        let stock = self.land.as_ref()?;
        if let Some(work) = self.work.as_ref() {
            if work.design_3d {
                return match &work.design {
                    Target::Plane(g) => g.surface(stock).ok(),
                    Target::Points(t) => Some(t.clone()),
                };
            }
        }
        Some(stock.clone())
    }
}
