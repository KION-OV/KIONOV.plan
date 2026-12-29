use super::{add, fingerabdruck::sha256, norm, rotate, sub, Alignment, V};
pub(super) mod achsen; // BIM-33
use ifc_lite_core::{attribute_names_for_schema, parse_entity, EntityScanner, Token};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    Length(f64),
    Number(f64),
    Text(String),
}
impl Value {
    pub fn same(&self, v: &Self, tol: f64) -> bool {
        match (self, v) {
            (Self::Length(a), Self::Length(b)) => (a - b).abs() <= tol,
            (Self::Number(a), Self::Number(b)) => (a - b).abs() <= 1e-8,
            _ => self == v,
        }
    }
    pub fn label(&self) -> String {
        match self {
            Self::Length(v) => format!("{:.2} mm", 1000. * v).replace('.', ","),
            Self::Number(v) => format!("{v:.5}").replace('.', ","),
            Self::Text(t) => t.clone(),
        }
    }
}
fn text(t: Option<&Token>) -> String {
    match t {
        Some(Token::String(raw)) => {
            ifc_lite_core::decode_ifc_string(&String::from_utf8_lossy(raw).replace("''", "'"))
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect()
        }
        Some(Token::Enum(raw)) => String::from_utf8_lossy(raw).to_uppercase(),
        _ => String::new(),
    }
}
fn num(t: &Token) -> Option<f64> {
    match t {
        Token::Integer(n) => Some(*n as f64),
        Token::Float(v) => Some(*v),
        _ => None,
    }
}
fn id(t: Option<&Token>) -> Option<u32> {
    if let Some(Token::EntityRef(id)) = t {
        Some(*id)
    } else {
        None
    }
}
fn many(t: Option<&Token>) -> Vec<u32> {
    match t {
        Some(Token::List(v)) => v.iter().filter_map(|x| id(Some(x))).collect(),
        _ => vec![],
    }
}
fn val(t: &Token, scale: f64) -> Option<Value> {
    let (kind, inner) = match t {
        Token::TypedValue(ty, xs) => (String::from_utf8_lossy(ty).to_uppercase(), xs.first()?),
        _ => (String::new(), t),
    };
    if let Some(v) = num(inner) {
        return Some(if kind.ends_with("LENGTHMEASURE") {
            Value::Length(v * scale)
        } else {
            Value::Number(v)
        });
    }
    matches!(inner, Token::String(_) | Token::Enum(_)).then(|| Value::Text(text(Some(inner))))
}
fn xyz(t: Option<&Token>) -> Option<V> {
    let Token::List(xs) = t? else { return None };
    Some([
        num(xs.first()?)?,
        num(xs.get(1)?)?,
        xs.get(2).and_then(num).unwrap_or(0.),
    ])
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(p: V) -> Option<V> {
    let l = norm(p);
    (l > 1e-12 && l.is_finite()).then(|| p.map(|x| x / l))
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    pub origin: V,
    pub axes: [V; 3],
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            origin: [0.; 3],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        }
    }
}
impl Pose {
    fn vector(&self, v: V) -> V {
        std::array::from_fn(|i| {
            self.axes[0][i] * v[0] + self.axes[1][i] * v[1] + self.axes[2][i] * v[2]
        })
    }
    pub fn mapped(self, t: &Alignment) -> Self {
        Self {
            origin: t.map(self.origin),
            axes: self.axes.map(|v| rotate(v, t.north_deg)),
        }
    }
}
#[derive(Default)]
struct Context {
    points: BTreeMap<u32, V>,
    dirs: BTreeMap<u32, V>,
    axes: BTreeMap<u32, (u32, Option<u32>, Option<u32>)>,
    placements: BTreeMap<u32, (Option<u32>, u32)>,
    shape: BTreeMap<u32, Vec<u32>>,
    bodies: BTreeMap<u32, Vec<u32>>,
    blocks: BTreeMap<u32, (u32, u32, u32, f64)>,
    rectangles: BTreeMap<u32, (f64, f64)>,
}
#[derive(Clone, Copy)]
pub(super) struct Block {
    pub pose: Pose,
    pub size: V,
}
impl Context {
    fn block(&self, repr: u32, pose: Pose, scale: f64) -> Option<Block> {
        let body = self
            .shape
            .get(&repr)?
            .iter()
            .filter_map(|n| self.bodies.get(n))
            .collect::<Vec<_>>();
        let [body] = body.as_slice() else { return None };
        let [solid] = body.as_slice() else {
            return None;
        };
        let &(profile, axis, extrude, h) = self.blocks.get(solid)?;
        let &(x, y) = self.rectangles.get(&profile)?;
        let at = self.relative(pose, axis, scale)?;
        let up = unit(*self.dirs.get(&extrude)?)?;
        if norm(sub(up, [0., 0., 1.])) > 1e-8 || norm(sub(at.axes[2], [0., 0., 1.])) > 1e-8 {
            return None;
        }
        let size = [x * scale, y * scale, h * scale];
        size.iter()
            .all(|n| (0.001..=500.).contains(n))
            .then_some(Block { pose: at, size })
    }
    fn pose(&self, index: u32, scale: f64, depth: u8) -> Option<Pose> {
        if depth > 64 {
            return None;
        }
        let &(parent, axis) = self.placements.get(&index)?;
        let base = if let Some(k) = parent {
            self.pose(k, scale, depth + 1)?
        } else {
            Pose::default()
        };
        self.relative(base, axis, scale)
    }
    fn relative(&self, base: Pose, axis: u32, scale: f64) -> Option<Pose> {
        let &(point, up, right) = self.axes.get(&axis)?;
        let at = self.points.get(&point)?.map(|x| x * scale);
        let z = unit(if let Some(k) = up {
            *self.dirs.get(&k)?
        } else {
            [0., 0., 1.]
        })?;
        let x = if let Some(k) = right {
            *self.dirs.get(&k)?
        } else {
            [1., 0., 0.]
        };
        let y = unit(cross(z, x))?;
        let origin = add(base.origin, base.vector(at));
        if !origin.iter().all(|v| v.abs() < 1e10) {
            return None;
        }
        Some(Pose {
            origin,
            axes: [cross(y, z), y, z].map(|v| base.vector(v)),
        })
    }
}
#[derive(Default)]
pub(super) struct Element {
    pub class: String,
    pub name: String,
    pub ty: String,
    /// Name des zugeordneten IFC-Typs (KOD-04).
    pub typname: String,
    pub attrs: BTreeMap<String, Value>,
    pub tri: Vec<[V; 3]>,
    pub pose: Option<Pose>,
    pub center: V,
    pub local: Vec<V>,
    pub span: V,
    pub area: f64,
    pub volume: f64,
    pub block: Option<Block>,
    pub related: Vec<String>,
    pub storeys: Vec<String>,
}
impl Element {
    fn measure(&mut self) {
        if self.tri.is_empty() {
            return;
        }
        let pose = self.pose.unwrap_or_default();
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for &face in &self.tri {
            let [a, b, c] = face.map(|p| pose.axes.map(|u| dot(sub(p, pose.origin), u)));
            self.area += 0.5 * norm(cross(sub(b, a), sub(c, a)));
            self.volume += dot(a, cross(b, c)) / 6.;
            for p in [a, b, c] {
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
                self.local.push(p)
            }
        }
        self.volume = self.volume.abs();
        self.span = sub(hi, lo);
        let mid = add(lo, hi).map(|x| x * 0.5);
        self.center = add(pose.origin, pose.vector(mid));
        for p in &mut self.local {
            *p = sub(*p, mid)
        }
        self.local.sort_by(|a, b| {
            a[0].total_cmp(&b[0])
                .then_with(|| a[1].total_cmp(&b[1]))
                .then_with(|| a[2].total_cmp(&b[2]))
        });
        self.local.dedup();
    }
}
pub(super) struct Model {
    pub fingerprint: String,
    pub unit: String,
    pub schema: String,
    pub records: BTreeMap<String, Element>,
    pub warnings: Vec<String>,
    /// Achsraster der Datei (BIM-33).
    pub raster: Vec<achsen::Fremdraster>,
    /// Sachangaben für die IDS-Prüfung. Ein Fehler sperrt nur diese Prüfung.
    pub fakten: Result<std::sync::Arc<crate::ids::Modell>, String>,
    /// Bauteile für die Übernahme (IFC-10). Ein Fehler sperrt nur diese.
    pub fach: Result<std::sync::Arc<crate::ifc_fach::Quelle>, String>,
}
pub(super) fn read(bytes: Vec<u8>, stop: &AtomicBool) -> Result<Model, String> {
    let inv = crate::ifc_check::read(&bytes)?;
    let fingerprint = sha256(&bytes);
    let scene = crate::ifc_modell::reference_mesh(bytes.clone(), stop)?;
    let mut warnings = inv.warnings;
    warnings.extend(scene.warnings);
    let scale = scene.unit.metres;
    let mut context = Context::default();
    let mut raster = achsen::Sammler::default(); // BIM-33
    let mut relations = BTreeMap::<u32, Vec<u32>>::new();
    let mut storeys = BTreeMap::<u32, Vec<u32>>::new();
    let mut products = BTreeMap::new();
    let mut types = BTreeMap::new();
    let mut values = BTreeMap::new();
    let mut sets = BTreeMap::new();
    let mut assigned = BTreeMap::new();
    let mut linked = BTreeMap::<u32, BTreeSet<u32>>::new();
    let mut scan = EntityScanner::new(&bytes);
    let mut unhandled = 0;
    while let Some((step, raw, a, b)) = scan.next_entity() {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        let (_, _, t) =
            parse_entity(&bytes[a..b]).map_err(|_| format!("STEP #{step} unlesbar."))?;
        let class = raw.to_ascii_uppercase();
        raster.nimm(&class, step, &t);
        match class.as_str() {
            "IFCEXTRUDEDAREASOLID" => {
                if let (Some(profile), Some(axis), Some(up), Some(h)) = (
                    id(t.first()),
                    id(t.get(1)),
                    id(t.get(2)),
                    t.get(3).and_then(num),
                ) {
                    context.blocks.insert(step, (profile, axis, up, h));
                }
            }
            "IFCRECTANGLEPROFILEDEF" if matches!(t.get(2), Some(Token::Null)) => {
                if let (Some(x), Some(y)) = (t.get(3).and_then(num), t.get(4).and_then(num)) {
                    context.rectangles.insert(step, (x, y));
                }
            }
            "IFCSHAPEREPRESENTATION" if text(t.get(1)).eq_ignore_ascii_case("Body") => {
                context.bodies.insert(step, many(t.get(3)));
            }
            "IFCPRODUCTDEFINITIONSHAPE" => {
                context.shape.insert(step, many(t.get(2)));
            }
            "IFCRELVOIDSELEMENT" | "IFCRELFILLSELEMENT" => {
                if let (Some(a), Some(b)) = (id(t.get(4)), id(t.get(5))) {
                    relations.entry(a).or_default().push(b);
                }
            }
            "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                if let Some(level) = id(t.get(5)) {
                    for n in many(t.get(4)) {
                        storeys.entry(n).or_default().push(level);
                    }
                }
            }
            "IFCCARTESIANPOINT" => {
                if let Some(p) = xyz(t.first()) {
                    context.points.insert(step, p);
                }
            }
            "IFCDIRECTION" => {
                if let Some(u) = xyz(t.first()) {
                    context.dirs.insert(step, u);
                }
            }
            "IFCAXIS2PLACEMENT3D" => {
                if let Some(at) = id(t.first()) {
                    context.axes.insert(step, (at, id(t.get(1)), id(t.get(2))));
                }
            }
            "IFCLOCALPLACEMENT" => {
                if let Some(axis) = id(t.get(1)) {
                    context.placements.insert(step, (id(t.first()), axis));
                }
            }
            "IFCPROPERTYSINGLEVALUE" => {
                if matches!(t.get(3), None | Some(Token::Null)) {
                    if let Some(v) = t.get(2).and_then(|v| val(v, scale)) {
                        values.insert(step, (text(t.first()), v));
                    }
                } else {
                    unhandled += 1;
                }
            }
            "IFCPROPERTYSET" => {
                sets.insert(step, (text(t.get(2)), many(t.get(4))));
            }
            "IFCRELDEFINESBYTYPE" | "IFCRELDEFINESBYPROPERTIES" => {
                if let Some(k) = id(t.get(5)) {
                    for target in many(t.get(4)) {
                        if class == "IFCRELDEFINESBYTYPE" {
                            assigned.insert(target, k);
                        } else {
                            linked.entry(target).or_default().insert(k);
                        }
                    }
                }
            }
            _ => {
                let guid = text(t.first());
                if guid.len() != 22 {
                    continue;
                }
                let attr = attribute_names_for_schema(&inv.schema, &class).and_then(|names| {
                    names
                        .iter()
                        .position(|name| name.eq_ignore_ascii_case("PredefinedType"))
                });
                let tag = text(attr.and_then(|n| t.get(n)));
                if inv.objects.contains_key(&guid) {
                    let obj = Element {
                        class: class.clone(),
                        ty: tag,
                        name: text(t.get(2)),
                        ..Default::default()
                    };
                    products.insert(step, (guid, id(t.get(5)), id(t.get(6)), obj));
                } else if class.ends_with("TYPE") || class.ends_with("STYLE") {
                    let name = text(t.get(2)); // KOD-04
                    types.insert(step, (format!("{class} {guid} {tag}"), many(t.get(5)), name));
                }
            }
        }
    }
    let mut records = BTreeMap::new();
    let mut total = 0usize;
    let mut incomplete = 0usize;
    let names = products
        .iter()
        .map(|(n, (guid, _, _, _))| (*n, guid.clone()))
        .collect::<BTreeMap<_, _>>();
    for (step, (guid, place, repr, mut obj)) in products {
        obj.pose = place.and_then(|n| context.pose(n, scale, 0));
        if let (Some(pos), Some(representation)) = (obj.pose, repr) {
            obj.block = context.block(representation, pos, scale);
        }
        let lookup = |n: &u32| names.get(n).cloned().unwrap_or_default();
        obj.related = relations
            .get(&step)
            .into_iter()
            .flatten()
            .map(lookup)
            .collect();
        obj.related.sort();
        obj.storeys = storeys
            .get(&step)
            .into_iter()
            .flatten()
            .map(lookup)
            .collect();
        if place.is_some() && obj.pose.is_none() {
            incomplete += 1;
        }
        let mut props = linked.remove(&step).unwrap_or_default();
        if let Some((ty, additional, name)) = assigned.get(&step).and_then(|n| types.get(n)) {
            obj.ty.push_str(&format!(" · {ty}"));
            obj.typname.clone_from(name);
            props.extend(additional);
        }
        for set in props {
            if let Some((name, keys)) = sets.get(&set) {
                for k in keys {
                    if let Some((key, value)) = values.get(k) {
                        total += 1;
                        if total > 250_000 {
                            return Err("Zu viele IFC-Eigenschaften für den Vergleich.".into());
                        }
                        obj.attrs.insert(format!("{name}.{key}"), value.clone());
                    }
                }
            }
        }
        records.insert(guid, obj);
    }
    for (guid, tri) in scene.bodies {
        if let Some(e) = records.get_mut(&guid) {
            e.tri = tri;
            e.measure();
        }
    }
    if incomplete > 0 {
        warnings.push(format!(
            "{incomplete} Platzierungen nicht auflösbar. Bei Körpern wird die Mitte verglichen."
        ))
    }
    if unhandled > 0 {
        warnings.push(format!(
            "{unhandled} Einzelwerte mit eigener Einheit ausgelassen."
        ))
    }
    let fakten = crate::ids::Modell::lesen(&bytes, stop).map(std::sync::Arc::new);
    let raster = raster.raster(&context, scale);
    // IFC-10: Quelle für die Übernahme einzelner Bauteile.
    let fach = crate::ifc_fach::Quelle::lesen(bytes, &inv.schema, scale, &fingerprint).map(std::sync::Arc::new);
    Ok(Model {
        raster,
        fakten,
        fach,
        schema: inv.schema,
        unit: scene.unit.label.into(),
        records,
        warnings,
        fingerprint,
    })
}
