//! Das Raumbuch trennt die Daten eines Raums von seiner momentanen Kontur.
//! Unklare Änderungen erhalten den letzten Eintrag zur manuellen Zuordnung.
use crate::{
    app::{bold, sem, txt, Plan, INK, NAVY, PAPER, RED, SOFT, SUB, TEAL, WHITE},
    detail::Book,
    detail_ui::button,
    gebaeude::{elevation, name},
    kern::{Doc, Pt},
    platte,
    raeume::{self, Raum},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub(crate) mod auftrag;
mod fachauftrag;
pub(crate) mod stelle; // BIM-35

use auftrag::{Angabe, Auftrag, Bezug};
pub(crate) use fachauftrag::FACHAUFTRAG;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Info {
    pub number: String,
    pub name: String,
    pub usage: String,
    pub target: f64,
    /// Projektbezogener Höhenversatz zur Oberkante Fertigfußboden in Metern.
    pub offset: f64,
    pub finish: String,
}

impl Info {
    fn check(&self) -> Result<(), String> {
        for (text, label, max) in [
            (&self.number, "Raumnummer", 16),
            (&self.name, "Raumname", 48),
            (&self.usage, "Nutzung", 40),
            (&self.finish, "Bodenbelag", 48),
        ] {
            if text.trim() != text
                || text.chars().count() > max
                || text.chars().any(char::is_control)
            {
                return Err(format!(
                    "{label} prüfen. Bis zu {max} Zeichen ohne äußere Leerzeichen sind möglich."
                ));
            }
        }
        if self.number.is_empty() {
            return Err("Eine Raumnummer eingeben.".into());
        }
        if !(0.0..=1.0e8).contains(&self.target) || !(-1000.0..=1000.).contains(&self.offset) {
            return Err("Sollfläche und Höhenbezug prüfen.".into());
        }
        Ok(())
    }

    pub fn label(&self) -> String {
        if self.name.is_empty() {
            self.number.clone()
        } else {
            format!("{} · {}", self.number, self.name)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Linked,
    Review,
    Archived,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    /// Dieser Schlüssel bleibt beim Umbenennen und nach bestätigter Zuordnung erhalten.
    key: String,
    /// Geschoss und beteiligte Wände mit dauerhaften Projektkennungen.
    slot: String,
    ix: usize,
    info: Info,
    state: Status,
    last_area: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomBook {
    records: Vec<Record>,
}

fn plan<'a>(d: &'a Doc, b: &'a Book, ix: usize) -> Option<&'a Doc> {
    if let Some(h) = &b.house {
        h.levels.get(ix).map(|_| h.doc(d, ix))
    } else {
        (ix == 0).then_some(d)
    }
}
fn levels(b: &Book) -> usize {
    b.house.as_ref().map_or(1, |h| h.levels.len())
}
fn keypart(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32768
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-~/".contains(&c))
        && s.starts_with("room/")
        && s.split('/').count() == 4
}

impl RoomBook {
    /// ENE-01, KUE-01: Der Raum hat einen Eintrag und steht im Modell.
    pub(crate) fn im_modell(&self, key: &str) -> bool {
        self.records.iter().any(|r| r.key == key && r.state == Status::Linked)
    }
    /// BIM-38: Der Raum verschwindet mit seinem Wintergarten.
    pub(crate) fn vergessen(&mut self, key: &str) {
        self.records.retain(|r| r.key != key);
    }
    /// Nur für den synthetischen H1-Entwurf mit übereinstimmenden Grundrissen.
    pub(crate) fn h1_levels(d:&Doc,b:&Book)->Result<Self,String>{
        let all=places(d,b);
        let mut next=b.rooms.clone();
        let mut numbers=[0;3];
        for r in all.iter().filter(|r|r.ix!=1 && r.room.innen && !r.stamp.custom){
            let ground=all.iter().find(|g|g.ix==1 && g.stamp.custom &&
                same_outline(&g.room,&r.room)).ok_or("Etagenbezug im H1-Raumbuch fehlt.")?;
            let (name,usage,finish)=match (r.ix,ground.stamp.info.name.as_str()){
                (0,"Schlafen 1")=>("Werkstatt","Hobby","Beton"),
                (0,"Schlafen 2")=>("Vorrat","Lagerraum","Beton"),
                (0,"Bad")=>("Waschküche","Hauswirtschaft","Feinsteinzeug"),
                (0,"Flur")=>("Kellerflur","Flur","Beton"),
                (0,"Wohnen")=>("Hobbyraum","Werkstatt","Beton"),
                (0,"Küche")=>("Lagerraum","Vorrat","Beton"),
                (2,"Schlafen 1")=>("Kind West","Kind","Eichenparkett"),
                (2,"Schlafen 2")=>("Kind Ost","Kind","Eichenparkett"),
                (2,"Bad")=>("Familienbad","Bad","Feinsteinzeug"),
                (2,"Flur")=>("Flur OG","Flur","Eichenparkett"),
                (2,"Wohnen")=>("Bibliothek","Lesen","Eichenparkett"),
                (2,"Küche")=>("Arbeitszimmer","Büro","Eichenparkett"),
                _=>return Err(format!("H1 · Unbekannter Raum {}",ground.stamp.info.name)),
            };
            numbers[r.ix]+=1;
            next.records.push(Record{ix:r.ix,slot:r.stamp.slot.clone(),key:r.stamp.key.clone(),
                state:Status::Linked,last_area:r.room.flaeche,info:Info{
                number:format!("{}.{:02}",if r.ix==0{"U"}else{"O"},numbers[r.ix]),
                name:name.into(),usage:usage.into(),finish:finish.into(),..Default::default()}});
        }
        next.validate(d,b)?;
        Ok(next)
    }
    pub(crate) fn kitchen_finishes(&mut self, ix: usize) {
        for r in &mut self.records {
            if r.ix != ix || r.state != Status::Linked || !r.info.finish.is_empty() {
                continue;
            }
            r.info.finish = match r.info.name.as_str() {
                "Küche" | "Bad" => "Feinsteinzeug",
                "Wohnen" | "Schlafen 1" | "Schlafen 2" => "Eichenparkett",
                "Flur" => "Naturstein",
                _ => continue,
            }.into();
        }
    }
    /// Für die lokale Zielsuche nur aktuell zugeordnete Raumeinträge liefern.
    pub(crate) fn linked_labels(&self) -> impl Iterator<Item = (usize, &str, &Info)> {
        self.records.iter().filter(|r| r.state == Status::Linked)
            .map(|r| (r.ix, r.key.as_str(), &r.info))
    }

    pub(crate) fn reorder_levels(&mut self, positions: &[Option<usize>]) -> usize {
        let mut count = 0;
        for r in &mut self.records {
            if r.state != Status::Linked {
                continue;
            }
            match positions.get(r.ix).copied().flatten() {
                Some(ix) => {
                    count += usize::from(r.ix != ix);
                    r.ix = ix;
                }
                None => {
                    r.state = Status::Review;
                    count += 1;
                }
            }
        }
        count
    }
    pub(crate) fn named_rooms(&self) -> impl Iterator<Item = (usize, &str, String)> {
        self.records
            .iter()
            .filter(|r| r.state == Status::Linked)
            .map(|r| (r.ix, r.key.as_str(), r.info.label()))
    }
    pub(crate) fn apply_brief(&mut self, targets: &[(String, f64)]) {
        for room in &mut self.records {
            if let Some((_, area)) = targets.iter().find(|(name, _)| name == &room.info.name) {
                room.info.target = *area;
            }
        }
    }
    pub(crate) fn from_labels(d:&Doc,b:&Book,labels:&[(Pt,String)])->Result<Self,String>{
        let rooms=raeume::im_modell(d,b);
        if rooms.is_empty(){return Err("Kein geschlossener Raum erkannt.".into())}
        let stamps=stamps(b,0,&rooms);
        let mut book=Self::default();
        for (pt,name) in labels{
            let i=rooms.iter().position(|r|crate::gelaende::contains_path(&r.punkte,&[*pt]))
                .ok_or_else(||format!("Raumname „{name}“ liegt außerhalb eines Raums."))?;
            let s=&stamps[i];
            if name.trim().is_empty()||book.records.iter().any(|r|r.key==s.key){
                return Err("Raum fehlt oder ist doppelt benannt.".into());
            }
            book.records.push(Record{ix:0,slot:s.slot.clone(),key:s.key.clone(),state:Status::Linked,
                last_area:rooms[i].flaeche,info:Info{name:name.clone(),..s.info.clone()}});
        }
        book.validate(d,b)?;
        Ok(book)
    }
    pub(crate) fn residence(d: &Doc, b: &Book) -> Result<Self, String> {
        let mut sample = RoomBook::default();
        let mut numbers = [0; 3];
        for r in places(d, b) {
            let p = r.room.mitte;
            let (name, usage, finish, target) = if r.ix == 0 {
                let name = if p.y < 3.25 && p.x >= 5.6 {
                    "Technik"
                } else if p.y < 3.25 {
                    "Werkstatt"
                } else if p.x < 3.6 {
                    "Vorrat"
                } else if p.x < 7.2 {
                    "Hauswirtschaft"
                } else {
                    "Kellerflur"
                };
                (name, "Nebenfläche", "Beton", 0.)
            } else if r.ix == 1 && p.x < 0. {
                ("Garage", "Nebenfläche", "Beton", 20.)
            } else if p.x > 12. {
                ("Wintergarten", "Aufenthalt", "Naturstein", 22.)
            } else if p.y < 3.25 && p.x < 5.6 {
                (
                    if r.ix == 1 { "Arbeitszimmer" } else { "Eltern" },
                    "Wohnen",
                    "Parkett",
                    16.,
                )
            } else if p.y < 3.25 && p.x < 8. {
                ("Bad", "Sanitär", "Feinsteinzeug", 6.)
            } else if p.y > 4.75 && p.x < 7.2 {
                let name = match (r.ix, p.x < 3.6) {
                    (1, true) => "Gäste",
                    (1, false) => "Bibliothek",
                    (_, true) => "Kind West",
                    _ => "Kind Ost",
                };
                (name, "Wohnen", "Kork", 10.)
            } else if r.ix == 1 {
                ("Wohnen und Essen", "Wohnen", "Parkett", 32.)
            } else {
                ("Galerie", "Aufenthalt", "Parkett", 29.)
            };
            numbers[r.ix] += 1;
            sample.records.push(Record {
                ix: r.ix,
                slot: r.stamp.slot,
                key: r.stamp.key,
                state: Status::Linked,
                last_area: r.room.flaeche,
                info: Info {
                    number: format!("{}.{:02}", ["U", "E", "O"][r.ix], numbers[r.ix]),
                    name: name.into(),
                    usage: usage.into(),
                    finish: finish.into(),
                    offset: 0.,
                    target,
                },
            });
        }
        sample.validate(d, b)?;
        Ok(sample)
    }
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
    /// BIM-40: Raumbuch eines gespiegelten Hauses. Die Wände behalten ihre
    /// Kennungen, ihre Reihenfolge um den Raum ändert sich. Ein Raum ohne
    /// eindeutiges Gegenstück steht zur Zuordnung an.
    pub(crate) fn umgezogen(&self, alt: (&Doc, &Book), neu: (&Doc, &Book), punkt: impl Fn(Pt) -> Pt) -> Self {
        type Stelle = (String, Vec<u32>, Pt);
        let lesen = |(d, b): (&Doc, &Book), ix: usize| -> Vec<Stelle> {
            let Some(p) = plan(d, b, ix) else { return Vec::new() };
            let rooms = raeume::mit_oeffnung(p, b.house.as_ref(), ix);
            let slots = slots(b, ix, &rooms);
            let stelle = |(s, r): (String, Raum)| {
                let mut w = r.waende.clone();
                w.sort_unstable();
                (s, w, r.mitte)
            };
            slots.into_iter().zip(rooms).map(stelle).collect()
        };
        let mut je: HashMap<usize, (Vec<Stelle>, Vec<Stelle>)> = HashMap::new();
        let mut out = self.clone();
        for r in out.records.iter_mut().filter(|r| r.state == Status::Linked) {
            let (vorher, nachher) = je.entry(r.ix).or_insert_with(|| (lesen(alt, r.ix), lesen(neu, r.ix)));
            let ziel = vorher.iter().find(|s| s.0 == r.slot).and_then(|(_, w, m)| {
                let m = punkt(*m);
                let gleich = nachher.iter().filter(|s| s.1 == *w);
                gleich.min_by(|x, y| x.2.dist(m).total_cmp(&y.2.dist(m)))
            });
            match ziel {
                Some(s) => r.slot.clone_from(&s.0),
                None => r.state = Status::Review,
            }
        }
        out
    }
    pub fn pending(&self) -> usize {
        self.records
            .iter()
            .filter(|r| r.state == Status::Review)
            .count()
    }
    pub fn validate(&self, d: &Doc, b: &Book) -> Result<(), String> {
        if self.is_empty() {
            return Ok(());
        }
        if self.records.len() > 20_000 {
            return Err("Das Raumbuch enthält mehr als 20.000 Einträge.".into());
        }
        let mut keys = HashSet::new();
        let mut numbers = HashSet::new();
        let mut links = HashSet::new();
        let mut used = HashSet::new();
        for r in &self.records {
            r.info.check()?;
            if r.ix >= crate::gebaeude::MAX_LEVELS
                || !keypart(&r.key)
                || !keypart(&r.slot)
                || !keys.insert(&r.key)
                || !(0.0..=4.1e10).contains(&r.last_area)
            {
                return Err(format!(
                    "Raum {} hat einen ungültigen oder doppelten Bezug.",
                    r.info.number
                ));
            }
            if r.state != Status::Linked {
                continue;
            }
            used.insert(r.ix);
            if !links.insert((r.ix, r.slot.clone())) {
                return Err("Eine Kontur ist mehrfach belegt.".into());
            }
            if !numbers.insert((r.ix, r.info.number.to_lowercase())) {
                return Err(format!(
                    "{} ist im {} bereits vergeben.",
                    r.info.number,
                    b.level_name(r.ix)
                ));
            }
        }
        for ix in used {
            let floor = plan(d, b, ix).ok_or("Das Geschoss eines Raumstempels fehlt.")?;
            for slot in slots(b, ix, &raeume::erkennen(floor)) {
                links.remove(&(ix, slot));
            }
        }
        if !links.is_empty() {
            return Err("Ein Raumstempel verweist auf eine nicht vorhandene Kontur.".into());
        }
        Ok(())
    }
}

/// Gleiche Schlüssel wie beim bisherigen IFC-Export für unbenannte Räume.
fn slots(b: &Book, ix: usize, rooms: &[Raum]) -> Vec<String> {
    let storey = b.identity.part("storey", ix);
    let mut used = HashMap::<String, usize>::new();
    rooms
        .iter()
        .map(|r| {
            let boundary = r
                .waende
                .iter()
                .map(|id| b.identity.part("item", id))
                .collect::<Vec<_>>()
                .join("-");
            let duplicate = used.entry(boundary.clone()).or_default();
            *duplicate += 1;
            format!("room/{storey}/{boundary}/{duplicate}")
        })
        .collect()
}

#[derive(Clone, Debug)]
pub(crate) struct Stamp {
    pub key: String,
    pub info: Info,
    pub custom: bool,
    slot: String,
    index: Option<usize>,
}

/// Einheitliche Stempel für Grundriss, PDF, Listen und IFC. Ein geparkter
/// Schlüssel darf nie unbemerkt an einen neu entstandenen Raum wandern.
pub(crate) fn stamps(b: &Book, ix: usize, rooms: &[Raum]) -> Vec<Stamp> {
    let mut taken = HashSet::new();
    let mut owners = HashMap::new();
    let mut numbers = HashSet::new();
    for (idx, r) in b.rooms.records.iter().enumerate() {
        taken.insert(r.key.as_str());
        if r.state == Status::Linked && r.ix == ix {
            owners.insert(r.slot.as_str(), (idx, r));
            numbers.insert(r.info.number.to_lowercase());
        }
    }
    let mut spare = rooms.len() + 1;
    slots(b, ix, rooms)
        .into_iter()
        .enumerate()
        .map(|(i, slot)| {
            if let Some(&(idx, r)) = owners.get(slot.as_str()) {
                return Stamp {
                    key: r.key.clone(),
                    slot,
                    info: r.info.clone(),
                    custom: true,
                    index: Some(idx),
                };
            }
            let mut key = slot.clone();
            let mut suffix = 1;
            while taken.contains(key.as_str()) {
                suffix += 1;
                key = format!("{slot}~{suffix}")
            }
            let mut number = format!("R {:02}", i + 1);
            while !numbers.insert(number.to_lowercase()) {
                number = format!("R {spare:02}");
                spare += 1;
            }
            Stamp {
                key,
                slot,
                info: Info {
                    number,
                    ..Default::default()
                },
                custom: false,
                index: None,
            }
        })
        .collect()
}

fn on_edge(p: Pt, poly: &[Pt]) -> bool {
    poly.iter()
        .zip(poly.iter().cycle().skip(1))
        .any(|(&a, &b)| {
            let d = b - a;
            let len = d.x * d.x + d.y * d.y;
            let t = if len > 1e-14 {
                ((p.x - a.x) * d.x + (p.y - a.y) * d.y) / len
            } else {
                0.
            };
            p.dist(a + d * t.clamp(0., 1.)) < 1e-6
        })
}
fn same_outline(a: &Raum, b: &Raum) -> bool {
    a.innen == b.innen
        && (platte::flaeche(&a.punkte) - platte::flaeche(&b.punkte)).abs() < 1e-5
        && a.punkte.iter().all(|p| on_edge(*p, &b.punkte))
        && b.punkte.iter().all(|p| on_edge(*p, &a.punkte))
}

/// Bei einer verschobenen Wand bleiben die Kennungen erhalten. Eine in
/// Teilstücke zerlegte Wand darf ihren Bezug bei identischer Kontur behalten.
/// Bei unklarer Teilung oder Zusammenlegung entscheiden die Planenden.
pub fn reconcile(prev: &Doc, base: &Book, d: &Doc, b: &mut Book) {
    if b.rooms.is_empty() {
        return;
    }
    let floors: std::collections::BTreeSet<_> = b
        .rooms
        .records
        .iter()
        .filter(|r| r.state == Status::Linked)
        .map(|r| r.ix)
        .collect();
    for ix in floors {
        let now = plan(d, b, ix);
        let before = plan(prev, base, ix);
        let Some(now) = now else {
            for r in b
                .rooms
                .records
                .iter_mut()
                .filter(|r| r.ix == ix && r.state == Status::Linked)
            {
                r.state = Status::Review;
            }
            continue;
        };
        // Geometrie, Kennungen, Treppenlöcher und zugeordnete Datensätze
        // gehören zusammen. Ein identischer Grundriss allein genügt nicht.
        let loecher = |book: &Book| book.house.as_ref().map_or(vec![], |h| h.loecher(ix));
        let linked = |r: &&Record| r.ix == ix && r.state == Status::Linked;
        let zuege = |book: &Book| crate::schornstein::oeffnung::im_geschoss(book, ix); // BIM-47
        if before == Some(now)
            && loecher(base) == loecher(b)
            && zuege(base) == zuege(b)
            && base.volumes.forms == b.volumes.forms // BIM-48
            && base
                .rooms
                .records
                .iter()
                .filter(linked)
                .eq(b.rooms.records.iter().filter(linked))
            && (base.identity == b.identity
                || (base.identity.part("storey", ix) == b.identity.part("storey", ix)
                    && now
                        .items
                        .iter()
                        .filter(|v| v.kind == crate::kern::Kind::Wall)
                        .all(|v| {
                            base.identity.part("item", v.id) == b.identity.part("item", v.id)
                        })))
        {
            continue;
        }
        let rooms = raeume::im_projekt(now, b, ix);
        let new_slots = slots(b, ix, &rooms);
        let positions: HashMap<&str, usize> = new_slots
            .iter()
            .enumerate()
            .map(|(i, k)| (k.as_str(), i))
            .collect();
        let mut assigned = HashSet::new();
        let mut lost = Vec::new();
        for (idx, r) in b.rooms.records.iter_mut().enumerate() {
            if r.state != Status::Linked || r.ix != ix {
                continue;
            }
            if let Some(&n) = positions.get(r.slot.as_str()) {
                r.last_area = rooms[n].flaeche;
                assigned.insert(n);
            } else {
                r.state = Status::Review;
                lost.push(idx);
            }
        }
        if lost.is_empty() || b.identity.part("storey", ix) != base.identity.part("storey", ix) {
            continue;
        }
        let Some(before) = before else { continue };
        let old = raeume::im_modell(before, base); // BIM-48
        let old_slots = slots(base, ix, &old);
        let previous: HashMap<&str, usize> = old_slots
            .iter()
            .enumerate()
            .map(|(i, k)| (k.as_str(), i))
            .collect();
        // Ein Ersatzraum muss mindestens eine echte Wandkennung behalten.
        let mut alongside = HashMap::<u32, Vec<usize>>::new();
        for (j, room) in rooms.iter().enumerate() {
            if !assigned.contains(&j) {
                for &id in &room.waende {
                    alongside.entry(id).or_default().push(j);
                }
            }
        }
        for idx in lost {
            let r = &mut b.rooms.records[idx];
            let Some(&pos) = previous.get(r.slot.as_str()) else {
                continue;
            };
            let a = &old[pos];
            let mut nearby = Vec::new();
            for id in &a.waende {
                if let Some(cells) = alongside.get(id) {
                    if base.identity.part("item", id) == b.identity.part("item", id) {
                        nearby.extend_from_slice(cells);
                    }
                }
            }
            nearby.sort_unstable();
            nearby.dedup();
            let mut candidates = nearby
                .into_iter()
                .filter(|j| !assigned.contains(j) && same_outline(a, &rooms[*j]));
            let Some(j) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some() {
                continue;
            }
            r.slot = new_slots[j].clone();
            r.last_area = rooms[j].flaeche;
            r.state = Status::Linked;
            assigned.insert(j);
        }
    }
}

#[derive(Clone)]
struct Place {
    ix: usize,
    room: Raum,
    stamp: Stamp,
}
fn places(d: &Doc, b: &Book) -> Vec<Place> {
    (0..levels(b)).flat_map(|ix| places_auf(d, b, ix)).collect()
}
/// Räume eines einzelnen Geschosses mit ihren Stempeln.
fn places_auf(d: &Doc, b: &Book, ix: usize) -> Vec<Place> {
    let Some(source) = plan(d, b, ix) else {
        return Vec::new();
    };
    let rooms = raeume::im_projekt(source, b, ix);
    let stamps = stamps(b, ix, &rooms);
    stamps
        .into_iter()
        .zip(rooms)
        .map(|(stamp, room)| Place { ix, room, stamp })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Current(usize),
    Prior(usize),
}

#[derive(Default)]
pub struct RoomUI {
    pub open: bool,
    search: String,
    floor: Option<usize>,
    selected: Option<Choice>,
    previous: Info,
    fields: Info,
    target: Option<usize>,
    rows: Vec<Place>,
    list: Option<RoomList>,
    expanded: bool,
    free: Vec<usize>,
    review_count: usize,
    error: String,
    base: Option<(Doc, Book)>,
}

impl RoomUI {
    pub fn pending(&self) -> bool {
        self.open && (self.fields != self.previous || self.target.is_some())
    }
    fn select(&mut self, choice: Choice, b: &Book) {
        if self.pending() && self.selected != Some(choice) {
            self.error = "Erst übernehmen oder die Eingaben zurücksetzen.".into();
            return;
        }
        if self.selected == Some(choice) {
            return;
        }
        self.selected = Some(choice);
        self.target = None;
        self.error.clear();
        self.fields = match choice {
            Choice::Current(n) => self.rows[n].stamp.info.clone(),
            Choice::Prior(n) => b.rooms.records[n].info.clone(),
        };
        self.previous = self.fields.clone();
    }
    fn show(&mut self, d: &Doc, b: &Book, requested: Option<Choice>) {
        self.open = true;
        self.base = Some((d.clone(), b.clone()));
        self.rows = places(d, b);
        self.list = None;
        self.free = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| (!r.stamp.custom).then_some(i))
            .collect();
        self.review_count = b.rooms.pending();
        self.selected = None;
        self.fields = Info::default();
        self.previous = Info::default();
        self.target = None;
        let first = requested
            .or_else(|| {
                b.rooms
                    .records
                    .iter()
                    .position(|r| r.state == Status::Review)
                    .map(Choice::Prior)
            })
            .or_else(|| {
                self.rows
                    .iter()
                    .position(|r| r.ix == b.index())
                    .map(Choice::Current)
            })
            .or_else(|| (!self.rows.is_empty()).then_some(Choice::Current(0)));
        if let Some(item) = first {
            self.select(item, b)
        }
    }
    /// Die Eingaben als Fachauftrag, wie ihn auch der KI-Agent sendet.
    fn auftrag(&self, d: &Doc, b: &Book, archive: bool) -> Result<Auftrag, String> {
        if !self
            .base
            .as_ref()
            .is_some_and(|(prev, base)| base.equivalent(prev, b, d))
        {
            return Err("Das Projekt wurde inzwischen geändert. Raumbuch neu öffnen.".into());
        }
        let (target, bisher) = match self.selected.ok_or("Bitte einen Raum wählen.")? {
            Choice::Current(i) => (i, None),
            Choice::Prior(i) => {
                let schluessel = b.rooms.records[i].key.clone();
                if archive {
                    return Ok(Auftrag::Ablegen { schluessel });
                }
                let ziel = self
                    .target
                    .ok_or("Einen Raum für die bisherigen Daten wählen.")?;
                (ziel, Some(schluessel))
            }
        };
        let place = &self.rows[target];
        let i = &self.fields;
        Ok(Auftrag::Benennen {
            raeume: vec![Angabe {
                bisher,
                nummer: Some(i.number.clone()),
                name: Some(i.name.clone()),
                nutzung: Some(i.usage.clone()),
                sollflaeche: Some(i.target),
                hoehenbezug: Some(i.offset),
                bodenbelag: Some(i.finish.clone()),
                ..Angabe::neu(place.ix, Bezug::Schluessel(place.stamp.key.clone()))
            }],
        })
    }
    #[cfg(test)]
    fn update(&self, d: &Doc, b: &Book, archive: bool) -> Result<Book, String> {
        let mut next = b.clone();
        next.rooms = self.auftrag(d, b, archive)?.anwenden(d, b)?.0;
        Ok(next)
    }
}

fn area(v: f64) -> String {
    format!("{v:.2} m²").replace('.', ",")
}

#[cfg(test)]
fn matches(search: &str, info: &Info, ix: usize) -> bool {
    room_search(search, info, &name(ix))
}
fn room_search(search: &str, info: &Info, level: &str) -> bool {
    if search.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {} {} {}",
        level, info.number, info.name, info.usage, info.finish
    )
    .to_lowercase();
    search
        .split_whitespace()
        .all(|word| haystack.contains(word))
}

fn row(ui: &mut Ui, selected: bool, label: &str, sub: &str, measure: &str, warning: bool) -> bool {
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    if ui.is_rect_visible(r) {
        let p = ui.painter();
        let fill = if selected {
            SOFT
        } else if response.hovered() {
            PAPER
        } else {
            WHITE
        };
        p.rect_filled(r, 5, fill);
        if selected {
            p.rect_filled(
                Rect::from_min_size(r.min + vec2(0., 6.), vec2(3., 34.)),
                2,
                TEAL,
            );
        }
        let text = p.with_clip_rect(
            Rect::from_min_max(r.min, r.max - vec2(100., 0.)).intersect(p.clip_rect()),
        );
        text.text(
            r.min + vec2(11., 5.),
            Align2::LEFT_TOP,
            label,
            sem(13.),
            if selected { TEAL } else { INK },
        );
        text.text(
            r.left_bottom() + vec2(11., -5.),
            Align2::LEFT_BOTTOM,
            sub,
            FontId::proportional(11.5),
            SUB,
        );
        p.text(
            r.right_center() - vec2(10., 0.),
            Align2::RIGHT_CENTER,
            measure,
            sem(12.5),
            if warning { RED } else { INK },
        );
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(format!("{label}   ·   {sub}"))
        .clicked()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Review,
    Floor(usize),
    Empty,
    Stamp(Choice),
    Archive(usize),
}
struct RoomList {
    search: String,
    floor: Option<usize>,
    expanded: bool,
    entries: Vec<Line>,
    count: usize,
    net: f64,
}
impl RoomList {
    fn new(s: &RoomUI, b: &Book) -> Self {
        let search = s.search.trim().to_lowercase();
        let visible = |v: &Info, ix| {
            s.floor.is_none_or(|f| f == ix) && room_search(&search, v, &b.level_name(ix))
        };
        let mut entries = Vec::new();
        let mut archives = Vec::new();
        for (i, v) in b.rooms.records.iter().enumerate() {
            if v.state == Status::Linked || !visible(&v.info, v.ix) {
                continue;
            }
            let entry = Line::Stamp(Choice::Prior(i));
            if v.state == Status::Archived {
                archives.push(entry)
            } else {
                if entries.is_empty() {
                    entries.push(Line::Review);
                }
                entries.push(entry);
            }
        }
        let mut last = None;
        let mut net = 0.;
        let mut count = 0;
        for (i, r) in s.rows.iter().enumerate() {
            if !visible(&r.stamp.info, r.ix) {
                continue;
            }
            if last != Some(r.ix) {
                entries.push(Line::Floor(r.ix));
                last = Some(r.ix);
            }
            entries.push(Line::Stamp(Choice::Current(i)));
            net += r.room.flaeche;
            count += 1;
        }
        if count == 0 {
            entries.push(Line::Empty);
        }
        if !archives.is_empty() {
            entries.push(Line::Archive(archives.len()));
            if s.expanded {
                entries.extend(archives);
            }
        }
        Self {
            search: s.search.clone(),
            floor: s.floor,
            expanded: s.expanded,
            entries,
            count,
            net,
        }
    }
}
const ROW_HEIGHT: f32 = 46.;
fn room_list(ui: &mut Ui, s: &mut RoomUI, b: &Book, height: f32) {
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut s.search)
                .hint_text("Nummer, Name, Nutzung, Belag …")
                .desired_width((ui.available_width() - 122.).max(122.)),
        );
        ComboBox::from_id_salt("raumbuch_ebenen")
            .width(97.)
            .selected_text(s.floor.map_or_else(|| "Alle Ebenen".to_string(), name))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut s.floor, None, "Alle Ebenen");
                for ix in 0..levels(b) {
                    ui.selectable_value(&mut s.floor, Some(ix), b.level_name(ix));
                }
            });
    });
    let mut list = ScrollArea::vertical()
        .id_salt("raumbuch_liste")
        .auto_shrink([false, false])
        .max_height(height - 70.);
    let filter = s
        .list
        .as_ref()
        .is_none_or(|l| l.search != s.search || l.floor != s.floor);
    if filter || s.list.as_ref().is_none_or(|l| l.expanded != s.expanded) {
        let updated = RoomList::new(s, b);
        if filter {
            let selected = s
                .selected
                .and_then(|id| updated.entries.iter().position(|v| *v == Line::Stamp(id)));
            let offset = selected.unwrap_or(0).saturating_sub(1) as f32 * (ROW_HEIGHT + 2.);
            list = list.vertical_scroll_offset(offset);
        }
        s.list = Some(updated);
    }
    let data = s.list.as_ref().unwrap();
    let mut go = None;
    let mut toggle = false;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        list.show_rows(ui, ROW_HEIGHT, data.entries.len(), |ui, range| {
            for n in range {
                let line = data.entries[n];
                match line {
                    Line::Stamp(id) => {
                        let clicked = match id {
                            Choice::Prior(idx) => {
                                let v = &b.rooms.records[idx];
                                row(
                                    ui,
                                    s.selected == Some(id),
                                    &v.info.label(),
                                    &format!(
                                        "Früher {}   ·   {}",
                                        b.level_name(v.ix),
                                        v.info.usage
                                    ),
                                    &area(v.last_area),
                                    v.state == Status::Review,
                                )
                            }
                            Choice::Current(idx) => {
                                let r = &s.rows[idx];
                                let info = &r.stamp.info;
                                let sub = if !r.room.innen {
                                    "Achsfläche".to_owned()
                                } else if info.usage.is_empty() && info.finish.is_empty() {
                                    if r.stamp.custom {
                                        "Innenkante".into()
                                    } else {
                                        "Name und Nutzung ergänzen".into()
                                    }
                                } else {
                                    [info.usage.as_str(), info.finish.as_str()]
                                        .into_iter()
                                        .filter(|t| !t.is_empty())
                                        .collect::<Vec<_>>()
                                        .join("   ·   ")
                                };

                                row(
                                    ui,
                                    s.selected == Some(id),
                                    &info.label(),
                                    &sub,
                                    &area(r.room.flaeche),
                                    r.room.flaeche + 1e-8 < info.target,
                                )
                            }
                        };
                        if clicked {
                            go = Some(id);
                        }
                    }
                    Line::Archive(count) => {
                        let text = format!(
                            "{}  Abgelegte Stempel   ·   {count}",
                            if s.expanded { "−" } else { "+" }
                        );
                        toggle = ui
                            .add_sized(
                                [ui.available_width(), ROW_HEIGHT],
                                Button::new(bold(text, 13.).color(INK)).fill(PAPER),
                            )
                            .clicked();
                    }
                    other => {
                        let label = match other {
                            Line::Review => bold("Zuordnung prüfen", 13.).color(RED),
                            Line::Floor(ix) => bold(b.level_name(ix), 12.).color(TEAL),
                            _ => txt(if s.rows.is_empty() {
                                "Im Grundriss zuerst einen Raum mit geschlossenen Wänden zeichnen."
                            } else {
                                "Keine passenden Räume."
                            }),
                        };
                        ui.add_sized([ui.available_width(), ROW_HEIGHT], Label::new(label).wrap());
                    }
                }
            }
        });
    });
    ui.separator();
    ui.label(
        bold(
            format!("{} Räume   ·   {} nach Filter", data.count, area(data.net)),
            13.,
        )
        .color(TEAL),
    );
    if toggle {
        s.expanded = !s.expanded;
    }
    if let Some(item) = go {
        s.select(item, b)
    }
}

fn preview(ui: &mut Ui, doc: &Doc, b: &Book, place: &Place, height: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 6, PAPER);
    let mut bounds = Rect::NOTHING;
    let mut layout = Doc::default();
    let xy = |pt: Pt| vec2(pt.x as f32, pt.y as f32);
    for wall in doc
        .items
        .iter()
        .filter(|v| v.kind == crate::kern::Kind::Wall || v.kind.is_opening())
    {
        bounds.extend_with(xy(wall.a).to_pos2());
        bounds.extend_with(xy(wall.b).to_pos2());
        layout.items.push(wall.clone());
    }
    if !bounds.is_finite() {
        return;
    }
    let scale = ((r.height() - 17.) / bounds.height().max(0.1))
        .min((r.width() * 0.55) / bounds.width().max(0.1));
    let o = r.left_center() + vec2(r.width() * 0.30, 0.) - bounds.center().to_vec2() * scale;
    let map = |q| o + xy(q) * scale;
    crate::planbild::draw(&p, &layout, o, scale, None, &[], None);
    let ring = &place.room.punkte;
    let mut loecher = b.house.as_ref().map_or(vec![], |h| h.loecher(place.ix));
    loecher.retain(|&(lo, hi)| platte::loch_ok(ring, lo, hi).is_ok());
    let triangles = platte::mit_loechern(ring, &loecher);
    for t in triangles {
        p.add(Shape::convex_polygon(
            t.map(map).to_vec(),
            TEAL.gamma_multiply(0.52),
            Stroke::NONE,
        ));
    }
    p.add(Shape::closed_line(
        ring.iter().copied().map(map).collect(),
        Stroke::new(1.7f32, TEAL),
    ));
    let at = r.left_center() + vec2(r.width() * 0.64, 0.);
    p.text(
        at - vec2(0., 24.),
        Align2::LEFT_CENTER,
        b.level_name(place.ix),
        sem(12.),
        TEAL,
    );
    p.text(
        at,
        Align2::LEFT_CENTER,
        area(place.room.flaeche),
        sem(18.),
        INK,
    );
    p.text(
        at + vec2(0., 22.),
        Align2::LEFT_CENTER,
        if place.room.innen {
            "Innenkante, netto"
        } else {
            "Achsfläche"
        },
        FontId::proportional(12.),
        SUB,
    );
}

fn text_field(ui: &mut Ui, label: &str, s: &mut String, n: usize) {
    ui.label(txt(label));
    ui.add_sized(
        vec2(ui.available_width(), 27.),
        TextEdit::singleline(s).char_limit(n),
    );
}
fn numeric(
    ui: &mut Ui,
    label: &str,
    n: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    suffix: &str,
) {
    ui.label(txt(label));
    let edit = DragValue::new(n)
        .speed(0.01)
        .range(range)
        .suffix(suffix)
        .max_decimals(3)
        .custom_formatter(|v, _| {
            format!("{v:.3}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ",")
        })
        .custom_parser(|s| {
            s.trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
        });
    ui.add_sized(vec2(ui.available_width(), 27.), edit);
}

fn editor(ui: &mut Ui, s: &mut RoomUI, d: &Doc, b: &Book, height: f32) {
    let Some(choice) = s.selected else {
        ui.label(bold("Noch keine Räume", 17.));
        ui.label(txt(
            "Wähle im Grundriss R und setze zwei gegenüberliegende Ecken.",
        ));
        return;
    };
    ui.spacing_mut().item_spacing.y = 4.;
    let current = match choice {
        Choice::Current(ix) => Some(ix),
        Choice::Prior(ix) => {
            let prior = &b.rooms.records[ix];
            ui.label(
                bold(
                    format!(
                        "{}  ·  zuletzt {}",
                        prior.info.label(),
                        area(prior.last_area)
                    ),
                    13.,
                )
                .color(TEAL),
            );
            ui.label(txt("Die Kontur hat sich geändert. Daten einem freien Raum zuordnen oder für später ablegen."));
            ComboBox::from_id_salt(("raumziel", ix))
                .width(ui.available_width() - 8.)
                .selected_text(s.target.map_or_else(
                    || "Zielraum wählen …".into(),
                    |n| {
                        let r = &s.rows[n];
                        format!(
                            "{} · {} · {}",
                            b.level_name(r.ix),
                            r.stamp.info.number,
                            area(r.room.flaeche)
                        )
                    },
                ))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.target, None, "Noch nicht zuordnen");
                    ScrollArea::vertical()
                        .max_height(160.)
                        .id_salt("freie-ziele")
                        .show_rows(ui, 24., s.free.len(), |ui, range| {
                            for k in range {
                                let n = s.free[k];
                                let r = &s.rows[n];
                                let text = format!(
                                    "{} · {} · {}",
                                    b.level_name(r.ix),
                                    r.stamp.info.number,
                                    area(r.room.flaeche)
                                );
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 24.],
                                        SelectableLabel::new(s.target == Some(n), text),
                                    )
                                    .clicked()
                                {
                                    s.target = Some(n);
                                    ui.close_menu();
                                }
                            }
                        });
                });
            s.target
        }
    };
    if let Some(n) = current {
        let r = &s.rows[n];
        let available = if matches!(choice, Choice::Prior(_)) {
            height - 316.
        } else {
            height - 225.
        };
        if let Some(model) = plan(d, b, r.ix) {
            preview(ui, model, b, r, available.clamp(78., 196.));
        }
    }
    let fields = &mut s.fields;
    ui.columns(2, |cols| {
        text_field(&mut cols[0], "Raumnummer", &mut fields.number, 16);
        text_field(&mut cols[1], "Name", &mut fields.name, 48);
    });
    ui.columns(2, |cols| {
        text_field(&mut cols[0], "Nutzung", &mut fields.usage, 40);
        text_field(&mut cols[1], "Bodenbelag", &mut fields.finish, 48);
    });
    ui.columns(2, |cols| {
        numeric(
            &mut cols[0],
            "Sollfläche · 0 = aus",
            &mut fields.target,
            0.0..=1.0e8,
            " m²",
        );
        numeric(
            &mut cols[1],
            "Höhenbezug ab FFB",
            &mut fields.offset,
            -1000.0..=1000.,
            " m",
        );
    });
    if let Some(n) = current {
        let r = &s.rows[n];
        let z = b.house.as_ref().map_or(0., |h| h.z(r.ix)) + fields.offset;
        let diff = r.room.flaeche - fields.target;
        let state = if fields.target <= 0. {
            "Ohne Sollfläche".into()
        } else if diff < 0. {
            format!("{} unter Soll", area(-diff))
        } else {
            format!("{} über Soll", area(diff))
        };
        ui.label(
            bold(
                format!("{state}   ·   Bezug im Gebäude {}", elevation(z)),
                12.,
            )
            .color(if diff < -1e-7 { RED } else { TEAL }),
        );
    }
}

impl Plan {
    /// Für den synthetischen Erststart „Haus am Hof“, vor dem ersten Bearbeitungsschritt.
    pub fn sample_rooms(&mut self) {
        if !self.book.rooms.is_empty() {
            return;
        }
        let rows = places(&self.doc, &self.book);
        let mut sample = RoomBook::default();
        for r in rows {
            let p = r.room.mitte;
            let (n, title, usage, target, finish) = if p.y < 3.25 && p.x < 5.6 {
                if r.ix == 0 {
                    (1, "Arbeitszimmer", "Arbeiten", 16., "Eichenparkett")
                } else {
                    (1, "Atelier", "Arbeiten", 16., "Linoleum")
                }
            } else if p.y < 3.25 && p.x < 8. {
                (2, "Bad", "Sanitär", 6., "Feinsteinzeug")
            } else if p.y > 4.75 && p.x < 7.2 {
                if r.room.flaeche > 17. {
                    (4, "Schlafzimmer", "Schlafen", 20., "Eichenparkett")
                } else if p.x < 3.6 {
                    (4, "Gästezimmer", "Schlafen", 10., "Eichenparkett")
                } else {
                    (5, "Kinderzimmer", "Wohnen", 11., "Kork")
                }
            } else if r.ix == 0 {
                (3, "Wohnen und Essen", "Wohnen", 32., "Eichenparkett")
            } else {
                (3, "Galerie", "Aufenthalt", 30., "Eichenparkett")
            };
            sample.records.push(Record {
                ix: r.ix,
                slot: r.stamp.slot,
                key: r.stamp.key,
                state: Status::Linked,
                last_area: r.room.flaeche,
                info: Info {
                    number: format!("{}.{n:02}", r.ix),
                    name: title.into(),
                    usage: usage.into(),
                    target,
                    offset: 0.,
                    finish: finish.into(),
                },
            });
        }
        if sample.validate(&self.doc, &self.book).is_ok() {
            self.book.rooms = sample;
            self.ng.stamps = true;
        }
    }

    pub fn open_rooms(&mut self) {
        if self.rooms.open {
            return;
        }
        let mut state = RoomUI::default();
        state.show(&self.doc, &self.book, None);
        *self.rooms = state;
    }
    pub fn rooms_ui(&mut self, c: &Context) {
        let mut s = std::mem::take(&mut self.rooms);
        if !s.open {
            return;
        }
        if s.base.is_none() {
            s.show(&self.doc, &self.book, None);
        }
        let (mut apply, mut archive, mut close, mut reset) = (false, false, false, false);
        let w = crate::bereich::breite(c, 640.);
        let height = crate::bereich::hoehe(c, eframe::egui::Id::new("raumdaten"), 224., 300.);
        let modal=crate::bereich::show(c, eframe::egui::Id::new("raumdaten"),|ui|{
                ui.set_width(w);
                ui.horizontal(|ui|{
                    ui.label(crate::bereich::titel(c, "Raumbuch").color(NAVY));
                    ui.label(txt(format!("{} Räume   ·   {} Ebenen",s.rows.len(),levels(&self.book))));
                    let pending=s.review_count;
                    if pending>0 {ui.label(bold(format!("{pending} Zuordnungen prüfen"),13.).color(RED));}
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        close=crate::bedienung::key(ui,32.,30.,"close","",false,false).on_hover_text("Schließen").clicked();
                    });
                });
                ui.separator();
                ui.columns(2,|cols|{
                    room_list(&mut cols[0],&mut s,&self.book,height);
                    ScrollArea::vertical().id_salt("stempelfelder").max_height(height).auto_shrink([false,false]).show(&mut cols[1],|ui|{
                        ui.push_id(format!("{:?}",s.selected),|ui|editor(ui,&mut s,&self.doc,&self.book,height));
                    });
                });
                ui.separator();
                if s.error.is_empty(){
                    ui.label(txt("Netto nach Abzug der Treppenöffnung. FFB bezeichnet den fertigen Fußboden. Der Höhenbezug verändert keine Bauteile."));
                }else{ui.label(bold(&s.error,12.).color(RED));}
                ui.horizontal(|ui|{
                    if let Some(Choice::Prior(ix))=s.selected {
                        if self.book.rooms.records[ix].state==Status::Review{
                            archive=ui.add_enabled_ui(!s.pending(),|ui|button(ui,156.,"Stempel ablegen",false)).inner.on_hover_text("Die Daten im Raumbuch behalten, ohne einen Raum zu belegen.").clicked();
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        apply=ui.add_enabled_ui(s.pending(),|ui|button(ui,158.,"Übernehmen",true)).inner.clicked();
                        if s.pending(){reset=button(ui,168.,"Eingaben zurücksetzen",false).clicked();}
                        else{close|=button(ui,130.,"Schließen",false).clicked();}
                    });
                });
            });
        if reset {
            s.fields = s.previous.clone();
            s.target = None;
            s.error.clear();
        }
        if close || modal.should_close() {
            if !s.pending() {
                return;
            }
            s.error = "Bitte die Eingaben übernehmen oder zurücksetzen.".into();
        } else if apply || archive {
            let auftrag = s.auftrag(&self.doc, &self.book, archive);
            match auftrag.and_then(|a| a.ausfuehren(self)) {
                Err(error) => s.error = error,
                Ok(_) => {
                    let next = if archive {
                        None
                    } else {
                        s.target.map(Choice::Current).or(s.selected)
                    };
                    s.show(&self.doc, &self.book, next);
                }
            }
        }
        self.rooms = s;
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod auftragstest;
