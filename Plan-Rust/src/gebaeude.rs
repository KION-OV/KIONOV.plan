//! Geschossbezug. Höhen und Polygonkoordinaten sind in Metern gespeichert.
//! Die aktive Ebene liegt direkt im Zeichendokument. Beim Umschalten wird
//! das Dokument getauscht. Es gibt keine zweite, zu synchronisierende Kopie.
use crate::{
    app::{find, Plan, Tool},
    detail::{Basis, Book, Cut, Draft, Spec, CUTS},
    kern::{self, Doc, Kind, Pt},
    platte,
    querschnitt::Axis,
};
use eframe::egui::Context;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

mod bezug;
#[cfg(test)]
mod hoehentest;
mod zeichnung;
pub(crate) use bezug::{Datum, Plane, MAX_ELEMENTS, MAX_LEVELS};
pub fn name(ix: usize) -> String {
    if ix == 0 {
        "EG".into()
    } else {
        format!("{ix}. OG")
    }
}
pub fn elevation(z: f64) -> String {
    if z.abs() < 0.0005 {
        "±0,000 m".into()
    } else {
        format!("{z:+.3} m").replace('.', ",")
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plate {
    pub outline: Vec<Pt>,
    pub slab: f64,
    /// Summe aus Belag, Estrich und Trittschalldämmung.
    pub finish: f64,
    pub top: f64,
    pub screed: f64,
    /// BIM-04: Holzbalkendecke. `slab` ist dann die Summe aus Untersicht,
    /// Balkenhöhe und Beplankung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holz: Option<platte::balken::Balkenlage>,
}
impl Plate {
    pub fn from_outline(outline: Vec<Pt>, roof: bool) -> Self {
        if roof {
            Self {
                outline,
                slab: 0.2,
                finish: 0.,
                top: 0.,
                screed: 0.,
                holz: None,
            }
        } else {
            Self {
                outline,
                slab: 0.22,
                finish: 0.11,
                top: 0.015,
                screed: 0.06,
                holz: None,
            }
        }
    }
    pub fn depth(&self) -> f64 {
        self.slab + self.finish
    }
    /// BIM-04: Setzt oder entfernt die Holzbalkendecke. Die Rohdecke folgt der Balkenlage.
    pub fn holzbalken(&mut self, b: Option<platte::balken::Balkenlage>) {
        if let Some(b) = b {
            self.slab = b.dicke();
        }
        self.holz = b;
    }
    pub fn volume(&self) -> f64 {
        platte::flaeche(&self.outline) * self.slab
    }
    pub fn spec(&self, s: &mut Spec) {
        let mm = |x: f64| ((x * 100000.).round() / 100.) as f32;
        s.slab = mm(self.slab);
        s.finish = mm(self.top);
        s.screed = mm(self.screed);
        s.impact = mm(self.finish - self.top - self.screed);
    }
    pub fn assign(&mut self, s: &Spec) {
        // Die Holzbalkendecke bestimmt ihre Dicke aus der Balkenlage.
        self.slab = self.holz.map_or(s.slab as f64 / 1000., |b| b.dicke());
        self.top = s.finish as f64 / 1000.;
        self.screed = s.screed as f64 / 1000.;
        self.finish = (s.finish as f64 + s.screed as f64 + s.impact as f64) / 1000.;
    }
    fn check(&self, roof: bool) -> Result<(), String> {
        platte::pruefe(&self.outline)?;
        if !(0.12..=0.35).contains(&self.slab) {
            return Err("Plattendicke außerhalb des Zeichenbereichs von 120 bis 350 mm.".into());
        }
        if let Some(b) = &self.holz {
            if roof {
                return Err("Die Dachplatte ist keine Holzbalkendecke.".into());
            }
            b.pruefe()?;
            if (b.dicke() - self.slab).abs() > 1e-6 {
                return Err("Rohdecke und Balkenlage passen nicht zusammen.".into());
            }
        }
        if roof {
            if self.finish != 0. || self.screed != 0. || self.top != 0. {
                return Err("Die Dachplatte ist hier als Rohdecke definiert.".into());
            }
        } else {
            let mut s = Spec::default();
            self.spec(&mut s);
            s.range()?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Floor {
    pub clear: f64,
    pub plate: Plate,
    pub plan: zeichnung::FloorPlan,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct House {
    #[serde(default, skip_serializing_if = "Datum::is_default")]
    pub datum: Datum,
    #[serde(default)]
    pub stairs: Vec<crate::treppe::Stair>,
    #[serde(default)]
    pub stair_log: Vec<crate::treppe::Log>,
    pub active: usize,
    pub levels: Vec<Floor>,
    pub roof: Plate,
}
impl House {
    pub fn new(doc: &Doc) -> Result<Self, String> {
        let outline = platte::umriss(doc)?;
        let clear = doc
            .items
            .iter()
            .filter(|i| i.kind == Kind::Wall)
            .map(|i| i.height)
            .fold(0., f64::max);
        let h = Self {
            datum: Default::default(),
            stairs: Vec::new(),
            stair_log: Vec::new(),
            active: 0,
            levels: vec![Floor {
                clear,
                plate: Plate::from_outline(outline.clone(), false),
                plan: Default::default(),
            }],
            roof: Plate::from_outline(outline, true),
        };
        h.check(doc)?;
        Ok(h)
    }
    pub fn doc<'a>(&'a self, d: &'a Doc, ix: usize) -> &'a Doc {
        if ix == self.active {
            d
        } else {
            &self.levels[ix].plan
        }
    }
    pub fn position(&self, id: u32) -> usize {
        self.levels
            .iter()
            .position(|f| find(&f.plan, id).is_some())
            .unwrap_or(self.active)
    }
    pub fn top(&self) -> f64 {
        let ix = self.levels.len() - 1;
        self.z(ix) + self.levels[ix].clear + self.roof.depth()
    }
    pub fn switch(&mut self, doc: &mut Doc, index: usize) {
        if index == self.active || index >= self.levels.len() {
            return;
        }
        self.levels[self.active].plan = std::mem::take(doc).into();
        *doc = std::mem::take(&mut self.levels[index].plan).into();
        self.active = index;
    }
    pub fn check(&self, doc: &Doc) -> Result<(), String> {
        if self.levels.is_empty()
            || self.levels.len() > MAX_LEVELS
            || self.active >= self.levels.len()
        {
            return Err(format!(
                "Die Gebäudedatei muss zwischen einem und {MAX_LEVELS} Geschossen enthalten."
            ));
        }
        self.datum.validate(self.levels.len())?;
        let count = self
            .levels
            .iter()
            .map(|f| f.plan.items.len())
            .sum::<usize>()
            + doc.items.len();
        if count > MAX_ELEMENTS {
            return Err("Die aktuelle Projektgröße liegt über einer Million Objekten.".into());
        }
        if !self.levels[self.active].plan.items.is_empty() {
            return Err("Doppelte Zeichnung im aktiven Geschoss.".into());
        }
        self.roof.check(true)?;
        let mut ids = HashSet::new();
        for (ix, f) in self.levels.iter().enumerate() {
            if !(0.5..=100.).contains(&f.clear) {
                return Err(format!(
                    "{} · Die lichte Höhe muss zwischen 0,50 und 100 m liegen.",
                    self.name(ix)
                ));
            }
            f.plate.check(false)?;
            let d = self.doc(doc, ix);
            kern::validate(d).map_err(|e| format!("{} · {e}", self.name(ix)))?;
            for i in &d.items {
                if !ids.insert(i.id) {
                    return Err(format!("Doppelte Gebäudekennung {}.", i.id));
                }
                if i.kind == Kind::Wall && i.height > f.clear + 1e-7 {
                    return Err(format!("{} · Wand {} ragt über die lichte Höhe von {:.3} m. Zuerst die Geschosshöhe ändern.",self.name(ix),i.id,f.clear));
                }
            }
        }
        self.check_stairs(doc)
    }
    // Bei lokal erzeugten IDs können andere Grundrisse dieselbe Zahl bereits nutzen.
    pub fn unique(&self, d: &mut Doc) {
        let reserved = self
            .levels
            .iter()
            .flat_map(|f| f.plan.items.iter().map(|i| i.id))
            .collect::<HashSet<_>>();
        if !d.items.iter().any(|i| reserved.contains(&i.id)) {
            return;
        }
        let mut used = reserved.clone();
        used.extend(d.items.iter().map(|i| i.id));
        let mut remap = HashMap::new();
        let mut free = used.iter().max().copied().unwrap_or(0);
        for item in &mut d.items {
            if reserved.contains(&item.id) {
                loop {
                    free = free.wrapping_add(1);
                    if free > 0 && used.insert(free) {
                        break;
                    }
                }
                remap.insert(item.id, free);
                item.id = free
            }
        }
        for item in &mut d.items {
            if let Some(&v) = remap.get(&item.host) {
                item.host = v
            }
        }
    }
    pub fn add(&mut self, d: &Doc, copy: bool) -> Result<(), String> {
        self.add_floors(d, copy, 1)
    }
    /// Kopiert das oberste Geschoss mit neuen IDs je Ebene. Die Menge der
    /// belegten Kennungen und die abschließende Prüfung sind einmalig.
    pub(crate) fn add_floors(&mut self, d: &Doc, copy: bool, count: usize) -> Result<(), String> {
        let start = self.levels.len();
        if count > MAX_LEVELS.saturating_sub(start) {
            return Err(format!(
                "Diese Fassung verarbeitet bis zu {MAX_LEVELS} Geschosse."
            ));
        }
        if count == 0 {
            return Ok(());
        }
        let ix = start.checked_sub(1).ok_or("Das Ausgangsgeschoss fehlt.")?;
        let mut ids = self
            .levels
            .iter()
            .flat_map(|f| f.plan.items.iter().map(|i| i.id))
            .chain(d.items.iter().map(|i| i.id))
            .collect::<HashSet<_>>();
        let mut n = ids.iter().max().copied().unwrap_or(0);
        let muster = if copy {
            self.doc(d, ix).clone()
        } else {
            Doc::default()
        };
        if count.saturating_mul(muster.items.len()) > MAX_ELEMENTS.saturating_sub(ids.len()) {
            return Err("Die aktuelle Projektgröße liegt über einer Million Objekten.".into());
        }
        let belegte = muster.items.iter().map(|w| w.id).collect::<HashSet<_>>();
        if muster
            .items
            .iter()
            .any(|i| i.host > 0 && !belegte.contains(&i.host))
        {
            return Err("Bezugswand fehlt.".into());
        }
        let mut plate = self.levels[ix].plate.clone();
        plate.outline = self.roof.outline.clone();
        let clear = self.levels[ix].clear;

        for _ in 0..count {
            let mut plan = muster.clone();
            let mut map = HashMap::new();
            for i in &mut plan.items {
                loop {
                    n = n.wrapping_add(1);
                    if n != 0 && ids.insert(n) {
                        break;
                    }
                }
                map.insert(i.id, n);
                i.id = n;
            }
            for i in &mut plan.items {
                if i.host > 0 {
                    i.host = map[&i.host];
                }
            }
            self.levels.push(Floor {
                clear,
                plate: plate.clone(),
                plan: plan.into(),
            });
        }
        if let Err(e) = self.check(d) {
            self.levels.truncate(start);
            return Err(e);
        }
        Ok(())
    }
    pub fn resize(&mut self, doc: &mut Doc, ix: usize, clear: f64) -> Result<usize, String> {
        let old = self.levels[ix].clear;
        let target: &mut Doc = if ix == self.active {
            doc
        } else {
            &mut self.levels[ix].plan
        };
        let mut next = target.clone();
        let mut count = 0;
        for i in &mut next.items {
            if i.kind == Kind::Wall && (i.height - old).abs() < 0.00001 {
                i.height = clear;
                count += 1;
            }
            if i.kind == Kind::Wall && i.height > clear + 1e-7 {
                return Err(format!("Wand {} ist höher als die neue lichte Höhe.", i.id));
            }
        }
        if !(0.5..=100.).contains(&clear) {
            return Err("Lichte Höhe im Zeichenbereich von 0,50 bis 100 m wählen.".into());
        }
        kern::validate(&next)?;
        *target = next;
        self.levels[ix].clear = clear;
        Ok(count)
    }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Reference {
    pub stairs: Vec<crate::treppe::Stair>,
    pub ix: usize,
    pub ff: f64,
    pub plate: Plate,
    pub height: f64,
}
impl Book {
    pub fn index(&self) -> usize {
        self.house.as_ref().map_or(0, |h| h.active)
    }
    pub fn level(&self, id: u32) -> usize {
        self.house.as_ref().map_or(0, |h| h.position(id))
    }
    pub fn plan<'a>(&'a self, d: &'a Doc, id: u32) -> &'a Doc {
        if let Some(h) = &self.house {
            h.doc(d, h.position(id))
        } else {
            d
        }
    }
    pub fn reference(&self, id: u32) -> Option<Reference> {
        let h = self.house.as_ref()?;
        let ix = h.position(id);
        Some(Reference {
            stairs: h
                .stairs
                .iter()
                .filter(|s| s.lower == ix || s.lower + 1 == ix)
                .cloned()
                .collect(),
            ix,
            ff: h.z(ix),
            plate: h.levels[ix].plate.clone(),
            height: h.levels[ix].clear,
        })
    }
    pub fn menus(&self, b: &Basis) -> Vec<Cut> {
        CUTS.into_iter()
            .filter(|c| {
                (!c.opening() || b.window())
                    && (self.house.is_none()
                        || match c {
                            Cut::Base => self.level(b.id) == 0,
                            Cut::Slab => self.level(b.id) > 0,
                            _ => true,
                        })
            })
            .collect()
    }
    pub fn locate(&self, b: &mut Basis) {
        if let Some(h) = &self.house {
            b.ff = Some((h.z(h.position(b.id)) * 1000.) as f32)
        }
    }
    pub fn equivalent(&self, doc: &Doc, other: &Book, other_doc: &Doc) -> bool {
        // BIM-40: Welches Haus gerade in der Zeichnung liegt, ändert nichts.
        if let Some((d, b)) = crate::hausgruppe::angeglichen(doc, self, other) {
            return b.equivalent(&d, other, other_doc);
        }
        if self.index() == other.index() {
            return doc == other_doc && self == other;
        }
        if self.house.is_none() || other.house.is_none() {
            return false;
        }
        let mut copy = self.clone();
        let mut d = doc.clone();
        copy.house.as_mut().unwrap().switch(&mut d, other.index());
        &copy == other && d == *other_doc
    }
}
impl Plan {
    pub fn sample_house(&mut self) {
        let d = crate::beispiel::haus();
        let mut h = House::new(&d).expect("Beispielkontur");
        h.add(&d, true).expect("OG");
        let og = &mut h.levels[1];
        og.clear = 2.75;
        for i in &mut og.plan.items {
            if i.kind == Kind::Wall {
                i.height = og.clear
            }
            if i.id == 49 {
                i.kind = Kind::Window;
                i.sill = 0.95;
                i.height = 1.35
            }
            if i.kind == Kind::Window {
                i.sill = 0.85;
                i.height = 1.45
            }
        }
        // Im Obergeschoss sind zwei Zimmer zu einem durchgehenden Raum verbunden.
        og.plan.items.retain(|i| i.id != 47 && i.id != 53);
        h.check(&d).unwrap();
        let book = Book {
            house: Some(h),
            section: Some(Axis::middle(&d, false)),
            ..Book::default()
        };
        self.load_project(d, book, "Haus am Hof");
        self.perspective = true;
        self.bau.gap = 1.15;
        self.bau.cap = true;
        self.view.pitch = 0.53;
    }
    pub fn switch_floor(&mut self, ix: usize) -> bool {
        if self.book.index() != ix && (self.bau.inputs.is_some() || self.group_active()) {
            self.note("Vor dem Geschosswechsel die Bearbeitung abschließen oder die Auswahl mit Esc lösen.", false);
            return false;
        }
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Bitte zuerst den Grundrissauftrag abschließen.", false);
            return false;
        }
        let Some(h) = self.book.house.as_mut() else {
            return false;
        };
        if ix >= h.levels.len() {
            return false;
        }
        if h.active == ix {
            return true;
        }
        h.switch(&mut self.doc, ix);
        self.view.overview();
        self.status_dirty.set(None);
        self.ng.room_cache = None;
        self.height = h.levels[ix].clear;
        let (section, view) = (self.section.open, self.perspective);
        let output = self.out.open;
        let tech = self.tech.open;
        let raumwahl = self.einheiten.wahl;
        self.tool(Tool::Select);
        self.einheiten.wahl = raumwahl; // BIM-34: Wohnung über mehrere Geschosse
        self.tech.open = tech;
        self.out.open = output;
        self.select(None);
        self.ng.agenda = false;
        self.bau.inputs = None;
        self.view.renderer.invalidate();
        self.fit = true;
        if section {
            self.open_section()
        } else {
            self.perspective = view
        }
        true
    }
    pub fn current_height(&self) -> f64 {
        self.book
            .house
            .as_ref()
            .map(|h| h.levels[h.active].clear)
            .unwrap_or(3.)
    }
    pub fn plate_wall(&self, ix: usize) -> Option<u32> {
        let h = self.book.house.as_ref()?;
        h.levels.get(ix)?;
        let d = h.doc(&self.doc, ix);
        let a = self.axis();
        let p = crate::schnitt::berechne(d, a.a, a.b);
        p.parts
            .iter()
            .map(|t| t.wall)
            .chain(
                d.items
                    .iter()
                    .filter(|i| i.kind == Kind::Wall)
                    .map(|i| i.id),
            )
            .find(|id| crate::querschnitt::basis(d, &self.book, *id).is_some())
    }
    pub fn auto_plate(&mut self, ctx: &Context, ix: usize) -> Result<u32, String> {
        let h = self.book.house.as_ref().ok_or("Geschossbezug fehlt.")?;
        h.levels.get(ix).ok_or("Geschoss fehlt.")?;
        let d = h.doc(&self.doc, ix);
        let w = self
            .plate_wall(ix)
            .ok_or("In dieser Ebene fehlt eine Wand mit passendem Aufbau.")?;
        if self.ng.busy.as_ref().is_some_and(|s| s.id == w)
            || self.ng.drafts.contains_key(&w)
            || self.ng.queue.contains(&w)
        {
            return Err(format!("Wand {w} hat bereits einen Auftrag."));
        }
        let b = Basis::read(d, w).unwrap();
        let mut v = Draft::new(&self.book, b);
        v.ai = true;
        let mut x = v.spec.impact + 5.;
        if x > 100. {
            x -= 10.
        }
        let mut y = v.spec.screed + 5.;
        if y > 100. {
            y -= 10.
        }
        v.plate_order = Some((x, y));
        v.request = self.plate_request(w, x, y);
        self.ng.assign_groups(&[w], false);
        self.ng.briefs.insert(w, v);
        self.ng.queue.push_back(w);
        self.ng.last = Instant::now() - Duration::from_secs(3);
        ctx.request_repaint();
        Ok(w)
    }
    pub fn plate_request(&self, w: u32, x: f32, y: f32) -> String {
        let Some(h) = &self.book.house else {
            return String::new();
        };
        let ix = h.position(w);
        format!("{} · {} an Wand {w}. OK FFB {}. Lichte Höhe {:.0} mm. Plane die Variante mit {x} mm Trittschalldämmung und {y} mm Estrich. Nur diese beiden Werte ändern. Frage nach der Höhenabstimmung am Anschluss.",h.name(ix),if ix==0{"Bodenplatte"}else{"Geschossdecke"},elevation(h.z(ix)),h.levels[ix].clear*1000.)
    }
}
