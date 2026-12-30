//! Lokale Geländevarianten und austauschbare OBJ-Referenz. Keine Datei
//! wird beim Öffnen eines gespeicherten CAD-Projekts nachgeladen.
use crate::{
    app::Plan,
    baukoerper::{Body, Face, Kind as Form},
    detail::Book,
    gebaeude::House,
    kern::{Doc, Item, Kind, Pt},
    platte,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
pub(crate) mod aufnahmen; // LAND-01
mod dialog;
mod einlesen;
#[cfg(test)]
pub(crate) use einlesen::probe as einlesen_probe; // LAND-12
pub(crate) mod erdarbeit;
mod freiform;
pub(crate) mod hauslagen; // LAND-04
pub(crate) mod hoehenfeld; // LAND-13
mod terrain;
#[cfg(test)]
mod tests;
pub use dialog::Editor;
use freiform::Free;
use terrain::Terrain;
type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn normal(a: V, b: V, c: V) -> V {
    let (u, v) = (sub(b, a), sub(c, a));
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Variant {
    name: String,
    p: Pt,
    width: f64,
    depth: f64,
    count: usize,
    height: f64,
    base: f64,
}
impl Variant {
    fn ring(&self) -> [Pt; 4] {
        let a = self.p;
        let c = a + Pt::new(self.width, self.depth);
        [a, Pt::new(c.x, a.y), c, Pt::new(a.x, c.y)]
    }
    fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.chars().count() > 40
            || self.name.chars().any(char::is_control)
            || !(1..=crate::gebaeude::MAX_LEVELS).contains(&self.count)
            || !(1.0..=2000.).contains(&self.width)
            || !(1.0..=2000.).contains(&self.depth)
            || !(1.0..=20.).contains(&self.height)
            || !(-10000.0..=10000.).contains(&self.base)
            || !(-1e5..=1e5).contains(&self.p.x)
            || !(-1e5..=1e5).contains(&self.p.y)
        {
            return Err(format!(
                "Für jede Variante sind ein Name, die Lage und 1 bis {} Geschosse erforderlich.",
                crate::gebaeude::MAX_LEVELS
            ));
        }
        Ok(())
    }
    fn footprint(&self) -> f64 {
        self.width * self.depth
    }
    fn area(&self) -> f64 {
        self.footprint() * self.count as f64
    }
    fn build(&self) -> Result<(Doc, House), String> {
        self.check()?;
        let ring = self.ring();
        let mut d = Doc::default();
        for (i, &p) in ring.iter().enumerate() {
            d.items.push(Item {
                id: i as u32 + 1,
                kind: Kind::Wall,
                a: p,
                b: ring[(i + 1) % 4],
                height: self.height - 0.33,
                thick: 0.24,
                ..Item::default()
            });
        }
        let mut h = House::new(&d)?;
        for _ in 1..self.count {
            h.add(&d, true)?;
        }
        h.check(&d)?;
        Ok((d, h))
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    land: Option<Terrain>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    work: Option<Box<erdarbeit::Work>>,
    variants: Vec<Variant>,
    selected: usize,
    datum: f64,
    generated: Option<Variant>,
    free: Option<Free>,
    show_land: bool,
    show_free: bool,
    /// ENT-02 · Kataster, Kontext und Lage. Getrennt von der Geländeaufnahme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) grundstueck: Option<Box<crate::grundstueck::Grundstueck>>,
    /// LAND-12 · Eigene Schnitte, Absteckpunkte und festgehaltene Planstände.
    #[serde(default, skip_serializing_if = "crate::grundstueck::lageplan::Lageplan::ist_leer")]
    pub(crate) lageplan: crate::grundstueck::lageplan::Lageplan,
    /// LAND-01 · Vermessungsaufnahmen mit Quelle und Zuordnung.
    #[serde(default, skip_serializing_if = "aufnahmen::Aufnahmen::ist_leer")]
    pub(crate) aufnahmen: aufnahmen::Aufnahmen,
}
pub(crate) fn contains_path(ring:&[Pt],path:&[Pt])->bool{
    terrain::enclosed(path,ring)
}
impl Site {
    /// KOS-02 · Gespeicherte Erdmassen: Abtrag, Auftrag, nur teilweise überdeckt.
    pub(crate) fn erdmassen(&self) -> Option<(f64, f64, bool)> {
        self.work.as_ref().map(|w| w.massen())
    }
    pub(crate) fn covers_roof(&self, ring: &[Pt]) -> bool {
        self.land.as_ref().is_none_or(|t| contains_path(&t.plot(), ring))
    }
    pub(crate) fn from_outline(ring:&[Pt],name:&str)->Result<Self,String>{
        let land=Terrain{points:ring.iter().enumerate().map(|(i,&p)|terrain::Node{code:format!("G{}",i+1),p,z:0.}).collect(),limits:(0..ring.len()).collect(),breaks:vec![],source:name.into(),holes:vec![]};
        land.triangulate()?;
        let site=Self{land:Some(land),show_land:true,..Self::default()};
        site.validate()?;
        Ok(site)
    }
    pub fn is_empty(&self) -> bool {
        // Die absolute Höhe von ±0,00 gehört auch ohne Gelände zum Projekt.
        self.datum == 0.
            && self.land.is_none()
            && self.work.is_none()
            && self.variants.is_empty()
            && self.free.is_none()
            && self.generated.is_none()
            && self.grundstueck.is_none()
            && self.lageplan.ist_leer()
            && self.aufnahmen.ist_leer()
    }
    pub fn validate(&self) -> Result<(), String> {
        if !(-10000.0..=10000.).contains(&self.datum)
            || self.variants.len() > 12
            || self.selected >= self.variants.len().max(1)
        {
            return Err("Bezugshöhe und Variantenauswahl prüfen.".into());
        }
        if let Some(t) = &self.land {
            t.triangulate()?;
        }
        self.check_work()?;
        if let Some(r) = &self.free {
            r.validate()?;
        }
        if let Some(v) = &self.generated {
            v.check()?;
        }
        if let Some(g) = &self.grundstueck {
            g.validate()?;
        }
        self.lageplan.validate()?; // LAND-12
        self.aufnahmen.validate()?; // LAND-01
        let mut seen = HashSet::new();
        for v in &self.variants {
            v.check()?;
            if !seen.insert(v.name.trim().to_lowercase()) {
                return Err("Varianten eindeutig benennen.".into());
            }
        }
        Ok(())
    }
    fn sample() -> Self {
        let mut csv = String::new();
        for (j, y) in [-4., 3., 11., 16.].iter().enumerate() {
            for (i, x) in [-6., 0., 8., 18.].iter().enumerate() {
                let z = -0.04 * x - 0.045 * y + if j == 1 { 0.33 } else { 0. };
                csv.push_str(&format!("P;P{:02};{x};{y};{z:.3}\n", j * 4 + i + 1));
            }
        }
        csv.push_str("B;P05;P08\nB;P03;P07\nB;P07;P15\nG;P01;P04;P16;P13\n");
        let land = Terrain::parse(&csv, "Hofwiese.csv".into()).expect("synthetische Punkte");
        let variants = [
            ("A · Hofhaus", 0., 0., 12., 8., 2, 3.15),
            ("B · Kompakt", 1.5, 0.5, 9., 7., 3, 3.10),
            ("C · Pavillon", -1., -1., 14., 11., 1, 3.40),
        ]
        .into_iter()
        .map(|(name, x, y, width, depth, count, height)| Variant {
            name: name.into(),
            p: Pt::new(x, y),
            width,
            depth,
            count,
            height,
            base: 0.,
        })
        .collect();
        Self {
            land: Some(land),
            variants,
            free: Some(Free::sample()),
            show_land: true,
            ..Self::default()
        }
    }
    fn materialize(&mut self, d: &Doc, b: &mut Book) -> Result<Doc, String> {
        self.validate()?;
        let v = self
            .variants
            .get(self.selected)
            .ok_or("Bitte eine Variante wählen.")?
            .clone();
        let land = self
            .land
            .as_ref()
            .ok_or("Zuerst ein Grundstück einlesen.")?;
        if !terrain::enclosed(&v.ring(), &land.plot()) {
            return Err("Der Baukörper liegt außerhalb der Grundstücksgrenze.".into());
        }
        let result = if d.items.is_empty() && b.house.is_none() && b.volumes.is_empty() {
            let (doc, h) = v.build()?;
            b.house = Some(h);
            self.datum = v.base;
            doc
        } else {
            // Ein Bestand wird nie mit einer Variante überschrieben. Ein neuer
            // Flügel entsteht mit eigener Folge freier Geschossplatten.
            let ring = v.ring();
            let overlaps = |poly: &[Pt]| crate::mengen::room_cut(poly, (ring[0], ring[2])) > 1e-6;
            if b.house
                .as_ref()
                .is_some_and(|h| h.levels.iter().any(|f| overlaps(&f.plate.outline)))
                || b.volumes.bodies.iter().any(|body| overlaps(&body.ring))
                || b.house.is_none()
                    && d.items
                        .iter()
                        .filter(|w| w.kind == Kind::Wall)
                        .any(|w| !platte::strecken(&ring, w.a, w.b).is_empty())
            {
                return Err("Der neue Flügel überlagert den Bestand. Standort ändern oder nur die Studie speichern.".into());
            }
            for i in 0..v.count {
                let mut body = Body::new(Form::Slab, ring.to_vec(), b);
                body.label = format!("{} · {}", v.name, b.level_name(i));
                body.level = None;
                body.z = v.base - self.datum + i as f64 * v.height;
                body.depth = 0.22;
                b.volumes.bodies.push(body);
            }
            b.volumes.validate()?;
            b.volumes.validate_levels(b)?;
            d.clone()
        };
        self.generated = Some(v);
        Ok(result)
    }
    pub(crate) fn stock_heights(&self, points: &[Pt]) -> Result<Vec<f64>,String> {
        let surface = self.land.as_ref().ok_or("Bestandsgelände fehlt.")?;
        let tin = surface.triangulate()?;
        points.iter().map(|&p| surface.height(&tin,p).map(|h|h-self.datum)
            .ok_or_else(||"Gründung außerhalb der Geländeaufnahme.".to_owned())).collect()
    }
    /// CAD-12 · Freiformreferenz in Projektlage: Quelle, Punkte und Dreiecke.
    /// Umlaufsinn wie bei den Profilkörpern, auch bei gespiegelter Quelle.
    #[allow(clippy::type_complexity)]
    pub(crate) fn freiform(&self) -> Option<(String, Vec<[f64; 3]>, Vec<[usize; 3]>)> {
        let f = self.free.as_ref()?;
        let [a, b, c] = [0, 1, 2].map(|i| {
            let m = f.meta.matrix[i];
            [m[0], m[1], m[2]]
        });
        let gespiegelt = dot(a, normal([0.; 3], b, c)) < 0.;
        Some((
            f.meta.source.clone(),
            (0..f.nodes.len()).map(|i| f.world(i)).collect(),
            f.triangles
                .iter()
                .map(|&[a, b, c]| if gespiegelt { [a, c, b] } else { [a, b, c] })
                .collect(),
        ))
    }
    pub(crate) fn mesh(&self) -> Vec<Face> {
        let mut out = Vec::new();
        if self.show_land {
            if let Some(t) = self.visible_surface() {
                if let Ok(tin) = t.triangulate() {
                    out.extend(self.wall_faces(&t, &tin));
                    let belaege = self.belaege(&t, &tin);
                    out.extend(self.garten_faces(&t, &tin)); // LAND-09
                    let garten = self.garten_flaechen(&t, &tin);
                    for tri in tin {
                        let p = t.xyz(tri);
                        let n = normal(p[0], p[1], p[2]);
                        let g = (8. * (n[0] - n[1]) / norm(n).max(1e-9)) as i16;
                        let sonst = belaege.farbe(p)
                            .unwrap_or([(177 + g) as u8, (196 + g) as u8, (159 + g) as u8]);
                        for (p, farbe) in garten.teilen(p) {
                            out.push(Face {
                                points: p.map(|a| (Pt::new(a[0], a[1]), a[2] - self.datum)),
                                color: farbe.unwrap_or(sonst),
                            });
                        }
                    }
                }
            }
        }
        if self.show_free {
            if let Some(f) = &self.free {
                for tri in &f.triangles {
                    let points = tri.map(|i| {
                        let a = f.world(i);
                        (Pt::new(a[0], a[1]), a[2])
                    });
                    out.push(Face {
                        points,
                        color: [88, 145, 165],
                    });
                }
            }
        }
        out
    }
}
impl Plan {
    pub fn sample_freeform(&mut self) {
        self.sample_site();
        self.open_site();
        self.site.free = true;
    }
    pub fn sample_site(&mut self) {
        if self.book.site.is_empty() {
            self.book.site = Site::sample();
        }
    }
}
