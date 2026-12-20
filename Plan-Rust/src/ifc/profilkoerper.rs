//! IFC4 · Nettohülle je Profilkörper. Das Werkzeug bleibt eine Quelle und
//! erscheint nicht zusätzlich als eingebautes Material.
use super::*;
use crate::profilbau::Purpose;
use geometriekern::koerper::Position;
pub(super) struct Product {
    kind: Purpose,
    token: String,
    title: String,
    sketch: String,
    level: usize,
    points: Vec<Position>,
    faces: Vec<[u32; 3]>,
    quantities: Vec<(&'static str, String)>,
}
impl Product {
    fn new(b: &Book, id: &str) -> Result<Self, String> {
        let v = b.solids.0.get(id).ok_or("Der Profilkörper fehlt.")?;
        let source = b
            .sketches
            .0
            .get(&v.sketch)
            .ok_or("Der Querschnitt fehlt.")?;
        let level = source
            .level(b)
            .ok_or("Ein Profilkörper hat keinen Geschossbezug.")?;
        Ok(Self {
            kind: v.purpose,
            token: id.to_owned(),
            title: v.name.clone(),
            sketch: v.sketch.clone(),
            level,
            points: vec![],
            faces: vec![],
            quantities: vec![],
        })
    }
}
pub(super) fn products(b: &Book) -> Result<Vec<Product>, String> {
    let mut list = vec![];
    if b.solids.is_empty() && b.cuts.is_empty() {
        return Ok(list);
    }
    b.sketches.validate(b)?;
    b.solids.validate(b)?;
    b.cuts.validate(b)?;
    for (id, v) in &b.solids.0 {
        if b.cuts.contains(id) {
            continue;
        }
        let mut x = Product::new(b, id)?;
        let (_, _, g) = v.plan(b)?;
        let q = g.quantities;
        let s = g.skin(0.002, 120_000).map_err(crate::profilbau::explain)?;
        if !s.closed() {
            return Err(format!(
                "{} · Die Hülle des Profilkörpers ist offen.",
                v.name
            ));
        }
        let mesh = s.signed_volume();
        x.points = s.points;
        x.faces = s.faces.into_iter().map(|t| t.nodes).collect();
        x.quantities.extend([
            ("GrossVolume", volume(q.gross)),
            ("NetVolume", volume(q.volume)),
            ("MeshVolume", volume(mesh)),
            ("MaxChordDeviation", length(0.002)),
            ("Construction", identifier("PROFILE")),
        ]);
        list.push(x);
    }
    for (id, link) in &b.cuts.0 {
        let mode = match link.operation {
            geometriekern::verschneiden::Operation::Difference => "DIFFERENCE",
            geometriekern::verschneiden::Operation::Union => "UNION",
            geometriekern::verschneiden::Operation::Intersection => "INTERSECTION",
        };
        let set = link.calculate(b)?;
        for q in set.targets {
            let mut x = Product::new(b, &q.id)?;
            let z = b.house.as_ref().map_or(0., |h| h.z(x.level));
            if q.result.empty() || !q.result.closed() {
                return Err("Leere oder offene Nettoform im Austausch.".into());
            }
            x.points = q
                .result
                .points
                .into_iter()
                .map(|[a, b, h]| [a, b, h - z])
                .collect();
            x.faces = q.result.faces.into_iter().map(|t| t.nodes).collect();
            x.quantities.extend([
                ("Construction", identifier(mode)),
                ("CombinationID", identifier(id)),
                ("ToolID", identifier(&link.tool)),
                ("BeforeVolume", volume(q.original)),
                ("OverlapVolume", volume(q.overlap)),
                ("ToolVolume", volume(set.tool_volume)),
                ("NetVolume", volume(q.material)),
                ("SurfaceArea", area(q.result.area)),
                ("OffsetX", length(link.offset[0])),
                ("OffsetY", length(-link.offset[1])),
                ("OffsetZ", length(link.offset[2])),
            ]);
            list.push(x)
        }
    }
    list.sort_by(|x, y| x.token.cmp(&y.token));
    Ok(list)
}
impl File {
    pub(super) fn profile_bodies(
        &mut self,
        level: Location,
        i: usize,
        items: &[Product],
        contained: &mut Vec<Id>,
    ) {
        for v in items.iter().filter(|v| v.level == i) {
            let mut points = String::new();
            for (ix, [x, y, z]) in v.points.iter().copied().enumerate() {
                if ix > 0 {
                    points.push(',')
                }
                write!(points, "({},{},{})", real(x), real(-y), real(z)).unwrap()
            }
            let mut faces = String::new();
            for (ix, [a, b, c]) in v.faces.iter().copied().enumerate() {
                if ix > 0 {
                    faces.push(',')
                }
                write!(faces, "({},{},{})", a + 1, c + 1, b + 1).unwrap()
            }
            let vertices = self.entity(format!("IFCCARTESIANPOINTLIST3D(({points}))"));
            let body = self.entity(format!(
                "IFCTRIANGULATEDFACESET(#{vertices},$,.T.,({faces}),$)"
            ));
            self.color(body, 0x71b5bc);
            let shape = self.entity(format!(
                "IFCSHAPEREPRESENTATION(#{},'Body','Tessellation',(#{body}))",
                self.body
            ));
            let rep = self.entity(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{shape}))"));
            let key = format!("profile-body/{}", v.token);
            let at = self.place(level.place, 0., 0., 0., None);
            let (category, tag) = match v.kind {
                Purpose::Custom => ("BUILDINGELEMENTPROXY", "NOTDEFINED"),
                Purpose::Floor => ("SLAB", "FLOOR"),
            };
            let obj = self.root(
                category,
                &key,
                &v.title,
                &format!("$,#{at},#{rep},{},.{tag}.", label(&v.token)),
            );
            let mut dims = v.quantities.clone();
            dims.push(("ProfileID", identifier(&v.sketch)));
            self.properties(obj, &key, &v.token, &dims);
            contained.push(obj)
        }
    }
}
