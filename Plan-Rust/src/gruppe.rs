//! Mehrfachauswahl im Grundriss. Gespeichert werden die gewählten Kennungen
//! und der aktuelle Versatz. Vorschau und Übernahme prüfen denselben Plan.
use crate::{
    app::*,
    detail_ui::button,
    kern::{self, Doc, Item, Kind, Op, Pt},
};
use eframe::egui::*;
use std::collections::{BTreeMap, BTreeSet};

mod mass;

type Ids = BTreeSet<u32>;
const EPS: f64 = 1e-8;

#[derive(Default)]
pub struct Group {
    pub(crate) suggestion: Option<(bool, Pt, String)>,
    picked: Ids,
    masse: Box<mass::Editor>,
    press: Option<Pt>,
    frame: Option<Marquee>,
    step: Option<Step>,
}

#[derive(Clone, Copy)]
struct Marquee {
    a: Pt,
    b: Pt,
    toggle: bool,
}
#[derive(Clone, Copy, Default)]
struct Step {
    copy: bool,
    delta: Pt,
    mouse: bool,
    anchor: Option<Pt>,
}
pub(crate) struct Preview {
    pub doc: Doc,
    pub ids: BTreeMap<u32, u32>,
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn normal(v: Pt) -> Pt {
    Pt::new(-v.y, v.x)
}
fn unit(i: &Item) -> Pt {
    (i.b - i.a) * (1. / i.a.dist(i.b).max(EPS))
}

impl Marquee {
    fn crossing(self) -> bool {
        self.a.x > self.b.x
    }
    fn contains(self, i: &Item) -> bool {
        let mid = (self.a + self.b) * 0.5;
        let h = Pt::new(
            (self.a.x - self.b.x).abs() * 0.5,
            (self.a.y - self.b.y).abs() * 0.5,
        );
        let inside = |p: Pt| (p.x - mid.x).abs() <= h.x + EPS && (p.y - mid.y).abs() <= h.y + EPS;
        if matches!(i.kind, Kind::Light | Kind::Air) {
            return inside(i.a);
        }
        if i.kind == Kind::Circle {
            let r = i.a.dist(i.b);
            let x = (i.a.x - mid.x).abs();
            let y = (i.a.y - mid.y).abs();
            return if self.crossing() {
                (x - h.x).max(0.).hypot((y - h.y).max(0.)) <= r + EPS
                    && (x + h.x).hypot(y + h.y) >= r - EPS
            } else {
                x + r <= h.x + EPS && y + r <= h.y + EPS
            };
        }
        let thickness = if i.kind == Kind::Wall || i.kind.is_opening() {
            i.thick * 0.5
        } else {
            0.
        };
        let u = unit(i);
        let v = normal(u);
        let n = v * thickness;
        if !self.crossing() {
            return [i.a + n, i.a - n, i.b + n, i.b - n].into_iter().all(inside);
        }
        // Trennachsen statt der achsparallelen Hülle einer schrägen Wand.
        let diff = (i.a + i.b) * 0.5 - mid;
        [u, v, Pt::new(1., 0.), Pt::new(0., 1.)]
            .into_iter()
            .all(|q| {
                dot(diff, q).abs()
                    <= dot(i.b - i.a, q).abs() * 0.5
                        + dot(n, q).abs()
                        + q.x.abs() * h.x
                        + q.y.abs() * h.y
                        + EPS
            })
    }
}
fn expanded(doc: &Doc, picked: &Ids) -> Ids {
    let mut ids = picked.clone();
    for i in &doc.items {
        if i.kind.is_opening() && picked.contains(&i.host) {
            ids.insert(i.id);
        }
    }
    ids
}
fn toggle(ids: &mut Ids, id: u32) {
    if !ids.remove(&id) {
        ids.insert(id);
    }
}
fn shifted(mut i: Item, delta: Pt) -> Item {
    i.a = i.a + delta;
    i.b = i.b + delta;
    i
}
pub(crate) fn conflicts(a: &Item, b: &Item) -> bool {
    // Kreuzende Wände sind erlaubt, parallele Überlagerungen und ein Schnitt
    // durch die Laibung einer bestehenden Öffnung sind es nicht.
    let u = unit(a);
    let v = unit(b);
    if a.kind == Kind::Wall && b.kind == Kind::Wall {
        if dot(u, normal(v)).abs() > EPS {
            return false;
        }
    } else if a.host == b.id
        || b.host == a.id
        || a.sill >= b.height - EPS
        || b.sill >= a.height - EPS
    {
        return false;
    }
    let n = normal(u);
    let m = normal(v);
    [u, n, v, m].into_iter().all(|q| {
        dot(a.a + a.b - b.a - b.b, q).abs()
            < dot(a.b - a.a, q).abs()
                + dot(b.b - b.a, q).abs()
                + a.thick * dot(n, q).abs()
                + b.thick * dot(m, q).abs()
                - EPS
    })
}
impl Group {
    pub(crate) fn drawing(&self) -> bool {
        self.frame.is_some() || self.step.is_some()
    }
    pub(crate) fn marking(&self) -> bool {
        self.frame.is_some()
    }
    pub(crate) fn previewing(&self) -> bool {
        self.step.is_some()
    }
    pub(crate) fn area_items(&self, doc: &Doc) -> Vec<Item> {
        let Some(s) = self.step else { return vec![] };
        let ids = expanded(doc, &self.picked);
        doc.items
            .iter()
            .filter(|i| ids.contains(&i.id))
            .cloned()
            .map(|i| shifted(i, s.delta))
            .collect()
    }
}
impl Plan {
    pub fn clear_group(&mut self) {
        self.group = Group::default()
    }
    pub fn group_active(&self) -> bool {
        !self.group.picked.is_empty() && self.proposal.is_none()
    }
    pub fn start_group(&mut self, ids: &[u32]) {
        if self.proposal.is_some() {
            return;
        }
        let picked: Ids = ids.iter().copied().collect();
        if self
            .doc
            .items
            .iter()
            .filter(|i| picked.contains(&i.id))
            .count()
            != picked.len()
        {
            self.clear_group();
            self.note("Die Auswahl enthält unbekannte Bauteile.", true);
            return;
        }
        if self.tool != Tool::Select
            || self.perspective
            || self.section.open
            || self.ng.open
            || self.st.open
            || self.out.open
            || self.tech.open
            || self.tragwerk.open // STR-12
        {
            self.tool(Tool::Select);
        }
        self.select(None);
        self.drag = None;
        self.group = Group {
            picked,
            ..Group::default()
        };
    }
    pub fn preview_group(&mut self, copy: bool, delta: Pt) {
        if !self.group_active() {
            return;
        }
        self.group.masse=Default::default();
        self.group.step = Some(Step {
            copy,
            delta,
            ..Step::default()
        })
    }
    pub(crate) fn choose_group_mode(&mut self, copy: bool) {
        let old = self.group.step.unwrap_or_default();
        self.preview_group(copy, old.delta);
        if let Some(s) = &mut self.group.step {
            s.mouse = old.delta.dist(Pt::default()) < EPS;
        }
    }
    fn framed(&self, f: Marquee) -> Ids {
        let mut ids = if f.toggle {
            self.existing_selection()
        } else {
            Ids::new()
        };
        for i in self.doc.items.iter().filter(|i| f.contains(i)) {
            toggle(&mut ids, i.id)
        }
        ids
    }
    fn existing_selection(&self) -> Ids {
        let mut ids = self.group.picked.clone();
        if let Some(id) = self.sel {
            ids.insert(id);
        }
        ids
    }
    pub(crate) fn highlighted(&self) -> Vec<u32> {
        let ids = if let Some(f) = self.group.frame {
            self.framed(f)
        } else {
            self.group.picked.clone()
        };
        expanded(&self.doc, &ids).into_iter().collect()
    }
    pub(crate) fn new_group_ids(&self, ids: &Ids, copy: bool) -> BTreeMap<u32, u32> {
        if !copy {
            return ids.iter().map(|&id| (id, id)).collect();
        }
        let mut used = Ids::new();
        if let Some(h) = &self.book.house {
            for ix in 0..h.levels.len() {
                used.extend(h.doc(&self.doc, ix).items.iter().map(|i| i.id));
            }
        } else {
            used.extend(self.doc.items.iter().map(|i| i.id));
        }
        used.extend(
            self.book
                .history
                .iter()
                .flat_map(|note| note.source.members.iter().map(|i| i.id)),
        );
        let mut next = used.last().copied().unwrap_or(0);
        ids.iter()
            .map(|&id| {
                loop {
                    next = next.wrapping_add(1);
                    if next != 0 && used.insert(next) {
                        break;
                    }
                }
                (id, next)
            })
            .collect()
    }
    pub(crate) fn group_preview(&self) -> Result<Preview, String> {
        let step = self.group.step.ok_or("Verschieben oder Kopieren wählen.")?;
        if !self.group_active() {
            return Err("Die Auswahl ist nicht mehr verfügbar.".into());
        }
        let d = step.delta;
        if !d.x.is_finite() || !d.y.is_finite() || d.dist(Pt::default()) < EPS {
            return Err("Versatz eingeben oder im Plan festlegen.".into());
        }
        let selected = expanded(&self.doc, &self.group.picked);
        let mut source = self
            .doc
            .items
            .iter()
            .filter(|i| selected.contains(&i.id))
            .collect::<Vec<_>>();
        if source.len() != selected.len() {
            return Err("Die Auswahl hat sich geändert. Bitte neu auswählen.".into());
        }
        // Die Öffnungen müssen im Befehlssatz nach ihren neuen Wänden folgen.
        source.sort_by_key(|i| i.kind.is_opening());
        let ids = self.new_group_ids(&selected, step.copy);
        let mut ops = Vec::new();
        let mut points = BTreeMap::new();
        for i in source {
            let mut item = shifted(i.clone(), d);
            item.id = ids[&i.id];
            if i.kind.is_opening() {
                if let Some(&wall) = ids.get(&i.host) {
                    item.host = wall
                } else if dot(normal(unit(i)), d).abs() > EPS {
                    return Err(format!("{} {} braucht die Wand {} in der Auswahl oder einen Versatz entlang dieser Wand.",name(i.kind),i.id,i.host));
                }
                points.insert(item.id, (item.a, item.b));
            }
            if step.copy {
                ops.push(Op::Add { item })
            } else if !i.kind.is_opening() || !selected.contains(&i.host) {
                // Move der Wand führt sämtliche Öffnungen bereits mit.
                ops.push(Op::Move {
                    id: i.id,
                    dx: d.x,
                    dy: d.y,
                })
            }
        }
        let mut doc = kern::apply(&self.doc, &ops)?;
        // Der Kern ordnet Öffnungspunkte in Wandrichtung. Bei einer reinen
        // Translation müssen auch umgekehrt gezeichnete Anschläge erhalten bleiben.
        for i in &mut doc.items {
            if let Some(&(a, b)) = points.get(&i.id) {
                i.a = a;
                i.b = b;
            }
        }
        kern::validate(&doc)?;
        let doc = self.checked_plan(doc)?;
        let targets: Ids = ids.values().copied().collect();
        let mut found = 0;
        let fixed: Vec<_> = doc
            .items
            .iter()
            .filter(|i| !targets.contains(&i.id) && (i.kind == Kind::Wall || i.kind.is_opening()))
            .collect();
        for target in doc.items.iter().filter(|i| targets.contains(&i.id)) {
            found += 1;
            if target.kind != Kind::Wall && !target.kind.is_opening() {
                continue;
            }
            for &other in &fixed {
                if (target.kind == Kind::Wall || other.kind == Kind::Wall)
                    && conflicts(target, other)
                {
                    return Err(format!(
                        "{} {} überlagert {} {}. Versatz ändern.",
                        name(target.kind),
                        target.id,
                        name(other.kind),
                        other.id
                    ));
                }
            }
        }
        if found != ids.len() {
            return Err("Kennungen geändert. Bitte die Auswahl erneuern.".into());
        }
        Ok(Preview { doc, ids })
    }
    pub(crate) fn finish_group(&mut self) {
        let change = match self.group_preview() {
            Ok(v) => v,
            Err(e) => {
                self.note(e, true);
                return;
            }
        };
        let mut book = self.book.clone();
        let copy = self.group.step.is_some_and(|s| s.copy);
        if copy {
            for (&old, &new) in &change.ids {
                book.types.copy(old, new);
                book.oeffnungen.kopieren(old, new); // BIM-14
                book.freiraeume.kopieren(old, new); // DET-02
                if let Some(foot) = self.book.feet.get(&old) { book.feet.insert(new, *foot); }
                if let Some(s) = self.book.walls.get(&old) {
                    book.walls.insert(new, s.clone());
                }
                if let Some(s) = self.book.windows.get(&old) {
                    book.windows.insert(new, s.clone());
                }
            }
            let delta = self.group.step.map(|s| s.delta).unwrap_or_default();
            crate::raumtypen::kopie::gruppe(&mut book, &self.doc, delta, &change.ids); // BIM-35
        }
        if self
            .group
            .suggestion
            .as_ref()
            .is_some_and(|(_, _, s)| s.trim() == self.prompt.trim())
        {
            self.prompt.clear()
        }
        let n = change.ids.len();
        let chosen = self
            .group
            .picked
            .iter()
            .map(|id| change.ids[id])
            .collect::<Vec<_>>();
        book.sync(&change.doc);
        if let Err(e) = self.try_commit_all(change.doc, book, true) {
            self.note(e, true);
            return;
        }
        self.out.local = None;
        self.out.last_folder.clear();
        self.start_group(&chosen);
        self.note(
            format!(
                "{n} {} {}. Strg+Z nimmt den Schritt zurück.",
                if n == 1 { "Objekt" } else { "Objekte" },
                if copy { "kopiert" } else { "verschoben" }
            ),
            false,
        );
    }
    fn cancel_group(&mut self) {
        self.group.suggestion = None;
        if self.group.frame.take().is_none() && self.group.step.take().is_none() {
            self.clear_group()
        }
    }
    pub fn group_keys(&mut self, c: &Context) -> bool {
        if self.tool != Tool::Select
            || self.perspective
            || self.proposal.is_some()
            || self.section.open
            || self.ng.open
            || self.st.open
            || self.out.open
            || self.tech.open
            || self.ifc_space
            || c.wants_keyboard_input()
        {
            return false;
        }
        let pressed = |k| c.input(|i| i.key_pressed(k));
        if c.input(|i| i.modifiers.command) {
            if pressed(Key::A) && !self.doc.items.is_empty() {
                self.start_group(&self.doc.items.iter().map(|i| i.id).collect::<Vec<_>>());
                return true;
            }
            if (pressed(Key::D) || pressed(Key::M)) && (self.group_active() || self.sel.is_some()) {
                if let Some(id) = self.sel {
                    self.start_group(&[id]);
                }
                self.choose_group_mode(pressed(Key::D));
                return true;
            }
            return false;
        }
        if pressed(Key::Escape) && (self.group_active() || self.group.frame.is_some()) {
            if self.group.masse.offen(){self.group.masse=Default::default();return true;}
            self.cancel_group();
            return true;
        }
        if pressed(Key::Enter) && self.group.step.is_some() {
            self.finish_group();
            return true;
        }
        false
    }

    pub(crate) fn group_pointer(
        &mut self,
        ui: &Ui,
        resp: &Response,
        raw: Pt,
        q: Pt,
        hit: Option<u32>,
        origin: Pos2,
    ) -> bool {
        if self.drag.is_some() {
            return false;
        }
        let shift = ui.input(|i| i.modifiers.shift);
        let primary = PointerButton::Primary;
        if resp.secondary_clicked()
            && self.group.step.is_none()
            && self.group.frame.is_none()
            && hit.is_some_and(|id| self.group_active() && self.highlighted().contains(&id))
        {
            self.kontext_setzen(crate::kontext::Ziel::Auswahl, raw, false);
            return true;
        }
        if resp.secondary_clicked() && (self.group_active() || self.group.frame.is_some()) {
            self.cancel_group();
            return true;
        }
        let (pressed, released, dragging) = ui.input(|e| {
            (
                e.pointer.button_pressed(primary),
                e.pointer.button_released(primary),
                e.pointer.is_decidedly_dragging(),
            )
        });
        if pressed {
            self.group.press = resp.contains_pointer().then_some(raw);
        }
        let start = self
            .group
            .press
            .or_else(|| {
                ui.input(|i| i.pointer.press_origin()).map(|pt| {
                    let v = (pt - origin) / self.scale;
                    Pt::new(v.x as f64, v.y as f64)
                })
            })
            .unwrap_or(raw);
        let captured =
            self.group.press.is_some() && dragging && raw.dist(start) * self.scale as f64 > 4.;
        if released || captured {
            self.group.press = None;
        }
        if self.group.frame.is_none() && (resp.drag_started_by(primary) || captured) {
            let from = kern::hit(&self.doc, self.auf_wandachse(start), 8. / self.scale as f64);
            let moving = self.group_active()
                && from.is_some_and(|id| expanded(&self.doc, &self.group.picked).contains(&id));
            if self.group.step.is_some() || (moving && !shift) {
                let mut step = self.group.step.unwrap_or_default();
                if ui.input(|i| i.modifiers.command) {
                    step.copy = true;
                }
                step.mouse = true;
                let base = if self.snap && !ui.input(|i| i.modifiers.alt) {
                    kern::snap(&self.doc, start, 8. / self.scale as f64, self.grid, None).0
                } else {
                    start
                };
                step.anchor.get_or_insert(base);
                self.group.step = Some(step);
            } else if shift || from.is_none() {
                self.group.frame = Some(Marquee {
                    a: start,
                    b: raw,
                    toggle: shift,
                });
            }
        }
        if let Some(mut f) = self.group.frame {
            f.b = raw;
            if resp.drag_stopped_by(primary) || released {
                let ids = self.framed(f);
                self.start_group(&ids.into_iter().collect::<Vec<_>>());
            } else {
                self.group.frame = Some(f)
            }
            return true;
        }
        if let Some(s) = &mut self.group.step {
            if s.mouse
                && (resp.hovered()
                    || resp.dragged_by(primary)
                    || resp.drag_stopped_by(primary)
                    || (released && s.anchor.is_some()))
            {
                if let Some(a) = s.anchor {
                    let mut delta = q - a;
                    if shift || self.ortho {
                        if delta.x.abs() >= delta.y.abs() {
                            delta.y = 0.
                        } else {
                            delta.x = 0.
                        }
                    }
                    s.delta = delta;
                    if resp.clicked() || resp.drag_stopped_by(primary) || (released && dragging) {
                        s.mouse = false;
                        s.anchor = None
                    }
                } else if resp.clicked() {
                    s.anchor = Some(q)
                }
            }
            return true;
        }
        if resp.clicked() && shift {
            if let Some(id) = hit {
                let mut ids = self.existing_selection();
                if let Some(i) = find(&self.doc, id)
                    .filter(|i| self.group_active() && i.kind.is_opening() && ids.contains(&i.host))
                {
                    self.note(
                        format!(
                            "{} {} folgt der gewählten Wand {}.",
                            name(i.kind),
                            id,
                            i.host
                        ),
                        false,
                    )
                } else {
                    toggle(&mut ids, id);
                    self.start_group(&ids.into_iter().collect::<Vec<_>>());
                }
            }
            return true;
        }
        false
    }

    pub(crate) fn group_marks(
        &self,
        p: &Painter,
        r: Rect,
        origin: Pos2,
        scale: f32,
        invalid: bool,
        mouse: Pt,
    ) {
        let at = |q: Pt| origin + vec2(q.x as f32, q.y as f32) * scale;
        if let Some(f) = self.group.frame {
            let win = Rect::from_two_pos(at(f.a), at(f.b));
            let col = if f.crossing() {
                Color32::from_rgb(35, 91, 178)
            } else {
                TEAL
            };
            p.rect_filled(win, 0, col.gamma_multiply(0.10));
            let stroke = Stroke::new(1.3_f32, col);
            if f.crossing() {
                for (a, b) in [
                    (win.left_top(), win.right_top()),
                    (win.right_top(), win.right_bottom()),
                    (win.right_bottom(), win.left_bottom()),
                    (win.left_bottom(), win.left_top()),
                ] {
                    p.extend(Shape::dashed_line(&[a, b], stroke, 5., 4.));
                }
            } else {
                p.rect_stroke(win, 0, stroke, StrokeKind::Inside);
            }
            let n = self.highlighted().len();
            let text = format!(
                "{}   ·   {n} {}",
                if f.crossing() {
                    "Kreuzend"
                } else {
                    "Vollständig"
                },
                if n == 1 { "Objekt" } else { "Objekte" }
            );
            crate::flaeche::tag(p, r, at(f.b) + vec2(12., 10.), &text, col);
            return;
        }
        let Some(s) = self.group.step else { self.massvorschau(p,at);return };
        let col = if invalid { RED } else { TEAL };
        let ids = expanded(&self.doc, &self.group.picked);
        let mut base = None;
        for i in self.doc.items.iter().filter(|i| ids.contains(&i.id)) {
            base.get_or_insert(i.a);
            if (s.copy && !invalid) || s.delta.dist(Pt::default()) < EPS {
                continue;
            }
            let shift = if invalid { s.delta } else { Pt::default() };
            let (a, b) = (at(i.a + shift), at(i.b + shift));
            let edge = Stroke::new(1.55_f32, if invalid { RED } else { SUB });
            match i.kind {
                Kind::Circle => {
                    p.circle_stroke(a, a.distance(b), edge);
                }
                Kind::Light | Kind::Air => {
                    p.circle_stroke(a, 7., edge);
                }
                _ => {
                    p.line_segment([a, b], edge);
                }
            }
        }
        let a = at(s.anchor.or(base).unwrap_or_default());
        let b = a + vec2(s.delta.x as f32, s.delta.y as f32) * scale;
        if a.distance(b) > 8. && a.distance(b) < 4. * r.width() {
            p.extend(Shape::dashed_line(
                &[a, b],
                Stroke::new(1.3_f32, col),
                5.,
                4.,
            ));
            p.arrow(
                b - (b - a).normalized() * 17.,
                (b - a).normalized() * 17.,
                Stroke::new(1.6_f32, col),
            );
        }
        if s.mouse && r.contains(at(mouse)) {
            let q = if s.anchor.is_some() { b } else { at(mouse) };
            p.circle(q, 4.5, WHITE, Stroke::new(1.7_f32, col));
            let label = if s.anchor.is_none() {
                "Bezugspunkt setzen".to_owned()
            } else {
                format!("X {:+.3}    Y {:+.3} m", s.delta.x, s.delta.y).replace('.', ",")
            };
            crate::flaeche::tag(
                p,
                r,
                q + vec2(13., 12.),
                &label,
                if s.anchor.is_none() { TEAL } else { col },
            );
        } else {
            let text = format!(
                "{}   ·   {}   ·   X {:+.3}   Y {:+.3} m",
                if invalid && s.delta.dist(Pt::default()) > EPS {
                    "Prüfen"
                } else {
                    "Vorschau"
                },
                if s.copy { "Kopie" } else { "Versatz" },
                s.delta.x,
                s.delta.y
            )
            .replace('.', ",");
            crate::flaeche::tag(
                p,
                r,
                r.left_top() + vec2(12., 12.),
                &text,
                if invalid && s.delta.dist(Pt::default()) > EPS {
                    RED
                } else {
                    NAVY
                },
            );
        }
    }

    pub fn group_panel(&mut self, ui: &mut Ui) {
        let ids = expanded(&self.doc, &self.group.picked);
        let w = ui.available_width();
        let half = (w - 6.) * 0.5;
        ui.spacing_mut().item_spacing = vec2(6., 7.);
        ui.horizontal(|ui| {
            ui.label(bold("Mehrfachauswahl", 17.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(bold(ids.len().to_string(), 16.).color(TEAL));
            });
        });
        let mut counts = BTreeMap::new();
        let mut walls = 0;
        let mut openings = 0;
        let mut dev = false;
        for i in self.doc.items.iter().filter(|i| ids.contains(&i.id)) {
            let label = match i.kind {
                Kind::Wall => {
                    walls += 1;
                    "Wände"
                }
                Kind::Window => {
                    openings += 1;
                    "Fenster"
                }
                Kind::Door => {
                    openings += 1;
                    "Türen"
                }
                Kind::Line => "Linien",
                Kind::Circle => "Kreise",
                Kind::Dim => "Maße",
                Kind::Light => {
                    dev = true;
                    "Leuchten"
                }
                Kind::Air => {
                    dev = true;
                    "Luftauslässe"
                }
            };
            *counts.entry(label).or_insert(0usize) += 1;
        }
        let summary = counts
            .iter()
            .map(|(&plural, &n)| {
                let label = if n != 1 {
                    plural
                } else {
                    match plural {
                        "Wände" => "Wand",
                        "Türen" => "Tür",
                        "Linien" => "Linie",
                        "Kreise" => "Kreis",
                        "Maße" => "Maß",
                        "Leuchten" => "Leuchte",
                        "Luftauslässe" => "Luftauslass",
                        _ => plural,
                    }
                };
                format!("{n} {label}")
            })
            .collect::<Vec<_>>()
            .join("   ·   ");
        ui.label(txt(summary));
        if self.group.step.is_none() && self.gruppenmasse(ui){return}
        let step = self.group.step;
        ui.horizontal(|ui| {
            if button(ui, half, "Kopieren", step.is_some_and(|s| s.copy))
                .on_hover_text("Strg+D")
                .clicked()
            {
                self.choose_group_mode(true)
            }
            if button(ui, half, "Verschieben", step.is_some_and(|s| !s.copy))
                .on_hover_text("Strg+M")
                .clicked()
            {
                self.choose_group_mode(false)
            }
        });
        if self.group.step.is_none() && button(ui, w, "Umformen", false).clicked() {
            self.open_reshape("");
            return;
        }
        if let Some(s) = &mut self.group.step {
            if let Some((copy, delta, request)) = &self.group.suggestion {
                let changed = s.copy != *copy || s.delta != *delta;
                let title = if changed {
                    "KI-Vorschlag · korrigiert"
                } else {
                    "KI-Vorschlag prüfen"
                };
                ui.label(bold(title, 14.).color(TEAL))
                    .on_hover_text(request);
                ui.label(txt(format!(
                    "{} · X {:+.3} m · Y {:+.3} m",
                    if *copy { "Kopie" } else { "Versatz" },
                    delta.x,
                    delta.y
                )
                .replace('.', ",")));
            }
            ui.columns(2, |cols| {
                for (ui, (label, v)) in cols.iter_mut().zip([
                    ("X nach rechts", &mut s.delta.x),
                    ("Y nach unten", &mut s.delta.y),
                ]) {
                    ui.label(txt(label));
                    if ui
                        .add_sized(
                            vec2(ui.available_width(), 29.),
                            DragValue::new(v)
                                .speed(0.01)
                                .fixed_decimals(3)
                                .custom_formatter(|n, _| format!("{n:.3}").replace('.', ","))
                                .custom_parser(|s| {
                                    s.trim()
                                        .trim_end_matches('m')
                                        .trim()
                                        .replace(',', ".")
                                        .parse()
                                        .ok()
                                })
                                .suffix(" m")
                                .range(-200000.0..=200000.0),
                        )
                        .changed()
                    {
                        s.mouse = false;
                        s.anchor = None;
                    }
                }
            });
            let label = if s.mouse && s.anchor.is_some() {
                "Zielpunkt im Plan anklicken"
            } else {
                "Zwei Punkte im Plan wählen"
            };
            if ui.selectable_label(s.mouse, label).clicked() {
                s.mouse = !s.mouse;
                s.anchor = None
            }
            let waiting = s.delta.dist(Pt::default()) < EPS;
            let copy = s.copy;
            let preview = self.group_preview();
            let ok = preview.is_ok();
            ui.horizontal(|ui| {
                if button(ui, half, "Abbrechen", false)
                    .on_hover_text("Esc")
                    .clicked()
                {
                    self.cancel_group()
                }
                if ui
                    .add_enabled_ui(ok, |ui| button(ui, half, "Übernehmen", true))
                    .inner
                    .on_hover_text("Enter")
                    .clicked()
                {
                    self.finish_group()
                }
            });
            match preview {
                Err(e) => {
                    ui.label(txt(e).color(if waiting { SUB } else { RED }));
                }
                Ok(_) => {
                    ui.label(bold("Vorschau geprüft", 13.).color(TEAL));
                }
            }
            if copy && dev {
                ui.label(txt(
                    "Neue Technikpunkte sind noch keinem System zugeordnet.",
                ));
            }
            if walls > 0 && !copy {
                ui.label(txt(
                    "Benachbarte Wände außerhalb der Auswahl bleiben stehen.",
                ));
            }
        } else {
            ui.label(txt(
                "Ziehen zum Verschieben. Mit Umschalt und Klick die Auswahl ändern.",
            ));
            if button(ui, w, "Auswahl aufheben", false).clicked() {
                self.clear_group();
                return;
            }
        }
        if walls > 0 && openings > 0 {
            ui.label(txt("Öffnungen folgen ihrer Wand automatisch."));
        }
        ui.separator();
        ui.collapsing("Bauteile der Auswahl", |ui| {
            let mut drop = None;
            for i in self.doc.items.iter().filter(|i| ids.contains(&i.id)) {
                let linked = !self.group.picked.contains(&i.id);
                let label = if linked {
                    format!("{} {}   ·   folgt W{}", name(i.kind), i.id, i.host)
                } else {
                    format!("{} {}", name(i.kind), i.id)
                };
                let mut on = true;
                if ui
                    .add_enabled(
                        !linked && self.group.step.is_none(),
                        Checkbox::new(&mut on, label),
                    )
                    .changed()
                {
                    drop = Some(i.id)
                }
            }
            if let Some(id) = drop {
                self.group.picked.remove(&id);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detail::{self, Basis};
    #[test]
    fn drei_waende_zwei_fenster_mit_details_und_anderem_geschoss() {
        let mut p = Plan::new(&Context::default());
        p.sample_house();
        let b = Basis::read(&p.doc, 20).unwrap();
        let mut spec = p.book.spec(&b);
        spec.gap = 23.;
        p.book.store(&b, &spec);
        let old = p.record();
        let prior = p.back.len();
        let other = &old.book.house.as_ref().unwrap().levels[1].plan;
        p.start_group(&[1, 2, 4, 20, 24]);
        let delta = Pt::new(0., -9.);
        p.preview_group(true, delta);
        let view = p.group_preview().unwrap();
        assert_eq!(view.ids.len(), 5);
        assert!(view.ids.values().all(|&id| find(other, id).is_none()));
        assert_eq!(p.doc, old.doc);
        assert_eq!(p.book, old.book);
        p.cancel_group();
        assert!(p.group_active() && !p.group.previewing());
        assert_eq!(p.back.len(), prior);
        p.start_group(&[1, 2, 4]); // auch ohne explizite Fensterauswahl
        p.preview_group(true, delta);
        assert_eq!(p.highlighted(), vec![1, 2, 4, 20, 24]);
        p.finish_group();
        assert_eq!(p.doc, view.doc);
        assert_eq!(p.back.len(), prior + 1);
        assert_eq!(p.book.history, old.book.history);
        assert_eq!(p.book.windows[&view.ids[&20]], old.book.windows[&20]);
        assert_eq!(p.book.walls[&view.ids[&2]], old.book.walls[&2]);
        assert_eq!(&p.book.house.as_ref().unwrap().levels[1].plan, other);
        let (again, _) = detail::decode(detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
        for id in [20, 24] {
            let i = find(&old.doc, id).unwrap();
            let j = find(&again, view.ids[&id]).unwrap();
            assert_eq!(j.host, view.ids[&i.host]);
            assert!(j.a.dist(i.a + delta) < EPS && j.b.dist(i.b + delta) < EPS);
        }
        p.history(false);
        assert_eq!(p.doc, old.doc);
        assert_eq!(p.book, old.book);
        p.history(true);
        assert_eq!(p.doc, view.doc);
    }

    #[test]
    fn nur_einmal_verschieben_und_kein_teilweises_einfuegen() {
        let mut p = Plan::new(&Context::default());
        let initial = p.record();
        p.start_group(&[1, 20]);
        p.preview_group(true, Pt::new(1., -9.));
        assert!(p.group_preview().is_err()); // Öffnung quer zu ihrer Wand
        p.finish_group();
        assert_eq!(p.doc, initial.doc);
        assert_eq!(p.book, initial.book);
        assert!(p.back.is_empty());
        p.start_group(&[1, 2, 4, 20, 24]);
        p.preview_group(true, Pt::new(0.1, 0.));
        assert!(p.group_preview().is_err());
        p.preview_group(false, Pt::new(0., -9.));
        p.finish_group();
        assert_eq!(p.doc.items.len(), initial.doc.items.len());
        for i in &initial.doc.items {
            let j = find(&p.doc, i.id).unwrap();
            if [1, 2, 4, 20, 24].contains(&i.id) {
                assert!(j.a.dist(i.a + Pt::new(0., -9.)) < EPS);
                assert_eq!(j.host, i.host);
            } else {
                assert_eq!(i, j);
            }
        }
        p.history(false);
        assert_eq!(p.doc, initial.doc);
    }

    fn line(id: u32, a: Pt, b: Pt) -> Item {
        Item {
            id,
            kind: Kind::Line,
            a,
            b,
            ..Item::default()
        }
    }
    #[test]
    fn rahmen_schneidet_geometrie_statt_huellrechteck() {
        let mut f = Marquee {
            a: Pt::new(1., -1.),
            b: Pt::new(-1., 1.),
            toggle: false,
        };
        let mut i = line(1, Pt::new(-3., -3.), Pt::new(3., 3.));
        assert!(f.contains(&i));
        i.a = Pt::new(-3., 0.);
        i.b = Pt::new(0., 3.);
        assert!(!f.contains(&i));
        i.kind = Kind::Circle;
        i.a = Pt::default();
        i.b = Pt::new(2., 0.);
        assert!(!f.contains(&i));
        i.b = Pt::new(1.2, 0.);
        assert!(f.contains(&i));
        std::mem::swap(&mut f.a, &mut f.b);
        assert!(!f.contains(&i));
        i.b = Pt::new(1., 0.);
        assert!(f.contains(&i));
        i.kind = Kind::Wall;
        i.a = Pt::new(0., 0.96);
        i.b = Pt::new(1., 0.96);
        i.thick = 0.2;
        assert!(!f.contains(&i));
    }

    struct Desk {
        p: Plan,
        c: Context,
        screen: Vec2,
        time: f64,
    }
    impl Desk {
        fn new(screen: Vec2) -> Self {
            let c = Context::default();
            let mut p = Plan::new(&c);
            let doc = Doc {
                items: vec![
                    line(1, Pt::new(2., 1.), Pt::new(4., 1.)),
                    line(2, Pt::new(2., 2.), Pt::new(8., 2.)),
                ],
            };
            p.replace(doc, "Rahmenprobe");
            p.tool(Tool::Select);
            p.fit = false;
            p.scale = 40.;
            p.center = Pt::new(5., 3.);
            let mut s = Self {
                p,
                c,
                screen,
                time: 0.,
            };
            for _ in 0..3 {
                s.frame(vec![], Modifiers::NONE);
            }
            s
        }
        fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
            self.time += 1. / 30.;
            let _ = self.c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen)),
                    time: Some(self.time),
                    focused: true,
                    events,
                    modifiers,
                    ..Default::default()
                },
                |c| self.p.ui(c),
            );
        }
        fn pos(&self, point: (f32, f32)) -> Pos2 {
            let v = vec2(
                point.0 - self.p.center.x as f32,
                point.1 - self.p.center.y as f32,
            );
            let p = self.p.area.center() + v * self.p.scale;
            assert!(self.p.area.contains(p));
            p
        }
        fn mouse(&mut self, from: (f32, f32), to: (f32, f32), shift: bool) {
            let modifiers = Modifiers {
                shift,
                ..Default::default()
            };
            for (p, pressed) in [(from, true), (to, false)] {
                if !pressed && from != to {
                    let mid = self.pos(((from.0 + to.0) * 0.5, (from.1 + to.1) * 0.5));
                    self.frame(vec![Event::PointerMoved(mid)], modifiers);
                }
                let pos = self.pos(p);
                self.frame(vec![Event::PointerMoved(pos)], modifiers);
                self.frame(
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers,
                    }],
                    modifiers,
                );
            }
        }
        fn key(&mut self, key: Key, ctrl: bool) {
            let modifiers = Modifiers {
                command: ctrl,
                ctrl,
                ..Default::default()
            };
            for pressed in [true, false] {
                self.frame(
                    vec![Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers,
                    }],
                    modifiers,
                );
            }
        }
    }
    #[test]
    fn maus_rahmen_umschalt_kopieren_abbrechen_und_ruecknahme() {
        for size in [vec2(1024., 620.), vec2(1440., 900.)] {
            let mut ui = Desk::new(size);
            let doc = ui.p.doc.clone();
            ui.mouse((1., 0.5), (5., 2.5), false);
            assert_eq!(ui.p.highlighted(), vec![1],"size {size:?}, canvas {:?}, mode {:?}, scale {}, center {:?}, frame {}, drag {}, selection {:?}",ui.p.area,ui.p.tool,ui.p.scale,ui.p.center,ui.p.group.frame.is_some(),ui.p.drag.is_some(),ui.p.sel);
            ui.mouse((5., 2.5), (1., 0.5), false);
            assert_eq!(ui.p.highlighted(), vec![1, 2]);
            ui.mouse((3., 1.), (3., 1.), false);
            assert_eq!(ui.p.sel, Some(1));
            ui.mouse((7., 2.), (7., 2.), true);
            assert_eq!(ui.p.highlighted(), vec![1, 2]);
            ui.key(Key::D, true);
            ui.mouse((2., 1.), (2., 4.), false);
            assert_eq!(ui.p.group_preview().unwrap().doc.items.len(), 4);
            ui.key(Key::Escape, false);
            assert_eq!(ui.p.doc, doc);
            assert!(!ui.p.group.previewing());
            ui.key(Key::D, true);
            ui.mouse((2., 1.), (2., 1.), false);
            ui.mouse((2., 4.), (2., 4.), false);
            ui.key(Key::Enter, false);
            assert_eq!(ui.p.doc.items.len(), 4);
            ui.key(Key::Z, true);
            assert_eq!(ui.p.doc, doc);
        }
    }
}
