//! Verknüpfte Konstruktionsstudien. Millimeter, Höhen bezogen auf Fertigfußboden.
use crate::{
    app::find,
    kern::{self, Doc, Item, Kind, Op},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub(crate) mod material;
#[cfg(test)]
mod innenwandtest;

#[derive(serde::Serialize,serde::Deserialize,Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Cut {
    #[default]
    Sill,
    Jamb,
    Head,
    Base,
    Slab,
}
pub const CUTS: [Cut; 5] = [Cut::Sill, Cut::Jamb, Cut::Head, Cut::Base, Cut::Slab];
impl Cut {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sill => "Fensterbank",
            Self::Jamb => "Laibung",
            Self::Head => "Sturz",
            Self::Base => "Sockel",
            Self::Slab => "Deckenrand",
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Sill => "01",
            Self::Jamb => "02",
            Self::Head => "03",
            Self::Base => "04",
            Self::Slab => "05",
        }
    }
    pub fn opening(self) -> bool {
        matches!(self, Self::Sill | Self::Jamb | Self::Head)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Entwurfsreserve für eine einzelne Tür. Höhe und seitliche Überdeckung in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lintel_mm: Option<[u16; 2]>,
    /// Türbezogene Abweichungen. Ein explizites None nimmt die Tür aus dem Wandstandard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lintels: Option<Box<std::collections::BTreeMap<u32, Option<[u16; 2]>>>>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(crate) catalogue: Option<Box<crate::library::Entry>>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(crate) interior: Option<Box<crate::typen::stoffe::Interior>>,
    pub concrete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) system: Option<material::System>,
    pub wood: bool,
    pub core: f32,
    pub insulation: f32,
    pub inside: f32,
    pub outside: f32,
    pub frame: f32,
    pub recess: f32,
    pub gap: f32,
    pub overlap: f32,
    pub projection: f32,
    pub slope: f32,
    pub glass: f32,
    pub slab: f32,
    pub screed: f32,
    pub impact: f32,
    pub finish: f32,
    pub perimeter: f32,
    pub ground: f32,
}
impl Default for Spec {
    fn default() -> Self {
        Self {
            lintel_mm: None,
            lintels: None,
            catalogue: None,
            interior: None,
            concrete: false,
            system: None,
            wood: false,
            core: 175.,
            insulation: 160.,
            inside: 15.,
            outside: 10.,
            frame: 82.,
            recess: 155.,
            gap: 12.,
            overlap: 28.,
            projection: 45.,
            slope: 5.,
            glass: 44.,
            slab: 220.,
            screed: 60.,
            impact: 35.,
            finish: 15.,
            perimeter: 140.,
            ground: 180.,
        }
    }
}
pub const FIELDS: [(&str, &str, f32, f32); 17] = [
    ("outside", "Außenputz", 5., 35.),
    ("insulation", "Dämmung", 40., 260.),
    ("core", "Tragschicht", 100., 320.),
    ("inside", "Innenputz", 5., 35.),
    ("frame", "Rahmentiefe", 60., 125.),
    ("recess", "Einrückung außen", 20., 600.),
    ("gap", "Montagefuge", 5., 30.),
    ("overlap", "Überdämmung", 0., 55.),
    ("glass", "Glaspaket", 20., 60.),
    ("projection", "Überstand", 20., 100.),
    ("slope", "Neigung", 1., 12.),
    ("finish", "Belag", 5., 35.),
    ("screed", "Estrich", 35., 100.),
    ("impact", "Trittschalldämmung", 10., 100.),
    ("slab", "Betonplatte", 120., 350.),
    ("perimeter", "Perimeterdämmung", 50., 250.),
    ("ground", "Gelände unter FFB", 50., 350.),
];
impl Spec {
    pub(crate) fn set_partition(&mut self, inside: bool) {
        if inside == self.partition() { return; }
        self.catalogue = None;
        self.interior = None;
        if inside {
            // Stahlbeton und Brettsperrholz bleiben auch innen, was sie sind.
            if !self.material().innenwand() {
                self.assign_material(material::System::Masonry);
            }
            self.wood = false;
            self.outside = self.inside;
            self.insulation = 0.;
            self.recess = 20.;
            self.overlap = 0.;
        } else {
            self.insulation = Self::default().insulation;
        }
    }
    pub fn core_name(&self) -> &'static str {
        self.material().name()
    }
    pub fn insulation_name(&self) -> &'static str {
        if self.wood {
            "Holzfaser"
        } else {
            "Mineralwolle"
        }
    }
    pub fn total(&self) -> f32 {
        self.inside + self.outside + self.core + self.insulation
    }
    pub fn floor(&self) -> f32 {
        self.slab + self.finish + self.impact + self.screed
    }
    // Außenkante des Rahmens bis zur Vorderkante. Die Detailzeichnung verwendet
    // dieselbe Horizontaldistanz und denselben Winkel.
    pub fn projection_drop(&self) -> f32 {
        (self.recess + self.projection) * self.slope.to_radians().tan()
    }
    pub fn measurement(&self, window: bool) -> String {
        if window {
            format!(
                "Fensterbank   ·   {:.0} mm waagerecht\nHöhenunterschied   {:.1} mm bei {}°",
                self.recess + self.projection,
                self.projection_drop(),
                self.slope
            )
            .replace('.', ",")
        } else {
            format!("Bodenaufbau   {:.0} mm   ·   Platte   {:.0} mm\nUnterkante der Platte   −{:.0} mm ab FFB",self.floor()-self.slab,self.slab,self.floor()).replace('.',",")
        }
    }
    pub fn get(&self, k: usize) -> f32 {
        *self.clone().value(k)
    }
    pub fn value(&mut self, k: usize) -> &mut f32 {
        match k {
            0 => &mut self.outside,
            1 => &mut self.insulation,
            2 => &mut self.core,
            3 => &mut self.inside,
            4 => &mut self.frame,
            5 => &mut self.recess,
            6 => &mut self.gap,
            7 => &mut self.overlap,
            8 => &mut self.glass,
            9 => &mut self.projection,
            10 => &mut self.slope,
            11 => &mut self.finish,
            12 => &mut self.screed,
            13 => &mut self.impact,
            14 => &mut self.slab,
            15 => &mut self.perimeter,
            16 => &mut self.ground,
            _ => unreachable!(),
        }
    }
    pub fn for_wall(thickness: f32) -> Self {
        let mut s = Self::default();
        let rest = (thickness - s.outside - s.inside).clamp(140., 580.);
        s.core = (rest - 40.).clamp(100., 175.).max(rest - 260.);
        s.insulation = rest - s.core;
        s.recess = (s.outside + s.insulation - 15.).clamp(20., s.total() - s.frame - 10.);
        s
    }
    pub fn window_from(&mut self, o: &Self) {
        for k in 4..=10 {
            *self.value(k) = o.get(k)
        }
    }
    pub fn changes(&self, to: &Self) -> Vec<String> {
        let mut out = vec![];
        if self.wood != to.wood {
            out.push(format!(
                "{} → {}",
                self.insulation_name(),
                to.insulation_name()
            ))
        }
        if self.interior != to.interior {
            out.push(format!("Innenwand · {} → {}", self.interior_label(), to.interior_label()));
        }
        if self.material() != to.material() {
            out.push(format!("{} → {}", self.core_name(), to.core_name()))
        }
        for (i, (_, label, _, _)) in FIELDS.iter().enumerate() {
            if self.get(i) != to.get(i) {
                out.push(format!(
                    "{label}   {} → {} {}",
                    self.get(i),
                    to.get(i),
                    if i == 10 { "°" } else { "mm" }
                ))
            }
        }
        out
    }
    pub(crate) fn library_entry(&self) -> Option<&crate::library::Entry> {
        self.catalogue.as_deref().filter(|e| e.check().is_ok() && self.layers().iter().enumerate().all(|(i,(key,_,mm))|*key==e.materials[i].role && *mm==e.wall.mm[i]))
    }
    /// Innenwand: auf beiden Seiten gleich verputzt und ohne Dämmung. Der Kern
    /// steht in `material()` und ist Mauerwerk, Stahlbeton oder Brettsperrholz.
    pub(crate) fn partition(&self) -> bool {
        self.insulation == 0. && self.inside == self.outside && self.catalogue.is_none()
            && !self.wood && self.material().innenwand()
    }
    /// Innenwand mit einem Kern aus Mauerwerk.
    pub(crate) fn gemauerte_innenwand(&self) -> bool {
        self.partition() && self.material() == material::System::Masonry
    }
    pub(crate) fn lintel_for(&self, door: u32) -> Option<[u16;2]> {
        self.lintels.as_ref().and_then(|m| m.get(&door)).copied().unwrap_or(self.lintel_mm)
    }
    // Die bisherige Wandvorgabe galt nur für Türen. Fenster benötigen eine
    // ausdrückliche Zuordnung, auch beim Laden bestehender Projekte.
    pub(crate) fn opening_lintel(&self,opening:&Item)->Option<[u16;2]>{
        match opening.kind {
            Kind::Door=>self.lintel_for(opening.id),
            Kind::Window=>self.lintels.as_ref()?.get(&opening.id).copied().flatten(),
            _=>None,
        }
    }
    pub(crate) fn set_door_lintel(&mut self, door: u32, value: Option<[u16;2]>) {
        self.lintels.get_or_insert_with(Default::default).insert(door, value);
    }
    pub fn range(&self) -> Result<(), String> {
        if self.lintel_mm.is_some_and(|dims| dims.contains(&0))
            || self.lintels.as_ref().is_some_and(|m| m.values().flatten().any(|dims| dims.contains(&0))) {
            return Err("Sturzbereich benötigt positive Abmessungen.".into());
        }
        if let Some(e)=&self.catalogue { e.check()?; }
        if let Some(m)=&self.interior {
            if !self.partition(){return Err("Innenwandmaterialien nur für beidseitig verputzte Innenwände verwenden.".into())}
            m.validate(self.material().code())?;
        }
        if self.system.is_some()
            && (self.concrete
                || matches!(
                    self.system,
                    Some(material::System::Masonry | material::System::Reinforced)
                ))
        {
            return Err("Widersprüchliche Baustoffschlüssel in der Tragschicht.".into());
        }
        for (i, &(_, label, l, h)) in FIELDS.iter().enumerate() {
            if i == 1 && self.partition() { continue; }
            if !(l..=h).contains(&self.get(i)) {
                return Err(format!(
                    "{label} liegt außerhalb des Zeichenbereichs {l} bis {h}."
                ));
            }
        }
        Ok(())
    }
    pub fn validate(&self, b: &Basis) -> Result<(), String> {
        self.dimensions(b.wall_height, b.window().then_some((b.width, b.height)))
    }
    pub(crate) fn dimensions(
        &self,
        wall_height: f32,
        window: Option<(f32, f32)>,
    ) -> Result<(), String> {
        self.range()?;
        if let Some((width, height)) = window {
            if self.recess + self.frame + 10. > self.total() {
                return Err("Der Rahmen ragt über die innere Bezugsebene. Einrückung oder Rahmentiefe anpassen.".into());
            }
            if self.glass >= self.frame {
                return Err("Glaspaket und Rahmentiefe passen im Modell nicht zusammen.".into());
            }
            if width <= 2. * (self.gap + 65.) || height <= 2. * (self.gap + 65.) {
                return Err("Öffnung zu klein für die gezeichnete Rahmengeometrie.".into());
            }
        }
        if self.floor() >= wall_height {
            return Err("Bodenaufbau überschreitet die Wandhöhe.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Basis {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ff: Option<f32>,
    pub id: u32,
    pub wall: u32,
    pub width: f32,
    pub height: f32,
    pub sill: f32,
    pub wall_height: f32,
    pub thickness: f32,
    pub length: f32,
    pub area: f32,
    pub members: Vec<Item>,
}
impl Basis {
    pub fn read(doc: &Doc, id: u32) -> Option<Self> {
        let i = find(doc, id)?;
        let wall = match i.kind {
            Kind::Window => find(doc, i.host)?,
            Kind::Wall => i,
            _ => return None,
        };
        let members: Vec<_> = doc
            .items
            .iter()
            .filter(|v| v.id == wall.id || v.host == wall.id)
            .cloned()
            .collect();
        let area = wall.a.dist(wall.b) * wall.height
            - members
                .iter()
                .filter(|i| i.kind.is_opening())
                .map(|i| i.a.dist(i.b) * i.height)
                .sum::<f64>();
        Some(Self {
            ff: None,
            id,
            wall: wall.id,
            width: (i.a.dist(i.b) * 1000.) as f32,
            height: (i.height * 1000.) as f32,
            sill: (i.sill * 1000.) as f32,
            wall_height: (wall.height * 1000.) as f32,
            thickness: (wall.thick * 1000.) as f32,
            length: (wall.a.dist(wall.b) * 1000.) as f32,
            area: area as f32,
            members,
        })
    }
    pub fn window(&self) -> bool {
        self.id != self.wall
    }
    pub fn title(&self) -> String {
        if self.window() {
            format!("Fenster {:02}", self.id)
        } else {
            format!("Wand {:02}", self.wall)
        }
    }
    pub fn code(&self) -> String {
        format!("{}-{:02}", if self.window() { "F" } else { "W" }, self.id)
    }
    pub fn affected(&self) -> String {
        self.members
            .iter()
            .filter(|i| i.id != self.wall)
            .map(|i| {
                format!(
                    "{}{:02}",
                    if i.kind == Kind::Window { "F" } else { "T" },
                    i.id
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Book {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bauphysik: Option<Box<crate::analyse::bauphysik::Stand>>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(crate) physics:Option<crate::library::components::Bindings>,
    #[serde(default, skip_serializing_if = "crate::profil::Registry::is_empty")]
    pub(crate) sketches: crate::profil::Registry,
    #[serde(default, skip_serializing_if = "crate::profilbau::Registry::is_empty")]
    pub(crate) solids: crate::profilbau::Registry,
    #[serde(
        default,
        skip_serializing_if = "crate::profilbau::schnitt::Registry::is_empty"
    )]
    pub(crate) cuts: crate::profilbau::schnitt::Registry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) coordinates: Option<crate::vermessung::System>,
    #[serde(default, skip_serializing_if = "crate::kamera::Catalog::is_empty")]
    pub(crate) cameras: crate::kamera::Catalog,
    #[serde(default, skip_serializing_if = "crate::laserscan::Register::is_empty")]
    pub(crate) scans: crate::laserscan::Register,
    #[serde(
        default,
        skip_serializing_if = "crate::laserscan::modell::Archive::is_empty"
    )]
    pub(crate) stock: crate::laserscan::modell::Archive,
    #[serde(default, skip_serializing_if = "crate::bildserie::History::is_empty")]
    pub(crate) images: crate::bildserie::History,
    #[serde(default, skip_serializing_if = "crate::uebergaenge::Atlas::is_empty")]
    pub(crate) bridges: crate::uebergaenge::Atlas,
    #[serde(default, skip_serializing_if = "crate::aufmass::Survey::is_empty")]
    pub(crate) survey: crate::aufmass::Survey,
    #[serde(
        default,
        skip_serializing_if = "crate::aufmass::belege::Ledger::is_empty"
    )]
    pub(crate) sources: crate::aufmass::belege::Ledger,
    #[serde(default, skip_serializing_if = "crate::folgen::Archive::is_empty")]
    pub(crate) results: crate::folgen::Archive,
    #[serde(
        default,
        skip_serializing_if = "crate::aufmass::kontrollstand::Register::is_empty"
    )]
    pub(crate) inspections: crate::aufmass::kontrollstand::Register,
    #[serde(default, skip_serializing_if = "crate::aufnahme::Library::is_empty")]
    pub(crate) media: crate::aufnahme::Library,
    #[serde(
        default,
        skip_serializing_if = "crate::gliederung::Structure::is_empty"
    )]
    pub(crate) structure: crate::gliederung::Structure,
    #[serde(default, skip_serializing_if = "crate::typen::TypeBook::is_empty")]
    pub types: crate::typen::TypeBook,
    // UX-06: Gespräch mit dem Agenten samt Vermerk der angenommenen Vorschläge.
    #[serde(default, skip_serializing_if = "crate::rahmen::agent::Protokoll::is_empty")]
    pub(crate) agent: crate::rahmen::agent::Protokoll,
    #[serde(default, skip_serializing_if = "crate::raumdaten::RoomBook::is_empty")]
    pub rooms: crate::raumdaten::RoomBook,
    #[serde(
        default,
        skip_serializing_if = "crate::bindungen::Constraints::is_empty"
    )]
    pub constraints: crate::bindungen::Constraints,
    #[serde(default, skip_serializing_if = "crate::baustelle::Field::is_empty")]
    pub field: crate::baustelle::Field,
    #[serde(default, skip_serializing_if = "crate::analyse::Settings::is_empty")]
    pub analysis: crate::analyse::Settings,
    /// RECH-01: Der Verlauf setzt nur die aktiven Laufbezüge zurück.
    #[serde(default, skip_serializing_if = "crate::rechnung::Ablage::leer")]
    pub(crate) rechenstaende: crate::rechnung::Ablage,
    #[serde(default, skip_serializing_if = "crate::rechnung::Ablage::leer")]
    pub(crate) rechenarchiv: crate::rechnung::Ablage,
    #[serde(default, skip_serializing_if = "crate::buero::Office::is_empty")]
    pub office: crate::buero::Office,
    #[serde(default, skip_serializing_if = "crate::kosten::Costs::is_empty")]
    pub costs: crate::kosten::Costs,
    // KOS-01: Ausgabe und Preisstand der Richtpreise.
    #[serde(default, skip_serializing_if = "crate::richtpreise::Projektpreise::is_empty")]
    pub(crate) richtpreise: crate::richtpreise::Projektpreise,
    #[serde(default, skip_serializing_if = "crate::gelaende::Site::is_empty")]
    pub site: crate::gelaende::Site,
    #[serde(default, skip_serializing_if = "crate::planbuch::Sheets::is_empty")]
    pub sheets: crate::planbuch::Sheets,
    #[serde(default, skip_serializing_if = "crate::netze::Network::is_empty")]
    pub network: crate::netze::Network,
    #[serde(default, skip_serializing_if = "crate::baukoerper::Volumes::is_empty")]
    pub volumes: crate::baukoerper::Volumes,
    #[serde(default, skip_serializing_if = "crate::phasen::Baseline::is_empty")]
    pub phases: crate::phasen::Baseline,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) renovation: Option<Box<crate::phasen::Register>>,
    #[serde(
        default,
        skip_serializing_if = "crate::referenzen::References::is_empty"
    )]
    pub references: crate::referenzen::References,
    #[serde(skip)]
    pub identity: crate::identitaet::Registry,
    #[serde(default)]
    pub tech: crate::technik::Systems,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<crate::serie::Profile>,
    #[serde(default = "legacy_meta")]
    pub meta: crate::ausgabe::Meta,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub releases: Vec<crate::ausgabe::Change>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub house: Option<crate::gebaeude::House>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<crate::querschnitt::Axis>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) section_lines: BTreeMap<String, crate::querschnitt::Axis>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) section_links: BTreeMap<String, crate::querschnitt::Link>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) feet: BTreeMap<u32, crate::platte::boden::Foot>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) thresholds: BTreeMap<u32, crate::platte::boden::schwelle::Record>,
    #[serde(default, skip_serializing_if = "crate::platte::decke::Decken::is_empty")]
    pub(crate) decken: crate::platte::decke::Decken,
    #[serde(default, skip_serializing_if = "crate::text::Texte::is_empty")]
    pub(crate) texte: crate::text::Texte,
    #[serde(default, skip_serializing_if = "crate::stuetze::Tragwerk::is_empty")]
    pub(crate) tragwerk: crate::stuetze::Tragwerk,
    // BIM-14: Ausstattung von Türen und Fenstern.
    #[serde(default, skip_serializing_if = "crate::oeffnung::Oeffnungen::is_empty")]
    pub(crate) oeffnungen: crate::oeffnung::Oeffnungen,
    // BIM-11: Teilgeschosse, Lufträume und Rücksprünge.
    #[serde(default, skip_serializing_if = "crate::teilgeschoss::Teilebenen::is_empty")]
    pub(crate) teilebenen: crate::teilgeschoss::Teilebenen,
    // BIM-17: Fußbodenaufbauten, Wand- und Deckenbekleidungen.
    #[serde(default, skip_serializing_if = "crate::ausbau::Innenausbau::is_empty")]
    pub(crate) ausbau: crate::ausbau::Innenausbau,
    // BIM-15: Bekleidungsraster, Pfosten und Riegel vor Außenwänden.
    #[serde(default, skip_serializing_if = "crate::fassade::Fassaden::is_empty")]
    pub(crate) fassaden: crate::fassade::Fassaden,
    // BIM-39: Raster der Glastrennwände.
    #[serde(default, skip_serializing_if = "crate::glaswand::Glaswaende::is_empty")]
    pub(crate) glaswaende: crate::glaswand::Glaswaende,
    // DET-01: offene Detailaufträge nach Modelländerungen.
    #[serde(default, skip_serializing_if = "crate::detailauftrag::Register::is_empty")]
    pub(crate) detailauftraege: crate::detailauftrag::Register,
    // DET-02: eingegebene Freiräume je Fenster. Die Kanten daraus werden berechnet.
    #[serde(default, skip_serializing_if = "crate::anschlusskante::Freiraeume::is_empty")]
    pub(crate) freiraeume: crate::anschlusskante::Freiraeume,
    // DET-03: Angaben und Freigaben zum Anschluss je Öffnung.
    #[serde(default, skip_serializing_if = "crate::anschlussdetail::Anschlussdetails::is_empty")]
    pub(crate) anschlussdetails: crate::anschlussdetail::Anschlussdetails,
    // BIM-18: Befund der Bestandswände und Schäden.
    #[serde(default, skip_serializing_if = "crate::bestand::Bestand::is_empty")]
    pub(crate) bestand: crate::bestand::Bestand,
    // AUF-15: Bauteilkandidaten aus dem Laserscan.
    #[serde(default, skip_serializing_if = "crate::laserscan::kandidaten::Kandidaten::is_empty")]
    pub(crate) kandidaten: crate::laserscan::kandidaten::Kandidaten,
    // CAD-12: Abgaben an Blender und zurückgenommene Varianten.
    #[serde(default, skip_serializing_if = "crate::blender::Austausch::is_empty")]
    pub(crate) blender: crate::blender::Austausch,
    // EUR-03: Regelprofile, Auswahl und eingefrorene Regelstände.
    #[serde(default, skip_serializing_if = "crate::regelwerk::Regelwerk::is_empty")]
    pub(crate) regelwerk: crate::regelwerk::Regelwerk,
    // LIVE-06: Zonen und eigene Werte für Schnee und Wind.
    #[serde(default, skip_serializing_if = "crate::mitrechnung::tragwerk::standort::Standortlasten::is_empty")]
    pub(crate) standortlasten: crate::mitrechnung::tragwerk::standort::Standortlasten,
    // ELT-04: Stromkreise, Phasen und belegte Gleichzeitigkeiten.
    #[serde(default, skip_serializing_if = "crate::elektro::Elektro::is_empty")]
    pub(crate) elektro: crate::elektro::Elektro,
    // LUE-03: Luftmengen je Raum und Überströmwege.
    #[serde(default, skip_serializing_if = "crate::lueftung::Lueftung::is_empty")]
    pub(crate) lueftung: crate::lueftung::Lueftung,
    // SAN-01: Kennwerte zum Trinkwassernetz mit Quellen.
    #[serde(default, skip_serializing_if = "crate::trinkwasser::Kennwerte::is_empty")]
    pub(crate) trinkwasser: crate::trinkwasser::Kennwerte,
    // SAN-04: Kennwerte zum Schmutzwassernetz mit Quellen.
    #[serde(default, skip_serializing_if = "crate::abwasser::Abwasser::is_empty")]
    pub(crate) abwasser: crate::abwasser::Abwasser,
    // SAN-06: Medium, Kennzeichen und Nennweiten zum Strangschema.
    #[serde(default, skip_serializing_if = "crate::strangschema::Strangschema::is_empty")]
    pub(crate) strangschema: crate::strangschema::Strangschema,
    // REG-01: Regenspende, Abflussbeiwerte, Rinnen und Fallrohre.
    #[serde(default, skip_serializing_if = "crate::regenwasser::Entwaesserung::is_empty")]
    pub(crate) regenwasser: crate::regenwasser::Entwaesserung,
    /// BIM-22: Module, Modulfelder und ihre Belegung auf dem Dach.
    #[serde(default, skip_serializing_if = "crate::solar::Solaranlage::is_empty")]
    pub(crate) solar: crate::solar::Solaranlage,
    /// BIM-24: Dachfenster, Lichtkuppeln, Ausstiege und Durchdringungen.
    #[serde(default, skip_serializing_if = "crate::dacheinbau::Dacheinbauten::is_empty")]
    pub(crate) dacheinbauten: crate::dacheinbau::Dacheinbauten,
    /// BIM-38: Vordächer und Wintergärten.
    #[serde(default, skip_serializing_if = "crate::vorbau::Vorbauten::is_empty")]
    pub(crate) vorbauten: crate::vorbau::Vorbauten,
    /// BIM-26: Anschlagpunkte, Seile, Geländer, Wartungswege und Schneefänge.
    #[serde(default, skip_serializing_if = "crate::dachsicherheit::Dachsicherheit::is_empty")]
    pub(crate) dachsicherheit: crate::dachsicherheit::Dachsicherheit,
    /// BIM-25: Gefälledämmung und Notwege der Flachdächer.
    #[serde(default, skip_serializing_if = "crate::flachdach::Flachdaecher::is_empty")]
    pub(crate) flachdach: crate::flachdach::Flachdaecher,
    /// BIM-16: Rampen, Schächte und Aufzüge. Ihre Deckenöffnungen stehen als
    /// geführte Bereiche in `teilebenen`.
    #[serde(default, skip_serializing_if = "crate::erschliessung::Erschliessung::is_empty")]
    pub(crate) erschliessung: crate::erschliessung::Erschliessung,
    /// STR-09: Abfangungen für den Umbau. Sie stehen nur im Bauzustand.
    #[serde(default, skip_serializing_if = "crate::tragwerksumbau::Abfangungen::is_empty")]
    pub(crate) abfangungen: crate::tragwerksumbau::Abfangungen,
    /// STR-02: Anschlüsse, seitliche Halterung und Zusatzlasten des Stabmodells.
    #[serde(default, skip_serializing_if = "crate::stabmodell::Angaben::is_empty")]
    pub(crate) stabmodell: crate::stabmodell::Angaben,
    /// BIM-33: Gebäudeachsen und die daran gebundenen Bauteile.
    #[serde(default, skip_serializing_if = "crate::achsen::Achsraster::is_empty")]
    pub(crate) achsen: crate::achsen::Achsraster,
    /// BIM-35: Raum- und Geschosstypen mit ihren Vorkommen.
    #[serde(default, skip_serializing_if = "crate::raumtypen::Raumtypen::is_empty")]
    pub(crate) raumtypen: crate::raumtypen::Raumtypen,
    /// BIM-42: Hallen und Tiefgaragen.
    #[serde(default, skip_serializing_if = "crate::halle::Hallenbau::is_empty")]
    pub(crate) hallenbau: crate::halle::Hallenbau,
    /// BIM-32: Balkone, Loggien und Terrassen.
    #[serde(default, skip_serializing_if = "crate::balkon::Balkone::is_empty")]
    pub(crate) balkone: crate::balkon::Balkone,
    /// LAND-10: Leitungen, Schächte und Ortungen im Außenbereich.
    #[serde(default, skip_serializing_if = "crate::aussenleitungen::Aussenleitungen::is_empty")]
    pub(crate) aussenleitungen: crate::aussenleitungen::Aussenleitungen,
    /// KOD-05: Wartungsbereiche, Mindestabstände und geprüfte Ausnahmen.
    #[serde(default, skip_serializing_if = "crate::kollision::Pruefangaben::leer")]
    pub(crate) kollisionen: crate::kollision::Pruefangaben,
    /// KOD-06: Anfragen für Durchbrüche mit Antwort des Tragwerks.
    #[serde(default, skip_serializing_if = "crate::durchbruch::Anfragen::leer")]
    pub(crate) durchbruchsanfragen: crate::durchbruch::Anfragen,
    /// PLN-12, KOD-07: Übergabepakete und ihr Register
    #[serde(default, skip_serializing_if = "crate::uebergabe::Uebergaben::is_empty")]
    pub(crate) uebergaben: crate::uebergabe::Uebergaben,
    /// KOD-06: Hergestellte Durchbrüche.
    #[serde(default, skip_serializing_if = "crate::durchbruch::Durchbrueche::leer")]
    pub(crate) durchbrueche: crate::durchbruch::Durchbrueche,
    /// ENT-04: Gelesene Papierpläne mit Vorschlag, Lage und Prüfstand.
    #[serde(default, skip_serializing_if = "crate::papierplan::Register::is_empty")]
    pub(crate) papierplaene: crate::papierplan::Register,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) skizzen: Vec<crate::entwurf::Vorlage>,
    // IFC-10: Herkunft und externe Angaben übernommener IFC-Bauteile.
    #[serde(default, skip_serializing_if = "crate::ifc_fach::Fachbauteile::is_empty")]
    pub(crate) fachbauteile: crate::ifc_fach::Fachbauteile,
    /// BIM-37: Abdichtung, Drainage und Lichtschächte am Keller.
    #[serde(default, skip_serializing_if = "crate::keller::Keller::is_empty")]
    pub(crate) keller: crate::keller::Keller,
    /// BIM-37: Schornsteine und Feuerstätten. Deckenöffnungen folgen aus dem Zug.
    #[serde(default, skip_serializing_if = "crate::schornstein::Schornsteine::is_empty")]
    pub(crate) schornsteine: crate::schornstein::Schornsteine,
    /// HEI-03: Beheizte Räume, Verteiler und Vorgaben. Kreise folgen aus dem Modell.
    #[serde(default, skip_serializing_if = "crate::fussbodenheizung::Fussbodenheizungen::is_empty")]
    pub(crate) fussbodenheizung: Box<crate::fussbodenheizung::Fussbodenheizungen>,
    // HEI-01: Temperaturen, Luftwechsel und U-Werte zur Heizlast mit Quellen.
    #[serde(default, skip_serializing_if = "crate::heizlast::Heizung::is_empty")]
    pub(crate) heizung: crate::heizlast::Heizung,
    // BRA-01: Brandabschnitte und Belege zum Feuerwiderstand.
    #[serde(default, skip_serializing_if = "crate::brandschutz::Brandschutz::is_empty")]
    pub(crate) brandschutz: crate::brandschutz::Brandschutz,
    // BIM-34: Wohnungen und Nutzungseinheiten mit Rechenregel.
    #[serde(default, skip_serializing_if = "crate::einheiten::Einheiten::is_empty")]
    pub(crate) einheiten: crate::einheiten::Einheiten,
    // ENE-01, KUE-01: Thermische Zonen für Energie, Heizung und Kühlung.
    #[serde(default, skip_serializing_if = "crate::zonen::Zonen::is_empty")]
    pub(crate) zonen: crate::zonen::Zonen,
    // ENE-03: Kennwerte und pauschaler Zuschlag für Wärmebrücken.
    #[serde(default, skip_serializing_if = "crate::gebaeudehuelle::Waermebruecken::is_empty")]
    pub(crate) waermebruecken: crate::gebaeudehuelle::Waermebruecken,
    // BAA-01: Bewegungsflächen mit eingegebenem Maß und Quelle.
    #[serde(default, skip_serializing_if = "crate::barrierefrei::Bewegungsflaechen::is_empty")]
    pub(crate) barrierefrei: crate::barrierefrei::Bewegungsflaechen,
    // STR-01: Belegte Tragangaben für KIONOV.struct.
    #[serde(default, skip_serializing_if = "crate::tragangaben::Tragangaben::is_empty")]
    pub(crate) tragangaben: crate::tragangaben::Tragangaben,
    // STR-03/06. Nur die ausdrücklich abgelegten Annahmen, ohne Ergebnis oder Bestätigung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tragannahmen: Option<crate::tragwerkslauf::Annahmen>,
    // STR-13: Tragwerksstand der Bibliothek und Freigaben je Fach.
    #[serde(default, skip_serializing_if = "crate::tragwerksstand::Tragwerksstand::is_empty")]
    pub(crate) tragwerksstand: crate::tragwerksstand::Tragwerksstand,
    /// BIM-40: Weitere Häuser des Projekts und die Gebäudefugen dazwischen.
    #[serde(default, skip_serializing_if = "crate::hausgruppe::Hausgruppe::unbenutzt")]
    pub(crate) hausgruppe: crate::hausgruppe::Hausgruppe,
    /// PLN-13: Schreibweise der Maße und Kürzel auf Ausführungsplänen.
    #[serde(default, skip_serializing_if = "crate::ausfuehrung::Vorgaben::is_empty")]
    pub(crate) ausfuehrung: crate::ausfuehrung::Vorgaben,
    pub walls: BTreeMap<u32, Spec>,
    pub windows: BTreeMap<u32, Spec>,
    pub history: Vec<Note>,
}
fn legacy_meta() -> crate::ausgabe::Meta {
    let mut m = crate::ausgabe::Meta::default();
    m.uid.clear();
    m
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Note {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub origin: Vec<String>,
    #[serde(default)]
    pub suggested: Option<Spec>,
    pub index: u64,
    pub id: u32,
    pub wall: u32,
    pub changes: Vec<String>,
    pub request: String,
    pub reason: String,
    pub check: String,
    pub ai: bool,
    pub edited: bool,
    pub source: Basis,
    pub after: Spec,
}
impl Book {
    pub fn spec(&self, b: &Basis) -> Spec {
        let mut s = self
            .walls
            .get(&b.wall)
            .cloned()
            .unwrap_or_else(|| Spec::for_wall(b.thickness));
        if b.window() {
            if let Some(o) = self.windows.get(&b.id) {
                s.window_from(o)
            }
        }
        if let Some(h) = &self.house {
            h.levels[h.position(b.wall)].plate.spec(&mut s)
        }
        s
    }
    pub fn sync(&mut self, d: &Doc) {
        self.types.sync(d, self.house.as_ref());
        self.types.sync_assemblies(&self.walls);
        self.tech.sync(d, self.house.as_ref());
        let all = d
            .items
            .iter()
            .chain(
                self.house
                    .iter()
                    .flat_map(|h| h.levels.iter().flat_map(|l| l.plan.items.iter())),
            )
            .map(|i| (i.id, i.kind))
            .collect::<std::collections::HashMap<_, _>>();
        self.feet.retain(|id, _| all.get(id) == Some(&Kind::Wall));
        self.thresholds.retain(|id,_| all.get(id)==Some(&Kind::Door));
        self.oeffnungen.abgleichen(&all); // BIM-14
        self.glaswaende.abgleichen(&all); // BIM-39
        self.freiraeume.abgleichen(&all); // DET-02
        self.anschlussdetails.abgleichen(&all); // DET-03
        crate::durchbruch::abgleichen(self, |id| all.get(&id) == Some(&Kind::Wall)); // KOD-06
        self.walls.retain(|id, _| all.get(id) == Some(&Kind::Wall));
        self.windows
            .retain(|id, _| all.get(id) == Some(&Kind::Window));
    }
    pub fn relevant(&self, b: &Basis) -> Book {
        let mut out = Book::default();
        out.identity = self
            .identity
            .subset(std::iter::once(b.wall).chain(b.members.iter().map(|i| i.id)));
        if let Some(foot) = self.feet.get(&b.wall) {
            out.feet.insert(b.wall, *foot);
        }
        if let Some(s) = self.walls.get(&b.wall) {
            out.walls.insert(b.wall, s.clone());
        }
        for i in &b.members {
            if let Some(v) = self.windows.get(&i.id) {
                out.windows.insert(i.id, v.clone());
            }
            // DET-02: Fenstertyp und Freiräume bestimmen die Anschlusskanten mit.
            if let Some(v) = self.oeffnungen.zu(i.id) {
                out.oeffnungen.0.insert(i.id, v.clone());
            }
        }
        out.freiraeume = self.freiraeume.auszug(b.members.iter().map(|i| i.id));
        if let Some(form) = self.volumes.forms.0.get(&b.wall) {
            out.volumes.forms.0.insert(b.wall, form.clone());
        }
        out.glaswaende = self.glaswaende.auszug(b.wall); // BIM-39
        out
    }
    pub fn store(&mut self, b: &Basis, s: &Spec) {
        if let Some(h) = &mut self.house {
            let ix = h.position(b.wall);
            let mut was = s.clone();
            h.levels[ix].plate.spec(&mut was);
            if was != *s {
                h.levels[ix].plate.assign(s)
            }
        }
        let mut shared = s.clone();
        if self.types.typed_wall(b.wall).is_some() {
            if b.window() {
                if let Some(prior) = self.walls.get(&b.wall) {
                    shared.window_from(prior)
                } else {
                    shared.window_from(&Spec::for_wall(s.total()))
                }
            }
        } else {
            shared.window_from(&Spec::for_wall(s.total()))
        }
        self.walls.insert(b.wall, shared);
        self.types.sync_assemblies(&self.walls);
        if b.window() {
            self.windows.insert(b.id, s.clone());
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    format_version: Option<u32>,
    #[serde(default)]
    identities: Option<Vec<crate::identitaet::Entry>>,
    items: Vec<Item>,
    #[serde(default)]
    cad_ng: Option<Book>,
}
pub fn encode(d: &Doc, book: &Book) -> String {
    let data = File {
        format_version: Some(crate::identitaet::FORMAT),
        identities: Some(book.identity.entries(d, book)),
        items: d.items.clone(),
        cad_ng: Some(book.clone()),
    };
    // Derselbe Dateityp ohne Einrückungen bei großen Modellen. Das
    // dateiübergreifende Lese- und Wiederherstellungslimit bleibt wirksam.
    if data
        .identities
        .as_ref()
        .is_some_and(|ids| ids.len() > 10_000)
    {
        serde_json::to_string(&data).unwrap()
    } else {
        serde_json::to_string_pretty(&data).unwrap()
    }
}
pub fn decode(bytes: &[u8]) -> Result<(Doc, Book), String> {
    decode_project(bytes).map(|(data, _)| data)
}
pub fn decode_project(bytes: &[u8]) -> Result<((Doc, Book), bool), String> {
    let legacy = crate::identitaet::legacy(bytes)?;
    let f: File = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let doc = Doc { items: f.items };
    if !legacy && f.cad_ng.is_none() {
        return Err("Die Projektdaten für Format 1 fehlen.".into());
    }
    let mut book = f.cad_ng.unwrap_or_default();
    if !legacy && book.meta.uid.is_empty() {
        return Err("Die Projektkennung fehlt.".into());
    }
    if book.meta.uid.is_empty() {
        book.meta = crate::ausgabe::Meta::project("Bestandsplan");
        book.meta.uid = crate::ifc::legacy_namespace(bytes);
    }
    if legacy {
        if f.identities.is_some() {
            return Err("Die Dateiversion für die Objektkennungen fehlt.".into());
        }
        validate_base(&doc, &book)?;
        crate::querschnitt::check_links(&doc, &book)?;
        book.sync(&doc);
        validate_modules(&doc, &book)?;
        Ok(((doc, book), true))
    } else {
        let entries = f
            .identities
            .ok_or("Die Objektkennungen für Projektformat 1 fehlen.")?;
        from_registered(doc, book, entries).map(|p| (p, false))
    }
}
/// Format 1 und KPLAN prüfen dieselben Verweise und Fachwerte. Eine zusätzliche
/// JSON-Kopie der vollständig gelesenen Geschosse ist dafür nicht erforderlich.
pub(crate) fn from_registered(
    doc: Doc,
    mut book: Book,
    entries: Vec<crate::identitaet::Entry>,
) -> Result<(Doc, Book), String> {
    if book.meta.uid.is_empty() {
        return Err("Die Projektkennung fehlt.".into());
    }
    validate_base(&doc, &book)?;
    book.identity = crate::identitaet::Registry::read(entries, &doc, &book)?;
    crate::querschnitt::check_links(&doc, &book)?;
    validate_linked(&doc, &book)?;
    Ok((doc, book))
}
fn validate_base(doc: &Doc, book: &Book) -> Result<(), String> {
    kern::validate(doc)?;
    book.meta.validate()?;
    book.tech.validate()?;
    crate::serie::validate_profiles(&book.profiles)?;
    if book.releases.len() > 100 {
        return Err("Zu viele Planstände.".into());
    }
    for r in &book.releases {
        r.prior.validate()?;
        r.result.validate()?;
        if let Some(s) = &r.suggested {
            s.validate()?
        }
    }
    if let Some(h) = &book.house {
        h.check(doc)?
    }
    crate::querschnitt::validate_lines(book)?;
    if book.section.is_some_and(|s| !s.valid()) {
        return Err("Die gespeicherte Schnittlinie ist ungültig.".into());
    }
    crate::platte::boden::check(doc, book)?;
    book.types.validate(doc, book.house.as_ref())?;
    book.types.validate_assemblies(&book.walls)?;
    book.types.validate_families(doc, book)?;
    Ok(())
}
/// Nur bei nachweislich unverändertem Register, gleicher Reihenfolge und Objektart.
pub(crate) fn validate_geometry_edit(doc: &Doc, book: &Book) -> Result<(), String> {
    validate_base(doc, book)?;
    validate_linked(doc, book)
}
fn validate_linked(doc: &Doc, book: &Book) -> Result<(), String> {
    let mut clean = book.clone();
    clean.sync(doc);
    if clean != *book {
        return Err("Ein Verweis aus Technik oder Detailplanung führt zu einem fehlenden oder unpassenden Bauteil.".into());
    }
    validate_modules(doc, book)
}
fn validate_modules(doc: &Doc, book: &Book) -> Result<(), String> {
    book.rooms.validate(doc, book)?;
    crate::bindungen::validate(doc, book)?;
    book.field.validate()?;
    if let Some(parts)=&book.physics{parts.check()?;}
    book.analysis.validate()?;
    book.office.validate()?;
    book.costs.validate()?;
    book.richtpreise.pruefe()?; // KOS-01
    book.site.validate()?;
    book.sheets.validate()?;
    book.network.validate()?;
    book.volumes.validate()?;
    book.volumes.validate_levels(book)?;
    book.decken.pruefe(book.house.as_ref().map_or(1, |h| h.levels.len()))?;
    book.tragwerk.pruefe(&crate::stuetze::Hoehen::aus(book))?;
    book.oeffnungen.pruefe(doc, book)?; // BIM-14
    book.teilebenen.pruefe(&crate::stuetze::Hoehen::aus(book))?; // BIM-11
    book.erschliessung.pruefe(&book.teilebenen, book.house.as_ref().map_or(1, |h| h.levels.len()))?; // BIM-16
    book.achsen.pruefe()?; // BIM-33
    book.raumtypen.pruefe()?; // BIM-35
    book.hallenbau.pruefe(book.house.as_ref().map_or(1, |h| h.levels.len()))?; // BIM-42
    book.balkone.pruefe(book.house.as_ref().map_or(1, |h| h.levels.len()))?; // BIM-32
    book.aussenleitungen.pruefe()?; // LAND-10
    book.kollisionen.pruefe()?; // KOD-05
    book.durchbruchsanfragen.pruefe()?; // KOD-06
    book.uebergaben.pruefe()?; // PLN-12, KOD-07
    book.durchbrueche.pruefe()?; // KOD-06
    crate::entwurf::Vorlage::validate(&book.skizzen)?;
    let anzahl = book.house.as_ref().map_or(1, |h| h.levels.len());
    if book.skizzen.iter().any(|bild| bild.level >= anzahl) {
        return Err("Für eine Handskizze fehlt das zugehörige Geschoss.".into());
    }
    book.papierplaene.pruefe()?; // ENT-04
    book.fachbauteile.pruefe()?; // IFC-10
    book.keller.pruefe(book.house.is_some())?; // BIM-37
    book.schornsteine.pruefe(book.house.as_ref().map_or(0, |h| h.levels.len()))?; // BIM-37
    book.fussbodenheizung.pruefe(book.house.as_ref().map_or(1, |h| h.levels.len()))?; // HEI-03
    book.ausbau.pruefe(book.house.as_ref().map_or(1, |h| h.levels.len()))?; // BIM-17
    book.fassaden.pruefe()?; // BIM-15
    book.glaswaende.pruefe(doc, book)?; // BIM-39
    book.detailauftraege.pruefe()?; // DET-01
    book.freiraeume.pruefe()?; // DET-02
    book.anschlussdetails.pruefe()?; // DET-03
    book.bestand.pruefe(book.house.as_ref().map_or(1, |h| h.levels.len()))?; // BIM-18
    book.blender.pruefe()?; // CAD-12
    book.regelwerk.pruefe()?; // EUR-03
    book.standortlasten.pruefe()?; // LIVE-06
    book.elektro.pruefe()?; // ELT-04
    book.lueftung.pruefe()?; // LUE-03
    book.trinkwasser.pruefe()?; // SAN-01
    book.abwasser.pruefe()?; // SAN-04
    book.strangschema.pruefe()?; // SAN-06
    book.regenwasser.pruefe()?; // REG-01
    book.solar.pruefe()?; // BIM-22
    book.dacheinbauten.pruefe()?; // BIM-24
    book.vorbauten.pruefe()?; // BIM-38
    book.dachsicherheit.pruefe()?; // BIM-26
    book.abfangungen.pruefe(book.house.as_ref().map_or(1, |h| h.levels.len()))?; // STR-09
    crate::stabmodell::pruefe(&book.stabmodell, book.house.as_ref().map_or(1, |h| h.levels.len()))?; // STR-02
    book.flachdach.pruefe()?; // BIM-25
    book.heizung.pruefe()?; // HEI-01
    book.brandschutz.pruefe()?; // BRA-01
    book.einheiten.pruefe()?; // BIM-34
    book.zonen.pruefe()?; // ENE-01, KUE-01
    book.waermebruecken.pruefe()?; // ENE-03
    book.barrierefrei.pruefe()?; // BAA-01
    book.tragangaben.pruefe()?; // STR-01
    if book.tragannahmen.as_ref().is_some_and(|a| !a.luecken().is_empty()) {
        return Err("Die gespeicherten Tragwerksannahmen sind unvollständig.".into());
    }
    book.tragwerksstand.pruefe()?; // STR-13
    book.hausgruppe.pruefe()?; // BIM-40
    if let Some(f) = &book.volumes.fit { f.check_doc(doc,book)?; }
    book.volumes.footings.verify(doc, book)?;
    book.sketches.validate(book)?;
    book.solids.validate(book)?;
    book.cuts.validate(book)?;
    book.phases.validate()?;
    if let Some(r) = &book.renovation {
        r.validate()?;
    }
    book.structure.validate()?;
    book.survey.validate()?;
    book.sources.validate()?;
    book.results.validate()?;
    book.inspections.validate()?;
    book.cameras.validate()?;
    if let Some(q) = &book.coordinates {
        q.validate()?
    }
    book.media.validate()?;
    book.survey.validate_media(&book.media)?;
    book.scans.validate(&book.media)?;
    book.kandidaten.pruefe(&book.scans)?; // AUF-15
    book.stock.validate(&book.media)?;
    book.images.validate(&book.media)?;
    book.bridges.validate()?;
    book.images.check_measures(&book.survey)?;
    book.references.validate()?;
    for s in book.walls.values().chain(book.windows.values()) {
        s.range()?
    }
    if book.history.len() > 300 {
        return Err("Mehr als 300 Detailrevisionen in dieser Datei.".into());
    }
    Ok(())
}
#[derive(Clone, Debug)]
pub struct Draft {
    pub plate_order: Option<(f32, f32)>,
    pub reference: Option<crate::gebaeude::Reference>,
    pub suggested: Option<Spec>,
    pub base: Basis,
    pub cache: Book,
    pub was: Spec,
    pub spec: Spec,
    pub ai: bool,
    pub edited: bool,
    pub request: String,
    pub reason: String,
    pub check: String,
    pub error: String,
}
impl Draft {
    pub fn new(book: &Book, mut base: Basis) -> Self {
        base.ff = None;
        let was = book.spec(&base);
        Self {
            plate_order: None,
            reference: book.reference(base.id),
            cache: book.relevant(&base),
            suggested: None,
            base,
            was: was.clone(),
            spec: was,
            ai: false,
            edited: false,
            request: String::new(),
            reason: String::new(),
            check: String::new(),
            error: String::new(),
        }
    }
    pub fn fresh(&self, d: &Doc, book: &Book) -> bool {
        Basis::read(book.plan(d, self.base.id), self.base.id).as_ref() == Some(&self.base)
            && book.reference(self.base.id) == self.reference
            && book.relevant(&self.base) == self.cache
    }
    pub fn changes(&self) -> Vec<String> {
        let b = &self.base;
        let mut list = self.was.changes(&self.spec);
        if let Some(r) = &self.reference {
            if (11..=14).any(|k| self.was.get(k) != self.spec.get(k)) {
                list.push(
                    format!(
                        "Ganze Platte {}   ·   {:.2} m²",
                        self.cache.level_name(r.ix),
                        crate::platte::flaeche(&r.plate.outline)
                            - r.stairs
                                .iter()
                                .filter(|s| s.lower + 1 == r.ix)
                                .map(|s| s.area())
                                .sum::<f64>()
                    )
                    .replace('.', ",")
                    .replace(", OG", ". OG"),
                );
                let delta = (self.spec.floor() - self.was.floor()) as f64 / 1000.;
                if delta.abs() > 0.000001 {
                    if r.ix > 0 {
                        for s in r.stairs.iter().filter(|s| s.lower + 1 == r.ix) {
                            list.push(
                                format!(
                                    "Treppe{}   ·   Steigung {:+.2} mm je Stufe",
                                    s.kennung().zusatz(),
                                    delta * 1000. / s.rises as f64
                                )
                                .replace('.', ","),
                            );
                        }
                        list.push(format!(
                            "FFB {} → {}",
                            crate::gebaeude::elevation(r.ff),
                            crate::gebaeude::elevation(r.ff + delta)
                        ));
                        list.push(
                            format!("Höhere Ebenen und Dach   {:+.1} mm", delta * 1000.)
                                .replace('.', ","),
                        );
                    } else {
                        list.push(
                            format!("Unterkante Bodenplatte   {:+.1} mm", -delta * 1000.)
                                .replace('.', ","),
                        )
                    }
                }
            }
        }
        if (b.thickness - self.spec.total()).abs() > 0.01 {
            list.push(format!(
                "Wand {:02}   {:.1} → {} mm",
                b.wall,
                b.thickness,
                self.spec.total()
            ))
        }
        if list.is_empty() {
            list.push(format!("{}   ·   Aufbau zuordnen", b.code()))
        }
        list
    }
    pub fn checked(&self, d: &Doc, book: &Book) -> Result<(Doc, Book), String> {
        if !self.error.is_empty() {
            return Err(self.error.clone());
        }
        if !self.fresh(d, book) {
            return Err("Bauteil oder Wandgruppe inzwischen geändert. Bitte neu erstellen.".into());
        }
        self.spec.validate(&self.base)?;
        let b = &self.base;
        if find(d, b.id).is_none() {
            return Err("Zum Prüfen bitte das zugehörige Geschoss öffnen.".into());
        }
        let mut next = d.clone();
        let mut updated = book.clone();
        if (b.thickness - self.spec.total()).abs() > 0.01 {
            let mut item = find(d, b.wall).ok_or("Bezugswand fehlt.")?.clone();
            item.thick = self.spec.total() as f64 / 1000.;
            next = kern::apply(d, &[Op::Set { item }])?;
        }
        updated.store(b, &self.spec);
        if let Some(h) = &updated.house {
            h.check(&next)?
        }
        for i in b
            .members
            .iter()
            .filter(|i| i.kind == Kind::Window && i.id != b.id)
        {
            if updated.windows.contains_key(&i.id) || updated.types.typed_wall(b.wall).is_some() {
                let other = Basis::read(&next, i.id).ok_or("Fenster fehlt.")?;
                updated
                    .spec(&other)
                    .validate(&other)
                    .map_err(|e| format!("Fenster {} · {e}", i.id))?;
            }
        }
        let index = updated
            .history
            .last()
            .map(|n| n.index.saturating_add(1))
            .unwrap_or(1);
        updated.history.push(Note {
            origin: crate::anschlussserie::herkunft(self),
            index,
            id: b.id,
            wall: b.wall,
            changes: self.changes(),
            request: self.request.clone(),
            reason: self.reason.clone(),
            check: self.check.clone(),
            ai: self.ai,
            edited: self.edited,
            source: b.clone(),
            after: self.spec.clone(),
            suggested: self.suggested.clone(),
        });
        crate::aufmass::belege::details(d, book, self, &next, &mut updated, None)?;
        if updated.history.len() > 250 {
            updated.history.remove(0);
        }
        Ok((next, updated))
    }
}
