//! Möblierung gehört zum Geschoss. Grundriss, 3D und IFC teilen sich die Geometrie.
use crate::{
    app::Plan,
    baukoerper::Face,
    detail::Book,
    kern::{Doc, Kind, Pt},
};
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke};
use serde::{Deserialize, Serialize};
mod dialog;
mod assets;
pub(crate) use assets::auftrag as schrank;
mod katalog;
mod planung;
mod sanitaer; // SAN-01
mod lage; // BIM-35
#[cfg(test)]
pub(crate) use sanitaer::probe_waschtisch;
pub(crate) use lage::probe_einbauten; // HEI-03
#[cfg(test)]
pub(crate) use lage::{probe_kueche, probe_unsymmetrisch};
pub(crate) use sanitaer::{objekte as sanitaerobjekte, Sanitaerobjekt};
pub(crate) use sanitaer::stueck as sanitaerstueck; // PLN-16
#[cfg(test)]
pub(crate) use planung::wohnhaus::audit_house;
mod werkstatt;
pub(crate) use werkstatt::kueche;
#[cfg(test)]
mod tests;
use katalog::{Family, Finish};
pub(crate) use planung::nachfuehren::{follow, Reflow};
pub(crate) fn matches_wall(e: &crate::library::Entry, query: &str) -> bool {
    let catalogue = format!(
        "{} {} {} {}",
        e.wall.name,
        e.wall.id,
        e.wall.source,
        e.materials
            .iter()
            .map(|m| format!("{} {}", m.name, m.role))
            .collect::<Vec<_>>()
            .join(" ")
    )
    .to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|term| catalogue.contains(term))
}
pub(crate) use dialog::Editor;
pub(crate) use planung::varianten::Job as LayoutJob;

#[derive(Clone, Copy, Default)]
pub(crate) struct LayoutRequest {
    it: bool,
    compact: bool,
}
pub(crate) fn optimise_command(line: &str) -> Option<LayoutRequest> {
    let text = line.trim().trim_end_matches(['.', '!']).to_lowercase();
    match text.strip_prefix("bitte ").unwrap_or(&text) {
        "optimiere die laufwege"
        | "optimiere die laufwege der möbel"
        | "optimiere die möblierung"
        | "laufwege optimieren" => Some(LayoutRequest::default()),
        "ottimizza i percorsi" | "ottimizza la disposizione dei mobili" => Some(LayoutRequest {
            it: true,
            compact: false,
        }),
        "optimiere die laufwege mit kompakten möbeln" => Some(LayoutRequest {
            it: false,
            compact: true,
        }),
        "ottimizza i percorsi con mobili compatti" => Some(LayoutRequest {
            it: true,
            compact: true,
        }),
        _ => None,
    }
}

pub(crate) fn house_command(line:&str)->Option<bool>{
    let text=line.trim().trim_end_matches(['.','!']).to_lowercase();
    match text.strip_prefix("bitte ").unwrap_or(&text){
        "richte das ganze haus ein"|"richte alle geschosse ein"|"alle geschosse möblieren"|"haus einrichten"=>Some(false),
        "arreda tutta la casa"|"arreda tutti i piani"=>Some(true),
        _=>None
    }
}
pub(crate) fn command(line: &str) -> Option<bool> {
    let text = line.trim().trim_end_matches(['.', '!']).to_lowercase();
    match text.strip_prefix("bitte ").unwrap_or(&text) {
        "richte das geschoss ein"
        | "geschoss möblieren"
        | "richte den grundriss ein"
        | "grundriss möblieren"
        | "wohnung möblieren"
        | "richte die wohnung ein" => Some(false),
        "arreda il piano" | "arreda l'appartamento" | "arreda la pianta" => Some(true),
        _ => None,
    }
}
impl Plan {
    pub(crate) fn undo_layout(&mut self, it: bool) -> Result<String, String> {
        if self.furnishing.moves.is_empty() {
            return Err(if it {
                "Nessuna ottimizzazione da annullare."
            } else {
                "Keine Wegeoptimierung zum Zurücknehmen."
            }
            .into());
        }
        let mut items = self.book.volumes.furniture.clone();
        for (before, after) in &self.furnishing.moves {
            let Some(item) = items.iter_mut().find(|v| v.id == after.id) else {
                return Err("Möbel nicht mehr vorhanden.".into());
            };
            if item != after {
                return Err(if it {
                    "Arredi modificati nel frattempo."
                } else {
                    "Ein betroffenes Möbel wurde inzwischen verändert."
                }
                .into());
            }
            *item = before.clone();
        }
        let mut book = self.book.clone();
        let mut doc = self.doc.clone();
        let target = &self.furnishing.moves[0].0;
        if let Some(ix) = target.ix(&book) {
            if let Some(h) = &mut book.house {
                h.switch(&mut doc, ix);
            }
        } else {
            return Err("Ursprüngliches Geschoss fehlt.".into());
        }
        let spaces = planung::spaces(&doc, &book);
        for (f, _) in &self.furnishing.moves {
            if !spaces.iter().any(|r| {
                (r.info.offset - f.offset).abs() < 0.001 && r.fits(f, &doc, &book, &items, false)
            }) {
                return Err(if it {
                    "Posizione originale non più disponibile."
                } else {
                    "Ursprünglicher Stellplatz nicht mehr frei."
                }
                .into());
            }
        }
        self.set_pieces(items)?;
        self.furnishing.moves.clear();
        Ok(if it {
            "Ottimizzazione annullata."
        } else {
            "Wegeoptimierung zurückgenommen."
        }
        .into())
    }
    pub(crate) fn furniture_command(&mut self, text: &str) -> bool {
        if let Some(schrank::Task::Done(answer))=self.cabinet_task(text,false){
            match answer{Ok(s)=>self.note(s,false),Err(e)=>self.note(e,true)}
        }else if let Some(answer)=self.kitchen_local(text){
            match answer{Ok(s)=>self.note(s,false),Err(e)=>self.note(e,true)}
        } else if let Some(it) = undo_command(text) {
            match self.undo_layout(it) {
                Ok(s) => self.note(s, false),
                Err(e) => self.note(e, true),
            }
        } else if matches!(text.trim().to_lowercase().as_str(),"tischlerei"|"küchenplanung"|"küche planen"|"falegnameria"|"progetta la cucina"){
            self.open_joinery()
        } else if let Some(it) = command(text) {
            match self.furnish_floor(it) {
                Ok(s) => self.note(s, false),
                Err(e) => self.note(e, true),
            }
        } else if matches!(
            text.trim().to_lowercase().as_str(),
            "möbel" | "möblierung" | "arredi" | "möbel und materialien"
        ) {
            self.open_furniture();
        } else {
            return false;
        }
        true
    }
    pub(crate) fn furniture_case(&mut self) -> Result<(), String> {
        self.replace(Doc::default(), "Einrichtung");
        let (doc, mut book) = crate::entwurf::design_case(self)?;
        book.types.sample_stack();
        crate::typen::stoffe::sample(&doc, &mut book)?;
        self.load_project(doc, book, "Wohnhaus am Hang · Einrichtung");
        self.perspective = false;
        self.workspace.inspector = None;
        self.tool(crate::app::Tool::Select);
        self.open_furniture();
        Ok(())
    }
}
pub(crate) fn undo_command(text: &str) -> Option<bool> {
    match text
        .trim()
        .trim_end_matches(['.', '!'])
        .to_lowercase()
        .as_str()
    {
        "wegeoptimierung zurücknehmen"
        | "laufwege zurücksetzen"
        | "mach die wegeoptimierung rückgängig" => Some(false),
        "annulla l’ottimizzazione dei percorsi" | "annulla l'ottimizzazione dei percorsi" => {
            Some(true)
        }
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Piece {
    #[serde(default,skip_serializing_if="Option::is_none")]
    asset:Option<Box<assets::Asset>>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    shop:Option<Box<werkstatt::Design>>,
    pub id: String,
    pub level: String,
    family: Family,
    finish: Finish,
    centre: Pt,
    angle: f64,
    pub size: [f64; 3],
    pub automatic: bool,
    pub offset: f64,
    /// BIM-35 · Seitenverkehrt. Nur für Küchenzeilen ohne eigene Konstruktion,
    /// alle anderen Möbel spiegeln ihre Konstruktion selbst.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    gespiegelt: bool,
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn normal(a: Pt) -> Pt {
    Pt::new(-a.y, a.x)
}
type Variant = (Family,[f64;3],Finish,usize,Option<Box<werkstatt::Design>>,Option<Box<assets::Asset>>);
fn variants(items: &[Piece]) -> Vec<Variant> {
    let mut keys = std::collections::HashMap::new();
    let mut result: Vec<Variant> = Vec::new();
    for f in items {
        let key = (f.name(), f.size.map(f64::to_bits), f.material(), &f.shop,&f.asset);
        let ix = *keys.entry(key).or_insert_with(|| {
            result.push((f.family, f.size, f.finish, 0,f.shop.clone(),f.asset.clone()));
            result.len() - 1
        });
        result[ix].3 += 1;
    }
    result
}
impl Piece {
    fn new(family: Family, level: String) -> Self {
        let (_, size, finish) = family.data();
        Self {
            asset:None,
            shop:None,
            id: crate::baukoerper::uid(),
            level,
            family,
            finish,
            centre: Pt::default(),
            angle: 0.,
            size,
            automatic: false,
            offset: 0.,
            gespiegelt: false,
        }
    }
    pub fn name(&self) -> &str {
        if let Some(name)=self.asset.as_ref().and_then(|a|a.title()){return name}
        self.shop.as_ref().map_or(self.family.data().0,|s|s.title())
    }
    pub fn material(&self) -> &'static str {
        if self.shop.is_some(){return "Je Einzelteil"}
        self.finish.data().0
    }
    pub fn rgb(&self) -> u32 {
        let [r, g, b] = self.finish.data().1;
        u32::from_be_bytes([0, r, g, b])
    }
    pub fn ix(&self, b: &Book) -> Option<usize> {
        (0..b.house.as_ref().map_or(1, |h| h.levels.len()))
            .find(|i| b.identity.part("storey", i) == self.level)
    }
    /// PLN-08: Umriss im Grundriss.
    pub(crate) fn umriss(&self) -> [Pt; 4] {
        self.ring()
    }
    fn axis(&self) -> Pt {
        Pt::new(self.angle.cos(), self.angle.sin())
    }
    fn ring(&self) -> [Pt; 4] {
        self.rect([0., 0., 1., 1.])
    }
    pub(crate) fn near_section(&self, a: Pt, b: Pt) -> bool {
        let u = (b-a) * (1. / a.dist(b));
        let at = dot(self.centre-a,u).clamp(0.,a.dist(b));
        // Umkreis zuzüglich Reserve für überstehende Griffe und Fronten.
        self.centre.dist(a+u*at) <= self.size[0].hypot(self.size[1])*0.5 + 0.3
    }
    fn rect(&self, [x, y, u, v]: [f64; 4]) -> [Pt; 4] {
        let a = self.axis();
        [(x, y), (u, y), (u, v), (x, v)].map(|(s, t)| {
            self.centre + a * ((s - 0.5) * self.size[0]) + normal(a) * ((t - 0.5) * self.size[1])
        })
    }
    fn hit(&self, p: Pt) -> bool {
        let a = self.axis();
        dot(a, p - self.centre).abs() <= self.size[0] / 2.
            && dot(normal(a), p - self.centre).abs() <= self.size[1] / 2.
    }
    pub fn outlines(&self) -> Vec<[Pt; 4]> {
        let mut rings = Vec::new();
        self.parts(|r, _, _, _| {
            let ring = self.rect(r);
            if !rings.contains(&ring) {
                rings.push(ring);
            }
        });
        rings
    }
    pub fn mesh(&self, z: f64) -> Vec<Face> {
        if self.asset.is_some(){return self.asset_mesh(z,None)}
        let mut faces = Vec::new();
        self.parts(|r, low, high, color| {
            let p = self.rect(r);
            let f = |i: usize| {
                (
                    p[i % 4],
                    z + self.offset + self.size[2] * if i < 4 { low } else { high },
                )
            };
            for [a, b, c, d] in [
                [3, 2, 1, 0],
                [4, 5, 6, 7],
                [0, 1, 5, 4],
                [1, 2, 6, 5],
                [2, 3, 7, 6],
                [3, 0, 4, 7],
            ] {
                for tri in [[a, b, c], [a, c, d]] {
                    faces.push(Face {
                        points: tri.map(f),
                        color,
                    })
                }
            }
        });
        faces
    }
    fn paint(&self, p: &Painter, pos: impl Fn(Pt) -> Pos2, outline: Option<Color32>) {
        if self.asset.is_some() {
            self.paint_asset(p, &pos)
        } else {
            self.parts(|r, _, _, [a, b, c]| {
                p.add(Shape::convex_polygon(
                    self.rect(r).map(&pos).to_vec(),
                    Color32::from_rgb(a, b, c),
                    Stroke::new(0.75_f32, Color32::from_rgb(90, 99, 106)),
                ));
            });
        }
        if let Some(col) = outline {
            p.add(Shape::closed_line(
                self.ring().map(pos).to_vec(),
                Stroke::new(2_f32, col),
            ));
        }
    }
}

pub(crate) fn draw(p: &Painter, b: &Book, ix: usize, pos: impl Fn(Pt) -> Pos2) {
    if b.volumes.furniture.is_empty() {
        return;
    }
    let level = b.identity.part("storey", ix);
    for f in b.volumes.furniture.iter().filter(|f| f.level == level) {
        if p.clip_rect()
            .intersects(eframe::egui::Rect::from_points(&f.ring().map(&pos)))
        {
            f.paint(p, &pos, None)
        }
    }
}

pub(crate) fn validate(items: &[Piece], b: Option<&Book>) -> Result<(), String> {
    let mut ids = std::collections::HashSet::new();
    if items.len() > 10000 {
        return Err("Höchstens 10.000 Möbel pro Projekt.".into());
    }
    for f in items {
        if let Some(asset)=&f.asset{asset.validate(f)?}
        if let Some(design)=&f.shop{design.validate(f)?}
        if f.id.is_empty()
            || f.id.len() > 96
            || !f.id.bytes().all(|v| v.is_ascii_alphanumeric() || v == b'-')
            || !ids.insert(&f.id)
            || f.level.is_empty()
            || f.level.len() > 128
            || b.is_some_and(|b| f.ix(b).is_none())
            || !f.size.iter().all(|v| (0.1..=12.).contains(v))
            || !(-10.0..=10.).contains(&f.offset)
            || ![f.centre.x, f.centre.y, f.angle]
                .iter()
                .all(|x| x.abs() <= 1e6)
        {
            return Err(format!(
                "{} · Kennung, Geschoss oder Maße prüfen.",
                f.name()
            ));
        }
    }
    Ok(())
}

// BAA-01: Stellfläche und Zuordnung für Bewegungsflächen.
impl Piece {
    /// Grundriss des Stücks. Die Kante vom dritten zum vierten Punkt ist die Vorderseite.
    pub(crate) fn stellflaeche(&self) -> [Pt; 4] {
        self.ring()
    }
    pub(crate) fn sanitaer(&self) -> bool {
        matches!(self.family, Family::Basin | Family::Toilet | Family::Shower)
    }
}
