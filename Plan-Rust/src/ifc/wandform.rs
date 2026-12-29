//! BIM-46 · Wände mit Bogen, Neigung, Enddicke, schräger Laibung oder eigener
//! Oberkante als Flächenmodell. Wand, Aussparung und Einbauteile stammen aus
//! derselben Wandform wie 3D, Schnitt und Mengen.
use super::*;
use crate::baukoerper::wandform::{
    schichtung::{Einbaubezug, Quader},
    Point, Wall, TOL,
};
use crate::baukoerper::Face;

/// Überstand der Aussparung vor beiden Wandseiten wie an der geraden Wand.
const UEBERSTAND: f64 = 0.005;

/// Bezugssystem der Wand: längs der geraden Achse, quer nach innen.
#[derive(Clone, Copy)]
struct Bezug {
    a: Pt,
    u: Pt,
    /// Ursprung innerhalb der Wand.
    o: [f64; 3],
}
impl Bezug {
    fn punkt(&self, (p, z): Point) -> Point {
        let (d, u, o) = (p - self.a, self.u, self.o);
        (Pt::new(d.x * u.x + d.y * u.y - o[0], d.y * u.x - d.x * u.y - o[1]), z - o[2])
    }
    fn flaechen(&self, dreiecke: impl IntoIterator<Item = [Point; 3]>) -> Vec<Face> {
        dreiecke.into_iter().map(|t| Face { points: t.map(|p| self.punkt(p)), color: [0; 3] }).collect()
    }
}

/// Lage der Einbauteile einer Öffnung auf der Wandform.
pub(super) struct Einbau {
    ort: Einbaubezug,
    bezug: Bezug,
}
impl Einbau {
    /// `versatz` ist die Lage des Bauteils in der Öffnung: quer und nach oben.
    pub fn neu(form: &Wall, w: &Item, u: Pt, o: &Item, mitte: f64, versatz: [f64; 2]) -> Self {
        // In der Datei zeigt die Querachse nach außen.
        let bezug = Bezug { a: w.a, u, o: [mitte, -versatz[0], o.sill + versatz[1]] };
        Self { ort: Einbaubezug::neu(form, w, o), bezug }
    }
    /// Teil in Maßen der geraden Wand, Koordinaten wie `File::brick`.
    fn quader(&self, von: [f64; 3], mass: [f64; 3]) -> Quader {
        let o = &self.bezug.o;
        let y = o[1] - von[1];
        let z = o[2] + von[2];
        self.ort.quader([von[0], von[0] + mass[0]], [y - mass[1], y], [z, z + mass[2]])
    }
}

/// Maße und Mengen aus der Wandform. `NetSideArea` ist die äußere Seite.
pub(super) fn angaben(f: &Wall) -> Vec<(&'static str, String)> {
    let q = f.quantify();
    let p = &f.profile;
    let mut out = vec![
        ("Length", length(f.length())),
        ("Height", length(f.heights[0])),
        ("Thickness", length(f.depths[0])),
        ("NetSideArea", area(q.net[0])),
        ("NetSideAreaInside", area(q.net[1])),
        ("GrossVolume", volume(q.gross_volume)),
        ("NetVolume", volume(q.volume)),
    ];
    if p.bow != 0. {
        out.push(("CurveRise", length(p.bow)));
        out.extend(f.axis.radius().map(|r| ("CurveRadius", length(r))));
    }
    if p.lean != 0. {
        out.push(("LeanPerMetre", format!("IFCREAL({})", real(p.lean))));
    }
    if p.end_depth.is_some() {
        out.push(("EndThickness", length(f.depths[1])));
    }
    if let Some(h) = p.end_height {
        out.push(("EndHeight", length(h)));
    }
    if let Some(h) = &p.head {
        out.push(("Roof", identifier(&h.roof)));
    }
    out
}

/// BIM-48 · Volumen je Schicht aus dem Wandmodell. Mengenauszug und Kosten
/// lesen dieselben Werte. Angegeben in Projekten mit Wandformen, denn dort folgt
/// das Volumen nicht mehr aus Schichtdicke und Wandfläche.
pub(super) fn schichtmengen(doc: &Doc, book: &Book, w: &Item, holes: &[&Item]) -> Vec<(&'static str, String)> {
    use crate::schichten::Lage;
    if book.volumes.forms.is_empty() {
        return Vec::new();
    }
    let Some(wand) = crate::schichten::einzelwand(doc, book, w, holes) else { return Vec::new() };
    let masse = wand.masse();
    let summe = |lagen: &[Lage]| -> f64 {
        wand.teile.iter().zip(&masse).filter(|(t, _)| lagen.contains(&t.lage)).map(|(_, m)| m.0).sum()
    };
    [
        ("ExteriorFinishVolume", summe(&[Lage::Aussen])),
        ("InsulationVolume", summe(&[Lage::Daemmung])),
        ("CoreVolume", summe(&[Lage::Kern, Lage::Massiv])),
        ("InteriorFinishVolume", summe(&[Lage::Innen])),
        ("LintelVolume", summe(&[Lage::Sturz])),
    ]
    .into_iter()
    .filter(|(_, v)| *v > 0.)
    .map(|(name, v)| (name, volume(v)))
    .collect()
}
/// BIM-48 · Geschlossener Raumkörper zwischen Umrissen mit gleich vielen Punkten.
pub(super) fn raumkoerper(umrisse: &[(f64, Vec<Pt>)]) -> Vec<Face> {
    let mut out = Vec::new();
    let mut add = |points: [Point; 3]| out.push(Face { points, color: [0; 3] });
    let deckel = |(z, r): &(f64, Vec<Pt>)| -> Vec<[Point; 3]> {
        let form = vec![vec![r.iter().map(|p| [p.x, p.y]).collect()]];
        crate::ausbau::geometrie::dreiecke(&form).into_iter().map(|t| t.map(|p| (p, *z))).collect()
    };
    if let (Some(unten), Some(oben)) = (umrisse.first(), umrisse.last()) {
        deckel(unten).into_iter().for_each(|[a, b, c]| add([a, c, b]));
        deckel(oben).into_iter().for_each(&mut add);
    }
    for w in umrisse.windows(2) {
        let n = w[0].1.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let [a, b] = [i, j].map(|k| (w[0].1[k], w[0].0));
            let [d, c] = [i, j].map(|k| (w[1].1[k], w[1].0));
            add([a, b, c]);
            add([a, c, d]);
        }
    }
    out
}

impl File {
    /// Wandkörper ohne Aussparungen im Bezugssystem der Wand.
    pub(super) fn wandkoerper(&mut self, f: &Wall, w: &Item, u: Pt) -> Option<Id> {
        let netz = f.gross_mesh(TOL).ok()?;
        let bezug = Bezug { a: w.a, u, o: [0.; 3] };
        let flaechen = bezug.flaechen(netz.faces.iter().map(|t| t.points));
        let koerper = self.faceset(&flaechen, PLASTER);
        Some(self.tessellation(&[koerper]))
    }
    /// Körper der Öffnung ab ihrer Mitte und Unterkante.
    pub(super) fn aussparung(&mut self, f: &Wall, w: &Item, u: Pt, o: &Item, mitte: f64) -> Option<Id> {
        let h = f.holes.iter().find(|h| h.id == o.id)?;
        let bezug = Bezug { a: w.a, u, o: [mitte, 0., o.sill] };
        let flaechen = bezug.flaechen(f.oeffnungskoerper(h, UEBERSTAND, TOL));
        let koerper = self.faceset(&flaechen, 0);
        Some(self.tessellation(&[koerper]))
    }
    /// Ein Einbauteil: Quader an der geraden Wand, sonst auf der Wandform.
    pub(super) fn stein(&mut self, e: Option<&Einbau>, von: [f64; 3], mass: [f64; 3], farbe: u32) -> Id {
        let Some(e) = e else { return self.brick(von, mass, farbe) };
        let flaechen = e.bezug.flaechen(e.quader(von, mass).dreiecke());
        self.faceset(&flaechen, farbe)
    }
}
#[cfg(test)]
mod tests;
