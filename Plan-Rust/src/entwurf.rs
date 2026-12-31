//! ENT-01. Alle Wege liefern einen einzelnen, prüfbaren, lokalen Geschossentwurf.
use crate::{
    app::Plan,
    baukoerper::{Body, Kind as Shape},
    detail::Book,
    kern::{self, Doc, Item, Kind, Pt},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
type R<T> = Result<T, String>;
type XY = [f64; 2];
fn point(p: XY) -> Pt {
    Pt::new(p[0], p[1])
}
mod dialog;
mod fassade;
mod quelle;
mod linien;
mod kontrollmass;
mod skizze;
pub(crate) use skizze::{Vorlage, overlay, toggle};
mod raumauftrag;
mod varianten;
pub(crate) use dialog::{Skizzenstart, Studio};

/// Eigenständiger, synthetischer Startfall. Derselbe Varianten- und
/// Geschossaufbau wie im Entwurfsstudio, ohne Server oder Projektdatei.
pub(crate) fn design_case(p: &Plan) -> R<(Doc, Book)> {
    let plot = quelle::Plot::measured(
        include_str!("../Test/LAND-01/Bestand.csv"),
        include_str!("../Test/ENT-01/H1-Kontrollen.csv"),
        "H1".into(),
    )?;
    let brief = varianten::Brief::parse(varianten::EXAMPLE)?;
    let floor = varianten::generate(&brief, 12., 9.)?.remove(0).floor;
    let mut built = floor.build(p, Some(&plot), [0., 0.])?;
    varianten::check(&mut built, &floor, &brief)?;
    crate::ebenen::aufbau::prepare(&built.doc, &built.book, Default::default())
}
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Floor {
    hull: Vec<XY>,
    walls: Vec<[XY; 2]>,
    // Wandnummer ab 1, Abstand der Mitte vom Anfang in m, Breite in m
    doors: Vec<(usize, f64, f64)>,
    windows: Vec<(usize, f64, f64)>,
    // Brüstung und Höhe je Fenster. Ältere Vorschläge nutzen die CAD-Standardwerte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    window_z: Vec<XY>,
    rooms: Vec<(XY, String)>,
    height: f64,
    #[serde(default = "default_widths")]
    wall_widths_m: XY,
    #[serde(skip)]
    rebase: XY,
    #[serde(skip)]
    center_delta: XY,
    note: String,
}
fn default_widths() -> XY {
    [0.30, 0.12]
}
impl Floor {
    fn rectangular(w: f64, d: f64) -> Self {
        Self {
            hull: vec![[0., 0.], [w, 0.], [w, d], [0., d]],
            walls: vec![],
            doors: vec![],
            windows: vec![],
            window_z: vec![],
            rooms: vec![],
            height: 2.8,
            wall_widths_m: default_widths(),
            rebase: [0.; 2],
            center_delta: [0.; 2],
            note: "Rechteckige Hülle · Maße am Plan prüfen".into(),
        }
    }
    fn edges(&self) -> impl Iterator<Item = [XY; 2]> + '_ {
        self.hull
            .iter()
            .zip(self.hull.iter().cycle().skip(1))
            .map(|(&a, &b)| [a, b])
            .chain(self.walls.iter().copied())
    }
    fn validate(&self) -> R<()> {
        if self.wall_widths_m.iter().any(|v| !(0.06..=0.8).contains(v)) {
            return Err("Wandstärken zwischen 6 und 80 cm wählen.".into());
        }
        if !(3..=32).contains(&self.hull.len())
            || self.walls.len() > 64
            || self.doors.len() + self.windows.len() > 128
            || self.rooms.len() > 60
            || self.note.chars().count() > 360
            || self.note.chars().any(char::is_control)
            || !(2.5..=5.).contains(&self.height)
        {
            return Err(
                "Umriss, Bauteilanzahl, Geschosshöhe (2,50–5 m) oder Hinweise prüfen.".into(),
            );
        }
        let ring: Vec<_> = self.hull.iter().copied().map(point).collect();
        crate::platte::pruefe(&ring)?;
        let edges: Vec<_> = self.edges().collect();
        for (i, &[a, b]) in edges.iter().enumerate() {
            if a.into_iter().chain(b).any(|x| !(0.0..=120.).contains(&x))
                || point(a).dist(point(b)) < 0.25
            {
                return Err(format!(
                    "Wand {} ist zu kurz oder außerhalb des Entwurfs.",
                    i + 1
                ));
            }
            if i >= ring.len() {
                if !crate::gelaende::contains_path(&ring, &[point(a), point(b)]) {
                    return Err(format!("Wand {} verlässt die Hülle.", i + 1));
                }
                for &[m, n] in &edges[..i] {
                    let u = point(b) - point(a);
                    let at = |q: XY| {
                        let v = point(q) - point(a);
                        (
                            (u.x * v.y - u.y * v.x).abs() / point(a).dist(point(b)),
                            (u.x * v.x + u.y * v.y) / point(a).dist(point(b)),
                        )
                    };
                    let ((s, x), (t, y)) = (at(m), at(n));
                    if s < 0.001
                        && t < 0.001
                        && x.max(y).min(point(a).dist(point(b))) - x.min(y).max(0.) > 0.001
                    {
                        return Err("Überlagerte Wandachsen korrigieren.".into());
                    }
                }
            }
        }
        if !self.window_z.is_empty()
            && (self.windows.len() != self.window_z.len()
                || self.window_z.iter().any(|&[s, h]| {
                    !(0.0..=self.height).contains(&s)
                        || !(0.3..=self.height - s + 1e-8).contains(&h)
                }))
        {
            return Err("Für jedes Fenster Brüstung und Höhe innerhalb der Wand angeben.".into());
        }
        for &(host, distance, width) in self.doors.iter().chain(&self.windows) {
            if host == 0
                || host > edges.len()
                || !(0.3..=8.).contains(&width)
                || !distance.is_finite()
            {
                return Err("Öffnungsbreite oder Wandnummer ist ungültig.".into());
            }
        }
        Ok(())
    }
    fn extent(&self) -> XY {
        self.hull
            .iter()
            .fold([0., 0.], |[x, y], p| [x.max(p[0]), y.max(p[1])])
    }
    fn build(&self, p: &Plan, plot: Option<&quelle::Plot>, shift: XY) -> R<Proposal> {
        self.validate()?;
        let size = self.extent();
        let mut delta = point(shift) + point(self.rebase);
        let mut book = p.book.clone();
        if let Some(plot) = plot {
            let bounds = plot.size();
            delta = delta
                + plot.origin()
                + point(self.center_delta)
                + Pt::new((bounds[0] - size[0]) / 2., (bounds[1] - size[1]) / 2.);
            book.site = match &plot.survey {
                Some(s) => s.site()?,
                None => crate::gelaende::Site::from_outline(&plot.ring, &plot.source)?,
            };
        }
        let pt = |v: XY| point(v) + delta;
        let ring: Vec<_> = self.hull.iter().copied().map(pt).collect();
        let mut doc = Doc::default();
        for (i, [a, b]) in self.edges().enumerate() {
            doc.items.push(Item {
                id: i as u32 + 1,
                kind: Kind::Wall,
                a: pt(a),
                b: pt(b),
                height: self.height,
                thick: self.wall_widths_m[usize::from(i >= ring.len())],
                ..Default::default()
            });
        }
        if let Some(plot) = plot {
            if !crate::gelaende::contains_path(&plot.ring, &ring) {
                return Err(
                    "Gebäude überschreitet die Grundstücksgrenze. Lage oder Maße ändern.".into(),
                );
            }
            for w in &doc.items[..ring.len()] {
                if !quelle::clearance(&plot.ring, w.a, w.b, w.thick * 0.5) {
                    return Err("Außenwand zu nah an der Grenze. Gebäude verschieben.".into());
                }
            }
        }
        let count = doc.items.len();
        for (kind, cuts) in [(Kind::Door, &self.doors), (Kind::Window, &self.windows)] {
            for (n, &(host, at, width)) in cuts.iter().enumerate() {
                let w = &doc.items[host - 1];
                let axis = (w.b - w.a) * (1. / w.a.dist(w.b));
                let center = w.a + axis * at;
                let mut cut = kern::opening(&doc, host as u32, center, kind, width)?;
                if kind == Kind::Window {
                    if let Some(&[s, h]) = self.window_z.get(n) {
                        cut.sill = s;
                        cut.height = h;
                    }
                }
                for other in &doc.items[..count] {
                    if other.id == w.id {
                        continue;
                    }
                    if quelle::intersects_opening(cut.a, cut.b, other.a, other.b) {
                        return Err(format!("Eine Wand kreuzt die Öffnung auf Wand {host}."));
                    }
                }
                cut.id = doc.items.len() as u32 + 1;
                doc.items.push(cut);
            }
        }
        kern::validate(&doc)?;
        crate::identitaet::reconcile(&p.doc, &p.book, &doc, &mut book);
        let mut slab = Body::new(Shape::Slab, ring, &book);
        slab.label = "Bodenplatte · Entwurf".into();
        book.volumes.bodies.push(slab);
        let labels: Vec<_> = self
            .rooms
            .iter()
            .map(|(xy, name)| (pt(*xy), name.clone()))
            .collect();
        book.rooms = crate::raumdaten::RoomBook::from_labels(&doc, &book, &labels)?;
        book.sync(&doc);
        crate::modellkern::BuildingModel::new(&doc, &book)?;
        Ok(Proposal {
            doc,
            book,
            epoch: p.revision.epoch(),
            offset: delta,
        })
    }
}
struct Proposal {
    doc: Doc,
    book: Book,
    epoch: u64,
    offset: Pt,
}
impl Proposal {
    fn apply(self, p: &mut Plan) -> R<()> {
        if p.revision.epoch() != self.epoch
            || !p.doc.items.is_empty()
            || p.book.house.is_some()
            || !p.book.volumes.is_empty()
            || !p.book.site.is_empty()
            || !p.book.rooms.is_empty()
            || p.job.is_some()
            || p.proposal.is_some()
        {
            return Err(
                "Nur in ein leeres Blatt übernehmen. Bei Änderungen zuerst neu prüfen.".into(),
            );
        }
        p.commit_identified(self.doc, self.book, false)?;
        p.fit = true;
        p.perspective = !p.book.site.is_empty();
        p.select(None);
        p.note(
            "Entwurf übernommen · 3D öffnen oder mit Strg+Z zurücknehmen.",
            false,
        );
        Ok(())
    }
}

#[cfg(test)]
fn program(text: &str, w: f64, d: f64, flip: bool) -> R<Floor> {
    let mut brief = varianten::Brief::parse(text)?;
    if flip {
        brief.rooms.reverse()
    }
    varianten::generate(&brief, w, d)?
        .into_iter()
        .next()
        .map(|v| v.floor)
        .ok_or_else(|| "Keine Variante".into())
}
