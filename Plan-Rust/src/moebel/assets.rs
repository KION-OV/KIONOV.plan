//! Eigene 3D-Modelle. Alle Konstruktionsmaße intern in mm.
//! Modellschlüssel bleiben stabil, Parameter liegen an der einzelnen Instanz.
use super::*;
pub(crate) mod auftrag;
mod breiten;
mod einzelteile;
use einzelteile::Drawer;
use std::collections::BTreeMap;
mod galerie;
mod katalog;
mod koerper;
pub(super) use koerper::Motion;
mod parameter;
mod platten;
mod reihen;
mod rueckwand;
use platten::Boards;
mod spalten;
use spalten::Layout as BayLayout;
#[cfg(test)]
mod tests;
mod vorschau;
pub(super) use galerie::{Gallery, Outcome};
use katalog::{Form, Spec, ALL};
use Form::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
enum Front {
    Open,
    Left,
    Right,
    Drawers,
    Rail,
}
impl Front {
    fn title(self) -> &'static str {
        match self {
            Self::Open => "Offenes Regal",
            Self::Left => "Anschlag links",
            Self::Right => "Anschlag rechts",
            Self::Drawers => "Schubladen",
            Self::Rail => "Kleiderstange",
        }
    }
}
// Alte Dateien speichern Tausendstel als nackte Zahl. Eingemessene
// Achsen behalten dagegen ihren Abstand zur gewählten Bezugskante.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Stop {
    Ratio(u16),
    Bottom { mm: u16 },
    Top { top_mm: u16 },
}
impl Stop {
    fn pinned(&self) -> bool {
        !matches!(self, Self::Ratio(_))
    }
    // Feste Achsen bleiben stehen. Weitere Achsen verteilen sich in
    // den lichten Zwischenräumen, zuerst dort, wo am meisten Platz ist.
    fn resize(stops: &mut Vec<Self>, count: usize, span: f64) -> bool {
        let mut edges: Vec<_> = stops.iter().copied().filter(Self::pinned).collect();
        if edges.len() > count || span <= 0. {
            return false;
        }
        if edges.is_empty() {
            *stops = (1..=count)
                .map(|i| Self::Ratio((1000 * i / (count + 1)) as u16))
                .collect();
            return true;
        }
        edges.push(Self::Ratio(1000));
        let mut start = 0.;
        let gaps: Vec<_> = edges
            .iter()
            .map(|s| {
                let old = start;
                start = s.z(span);
                start - old
            })
            .collect();
        if gaps.iter().any(|g| *g <= 0.) {
            return false;
        }
        let mut cells = vec![1usize; edges.len()];
        for _ in edges.len()..=count {
            let best = (0..cells.len())
                .max_by(|&a, &b| {
                    let score = |i: usize| gaps[i] / (cells[i] + 1) as f64;
                    score(a).total_cmp(&score(b))
                })
                .unwrap();
            cells[best] += 1;
        }
        stops.clear();
        start = 0.;
        for ((end, space), n) in edges.into_iter().zip(gaps).zip(cells) {
            for i in 1..n {
                let z = start + space * i as f64 / n as f64;
                stops.push(Self::Ratio((1000. * z / span).round() as u16));
            }
            if end.pinned() {
                stops.push(end);
            }
            start = end.z(span);
        }
        true
    }
    fn z(self, span: f64) -> f64 {
        match self {
            Self::Ratio(v) => span * f64::from(v) / 1000.,
            Self::Bottom { mm } => f64::from(mm),
            Self::Top { top_mm } => span - f64::from(top_mm),
        }
    }
    fn minimum(span: f64, t: f64, drawers: bool) -> f64 {
        (span * 0.032).max(if drawers { 30. } else { t + 2. })
    }
    fn valid(stops: &[Self], span: f64, t: f64, drawers: bool) -> bool {
        let min = Self::minimum(span, t, drawers);
        let mut last = 0.;
        stops.len() + usize::from(drawers) <= 12
            && stops
                .iter()
                .copied()
                .chain(std::iter::once(Self::Ratio(1000)))
                .all(|s| {
                    let z = s.z(span);
                    let ok = z - last + 1e-8 >= min;
                    last = z;
                    ok
                })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stack {
    above: bool,
    percent: u16,
    stops: Vec<Stop>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Grip {
    Auto,
    Waagrecht,
    Senkrecht,
    Knopf,
}
impl Grip {
    fn label(self, it: bool) -> &'static str {
        let pair = match self {
            Self::Auto => ("Automatisch", "Automatica"),
            Self::Waagrecht => ("Waagrecht", "Orizzontale"),
            Self::Senkrecht => ("Senkrecht", "Verticale"),
            Self::Knopf => ("Knopf", "Pomolo"),
        };
        if it {
            pair.1
        } else {
            pair.0
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bay {
    front: Front,
    weight: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fixed_mm: Option<u16>,
    stops: Vec<Stop>,
    handle: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grip: Option<Grip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grip_x: Option<u16>,
    #[serde(default = "default_angle", skip_serializing_if = "is_default_angle")]
    angle: u16,
    #[serde(default = "default_pull", skip_serializing_if = "is_default_pull")]
    pull: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stack: Option<Stack>,
    // Nummerierung jeweils ab 1 von unten, auch bei einem oben liegenden Block.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    drawers: BTreeMap<u8, Drawer>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    setbacks: BTreeMap<u8, u16>,
}
fn default_angle() -> u16 {
    78
}
fn is_default_angle(n: &u16) -> bool {
    *n == default_angle()
}
fn default_pull() -> u16 {
    65
}
fn is_default_pull(n: &u16) -> bool {
    *n == default_pull()
}
impl Bay {
    fn new(front: Front, count: usize) -> Self {
        let mut b = Self {
            front,
            weight: 100,
            fixed_mm: None,
            stops: vec![],
            handle: 65,
            grip: None,
            grip_x: None,
            angle: default_angle(),
            pull: default_pull(),
            stack: None,
            drawers: BTreeMap::new(),
            setbacks: BTreeMap::new(),
        };
        b.divide(count);
        b
    }
    fn divide(&mut self, n: usize) {
        let m = if self.front == Front::Drawers {
            n.max(1)
        } else {
            n + 1
        };
        self.stops = (1..m).map(|i| Stop::Ratio((1000 * i / m) as u16)).collect();
    }
    fn doors(&self) -> bool {
        matches!(self.front, Front::Left | Front::Right)
    }
    fn rows(&self) -> usize {
        self.stops.len() + usize::from(self.front == Front::Drawers)
    }
    // Erste Zone ist das Hauptfach, die optionale zweite ist der Schubladenblock.
    fn zones(&self, lo: f64, hi: f64, t: f64) -> ((f64, f64), Option<(f64, f64)>) {
        let Some(stack) = &self.stack else {
            return ((lo, hi), None);
        };
        let h = (hi - lo - t) * f64::from(stack.percent) / 100.;
        if stack.above {
            ((lo, hi - h - t), Some((hi - h, hi)))
        } else {
            ((lo + h + t, hi), Some((lo, lo + h)))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Asset {
    key: String,
    frame: Finish,
    accent: Finish,
    count: u8,
    reverse: bool,
    lift: u16,
    bays: Vec<Bay>,
    #[serde(default, skip_serializing_if = "Boards::empty")]
    boards: Boards,
    #[serde(default, skip_serializing_if = "rueckwand::Back::whole")]
    back: rueckwand::Back,
}
impl Asset {
    fn spec(&self) -> Option<&'static Spec> {
        ALL.iter().find(|row| row.key == self.key)
    }
    fn new(s: &Spec) -> Self {
        let mut bays = Vec::new();
        for (i, c) in s.layout.chars().enumerate() {
            let front = match c {
                'L' => Front::Left,
                'R' => Front::Right,
                'D' => Front::Drawers,
                'K' => Front::Rail,
                _ => Front::Open,
            };
            let count = if front == Front::Rail {
                1
            } else {
                s.count as usize
            };
            let mut b = Bay::new(front, count);
            if matches!((s.key, i), ("R05", 0) | ("K05", 3) | ("N11", 2)) {
                b.stack = Some(Stack {
                    above: false,
                    percent: 32,
                    stops: vec![Stop::Ratio(500)],
                });
            }
            if front == Front::Rail {
                b.stops = vec![Stop::Ratio(810)];
            }
            if s.form == WallUnit && i == 1 {
                b.weight = 180;
            }
            bays.push(b);
        }
        Self {
            key: s.key.into(),
            frame: s.frame,
            accent: s.accent,
            count: s.count,
            reverse: s.flip,
            lift: s.lift,
            bays,
            boards: Boards::default(),
            back: Default::default(),
        }
    }
    /// BIM-35 · Seitenverkehrte Ausführung. Schränke drehen die Reihenfolge der
    /// Fächer und den Anschlag, Eckmöbel wechseln den Schenkel.
    pub(super) fn spiegeln(&mut self) {
        if !self.bays.is_empty() {
            BayLayout::SchrankSpiegeln.apply(self, 0);
        }
        if matches!(self.spec().map(|s| s.form), Some(Chaise | Daybed | ReturnDesk | Bunk)) {
            self.reverse = !self.reverse;
        }
    }
    pub(super) fn validate(&self, f: &Piece) -> Result<(), String> {
        let Some(s) = self.spec() else {
            return Err("Unbekannte 3D-Möbelvorlage.".into());
        };
        let (_, counts, _, lift) = s.form.controls();
        if s.family != f.family
            || f.shop.is_some()
            || !counts.contains(&self.count)
            || !lift.contains(&self.lift)
            || self.bays.len() > 10
            || self.bays.is_empty() != s.layout.is_empty()
        {
            return Err("3D-Möbel und Parameter prüfen.".into());
        }
        let [w, d, h] = f.size.map(|v| 1000. * v);
        let (_, t, low, high) = self.inside(w, d, h);
        self.boards.validate(self, d, t, low, high)?;
        self.back.check(self.bays.len())?;
        self.widths(w, t).map_err(|e| e.message(false))?;
        for b in &self.bays {
            b.check_parts(self.boards.shelf_depth(d, t))?;
            let ((lo, hi), extra) = b.zones(low, high, t);
            if let (Some(stack), Some((bottom, top))) = (&b.stack, extra) {
                if b.front == Front::Drawers
                    || !(10..=80).contains(&stack.percent)
                    || !Stop::valid(&stack.stops, top - bottom, t, true)
                {
                    return Err("Schubladenblock prüfen. Mindestens 30 mm je Auszug.".into());
                }
            }
            if !(10..=90).contains(&b.angle)
                || !(10..=90).contains(&b.pull)
                || !(5..=95).contains(&b.handle)
                || b.grip_x.is_some_and(|x| !(5..=95).contains(&x))
                || !Stop::valid(
                    &b.stops,
                    hi - lo,
                    self.boards.shelf(t),
                    b.front == Front::Drawers,
                )
            {
                return Err("Teilung oder Griffposition prüfen.".into());
            }
        }
        Ok(())
    }
    pub(super) fn title(&self) -> Option<&'static str> {
        self.spec().map(|s| s.name)
    }
}
/// BIM-35 · Vorlage aus dem Katalog für Prüffälle.
#[cfg(test)]
pub(super) fn probe(key: &str, level: String) -> Piece {
    Piece::preset(ALL.iter().find(|s| s.key == key).unwrap(), level)
}
impl Piece {
    pub(crate) fn library_item(&self) -> bool {
        self.asset.is_some()
    }
    pub(crate) fn has_bays(&self) -> bool {
        self.asset.as_ref().is_some_and(|a| !a.bays.is_empty())
    }
    fn preset(s: &Spec, level: String) -> Self {
        let mut f = Piece::new(s.family, level);
        f.asset = Some(Box::new(Asset::new(s)));
        f.size = s.mm.map(|v| v as f64 / 1000.);
        f.finish = s.finish;
        f
    }
    pub(super) fn use_default_asset(&mut self) {
        if let Some(s) = ALL.iter().find(|s| s.family == self.family) {
            self.asset = Some(Box::new(Asset::new(s)));
        }
    }
    fn solids(&self, opened: Option<usize>) -> Vec<koerper::Part> {
        if let Some(a) = &self.asset {
            if let Some(spec) = a.spec() {
                return koerper::build(self, a, spec.form, opened);
            }
        }
        vec![]
    }
    pub(super) fn envelopes(&self, mut part: impl FnMut([f64; 4], f64, f64, [u8; 3])) {
        let [w, d, h] = self.size.map(|v| 1000. * v);
        for b in self.solids(None) {
            let [x, y, z, u, v, t] = b.bounds;
            part([x / w, y / d, u / w, v / d], z / h, t / h, b.rgb)
        }
    }
    // Dieselben Fronten und Griffe wie in der 3D-Vorschau, in Ruhelage.
    pub(super) fn moving_parts(&self) -> impl Iterator<Item = (usize, Motion, [f64; 6])> {
        self.solids(None).into_iter().filter_map(|p| {
            let (index, motion) = p.motion?;
            Some((index, motion, p.bounds))
        })
    }
    pub(super) fn asset_mesh(&self, base: f64, opened: Option<usize>) -> Vec<Face> {
        let mut faces = Vec::new();
        let a = self.axis();
        let origin = self.centre - a * (self.size[0] * 0.5) - normal(a) * (self.size[1] * 0.5);
        for b in self.solids(opened) {
            b.triangles(|points, color| {
                faces.push(Face {
                    points: points.map(|[x, y, z]| {
                        (
                            origin + a * (x / 1000.) + normal(a) * (y / 1000.),
                            base + self.offset + z / 1000.,
                        )
                    }),
                    color,
                })
            })
        }
        faces
    }
    pub(super) fn paint_asset(&self, p: &Painter, pos: impl Fn(Pt) -> Pos2) {
        let mut solids = self.solids(None);
        solids.sort_by(|a, b| a.bounds[5].total_cmp(&b.bounds[5]));
        let a = self.axis();
        let origin = self.centre - a * (self.size[0] * 0.5) - normal(a) * (self.size[1] * 0.5);
        for b in solids {
            let [r, g, blue] = b.rgb;
            let path = b
                .path()
                .into_iter()
                .map(|[x, y]| pos(origin + a * (x / 1000.) + normal(a) * (y / 1000.)))
                .collect();
            p.add(Shape::convex_polygon(
                path,
                Color32::from_rgb(r, g, blue),
                Stroke::new(0.65_f32, Color32::from_rgb(77, 89, 99)),
            ));
        }
    }
}
