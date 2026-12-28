//! Gerichtete Maßbezüge im Modell. Ein freies Maß liest die Geometrie, ein
//! festes Maß bewegt B relativ zu A. Die Rechnung arbeitet auf einer Kopie.
//! Bestehende Anschlüsse und Öffnungen werden nur über den Zeichenkern bewegt.
use crate::{
    app::*,
    detail::Book,
    detail_ui::button,
    kern::{self, Doc, Item, Kind, Op, Pt},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const EPS: f64 = 1e-7;
const MAX: usize = 256;
const BLUE: Color32 = Color32::from_rgb(55, 92, 163);
const RUST: Color32 = Color32::from_rgb(186, 86, 26);
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn normal(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}
fn dir(w: &Item) -> Pt {
    (w.b - w.a) * (1. / w.a.dist(w.b).max(EPS))
}
fn allowed(i: &Item) -> bool {
    matches!(i.kind, Kind::Wall | Kind::Line | Kind::Door | Kind::Window)
}
fn code(i: &Item) -> String {
    format!(
        "{}-{:02}",
        match i.kind {
            Kind::Wall => "W",
            Kind::Door => "T",
            Kind::Window => "F",
            Kind::Line => "L",
            _ => "M",
        },
        i.id
    )
}
fn m(x: f64) -> String {
    format!("{:.3} m", if x.abs() < 0.0005 { 0. } else { x }).replace('.', ",")
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Constraints(Vec<Link>);
impl Constraints {
    /// Gehört diese Maßkette zu einer Bindung?
    pub(crate) fn gebunden(&self, dim: u32) -> bool {
        self.0.iter().any(|l| l.dim == dim)
    }
    pub(crate) fn check_division(
        &self,
        ids: &std::collections::BTreeSet<u32>,
    ) -> Result<(), String> {
        if let Some(link) = self
            .0
            .iter()
            .find(|r| ids.contains(&r.a.id) || ids.contains(&r.b.id))
        {
            return Err(format!(
                "Der Teilpunkt beträfe Bindung {}. Bitte vor der Trennung neu zuordnen oder lösen.",
                link.no
            ));
        }
        Ok(())
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Read,
    Fixed,
    Parallel,
    Square,
}
impl Mode {
    fn linear(self) -> bool {
        matches!(self, Self::Read | Self::Fixed)
    }
    fn title(self) -> &'static str {
        match self {
            Self::Read => "Mitlaufend",
            Self::Fixed => "Fest",
            Self::Parallel => "Parallel",
            Self::Square => "90°",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Feature {
    #[default]
    Axis,
    Minus,
    Plus,
    Start,
    End,
}
impl Feature {
    fn title(self, opening: bool) -> &'static str {
        match self {
            Self::Axis => "Achse",
            Self::Minus => "Kante −",
            Self::Plus => "Kante +",
            Self::Start if opening => "Laibung A",
            Self::End if opening => "Laibung B",
            Self::Start => "Anfang A",
            Self::End => "Ende B",
        }
    }
    fn choices(item: &Item, linear: bool) -> &'static [Self] {
        if !linear {
            return &[Self::Axis];
        }
        match item.kind {
            Kind::Door | Kind::Window => &[Self::Start, Self::End],
            Kind::Wall => &[Self::Axis, Self::Minus, Self::Plus, Self::Start, Self::End],
            _ => &[Self::Axis, Self::Start, Self::End],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    id: u32,
    key: String,
    kind: Kind,
    host: u32,
    feature: Feature,
}
impl Anchor {
    fn new(i: &Item, b: &Book, feature: Feature) -> Self {
        Self {
            id: i.id,
            key: b.identity.part("item", i.id),
            kind: i.kind,
            host: i.host,
            feature,
        }
    }
    fn object<'a>(&self, d: &'a Doc) -> Result<&'a Item, String> {
        find(d, self.id)
            .filter(|i| i.kind == self.kind && i.host == self.host && allowed(i))
            .ok_or_else(|| {
                format!(
                    "Bezug #{} fehlt oder wurde ersetzt. Zuerst die Bindung lösen.",
                    self.id
                )
            })
    }
    fn line(&self, d: &Doc) -> Result<Datum, String> {
        let i = self.object(d)?;
        let u = dir(i);
        let n = normal(u);
        let mid = (i.a + i.b) * 0.5;
        let (p, t) = match self.feature {
            Feature::Axis => (mid, u),
            Feature::Minus => (mid - n * (0.5 * i.thick), u),
            Feature::Plus => (mid + n * (0.5 * i.thick), u),
            Feature::Start => (i.a, n),
            Feature::End => (i.b, n),
        };
        Ok(Datum { p, t })
    }
}
#[derive(Clone, Copy)]
struct Datum {
    p: Pt,
    t: Pt,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    no: u32,
    a: Anchor,
    b: Anchor,
    mode: Mode,
    // Vorzeichen hält die Seite der Ausgangsachse auch bei einer Änderung fest.
    distance: f64,
    offset: f64,
    dim: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    after: Option<u32>,
}
impl Link {
    fn name(&self) -> String {
        format!("B{:02} · #{} → #{}", self.no, self.a.id, self.b.id)
    }
    fn geometry(&self, d: &Doc) -> Result<(Datum, Datum, f64), String> {
        let a = self.a.line(d)?;
        let b = self.b.line(d)?;
        if self.mode.linear() && dot(normal(a.t), b.t).abs() > EPS {
            return Err("Für ein Abstandsmaß parallele Bezüge wählen.".into());
        }
        Ok((a, b, dot(b.p - a.p, normal(a.t))))
    }
    fn dimension<'a>(&'a self, d: &Doc, links: &[&'a Link]) -> Result<(Pt, Pt), String> {
        let (a, _, distance) = self.geometry(d)?;
        if distance.abs() < 0.001 - EPS {
            return Err("Die Maßpunkte liegen weniger als 1 mm auseinander.".into());
        }
        // Alle Abschnitte einer Maßkette folgen derselben Maßlinie, auch
        // wenn sich die Bezugswand längs verschiebt oder am Ende verkürzt.
        let mut head = self;
        let mut steps = 0;
        while let Some(no) = head.after {
            steps += 1;
            if steps >= links.len() {
                return Err("Die Maßkette schließt sich selbst.".into());
            }
            head = links
                .iter()
                .copied()
                .find(|r| r.no == no && r.mode.linear() && r.b == head.a)
                .ok_or_else(|| {
                    format!("Anschluss an B{no:02} fehlt. Zuerst die Maßkette trennen.")
                })?;
        }
        let origin = head.a.line(d)?;
        let line = origin.p + origin.t * head.offset;
        let start = a.p + a.t * dot(line - a.p, a.t);
        Ok((start, start + normal(a.t) * distance))
    }
    fn satisfied(&self, d: &Doc) -> Result<(), String> {
        let (a, b, actual) = self.geometry(d)?;
        match self.mode {
            Mode::Fixed if (actual - self.distance).abs() > EPS => Err(format!(
                "Soll {} · Ist {}",
                m(self.distance.abs()),
                m(actual.abs())
            )),
            Mode::Parallel if dot(normal(a.t), b.t).abs() > EPS => {
                Err("Parallelität verletzt.".into())
            }
            Mode::Square if dot(a.t, b.t).abs() > EPS => Err("Rechter Winkel verletzt.".into()),
            _ => Ok(()),
        }
    }
    fn validate(&self, d: &Doc, b: &Book) -> Result<(), String> {
        if self.no == 0
            || self.a == self.b
            || self.mode.linear() != (self.dim != 0)
            || self.after.is_some() && (!self.mode.linear() || self.offset != 0.)
            || !self.offset.is_finite()
            || self.offset.abs() > 100_000.
            || !self.distance.is_finite()
            || if self.mode == Mode::Fixed {
                !(0.001 - EPS..=100_000.).contains(&self.distance.abs())
            } else {
                self.distance != 0.
            }
        {
            return Err("Ungültige Kennung, Länge oder Maßlage.".into());
        }
        for a in [&self.a, &self.b] {
            let i = a.object(d)?;
            if a.key != b.identity.part("item", a.id) {
                return Err(format!(
                    "Die Objektkennung von {} hat sich geändert.",
                    code(i)
                ));
            }
            if !Feature::choices(i, self.mode.linear()).contains(&a.feature)
                || !self.mode.linear() && i.kind.is_opening()
            {
                return Err(format!("Ungeeigneter Bezug bei {}.", code(i)));
            }
        }
        if !self.mode.linear() && (self.a.id == self.b.id || self.offset != 0.) {
            return Err("Zwei verschiedene Achsen wählen.".into());
        }
        Ok(())
    }
    fn check(&self, d: &Doc, links: &[&Link]) -> Result<(), String> {
        self.satisfied(d)?;
        if self.mode.linear() {
            let (a, b) = self.dimension(d, links)?;
            let item = find(d, self.dim)
                .filter(|i| i.kind == Kind::Dim)
                .ok_or("Das gebundene Maß fehlt.")?;
            if a.dist(item.a) > EPS || b.dist(item.b) > EPS {
                return Err("Das Maß stimmt nicht mit den Bezugsobjekten überein.".into());
            }
        }
        Ok(())
    }
    // Genau eine explizite Geometrieoperation je treibender Vorgabe.
    fn operation(&self, d: &Doc) -> Result<Option<Op>, String> {
        if self.mode == Mode::Read || self.satisfied(d).is_ok() {
            return Ok(None);
        }
        let (a, _, distance) = self.geometry(d)?;
        let target = self.b.object(d)?;
        let mut item = target.clone();
        if self.mode == Mode::Fixed {
            if distance * self.distance < 0. {
                return Err("Der Zielbezug würde die Seite wechseln.".into());
            }
            let delta = normal(a.t) * (self.distance - distance);
            if self.a.id == self.b.id {
                // Die lichte Öffnungsbreite bzw. Stablänge wird am Ende B
                // geändert. Wandstärken können hier nicht überschrieben werden.
                match (self.a.feature, self.b.feature) {
                    (Feature::Start, Feature::End) => item.b = item.b + delta,
                    (Feature::End, Feature::Start) => item.a = item.a + delta,
                    _ => {
                        return Err(
                            "Die Wandstärke im Bauteil ändern oder das Maß mitlaufen lassen."
                                .into(),
                        )
                    }
                }
            } else {
                if item.kind.is_opening() && dot(delta, normal(dir(&item))).abs() > EPS {
                    return Err(
                        "Eine Öffnung kann nur entlang der Wandachse verschoben werden.".into(),
                    );
                }
                return Ok(Some(Op::Move {
                    id: item.id,
                    dx: delta.x,
                    dy: delta.y,
                }));
            }
        } else {
            let mut u = if self.mode == Mode::Parallel {
                a.t
            } else {
                normal(a.t)
            };
            if dot(u, dir(target)) < 0. {
                u = u * -1.;
            }
            item.b = item.a + u * item.a.dist(item.b);
        }
        Ok(Some(Op::Set { item }))
    }
}
fn conflict(r: &Link, others: &[&Link], why: String) -> String {
    let names = others
        .iter()
        .filter(|o| {
            o.no != r.no
                && o.mode != Mode::Read
                && [o.a.id, o.b.id]
                    .iter()
                    .any(|id| *id == r.a.id || *id == r.b.id)
        })
        .map(|o| format!("B{:02}", o.no))
        .collect::<Vec<_>>();
    if names.is_empty() {
        format!("{} · {why}", r.name())
    } else {
        format!("{} und {} · {why}", r.name(), names.join(", "))
    }
}

// Erst Winkel, dann Länge je Ziel. Eine Kette A → B → C wird auch bei
// umgekehrter Erfassungsreihenfolge in dieser Reihenfolge aufgelöst.
fn order<'a>(links: &[&'a Link]) -> Result<Vec<&'a Link>, String> {
    let mut todo: Vec<_> = links
        .iter()
        .copied()
        .filter(|r| r.mode != Mode::Read)
        .collect();
    let mut out = Vec::new();
    while !todo.is_empty() {
        let mut ready = todo
            .iter()
            .filter(|r| !todo.iter().any(|q| q.b.id == r.a.id && q.b.id != r.b.id))
            .map(|r| r.b.id)
            .collect::<BTreeSet<_>>();
        // Mehrere Regeln für B dürfen erst laufen, wenn sämtliche Vorgänger
        // von B erledigt sind.
        ready.retain(|id| {
            !todo
                .iter()
                .any(|r| r.b.id == *id && r.a.id != *id && todo.iter().any(|q| q.b.id == r.a.id))
        });
        if ready.is_empty() {
            return Err(format!(
                "Zyklische Bindungen {}. Eine Vorgabe lösen.",
                todo.iter()
                    .map(|r| format!("B{:02}", r.no))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let mut block: Vec<_> = todo
            .iter()
            .copied()
            .filter(|r| ready.contains(&r.b.id))
            .collect();
        block.sort_by_key(|r| (r.b.id, r.mode.linear(), r.no));
        out.extend(block);
        todo.retain(|r| !ready.contains(&r.b.id));
    }
    Ok(out)
}

fn groups<'a>(d: &Doc, b: &'a Book) -> Result<BTreeMap<usize, Vec<&'a Link>>, String> {
    if b.constraints.0.len() > MAX {
        return Err(format!("Höchstens {MAX} Maßbindungen pro Projekt."));
    }
    let mut result = BTreeMap::<usize, Vec<&Link>>::new();
    let mut numbers = BTreeSet::new();
    let mut dims = BTreeSet::new();
    for r in &b.constraints.0 {
        if !numbers.insert(r.no) || r.dim != 0 && !dims.insert(r.dim) {
            return Err(format!("{} · Kennung oder Maß doppelt belegt.", r.name()));
        }
        let floor = b.level(r.a.id);
        r.validate(b.plan(d, r.a.id), b)
            .map_err(|why| format!("{} · {why}", r.name()))?;
        result.entry(floor).or_default().push(r);
    }
    Ok(result)
}
/// Beim Laden werden gespeicherte Maße nur geprüft. Keine automatische Reparatur.
pub fn validate(d: &Doc, b: &Book) -> Result<(), String> {
    for (ix, links) in groups(d, b)? {
        let plan = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
        order(&links)?;
        for r in &links {
            r.check(plan, &links)
                .map_err(|why| conflict(r, &links, why))?;
        }
    }
    Ok(())
}

fn solve(original: &Doc, base: &Book, d: &Doc, b: &Book, links: &[&Link]) -> Result<Doc, String> {
    let mut next = d.clone();
    let old = |r: &Link| base.constraints.0.iter().find(|q| q.no == r.no);
    // Ein direkt editiertes Ziel wird nicht still zurückgesetzt. Ist die
    // Regel selbst neu oder der Bezug verschoben, darf sie das Ziel treiben.
    for r in order(links)? {
        let Some(op) = r.operation(&next).map_err(|why| conflict(r, links, why))? else {
            continue;
        };
        if old(r) == Some(r)
            && r.a.id != r.b.id
            && find(original, r.a.id) == find(d, r.a.id)
            && find(original, r.b.id) != find(d, r.b.id)
            && r.satisfied(d).is_err()
        {
            return Err(conflict(
                r,
                links,
                "Das Ziel ist gebunden. Die Vorgabe bearbeiten oder lösen.".into(),
            ));
        }
        if old(r) == Some(r)
            && r.a.id == r.b.id
            && find(original, r.b.id) != find(d, r.b.id)
            && r.satisfied(d).is_err()
        {
            return Err(conflict(
                r,
                links,
                "Das feste Maß im Bindungsdialog bearbeiten.".into(),
            ));
        }
        next =
            crate::anschluss::apply(&next, &[op], true).map_err(|why| conflict(r, links, why))?;
    }
    // Nach dem Bewegen sämtlicher Ziele alle Vorgaben nochmals gemeinsam
    // prüfen. Eine spätere Bindung darf eine frühere nicht überstimmen.
    for r in links {
        r.satisfied(&next).map_err(|why| conflict(r, links, why))?;
        if !r.mode.linear() {
            continue;
        }
        let (a, b) = r
            .dimension(&next, links)
            .map_err(|why| conflict(r, links, why))?;
        let prev = old(r).filter(|q| q.dim == r.dim);
        if let Some(i) = next.items.iter_mut().find(|i| i.id == r.dim) {
            if i.kind != Kind::Dim {
                return Err(conflict(r, links, "Maßkennung belegt.".into()));
            }
            if prev == Some(*r)
                && find(original, i.id).is_some_and(|x| x != i)
                && (a.dist(i.a) > EPS || b.dist(i.b) > EPS)
            {
                return Err(conflict(
                    r,
                    links,
                    "Lage oder Länge eines gebundenen Maßes im Bindungsdialog ändern.".into(),
                ));
            }
            if a.dist(i.a) > EPS {
                i.a = a
            }
            if b.dist(i.b) > EPS {
                i.b = b
            }
        } else if prev.is_none() {
            next.items.push(Item {
                id: r.dim,
                kind: Kind::Dim,
                a,
                b,
                ..Default::default()
            });
        } else {
            return Err(conflict(
                r,
                links,
                "Das Maß ist gebunden. Zuerst die Bindung lösen.".into(),
            ));
        }
    }
    kern::validate(&next)?;
    // Auch ein neu in eine bestehende Laibung gedrehter Nachbar zählt.
    let before = original
        .items
        .iter()
        .map(|i| (i.id, i))
        .collect::<BTreeMap<_, _>>();
    let moved = next
        .items
        .iter()
        .any(|w| w.kind == Kind::Wall && before.get(&w.id).copied() != Some(w));
    for i in next.items.iter().filter(|o| o.kind.is_opening()) {
        let unchanged = before.get(&i.id).copied() == Some(i);
        if unchanged && !moved {
            continue;
        }
        if let Err(why) = crate::serie::check_one(&next, b, i) {
            if unchanged && crate::serie::check_one(original, base, i).is_err_and(|old| old == why)
            {
                continue;
            }
            return Err(format!("{} · {why}", code(i)));
        }
    }
    Ok(next)
}

/// Vorprüfung für einzelne Bearbeitungen auf der aktiven Ebene.
pub fn check_active(original: &Doc, base: &Book, d: &mut Doc) -> Result<(), String> {
    if base.constraints.is_empty() {
        return Ok(());
    }
    if let Some(links) = groups(d, base)?.get(&base.index()) {
        let next = solve(original, base, d, base, links)?;
        if let Some(h) = &base.house {
            h.check(&next)?
        }
        *d = next;
    }
    Ok(())
}
/// Die Übergabe an die Historie erfolgt erst nach dem erfolgreichen Prüfen
/// aller Ebenen. Die zweite Prüfung derselben Änderung ist idempotent.
pub fn follow(original: &Doc, base: &Book, d: &mut Doc, b: &mut Book) -> Result<(), String> {
    if b.constraints.is_empty() {
        return Ok(());
    }
    let mut next = d.clone();
    let mut book = b.clone();
    for (ix, links) in groups(d, b)? {
        let plan = b.house.as_ref().map_or(&*d, |h| h.doc(d, ix));
        let prev = base.plan(original, links[0].a.id);
        let updated = solve(prev, base, plan, b, &links)?;
        if ix == b.index() {
            next = updated
        } else if let Some(h) = &mut book.house {
            h.levels[ix].plan = updated.into();
        }
    }
    validate(&next, &book)?;
    if let Some(h) = &book.house {
        h.check(&next)?;
    }
    *d = next;
    *b = book;
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pick {
    id: u32,
    feature: Feature,
}
impl Pick {
    fn new(i: &Item) -> Self {
        Self {
            id: i.id,
            feature: if i.kind.is_opening() {
                Feature::Start
            } else {
                Feature::Axis
            },
        }
    }
    fn read(self, d: &Doc, b: &Book) -> Result<Anchor, String> {
        let i = find(d, self.id)
            .filter(|i| allowed(i))
            .ok_or("Zwei Bezüge im Plan wählen.")?;
        Ok(Anchor::new(i, b, self.feature))
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Draft {
    editing: Option<u32>,
    after: Option<u32>,
    mode: Mode,
    a: Pick,
    b: Pick,
    mm: f64,
    offset_mm: f64,
    remove: bool,
}
impl Draft {
    fn existing(r: &Link, d: &Doc) -> Self {
        let pick = |a: &Anchor| Pick {
            id: a.id,
            feature: a.feature,
        };
        Self {
            editing: Some(r.no),
            mode: r.mode,
            a: pick(&r.a),
            b: pick(&r.b),
            mm: r.geometry(d).map_or(0., |(_, _, x)| x.abs() * 1000.),
            offset_mm: if r.after.is_some() {
                r.a.line(d)
                    .ok()
                    .zip(find(d, r.dim))
                    .map_or(0., |(a, i)| dot(i.a - a.p, a.t) * 1000.)
            } else {
                r.offset * 1000.
            },
            after: r.after,
            remove: false,
        }
    }
    fn init(d: &Doc, ids: &[u32]) -> Self {
        let by_id = |id| find(d, id).filter(|i| allowed(i));
        let mut r = Self::default();
        let chosen = ids.iter().copied().find_map(by_id);
        let Some(first) = chosen.or_else(|| d.items.iter().find(|i| allowed(i))) else {
            return r;
        };
        r.a = Pick::new(first);
        let explicit = ids
            .iter()
            .copied()
            .filter(|&id| id != first.id)
            .find_map(by_id);
        if let Some(i) = explicit {
            r.b = Pick::new(i)
        } else if first.kind.is_opening() {
            r.b = Pick {
                id: first.id,
                feature: Feature::End,
            }
        } else {
            let other = d
                .items
                .iter()
                .filter(|i| {
                    matches!(i.kind, Kind::Wall | Kind::Line)
                        && i.id != first.id
                        && dot(dir(i), normal(dir(first))).abs() < EPS
                })
                .filter_map(|i| {
                    let gap = dot(i.a - first.a, normal(dir(first))).abs();
                    (gap >= 0.001).then_some((i, gap))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = other {
                r.b = Pick::new(i)
            } else {
                r.a.feature = Feature::Start;
                r.b = Pick {
                    id: first.id,
                    feature: Feature::End,
                };
                r.offset_mm = 550.;
            }
        }
        r
    }
    fn corridor() -> Self {
        Self {
            mode: Mode::Fixed,
            a: Pick {
                id: 7,
                feature: Feature::Axis,
            },
            b: Pick {
                id: 8,
                feature: Feature::Axis,
            },
            mm: 1600.,
            offset_mm: -2000.,
            ..Default::default()
        }
    }
    fn read(&self, d: &Doc, b: &Book) -> Result<(Datum, Datum, f64), String> {
        let a = self.a.read(d, b)?.line(d)?;
        let other = self.b.read(d, b)?.line(d)?;
        if dot(normal(a.t), other.t).abs() > EPS {
            return Err("Die Bezüge sind nicht parallel.".into());
        }
        Ok((a, other, dot(other.p - a.p, normal(a.t))))
    }
    fn update(&mut self, d: &Doc, b: &Book) {
        if let Ok((_, _, x)) = self.read(d, b) {
            self.mm = x.abs() * 1000.;
        }
    }
    fn next_part(&self, d: &Doc, b: &Book) -> Self {
        let mut part = Self {
            a: self.b,
            after: self.editing,
            ..Default::default()
        };
        if let Ok((a, second, _)) = self.read(d, b) {
            part.offset_mm = dot(a.p + a.t * (self.offset_mm / 1000.) - second.p, second.t) * 1000.;
        }
        part
    }
    fn prepare(&self, d: &Doc, b: &Book) -> Result<Preview, String> {
        let mut next = d.clone();
        let mut book = b.clone();
        let existing = self
            .editing
            .and_then(|no| b.constraints.0.iter().find(|r| r.no == no));
        if self.editing.is_some() && existing.is_none() {
            return Err("Die gewählte Bindung fehlt.".into());
        }
        let no = existing.map_or_else(
            || {
                (1..=MAX as u32 + 1)
                    .find(|n| !b.constraints.0.iter().any(|r| r.no == *n))
                    .unwrap()
            },
            |r| r.no,
        );
        if let Some(old) = existing {
            book.constraints.0.retain(|r| r.no != no);
            if old.dim != 0 && (self.remove || !self.mode.linear()) {
                next.items.retain(|i| i.id != old.dim)
            }
        }
        let mut dim = 0;
        if !self.remove {
            let a = self.a.read(d, b)?;
            let target = self.b.read(d, b)?;
            if self.mode.linear() {
                dim = existing.map_or(0, |r| r.dim);
                if dim == 0 {
                    let ids: BTreeSet<_> = d
                        .items
                        .iter()
                        .chain(
                            b.house
                                .iter()
                                .flat_map(|h| h.levels.iter().flat_map(|f| f.plan.items.iter())),
                        )
                        .map(|i| i.id)
                        .collect();
                    dim = ids
                        .last()
                        .copied()
                        .unwrap_or(0)
                        .checked_add(1)
                        .unwrap_or_else(|| (1..).find(|v| !ids.contains(v)).unwrap());
                }
            }
            let distance = if self.mode == Mode::Fixed {
                let (_, _, x) = self.read(d, b)?;
                if x.abs() < EPS {
                    return Err("Die Bezüge fallen zusammen. Zwei getrennte Punkte wählen.".into());
                }
                if !(1.0 - EPS..=100_000_000.).contains(&self.mm) {
                    return Err("Ein positives Maß ab 1 mm eingeben.".into());
                }
                self.mm / 1000. * x.signum()
            } else {
                0.
            };
            let rule = Link {
                no,
                a,
                b: target,
                mode: self.mode,
                distance,
                after: if self.mode.linear() { self.after } else { None },
                offset: if self.mode.linear() && self.after.is_none() {
                    self.offset_mm / 1000.
                } else {
                    0.
                },
                dim,
            };
            if let Some(q) = book
                .constraints
                .0
                .iter()
                .find(|q| q.a == rule.a && q.b == rule.b && q.mode == rule.mode)
            {
                return Err(format!(
                    "B{no:02} und B{:02} verwenden dieselben Bezüge. Bestehende Bindung auswählen.",
                    q.no
                ));
            }
            book.constraints.0.push(rule);
            book.constraints.0.sort_by_key(|r| r.no);
        }
        follow(d, b, &mut next, &mut book)?;
        kern::validate(&next)?;
        if let Some(h) = &book.house {
            h.check(&next)?
        }
        let map: BTreeMap<_, _> = d.items.iter().map(|i| (i.id, i)).collect();
        let changed = next
            .items
            .iter()
            .filter(|i| map.get(&i.id).copied() != Some(*i))
            .map(|i| i.id)
            .collect::<Vec<_>>();
        Ok(Preview {
            d: next,
            b: book,
            dim,
            changed,
            no,
        })
    }
}
struct Preview {
    d: Doc,
    b: Book,
    dim: u32,
    changed: Vec<u32>,
    no: u32,
}
#[derive(Default)]
pub struct ConstraintUI {
    pub open: bool,
    source: Option<(Doc, Book)>,
    draft: Draft,
    second: bool,
    error: String,
    cache: Option<(Draft, Result<Preview, String>)>,
}
fn house_example(d: &Doc) -> bool {
    find(d, 7).is_some_and(|i| i.kind == Kind::Wall && i.a.dist(Pt::new(8., 3.25)) < EPS)
        && find(d, 8)
            .is_some_and(|i| i.kind == Kind::Wall && i.a.x.abs() < EPS && (i.b.x - 7.2).abs() < EPS)
}
impl Plan {
    pub fn open_constraints(&mut self) {
        if self.job.is_some() || self.proposal.is_some() || self.group.previewing() {
            self.note("Zuerst die laufende Bearbeitung abschließen.", true);
            return;
        }
        let mut ids = self.highlighted();
        if let Some(id) = self.sel {
            ids.insert(0, id)
        }
        let selected = self
            .book
            .constraints
            .0
            .iter()
            .find(|r| self.sel == Some(r.dim) && r.dim != 0);
        let mut draft = if let Some(r) = selected {
            Draft::existing(r, &self.doc)
        } else if house_example(&self.doc) && (ids.is_empty() || ids == [18]) {
            Draft::corridor()
        } else {
            Draft::init(&self.doc, &ids)
        };
        draft.update(&self.doc, &self.book);
        *self.constraints = ConstraintUI {
            open: true,
            source: Some((self.doc.clone(), self.book.clone())),
            draft,
            second: true,
            error: String::new(),
            cache: None,
        };
    }
    pub fn sample_constraints(&mut self) {
        self.open_constraints();
        if self.constraints.open && house_example(&self.doc) {
            self.constraints.draft = Draft::corridor();
        }
    }
    fn finish_constraint(&mut self, s: &ConstraintUI) -> Result<(), String> {
        if !s
            .source
            .as_ref()
            .is_some_and(|(d, b)| d == &self.doc && b == &self.book)
            || self.job.is_some()
            || self.proposal.is_some()
        {
            return Err("Plan inzwischen geändert. Maßbindungen neu öffnen.".into());
        }
        let mut v = s.draft.prepare(&self.doc, &self.book)?;
        if self.doc == v.d && self.book == v.b {
            return Err("Noch keine Änderung.".into());
        }
        v.b.sync(&v.d);
        let target = if v.dim > 0 {
            Some(v.dim)
        } else {
            Some(s.draft.b.id)
        };
        self.try_commit_all(v.d, v.b, true)?;
        self.tool(Tool::Select);
        self.select(target);
        self.out.local = None;
        self.out.last_folder.clear();
        self.note(
            if s.draft.remove {
                "Bindung und zugehöriges Maß entfernt."
            } else {
                "Maßbindungen aktualisiert. Strg+Z nimmt den Schritt zurück."
            },
            false,
        );
        Ok(())
    }
}

impl ConstraintUI {
    fn select(&mut self, i: &Item, d: &Doc, b: &Book) {
        let mut pick = Pick::new(i);
        if self.second {
            if self.draft.a.id == i.id {
                if self.draft.a.feature == Feature::Axis {
                    self.draft.a.feature = Feature::Start;
                }
                pick.feature = if self.draft.a.feature == Feature::End {
                    Feature::Start
                } else {
                    Feature::End
                };
            }
            self.draft.b = pick;
        } else {
            self.draft.a = pick;
        }
        self.draft.update(d, b);
        self.second = !self.second;
    }
    fn controls(&mut self, ui: &mut Ui, d: &Doc, b: &Book) {
        ui.spacing_mut().item_spacing = vec2(4., 5.);
        let before = self.draft.mode;
        ui.horizontal(|ui| {
            for mode in [Mode::Read, Mode::Fixed, Mode::Parallel, Mode::Square] {
                ui.selectable_value(&mut self.draft.mode, mode, mode.title());
            }
        });
        if before != self.draft.mode {
            if !self.draft.mode.linear() {
                self.draft.a.feature = Feature::Axis;
                self.draft.b.feature = Feature::Axis;
            }
            self.draft.update(d, b);
        }
        let linear = self.draft.mode.linear();
        for (second, label) in [(false, "A · Bezug"), (true, "B · Folgebauteil")] {
            let pick = if second { self.draft.b } else { self.draft.a };
            let current = find(d, pick.id);
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(second == self.second, label)
                    .on_hover_text("Anschließend ein Bauteil im Plan anklicken")
                    .clicked()
                {
                    self.second = second;
                }
                ComboBox::from_id_salt(("bezug", second))
                    .width(142.)
                    .selected_text(current.map_or_else(
                        || "Wählen".into(),
                        |i| format!("{} · {}", code(i), name(i.kind)),
                    ))
                    .show_ui(ui, |ui| {
                        for item in d
                            .items
                            .iter()
                            .filter(|i| allowed(i) && (linear || !i.kind.is_opening()))
                        {
                            if ui
                                .selectable_label(
                                    item.id == pick.id,
                                    format!("{} · {}", code(item), name(item.kind)),
                                )
                                .clicked()
                            {
                                self.second = second;
                                self.select(item, d, b);
                            }
                        }
                    });
            });
            if let Some(item) = current.filter(|_| linear) {
                ui.horizontal_wrapped(|ui| {
                    for &f in Feature::choices(item, true) {
                        let t = f.title(item.kind.is_opening());
                        if ui
                            .selectable_label(pick.feature == f, RichText::new(t).size(12.))
                            .clicked()
                        {
                            if second {
                                self.draft.b.feature = f
                            } else {
                                self.draft.a.feature = f
                            }
                            self.draft.update(d, b)
                        }
                    }
                });
            }
        }
        ui.horizontal(|ui| {
            if ui.small_button("A und B tauschen").clicked() {
                std::mem::swap(&mut self.draft.a, &mut self.draft.b);
                self.draft.update(d, b);
            }
            if ui.small_button("Neu").clicked() {
                self.draft = Draft::default();
                self.second = false;
            }
        });
        ui.separator();
        if linear {
            ui.horizontal(|ui| {
                if let Ok((_, _, gap)) = self.draft.read(d, b) {
                    ui.label(txt(format!("Ist  {}", m(gap.abs()))));
                }
                if self.draft.mode == Mode::Fixed {
                    ui.label(bold("Soll", 13.).color(TEAL));
                    ui.add(
                        DragValue::new(&mut self.draft.mm)
                            .speed(2.)
                            .range(1.0..=100_000_000.)
                            .max_decimals(3)
                            .suffix(" mm"),
                    );
                }
            });
            ui.horizontal(|ui| {
                if let Some(no) = self.draft.after {
                    ui.label(txt(format!("Maßlinie von B{no:02}")));
                    if ui.small_button("Kette trennen").clicked() {
                        self.draft.after = None;
                    }
                    return;
                }
                ui.label(txt("Maßlinie versetzen"));
                ui.add(
                    DragValue::new(&mut self.draft.offset_mm)
                        .speed(10.)
                        .range(-100_000_000.0..=100_000_000.)
                        .max_decimals(2)
                        .suffix(" mm"),
                );
            });
            ui.label(txt(if self.draft.mode == Mode::Fixed {
                "A bleibt Bezug. B folgt dem Sollmaß mit Türen und angeschlossenen Wänden."
            } else {
                "Das Maß folgt beiden Bezügen. Die Geometrie bleibt unverändert."
            }));
        } else {
            ui.label(txt("B dreht sich um seinen Anfang. Seine Länge bleibt erhalten. Verbundene Endpunkte folgen."));
        }
        if self.draft.editing.is_some() {
            ui.separator();
            if linear && ui.small_button("Maßkette ab B fortsetzen").clicked() {
                self.draft = self.draft.next_part(d, b);
                self.second = true;
            }
            ui.checkbox(&mut self.draft.remove, "Bindung und Maß entfernen");
        }
    }
}
fn drawing(
    ui: &mut Ui,
    s: &mut ConstraintUI,
    original: &Doc,
    b: &Book,
    v: Option<&Preview>,
    height: f32,
) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let p = ui.painter_at(r);
    p.rect_filled(r, 7, PAPER);
    let d = v.map_or(original, |x| &x.d);
    let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for i in original
        .items
        .iter()
        .chain(d.items.iter())
        .filter(|i| allowed(i) || i.kind == Kind::Dim)
    {
        for q in [i.a, i.b] {
            lo.x = lo.x.min(q.x);
            lo.y = lo.y.min(q.y);
            hi.x = hi.x.max(q.x);
            hi.y = hi.y.max(q.y);
        }
    }
    if !lo.x.is_finite() {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            "Zuerst Wände oder Linien zeichnen.",
            sem(14.),
            SUB,
        );
        return;
    }
    let scale = ((r.width() - 72.) / (hi.x - lo.x).max(0.5) as f32)
        .min((r.height() - 79.) / (hi.y - lo.y).max(0.5) as f32)
        .max(0.0001);
    let center = (hi + lo) * 0.5;
    let origin = r.center() - vec2(center.x as f32, center.y as f32) * scale;
    let at = |q: Pt| origin + vec2(q.x as f32, q.y as f32) * scale;
    let changed = v.map_or(&[] as &[u32], |x| &x.changed[..]);
    let mut hit = None;
    if let Some(q) = response
        .hover_pos()
        .or_else(|| response.interact_pointer_pos())
    {
        let mut distance = f32::INFINITY;
        for i in d
            .items
            .iter()
            .filter(|i| allowed(i) && (s.draft.mode.linear() || !i.kind.is_opening()))
        {
            let a = at(i.a);
            let v = at(i.b) - a;
            let t = ((q - a).dot(v) / v.length_sq().max(0.00001)).clamp(0., 1.);
            let gap = q.distance(a + v * t);
            let priority = gap + if i.kind.is_opening() { 0. } else { 3. };
            if gap < 8. + i.thick as f32 * scale * 0.5 && priority < distance {
                distance = priority;
                hit = Some(i.id)
            }
        }
    }
    crate::planbild::draw(&p, d, origin, scale, None, changed, hit);
    if let Some(v) = v {
        for &id in &v.changed {
            if let Some(i) = find(original, id).filter(|i| i.kind == Kind::Wall) {
                p.extend(Shape::dashed_line(
                    &[at(i.a), at(i.b)],
                    Stroke::new(1.25f32, RUST),
                    4.,
                    4.,
                ));
            }
        }
    }
    let dim = v.and_then(|x| find(d, x.dim));
    for (pick, letter, color, offset) in [(s.draft.a, "A", BLUE, -1.), (s.draft.b, "B", TEAL, 1.)] {
        if let Ok(axis) = pick.read(d, b).and_then(|a| a.line(d)) {
            let reference = if let Some(dim) = dim {
                if letter == "A" {
                    dim.a
                } else {
                    dim.b
                }
            } else {
                axis.p
            };
            let q = at(reference);
            let t = vec2(axis.t.x as f32, axis.t.y as f32);
            let mark = q + vec2(-t.y, t.x) * offset * 13. + t * 19.;
            p.line_segment([q - t * 10., q + t * 10.], Stroke::new(2.2f32, color));
            p.circle(q, 3., WHITE, Stroke::new(1.6f32, color));
            p.circle_filled(mark, 9., color);
            p.text(mark, Align2::CENTER_CENTER, letter, sem(11.5), WHITE);
        }
    }
    p.text(
        r.left_top() + vec2(12., 15.),
        Align2::LEFT_CENTER,
        if s.second {
            "B · Folgebauteil wählen"
        } else {
            "A · Bezug wählen"
        },
        sem(12.),
        if s.second { TEAL } else { BLUE },
    );
    if let Some(v) = v {
        let moved = v
            .changed
            .iter()
            .filter_map(|&id| find(d, id))
            .filter(|i| i.kind != Kind::Dim)
            .map(code)
            .collect::<Vec<_>>();
        let info = if moved.is_empty() {
            "Bauteile unverändert".into()
        } else if moved.len() <= 6 {
            format!("Geändert   {}", moved.join("   "))
        } else {
            format!("{} Bauteile geändert", moved.len())
        };
        p.text(
            r.left_bottom() + vec2(12., -14.),
            Align2::LEFT_CENTER,
            info,
            sem(11.5),
            TEAL,
        );
    }
    if let Some(i) = hit.and_then(|id| find(original, id)) {
        if response.clicked() {
            s.select(i, original, b)
        }
        response.on_hover_cursor(CursorIcon::PointingHand);
    }
}
impl Plan {
    pub fn constraints_ui(&mut self, c: &Context) {
        let mut s = std::mem::take(&mut self.constraints);
        let d = &self.doc;
        let b = &self.book;
        let width = (c.screen_rect().width() - 110.).clamp(715., 1170.);
        let height = (c.screen_rect().height() - 122.).clamp(350., 720.);
        let mut close = false;
        let mut commit = false;
        let panel = Frame::new()
            .fill(WHITE)
            .inner_margin(16)
            .corner_radius(14)
            .stroke(Stroke::new(1f32, EDGE));
        let body = |ui: &mut Ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = vec2(6., 5.);
            let before = s.draft.clone();
            ui.horizontal(|ui| {
                ui.label(bold("Maßbindungen", 20.));
                ui.label(txt(format!(
                    "{}   ·   {} Bindungen im Projekt",
                    b.level_name(b.index()),
                    b.constraints.0.len()
                )));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Schließen").clicked() {
                        close = true;
                    }
                    if house_example(d)
                        && (find(d, 8).unwrap().a.y - 4.75).abs() < EPS
                        && ui.button("Flur  1,50 → 1,60 m").clicked()
                    {
                        s.draft = Draft::corridor();
                        s.draft.editing = b
                            .constraints
                            .0
                            .iter()
                            .find(|r| {
                                r.mode == Mode::Fixed
                                    && r.a.id == 7
                                    && r.b.id == 8
                                    && r.a.feature == Feature::Axis
                                    && r.b.feature == Feature::Axis
                            })
                            .map(|r| r.no);
                        s.second = true;
                    }
                });
            });
            ui.separator();
            let body_height = height - 95.;
            let (r, _) = ui.allocate_exact_size(vec2(width, body_height), Sense::hover());
            let side = Rect::from_min_max(pos2(r.right() - 307., r.top()), r.max);
            let area = Rect::from_min_max(r.min, pos2(side.left() - 16., r.bottom()));
            let mut opts = ui.new_child(UiBuilder::new().id_salt("bezuege").max_rect(side));
            ScrollArea::vertical()
                .id_salt("vorgabe")
                .max_height(body_height)
                .show(&mut opts, |ui| s.controls(ui, d, b));
            let mut left = ui.new_child(UiBuilder::new().id_salt("modell").max_rect(area));
            let staged = s.draft.clone();
            let current = s
                .source
                .as_ref()
                .is_some_and(|(doc, book)| doc == d && book == b);
            let preview = if !current {
                Err("Plan inzwischen geändert. Maßbindungen neu öffnen.".into())
            } else if let Some((_, cached)) = s.cache.take().filter(|(draft, _)| draft == &staged) {
                cached
            } else {
                staged.prepare(d, b)
            };
            let here = b
                .constraints
                .0
                .iter()
                .filter(|q| b.level(q.a.id) == b.index())
                .collect::<Vec<_>>();
            let list = if here.is_empty() {
                30.
            } else {
                (here.len() as f32 * 29. + 8.).min(99.)
            };
            drawing(
                &mut left,
                &mut s,
                d,
                b,
                preview.as_ref().ok(),
                body_height - list,
            );
            if here.is_empty() {
                left.label(txt("Bauteile im Plan anklicken oder rechts wählen. Die gestrichelte Linie zeigt den Bestand."));
            } else {
                ScrollArea::vertical()
                    .id_salt("liste")
                    .max_height(list - 4.)
                    .show(&mut left, |ui| {
                        for q in &here {
                            let label = if q.mode.linear() {
                                let gap = q.geometry(d).map_or(0., |(_, _, x)| x.abs());
                                format!("{}   ·   {}   ·   {}", q.name(), q.mode.title(), m(gap))
                            } else {
                                format!("{}   ·   {}", q.name(), q.mode.title())
                            };
                            ui.horizontal(|ui| {
                                if ui
                                    .selectable_label(s.draft.editing == Some(q.no), label)
                                    .clicked()
                                {
                                    s.draft = Draft::existing(q, d);
                                }
                                if q.mode.linear() && ui.small_button("Fortsetzen").clicked() {
                                    s.draft = Draft::existing(q, d).next_part(d, b);
                                    s.second = true;
                                }
                            });
                        }
                    });
            }
            if before != s.draft {
                s.error.clear()
            }
            if staged != s.draft {
                c.request_repaint();
            }
            let ready = preview.as_ref().is_ok_and(|v| &v.d != d || &v.b != b);
            ui.separator();
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(width - 302., 39.),
                    Layout::top_down(Align::Min),
                    |ui| {
                        if !s.error.is_empty() {
                            ui.add(Label::new(bold(&s.error, 13.).color(RED)).truncate())
                                .on_hover_text(&s.error);
                        } else {
                            match &preview {
                                Err(why) => {
                                    ui.add(Label::new(bold(why, 13.).color(RED)).truncate())
                                        .on_hover_text(why);
                                    ui.label(txt("Der Plan bleibt unverändert."));
                                }
                                Ok(v) => {
                                    let status = if !ready {
                                        "Unverändert"
                                    } else if staged.remove {
                                        "Wird entfernt"
                                    } else {
                                        "Geprüft"
                                    };
                                    ui.label(
                                        bold(
                                            format!(
                                                "{status}   ·   B{:02}   ·   {}",
                                                v.no,
                                                staged.mode.title()
                                            ),
                                            13.,
                                        )
                                        .color(TEAL),
                                    );
                                    ui.label(txt("Modell und Maß werden gemeinsam übernommen."));
                                }
                            }
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled_ui(ready && staged == s.draft, |ui| {
                            button(ui, 158., "Übernehmen", true)
                        })
                        .inner
                        .clicked()
                    {
                        commit = true;
                    }
                    if button(ui, 117., "Verwerfen", false).clicked() {
                        close = true;
                    }
                });
            });
            if current {
                s.cache = Some((staged, preview));
            }
        };
        let modal = Modal::new(Id::new("bindung")).frame(panel).show(c, body);
        if commit {
            match self.finish_constraint(&s) {
                Ok(()) => return,
                Err(e) => s.error = e,
            }
        }
        if !close && !modal.should_close() {
            self.constraints = s;
        }
    }
}

#[cfg(test)]
mod tests;
