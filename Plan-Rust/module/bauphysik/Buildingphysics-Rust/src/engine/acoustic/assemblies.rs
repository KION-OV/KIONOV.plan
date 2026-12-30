//! Octave data resolved at the actual room boundary. Transmission through
//! parallel areas is added in power, never as an arithmetic mean of dB.
use super::{Acoustics, Case, Hit, Room, Surface, alpha, db, ratio};
use crate::library::components::{door, window};
use std::collections::{BTreeMap, BTreeSet};

type Bands = [f64; 7];

pub(super) struct Surfaces {
    walls: Vec<Bands>,
    openings: BTreeMap<u32, Bands>,
    horizontal: [Bands; 2],
    pub absorption: Bands,
}
impl Surfaces {
    pub fn new(c: &Case, room: &Room, zone: usize, a: &Acoustics) -> Self {
        let mut walls = Vec::new();
        let mut openings = BTreeMap::new();
        let mut absorption = [0.; 7];
        for f in &room.sides {
            let first = f
                .other(zone)
                .is_some_and(|j| room.zone.id < c.model.zones[j].id);
            let wall = c
                .wall_part(f)
                .and_then(|s| s.surface(first))
                .unwrap_or(a.absorption);
            walls.push(wall);
            let count=if f.to==Some(f.from){2.}else{1.};
            let mut opaque = f.gross;
            for o in &f.openings {
                let id = if o.window() { window(o.id) } else { door(o.id) };
                let pane = c
                    .parts
                    .get(&id)
                    .and_then(|s| s.part.opening_alpha)
                    .unwrap_or_else(|| {
                        if o.window() && f.outside() {
                            std::array::from_fn(|i| alpha(a, Surface::Glass, i))
                        } else {
                            wall
                        }
                    });
                openings.insert(o.id, pane);
                opaque -= o.area;
                for k in 0..7 {
                    absorption[k] += pane[k] * o.area * count;
                }
            }
            for k in 0..7 {
                absorption[k] += wall[k] * opaque * count;
            }
        }
        // There are contact areas but no overlap polygons in the Plan model.
        // Match area-weighted loss for both diffuse and specular calculations.
        let mut horizontal = [
            std::array::from_fn(|i| alpha(a, Surface::Floor, i)),
            std::array::from_fn(|i| alpha(a, Surface::Ceiling, i)),
        ];
        let mut seen = BTreeSet::new();
        let mut total = [0.; 2];
        let mut weighted = [[0.; 7]; 2];
        for d in c.model.horizontal.iter().filter(|d| !d.junction) {
            let top = if d.from == zone {
                d.top
            } else if d.to == Some(zone) {
                !d.top
            } else {
                continue;
            };
            let key = c.model.slab_key(d);
            if !seen.insert(key.clone()) {
                continue;
            }
            let ix = top as usize;
            let surface = c
                .parts
                .get(&key)
                .and_then(|s| s.surface(!top && d.to.is_some()))
                .unwrap_or(horizontal[ix]);
            total[ix] += d.area;
            for k in 0..7 {
                weighted[ix][k] += surface[k] * d.area;
            }
        }
        for j in 0..2 {
            let uncovered = (room.zone.area - total[j]).max(0.);
            let area = total[j] + uncovered;
            for k in 0..7 {
                horizontal[j][k] = (weighted[j][k] + uncovered * horizontal[j][k]) / area;
                absorption[k] += room.zone.area * horizontal[j][k];
            }
        }
        Self {
            walls,
            openings,
            horizontal,
            absorption,
        }
    }
    pub fn hit(&self, h: &Hit, i: usize) -> f64 {
        match h.kind {
            Surface::Wall | Surface::Glass => h
                .opening
                .and_then(|id| self.openings.get(&id))
                .unwrap_or_else(|| &self.walls[h.side.unwrap()])[i],
            Surface::Floor => self.horizontal[0][i],
            Surface::Ceiling => self.horizontal[1][i],
        }
    }
}

#[derive(Default)]
struct Parallel {
    area: f64,
    energy: Bands,
    missing: bool,
}
impl Parallel {
    fn add(&mut self, area: f64, spectrum: Option<Bands>) {
        if area <= 0. {
            return;
        }
        self.area += area;
        if let Some(r) = spectrum {
            for i in 0..7 {
                self.energy[i] += area * ratio(-r[i])
            }
        } else {
            self.missing = true;
        }
    }
    fn transmission(&self, i: usize) -> Option<f64> {
        (self.area > 0. && !self.missing).then(|| self.energy[i] / self.area)
    }
}
pub(super) struct Paths {
    facade: Parallel,
    windows: Parallel,
    partition: Parallel,
    pub adjacent: Option<usize>,
    pub above: Option<usize>,
    pub impact: Option<Bands>,
}
impl Paths {
    pub fn new(c: &Case, room: &Room, zone: usize, a: &Acoustics) -> Self {
        let spectrum = |key: String, generic: Option<Bands>| {
            let product = c.parts.get(&key);
            product.and_then(|s| s.part.r_db)
                .or_else(|| c.sound_paths.get(&key).filter(|r| !r.source.trim().is_empty()).map(|r| r.r_db))
                .or_else(|| if product.is_none() { generic } else { None })
        };
        let mut facade = Parallel::default();
        let mut windows = Parallel::default();
        let mut adjacent = BTreeMap::<usize, Parallel>::new();
        let generic = a.present[1].then(|| a.partition.map(|v| v + a.lining_db));
        let glazing = a.present[0].then(|| a.glazing.map(|v| v + a.glass_db));
        let outside = match c.active_wall() {
            Some(e) => e.wall.r_db,
            None if c.detached_wall() => None,
            None => generic,
        };
        for f in &room.sides {
            if f.to==Some(f.from){continue;}
            let key = crate::library::components::wall(f.wall, f.outside());
            if f.outside() {
                facade.add(f.opaque, spectrum(key, outside));
                for o in &f.openings {
                    if o.window() {
                        let r = spectrum(window(o.id), glazing);
                        facade.add(o.area, r);
                        windows.add(o.area, r);
                    } else {
                        // A tested wall spectrum does not rate a door.
                        facade.add(o.area, spectrum(door(o.id), None));
                    }
                }
            } else if let Some(j) = f.other(zone) {
                let path = adjacent.entry(j).or_default();
                path.add(f.opaque, spectrum(key, generic));
                for o in &f.openings {
                    let id = if o.window() { window(o.id) } else { door(o.id) };
                    path.add(o.area, spectrum(id, if o.window() { glazing } else { None }));
                }
            }
        }
        let (adjacent, partition) = adjacent
            .into_iter()
            .max_by(|a, b| a.1.area.total_cmp(&b.1.area))
            .map_or((None, Parallel::default()), |(j, p)| (Some(j), p));
        // Ln describes a source on a specific floor. Do not combine independent
        // source rooms. Choose the largest shared contact, as for the wall.
        let contact = c
            .model
            .horizontal
            .iter()
            .filter(|d| !d.junction)
            .filter_map(|d| {
                if d.from == zone && d.top {
                    d.to.map(|j| (j, d))
                } else if d.to == Some(zone) && !d.top {
                    Some((d.from, d))
                } else {
                    None
                }
            })
            .max_by(|a, b| a.1.area.total_cmp(&b.1.area));
        let above = contact.map(|(j, _)| j);
        let impact = contact.and_then(|(_, d)| match c.parts.get(&c.model.slab_key(d)) {
            Some(s) => s.part.ln_db,
            None => a.present[2].then(|| a.impact.map(|v| v - a.flooring_db)),
        });
        Self {
            facade,
            windows,
            partition,
            adjacent,
            above,
            impact,
        }
    }
    pub fn external_area(&self) -> f64 {
        self.facade.area
    }
    pub fn glass_area(&self) -> f64 {
        self.windows.area
    }
    pub fn glass_r(&self, i: usize) -> Option<f64> {
        self.windows.transmission(i).map(|t| -db(t))
    }
    pub fn exterior(&self, i: usize) -> Option<f64> {
        self.facade.transmission(i)
    }
    pub fn direct(&self, i: usize) -> Option<f64> {
        self.partition.transmission(i)
    }
    pub fn contact_area(&self) -> f64 {
        self.partition.area
    }
}

pub(super) fn contacts(c:&Case,zone:usize,room:&Room<'_>,bands:&[super::Band])->anyhow::Result<Vec<super::Contact>>{
    use crate::library::components::wall;
    let mut list=Vec::new();
    let mut add=|key:String,area:f64,sender:Option<usize>,vertical:bool,fallback:Option<Bands>|->anyhow::Result<()>{
        if area<=0.{return Ok(())}
        let product=c.parts.get(&key);
        let (source,r_db)=if let Some(spec)=product.filter(|s|s.part.r_db.is_some()){
            (spec.part.source.clone(),spec.part.r_db)
        }else if let Some(q)=c.sound_paths.get(&key){
            anyhow::ensure!(bands.is_empty() || (!q.source.trim().is_empty() && q.r_db.iter().all(|v|(-120.0..=250.).contains(v))),"{} · Schallspektrum oder Quelle prüfen",key);
            (q.source.clone(),Some(q.r_db))
        }else if product.is_none() && !c.sound.provenance.trim().is_empty(){
            (c.sound.provenance.clone(),fallback)
        }else{(String::new(),None)};
        let difference_db=r_db.filter(|_|bands.len()==7).map(|r|std::array::from_fn(|i|r[i]+db(bands[i].area/area)));
        list.push(super::Contact{key,source,sender:sender.map(|j|c.model.zones[j].id.clone()),receiver:room.zone.id.clone(),vertical,area,r_db,difference_db});
        Ok(())
    };
    let a=c.acoustic_input();
    for f in &room.sides{
        if f.to==Some(f.from){continue;}
        let sender=f.other(zone);
        let generic = a.present[1].then(||a.partition.map(|x|x+a.lining_db));
        let outside = match c.active_wall() {
            Some(e) => e.wall.r_db,
            None if c.detached_wall() => None,
            None => generic,
        };
        add(wall(f.wall,f.outside()),f.opaque,sender,false,if f.outside(){outside}else{generic})?;
        for o in &f.openings{
            let key=if o.window(){window(o.id)}else{door(o.id)};
            add(key,o.area,sender,false,(o.window() && a.present[0]).then(||a.glazing.map(|x|x+a.glass_db)))?;
        }
    }
    for d in c.model.deck_rows(){
        let sender=if d.from==zone{d.to}else if d.to==Some(zone){Some(d.from)}else{continue};
        if sender.is_some(){add(c.model.slab_key(d),d.area,sender,true,None)?;}
    }
    Ok(list)
}
