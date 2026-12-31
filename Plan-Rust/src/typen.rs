//! Typmaße in Millimetern. Das Modell bleibt die einzige Quelle der
//! Istmaße. Eine lokale Bindung schützt ein bestimmtes Maß, auch wenn
//! sich Typwert und lokaler Wert zwischenzeitlich gleichen.
use crate::{
    app::{bold, find, name, txt, Plan, EDGE, PAPER, RED, SOFT, SUB, TEAL, WHITE},
    detail::{Book, Spec},
    detail_ui::button,
    gebaeude::House,
    kern::{self, Doc, Item, Kind},
    serie,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod familie;
pub(crate) mod probe;
#[cfg(test)]
mod tests;
#[cfg(test)]
use crate::detail::Basis;
mod aufbau;
mod buero;
mod baustoff;
pub(crate) mod stoffe;
pub(crate) mod auftrag;
mod herkunft;
// UX-05 · Wandtypen für das Beispiel.
mod grundtypen;
pub(crate) mod vergleich;
pub(crate) mod zeichnen;
mod zuweisen; // BIM-20
mod raumbezug; // BIM-35
use aufbau::Assembly;

const EPS: f64 = 0.00001;
fn supported(k: Kind) -> bool {
    k.is_opening() || k == Kind::Wall
}
fn keys(k: Kind) -> &'static [&'static str] {
    match k {
        Kind::Wall => &["Dicke", "Höhe"],
        Kind::Door => &["Breite", "Höhe", "Schwelle"],
        _ => &["Breite", "Höhe", "Brüstung"],
    }
}
fn code(k: Kind, id: u32) -> String {
    let c = match k {
        Kind::Wall => "W",
        Kind::Door => "T",
        _ => "F",
    };
    format!("{c}-{id:02}")
}
fn mm(i: &Item) -> [f64; 3] {
    if i.kind == Kind::Wall {
        [i.thick * 1000., i.height * 1000., 0.]
    } else {
        [i.a.dist(i.b) * 1000., i.height * 1000., i.sill * 1000.]
    }
}
fn fmt(v: f64) -> String {
    format!("{v:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn differences(a: [f64; 3], b: [f64; 3]) -> u8 {
    let mut m = 0;
    for i in 0..3 {
        if (a[i] - b[i]).abs() > EPS {
            m |= 1 << i
        }
    }
    m
}
fn floors(h: Option<&House>) -> usize {
    h.map_or(1, |h| h.levels.len())
}
fn floor<'a>(d: &'a Doc, h: Option<&'a House>, ix: usize) -> &'a Doc {
    h.map_or(d, |h| h.doc(d, ix))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    kind: Kind,
    name: String,
    mm: [f64; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    assembly: Option<Assembly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    family: Option<familie::Release>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    office: Option<Box<buero::Stand>>,
}
impl Definition {
    fn validate(&self) -> Result<(), String> {
        if !supported(self.kind)
            || self.name.trim().is_empty()
            || self.name.trim() != self.name
            || self.name.chars().count() > 40
            || self.name.chars().any(char::is_control)
        {
            return Err("Für jeden Bauteiltyp einen Namen mit 1 bis 40 Zeichen wählen.".into());
        }
        let [w, h, s] = self.mm;
        if let Some(office) = &self.office {
            if self.kind != Kind::Wall || self.assembly.is_none() {
                return Err("Ein Büroaufbau gehört zu einem Wandtyp mit Schichten.".into());
            }
            office.check()?;
        }
        if let Some(q) = &self.family {
            q.validate()?;
            if self.name != q.name()
                || self.kind != Kind::Window
                || self.assembly.is_some()
                || self.mm != q.entry.config.dims()
            {
                return Err("Eingebetteter Fensterstand und Typmaße widersprechen einander.".into());
            }
        }
        if let Some(a) = &self.assembly {
            a.validate()?;
            if self.kind != Kind::Wall || (a.mm() - w).abs() > EPS {
                return Err("Typdicke und Summe der Schichten stimmen nicht überein.".into());
            }
        }
        if !(1.0..=1_000_000.).contains(&w)
            || !(1.0..=1_000_000.).contains(&h)
            || !(0.0..=1_000_000.).contains(&s)
            || h + s > 1_000_000.
            || self.kind == Kind::Wall && (w > 20_000. || s != 0.)
        {
            return Err(format!(
                "Die Abmessungen von „{}“ sind ungültig.",
                self.name
            ));
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    source: u32,
    local: u8,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeBook {
    definitions: BTreeMap<u32, Definition>,
    links: BTreeMap<u32, Link>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last: Option<u32>,
    /// Zuletzt gewählter Typ und Bezug je Zeichenwerkzeug (UX-04).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    drawing: Vec<crate::typwahl::Vorgabe>,
}
impl TypeBook {
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
            && self.links.is_empty()
            && self.last.is_none()
            && self.drawing.is_empty()
    }
    pub fn label(&self, id: u32) -> Option<String> {
        let link = self.links.get(&id)?;
        let def = self.definitions.get(&link.source)?;
        let names = keys(def.kind)
            .iter()
            .enumerate()
            .filter_map(|(i, k)| {
                (link.local & (1 << i) != 0).then_some(if i == 0 && def.assembly.is_some() {
                    "Aufbau"
                } else {
                    *k
                })
            })
            .collect::<Vec<_>>();
        let title = def
            .family
            .as_ref()
            .map_or_else(|| def.office_title(), |q| q.title());
        Some(if names.is_empty() {
            format!("Typ · {}", title)
        } else {
            format!("{} · lokal {}", title, names.join(", "))
        })
    }
    /// BIM-40: Löst ein Bauteil von seinem Typ, wenn es ein anderes Maß erhält.
    pub(crate) fn loesen(&mut self, id: u32) {
        self.links.remove(&id);
    }
    pub fn copy(&mut self, old: u32, new: u32) {
        if let Some(&link) = self.links.get(&old) {
            self.links.insert(new, link);
        }
    }
    /// Fremde Bearbeitungswege (Inspektor, Serie, Details) werden zu
    /// feldgenauen Ausnahmen. Explizites Zurücksetzen geschieht im Typdialog.
    pub(crate) fn height_links(&self, walls: &[Item]) -> Vec<(u32, u32, bool)> {
        walls.iter().filter_map(|w| {
            let link = self.links.get(&w.id)?;
            Some((w.id, link.source, link.local & 2 != 0))
        }).collect()
    }
    pub(crate) fn restore_height_links(&mut self, saved: &[(u32, u32, bool)]) -> Result<(), String> {
        for &(id, source, local) in saved {
            let link = self.links.get_mut(&id).filter(|l| l.source == source)
                .ok_or("Wandtyp wurde geändert.")?;
            link.local = (link.local & !2) | if local { 2 } else { 0 };
        }
        Ok(())
    }
    pub fn sync(&mut self, doc: &Doc, house: Option<&House>) {
        if self.links.is_empty() {
            return;
        }
        let mut keep = BTreeSet::new();
        for ix in 0..floors(house) {
            for item in &floor(doc, house, ix).items {
                let Some(link) = self.links.get_mut(&item.id) else {
                    continue;
                };
                if let Some(def) = self
                    .definitions
                    .get(&link.source)
                    .filter(|d| d.kind == item.kind)
                {
                    link.local |= differences(mm(item), def.mm);
                    keep.insert(item.id);
                }
            }
        }
        self.links.retain(|id, _| keep.contains(id));
    }
    pub fn validate(&self, doc: &Doc, house: Option<&House>) -> Result<(), String> {
        if self.is_empty() {
            return Ok(());
        }
        if self.last.is_some_and(|n| {
            n == 0
                || n == u32::MAX
                || self
                    .definitions
                    .keys()
                    .next_back()
                    .is_some_and(|&id| id > n)
        }) {
            return Err("Ungültiger Stand der Typkennungen.".into());
        }
        if self.definitions.len() > 1000 {
            return Err("Höchstens 1.000 Bauteiltypen pro Projekt.".into());
        }
        self.validate_drawing()?;
        let mut names = BTreeSet::new();
        for (&key, d) in &self.definitions {
            d.validate()?;
            if key == 0 || !names.insert((name(d.kind), d.name.to_lowercase())) {
                return Err(format!(
                    "Die Typbezeichnung „{}“ ist doppelt oder die Kennung ungültig.",
                    d.name
                ));
            }
        }
        let mut count = 0usize;
        for ix in 0..floors(house) {
            for item in &floor(doc, house, ix).items {
                let Some(link) = self.links.get(&item.id) else {
                    continue;
                };
                let Some(def) = self
                    .definitions
                    .get(&link.source)
                    .filter(|d| d.kind == item.kind)
                else {
                    return Err(format!(
                        "Der Typ für Bauteil {} fehlt oder hat eine andere Klasse.",
                        item.id
                    ));
                };
                let bits = (1u8 << keys(item.kind).len()) - 1;
                if link.local & !bits != 0 || differences(mm(item), def.mm) & !link.local != 0 {
                    return Err(format!(
                        "Bei {} passen Typmaße und lokale Ausnahmen nicht zusammen.",
                        code(item.kind, item.id)
                    ));
                }
                count += 1;
            }
        }
        if count != self.links.len() {
            return Err("Eine Typzuordnung verweist auf ein fehlendes Bauteil.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct Row {
    ix: usize,
    item: Item,
    selected: bool,
    local: u8,
    own: [f64; 3],
}
impl Row {
    fn target(&self, d: &Definition) -> [f64; 3] {
        std::array::from_fn(|i| {
            if self.local & (1 << i) != 0 {
                self.own[i]
            } else {
                d.mm[i]
            }
        })
    }
    fn revised(&self, d: &Definition) -> Item {
        let mut next = self.item.clone();
        let [w, h, s] = self.target(d);
        let [old_w, old_h, old_s] = mm(&next);
        if (w - old_w).abs() > EPS {
            if d.kind == Kind::Wall {
                next.thick = w / 1000.;
            } else {
                let shift = (next.b - next.a) * ((w - old_w) / (old_w * 2.));
                next.a = next.a - shift;
                next.b = next.b + shift;
            }
        }
        if (h - old_h).abs() > EPS {
            next.height = h / 1000.
        }
        if (s - old_s).abs() > EPS {
            next.sill = s / 1000.
        }
        next
    }
}
struct Edit {
    base: (Doc, Book),
    id: u32,
    def: Definition,
    rows: Vec<Row>,
    remove: bool,
    error: String,
    focus: Option<u32>,
    list: bool,
    cached: Option<Projection>,
    detail: Option<Box<crate::detail::Draft>>,
    office_saved: Option<std::path::PathBuf>,
    shelf: Option<buero::Shelf>,
    material_draft: Option<Box<baustoff::Draft>>,
}
#[derive(Default)]
pub struct TypeUI {
    pub open: bool,
    edit: Option<Edit>,
    /// Typwahl beim Zeichnen. Bleibt beim Öffnen und Schließen des
    /// Typdialogs erhalten.
    pub(crate) wahl: crate::typwahl::Zustand,
}
impl TypeUI {
    fn dialog(&mut self, edit: Option<Edit>) {
        self.open = edit.is_some();
        self.edit = edit;
    }
}

#[derive(Default)]
struct Changes {
    shift: crate::moebel::Reflow,
    furniture: Vec<String>,
    n: usize,
    different: usize,
    local: usize,
    linked: usize,
    detached: usize,
    area: f64,
    volume: f64,
    stacks: usize,
    windows: usize,
}

struct Projection {
    epoch: u64,
    def: Definition,
    pending_material: bool,
    remove: bool,
    rows: Vec<(bool, u8, [f64; 3])>,
    review: Result<(Changes, BTreeMap<usize, Changes>, bool), String>,
}
impl Edit {
    fn summary(
        &mut self,
        doc: &Doc,
        book: &Book,
        epoch: u64,
    ) -> &Result<(Changes, BTreeMap<usize, Changes>, bool), String> {
        let row = |r: &Row| (r.selected, r.local, r.own);
        let same = self.cached.as_ref().is_some_and(|p| {
            p.epoch == epoch && p.pending_material == self.material_draft.is_some() && p.def == self.def
                && p.remove == self.remove
                && self.rows.iter().map(row).eq(p.rows.iter().copied())
        });
        if !same {
            let review = self.trial(doc, book).map(|p| {
                let changed = p.doc != *doc || p.book != *book;
                (p.changes, p.levels, changed)
            });
            self.cached = Some(Projection {
                epoch,
                pending_material: self.material_draft.is_some(),
                def: self.def.clone(),
                remove: self.remove,
                rows: self.rows.iter().map(row).collect(),
                review,
            });
        }
        &self.cached.as_ref().unwrap().review
    }
}

struct Preview {
    changes: Changes,
    levels: BTreeMap<usize, Changes>,
    doc: Doc,
    book: Book,
}
impl Edit {
    fn start(doc: &Doc, book: &Book, kind: Kind, source: Option<u32>, focus: Option<u32>) -> Self {
        let stored = source.and_then(|id| {
            book.types
                .definitions
                .get(&id)
                .filter(|v| v.kind == kind)
                .map(|d| (id, d))
        });
        let mut rows = Vec::new();
        for ix in 0..floors(book.house.as_ref()) {
            for i in floor(doc, book.house.as_ref(), ix)
                .items
                .iter()
                .filter(|i| i.kind == kind)
            {
                let link = book.types.links.get(&i.id);
                rows.push(Row {
                    ix,
                    item: i.clone(),
                    selected: stored.is_some_and(|(id, _)| link.is_some_and(|l| l.source == id)),
                    local: link.map_or(0, |l| l.local),
                    own: mm(i),
                });
            }
        }
        let (id, def) = if let Some((id, d)) = stored {
            (id, d.clone())
        } else {
            let id = book
                .types
                .last
                .or_else(|| book.types.definitions.keys().next_back().copied())
                .unwrap_or_default()
                .saturating_add(1);
            let selected = rows
                .iter()
                .find(|r| Some(r.item.id) == focus)
                .or_else(|| rows.iter().find(|r| r.ix == book.index()))
                .or_else(|| rows.first());
            let values = selected.map_or_else(
                || match kind {
                    Kind::Wall => [240., 2800., 0.],
                    Kind::Door => [900., 2100., 0.],
                    _ => [1200., 1400., 900.],
                },
                |r| r.own,
            );
            for r in &mut rows {
                r.selected = Some(r.item.id) == focus
                    || !book.types.links.contains_key(&r.item.id)
                        && differences(r.own, values) == 0;
            }
            let label = (1..)
                .map(|n| format!("{} {n:02}", name(kind)))
                .find(|s| {
                    !book
                        .types
                        .definitions
                        .values()
                        .any(|d| d.kind == kind && d.name.to_lowercase() == s.to_lowercase())
                })
                .unwrap();
            (
                id,
                Definition {
                    kind,
                    name: label,
                    mm: values,
                    assembly: None,
                    family: None,
                    office: None,
                },
            )
        };
        Self {
            base: (doc.clone(), book.clone()),
            id,
            def,
            rows,
            remove: false,
            error: String::new(),
            focus,
            list: false,
            cached: None,
            detail: None,
            office_saved: None,
            shelf: None,
            material_draft: None,
        }
    }

    fn trial(&self, doc: &Doc, book: &Book) -> Result<Preview, String> {
        if self.material_draft.is_some() && self.def.assembly.as_ref().is_some_and(|s|s.catalogue.is_some()){
            return Err("Baustoff zuerst übernehmen oder verwerfen.".into())
        }
        if &self.base.0 != doc || &self.base.1 != book {
            return Err("Der Plan hat sich geändert. Typen erneut öffnen.".into());
        }
        let mut next = doc.clone();
        let mut out = book.clone();
        let active = book.index();
        let mut changes = Changes::default();
        let mut levels = BTreeMap::<usize, Changes>::new();
        out.types.last = Some(
            out.types
                .last
                .or_else(|| out.types.definitions.keys().next_back().copied())
                .unwrap_or_default()
                .max(self.id),
        );
        if self.remove {
            out.types
                .definitions
                .remove(&self.id)
                .ok_or("Dieser Typ ist noch nicht gespeichert.")?;
        } else {
            self.def.validate()?;
            out.types.definitions.insert(self.id, self.def.clone());
        }
        let mut changed = BTreeSet::new();
        let rows: BTreeMap<_, _> = self.rows.iter().map(|r| (r.item.id, r)).collect();
        for ix in 0..floors(book.house.as_ref()) {
            let plan = if ix == active {
                &mut next
            } else {
                &mut out.house.as_mut().unwrap().levels[ix].plan
            };
            let mut wall_depths = BTreeMap::new();
            let mut cuts = BTreeMap::<u32, f64>::new();
            for i in plan.items.iter().filter(|i| i.kind.is_opening()) {
                *cuts.entry(i.host).or_default() += i.a.dist(i.b) * i.height;
            }
            for i in &mut plan.items {
                let Some(row) = rows.get(&i.id) else { continue };
                let prior = book.types.links.get(&i.id);
                if self.remove || !row.selected {
                    if prior.is_some_and(|v| v.source == self.id) {
                        out.types.links.remove(&i.id);
                        changes.detached += 1;
                        levels.entry(ix).or_default().detached += 1;
                    }
                    continue;
                }
                let new = Link {
                    source: self.id,
                    local: row.local,
                };
                out.types.links.insert(i.id, new);
                let revised = row.revised(&self.def);
                let mut changed_assembly = false;
                if let Some(a) = &self.def.assembly {
                    if row.local & 1 == 0 {
                        let prior = book.walls.get(&i.id);
                        let mut spec = prior
                            .cloned()
                            .unwrap_or_else(|| Spec::for_wall(a.mm() as f32));
                        a.write(&mut spec);
                        changed_assembly = prior != Some(&spec);
                        if changed_assembly {
                            if let Some(parts)=&mut out.physics{
                                let key=crate::library::components::wall(i.id,true);
                                // An explicit calculation assembly takes priority over
                                // the four-layer CAD detail. Never replace it silently.
                                for k in [key,crate::library::components::wall(i.id,false)]{
                                    if parts.get(&k).is_some_and(|s|(s.part.width()-a.mm() as f64).abs()>=0.1){
                                        return Err(format!("{k} · Zuerst die Zuordnung in der Bauteilbibliothek lösen."))
                                    }
                                }
                                parts.prune();
                            }
                            out.walls.insert(i.id, spec);
                        }
                    } else if (row.own[0] - mm(i)[0]).abs() > EPS {
                        return Err(format!(
                            "Für W-{:02} den lokalen Aufbau im Wanddetail bearbeiten.",
                            i.id
                        ));
                    }
                }
                let ch = *i != revised || changed_assembly;
                let (area, volume) = if i.kind.is_opening() {
                    let delta =
                        revised.a.dist(revised.b) * revised.height - i.a.dist(i.b) * i.height;
                    (delta, -delta * i.thick)
                } else {
                    let len = i.a.dist(i.b);
                    let old = len * i.height - cuts.get(&i.id).copied().unwrap_or(0.);
                    let new = old + (revised.height - i.height) * len;
                    (new - old, new * revised.thick - old * i.thick)
                };
                for tally in [&mut changes, levels.entry(ix).or_default()] {
                    tally.n += 1;
                    tally.local += usize::from(row.local != 0);
                    tally.different += usize::from(ch);
                    tally.stacks += usize::from(changed_assembly);
                    tally.linked += usize::from(prior != Some(&new));
                    tally.area += area;
                    tally.volume += volume;
                }
                if ch {
                    changed.insert(i.id);
                    if i.kind == Kind::Wall {
                        wall_depths.insert(i.id, revised.thick);
                    }
                    *i = revised;
                }
            }
            for i in plan.items.iter_mut().filter(|i| i.kind.is_opening()) {
                if let Some(&thick) = wall_depths.get(&i.host) {
                    i.thick = thick;
                    if i.kind == Kind::Window && book.windows.contains_key(&i.id) {
                        changes.windows += 1;
                        levels.entry(ix).or_default().windows += 1;
                    }
                }
            }
        }
        out.types.validate(&next, out.house.as_ref())?;
        out.types.validate_assemblies(&out.walls)?;
        out.types.validate_families(&next, &out)?;
        if let Some(h) = &out.house {
            h.check(&next)?
        } else {
            kern::validate(&next)?
        }
        for ix in 0..floors(out.house.as_ref()) {
            let d = floor(&next, out.house.as_ref(), ix);
            vergleich::level(d, &out, ix, &changed)?;
            if levels.get(&ix).is_some_and(|v|v.different>0) {
                let movement = crate::moebel::follow(doc, book, &next, &out, ix);
                if !movement.is_empty() {
                    changes.furniture.push(format!("{} · Stellplatz prüfen\n{}", book.level_name(ix), movement.describe()));
                    changes.shift.merge(movement);
                }
            }
        }
        self.link_note(doc, book, &mut out)?;
        Ok(Preview {
            changes,
            levels,
            doc: next,
            book: out,
        })
    }
}

impl Edit {
    fn controls(&mut self, ui: &mut Ui, book: &Book) {
        let existing = book.types.definitions.contains_key(&self.id);
        self.detail_line(ui);
        ui.label(bold(
            if existing {
                "Typ bearbeiten"
            } else {
                "Typ anlegen"
            },
            15.,
        ));
        ui.add_space(3.);
        ui.add_enabled_ui(!self.remove,|ui|{
            if let Some(v)=&self.def.family{
                 ui.label(bold(&v.title(),15.));
                 ui.label(txt("Werte und Teilung unter „Fensterfamilien“ ändern. Hier kannst du Ausnahmen bearbeiten."));
            }else{
            ui.label(txt("Typname"));
            ui.add(TextEdit::singleline(&mut self.def.name).desired_width(ui.available_width()-12.).char_limit(40));
            let profiles:Vec<_>=book.profiles.iter().filter_map(|p|p.type_dimensions(self.def.kind)).collect();
            if !profiles.is_empty()&&self.def.assembly.is_none(){
                ComboBox::from_id_salt("typ-vorlage").selected_text("Maße aus Vorlage …").width(ui.available_width()).show_ui(ui,|ui|{
                    for (title,v) in profiles{
                        if ui.selectable_label(false,title).clicked(){
                            self.def.mm=v;
                            if !existing{self.def.name=title.into();}
                        }
                    }
                });
            }
            ui.add_space(8.);
            if self.def.kind==Kind::Wall{self.assembly_ui(ui);ui.add_space(6.);}
            ui.label(bold("Typmaße in mm",13.).color(TEAL));
            Grid::new("typmasse").num_columns(2).spacing(vec2(12.,8.)).show(ui,|ui|{
                for (i,key) in keys(self.def.kind).iter().enumerate(){
                    if i==0&&self.def.assembly.is_some(){continue}
                    ui.label(txt(*key));
                    let min=if i==2{0.}else{1.};
                    let max=if i==0&&self.def.kind==Kind::Wall{20_000.}else{1_000_000.};
                    ui.add_sized(vec2(104.,27.),DragValue::new(&mut self.def.mm[i]).speed(1.).range(min..=max).max_decimals(3));
                    ui.end_row();
                }
            });
            ui.add_space(7.);
            }
            ui.label(txt(if self.def.assembly.is_some(){"Die Achse bleibt fest. Klicke in der Liste auf die Dicke, um den bisherigen Aufbau zu schützen."}else if self.def.kind==Kind::Wall{"Die Achse bleibt fest. Wandlänge und Anschlussdetails bleiben individuell."}else{"Die Öffnungen wachsen um ihre Mitte. Anschlag und Bezugswand bleiben erhalten."}).size(13.));
            ui.add_space(8.);
            ui.label(bold("Lokale Ausnahmen",13.).color(TEAL));
            ui.label(txt("Klicke in der Liste auf ein Maß, um es lokal festzulegen. Mit dem Häkchen löst du die Ausnahme und folgst wieder dem Typ."));
            if ui.button("Alle markierten Maße an Typ binden").on_hover_text("Entfernt die lokalen Ausnahmen der markierten Bauteile in dieser Vorschau.").clicked(){
                for r in self.rows.iter_mut().filter(|r|r.selected){r.local=0;}
            }
        });
        if existing && self.detail.is_none() {
            ui.separator();
            ui.checkbox(&mut self.remove, "Typ auflösen");
            if self.remove {
                ui.label(
                    txt(if self.def.family.is_some(){"Löst die Familie und ersetzt die Zweiteilung durch die automatische Darstellung. Die Rohmaße bleiben erhalten."}else{"Entfernt die Zuordnungen. Alle Bauteile behalten ihre aktuellen Maße."})
                        .color(RED),
                );
            }
        }
    }

    fn table(&mut self, ui: &mut Ui, book: &Book) {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Zuordnung", 14.));
            if ui.button("+ Gleiche Maße").clicked() {
                for r in &mut self.rows {
                    r.selected |= differences(r.own, self.def.mm) == 0
                }
            }
            if ui.button("+ Aktives Geschoss").clicked() {
                for r in &mut self.rows {
                    r.selected |= r.ix == book.index()
                }
            }
            if ui.button("Alle").clicked() {
                for r in &mut self.rows {
                    r.selected = true
                }
            }
            if ui.button("Zurücksetzen").clicked() {
                for r in &mut self.rows {
                    let source = book.types.links.get(&r.item.id);
                    r.selected = source.is_some_and(|l| l.source == self.id);
                    r.local = source.map_or(0, |l| l.local);
                    r.own = mm(&r.item);
                }
            }
        });
        ui.label(txt(
            "Markieren ordnet dem Typ zu. Abwählen löst die Zuordnung und behält die Maße.",
        ));
        ui.add_space(3.);
        if self.rows.is_empty() {
            ui.label(txt("Noch keine Bauteile dieser Klasse im Projekt. Der Typ kann vorab gespeichert werden."));
            return;
        }
        let layout = keys(self.def.kind);
        let width = (ui.available_width() - 14.).max(385.);
        let step = ((width - 156.) / layout.len() as f32).min(180.);
        let lead = width - layout.len() as f32 * step;
        let (bar, _) = ui.allocate_exact_size(vec2(width, 22.), Sense::hover());
        let pen = ui.painter();
        pen.text(
            bar.left_center() + vec2(4., 0.),
            Align2::LEFT_CENTER,
            "Bauteil · bisheriger Typ",
            crate::app::sem(11.5),
            SUB,
        );
        for (i, k) in layout.iter().enumerate() {
            pen.text(
                bar.left_center() + vec2(lead + i as f32 * step + 4., 0.),
                Align2::LEFT_CENTER,
                *k,
                crate::app::sem(11.5),
                SUB,
            );
        }
        let id = self.id;
        let kind = self.def.kind;
        ScrollArea::vertical()
            .id_salt(("typen-objekte", id, name(kind)))
            .auto_shrink([false, false])
            .show_rows(ui, 52., self.rows.len(), |ui, range| {
                for ix in range {
                    let row = &mut self.rows[ix];
                    let old = mm(&row.item);
                    let prior = book
                        .types
                        .links
                        .get(&row.item.id)
                        .and_then(|l| book.types.definitions.get(&l.source));
                    let (r, _) = ui.allocate_exact_size(vec2(width, 52.), Sense::hover());
                    ui.painter()
                        .rect_filled(r, 5, if row.selected { SOFT } else { PAPER });
                    // Eine eigene Zeilenfläche hält die Scrollhöhe konstant,
                    // auch wenn aus einem Typwert ein Zahlenfeld wird.
                    {
                        let mut cells =
                            ui.new_child(UiBuilder::new().max_rect(r).id_salt(row.item.id));
                        let ui = &mut cells;
                        let hdr = Rect::from_min_size(r.min + vec2(7., 3.), vec2(lead - 10., 22.));
                        ui.put(
                            hdr,
                            Checkbox::new(
                                &mut row.selected,
                                bold(
                                    format!(
                                        "{}   ·   {}",
                                        book.level_name(row.ix),
                                        code(kind, row.item.id)
                                    ),
                                    12.,
                                ),
                            ),
                        );
                        let label = prior.map_or("Nicht zugeordnet", |p| p.name.as_str());
                        let extended;
                        let label = if self.def.assembly.is_some() {
                            let material = book
                                .walls
                                .get(&row.item.id)
                                .map(|s| s.core_name())
                                .unwrap_or("ohne Aufbau");
                            extended = format!("{label} · {material}");
                            extended.as_str()
                        } else {
                            label
                        };
                        let line =
                            Rect::from_min_size(r.min + vec2(8., 26.), vec2(lead - 12., 23.));
                        ui.put(line, Label::new(txt(label)).truncate())
                            .on_hover_text(label);
                        for i in 0..layout.len() {
                            let start = r.left_top() + vec2(lead + i as f32 * step + 3., 4.);
                            let top = Rect::from_min_size(start, vec2(step - 9., 23.));
                            let was = old[i];
                            let pin = 1u8 << i;
                            let local = row.local & pin != 0;
                            if row.selected && local {
                                let mark = Rect::from_min_size(start, vec2(18., 23.));
                                let mut checked = true;
                                if ui
                                    .put(mark, Checkbox::without_text(&mut checked))
                                    .on_hover_text("Ausnahme lösen und Typwert verwenden")
                                    .changed()
                                {
                                    row.local &= !pin;
                                }
                                let value = Rect::from_min_max(top.min + vec2(22., 0.), top.max);
                                if i == 0 && self.def.assembly.is_some() {
                                    ui.put(value, Label::new(bold(fmt(was), 12.)).truncate())
                                        .on_hover_text(
                                            "Lokaler Wandaufbau. Schichten im Detail bearbeiten.",
                                        );
                                } else {
                                    ui.put(
                                        value,
                                        DragValue::new(&mut row.own[i])
                                            .speed(1.)
                                            .range(if i == 2 {
                                                0.0..=1_000_000.
                                            } else {
                                                1.0..=1_000_000.
                                            })
                                            .max_decimals(3),
                                    );
                                }
                            } else if row.selected {
                                let field = Button::new(bold(fmt(self.def.mm[i]), 12.).color(TEAL))
                                    .fill(WHITE)
                                    .stroke(Stroke::new(1f32, EDGE));
                                if ui
                                    .put(top, field)
                                    .on_hover_text("Bisheriges Maß als lokale Ausnahme setzen")
                                    .clicked()
                                {
                                    row.local |= pin;
                                    row.own[i] = was;
                                }
                            } else {
                                ui.painter().text(
                                    top.left_center(),
                                    Align2::LEFT_CENTER,
                                    fmt(was),
                                    FontId::proportional(12.),
                                    SUB,
                                );
                            }
                            let now = row.target(&self.def)[i];
                            let detail = if !row.selected {
                                String::new()
                            } else if i == 0 && self.def.assembly.is_some() && local {
                                "Eigener Aufbau".into()
                            } else if (was - now).abs() > EPS {
                                format!("vorher {}", fmt(was))
                            } else if local {
                                "lokal".into()
                            } else {
                                "Typ".into()
                            };
                            ui.painter().text(
                                start + vec2(2., 35.),
                                Align2::LEFT_CENTER,
                                detail,
                                FontId::proportional(11.),
                                if local { TEAL } else { SUB },
                            );
                        }
                    }
                }
            });
    }
}

impl Plan {
    /// Zwei Geschosse mit lokalen Ausnahmen. Nichts ist bereits übernommen.
    pub fn sample_types(&mut self) {
        self.sample_workshop();
        self.open_types();
        if let Some(s) = &mut self.types.edit {
            s.def.name = "Hoffenster".into();
            s.def.mm = [1050., 1450., 900.];
            for r in &mut s.rows {
                // Die zusätzliche Öffnung über dem Eingang und die breiten
                // Terrassenfronten sind eigene Bauteile im Beispielhaus.
                r.selected = r.item.id != 49 && r.own[0] < 3000.;
                if r.selected && r.own[0] < s.def.mm[0] {
                    r.local = 1;
                }
            }
        }
    }

    pub fn open_types(&mut self) {
        if self.proposal.is_some() {
            self.note("Bitte zuerst den Zeichenvorschlag abschließen.", true);
            return;
        }
        let selected = self
            .sel
            .and_then(|id| find(&self.doc, id))
            .filter(|i| supported(i.kind));
        let kind = selected.map_or(Kind::Window, |i| i.kind);
        let source = selected
            .and_then(|i| self.book.types.links.get(&i.id))
            .map(|l| l.source)
            .or_else(|| {
                if selected.is_none() {
                    self.book
                        .types
                        .definitions
                        .iter()
                        .find(|(_, d)| d.kind == kind)
                        .map(|(&id, _)| id)
                } else {
                    None
                }
            });
        let edit = Edit::start(&self.doc, &self.book, kind, source, self.sel);
        self.types.dialog(Some(edit));
    }
    pub fn types_ui(&mut self, c: &Context) {
        if !self.types.open {
            return;
        }
        let Some(s) = self.types.edit.as_mut() else {
            self.types.open = false;
            return;
        };
        let mut close = false;
        let mut apply = None;
        let mut switch = None;
        let mut refresh = false;
        let Vec2 { x: w, y: h } = crate::bereich::innen(c, eframe::egui::Id::new("bauteiltypen"), vec2(405., 360.));
        let resp=crate::bereich::show(c, eframe::egui::Id::new("bauteiltypen"),|ui|{
            ui.set_width(w);
            ui.spacing_mut().item_spacing=vec2(7.,5.);
            ui.horizontal(|ui|{
                ui.label(crate::bereich::titel(c, "Bauteiltypen"));
                ui.add_space(7.);
                if s.detail.is_none(){
                for (kind,title) in [(Kind::Window,"Fenster"),(Kind::Door,"Türen"),(Kind::Wall,"Wände")]{
                    if ui.selectable_label(s.def.kind==kind,title).clicked()&&s.def.kind!=kind{
                        let existing=self.book.types.definitions.iter().find(|(_,v)|v.kind==kind).map(|(&id,_)|id);
                        switch=Some((kind,existing));
                    }
                }
}else{ui.label(bold("Wandaufbau prüfen",14.).color(TEAL));}
            });
            let select_type=|ui:&mut Ui,s:&Edit,choice:&mut Option<(Kind,Option<u32>)>|{
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.button("Neuer Typ").clicked(){*choice=Some((s.def.kind,None));}
                    let title=self.book.types.definitions.get(&s.id).map_or("Neuer Typ",|d|d.name.as_str());
                    ComboBox::from_id_salt("typ-wahl").width(if w<710.{132.}else{178.}).selected_text(title).show_ui(ui,|ui|{
                        let mut n=0;
                        for (&id,def) in self.book.types.definitions.iter().filter(|(_,d)|d.kind==s.def.kind){
                            n+=1;
                            if ui.selectable_label(id==s.id,&def.name).clicked()&&id!=s.id{*choice=Some((def.kind,Some(id)));}
                        }
                        if n==0{ui.label(txt("Noch kein Typ gespeichert."));}
                    });
                });
            };
            if s.detail.is_none(){            if w>=635.{
                let b=ui.min_rect();
                let mut line=ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(b.left()+345.,b.top()),pos2(b.left()+w,b.bottom()))));
                select_type(&mut line,s,&mut switch);
            }else{select_type(ui,s,&mut switch);}
}
            ui.separator();
            if !s.error.is_empty(){
                ui.horizontal(|ui|{
                    if ui.button("Schließen").on_hover_text("Meldung schließen").clicked(){s.error.clear();}
                    ui.add(Label::new(bold(&s.error,13.).color(RED)).truncate()).on_hover_text(&s.error);
                });
            }

            let compact=w<860.;
            if compact{
                ui.horizontal(|ui|{
                    ui.selectable_value(&mut s.list,false,"Typ & Maße");
                    ui.selectable_value(&mut s.list,true,"Bauteile zuordnen");
                });
            }
            let extra=if s.error.is_empty(){0.}else{32.};
            let (body,_)=ui.allocate_exact_size(vec2(w,(h-if compact{203.}else{155.}-extra).max(125.)),Sense::hover());
            let split=body.left()+if w>=955.{312.}else{275.};
            if !compact{
                ui.painter().line_segment([pos2(split,body.top()),pos2(split,body.bottom())],Stroke::new(1_f32,EDGE));
            }
            if !compact||!s.list{
                let left=if compact{body}else{Rect::from_min_max(body.min,pos2(split-9.,body.bottom()))};
                let mut l=ui.new_child(UiBuilder::new().max_rect(left).id_salt("typ-eingabe"));
                l.set_clip_rect(left.intersect(ui.clip_rect()));
                ScrollArea::vertical().id_salt(("typ-seite",s.id,name(s.def.kind))).max_height(left.height()).show(&mut l,|ui|{
                    ui.set_width(ui.available_width()); s.controls(ui,&self.book)
                });
            }
            if !compact||s.list{
                let right=if compact{body}else{Rect::from_min_max(pos2(split+10.,body.top()),body.max)};
                let mut r=ui.new_child(UiBuilder::new().max_rect(right).id_salt("typ-liste"));
                r.set_clip_rect(right.intersect(ui.clip_rect()));
                r.add_enabled_ui(!s.remove,|ui|s.table(ui,&self.book));
            }
            ui.separator();
            let wall=s.def.kind==Kind::Wall;
            let is_assembly=s.def.assembly.is_some();
            let preview=s.summary(&self.doc,&self.book,self.revision.epoch());
            let mut collision=false;
            let mut with_moves=false;
            let valid=match preview{
                Ok((m,groups,changed))=>{
                    let levels=groups.iter().map(|(i,m)|format!("{} × {}",self.book.level_name(*i),m.n+m.detached)).collect::<Vec<_>>().join("   ·   ");
                    let status=format!("{} zugeordnet   ·   {} geändert   ·   {} mit Ausnahmen   ·   {} gelöst",m.n,m.different,m.local,m.detached);
                    ui.add(Label::new(bold(&status,13.).color(TEAL)).truncate()).on_hover_text(&status);
                    let area=if wall{"Wandfläche netto"}else{"Öffnungsfläche"};
                    let delta=format!("{area} {:+.3} m²   ·   Wandvolumen netto {:+.3} m³",m.area,m.volume).replace('.',",");
                    let details=if is_assembly{
                        let stacks=if m.stacks==1{"1 geänderter Aufbau".into()}else{format!("{} geänderte Aufbauten",m.stacks)};
                        let windows=if m.windows==1{"1 eigenes Fensterdetail".into()}else{format!("{} eigene Fensterdetails",m.windows)};
                        format!("{stacks} · {windows}")
                    }else if m.linked==1{"1 geänderte Zuordnung".into()}else{format!("{} geänderte Zuordnungen",m.linked)};
                    let note=if levels.is_empty(){details}else{format!("{details}   ·   {levels}")};
                    if m.furniture.is_empty(){
                        ui.add(Label::new(txt(&note).size(12.).color(SUB)).truncate()).on_hover_text(&note);
                    }else{
                        with_moves=!self.furnishing.freeze && !m.shift.moves.is_empty();
                        collision=!with_moves || !m.shift.blocked.is_empty();
                        let label=if self.furnishing.freeze {
                            format!("{} Stellplätze prüfen · Mitführen aus",m.shift.moves.len()+m.shift.blocked.len())
                        } else {
                            format!("{} Möbel mitführen · {} Stellplätze offen",m.shift.moves.len(),m.shift.blocked.len())
                        };
                        ui.add(Label::new(bold(&label,13.).color(if collision{RED}else{TEAL})).truncate()).on_hover_text(format!("{note}\n{}",m.furniture.join("\n")));
                    }
                    ui.add(Label::new(txt(&delta).size(13.)).truncate()).on_hover_text(&delta);
                    *changed&&self.proposal.is_none()
                }
                Err(e)=>{ui.add(Label::new(bold(e,13.).color(RED)).truncate()).on_hover_text(e);false}
            };
            ui.horizontal(|ui|{
                if button(ui,117.,if s.detail.is_some(){"Zum Detail"}else{"Abbrechen"},false).clicked(){close=true;}
                if s.detail.is_none()&&ui.button("Stand neu laden").on_hover_text("Änderungen in der Vorschau verwerfen").clicked(){refresh=true}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.add_enabled_ui(valid,|ui|button(ui,172.,if s.remove{"Typ auflösen"}else if collision{"Trotzdem übernehmen"}else if with_moves{"Mit Möbeln übernehmen"}else{"Typ übernehmen"},true)).inner.clicked(){
                        match s.trial(&self.doc,&self.book){
                            Ok(p)=>apply=Some(p),
                            Err(e)=>{s.cached=None;s.error=e}
                        }
                    }
                });
            });
        });
        if let Some(t) = apply {
            let has_reflow=!t.changes.shift.is_empty();
            if let Err(e) = self.accept_kind(t) {
                if let Some(s) = self.types.edit.as_mut() {
                    s.error = e.clone();
                }
                self.note(e, true);
                return;
            }
            if has_reflow {
                return;
            }
            self.note(
                "Bauteiltypen aktualisiert. Strg+Z nimmt alle Änderungen zurück.",
                false,
            );
        } else if close || resp.should_close() {
            self.leave_type();
        } else if refresh {
            self.open_types();
        } else if let Some((kind, id)) = switch {
            self.types.edit = Some(Edit::start(&self.doc, &self.book, kind, id, self.sel));
        }
    }
}
