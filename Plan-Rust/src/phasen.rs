//! Der Bestand ist ein unveränderlicher Ausschnitt des Entwurfs.
//! Wandmengen auf der Achse, Öffnungen rechteckig, keine Eckzuschläge.
use crate::{
    app::*,
    ausgabe,
    detail::Book,
    gebaeude,
    kern::{self, Doc, Item, Kind, Pt},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
mod ansicht;
mod aufnahme; // ENT-04
mod auftrag;
mod balkone; // BIM-47
mod ausdruck;
mod bauzeit;
mod eingriff;
mod konturen;
pub(crate) mod lastabtrag; // STR-09
mod massketten;
mod staende;
mod studio;
pub(crate) use staende::Register;
mod schnitte;
pub(crate) mod serie; // BIM-20
pub(crate) mod varianten; // LIVE-04
pub(crate) mod stufen; // KOS-02
pub(crate) mod vergleich; // PLN-08
#[cfg(test)]
mod tests;
mod werkzeug;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Floor {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    source: String,
    uid: String,
    z: f64,
    doc: Doc,
    keys: BTreeMap<u32, String>,
    /// BIM-47: Balkone des Geschosses. Ohne Angabe wurden sie nicht erfasst.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    balkone: Option<Vec<crate::balkon::Balkon>>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Baseline(Vec<Floor>);
impl Baseline {
    fn source(&self) -> &str {
        self.0
            .first()
            .map(|f| f.source.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Arbeitsstand ohne Genehmigungsbezug")
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn read(doc: &Doc, book: &Book) -> Self {
        let h = book.house.as_ref();
        Self(
            (0..h.map_or(1, |b| b.levels.len()))
                .map(|i| {
                    let d = h.map_or(doc, |b| b.doc(doc, i));
                    let doc = Doc {
                        items: d
                            .items
                            .iter()
                            .filter(|v| {
                                matches!(
                                    v.kind,
                                    Kind::Wall
                                        | Kind::Door
                                        | Kind::Window
                                        | Kind::Air
                                        | Kind::Light
                                )
                            })
                            .cloned()
                            .collect(),
                    };
                    let keys = doc
                        .items
                        .iter()
                        .map(|v| (v.id, book.identity.key(&format!("item/{}", v.id))))
                        .collect();
                    Floor {
                        source: String::new(),
                        uid: book.identity.key(&format!("storey/{i}")),
                        z: h.map_or(0., |b| b.z(i)),
                        doc,
                        keys,
                        balkone: Some(book.balkone.auf(i).cloned().collect()),
                    }
                })
                .collect(),
        )
    }
    pub fn validate(&self) -> Result<(), String> {
        let mut keys = BTreeSet::new();
        let valid = |k: &String| {
            !k.is_empty()
                && k.len() < 128
                && k.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"/-_".contains(&c))
                && k.as_bytes()[0].is_ascii_alphanumeric()
        };
        if self.0.len() > gebaeude::MAX_LEVELS {
            return Err("Zu viele Geschosse im Bestand.".into());
        }
        for f in &self.0 {
            kern::validate(&f.doc)?;
            if f.source.chars().count() > 64
                || f.source.chars().any(char::is_control)
                || f.source != self.0[0].source
                || !f.z.is_finite()
                || f.z.abs() > 1e5
                || !valid(&f.uid)
                || !keys.insert(&f.uid)
                || f.keys.len() != f.doc.items.len()
                || f.doc.items.iter().any(|v| {
                    !matches!(
                        v.kind,
                        Kind::Wall | Kind::Door | Kind::Window | Kind::Air | Kind::Light
                    ) || !f
                        .keys
                        .get(&v.id)
                        .is_some_and(|k| valid(k) && keys.insert(k))
                })
            {
                return Err("Der Bestand enthält ungültige Zuordnungen.".into());
            }
        }
        self.balkone_pruefen()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Stock,
    Removed,
    Added,
    Compare,
    Final,
}
use Stage::*;
impl Stage {
    fn title(self) -> &'static str {
        match self {
            Stock => "Bestand",
            Removed => "Rückbau",
            Added => "Neubau",
            Compare => "Gelb-Rot",
            Final => "Endstand",
        }
    }
    fn color(self) -> Color32 {
        match self {
            Stock | Final | Compare => Color32::from_rgb(28, 28, 28),
            Removed => Color32::from_rgb(255, 208, 0),
            Added => Color32::from_rgb(207, 30, 37),
        }
    }
}
#[derive(Debug)]
struct Row {
    stage: Stage,
    ix: usize,
    key: String,
    item: Item,
    reason: &'static str,
    wall: f64,
    host: u32,
    cut: bool,
}
impl Row {
    fn label(&self) -> String {
        if let Some(id) = self
            .key
            .strip_prefix("teil/")
            .and_then(|k| k.split('/').next_back())
        {
            return format!("Teilabbruch Wand {id}");
        }
        if self.cut {
            format!("{} · W{} / Nr. {}", self.reason, self.host, self.item.id)
        } else {
            format!(
                "{} {} · {}",
                name(self.item.kind),
                self.item.id,
                self.reason
            )
        }
    }
    fn amount(&self) -> String {
        if self.cut || self.item.kind == Kind::Wall {
            format!("{:.3} m³", self.wall)
        } else {
            "1 Stk.".into()
        }
    }
}
#[derive(Default)]
struct Report {
    edges: Vec<(Stage, konturen::Outline)>,
    rows: Vec<Row>,
    levels: usize,
    elevations: Vec<(f64, f64)>,
    /// BIM-47: Balkone mit ihrer Platte.
    balkone: Vec<balkone::Zeile>,
    /// Geschosse, deren Balkone im Bestand nicht erfasst sind.
    balkone_offen: BTreeSet<usize>,
}
struct Index<'a> {
    items: BTreeMap<&'a str, (usize, &'a Floor, &'a Item)>,
    openings: BTreeMap<(usize, u32), Vec<&'a Item>>,
}
impl<'a> Index<'a> {
    fn new(model: &'a Baseline) -> Self {
        let mut items = BTreeMap::new();
        let mut openings = BTreeMap::<_, Vec<_>>::new();
        for (ix, f) in model.0.iter().enumerate() {
            for v in &f.doc.items {
                items.insert(f.keys[&v.id].as_str(), (ix, f, v));
                if v.kind.is_opening() {
                    openings.entry((ix, v.host)).or_default().push(v);
                }
            }
        }
        Self { items, openings }
    }
    fn holes(&self, ix: usize, id: u32) -> &[&Item] {
        self.openings.get(&(ix, id)).map_or(&[], Vec::as_slice)
    }
}
fn width(v: &Item) -> f64 {
    v.a.dist(v.b)
}
fn same(a: &Item, b: &Item) -> bool {
    a.kind == b.kind
        && a.back_swing == b.back_swing
        && a.a.dist(b.a) < 1e-7
        && a.b.dist(b.b) < 1e-7
        && (a.thick - b.thick).abs() < 1e-7
        && (a.height - b.height).abs() < 1e-7
        && (a.sill - b.sill).abs() < 1e-7
}
fn overlap(w: &Item, a: &Item, b: &Item) -> f64 {
    let dir = (w.b - w.a) * (1. / width(w));
    let offset = |p: Pt| (p.x - w.a.x) * dir.x + (p.y - w.a.y) * dir.y;
    let span = |i: &Item| {
        let x = offset(i.a);
        let y = offset(i.b);
        (x.min(y), x.max(y))
    };
    let (a0, a1) = span(a);
    let (b0, b1) = span(b);
    (a1.min(b1) - a0.max(b0)).max(0.)
        * ((a.sill + a.height).min(b.sill + b.height) - a.sill.max(b.sill)).max(0.)
}
impl Report {
    fn compare(old: &Baseline, new: &Baseline) -> Self {
        let (balkone, balkone_offen) = balkone::vergleichen(old, new);
        let partition = eingriff::split_stock(old, new);
        let old = partition.as_ref().unwrap_or(old);
        let before = Index::new(old);
        let after = Index::new(new);
        let mut rows = vec![];
        for (side, other, stage) in [(&before, &after, Removed), (&after, &before, Added)] {
            for (&key, &(ix, f, v)) in &side.items {
                let similar = other.items.get(key).copied();
                let retained = similar.filter(|&(_, g, x)| {
                    f.uid == g.uid
                        && (f.z - g.z).abs() < 1e-7
                        && same(x, v)
                        && (!v.kind.is_opening() || f.keys.get(&v.host) == g.keys.get(&x.host))
                });
                let holes = side.holes(ix, v.id);
                let vol = if v.kind == Kind::Wall {
                    (width(v) * v.height - holes.iter().map(|i| width(i) * i.height).sum::<f64>())
                        .max(0.)
                        * v.thick
                } else {
                    0.
                };
                let row = |stage, reason| Row {
                    ix,
                    key: key.into(),
                    item: v.clone(),
                    stage,
                    reason,
                    wall: vol,
                    host: v.host,
                    cut: false,
                };
                if stage == Removed {
                    rows.push(row(
                        Stock,
                        if retained.is_some() {
                            "bleibt"
                        } else if similar.is_some() {
                            "geändert"
                        } else {
                            "entfällt"
                        },
                    ));
                }
                if let Some((jx, _, w)) = retained {
                    if v.kind != Kind::Wall {
                        continue;
                    }
                    // Im selben Stand sind Öffnungen nach Kernprüfung paarweise disjunkt.
                    // Die Schnittfläche wird genau einmal abgezogen, auch bei Teilüberdeckung.
                    let other_holes = other.holes(jx, w.id);
                    for i in holes {
                        let area = width(i) * i.height
                            - other_holes.iter().map(|j| overlap(v, i, j)).sum::<f64>();
                        if area > 1e-8 {
                            let (stage, reason) = if stage == Removed {
                                (Added, "Schließung")
                            } else {
                                (Removed, "Durchbruch")
                            };
                            rows.push(Row {
                                stage,
                                ix,
                                reason,
                                item: (*i).clone(),
                                key: f.keys[&i.id].clone(),
                                host: v.id,
                                wall: area * v.thick,
                                cut: true,
                            });
                        }
                    }
                } else {
                    rows.push(row(
                        stage,
                        if similar.is_some() {
                            "geändert"
                        } else if stage == Added {
                            "neu"
                        } else {
                            "entfernt"
                        },
                    ));
                }
            }
        }
        rows.sort_by_key(|r| (r.ix, r.stage as u8, r.item.id, r.cut));
        Self {
            rows,
            balkone,
            balkone_offen,
            edges: vec![],
            levels: old.0.len().max(new.0.len()),
            elevations: (0..old.0.len().max(new.0.len()))
                .map(|i| {
                    (
                        old.0.get(i).map_or(0., |f| f.z),
                        new.0.get(i).map_or(0., |f| f.z),
                    )
                })
                .collect(),
        }
    }
    fn lines(&self, ix: usize, stage: Stage) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| {
            r.ix == ix
                && match stage {
                    Compare => r.stage != Stock,
                    Final => {
                        !r.cut && (r.stage == Added || r.stage == Stock && r.reason == "bleibt")
                    }
                    _ => r.stage == stage,
                }
        })
    }
    fn shown(&self, ix: usize, stage: Stage) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| {
            r.ix == ix
                && match stage {
                    Compare => r.stage != Stock || r.reason == "bleibt",
                    Final => {
                        !r.cut && (r.stage == Added || r.stage == Stock && r.reason == "bleibt")
                    }
                    _ => {
                        r.stage == stage
                            || stage != Stock && r.stage == Stock && r.reason == "bleibt"
                    }
                }
        })
    }
    fn csv(&self, book: &Book) -> String {
        let mut s=String::from("\u{feff}Phase;Ebene;Objektschlüssel;Nr.;Art;Vorgang;Wand;Stück;Wandvolumen_m3;X1_m;Y1_m;X2_m;Y2_m;Breite_m;Höhe_m;Brüstung_m\r\n");
        for r in &self.rows {
            let i = &r.item;
            let number = |v: f64| format!("{v:.6}").replace('.', ",");
            let _ = write!(
                s,
                "{};{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}\r\n",
                r.stage.title(),
                crate::kosten::quote(&book.level_name(r.ix)),
                r.key,
                r.key
                    .strip_prefix("teil/")
                    .and_then(|k| k.split('/').next_back()?.parse::<u32>().ok())
                    .unwrap_or(i.id),
                if r.cut { "Wandarbeit" } else { name(i.kind) },
                r.reason,
                if r.host > 0 {
                    r.host.to_string()
                } else {
                    String::new()
                },
                if r.cut { 0 } else { 1 },
                number(r.wall),
                number(i.a.x),
                number(i.a.y),
                number(i.b.x),
                number(i.b.y),
                number(width(i)),
                number(i.height),
                number(i.sill)
            );
        }
        s
    }
    fn files(&self, book: &Book) -> ausgabe::Files {
        let mut files=vec![("Phasen.csv".into(),self.csv(book).into_bytes()),("Hinweise.txt".into(),"Bestand = eingefrorene Ausgangsmengen. Ziel = Bestand minus Rückbau plus Neubau. Wandvolumen auf der Wandachse, ohne Eckkorrektur. Rechteckige Öffnungen werden abgezogen. Durchbruch und Schließung weisen nur die jeweilige Differenz in unveränderten Wänden aus. Die farbige Linie zeigt die ganze Öffnung. Geänderte Wände gelten als vollständiger Ersatz. Enthalten sind Wände, Öffnungen, Leuchten und Luftauslässe. Balkone stehen mit dem Beton ihrer Platte in Balkone.csv. Grundrisse und Wandschnitte als SVG. Schwarz = Bestand, Gelb = Abbruch, Rot = Neubau. Endstand monochrom. Referenz ist der im Programm festgehaltene Stand, kein Nachweis einer Genehmigung. Maßstab im Plankopf bei Druck mit 100 %. Ohne vollständige Bemaßung und ohne Genehmigungsfreigabe.".as_bytes().to_vec())];
        if let Some(csv) = self.balkon_csv(book) {
            files.push(("Balkone.csv".into(), csv.into_bytes()));
        }
        for i in 0..self.levels {
            for st in [Stock, Compare, Final, Removed, Added] {
                files.push((
                    format!("{:02}-{}.svg", i, st.title()),
                    self.svg(i, st, book).into_bytes(),
                ));
            }
        }
        files.extend(self.section_files(book));
        files
    }
}
#[derive(Default)]
pub struct Editor {
    studio: Option<Box<studio::Studio>>,
    pub open: bool,
    pub(crate) overlay: bool,
    ix: usize,
    stage: Option<Stage>,
    confirm: bool,
    source: String,
    remove: Option<(String, u64)>,
    cut: usize,
    note: String,
    selected: Option<String>,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.confirm || self.remove.is_some()
    }
}
pub(crate) fn export(d: &Doc, b: &Book) -> ausgabe::Files {
    Report::compare(&b.phases, &Baseline::read(d, b)).files(b)
}
pub(crate) fn demolition(d: &Doc, b: &Book) -> Vec<(usize, u32, String, String, f64)> {
    if b.phases.is_empty() {
        return Vec::new();
    }
    let report = Report::compare(&b.phases, &Baseline::read(d, b));
    report
        .rows
        .into_iter()
        .filter(|v| v.stage == Removed && v.wall > 0.)
        .map(|r| {
            (
                r.ix,
                if r.cut { r.host } else { r.item.id },
                r.key.clone(),
                r.label(),
                r.wall,
            )
        })
        .collect()
}
impl Plan {
    pub fn phase_output(&self) -> ausgabe::Files {
        export(&self.doc, &self.book)
    }
    pub fn sample_phases(&mut self) {
        let wall = |id, x, y, u, v, thick| Item {
            id,
            kind: Kind::Wall,
            a: Pt::new(x, y),
            b: Pt::new(u, v),
            height: 3.,
            thick,
            ..Default::default()
        };
        let doc = Doc {
            items: vec![
                wall(1, 0., 0., 8., 0., 0.24),
                wall(2, 4., 0., 4., 3., 0.12),
                Item {
                    id: 3,
                    host: 1,
                    kind: Kind::Door,
                    a: Pt::new(1., 0.),
                    b: Pt::new(2., 0.),
                    height: 2.1,
                    ..Default::default()
                },
                wall(4, 8., 0., 8., 5., 0.24),
                wall(5, 8., 5., 0., 5., 0.24),
                wall(6, 0., 5., 0., 0., 0.24),
                wall(7, 4., 3., 8., 3., 0.12),
            ],
        };
        self.replace(doc, "Umbau · Atelier");
        self.mark_stock().unwrap();
        let d = kern::apply(
            &self.doc,
            &[
                kern::Op::Move {
                    id: 3,
                    dx: 4.,
                    dy: 0.,
                },
                kern::Op::Delete { id: 2 },
            ],
        )
        .unwrap();
        self.commit(d);
        self.open_phases();
        self.phases.stage = Some(Removed);
        self.phases.selected = Some(self.book.identity.key("item/3"));
    }
    fn mark_stock(&mut self) -> Result<(), String> {
        self.record_stock("")
    }
    fn record_stock(&mut self, source: &str) -> Result<(), String> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err("Zuerst den Zeichenauftrag abschließen.".into());
        }
        let mut b = self.book.clone();
        b.phases = Baseline::read(&self.doc, &b);
        for f in &mut b.phases.0 {
            f.source = source.trim().to_owned();
        }
        if b.phases.0.iter().all(|f| f.doc.items.is_empty()) {
            return Err("Der Plan enthält noch keine Bauteile.".into());
        }
        b.phases.validate()?;
        self.try_commit_all(self.doc.clone(), b, false)
    }
    pub fn open_phases(&mut self) {
        self.phases = Editor {
            open: true,
            studio: self
                .book
                .renovation
                .as_ref()
                .map(|_| Box::new(studio::Studio::new(self))),
            ix: self.book.index(),
            stage: (!self.book.phases.is_empty()).then_some(Compare),
            ..Default::default()
        };
    }
}
