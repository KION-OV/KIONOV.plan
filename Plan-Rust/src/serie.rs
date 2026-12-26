//! Öffnungsserie. Alle Sollmaße in Millimetern gelten für Rohöffnungen.
//! Der Dialog bearbeitet eine Kopie. Nur ein gültiger Gesamtstand ist übernehmbar.
use crate::{
    app::*,
    detail::Book,
    detail_ui::button,
    kern::{self, Doc, Item, Kind, Pt},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Anchor {
    A,
    #[default]
    Center,
    B,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Selection {
    #[default]
    Dimensions,
    Width,
    All,
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    name: String,
    kind: Kind,
    width: f64,
    height: f64,
    sill: f64,
    anchor: Anchor,
    hold: bool,
}
impl Profile {
    // Ein Typ hat feste Sollmaße. Die Ausrichtungsoptionen der Serie
    // bleiben Eigenschaften der einmaligen Serienbearbeitung.
    pub(crate) fn type_dimensions(&self, kind: Kind) -> Option<(&str, [f64; 3])> {
        (self.kind == kind).then_some((&self.name, [self.width, self.height, self.sill]))
    }
}

pub fn validate_profiles(profiles: &[Profile]) -> Result<(), String> {
    if profiles.len() > 100 {
        return Err("Höchstens 100 Öffnungsvorlagen je Projekt.".into());
    }
    let mut keys = BTreeSet::new();
    for p in profiles {
        if !p.kind.is_opening()
            || p.name.trim().is_empty()
            || p.name != p.name.trim()
            || p.name.chars().count() > 40
            || p.name.chars().any(char::is_control)
        {
            return Err("Für jede Öffnungsvorlage einen Namen mit 1 bis 40 Zeichen wählen.".into());
        }
        if !keys.insert((p.kind == Kind::Door, p.name.to_lowercase())) {
            return Err(format!("Die Vorlage „{}“ ist doppelt vorhanden.", p.name));
        }
        if !(1.0..=1_000_000.).contains(&p.width)
            || !(1.0..=1_000_000.).contains(&p.height)
            || !(0.0..=1_000_000.).contains(&p.sill)
            || (!p.hold && p.height + p.sill > 1_000_000.)
        {
            return Err("Maße der Öffnungsvorlage prüfen.".into());
        }
    }
    Ok(())
}

#[derive(Default)]
pub struct Editor {
    pub open: bool,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    pub all: bool,
    source: Item,
    anchor: Anchor,
    hold: bool,
    mode: Selection,
    manual: BTreeMap<u32, bool>,
    base: Option<(Doc, Book)>,
    save: bool,
    title: String,
    focus: u32,
}

fn width(i: &Item) -> f64 {
    i.a.dist(i.b)
}
fn same(a: &Item, b: &Item) -> bool {
    a.kind == b.kind
        && (width(a) - width(b)).abs() < 1e-8
        && (a.height - b.height).abs() < 1e-8
        && (a.sill - b.sill).abs() < 1e-8
}
fn code(i: &Item) -> String {
    format!(
        "{}-{:02}",
        if i.kind == Kind::Window { "F" } else { "T" },
        i.id
    )
}
fn mm(m: f64) -> String {
    format!("{:.3}", m * 1000.)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn size(i: &Item) -> String {
    format!("{} × {} / {}", mm(width(i)), mm(i.height), mm(i.sill))
}
fn quantity(n: f64, d: usize) -> String {
    let n = if n.abs() < 1e-10 { 0. } else { n };
    format!("{n:+.d$}").replace('.', ",")
}
struct Row {
    ix: usize,
    was: Item,
    now: Item,
    selected: bool,
    error: Option<String>,
}
impl Row {
    fn delta(&self) -> f64 {
        width(&self.now) * self.now.height - width(&self.was) * self.was.height
    }
    fn changed(&self) -> bool {
        self.selected && !same(&self.was, &self.now)
    }
}
#[derive(Default)]
struct Trial {
    rows: Vec<Row>,
    changed: usize,
    selected: usize,
    area: f64,
    volume: f64,
    error: Option<String>,
    result: Option<(Doc, Book)>,
}

// Trennachsen der gesamten Laibung und einer beliebig gedrehten Anschlusswand.
// Reine Randberührung ist zulässig. Der Kern prüft parallel die Wandintervalle.
pub(crate) fn crosses(i: &Item, w: &Item, depth: f64) -> bool {
    if i.sill >= w.height - 1e-8 {
        return false;
    }
    let x = i.b - i.a;
    let y = w.b - w.a;
    let u = x * (1. / width(i));
    let v = y * (1. / width(w));
    let n = Pt::new(-u.y, u.x);
    let t = Pt::new(-v.y, v.x);
    let delta = i.a + i.b - w.a - w.b;
    let proj = |d: Pt, a: Pt| (d.x * a.x + d.y * a.y).abs();
    [u, n, v, t].into_iter().all(|a| {
        proj(delta, a) < proj(x, a) + proj(y, a) + depth * proj(n, a) + w.thick * proj(t, a) - 1e-8
    })
}
pub(crate) fn check_one(d: &Doc, book: &Book, i: &Item) -> Result<(), String> {
    let wall = find(d, i.host)
        .filter(|w| w.kind == Kind::Wall)
        .ok_or("Bezugswand fehlt.")?;
    if i.height < 0.001 - 1e-9 || i.sill < 0. {
        return Err("Die Unterkante muss unter dem Sturz liegen.".into());
    }
    if i.sill + i.height > wall.height + 1e-8 {
        return Err(format!("Sturz über Wandhöhe von {} mm.", mm(wall.height)));
    }
    let u = (wall.b - wall.a) * (1. / width(wall));
    let at = |q: Pt| {
        let v = q - wall.a;
        v.x * u.x + v.y * u.y
    };
    let interval = |j: &Item| {
        let (a, b) = (at(j.a), at(j.b));
        (a.min(b), a.max(b))
    };
    let (a, b) = interval(i);
    if a < -1e-8 || b > width(wall) + 1e-8 {
        return Err(format!("Öffnung ragt über W-{:02} hinaus.", wall.id));
    }
    for other in d.items.iter().filter(|o| o.host == wall.id && o.id != i.id) {
        let (c, e) = interval(other);
        if a < e - 1e-8 && c < b - 1e-8 {
            return Err(format!("Überschneidung mit {}.", code(other)));
        }
    }
    for w in d
        .items
        .iter()
        .filter(|o| o.kind == Kind::Wall && o.id != wall.id)
    {
        if crosses(i, w, wall.thick) {
            return Err(format!("Laibung schneidet Wand W-{:02}.", w.id));
        }
    }
    crate::korrektur::details(d, book, i)
}
impl Editor {
    pub fn matching_width(&mut self) {
        self.mode = Selection::Width;
        self.manual.clear();
    }
    fn matches(&self, item: &Item) -> bool {
        match self.mode {
            Selection::Dimensions => same(item, &self.source),
            Selection::Width => (width(item) - width(&self.source)).abs() < 1e-8,
            Selection::All => true,
            Selection::None => false,
        }
    }
    fn start(doc: &Doc, book: &Book, id: u32) -> Option<Self> {
        let source = find(doc, id)?.clone();
        if !source.kind.is_opening() {
            return None;
        }
        Some(Self {
            open: true,
            width: width(&source) * 1000.,
            height: source.height * 1000.,
            sill: source.sill * 1000.,
            base: Some((doc.clone(), book.clone())),
            focus: id,
            source,
            ..Self::default()
        })
    }
    fn profile(&self) -> Profile {
        Profile {
            name: self.title.trim().into(),
            kind: self.source.kind,
            width: self.width,
            height: self.height,
            sill: self.sill,
            anchor: self.anchor,
            hold: self.hold,
        }
    }
    fn load(&mut self, p: &Profile) {
        self.width = p.width;
        self.height = p.height;
        self.sill = p.sill;
        self.hold = p.hold;
        self.anchor = p.anchor;
        self.title = p.name.clone();
        self.save = false;
    }
    fn proposed(&self, i: &Item) -> Item {
        let mut out = i.clone();
        let shift = (self.width / 1000. - width(i)) / width(i);
        if shift.abs() > 1e-12 {
            let extra = (i.b - i.a) * shift;
            match self.anchor {
                Anchor::A => out.b = i.b + extra,
                Anchor::Center => {
                    out.a = i.a - extra * 0.5;
                    out.b = i.b + extra * 0.5
                }
                Anchor::B => out.a = i.a - extra,
            }
        }
        out.sill = self.sill / 1000.;
        out.height = if self.hold {
            i.sill + i.height - out.sill
        } else {
            self.height / 1000.
        };
        if same(i, &out) {
            return i.clone();
        }
        out
    }
    fn trial(&self, doc: &Doc, book: &Book) -> Trial {
        let mut t = Trial::default();
        if !self
            .base
            .as_ref()
            .is_some_and(|(d, b)| d == doc && b == book)
        {
            t.error = Some("Plan inzwischen geändert. Serie neu öffnen.".into());
            return t;
        }
        let active = book.index();
        let mut d = doc.clone();
        let mut b = book.clone();
        // Erst alle Maße setzen, dann gemeinsam prüfen. Dabei bleiben A/B und
        // die Anschlagrichtung auch bei umgekehrt gezeichneten Türen erhalten.
        for ix in 0..book.house.as_ref().map_or(1, |h| h.levels.len()) {
            if !self.all && ix != active {
                continue;
            }
            let level = if ix == active {
                &mut d
            } else {
                &mut b.house.as_mut().unwrap().levels[ix].plan
            };
            for item in level
                .items
                .iter_mut()
                .filter(|i| i.kind == self.source.kind)
            {
                let selected = self
                    .manual
                    .get(&item.id)
                    .copied()
                    .unwrap_or_else(|| self.matches(item));
                let row = Row {
                    ix,
                    was: item.clone(),
                    now: self.proposed(item),
                    selected,
                    error: None,
                };
                if selected {
                    t.selected += 1;
                }
                if row.changed() {
                    t.changed += 1;
                    t.area += row.delta();
                    *item = row.now.clone();
                }
                t.rows.push(row);
            }
        }
        t.rows
            .sort_by_key(|r| (!self.matches(&r.was), r.ix != active, r.ix, r.was.id));
        for r in t.rows.iter_mut().filter(|r| r.changed()) {
            let level = b.house.as_ref().map_or(&d, |h| h.doc(&d, r.ix));
            let thick = find(level, r.now.host).map_or(0., |w| w.thick);
            t.volume -= r.delta() * thick;
            if let Err(e) = check_one(level, &b, &r.now) {
                t.error.get_or_insert_with(|| {
                    format!("{} · {}   {e}", book.level_name(r.ix), code(&r.was))
                });
                r.error = Some(e);
            }
        }
        if t.error.is_some() {
            return t;
        }
        if t.selected == 0 {
            t.error = Some("Mindestens eine Öffnung auswählen.".into());
            return t;
        }
        if self.save {
            let p = self.profile();
            if let Some(old) = b
                .profiles
                .iter_mut()
                .find(|q| q.kind == p.kind && q.name.to_lowercase() == p.name.to_lowercase())
            {
                *old = p
            } else {
                b.profiles.push(p)
            }
            if let Err(e) = validate_profiles(&b.profiles) {
                t.error = Some(e);
                return t;
            }
        }
        if t.changed == 0 && b.profiles == book.profiles {
            return t;
        }
        if let Err(e) = b
            .house
            .as_ref()
            .map_or_else(|| kern::validate(&d), |h| h.check(&d))
        {
            t.error = Some(e);
            return t;
        }
        b.sync(&d);
        t.result = Some((d, b));
        t
    }
}

impl Plan {
    pub fn open_series(&mut self, id: u32) {
        if self.proposal.is_some() {
            self.note("Zuerst den Zeichenvorschlag abschließen.", true);
            return;
        }
        if let Some(s) = Editor::start(&self.doc, &self.book, id) {
            *self.series = s;
        } else {
            self.note("Eine Tür oder ein Fenster auswählen.", true)
        }
    }
    fn apply_series(&mut self, t: Trial) {
        if let Some((d, b)) = t.result {
            if let Err(e) = self.try_commit_all(d, b, true) {
                self.note(e, true);
                return;
            }
            self.out.local = None;
            self.out.last_folder.clear();
            let summary = match t.changed {
                0 => "Vorlage gespeichert".into(),
                1 => "Eine Öffnung geändert".into(),
                n => format!("{n} Öffnungen geändert"),
            };
            self.note(format!("{summary}. Strg+Z nimmt die Serie zurück."), false);
        }
    }
    pub fn series_dialog(&mut self, c: &Context) {
        let mut s = std::mem::take(&mut self.series);
        let mut close = false;
        let mut commit = None;
        let screen = c.screen_rect().size();
        let w = (screen.x - 90.)
            .min(if screen.x <= 1100. { 860. } else { 1090. })
            .max(680.);
        let h = (screen.y - 116.).clamp(380., 668.);
        let panel = Frame::new()
            .fill(WHITE)
            .inner_margin(16)
            .corner_radius(14)
            .stroke(Stroke::new(1.0_f32, EDGE));
        let resp = Modal::new(Id::new("serie_bearbeiten"))
            .frame(panel)
            .show(c, |ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing = vec2(6., 5.);
                ui.horizontal(|ui| {
                    ui.label(bold(
                        if s.source.kind == Kind::Door {
                            "Türserie"
                        } else {
                            "Fensterserie"
                        },
                        21.,
                    ));
                    ui.label(txt(format!(
                        "   {}   /   {} mm",
                        code(&s.source),
                        size(&s.source)
                    )));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Schließen").clicked() {
                            close = true
                        }
                        ui.add_space(8.);
                        if self.book.house.as_ref().is_some_and(|b| b.levels.len() > 1) {
                            ui.selectable_value(&mut s.all, true, "Alle Geschosse");
                            ui.selectable_value(
                                &mut s.all,
                                false,
                                self.book.level_name(self.book.index()),
                            );
                        }
                    });
                });
                ui.separator();
                let (r, _) = ui.allocate_exact_size(vec2(w, h - 119.), Sense::hover());
                let split = r.left() + if w >= 830. { 285. } else { 252. };
                let left = Rect::from_min_max(r.min, pos2(split - 9., r.bottom()));
                let right = Rect::from_min_max(pos2(split + 11., r.top()), r.max);
                ui.painter()
                    .vline(split, r.y_range(), Stroke::new(1.0_f32, EDGE));
                let mut l = ui.new_child(UiBuilder::new().max_rect(left).id_salt("massen"));
                ScrollArea::vertical()
                    .id_salt("vorlagen")
                    .max_height(left.height())
                    .show(&mut l, |ui| {
                        s.options(ui, &self.doc, &self.book, left.height());
                    });
                let mut list = ui.new_child(UiBuilder::new().max_rect(right).id_salt("auswahl"));
                list.horizontal(|ui| {
                    for (mode, label) in [
                        (Selection::Dimensions, "Gleiche Maße"),
                        (Selection::Width, "Gleiche Breite"),
                        (Selection::All, "Alle"),
                        (Selection::None, "Keine"),
                    ] {
                        if ui
                            .selectable_label(s.mode == mode && s.manual.is_empty(), label)
                            .clicked()
                        {
                            if mode == Selection::Width {
                                s.matching_width();
                            } else {
                                s.mode = mode;
                                s.manual.clear()
                            }
                        }
                    }
                });
                let mut t = s.trial(&self.doc, &self.book);
                if self.proposal.is_some() {
                    t.result = None;
                    t.error = Some("Zeichenvorschlag zuerst abschließen.".into());
                }
                list.label(txt(format!(
                    "{} von {} gewählt    ·    Breite × Höhe / Unterkante in mm",
                    t.selected,
                    t.rows.len()
                )));
                let fresh = s.table(&mut list, &t, &self.book);
                if !fresh {
                    c.request_repaint();
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let info = (w - 310.).max(200.);
                    ui.allocate_ui_with_layout(
                        vec2(info, 42.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            if let Some(msg) = &t.error {
                                let issues = t.rows.iter().filter(|r| r.error.is_some()).count();
                                let lead = if issues == 1 {
                                    "1 Konflikt   ·   ".to_owned()
                                } else if issues > 1 {
                                    format!("{issues} Konflikte   ·   ")
                                } else {
                                    String::new()
                                };
                                ui.add(
                                    Label::new(bold(format!("{lead}{msg}"), 13.).color(RED))
                                        .truncate(),
                                )
                                .on_hover_text(msg);
                                ui.label(txt("Die gesamte Änderung bleibt gesperrt."));
                            } else if t.changed > 0 {
                                ui.label(
                                    bold(
                                        format!(
                                            "{} geändert    ·    Öffnungsfläche {} m²",
                                            t.changed,
                                            quantity(t.area, 3)
                                        ),
                                        14.,
                                    )
                                    .color(TEAL),
                                );
                                ui.label(txt(format!(
                                    "Wand netto   {} m²    /    {} m³",
                                    quantity(-t.area, 3),
                                    quantity(t.volume, 4)
                                )));
                            } else if t.result.is_some() {
                                ui.label(bold("Vorlage im Projekt speichern", 14.));
                            } else {
                                ui.label(txt("Maße ändern oder Vorlage speichern."));
                            }
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if t.changed == 0 && s.save {
                            "Vorlage speichern".into()
                        } else {
                            format!("{} übernehmen", t.changed)
                        };
                        if ui
                            .add_enabled_ui(fresh && t.result.is_some(), |ui| {
                                button(ui, 156., &label, true)
                            })
                            .inner
                            .clicked()
                        {
                            commit = Some(t)
                        }
                        if button(ui, 118., "Abbrechen", false).clicked() {
                            close = true
                        }
                    });
                });
            });
        if let Some(t) = commit {
            self.apply_series(t)
        } else if !close && !resp.should_close() {
            self.series = s;
        }
    }
}

fn elevation(ui: &mut Ui, a: &Item, b: &Item, h: f32, anchor: Anchor) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 6, PAPER);
    let k = ((h - 51.) / (a.sill + a.height).max(b.sill + b.height).max(b.sill) as f32)
        .min(r.width() * 0.34 / width(a).max(width(b)) as f32);
    for (i, tag, f, col) in [(a, "Bestand", 0.25, SUB), (b, "Ziel", 0.75, TEAL)] {
        let x = r.left() + f * r.width();
        let y = r.bottom() - 24.;
        let half = r.width() * 0.21;
        let wall = Rect::from_min_max(pos2(x - half, r.top() + 22.), pos2(x + half, y));
        p.rect_filled(wall, 2, if f < 0.5 { EDGE } else { SOFT });
        let z = y - i.sill as f32 * k;
        let w = width(i) as f32 * k;
        let diff = (width(a).max(width(b)) as f32 * k - w) * 0.5;
        let center = x + match anchor {
            Anchor::A => -diff,
            Anchor::Center => 0.,
            Anchor::B => diff,
        };
        let hole = Rect::from_min_max(
            pos2(center - w / 2., z - i.height.max(0.) as f32 * k),
            pos2(center + w / 2., z),
        );
        p.rect_filled(hole, 0, WHITE);
        p.rect_stroke(hole, 0, Stroke::new(1.5_f32, col), StrokeKind::Inside);
        p.line_segment(
            [wall.left_bottom(), wall.right_bottom()],
            Stroke::new(1.0_f32, col),
        );
        if i.kind == Kind::Door {
            p.line_segment(
                [hole.left_bottom(), hole.right_top()],
                Stroke::new(1.0_f32, col),
            );
        } else {
            p.line_segment(
                [hole.center_top(), hole.center_bottom()],
                Stroke::new(1.0_f32, col),
            );
        }
        p.text(
            pos2(x, r.top() + 11.),
            Align2::CENTER_CENTER,
            tag,
            sem(12.),
            col,
        );
        p.text(
            pos2(x, r.bottom() - 11.),
            Align2::CENTER_CENTER,
            format!("Sturz  {}", mm(i.sill + i.height)),
            sem(11.),
            col,
        );
    }
}
impl Editor {
    fn options(&mut self, ui: &mut Ui, d: &Doc, b: &Book, h: f32) {
        let active = b.index();
        let i = find(b.plan(d, self.focus), self.focus)
            .filter(|i| self.all || b.level(i.id) == active)
            .unwrap_or(&self.source);
        let goal = self.proposed(i);
        ui.label(bold(format!("{}   ·   Rohöffnung in mm", code(i)), 14.));
        elevation(ui, i, &goal, (h - 268.).clamp(94., 190.), self.anchor);
        ui.columns(3, |cs| {
            for (ix, (label, value)) in [
                ("Breite", &mut self.width),
                ("Höhe", &mut self.height),
                ("Unterkante", &mut self.sill),
            ]
            .into_iter()
            .enumerate()
            {
                let ui = &mut cs[ix];
                ui.label(txt(label));
                if ix == 1 && self.hold {
                    ui.label(bold(mm(goal.height), 14.).color(TEAL));
                } else {
                    let min = if ix == 2 { 0. } else { 1. };
                    ui.add_sized(
                        vec2(ui.available_width(), 27.),
                        DragValue::new(value)
                            .speed(1.)
                            .range(min..=1_000_000.)
                            .max_decimals(3),
                    );
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(txt("Fixpunkt"));
            for (a, label) in [
                (Anchor::A, "A"),
                (Anchor::Center, "Achse"),
                (Anchor::B, "B"),
            ] {
                ui.selectable_value(&mut self.anchor, a, label)
                    .on_hover_text(
                        "A und B sind Anfang und Ende der Öffnung. Die Achse hält die Mitte fest.",
                    );
            }
        });
        ui.checkbox(&mut self.hold, "Sturz je Öffnung halten")
            .on_hover_text(
                "Die Höhe ergibt sich aus der bisherigen Oberkante und der neuen Unterkante.",
            );
        ui.separator();
        let profiles = b
            .profiles
            .iter()
            .filter(|p| p.kind == self.source.kind)
            .collect::<Vec<_>>();
        ui.horizontal(|ui| {
            ui.label(bold("Vorlage", 13.));
            ui.add_enabled_ui(!profiles.is_empty(), |ui| {
                ComboBox::from_id_salt("serientyp")
                    .width(ui.available_width() - 4.)
                    .selected_text(if profiles.is_empty() {
                        "Keine gespeichert"
                    } else {
                        "Laden …"
                    })
                    .show_ui(ui, |ui| {
                        for p in &profiles {
                            if ui.selectable_label(false, &p.name).clicked() {
                                self.load(p);
                            }
                        }
                    });
            });
        });
        let existing = profiles
            .iter()
            .any(|p| p.name.to_lowercase() == self.title.trim().to_lowercase());
        ui.checkbox(
            &mut self.save,
            if existing {
                "Vorlage aktualisieren"
            } else {
                "Als Vorlage speichern"
            },
        );
        if self.save {
            ui.add(
                TextEdit::singleline(&mut self.title)
                    .hint_text("Name im Projekt")
                    .char_limit(40)
                    .desired_width(ui.available_width()),
            );
        } else if !self.title.is_empty() {
            ui.add(Label::new(txt(format!("Geladen   ·   {}", self.title))).truncate());
        }
    }
    fn table(&mut self, ui: &mut Ui, t: &Trial, book: &Book) -> bool {
        let mut fresh = true;
        let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::hover());
        let x = header.left();
        let w = header.width() - 12.;
        let a = x + w * 0.25;
        let b = x + w * 0.55;
        ui.painter().rect_filled(header, 4, PAPER);
        for (off, s) in [(x + 6., "Bauteil"), (a, "Bestand"), (b, "Ziel")] {
            ui.painter().text(
                pos2(off, header.center().y),
                Align2::LEFT_CENTER,
                s,
                sem(11.5),
                SUB,
            );
        }
        ui.painter().text(
            pos2(x + w - 3., header.center().y),
            Align2::RIGHT_CENTER,
            "Δ m²",
            sem(11.5),
            SUB,
        );
        ui.spacing_mut().item_spacing.y = 2.;
        ScrollArea::vertical()
            .id_salt("serie_liste")
            .auto_shrink([false, false])
            .show_rows(ui, 38., t.rows.len(), |ui, range| {
                for n in range {
                    let row = &t.rows[n];
                    let i = &row.was;
                    let (r, response) = ui.allocate_exact_size(vec2(w, 38.), Sense::click());
                    if response.clicked() {
                        self.manual.insert(i.id, !row.selected);
                        self.focus = i.id;
                        fresh = false;
                    }
                    let p = ui.painter();
                    let err = row.error.is_some();
                    let fg = if err {
                        RED
                    } else if row.selected {
                        TEAL
                    } else {
                        SUB
                    };
                    let bg = if err {
                        Color32::from_rgb(255, 239, 235)
                    } else if row.selected {
                        SOFT
                    } else if response.hovered() {
                        PAPER
                    } else {
                        WHITE
                    };
                    p.rect_filled(r, 4, bg);
                    let y = r.center().y;
                    let box_ = Rect::from_center_size(pos2(x + 14., y), vec2(15., 15.));
                    p.rect_filled(box_, 3, if row.selected { fg } else { WHITE });
                    p.rect_stroke(
                        box_,
                        3,
                        Stroke::new(1.0_f32, if row.selected { fg } else { EDGE }),
                        StrokeKind::Inside,
                    );
                    if row.selected {
                        p.add(Shape::line(
                            vec![
                                pos2(x + 10., y),
                                pos2(x + 13., y + 3.),
                                pos2(x + 18., y - 3.),
                            ],
                            Stroke::new(1.8_f32, WHITE),
                        ));
                    }
                    p.text(
                        pos2(x + 30., y - 7.),
                        Align2::LEFT_CENTER,
                        code(i),
                        sem(12.5),
                        if row.selected { fg } else { INK },
                    );
                    p.text(
                        pos2(x + 30., y + 8.),
                        Align2::LEFT_CENTER,
                        format!("{} · W-{:02}", book.level_name(row.ix), i.host),
                        FontId::proportional(10.5),
                        SUB,
                    );
                    let y0 = if err { y - 8. } else { y };
                    let fs = if w < 485. { 10.5 } else { 12. };
                    p.text(
                        pos2(a, y0),
                        Align2::LEFT_CENTER,
                        size(i),
                        FontId::proportional(fs),
                        INK,
                    );
                    if row.selected {
                        p.text(
                            pos2(b, y0),
                            Align2::LEFT_CENTER,
                            size(&row.now),
                            sem(fs),
                            fg,
                        );
                        p.text(
                            pos2(r.right() - 4., y0),
                            Align2::RIGHT_CENTER,
                            quantity(row.delta(), 3),
                            sem(fs),
                            fg,
                        );
                    } else {
                        p.text(pos2(b, y), Align2::LEFT_CENTER, "–", sem(12.), SUB);
                    }
                    if let Some(e) = &row.error {
                        p.with_clip_rect(p.clip_rect().intersect(r)).text(
                            pos2(a, y + 9.),
                            Align2::LEFT_CENTER,
                            e,
                            FontId::proportional(11.),
                            RED,
                        );
                    }
                    let details = row
                        .error
                        .as_deref()
                        .unwrap_or("Klicken zum Auswählen oder Abwählen");
                    response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!(
                            "{}   ·   {} → {} mm\n{details}",
                            code(i),
                            size(i),
                            size(&row.now)
                        ));
                }
            });
        fresh
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        beispiel,
        detail::{self, Basis},
        gebaeude::House,
    };

    fn floors(d: &Doc) -> Book {
        let mut h = House::new(d).unwrap();
        h.add(d, true).unwrap();
        Book {
            house: Some(h),
            ..Book::default()
        }
    }

    #[test]
    fn gleicher_breite_bei_unterschiedlicher_bruestung() {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        p.open_series(21);
        p.series.width = 2200.;
        p.series.sill = 850.;
        p.series.all = true;
        assert_eq!(p.series.trial(&p.doc, &p.book).changed, 2);
        p.series.matching_width();
        let t = p.series.trial(&p.doc, &p.book);
        assert_eq!(t.changed, 4);
        assert!(t.result.is_some(), "{:?}", t.error);
        assert!((t.area - 1.4).abs() < 1e-8 && (t.volume + 0.504).abs() < 1e-8);
    }

    #[test]
    fn vier_fenster_vorlage_ein_undo() {
        let mut p = Plan::new(&Context::default());
        p.book = floors(&p.doc);
        let original = p.record();
        p.open_series(21);
        p.series.width = 2200.;
        p.series.sill = 850.;
        p.series.save = true;
        p.series.title = "Hofseite".into();
        let one = p.series.trial(&p.doc, &p.book);
        assert_eq!(one.changed, 2);
        let (_, b) = one.result.unwrap();
        assert_eq!(b.house, p.book.house);
        p.series.all = true;
        let t = p.series.trial(&p.doc, &p.book);
        assert_eq!(t.changed, 4);
        assert!((t.area - 1.2).abs() < 1e-8 && (t.volume + 0.432).abs() < 1e-8);
        assert!(t.result.is_some(), "{:?}", t.error);
        p.apply_series(t);
        assert_eq!(p.back.len(), 1);
        assert_eq!(p.book.profiles.len(), 1);
        let revised = p.record();
        assert_ne!(original.book.house, revised.book.house);
        assert_eq!(original.book.index(), revised.book.index());
        let (doc, b) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
        assert_eq!(b.profiles, p.book.profiles);
        let mut other = Editor::start(&doc, &b, 18).unwrap();
        other.load(&b.profiles[0]);
        assert_eq!((other.width, other.sill), (2200., 850.));
        p.history(false);
        assert_eq!(p.doc, original.doc);
        assert_eq!(p.book, original.book);
        p.history(true);
        assert_eq!(p.doc, revised.doc);
        assert_eq!(p.book, revised.book);
    }

    #[test]
    fn ein_anschlusskonflikt_sperrt_die_ganze_serie() {
        let d = beispiel::haus();
        let b = Book::default();
        let mut s = Editor::start(&d, &b, 16).unwrap();
        s.width = 2000.;
        s.manual.insert(15, false);
        s.manual.insert(17, false);
        s.manual.insert(13, true);
        let blocked = s.trial(&d, &b);
        assert_eq!(blocked.selected, 2);
        assert!(blocked.result.is_none());
        assert!(blocked
            .rows
            .iter()
            .any(|r| r.was.id == 16 && r.error.as_ref().is_some_and(|e| e.contains("W-11"))));
        assert_eq!(d, beispiel::haus());
        s.width = 1000.;
        let (revised, _) = s.trial(&d, &b).result.unwrap();
        assert_eq!(find(&d, 17), find(&revised, 17));
        assert_eq!(find(&d, 21), find(&revised, 21));
        s.width = 3100.;
        assert!(s
            .trial(&d, &b)
            .rows
            .iter()
            .any(|r| r.error.as_ref().is_some_and(|e| e.contains("T-17"))));
        s.width = 950.;
        s.height = 3100.;
        assert!(s.trial(&d, &b).result.is_none());
    }

    #[test]
    fn sturz_und_rahmen_pruefen() {
        let d = beispiel::haus();
        let mut b = Book::default();
        let basis = Basis::read(&d, 21).unwrap();
        let mut spec = b.spec(&basis);
        spec.gap = 25.;
        b.store(&basis, &spec);
        let mut s = Editor::start(&d, &b, 21).unwrap();
        s.hold = true;
        s.sill = 800.;
        let (after, book) = s.trial(&d, &b).result.unwrap();
        let item = find(&after, 21).unwrap();
        assert!((item.height - 1.6).abs() < 1e-9);
        assert_eq!(item.a, find(&d, 21).unwrap().a);
        assert_eq!(b.windows, book.windows);
        s.sill = 2230.;
        assert!(s.trial(&d, &b).error.unwrap().contains("Rahmen"));
        s.sill = 2500.;
        assert!(s.trial(&d, &b).error.unwrap().contains("Sturz"));
        s.sill = 1000.;
        assert!(s.trial(&after, &b).result.is_none());
    }

    #[test]
    fn tueranschlag_und_bezug_bleiben_erhalten() {
        let mut d = beispiel::haus();
        let b = Book::default();
        let i = d.items.iter_mut().find(|i| i.id == 16).unwrap();
        std::mem::swap(&mut i.a, &mut i.b);
        let before = i.clone();
        let mut s = Editor::start(&d, &b, 16).unwrap();
        s.width = 950.;
        for side in [Anchor::A, Anchor::B, Anchor::Center] {
            s.anchor = side;
            let (after, _) = s.trial(&d, &b).result.unwrap();
            let j = find(&after, 16).unwrap();
            assert!(j.a.x > j.b.x);
            assert!((width(j) - 0.95).abs() < 1e-8);
            match side {
                Anchor::A => assert_eq!(j.a, before.a),
                Anchor::B => assert_eq!(j.b, before.b),
                Anchor::Center => assert!((j.a + j.b).dist(before.a + before.b) < 1e-8),
            }
        }
    }

    #[test]
    fn typvorlagen_abweisen() {
        let mut s = Editor::start(&beispiel::haus(), &Book::default(), 21).unwrap();
        assert!(validate_profiles(&[s.profile()]).is_err());
        s.title = "Nord".into();
        let mut p = s.profile();
        validate_profiles(&[p.clone()]).unwrap();
        p.name = "NORD".into();
        assert!(validate_profiles(&[s.profile(), p.clone()]).is_err());
        p.kind = Kind::Wall;
        assert!(validate_profiles(&[p.clone()]).is_err());
        p.kind = Kind::Door;
        p.height = f64::NAN;
        assert!(validate_profiles(&[p]).is_err());
    }
}
