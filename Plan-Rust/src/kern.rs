//! Gemeinsame Zeichenebene in Metern. X wächst nach rechts, Y nach unten.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::{Add, Mul, Sub};

const EPS: f64 = 1e-8;
const MIN_LEN: f64 = 0.001;
const LIMIT: f64 = 100_000.0;
const MAX_ITEMS: usize = 20_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

impl Pt {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn dist(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }
    fn cross(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }
    fn valid(self) -> bool {
        self.x.abs() <= LIMIT && self.y.abs() <= LIMIT
    }
}

impl Add for Pt {
    type Output = Self;
    fn add(self, q: Self) -> Self {
        Self::new(self.x + q.x, self.y + q.y)
    }
}
impl Sub for Pt {
    type Output = Self;
    fn sub(self, q: Self) -> Self {
        Self::new(self.x - q.x, self.y - q.y)
    }
}
impl Mul<f64> for Pt {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Wall,
    Line,
    Circle,
    Door,
    Window,
    Dim,
    Light,
    Air,
}

impl Kind {
    pub fn is_opening(self) -> bool {
        matches!(self, Self::Door | Self::Window)
    }
    fn point(self) -> bool {
        matches!(self, Self::Light | Self::Air)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Doc {
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "InputItem")]
pub struct Item {
    pub id: u32,
    pub kind: Kind,
    pub a: Pt,
    pub b: Pt,
    pub thick: f64,
    pub height: f64,
    pub sill: f64,
    pub host: u32,
    /// A ist der Bandpunkt. Bei einer Spiegelung kehrt sich der Öffnungssinn um.
    #[serde(skip_serializing_if = "crate::kern::normal_swing")]
    pub back_swing: bool,
}

// Fehlende Höhen hängen vom Bauteiltyp ab. Explizite Nullwerte bleiben erhalten.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct InputItem {
    id: u32,
    kind: Kind,
    a: Pt,
    b: Pt,
    thick: Option<f64>,
    height: Option<f64>,
    sill: Option<f64>,
    host: u32,
    back_swing: bool,
}

pub(crate) fn oeffnungsmasse(kind: Kind) -> (f64, f64) {
    match kind {
        Kind::Door => (2.1, 0.0),
        Kind::Window => (1.5, 0.9),
        _ => (3.0, 0.0),
    }
}
impl From<InputItem> for Item {
    fn from(v: InputItem) -> Self {
        let (height, sill) = oeffnungsmasse(v.kind);
        Self {
            id: v.id,
            kind: v.kind,
            a: v.a,
            b: v.b,
            host: v.host,
            back_swing: v.back_swing,
            thick: v.thick.unwrap_or(0.24),
            height: v.height.unwrap_or(height),
            sill: v.sill.unwrap_or(sill),
        }
    }
}
impl Default for Item {
    fn default() -> Self {
        InputItem::default().into()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    Add { item: Item },
    Set { item: Item },
    Move { id: u32, dx: f64, dy: f64 },
    Delete { id: u32 },
}

impl Item {
    fn length(&self) -> f64 {
        self.a.dist(self.b)
    }
    fn axis(&self) -> Pt {
        (self.b - self.a) * (1.0 / self.length())
    }
    fn midpoint(&self) -> Pt {
        (self.a + self.b) * 0.5
    }
    fn nearest(&self, p: Pt) -> Pt {
        if self.kind.point() || self.length() < EPS {
            return self.a;
        }
        let v = p - self.a;
        if self.kind == Kind::Circle {
            let d = p.dist(self.a);
            return if d < EPS {
                self.b
            } else {
                self.a + v * (self.length() / d)
            };
        }
        let u = self.axis();
        self.a + u * v.dot(u).clamp(0.0, self.length())
    }
}

pub(crate) fn normal_swing(value: &bool) -> bool {
    !*value
}
impl Item {
    pub fn swing(&self) -> f64 {
        if self.back_swing {
            -1.
        } else {
            1.
        }
    }
    pub fn leaf(&self) -> Pt {
        let v = self.b - self.a;
        self.a + Pt::new(-v.y, v.x) * self.swing()
    }
    pub(crate) fn opening_center(&self, wall: &Item) -> f64 {
        (self.midpoint() - wall.a).dot(wall.axis())
    }
    pub(crate) fn set_opening_span(&mut self, wall: &Item, center: f64, width: f64) {
        let axis = wall.axis();
        let reverse = (self.b - self.a).dot(axis) < 0.;
        self.a = wall.a + axis * (center - width / 2.);
        self.b = wall.a + axis * (center + width / 2.);
        if reverse {
            std::mem::swap(&mut self.a, &mut self.b);
        }
    }
    pub fn reverse_hinge(&mut self) {
        if self.kind == Kind::Door {
            std::mem::swap(&mut self.a, &mut self.b);
            self.back_swing = !self.back_swing
        }
    }
}
fn check_shape(i: &Item) -> Result<(), String> {
    if i.kind != Kind::Door && i.back_swing {
        return Err(format!(
            "Nur Türen haben eine Öffnungsrichtung. Objekt {} prüfen.",
            i.id
        ));
    }
    if !i.a.valid() || !i.b.valid() {
        return Err(format!(
            "Objekt {} liegt außerhalb des Zeichenbereichs von ±100 km.",
            i.id
        ));
    }
    if !i.kind.point() && i.length() < MIN_LEN - EPS {
        return Err(format!(
            "Objekt {} braucht mindestens 1 mm Länge oder Radius.",
            i.id
        ));
    }
    if !(0.0..=20.0).contains(&i.thick)
        || !(0.0..=1000.0).contains(&i.height)
        || !(0.0..=1000.0).contains(&i.sill)
    {
        return Err(format!(
            "Stärke, Höhe oder Brüstung von Objekt {} ist ungültig.",
            i.id
        ));
    }
    if i.kind == Kind::Wall && (i.thick < MIN_LEN || i.height < MIN_LEN) {
        return Err(format!(
            "Wand {} braucht eine positive Stärke und Höhe.",
            i.id
        ));
    }
    if !i.kind.is_opening() && i.host != 0 {
        return Err(format!(
            "Nur Türen und Fenster dürfen eine Bezugswand haben (Objekt {}).",
            i.id
        ));
    }
    if i.kind == Kind::Circle {
        let radius = i.length();
        if i.a.x.abs() + radius > LIMIT || i.a.y.abs() + radius > LIMIT {
            return Err(format!(
                "Kreis {} reicht über den Zeichenbereich hinaus.",
                i.id
            ));
        }
    }
    Ok(())
}

// Öffnungen werden als geschlossene Intervalle entlang der Wandachse geprüft.
pub(crate) fn interval(w: &Item, i: &Item) -> Result<(f64, f64), String> {
    if i.height < MIN_LEN || i.height + i.sill > w.height + EPS {
        if i.id == 0 {
            return Err(format!(
                "Höhe und Brüstung ergeben {:.3} m bei einer Wandhöhe von {:.3} m",
                i.height + i.sill,
                w.height
            )
            .replace('.', ",")
                + ".");
        }
        return Err(format!(
            "Öffnung {} passt mit dieser Höhe und Brüstung nicht in Wand {}.",
            i.id, w.id
        ));
    }
    let u = w.axis();
    let a = i.a - w.a;
    let b = i.b - w.a;
    if u.cross(a).abs() > EPS || u.cross(b).abs() > EPS {
        return Err(format!(
            "Öffnung {} liegt nicht auf der Achse von Wand {}.",
            i.id, w.id
        ));
    }
    let x = a.dot(u);
    let y = b.dot(u);
    if x.min(y) < -EPS || x.max(y) > w.length() + EPS {
        return Err(format!("Die Öffnung ragt über Wand {} hinaus.", w.id));
    }
    Ok((x.min(y), x.max(y)))
}

/// Prüft einen gespeicherten Stand ohne stilles Verschieben oder Umnummerieren.
pub fn validate(doc: &Doc) -> Result<(), String> {
    if doc.items.len() > MAX_ITEMS {
        return Err(format!("Höchstens {MAX_ITEMS} Objekte möglich."));
    }
    let mut by_id = HashMap::with_capacity(doc.items.len());
    for i in &doc.items {
        if i.id == 0 || by_id.insert(i.id, i).is_some() {
            return Err(format!("Kennung {} ist null oder mehrfach vergeben.", i.id));
        }
        check_shape(i)?;
    }
    let mut cuts = Vec::new();
    for i in doc.items.iter().filter(|i| i.kind.is_opening()) {
        let w = by_id
            .get(&i.host)
            .filter(|w| w.kind == Kind::Wall)
            .ok_or_else(|| format!("Öffnung {} hat keine gültige Bezugswand.", i.id))?;
        let (a, b) = interval(w, i)?;
        cuts.push((i.host, a, b, i.id));
    }
    cuts.sort_by(|x, y| x.0.cmp(&y.0).then_with(|| x.1.total_cmp(&y.1)));
    for pair in cuts.windows(2) {
        let (w, _, end, id) = pair[0];
        let (other, start, _, id2) = pair[1];
        if w == other && start < end - EPS {
            return Err(format!(
                "Die Öffnungen {id} und {id2} überlappen sich auf Wand {w}."
            ));
        }
    }
    Ok(())
}

fn wall_for(doc: &Doc, host: u32, p: Pt) -> Result<&Item, String> {
    let walls = doc.items.iter().filter(|i| i.kind == Kind::Wall);
    if host != 0 {
        return walls
            .into_iter()
            .find(|i| i.id == host)
            .ok_or_else(|| format!("Bezugswand {host} fehlt."));
    }
    let mut best = None;
    let mut distance = f64::INFINITY;
    let mut tie = false;
    for w in walls {
        let d = w.nearest(p).dist(p);
        if d < distance - EPS {
            best = Some(w);
            distance = d;
            tie = false;
        } else if (d - distance).abs() <= EPS {
            tie = true;
        }
    }
    if tie {
        return Err("Mehrere Wände sind gleich nah. Wähle eine Bezugswand.".into());
    }
    best.ok_or_else(|| "Zeichne zuerst eine Wand für die Öffnung.".into())
}

fn place(doc: &Doc, i: &mut Item, p: Pt, width: f64) -> Result<(), String> {
    if !p.valid() || !width.is_finite() || width < MIN_LEN - EPS {
        return Err("Wähle eine gültige Position und eine Öffnungsbreite ab 1 mm.".into());
    }
    let w = wall_for(doc, i.host, p)?;
    let u = w.axis();
    let t = (p - w.a).dot(u);
    // Die Anschlagseite einer bestehenden Tür gehört zur Geometrie.
    let turn = i.kind == Kind::Door && (i.b - i.a).dot(u) < -EPS;
    i.a = w.a + u * (t - width / 2.0);
    i.b = w.a + u * (t + width / 2.0);
    if turn {
        std::mem::swap(&mut i.a, &mut i.b);
    }
    i.host = w.id;
    i.thick = w.thick;
    check_shape(i)?;
    interval(w, i)?;
    Ok(())
}

/// Liefert einen geprüften Entwurf. Die endgültige ID entsteht erst bei Add.
pub fn opening(doc: &Doc, host: u32, center: Pt, kind: Kind, width: f64) -> Result<Item, String> {
    opening_at(doc, host, center, kind, width, None)
}
/// Prüft eine vorgegebene Höhe schon beim Platzieren. So ist z. B. ein
/// niedriges Fenster auch in einer Wand unter 2,40 m möglich.
pub(crate) fn opening_at(
    doc: &Doc,
    host: u32,
    center: Pt,
    kind: Kind,
    width: f64,
    vertical: Option<(f64, f64)>,
) -> Result<Item, String> {
    if !kind.is_opening() {
        return Err("Wähle eine Tür oder ein Fenster.".into());
    }
    let mut item = Item::from(InputItem {
        kind,
        host,
        height: vertical.map(|v| v.0),
        sill: vertical.map(|v| v.1),
        ..Default::default()
    });
    place(doc, &mut item, center, width)?;
    let w = wall_for(doc, item.host, center)?;
    let (a, b) = interval(w, &item)?;
    for other in doc
        .items
        .iter()
        .filter(|i| i.host == w.id && i.kind.is_opening())
    {
        let (c, d) = interval(w, other)?;
        if a < d - EPS && c < b - EPS {
            return Err(format!("Hier liegt bereits die Öffnung {}.", other.id));
        }
    }
    Ok(item)
}

fn index(doc: &Doc, id: u32) -> Result<usize, String> {
    doc.items
        .iter()
        .position(|i| i.id == id)
        .ok_or_else(|| format!("Objekt {id} fehlt."))
}

fn prepare(doc: &Doc, mut item: Item) -> Result<Item, String> {
    check_shape(&item)?;
    if item.kind.is_opening() {
        let p = item.midpoint();
        let width = item.length();
        place(doc, &mut item, p, width)?;
    }
    Ok(item)
}

fn replace(doc: &mut Doc, idx: usize, item: Item) -> Result<(), String> {
    let new = prepare(doc, item)?;
    let old = std::mem::replace(&mut doc.items[idx], new.clone());
    if old.kind == Kind::Wall && new.kind == Kind::Wall {
        // Die Öffnungsbreite und beide Abstände vom Wandanfang bleiben in Metern erhalten.
        let relocate = |p: Pt| new.a + new.axis() * (p - old.a).dot(old.axis());
        for i in doc.items.iter_mut().filter(|i| i.host == old.id) {
            i.a = relocate(i.a);
            i.b = relocate(i.b);
            i.thick = new.thick;
        }
    }
    Ok(())
}

/// Befehle arbeiten der Reihe nach auf einer Kopie. Nur ein vollständiger,
/// geometrisch gültiger Endstand verlässt diese Funktion.
pub fn apply(doc: &Doc, ops: &[Op]) -> Result<Doc, String> {
    validate(doc)?;
    let mut next = doc.clone();
    let mut max_id = doc.items.iter().map(|i| i.id).max().unwrap_or(0);
    for op in ops {
        match op {
            Op::Add { item } => {
                if next.items.len() >= MAX_ITEMS {
                    return Err(format!("Höchstens {MAX_ITEMS} Objekte möglich."));
                }
                let mut i = item.clone();
                if i.id == 0 {
                    i.id = match max_id.checked_add(1) {
                        Some(id) => id,
                        None => (1..=MAX_ITEMS as u32)
                            .find(|id| !next.items.iter().chain(&doc.items).any(|v| v.id == *id))
                            .ok_or("Keine freie Kennung verfügbar.")?,
                    };
                } else if next
                    .items
                    .iter()
                    .chain(&doc.items)
                    .any(|other| other.id == i.id)
                {
                    return Err(format!("Kennung {} ist bereits vergeben.", i.id));
                }
                max_id = max_id.max(i.id);
                let item = prepare(&next, i)?;
                next.items.push(item);
            }
            Op::Set { item } => {
                let idx = index(&next, item.id)?;
                replace(&mut next, idx, item.clone())?;
            }
            Op::Move { id, dx, dy } => {
                let idx = index(&next, *id)?;
                let mut moved = next.items[idx].clone();
                let delta = Pt::new(*dx, *dy);
                moved.a = moved.a + delta;
                if moved.kind.point() {
                    moved.b = moved.a;
                } else {
                    moved.b = moved.b + delta;
                }
                replace(&mut next, idx, moved)?;
            }
            Op::Delete { id } => {
                index(&next, *id)?;
                next.items.retain(|i| i.id != *id && i.host != *id);
            }
        }
    }
    validate(&next)?;
    Ok(next)
}

// Für Kreise sind bis zu zwei Schnittpunkte möglich. Tangenten liefern nur einen.
fn intersections(a: &Item, b: &Item, mut emit: impl FnMut(Pt)) {
    if a.kind == Kind::Circle && b.kind == Kind::Circle {
        let d = a.a.dist(b.a);
        let (r, s) = (a.length(), b.length());
        if d < EPS || d > r + s + EPS || d < (r - s).abs() - EPS {
            return;
        }
        let u = (b.a - a.a) * (1.0 / d);
        let x = (r * r - s * s + d * d) / (2.0 * d);
        let y = (r * r - x * x).max(0.0).sqrt();
        let foot = a.a + u * x;
        let v = Pt::new(-u.y, u.x) * y;
        emit(foot + v);
        if y > EPS {
            emit(foot - v);
        }
    } else if a.kind == Kind::Circle || b.kind == Kind::Circle {
        let (circle, line) = if a.kind == Kind::Circle {
            (a, b)
        } else {
            (b, a)
        };
        let u = line.axis();
        let center = circle.a - line.a;
        let t = center.dot(u);
        let d = center.cross(u).abs();
        let r = circle.length();
        if d > r + EPS {
            return;
        }
        let offset = (r * r - d * d).max(0.0).sqrt();
        for x in [t - offset, t + offset] {
            if x >= -EPS && x <= line.length() + EPS {
                emit(line.a + u * x);
            }
            if offset < EPS {
                break;
            }
        }
    } else {
        let u = a.axis();
        let v = b.axis();
        let denom = u.cross(v);
        if denom.abs() < 1e-12 {
            return;
        }
        let delta = b.a - a.a;
        let x = delta.cross(v) / denom;
        let y = delta.cross(u) / denom;
        if x >= -EPS && x <= a.length() + EPS && y >= -EPS && y <= b.length() + EPS {
            emit(a.a + u * x);
        }
    }
}

/// Toleranz und Rasterweite beziehen sich auf das Modell in Metern.
pub fn snap(doc: &Doc, p: Pt, tol: f64, grid: f64, skip: Option<u32>) -> (Pt, &'static str) {
    let tol = if tol.is_finite() { tol.max(0.0) } else { 0.0 };
    let mut candidates = [None; 4];
    let mut near = Vec::new();
    let mut offer = |rank: usize, q: Pt| {
        let d = p.dist(q);
        if d <= tol && candidates[rank].map_or(true, |(best, _)| d < best) {
            candidates[rank] = Some((d, q));
        }
    };
    for i in &doc.items {
        if skip == Some(i.id) || i.host != 0 && skip == Some(i.host) {
            continue;
        }
        if i.kind.point() {
            offer(0, i.a);
            continue;
        }
        if i.kind == Kind::Circle {
            offer(1, i.a);
        } else {
            offer(0, i.a);
            offer(0, i.b);
            offer(1, i.midpoint());
        }
        let q = i.nearest(p);
        if p.dist(q) <= tol {
            offer(3, q);
            near.push(i);
        }
    }
    if candidates[0].is_none() && candidates[1].is_none() {
        for (index, a) in near.iter().enumerate() {
            for b in &near[..index] {
                intersections(a, b, |q| {
                    let d = p.dist(q);
                    if d <= tol && candidates[2].map_or(true, |(best, _)| d < best) {
                        candidates[2] = Some((d, q));
                    }
                });
            }
        }
    }
    for (choice, label) in
        candidates
            .into_iter()
            .zip(["Endpunkt", "Mitte", "Schnittpunkt", "Kante"])
    {
        if let Some((_, q)) = choice {
            return (q, label);
        }
    }
    if grid > 0.0 && grid.is_finite() {
        let q = Pt::new((p.x / grid).round() * grid, (p.y / grid).round() * grid);
        if q.valid() {
            return (q, "Raster");
        }
    }
    (p, "Frei")
}

pub fn hit(doc: &Doc, p: Pt, tol: f64) -> Option<u32> {
    let tol = tol.max(0.0);
    doc.items
        .iter()
        .rev()
        .filter_map(|i| {
            let d = i.nearest(p).dist(p);
            let half = if i.kind.is_opening() || i.kind == Kind::Wall {
                i.thick / 2.0
            } else {
                0.0
            };
            (d <= tol + half).then_some((!i.kind.is_opening(), d, i.id))
        })
        .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)))
        .map(|(_, _, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(id: u32) -> Item {
        Item {
            id,
            b: Pt::new(8.0, 0.0),
            ..Item::default()
        }
    }

    #[test]
    fn anschlag_und_oeffnungsseite_bleiben_zwei_verschiedene_groessen() {
        let w = Item {
            id: 1,
            a: Pt::new(1., 1.),
            b: Pt::new(7., 9.),
            height: 3.,
            thick: 0.36,
            ..Default::default()
        };
        let mut d = Doc {
            items: vec![w.clone()],
        };
        let mut door = opening(&d, 1, Pt::new(4., 5.), Kind::Door, 1.4).unwrap();
        door.id = 3;
        let mut old = door.clone();
        let same = |p: Pt, q: Pt| assert!(p.dist(q) < 1e-10, "{p:?} statt {q:?}");
        for _ in 0..2 {
            door.reverse_hinge();
            same(old.b, door.a);
            same(old.leaf() - old.a, door.leaf() - door.a);
            validate(&Doc {
                items: vec![w.clone(), door.clone()],
            })
            .unwrap();
            let text = serde_json::to_string(&door).unwrap();
            assert_eq!(text.contains("back_swing"), door.back_swing);
            assert_eq!(serde_json::from_str::<Item>(&text).unwrap(), door);
            old = door.clone();
        }
        door.back_swing = true;
        same(door.leaf() - door.a, old.a - old.leaf());
        d.items.push(door);
        let moved = apply(
            &d,
            &[Op::Move {
                id: 3,
                dx: 1.2,
                dy: 1.6,
            }],
        )
        .unwrap();
        same(moved.items[1].leaf(), d.items[1].leaf() + Pt::new(1.2, 1.6));
        for kind in [Kind::Window, Kind::Wall, Kind::Line] {
            let mut bad = moved.clone();
            bad.items[1].kind = kind;
            assert!(validate(&bad).unwrap_err().contains("Öffnungsrichtung"));
        }
    }
    #[test]
    fn eine_gespiegelte_tuer_ueberlebt_kern_und_ifc_export() {
        let (mut d, b) = crate::wohnhaus::project().unwrap();
        let old = crate::detail::encode(&d, &b);
        assert!(!old.contains("back_swing"));
        let i = d.items.iter_mut().find(|i| i.id == 127).unwrap();
        i.back_swing = true;
        let text = crate::detail::encode(&d, &b);
        assert_ne!(text, old);
        let (out, book) = crate::detail::decode(text.as_bytes()).unwrap();
        assert_eq!(out, d);
        let ifc = crate::ifc::write(&out, &book, &book.meta).unwrap();
        for key in ["HingeTowardHostStart", "OpensAgainstPlanNormal"] {
            assert!(ifc.contains(key))
        }
        let leaf = out.items.iter().find(|i| i.id == 127).unwrap().leaf();
        assert!(leaf.dist(Pt::new(10.4, 5.)) < 1e-10);
    }
    fn sample() -> Doc {
        let doc = Doc {
            items: vec![wall(17)],
        };
        let item = opening(&doc, 0, Pt::new(2.0, 0.3), Kind::Window, 2.0).unwrap();
        apply(&doc, &[Op::Add { item }]).unwrap()
    }

    #[test]
    fn json_defaults_and_strict_schema() {
        let ops: Vec<Op> = serde_json::from_str(
            r#"[
            {"op":"add","item":{"id":40,"kind":"wall","b":{"x":8,"y":0}}},
            {"op":"add","item":{"kind":"window","a":{"x":1,"y":0.2},"b":{"x":3,"y":0.2}}},
            {"op":"add","item":{"kind":"light","id":9,"a":{"x":2,"y":3}}}
        ]"#,
        )
        .unwrap();
        let doc = apply(&Doc::default(), &ops).unwrap();
        assert_eq!(doc.items[0], wall(40));
        let win = &doc.items[1];
        assert_eq!((win.id, win.host, win.sill, win.height), (41, 40, 0.9, 1.5));
        assert_eq!(win.a, Pt::new(1.0, 0.0));
        assert_eq!(doc.items[2].id, 9);
        assert_eq!(
            serde_json::from_str::<Doc>(&serde_json::to_string(&doc).unwrap()).unwrap(),
            doc
        );
        assert!(serde_json::from_str::<Item>(r#"{"kind":"wall","mystery":3}"#).is_err());
        assert!(serde_json::from_str::<Op>(r#"{"op":"delete","id":1,"extra":2}"#).is_err());
        assert!(serde_json::from_str::<Doc>(r#"{"items":[],"extra":true}"#).is_err());
    }

    #[test]
    fn wall_edit_preserves_opening_and_cascades_deletion() {
        let doc = sample();
        let vertical = Item {
            a: Pt::new(1.0, 1.0),
            b: Pt::new(1.0, 7.0),
            thick: 0.32,
            ..wall(17)
        };
        let edited = apply(
            &doc,
            &[
                Op::Set { item: vertical },
                Op::Move {
                    id: 17,
                    dx: 1.0,
                    dy: 2.0,
                },
            ],
        )
        .unwrap();
        let win = &edited.items[1];
        assert_eq!((win.a, win.b), (Pt::new(2.0, 4.0), Pt::new(2.0, 6.0)));
        assert_eq!(win.thick, 0.32);
        assert_eq!(hit(&edited, Pt::new(2.12, 5.0), 0.01), Some(18));
        assert_eq!(
            apply(&edited, &[Op::Delete { id: 17 }]).unwrap(),
            Doc::default()
        );
        assert_eq!(doc.items[0], wall(17));
    }

    #[test]
    fn invalid_batch_rolls_back() {
        let doc = sample();
        let before = doc.clone();
        let result = apply(
            &doc,
            &[
                Op::Move {
                    id: 17,
                    dx: 5.0,
                    dy: 0.0,
                },
                Op::Move {
                    id: 18,
                    dx: -2.0,
                    dy: 0.0,
                },
            ],
        );
        assert!(result.is_err());
        assert_eq!(doc, before);
        assert!(apply(&doc, &[Op::Add { item: wall(17) }]).is_err());
        // Ein Agent darf eine gelöschte Nummer im selben Auftrag nicht neu besetzen.
        assert!(apply(&doc, &[Op::Delete { id: 17 }, Op::Add { item: wall(17) }]).is_err());
        assert!(apply(&doc, &[Op::Delete { id: 99 }]).is_err());
        assert!(apply(
            &doc,
            &[Op::Set {
                item: Item {
                    b: Pt::new(2.0, 0.0),
                    ..wall(17)
                }
            }]
        )
        .is_err());
        assert!(apply(
            &doc,
            &[Op::Move {
                id: 17,
                dx: f64::NAN,
                dy: 0.0
            }]
        )
        .is_err());
    }

    #[test]
    fn openings_require_unique_wall_and_free_span() {
        let mut doc = sample();
        let pos = Pt::new(2.5, 0.0);
        assert!(opening(&doc, 17, pos, Kind::Door, 1.0).is_err());
        assert!(opening(&doc, 17, Pt::new(7.7, 0.0), Kind::Door, 0.9).is_err());
        assert!(opening(&doc, 17, Pt::new(3.5, 0.0), Kind::Door, 1.0).is_ok());
        let mut second = wall(22);
        second.a.y = 4.0;
        second.b.y = 4.0;
        doc.items.push(second);
        let center = Pt::new(6.0, 2.0);
        assert!(opening(&doc, 0, center, Kind::Window, 1.0).is_err());
        assert_eq!(
            opening(&doc, 22, center, Kind::Window, 1.0).unwrap().a,
            Pt::new(5.5, 4.0)
        );
        let clash = Item {
            id: 55,
            ..doc.items[1].clone()
        };
        assert!(apply(&doc, &[Op::Add { item: clash }]).is_err());
    }

    #[test]
    fn import_is_never_repaired_silently() {
        let mut doc = sample();
        doc.items[1].host = 0;
        assert!(validate(&doc).is_err());
        doc.items[1].host = 17;
        doc.items[1].a.y = 0.005;
        assert!(validate(&doc).is_err());
        doc.items[1].a.y = 0.0;
        doc.items[1].sill = 2.0;
        assert!(validate(&doc).is_err());
        doc.items[1].sill = 0.9;
        doc.items[1].id = 17;
        assert!(validate(&doc).is_err());
        assert!(validate(&Doc {
            items: vec![Item {
                id: 1,
                ..Default::default()
            }]
        })
        .is_err());
    }

    #[test]
    fn snap_features_and_grid() {
        let line = Item {
            id: 2,
            kind: Kind::Line,
            a: Pt::new(3.0, -1.0),
            b: Pt::new(3.0, 4.0),
            ..Default::default()
        };
        let doc = Doc {
            items: vec![wall(1), line],
        };
        let pick = |x, y| snap(&doc, Pt::new(x, y), 0.05, 0.25, None);
        assert_eq!(pick(0.01, 0.01), (Pt::new(0.0, 0.0), "Endpunkt"));
        assert_eq!(pick(4.0, 0.01), (Pt::new(4.0, 0.0), "Mitte"));
        assert_eq!(pick(3.01, 0.01), (Pt::new(3.0, 0.0), "Schnittpunkt"));
        assert_eq!(pick(1.75, 0.01), (Pt::new(1.75, 0.0), "Kante"));
        assert_eq!(pick(9.26, -0.26), (Pt::new(9.25, -0.25), "Raster"));
        let q = Pt::new(1.75, 0.01);
        assert_eq!(snap(&doc, q, 0.05, 0.0, Some(1)), (q, "Frei"));
    }

    #[test]
    fn snap_circle_and_segment_intersections() {
        let circle = Item {
            id: 2,
            kind: Kind::Circle,
            a: Pt::new(2.0, 0.0),
            b: Pt::new(2.0, 1.0),
            ..Default::default()
        };
        let mut doc = Doc {
            items: vec![wall(1), circle.clone()],
        };
        assert_eq!(
            snap(&doc, Pt::new(3.01, 0.01), 0.05, 0.0, None),
            (Pt::new(3.0, 0.0), "Schnittpunkt")
        );
        doc.items[0] = Item {
            id: 1,
            a: Pt::new(3.0, 0.0),
            b: Pt::new(3.0, 1.0),
            ..circle
        };
        let (q, kind) = snap(&doc, Pt::new(2.5, 0.86), 0.02, 0.0, None);
        assert_eq!(kind, "Schnittpunkt");
        assert!(q.dist(Pt::new(2.5, 0.75f64.sqrt())) < EPS);
    }
}
