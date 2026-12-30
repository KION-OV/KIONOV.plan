//! Gemeinsamer Netzgraph. Eine Verbindung bezieht sich auf zwei Anschlüsse,
//! Höhen sind relativ zum Fertigfußboden am jeweiligen Ende.
use crate::{
    app::*,
    ausgabe,
    detail::Book,
    detail_ui::button,
    gebaeude,
    kern::{Doc, Kind, Pt},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
pub(crate) mod analyse;
mod beispiel;
mod rohr;
mod scan;
mod dialog;
mod elektro; // ELT-04
pub(crate) mod schnitt;
mod wand;
pub(crate) use wand::sample_wall_socket;
pub(crate) mod fachmodell;
pub(crate) mod trinkwasser; // SAN-01
pub(crate) mod uebergabe; // LAND-10
pub(crate) mod installation; // PLN-19
pub(crate) mod luftkanal; // LUE-04
mod koordination;
pub(crate) mod raumtyp; // BIM-35
pub(crate) mod fremd; // IFC-10
pub(crate) use koordination::{durchbruch::WallRequest, gesamt, Inquiry};
pub(crate) use koordination::umleitung::{Diversion, RouteUndo};
pub(crate) use koordination::oeffnungen::Crossings;
pub(crate) use koordination::oeffnungen::sample_link;
pub(crate) use koordination::oeffnungen::sample_crossing;
mod listen;
mod betrieb;
mod mengen; // KOS-02
#[cfg(test)]
mod tests;
type Id = u32;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Service {
    #[default]
    Power,
    Supply,
    Extract,
    Transfer,
    Heat,
    Return,
    Cold,
    CoolingReturn,
    Water,
    Drain,
}
use Service::*;
const SYSTEMS: [Service; 10] = [
    Power,
    Supply,
    Extract,
    Transfer,
    Heat,
    Return,
    Cold,
    CoolingReturn,
    Water,
    Drain,
];
impl Service {
    pub(crate) fn scan_rohr(self) -> bool {
        matches!(self, Heat | Return | Cold | CoolingReturn | Water | Drain)
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Power => "Elektro",
            Supply => "Zuluft",
            Extract => "Abluft",
            Transfer => "Überströmung",
            Heat => "Heizung VL",
            Return => "Heizung RL",
            Cold => "Kühlung VL",
            CoolingReturn => "Kühlung RL",
            Water => "Trinkwasser",
            Drain => "Abwasser",
        }
    }
    fn color(self) -> Color32 {
        match self {
            Power => Color32::from_rgb(181, 90, 25),
            Supply | Cold | Water => TEAL,
            Heat | Extract => RED,
            Transfer => Color32::from_rgb(113, 81, 161),
            _ => Color32::from_rgb(54, 91, 157),
        }
    }
    fn unit(self) -> &'static str {
        match self {
            Power => "W",
            Supply | Extract | Transfer => "m³/h",
            _ => "l/h",
        }
    }
    fn size(self) -> [f64; 2] {
        match self {
            Power => [60., 40.],
            Supply | Extract | Transfer => [250., 150.],
            Drain => [100., 100.],
            _ => [25., 25.],
        }
    }
    fn reversed(self) -> bool {
        matches!(self, Extract | Drain | Return | CoolingReturn)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    Source,
    #[default]
    Junction,
    Riser,
    Elbow,
    End,
    Light,
    Socket,
    Switch,
    Load,
    Terminal,
    Tap,
    Open,
}
use Role::*;
impl Role {
    fn label(self) -> &'static str {
        match self {
            Source => "Zentrale",
            Junction => "Abzweig",
            Riser => "Steigzone",
            Elbow => "Bogen",
            End => "Anschluss",
            Light => "Leuchte",
            Socket => "Steckdose",
            Switch => "Schalter",
            Load => "Verbraucher",
            Terminal => "Auslass",
            Tap => "Entnahmestelle",
            Open => "Offenes Ende",
        }
    }
    fn roles(s: Service) -> &'static [Role] {
        match s {
            Power => &[
                Source, Junction, Elbow, Riser, Light, Socket, Switch, Load, Open,
            ],
            Supply | Extract | Transfer => &[Source, Junction, Elbow, Riser, Terminal, Open],
            Water | Drain => &[Source, Junction, Elbow, Riser, Tap, Open],
            _ => &[Source, Junction, Elbow, Riser, End, Open],
        }
    }
    fn demand(self) -> bool {
        matches!(self, Light | Socket | Load | Terminal | Tap | End)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: Id,
    name: String,
    s: Service,
    group: u16,
    role: Role,
    ix: usize,
    level: String,
    p: Pt,
    z: f64,
    load: Option<f64>,
    target: Option<f64>,
    factor: f64,
    /// Übernommene Technikpunkte bleiben an ihre dauerhafte Kennung gebunden.
    anchor: Option<(u32, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wall: Option<wand::Mount>,
}
impl Node {
    fn new(id: Id, s: Service, group: u16, role: Role, ix: usize, b: &Book, p: Pt, z: f64) -> Self {
        Self {
            id,
            name: format!(
                "{} {id}",
                if role == Source && s == Power {
                    "Verteiler"
                } else {
                    role.label()
                }
            ),
            s,
            group,
            role,
            ix,
            level: b.identity.key(&format!("storey/{ix}")),
            p,
            z,
            load: None,
            target: None,
            factor: 1.,
            anchor: None,
            wall: None,
        }
    }
    fn height(&self, b: &Book) -> f64 {
        self.z
            + b.house
                .as_ref()
                .map_or(0., |h| h.z(self.ix.min(h.levels.len() - 1)))
    }
    fn group_name(&self) -> String {
        format!("{} {:02}", self.s.title(), self.group)
    }
    fn level_ok(&self, b: &Book) -> bool {
        self.ix < b.house.as_ref().map_or(1, |h| h.levels.len())
            && self.level == b.identity.key(&format!("storey/{}", self.ix))
    }
    fn control(&self) -> bool {
        matches!(self.role, Junction | Elbow | Riser | Switch)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    id: Id,
    a: Id,
    b: Id,
    size: [f64; 2],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Network {
    counter: u32,
    points: BTreeMap<Id, Node>,
    links: BTreeMap<Id, Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    inquiries: Vec<koordination::Inquiry>,
    #[serde(default, skip_serializing_if="betrieb::Daten::leer")]
    betrieb: betrieb::Daten,
}
#[derive(Default, Debug)]
struct Analysis {
    errors: BTreeMap<Id, Vec<String>>,
    sums: BTreeMap<Id, Amount>,
    children: BTreeMap<Id, Vec<Id>>,
    parent: BTreeMap<Id, Id>,
    rooms: BTreeMap<Id, String>,
    raum_id: BTreeMap<Id, String>,
    roots: Vec<Id>,
    length: f64,
}
#[derive(Clone, Copy, Default, Debug)]
struct Amount {
    load: f64,
    design: f64,
    missing: usize,
}
impl Amount {
    fn add(&mut self, v: Self) {
        self.load += v.load;
        self.design += v.design;
        self.missing += v.missing;
    }
    fn label(self, unit: &str) -> String {
        if self.missing > 0 {
            format!("{:.1} {unit} + {} offen", self.load, self.missing)
        } else {
            format!("{:.1} {unit}", self.load)
        }
    }
}
impl Analysis {
    fn warn(&mut self, id: Id, reason: impl Into<String>) {
        self.errors.entry(id).or_default().push(reason.into());
    }
}
fn inside(p: Pt, poly: &[Pt]) -> bool {
    let mut test = false;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            test = !test;
        }
    }
    test
}
fn floor<'a>(d: &'a Doc, b: &'a Book, ix: usize) -> Option<&'a Doc> {
    if let Some(h) = &b.house {
        (ix < h.levels.len()).then(|| h.doc(d, ix))
    } else {
        (ix == 0).then_some(d)
    }
}
impl Network {
    pub(crate) fn reorder_levels(
        &mut self,
        before: &Book,
        positions: &[Option<usize>],
    ) -> Result<usize, String> {
        let mut count = 0;
        for n in self.points.values_mut() {
            if !n.level_ok(before) {
                continue;
            }
            let next=positions.get(n.ix).copied().flatten().ok_or_else(||format!("Technikpunkt „{}“ gehört zu {}. Zuerst im Leitungsnetz versetzen oder entfernen.",n.name,before.level_name(n.ix)))?;
            count += usize::from(n.ix != next);
            n.ix = next;
        }
        Ok(count)
    }
    pub fn is_empty(&self) -> bool {
        self.counter == 0
            && self.points.is_empty()
            && self.links.is_empty()
            && self.inquiries.is_empty()
            && self.betrieb.leer()
    }
    pub fn validate(&self) -> Result<(), String> {
        koordination::validate(&self.inquiries)?;
        self.betrieb.pruefen()?;
        if self.points.len() > 50000 || self.links.len() > 100000 || self.counter > 1_000_000_000 {
            return Err("Netz zu groß.".into());
        }
        let mut anchors = BTreeSet::new();
        for (&id, n) in &self.points {
            if id == 0
                || id != n.id
                || id > self.counter
                || n.ix >= gebaeude::MAX_LEVELS
                || n.group == 0
                || n.group > 999
                || n.name.trim().is_empty()
                || n.name.chars().count() > 64
                || n.name.chars().any(char::is_control)
                || n.level.len() > 128
                || n.level.is_empty()
                || !Role::roles(n.s).contains(&n.role)
                || n.wall.as_ref().is_some_and(|m| !m.valid(n))
                || ![n.p.x, n.p.y, n.z].iter().all(|v| v.abs() <= 100000.)
                || !(0.0..=1.).contains(&n.factor)
                || [n.load, n.target]
                    .into_iter()
                    .flatten()
                    .any(|v| !(0.0..=1e9).contains(&v))
                || n.anchor.as_ref().is_some_and(|(no, k)| {
                    *no == 0 || k.is_empty() || k.len() > 128 || !anchors.insert(k)
                })
            {
                return Err(format!("Anschluss {id} prüfen."));
            }
        }
        let mut seen = BTreeSet::new();
        for (&id, l) in &self.links {
            let (Some(a), Some(b)) = (self.points.get(&l.a), self.points.get(&l.b)) else {
                return Err(format!("Anschluss für Strecke {id} fehlt."));
            };
            if id == 0
                || id != l.id
                || id > self.counter
                || self.points.contains_key(&id)
                || l.a == l.b
                || a.s != b.s
                || a.group != b.group
                || l.size.iter().any(|v| !(1.0..=10000.).contains(v))
            {
                return Err(format!("Strecke {id} prüfen."));
            }
            if !seen.insert((l.a.min(l.b), l.a.max(l.b))) {
                return Err(format!("Doppelte Verbindung {} und {}.", l.a, l.b));
            }
        }
        Ok(())
    }
    fn add(
        &mut self,
        s: Service,
        group: u16,
        role: Role,
        ix: usize,
        b: &Book,
        p: Pt,
        z: f64,
    ) -> Id {
        self.counter += 1;
        let id = self.counter;
        self.points
            .insert(id, Node::new(id, s, group, role, ix, b, p, z));
        id
    }
    fn connect(&mut self, x: Id, y: Id, b: &Book) -> Result<Id, String> {
        let (Some(a), Some(t)) = (self.points.get(&x), self.points.get(&y)) else {
            return Err("Zwei Punkte wählen.".into());
        };
        if a.s != t.s || a.group != t.group {
            return Err("Zwei Anschlüsse im selben Strang wählen.".into());
        }
        if a.p.dist(t.p).hypot(t.height(b) - a.height(b)) < 0.001 {
            return Err("Die Anschlüsse liegen übereinander.".into());
        }
        if self
            .links
            .values()
            .any(|l| (x == l.a && y == l.b) || (x == l.b && y == l.a))
        {
            return Err(format!("Doppelte Verbindung {x} und {y}."));
        }
        self.counter += 1;
        let id = self.counter;
        let (a, b) = if a.s.reversed() { (y, x) } else { (x, y) };
        self.links.insert(
            id,
            Link {
                id,
                a,
                b,
                size: self.points[&a].s.size(),
            },
        );
        Ok(id)
    }
    fn detach(&mut self, id: Id) {
        self.links.retain(|_, l| l.a != id && l.b != id);
    }
    fn length(&self, l: &Link, b: &Book) -> f64 {
        let (a, t) = (&self.points[&l.a], &self.points[&l.b]);
        a.p.dist(t.p).hypot(t.height(b) - a.height(b))
    }
    fn ends(&self, l: &Link) -> (Id, Id) {
        if self.points[&l.a].s.reversed() {
            (l.b, l.a)
        } else {
            (l.a, l.b)
        }
    }
    fn anchor<'a>(n: &Node, d: &'a Doc, b: &'a Book) -> Option<&'a crate::kern::Item> {
        let (i, key) = n.anchor.as_ref()?;
        if b.identity.key(&format!("item/{i}")) != *key {
            return None;
        }
        find(floor(d, b, n.ix)?, *i).filter(|v| {
            matches!(
                (v.kind, n.s),
                (Kind::Air, Supply | Extract | Transfer) | (Kind::Light, Power)
            )
        })
    }
    pub fn update(&mut self, d: &Doc, b: &Book) -> Result<(), String> {
        let mut positions = BTreeMap::new();
        for n in self.points.values() {
            if let Some(m) = &n.wall {
                positions.insert(n.id, m.position(n, d, b)?);
            }
            if let Some(v) = Self::anchor(n, d, b) {
                positions.insert(n.id, v.a);
            }
        }
        for link in self.links.values() {
            let a = self.points.get(&link.a).ok_or("Leitungsanfang fehlt.")?;
            let b_end = self.points.get(&link.b).ok_or("Leitungsende fehlt.")?;
            let at = |n: &Node| positions.get(&n.id).copied().unwrap_or(n.p);
            if [a,b_end].iter().any(|n| n.wall.is_some() && (n.role == Elbow || n.role == Tap)) {
                wand::check_run(link, [(a, at(a)), (b_end, at(b_end))], d, b)?;
                if a.s == Drain && a.height(b) <= b_end.height(b) {
                    return Err(format!("Abwasserleitung {} ohne Gefälle in Fließrichtung.",link.id));
                }
            }
            if (a.wall.is_some() || b_end.wall.is_some())
                && at(a).dist(at(b_end)).hypot(a.height(b)-b_end.height(b)) < 0.001 {
                return Err(format!("Leitung {} wäre kürzer als 1 mm. Anschlussposition prüfen.",link.id));
            }
        }
        for (id, p) in positions {
            self.points.get_mut(&id).ok_or("Anschluss fehlt.")?.p = p;
        }
        Ok(())
    }
    fn migrate(&mut self, d: &Doc, b: &Book) -> usize {
        let mut count = 0;
        for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
            for item in &floor(d, b, ix).unwrap().items {
                let (s, r) = match item.kind {
                    Kind::Air => (Supply, Terminal),
                    Kind::Light => (Power, Light),
                    _ => continue,
                };
                let key = b.identity.key(&format!("item/{}", item.id));
                if self
                    .points
                    .values()
                    .any(|n| n.anchor.as_ref().is_some_and(|(_, k)| *k == key))
                {
                    continue;
                }
                let info = b.tech.design_data(item.id);
                let id = self.add(s, info.map_or(1, |v| v.0 as u16), r, ix, b, item.a, 2.4);
                let n = self.points.get_mut(&id).unwrap();
                n.anchor = Some((item.id, key));
                n.name = format!("{} {}", r.label(), item.id);
                n.load = info.map(|v| v.1);
                count += 1;
            }
        }
        count
    }
    fn analyze(&self, d: &Doc, b: &Book) -> Analysis {
        let mut q = Analysis::default();
        let mut queue = VecDeque::new();
        let mut rooms = BTreeMap::new();
        for n in self.points.values() {
            if !n.level_ok(b) {
                q.warn(n.id, "Geschoss fehlt.");
                continue;
            }
            if n.anchor.is_some() && Self::anchor(n, d, b).is_none() {
                q.warn(n.id, "Zeichenpunkt fehlt oder wurde ersetzt.");
            }
            if let Some(m) = &n.wall {
                if m.position(n,d,b).is_err() {
                    q.warn(n.id, "Wandbindung prüfen.");
                }
                if let Some(reason)=self.module_problem(n.id,b){
                    q.warn(n.id,reason);
                }
            }
            let places = rooms.entry(n.ix).or_insert_with(|| {
                let areas =
                    crate::raeume::im_haus(floor(d, b, n.ix).unwrap(), b, n.ix);
                crate::raumdaten::stamps(b, n.ix, &areas)
                    .into_iter()
                    .zip(areas)
                    .collect::<Vec<_>>()
            });
            let mut treffer = places.iter().filter(|(_,r)| inside(n.p,&r.punkte));
            if let Some((st, _)) = treffer.next() {
                q.rooms.insert(n.id, st.info.label());
                if treffer.next().is_none() {
                    q.raum_id.insert(n.id,st.key.clone());
                }
            }
            if n.role == Source {
                q.roots.push(n.id);
            }
            if n.role == Open {
                q.warn(n.id, "Offenes Ende.");
            }
            if n.role.demand() && n.load.is_none() {
                q.warn(n.id, "Anschlusswert fehlt.");
            }
            if n.role.demand() && !q.rooms.contains_key(&n.id) {
                q.warn(n.id, "Raumbezug offen.");
            }
        }
        let mut degree = BTreeMap::<Id, usize>::new();
        for l in self.links.values() {
            let (x, y) = self.ends(l);
            let (a, t) = (&self.points[&l.a], &self.points[&l.b]);
            if !a.level_ok(b) || !t.level_ok(b) {
                q.warn(l.id, "Ungültiger Höhenbezug.");
                continue;
            }
            let length = self.length(l, b);
            q.length += length;
            if length < 0.001 {
                q.warn(l.id, "Strecke ohne Länge.")
            }
            if a.s == Drain && a.height(b) <= t.height(b) {
                q.warn(l.id, "Gegengefälle oder waagerechte Abwasserstrecke.")
            }
            if self.points[&y].role == Source
                || matches!(self.points[&x].role, Open | Tap | End | Terminal)
            {
                q.warn(l.id, "Flussrichtung prüfen.");
            }
            q.children.entry(x).or_default().push(y);
            if q.parent.insert(y, x).is_some() {
                q.warn(y, "Mehrere Zuleitungen. Strang prüfen.");
            }
            *degree.entry(x).or_default() += 1;
        }
        for (&id, n) in &self.points {
            let out = degree.get(&id).copied().unwrap_or(0);
            let entry = q.parent.contains_key(&id);
            if !entry && n.role != Source {
                q.warn(id, "Anschluss zur Zentrale fehlt.")
            }
            if out == 0 && (n.control() || n.role == Source) {
                q.warn(id, "Offener Abgang.");
            }
            if out == 0 {
                queue.push_back(id);
            }
            if n.s == Heat || n.s == Cold {
                let partner = if n.s == Heat { Return } else { CoolingReturn };
                if n.role == End
                    && !self.points.values().any(|v| {
                        v.s == partner
                            && v.group == n.group
                            && v.ix == n.ix
                            && v.role == End
                            && v.p.dist(n.p) < 0.5
                    })
                {
                    q.warn(id, "Rücklauf fehlt.");
                }
            }
        }
        while let Some(id) = queue.pop_front() {
            let n = &self.points[&id];
            let mut sum = Amount::default();
            if n.role.demand() {
                match n.load {
                    Some(v) => {
                        sum.load = v;
                        sum.design = v * n.factor;
                    }
                    None => sum.missing = 1,
                }
            }
            for child in q.children.get(&id).into_iter().flatten() {
                if let Some(v) = q.sums.get(child) {
                    sum.add(*v)
                }
            }
            q.sums.insert(id, sum);
            if let Some(parent) = q.parent.get(&id) {
                if let Some(left) = degree.get_mut(parent) {
                    *left = left.saturating_sub(1);
                    if *left == 0 {
                        queue.push_back(*parent);
                    }
                }
            }
        }
        for &id in self.points.keys() {
            if !q.sums.contains_key(&id) {
                q.warn(id, "Ring oder mehrdeutiger Flussweg. Keine Summenfreigabe.");
            }
        }
        q
    }
}
#[derive(Default)]
pub struct Editor {
    coord: koordination::State,
    pub open: bool,
    base: Option<(Doc, Book)>,
    draft: Network,
    view: u8,
    ix: usize,
    s: Service,
    group: u16,
    role: Role,
    selected: Option<Id>,
    previous: Vec<Network>,
    drawing: bool,
    auto_connect: bool,
    z: f64,
    info: String,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.base
            .as_ref()
            .is_some_and(|(_, b)| self.draft != b.network)
    }
    fn remember(&mut self, old: Network) {
        if self.draft != old && self.previous.last() != Some(&old) {
            if self.previous.len() >= 32 {
                self.previous.remove(0);
            }
            self.previous.push(old);
        }
    }
    fn select(&mut self, id: Id) {
        self.selected = Some(id);
        if let Some(n) = self.draft.points.get(&id) {
            self.s = n.s;
            self.group = n.group;
            self.ix = n.ix;
            self.z = n.z;
        }
    }
}
impl Plan {
    pub fn open_network(&mut self) {
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        *self.network = Editor {
            open: true,
            base: Some((self.doc.clone(), self.book.clone())),
            draft: self.book.network.clone(),
            ix: self.book.index(),
            s: Power,
            group: 1,
            role: Source,
            z: 2.4,
            auto_connect: true,
            ..Default::default()
        };
    }
    fn finish_network(&mut self, e: &Editor) -> Result<(), String> {
        if !e
            .base
            .as_ref()
            .is_some_and(|(d, b)| d == &self.doc && b == &self.book)
        {
            return Err("Modell inzwischen geändert. Netz erneut öffnen.".into());
        }
        e.draft.validate()?;
        let mut b = self.book.clone();
        b.network = e.draft.clone();
        self.try_commit_all(self.doc.clone(), b, false)
    }
}
