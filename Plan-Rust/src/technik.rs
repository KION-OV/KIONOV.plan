//! Punktgebundene Entwurfsplanung. Nur die Reihenfolge und freie Zwischenpunkte
//! gehören zur Trasse. Die Endpunkte kommen immer aus der aktuellen Zeichnung.
use crate::{
    app::*,
    bedienung::key,
    detail::Book,
    detail_ui::button,
    gebaeude::House,
    kern::{self, Doc, Item, Kind, Op, Pt},
    mengen,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(crate) mod raumtyp; // BIM-35
pub(crate) use raumtyp::Kreis;

const COPPER: Color32 = Color32::from_rgb(175, 91, 24);
const MIST: Color32 = Color32::from_rgb(236, 242, 245);

fn kind(air: bool) -> Kind {
    if air {
        Kind::Air
    } else {
        Kind::Light
    }
}
fn color(air: bool) -> Color32 {
    if air {
        COPPER
    } else {
        TEAL
    }
}
fn unit(air: bool) -> &'static str {
    if air {
        "m³/h"
    } else {
        "W"
    }
}
fn prefix(air: bool) -> &'static str {
    if air {
        "A"
    } else {
        "L"
    }
}
fn group(air: bool, n: u8) -> String {
    format!("{}-{n:02}", if air { "L" } else { "E" })
}
fn title(air: bool) -> &'static str {
    if air {
        "Luftsystem"
    } else {
        "Stromkreis"
    }
}
fn dec(v: f64, n: usize) -> String {
    format!("{v:.n$}").replace('.', ",")
}
fn value(v: f64, air: bool) -> String {
    format!(
        "{} {}",
        dec(v, 2).trim_end_matches('0').trim_end_matches(','),
        unit(air)
    )
}
fn metres(v: f64) -> String {
    format!("{} m", dec(v, 2))
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Bend {
    #[default]
    Across,
    Down,
    Direct,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: u32,
    air: bool,
    group: u8,
    value: f64,
    #[serde(default)]
    bend: Bend,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    via: Option<Pt>,
}

impl Node {
    fn new(id: u32, air: bool, group: u8) -> Self {
        Self {
            id,
            air,
            group,
            value: if air { 30. } else { 18. },
            bend: Bend::Across,
            via: None,
        }
    }

    fn vertices(&self, a: Pt, b: Pt) -> Vec<Pt> {
        let mut path = vec![a];
        let mut start = a;
        for end in self.via.into_iter().chain([b]) {
            match self.bend {
                Bend::Across => path.push(Pt::new(end.x, start.y)),
                Bend::Down => path.push(Pt::new(start.x, end.y)),
                Bend::Direct => {}
            }
            path.push(end);
            start = end;
        }
        path.dedup_by(|p, q| p.dist(*q) < 1e-8);
        path
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Systems {
    #[serde(default)]
    nodes: Vec<Node>,
}

#[derive(Clone, Debug, Default)]
struct Route {
    ids: Vec<u32>,
    paths: Vec<Vec<Pt>>,
    total: f64,
    length: f64,
}

fn lines<'a>(doc: &'a Doc, h: Option<&'a House>) -> impl Iterator<Item = &'a Doc> {
    (0..h.map_or(1, |h| h.levels.len())).map(move |ix| h.map_or(doc, |h| h.doc(doc, ix)))
}

impl Systems {
    pub(crate) fn design_data(&self, id: u32) -> Option<(u8, f64)> {
        self.get(id).map(|p| (p.group, p.value))
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.nodes.len() > crate::gebaeude::MAX_ELEMENTS {
            return Err("Zu viele Technikpunkte.".into());
        }
        let mut ids = HashSet::new();
        for n in &self.nodes {
            if n.id == 0 || !ids.insert(n.id) {
                return Err("Ein Technikpunkt fehlt oder gehört zu mehreren Gruppen.".into());
            }
            if !(1..=99).contains(&n.group) || !(0.0..=1_000_000.).contains(&n.value) {
                return Err(format!(
                    "Zuordnung oder Wert für Punkt {} ist ungültig.",
                    n.id
                ));
            }
            if n.via
                .is_some_and(|p| !(p.x.abs() <= 100_000. && p.y.abs() <= 100_000.))
            {
                return Err("Ein Zwischenpunkt liegt außerhalb der Zeichenfläche.".into());
            }
        }
        Ok(())
    }

    pub fn sync(&mut self, doc: &Doc, house: Option<&House>) {
        if self.nodes.is_empty() {
            return;
        }
        let available: HashMap<_, _> = lines(doc, house)
            .flat_map(|d| d.items.iter())
            .filter(|i| matches!(i.kind, Kind::Light | Kind::Air))
            .map(|i| (i.id, i.kind))
            .collect();
        self.nodes
            .retain(|n| available.get(&n.id) == Some(&kind(n.air)));
    }

    pub fn sample(doc: &Doc, book: &Book) -> Self {
        let mut out = Self::default();
        for plan in lines(doc, book.house.as_ref()) {
            for air in [false, true] {
                for (idx, item) in plan
                    .items
                    .iter()
                    .filter(|v| v.kind == kind(air))
                    .enumerate()
                {
                    let mut n = Node::new(item.id, air, 1);
                    n.value = if air {
                        [25., 45.][idx % 2]
                    } else {
                        [24., 18., 18., 36.][idx % 4]
                    };
                    if air {
                        n.bend = Bend::Down;
                    }
                    out.nodes.push(n);
                }
            }
        }
        out
    }

    fn get(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    fn get_mut(&mut self, id: u32) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    fn assign(&mut self, id: u32, air: bool, number: u8) {
        if self
            .get(id)
            .is_some_and(|n| n.air == air && n.group == number)
        {
            return;
        }
        let was = self.get(id).filter(|n| n.air == air).map(|n| n.value);
        self.nodes.retain(|n| n.id != id);
        if number > 0 {
            let mut n = Node::new(id, air, number);
            if let Some(v) = was {
                n.value = v;
            }
            self.nodes.push(n);
        }
    }

    fn swap(&mut self, first: u32, second: u32) {
        let index = |id| self.nodes.iter().position(|n| n.id == id);
        if let (Some(a), Some(b)) = (index(first), index(second)) {
            self.nodes.swap(a, b);
            self.nodes[a].via = None;
            self.nodes[b].via = None;
        }
    }

    // Eine Trasse entsteht je Ebene und Nummer. Auch gleiche Nummern auf
    // verschiedenen Geschossen erzeugen keine fiktiven Verbindungsstücke.
    fn routes(&self, doc: &Doc, air: bool) -> BTreeMap<u8, Route> {
        let positions: HashMap<_, _> = doc
            .items
            .iter()
            .filter(|i| i.kind == kind(air))
            .map(|i| (i.id, i.a))
            .collect();
        let mut out = BTreeMap::<u8, Route>::new();
        for n in self.nodes.iter().filter(|n| n.air == air) {
            let Some(&end) = positions.get(&n.id) else {
                continue;
            };
            let route = out.entry(n.group).or_default();
            let path = if let Some(prev) = route.ids.last() {
                n.vertices(positions[prev], end)
            } else {
                vec![end]
            };
            route.length += length(&path);
            route.total += n.value;
            route.ids.push(n.id);
            route.paths.push(path);
        }
        out
    }

    pub(crate) fn csv(&self, d: &Doc, b: &Book) -> String {
        let mut table = mengen::Table {
            title: "Technik · Entwurfsplanung".into(),
            info:
                "Länge in der Grundrissebene ab vorigem Punkt derselben Gruppe, ohne Steigstrecken."
                    .into(),
            columns: [
                "Ebene",
                "Gruppe",
                "Folge",
                "Punkt",
                "ID",
                "Wert",
                "Einheit",
                "Abschnitt m",
            ]
            .map(String::from)
            .to_vec(),
            rows: Vec::new(),
        };
        let number = |x: f64, places| {
            if b.meta.lang == 2 {
                format!("{x:.places$}")
            } else {
                dec(x, places)
            }
        };
        let nodes: HashMap<_, _> = self.nodes.iter().map(|n| (n.id, n)).collect();
        for (ix, plan) in lines(d, b.house.as_ref()).enumerate() {
            for air in [false, true] {
                for (number_id, route) in self.routes(plan, air) {
                    for (pos, id) in route.ids.iter().enumerate() {
                        let node = nodes[id];
                        table.rows.push(vec![
                            b.level_name(ix),
                            group(air, number_id),
                            (pos + 1).to_string(),
                            name(kind(air)).into(),
                            id.to_string(),
                            number(node.value, 2),
                            unit(air).into(),
                            number(length(&route.paths[pos]), 3),
                        ]);
                    }
                }
                for i in plan
                    .items
                    .iter()
                    .filter(|i| i.kind == kind(air) && !nodes.contains_key(&i.id))
                {
                    table.rows.push(vec![
                        b.level_name(ix),
                        "Offen".into(),
                        String::new(),
                        name(i.kind).into(),
                        i.id.to_string(),
                        String::new(),
                        unit(air).into(),
                        String::new(),
                    ]);
                }
            }
        }
        mengen::csv(&table, &b.meta)
    }
}

fn length(path: &[Pt]) -> f64 {
    path.windows(2).fold(0., |sum, v| sum + v[0].dist(v[1]))
}

struct Draft {
    identity: crate::identitaet::Registry,
    uid: String,
    ix: usize,
    original: Doc,
    source: Systems,
    doc: Doc,
    data: Systems,
}

impl Draft {
    fn new(d: &Doc, b: &Book) -> Self {
        Self {
            identity: b.identity.subset(d.items.iter().map(|i| i.id)),
            uid: b.meta.uid.clone(),
            ix: b.index(),
            original: d.clone(),
            source: b.tech.clone(),
            doc: d.clone(),
            data: b.tech.clone(),
        }
    }
    fn fresh(&self, d: &Doc, b: &Book) -> bool {
        self.uid == b.meta.uid
            && self.identity == b.identity.subset(d.items.iter().map(|i| i.id))
            && self.ix == b.index()
            && self.original == *d
            && self.source == b.tech
    }
    fn changed(&self) -> bool {
        self.data != self.source || self.doc != self.original
    }
    fn place(&mut self, b: &Book, air: bool, number: u8, at: Pt) -> Result<u32, String> {
        let item = Item {
            kind: kind(air),
            a: at,
            b: at,
            ..Default::default()
        };
        let mut next = kern::apply(&self.doc, &[Op::Add { item }])?;
        if let Some(h) = &b.house {
            h.unique(&mut next);
            h.check(&next)?;
        }
        let id = next.items.last().ok_or("Punkt fehlt.")?.id;
        self.data.assign(id, air, number);
        self.doc = next;
        Ok(id)
    }
    fn checked(&self, d: &Doc, b: &Book) -> Result<Book, String> {
        if !self.fresh(d, b) {
            return Err("Der Plan hat sich geändert. Technik bitte neu öffnen.".into());
        }
        kern::validate(&self.doc)?;
        if let Some(h) = &b.house {
            h.check(&self.doc)?;
        }
        self.data.validate()?;
        let mut next = b.clone();
        next.tech = self.data.clone();
        next.tech.sync(&self.doc, next.house.as_ref());
        if next.tech != self.data {
            return Err("Zu einem Technikpunkt fehlt das passende Objekt.".into());
        }
        Ok(next)
    }
}

#[derive(Default)]
pub struct Workspace {
    pub open: bool,
    pub air: bool,
    pub selected: Option<u32>,
    draft: Option<Draft>,
    number: u8,
    pan: Vec2,
    zoom: f32,
    placing: bool,
    drag: bool,
    solo: bool,
}

impl Workspace {
    pub fn pending(&self) -> bool {
        self.draft.as_ref().is_some_and(Draft::changed)
    }

    fn select(&mut self, data: &Systems, id: u32, air: bool) {
        self.selected = Some(id);
        self.air = air;
        if let Some(n) = data.get(id) {
            self.number = n.group;
        }
        self.placing = false;
        self.drag = false;
    }

    fn first(&mut self, d: &Draft) {
        let mut ids = d
            .doc
            .items
            .iter()
            .filter(|v| v.kind == kind(self.air))
            .map(|v| v.id);
        let first = ids.next();
        self.selected = ids.next().or(first);
        self.number = self
            .selected
            .and_then(|id| d.data.get(id))
            .map_or(1, |n| n.group);
        self.placing = false;
        self.drag = false;
    }
}

fn enabled_button(ui: &mut Ui, width: f32, label: &str, enabled: bool, primary: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| button(ui, width, label, primary))
        .inner
        .clicked()
}

impl Plan {
    pub fn technik_ui(&mut self, c: &Context) {
        let mut w = std::mem::take(&mut self.tech);
        // Ein Wechsel der Ansicht darf einen noch nicht übernommenen Entwurf
        // weder mit neuer Geometrie vermischen noch unbemerkt löschen.
        if let Some(old) = w
            .draft
            .as_ref()
            .filter(|e| e.changed() && !e.fresh(&self.doc, &self.book))
        {
            let ix = old.ix;
            let other_floor = self.book.index() != ix
                && self
                    .book
                    .house
                    .as_ref()
                    .is_some_and(|h| ix < h.levels.len());
            let mut discard = false;
            let mut back = false;
            CentralPanel::default().frame(Frame::new().fill(PAPER).inner_margin(32)).show(c,|ui|{
                ui.label(bold(format!("Offene Technikvorschau · {}",self.book.level_name(ix)),19.));
                ui.add_space(8.);
                ui.label(if other_floor {
                    "Die Vorschau liegt auf einer anderen Ebene. Wechsle zurück, um dort weiterzuarbeiten."
                }else{
                    "Der Plan hat sich seit der Vorschau geändert. Stelle den früheren Planstand wieder her oder verwirf die Vorschau."
                });
                ui.add_space(12.);
                ui.horizontal(|ui|{
                    if other_floor {back=button(ui,174.,"Zur Vorschau",true).clicked();}
                    discard=button(ui,184.,"Vorschau verwerfen",false).clicked();
                });
            });
            if back {
                self.switch_floor(ix);
            }
            if discard {
                w.draft = None;
                w.placing = false;
            }
            w.open = true;
            self.tech = w;
            return;
        }
        let mut d = if let Some(draft) = w.draft.take().filter(|e| e.fresh(&self.doc, &self.book)) {
            draft
        } else {
            w.zoom = 1.;
            w.pan = Vec2::ZERO;
            Draft::new(&self.doc, &self.book)
        };
        if !w
            .selected
            .and_then(|id| find(&d.doc, id))
            .is_some_and(|p| p.kind == kind(w.air))
        {
            let place = w.placing;
            let number = w.number;
            w.first(&d);
            if w.selected.is_none() {
                w.number = number.max(1);
            }
            w.placing = place;
        } else if w.number == 0 {
            w.number = w
                .selected
                .and_then(|id| d.data.get(id))
                .map_or(1, |n| n.group);
        }
        let changed = d.changed();
        let mut level = d.ix;
        let (mut apply, mut reset, mut save) = (false, false, false);
        let mut undo = None;
        let roomy = c.screen_rect().width() > 1150.;
        let strip = || {
            Frame::new()
                .fill(WHITE)
                .stroke(Stroke::new(1f32, EDGE))
                .inner_margin(Margin::symmetric(14, 0))
        };
        TopBottomPanel::top("technik_kopf")
            .exact_height(54.)
            .frame(strip())
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    for (air, sym, label) in [(false, "light", "Elektro"), (true, "air", "Luft")] {
                        if key(
                            ui,
                            if air { 78. } else { 98. },
                            34.,
                            sym,
                            label,
                            w.air == air,
                            false,
                        )
                        .clicked()
                            && w.air != air
                        {
                            w.air = air;
                            w.first(&d);
                        }
                    }
                    ui.separator();
                    if let Some(h) = &self.book.house {
                        ui.add_enabled_ui(!changed, |ui| {
                            ComboBox::from_id_salt("technik_stock")
                                .width(78.)
                                .selected_text(self.book.level_name(level))
                                .show_ui(ui, |ui| {
                                    for ix in 0..h.levels.len() {
                                        ui.selectable_value(
                                            &mut level,
                                            ix,
                                            self.book.level_name(ix),
                                        );
                                    }
                                });
                        })
                        .response
                        .on_disabled_hover_text("Zuerst die Vorschau übernehmen oder verwerfen.");
                    }
                    if key(
                        ui,
                        if roomy { 155. } else { 101. },
                        34.,
                        "plus",
                        if !roomy {
                            "Setzen"
                        } else if w.air {
                            "Auslass setzen"
                        } else {
                            "Leuchte setzen"
                        },
                        w.placing,
                        false,
                    )
                    .clicked()
                    {
                        w.placing = !w.placing;
                    }
                    if key(ui, 34., 32., "fit", "", false, false)
                        .on_hover_text("Grundriss einpassen")
                        .clicked()
                    {
                        w.zoom = 1.;
                        w.pan = Vec2::ZERO;
                    }
                    if ui.available_width() > 383.
                        && ui
                            .add_enabled(!changed, Button::new("3D-Netz"))
                            .on_hover_text("Geschossübergreifende Leitungsnetze")
                            .clicked()
                    {
                        self.open_network();
                    }
                    if ui.available_width() > 418. {
                        for (redo, sym, label, available) in [
                            (false, "undo", "Rückgängig", !self.back.is_empty()),
                            (true, "redo", "Wiederholen", !self.future.is_empty()),
                        ] {
                            if ui
                                .add_enabled_ui(available && !changed, |ui| {
                                    key(ui, 32., 32., sym, "", false, false)
                                })
                                .inner
                                .on_hover_text(label)
                                .clicked()
                            {
                                undo = Some(redo);
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        apply = enabled_button(ui, 118., "Übernehmen", changed, true);
                        reset = enabled_button(ui, 102., "Verwerfen", changed, false);
                        if ui.available_width() > 109. {
                            ui.label(
                                bold(if changed { "Vorschau" } else { "Modellstand" }, 12.)
                                    .color(if changed { COPPER } else { SUB }),
                            );
                        }
                    });
                });
            });

        TopBottomPanel::bottom("technik_fuss")
            .exact_height(43.)
            .frame(strip())
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let mut sums = [0.; 2];
                    for n in &d.data.nodes {
                        sums[n.air as usize] += n.value
                    }
                    let count = lines(&d.doc, self.book.house.as_ref())
                        .flat_map(|p| p.items.iter())
                        .filter(|p| matches!(p.kind, Kind::Light | Kind::Air))
                        .count();
                    ui.label(bold("Alle Ebenen", 12.));
                    ui.separator();
                    ui.label(bold(format!("Elektro   {}", value(sums[0], false)), 13.).color(TEAL));
                    ui.separator();
                    ui.label(bold(format!("Luft   {}", value(sums[1], true)), 13.).color(COPPER));
                    ui.separator();
                    ui.label(txt(format!("{} / {count} zugeordnet", d.data.nodes.len())));
                    // ELT-04
                    if ui.available_width() > 420.
                        && ui
                            .add_enabled(!changed, Button::new("Verteilung"))
                            .on_hover_text("Stromkreise, Phasen und Leistungssummen")
                            .clicked()
                    {
                        self.open_elektro();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        save = ui
                            .add_enabled_ui(!changed && count > 0, |ui| {
                                key(ui, 112., 31., "export", "CSV-Liste", false, false)
                            })
                            .inner
                            .on_hover_text("Technik aller Geschosse als CSV speichern")
                            .on_disabled_hover_text("Nur den übernommenen Planstand exportieren.")
                            .clicked();
                        if ui.available_width() > 190. {
                            ui.label(txt("Entwurfswerte im Grundriss"));
                        }
                    });
                });
            });
        SidePanel::right("technik_eigenschaften")
            .exact_width(if roomy { 314. } else { 288. })
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(16),
            )
            .show(c, |ui| {
                ScrollArea::vertical()
                    .id_salt(("technik_inhalt", w.air))
                    .auto_shrink([false, false])
                    .show(ui, |ui| inspector(ui, &mut w, &mut d));
            });
        let mut error = None;
        CentralPanel::default()
            .frame(Frame::new().fill(PAPER).inner_margin(13))
            .show(c, |ui| {
                if let Err(e) = canvas(ui, &mut w, &mut d, &self.book) {
                    error = Some(e);
                }
            });
        if let Some(e) = error {
            self.note(e, true);
        }
        if reset {
            d = Draft::new(&self.doc, &self.book);
            w.first(&d);
        } else if apply {
            if self.proposal.is_some() || self.job.is_some() {
                self.note("Bitte zuerst den Grundrissauftrag abschließen.", true);
            } else {
                match d.checked(&self.doc, &self.book) {
                    Ok(book) => match self.try_commit_all(d.doc.clone(), book, true) {
                        Ok(()) => {
                            d = Draft::new(&self.doc, &self.book);
                            w.placing = false;
                            self.note("Technik in den Plan übernommen.", false);
                        }
                        Err(e) => self.note(e, true),
                    },
                    Err(e) => self.note(e, true),
                }
            }
        } else if let Some(redo) = undo.filter(|_| !d.changed()) {
            self.history(redo);
            d = Draft::new(&self.doc, &self.book);
            w.first(&d);
        } else if level != d.ix && !d.changed() && self.switch_floor(level) {
            d = Draft::new(&self.doc, &self.book);
            w.first(&d);
            w.zoom = 1.;
            w.pan = Vec2::ZERO;
        } else if save && !d.changed() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("CSV", &["csv"])
                .set_file_name(format!("{}-Technik.csv", self.book.meta.stem()))
                .save_file()
            {
                match crate::dateien::publish(
                    &path,
                    self.book.tech.csv(&self.doc, &self.book).as_bytes(),
                    |_| Ok(()),
                ) {
                    Ok(()) => self.note(format!("Gespeichert   {}", path.display()), false),
                    Err(e) => self.note(e.to_string(), true),
                }
            }
        }
        w.draft = Some(d);
        w.open = true;
        self.tech = w;
    }
}

fn inspector(ui: &mut Ui, w: &mut Workspace, d: &mut Draft) {
    let air = w.air;
    let ink = color(air);
    let group_name = title(air);
    let selected = w.selected.and_then(|id| find(&d.doc, id));
    let object = selected.and_then(|i| d.data.get(i.id)).cloned();
    let width = ui.available_width();
    ui.label(bold(if air { "Luftauslass" } else { "Leuchte" }, 19.));
    if let Some(v) = selected {
        ui.label(txt(format!(
            "{}-{:02}    ·    X {} m    Y {} m",
            prefix(air),
            v.id,
            dec(v.a.x, 2),
            dec(v.a.y, 2)
        )));
    } else {
        ui.label(txt("Im Grundriss einen Punkt setzen."));
    }
    ui.add_space(6.);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(120.);
            ui.label(txt(group_name));
            let n = object.as_ref().map_or(w.number, |n| n.group);
            ComboBox::from_id_salt(("technik_group", air))
                .width(113.)
                .selected_text(if selected.is_some() && object.is_none() {
                    "Offen".into()
                } else {
                    group(air, n)
                })
                .show_ui(ui, |ui| {
                    let routes = d.data.routes(&d.doc, air);
                    let mut keys: Vec<u8> = routes.keys().copied().collect();
                    if let Some(free) = (1..=99).find(|v| !keys.contains(v)) {
                        keys.push(free);
                    }
                    if keys.len() == 1 {
                        keys.push(2)
                    }
                    for k in keys {
                        let label = if routes.contains_key(&k) {
                            group(air, k)
                        } else {
                            format!("+  {} anlegen", group(air, k))
                        };
                        if ui
                            .selectable_label(object.as_ref().is_some_and(|v| v.group == k), label)
                            .clicked()
                        {
                            w.number = k;
                            if let Some(p) = selected {
                                d.data.assign(p.id, air, k);
                            }
                        }
                    }
                    if let Some(p) = selected.filter(|_| object.is_some()) {
                        ui.separator();
                        if ui.button("Zuordnung lösen").clicked() {
                            d.data.assign(p.id, air, 0);
                        }
                    }
                });
        });
        ui.vertical(|ui| {
            ui.set_width((width - 130.).max(95.));
            ui.label(txt(if air { "Volumenstrom" } else { "Leistung" }));
            if let Some(n) = w.selected.and_then(|id| d.data.get_mut(id)) {
                ui.push_id(n.id, |ui| {
                    let edit = DragValue::new(&mut n.value)
                        .speed(0.5)
                        .max_decimals(2)
                        .range(0.0..=1_000_000.)
                        .suffix(format!(" {}", unit(air)))
                        .custom_formatter(|v, _| {
                            dec(v, 2)
                                .trim_end_matches('0')
                                .trim_end_matches(',')
                                .to_owned()
                        })
                        .custom_parser(|s| {
                            s.trim()
                                .replace(',', ".")
                                .parse::<f64>()
                                .ok()
                                .filter(|n| n.is_finite())
                        });
                    ui.add_sized(vec2((width - 135.).max(90.), 28.), edit)
                        .on_hover_text("Zum Ändern ziehen oder den Wert anklicken und eingeben.");
                });
            } else {
                ui.label(txt("Gruppe wählen"));
            }
        });
    });
    if let Some(p) = selected.filter(|_| object.is_none()) {
        if button(
            ui,
            width,
            &format!("{} zuordnen", group(air, w.number)),
            true,
        )
        .clicked()
        {
            d.data.assign(p.id, air, w.number);
        }
    }
    let routes = d.data.routes(&d.doc, air);
    if d.changed() {
        let was = d.source.routes(&d.original, air);
        let r = was.get(&w.number);
        let before = r.map_or(0., |r| r.total);
        let now = routes.get(&w.number).map_or(0., |r| r.total);
        let len = r.map_or(0., |r| r.length);
        let new_len = routes.get(&w.number).map_or(0., |r| r.length);
        ui.label(
            bold(
                format!(
                    "{} → {}    ·    {} → {}",
                    value(before, air),
                    value(now, air),
                    metres(len),
                    metres(new_len)
                ),
                12.,
            )
            .color(ink),
        );
    }
    ui.add_space(6.);
    ui.separator();
    ui.add_space(5.);
    ui.horizontal(|ui| {
        ui.label(bold("Trassenverlauf", 15.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(bold(group(air, w.number), 13.).color(ink));
        });
    });
    let current = routes.get(&w.number);
    let mut swap = None;
    if let Some(route) = current {
        let entries: HashMap<_, _> = d.data.nodes.iter().map(|n| (n.id, n.value)).collect();
        ScrollArea::vertical()
            .id_salt(("tech_order", air, w.number))
            .max_height(207.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (ix, id) in route.ids.iter().copied().enumerate() {
                    let active = w.selected == Some(id);
                    let (r, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
                    if active || response.hovered() {
                        ui.painter()
                            .rect_filled(r, 5, if active { SOFT } else { PAPER });
                    }
                    let y = r.center().y;
                    let x = r.left();
                    ui.painter().circle_filled(
                        pos2(x + 16., y),
                        10.,
                        if active { ink } else { MIST },
                    );
                    ui.painter().text(
                        pos2(x + 16., y),
                        Align2::CENTER_CENTER,
                        (ix + 1).to_string(),
                        sem(11.),
                        if active { WHITE } else { SUB },
                    );
                    ui.painter().text(
                        pos2(x + 37., y),
                        Align2::LEFT_CENTER,
                        format!("{}-{id:02}", prefix(air)),
                        sem(13.),
                        INK,
                    );
                    ui.painter().text(
                        pos2(x + 92., y),
                        Align2::LEFT_CENTER,
                        if ix == 0 {
                            "Start".into()
                        } else {
                            metres(length(&route.paths[ix]))
                        },
                        FontId::proportional(12.),
                        SUB,
                    );
                    ui.painter().text(
                        pos2(r.right() - 8., y),
                        Align2::RIGHT_CENTER,
                        value(entries[&id], air),
                        sem(12.),
                        ink,
                    );
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        w.select(&d.data, id, air);
                    }
                }
            });
        if let Some(ix) = route.ids.iter().position(|id| Some(*id) == w.selected) {
            let id = route.ids[ix];
            ui.horizontal(|ui| {
                if enabled_button(ui, (width - 8.) / 2., "Nach vorn", ix > 0, false) {
                    swap = Some((id, route.ids[ix - 1]));
                }
                if enabled_button(
                    ui,
                    (width - 8.) / 2.,
                    "Nach hinten",
                    ix + 1 < route.ids.len(),
                    false,
                ) {
                    swap = Some((id, route.ids[ix + 1]));
                }
            });
            ui.add_space(5.);
            if ix > 0 {
                if let Some(n) = d.data.get_mut(id) {
                    ui.label(txt(format!("Abschnitt {} → {}", ix, ix + 1)));
                    ui.horizontal_wrapped(|ui| {
                        for (v, s) in [
                            (Bend::Across, "X → Y"),
                            (Bend::Down, "Y → X"),
                            (Bend::Direct, "Direkt"),
                        ] {
                            ui.selectable_value(&mut n.bend, v, s);
                        }
                    });
                    if n.via.is_some() && ui.link("Zwischenpunkt entfernen").clicked() {
                        n.via = None;
                    }
                    ui.label(txt(
                        "Die Raute im Plan verschiebt den Zwischenpunkt im 5-cm-Raster.",
                    ));
                }
            } else {
                ui.label(txt(
                    "Startpunkt der Trasse. Für den Verlauf den nächsten Punkt wählen.",
                ));
            }
        }
    } else {
        ui.label(txt(
            "Punkte derselben Gruppe verbinden sich in der Reihenfolge ihrer Zuordnung.",
        ));
    }
    if let Some((a, b)) = swap {
        d.data.swap(a, b);
    }
    ui.add_space(6.);
    ui.separator();
    ui.add_space(4.);
    ui.label(bold(if air { "Luftsysteme" } else { "Stromkreise" }, 15.));
    for (number, r) in &routes {
        let label = format!(
            "{}     ·     {} Pkt.     ·     {}     ·     {}",
            group(air, *number),
            r.ids.len(),
            value(r.total, air),
            metres(r.length)
        );
        if ui
            .selectable_label(*number == w.number, bold(label, 12.).color(ink))
            .clicked()
        {
            w.select(&d.data, r.ids[0], air);
        }
    }
    let used: HashSet<_> = routes
        .values()
        .flat_map(|r| r.ids.iter().copied())
        .collect();
    let free: Vec<_> = d
        .doc
        .items
        .iter()
        .filter(|p| p.kind == kind(air) && !used.contains(&p.id))
        .collect();
    if !free.is_empty() {
        ui.label(txt(format!("Noch offen   ·   {}", free.len())));
        ui.horizontal_wrapped(|ui| {
            for p in &free {
                if ui
                    .selectable_label(
                        w.selected == Some(p.id),
                        format!("{}-{:02}", prefix(air), p.id),
                    )
                    .clicked()
                {
                    w.select(&d.data, p.id, air);
                }
            }
        });
        if button(
            ui,
            width,
            &format!("Alle offenen zu {}", group(air, w.number)),
            false,
        )
        .clicked()
        {
            for p in free {
                d.data.assign(p.id, air, w.number);
            }
        }
    }
    ui.add_space(6.);
    ui.label(txt(
        "Länge zwischen den Punkten in dieser Ebene, ohne Zuleitung und Steigstrecken.",
    ));
}

fn v(p: Pt) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}
fn canvas(ui: &mut Ui, w: &mut Workspace, d: &mut Draft, b: &Book) -> Result<(), String> {
    let active = d.data.routes(&d.doc, w.air);
    let route = active.get(&w.number);
    let ink = color(w.air);
    let width = ui.available_width();
    let (bar, _) = ui.allocate_exact_size(vec2(width, 61.), Sense::hover());
    let p = ui.painter();
    p.rect(bar, 7, WHITE, Stroke::new(1f32, EDGE), StrokeKind::Inside);
    let totals = [
        (title(w.air), group(w.air, w.number)),
        (
            if w.air { "Auslässe" } else { "Leuchten" },
            route.map_or(0, |r| r.ids.len()).to_string(),
        ),
        (
            if w.air { "Volumenstrom" } else { "Leistung" },
            value(route.map_or(0., |r| r.total), w.air),
        ),
        ("Trassenlänge", metres(route.map_or(0., |r| r.length))),
    ];
    for (j, (label, text)) in totals.into_iter().enumerate() {
        let x = bar.left() + width * j as f32 / 4.;
        if j > 0 {
            p.vline(
                x,
                bar.top() + 12. ..=bar.bottom() - 12.,
                Stroke::new(1f32, EDGE),
            );
        }
        p.text(
            pos2(x + 14., bar.top() + 10.),
            Align2::LEFT_TOP,
            label,
            sem(11.5),
            SUB,
        );
        p.text(
            pos2(x + 14., bar.top() + 27.),
            Align2::LEFT_TOP,
            text,
            sem(if width > 580. { 19. } else { 16. }),
            if j == 0 { ink } else { INK },
        );
    }
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, (ui.available_height() - 32.).max(60.)),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    let p = &painter;
    p.rect(rect, 7, WHITE, Stroke::new(1f32, EDGE), StrokeKind::Inside);
    let plate = b
        .house
        .as_ref()
        .and_then(|h| h.levels.get(h.active))
        .map(|l| l.plate.outline.as_slice())
        .unwrap_or_default();
    let mut bounds = Rect::NOTHING;
    let mut background = Doc::default();
    for pt in plate {
        bounds.extend_with(v(*pt).to_pos2());
    }
    for i in &d.original.items {
        if i.kind == Kind::Dim {
            continue;
        }
        bounds.extend_with(v(i.a).to_pos2());
        if !matches!(i.kind, Kind::Light | Kind::Air) {
            bounds.extend_with(v(i.b).to_pos2());
            background.items.push(i.clone());
        }
    }
    if !bounds.is_finite() {
        bounds = Rect::from_min_max(pos2(0., 0.), pos2(12., 8.));
    }
    let base = ((rect.width() - 90.) / bounds.width().max(4.))
        .min((rect.height() - 94.) / bounds.height().max(3.))
        .max(0.001);
    let center = rect.center();
    if response.hovered() {
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel != 0. {
            let old = w.zoom;
            w.zoom = (old * (wheel * 0.0035).exp()).clamp(0.25, 12.);
            let t = response.hover_pos().unwrap_or(center) - center;
            w.pan = t - (t - w.pan) * (w.zoom / old);
        }
    }
    let scale = base * w.zoom;
    let origin = center + w.pan - bounds.center().to_vec2() * scale;
    let map = |a: Pt| origin + v(a) * scale;
    let model = |q: Pos2| {
        let xy = (q - origin) / scale;
        Pt::new(
            (xy.x as f64 * 20.).round() / 20.,
            (xy.y as f64 * 20.).round() / 20.,
        )
    };
    let mut step = scale;
    while step < 24. {
        step *= 2.;
    }
    while step > 70. {
        step *= 0.5;
    }
    let mut x = rect.left() + (origin.x - rect.left()).rem_euclid(step);
    while x < rect.right() {
        let mut y = rect.top() + (origin.y - rect.top()).rem_euclid(step);
        while y < rect.bottom() {
            p.circle_filled(pos2(x, y), 0.8, EDGE);
            y += step;
        }
        x += step;
    }
    if plate.len() > 2 {
        p.add(Shape::closed_line(
            plate.iter().copied().map(map).collect(),
            Stroke::new(1f32, SUB),
        ));
    }
    crate::planbild::draw(p, &background, origin, scale, None, &[], None);
    if let Some(h) = &b.house {
        for stair in &h.stairs {
            if h.active == stair.lower || h.active == stair.lower + 1 {
                crate::treppen_ui::draw_stair(
                    p,
                    origin,
                    scale,
                    stair,
                    h.active != stair.lower,
                    false,
                );
            }
        }
    }
    p.rect_filled(rect.shrink(1.), 6, Color32::from_white_alpha(66));
    let other = d.data.routes(&d.doc, !w.air);
    let mut handle = None;
    for (air, routes) in [(!w.air, &other), (w.air, &active)] {
        if w.solo && air != w.air {
            continue;
        }
        for (&number, r) in routes {
            let focus = air == w.air && w.number == number;
            let paint = if focus {
                color(air)
            } else {
                color(air).gamma_multiply(0.68)
            };
            for (&id, path) in r.ids.iter().zip(&r.paths) {
                if path.len() < 2 {
                    continue;
                }
                let selected = w.selected == Some(id);
                let pts: Vec<_> = path.iter().copied().map(map).collect();
                p.add(Shape::line(
                    pts.clone(),
                    Stroke::new(if selected { 8f32 } else { 6f32 }, WHITE),
                ));
                p.add(Shape::line(
                    pts,
                    Stroke::new(
                        if selected {
                            3.8f32
                        } else if focus {
                            2.8f32
                        } else {
                            2f32
                        },
                        paint,
                    ),
                ));
                if selected {
                    let longest = path
                        .windows(2)
                        .max_by(|a, b| a[0].dist(a[1]).total_cmp(&b[0].dist(b[1])))
                        .unwrap();
                    let xy = d
                        .data
                        .get(id)
                        .and_then(|n| n.via)
                        .unwrap_or((longest[0] + longest[1]) * 0.5);
                    handle = Some(map(xy));
                }
            }
        }
    }
    let nodes: HashMap<_, _> = d.data.nodes.iter().map(|n| (n.id, n)).collect();
    let mut targets = Vec::<(Rect, u32, bool)>::new();
    let mut labels = Vec::new();
    for air in [!w.air, w.air] {
        if air != w.air && w.solo {
            continue;
        }
        for point in d.doc.items.iter().filter(|i| i.kind == kind(air)) {
            let q = map(point.a);
            if !rect.expand(20.).contains(q) {
                continue;
            }
            let selected = w.selected == Some(point.id);
            let n = nodes.get(&point.id);
            let col = if n.is_some() { color(air) } else { SUB };
            let radius = if selected {
                16.
            } else if air == w.air {
                14.
            } else {
                12.
            };
            if selected {
                p.circle_filled(q, 23., col.gamma_multiply(0.18));
            }
            p.circle(q, radius + 1.6, WHITE, Stroke::NONE);
            p.circle(
                q,
                radius,
                if selected { col } else { WHITE },
                Stroke::new(2f32, col),
            );
            crate::symbol::icon(
                p,
                q,
                if air { "air" } else { "light" },
                if selected { WHITE } else { col },
            );
            targets.push((Rect::from_center_size(q, vec2(34., 34.)), point.id, air));
            let label = if let Some(row) = n {
                format!(
                    "{}-{:02}   ·   {}",
                    prefix(air),
                    point.id,
                    value(row.value, air)
                )
            } else {
                format!("{}-{:02}   ·   offen", prefix(air), point.id)
            };
            labels.push((q, label, col, point.id, air, selected));
        }
    }
    if let Some(q) = handle {
        p.add(Shape::convex_polygon(
            [vec2(0., -8.), vec2(8., 0.), vec2(0., 8.), vec2(-8., 0.)]
                .map(|d| q + d)
                .to_vec(),
            WHITE,
            Stroke::new(2.4f32, ink),
        ));
    }
    labels.sort_by_key(|v| (!v.5, v.4 != w.air));
    for (q, label, col, id, air, selected) in labels {
        if targets.len() > 450 && !selected {
            break;
        }
        let g = p.layout_no_wrap(
            label,
            sem(if w.air == air { 12. } else { 11. }),
            if selected { WHITE } else { col },
        );
        let size = g.size() + vec2(16., 9.);
        let positions = [
            vec2(0., -23. - size.y / 2.),
            vec2(0., 23. + size.y / 2.),
            vec2(24. + size.x / 2., 0.),
            vec2(-24. - size.x / 2., 0.),
        ];
        if let Some(r) = positions
            .into_iter()
            .map(|delta| Rect::from_center_size(q + delta, size))
            .find(|r| {
                rect.shrink(3.).contains_rect(*r)
                    && !targets.iter().any(|(t, _, _)| r.expand(2.).intersects(*t))
                    && !handle.is_some_and(|h| r.expand(10.).contains(h))
            })
        {
            p.rect(
                r,
                5,
                if selected { col } else { WHITE },
                Stroke::new(1f32, if selected { col } else { EDGE }),
                StrokeKind::Inside,
            );
            p.galley(r.center() - g.size() / 2., g, col);
            targets.push((r, id, air));
        }
    }
    let pointer = response.interact_pointer_pos().or(response.hover_pos());
    let hit = pointer.and_then(|m| targets.iter().rev().find(|(r, _, _)| r.contains(m)));
    let handle_hit = |pt: Pos2| handle.is_some_and(|pos| pos.distance(pt) < 13.);
    if response.drag_started() {
        w.drag = ui
            .input(|i| i.pointer.press_origin())
            .is_some_and(handle_hit);
    }
    if response.dragged() {
        if w.drag {
            if let (Some(q), Some(id)) = (pointer, w.selected) {
                if let Some(n) = d.data.get_mut(id) {
                    n.via = Some(model(q));
                }
            }
        } else {
            w.pan += response.drag_delta();
        }
    }
    if response.drag_stopped() {
        w.drag = false
    }
    if response.secondary_clicked() {
        w.placing = false;
    }
    if response.hovered() {
        if let Some(q) = pointer {
            let cursor = if handle_hit(q) {
                CursorIcon::Grab
            } else if hit.is_some() {
                CursorIcon::PointingHand
            } else if w.placing {
                CursorIcon::Crosshair
            } else {
                CursorIcon::Grab
            };
            ui.ctx().set_cursor_icon(cursor);
            if w.placing && hit.is_none() {
                let xy = model(q);
                p.circle_stroke(map(xy), 15., Stroke::new(1.5f32, ink));
                p.text(
                    q + vec2(20., 20.),
                    Align2::LEFT_CENTER,
                    format!("{}  ·  {} m", dec(xy.x, 2), dec(xy.y, 2)),
                    sem(12.),
                    ink,
                );
            }
        }
    }
    if response.clicked() {
        if let Some((_, id, air)) = hit {
            w.select(&d.data, *id, *air);
        } else if let Some(q) = pointer.filter(|q| w.placing && !handle_hit(*q)) {
            let id = d.place(b, w.air, w.number, model(q))?;
            w.selected = Some(id);
        }
    }
    ui.horizontal(|ui| {
        ui.checkbox(&mut w.solo, if w.air { "Nur Luft" } else { "Nur Elektro" });
        ui.separator();
        let hint = if w.placing {
            "Klick setzt einen Punkt   ·   Rechtsklick beendet"
        } else if width > 690. {
            "Punkt wählen   ·   Raute ziehen   ·   Mausrad zoomt   ·   Fläche ziehen verschiebt"
        } else {
            "Punkt wählen   ·   Raute ziehen   ·   Mausrad zoomt"
        };
        ui.label(txt(hint));
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{beispiel, detail};

    fn house() -> (Doc, Book) {
        let d = beispiel::haus();
        let mut h = House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        let mut b = Book {
            house: Some(h),
            ..Default::default()
        };
        b.tech = Systems::sample(&d, &b);
        (d, b)
    }

    #[test]
    fn floor_routes_are_separate_and_round_trip_with_csv() {
        let (mut d, mut b) = house();
        let light = &b.tech.routes(&d, false)[&1];
        assert_eq!(light.ids, [31, 32, 33, 34]);
        assert_eq!(light.total, 96.);
        assert!((light.length - 13.55).abs() < 1e-8);
        let air = &b.tech.routes(&d, true)[&1];
        assert_eq!(air.total, 70.);
        assert!((air.length - 5.175).abs() < 1e-8);
        let csv = b.tech.csv(&d, &b);
        assert!(csv.contains("31;24,00;W;0,000"));
        assert!(!csv.contains("'-0,000"));
        assert!(csv.contains("EG;E-01;2;Leuchte;32;18,00;W;5,750"));
        assert!(csv.contains("1. OG;L-01;2;Luftauslass;"));
        b.house.as_mut().unwrap().switch(&mut d, 1);
        b.sync(&d);
        assert_eq!(b.tech.nodes.len(), 12);
        assert_eq!(csv, b.tech.csv(&d, &b));
        b.tech.nodes[1].via = Some(Pt::new(0.75, 6.25));
        let json = detail::encode(&d, &b);
        assert_eq!(detail::decode(json.as_bytes()).unwrap(), (d, b));
    }

    #[test]
    fn path_follows_points_and_editing_preserves_the_load() {
        let mut d = beispiel::haus();
        let mut s = Systems::sample(&d, &Book::default());
        s.get_mut(32).unwrap().bend = Bend::Direct;
        s.get_mut(32).unwrap().via = Some(Pt::new(2.8, 6.375));
        assert!((s.routes(&d, false)[&1].length - 13.55).abs() < 1e-8);
        d = kern::apply(
            &d,
            &[Op::Move {
                id: 31,
                dx: 0.,
                dy: 1.,
            }],
        )
        .unwrap();
        assert!((s.routes(&d, false)[&1].length - 12.55).abs() < 1e-8);
        s.swap(31, 32);
        assert!(s.get(32).unwrap().via.is_none());
        assert_eq!(s.routes(&d, false)[&1].ids, [32, 31, 33, 34]);
        s.assign(31, false, 2);
        assert_eq!(s.routes(&d, false)[&2].total, 24.);
        assert_eq!(s.routes(&d, false)[&1].total, 72.);
        assert_eq!(s.routes(&d, false)[&2].length, 0.);
    }

    #[test]
    fn preview_allocates_unique_id_and_detects_stale_geometry() {
        let (d, b) = house();
        let mut preview = Draft::new(&d, &b);
        let id = preview.place(&b, true, 3, Pt::new(3., 4.)).unwrap();
        assert!(id > 72);
        assert!(preview.changed());
        assert_eq!(b.tech.nodes.len(), 12);
        let book = preview.checked(&d, &b).unwrap();
        assert_eq!(book.tech.routes(&preview.doc, true)[&3].total, 30.);
        let moved = kern::apply(
            &d,
            &[Op::Move {
                id: 31,
                dx: 0.2,
                dy: 0.,
            }],
        )
        .unwrap();
        assert!(preview.checked(&moved, &b).is_err());
        assert!(preview.checked(&d, &book).is_err());
    }

    #[test]
    fn sync_removes_deleted_and_retyped_points_only() {
        let (mut d, mut b) = house();
        d.items.retain(|i| i.id != 31);
        d.items.iter_mut().find(|i| i.id == 35).unwrap().kind = Kind::Light;
        b.tech.sync(&d, b.house.as_ref());
        assert_eq!(b.tech.nodes.len(), 10);
        assert!(b.tech.get(31).is_none() && b.tech.get(35).is_none());
        let mut s = b.tech.clone();
        s.nodes.push(s.nodes[0].clone());
        assert!(s.validate().is_err());
        s.nodes.pop();
        s.nodes[0].value = f64::NAN;
        assert!(s.validate().is_err());
        s.nodes[0].value = 15.;
        s.nodes[0].via = Some(Pt::new(1e8, 1.));
        assert!(s.validate().is_err());
        s.nodes[0].via = None;
        s.nodes[0].group = 0;
        assert!(s.validate().is_err());
    }

    #[test]
    fn committed_model_supports_undo_and_redo() {
        let c = Context::default();
        let mut app = Plan::new(&c);
        app.replace(beispiel::haus(), "Haus");
        let mut draft = Draft::new(&app.doc, &app.book);
        draft.data.assign(31, false, 1);
        let next = draft.checked(&app.doc, &app.book).unwrap();
        app.commit_all(draft.doc, next, true);
        assert_eq!(app.book.tech.nodes.len(), 1);
        app.history(false);
        assert!(app.book.tech.nodes.is_empty());
        app.history(true);
        assert_eq!(app.book.tech.nodes[0].id, 31);
    }

    #[test]
    fn ui_places_air_point_as_preview_until_accepted() {
        let c = Context::default();
        let mut app = Plan::new(&c);
        app.replace(Doc::default(), "Leer");
        app.tech.open = true;
        let frame = |app: &mut Plan, events: Vec<Event>| {
            let _ = c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| app.technik_ui(ctx),
            );
        };
        let click = |app: &mut Plan, pos: Pos2| {
            frame(app, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    app,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            frame(app, Vec::new());
        };
        frame(&mut app, Vec::new());
        click(&mut app, pos2(153., 27.));
        assert!(app.tech.air);
        click(&mut app, pos2(285., 27.));
        assert!(app.tech.placing);
        click(&mut app, pos2(431., 403.));
        assert!(app.tech.pending());
        assert!(app.doc.items.is_empty());
        click(&mut app, pos2(1201., 27.));
        assert!(!app.tech.pending());
        assert_eq!(app.doc.items.len(), 1);
        assert_eq!(app.doc.items[0].kind, Kind::Air);
        assert_eq!(app.book.tech.routes(&app.doc, true)[&1].total, 30.);
    }
}
