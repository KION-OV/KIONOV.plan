//! Lokaler IFC4-Export in Metern. Das Dokument hält Y nach unten;
//! alle IFC-Platzierungen und Grundrisse spiegeln deshalb genau einmal Y.
use crate::{
    ausgabe::Meta,
    detail::{Book, Spec},
    gebaeude::House,
    ifc_schema::Schema,
    kern::{self, Doc, Item, Kind, Pt},
    platte, raeume,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

mod achsen; // BIM-33
mod giebel; // BIM-13
mod glaswand; // BIM-39
mod ausbau; // BIM-41
mod traufe; // BIM-13
mod gruendach;
mod erschliessung; // BIM-16
mod halle; // BIM-42
mod balkon; // BIM-32
mod aussenleitungen; // LAND-10
mod fussbodenheizung; // HEI-03
mod keller; // BIM-37
mod schornstein; // BIM-37
mod profilkoerper;
mod shed; // BIM-36
mod solar; // BIM-22
mod tonnendach; // BIM-36
mod tragwerk;
mod dacheinbau; // BIM-24
mod einheiten; // BIM-34
mod vorbau; // BIM-38
mod wandform; // BIM-46
mod hausgruppe; // BIM-40
mod garten; // LAND-09
mod fremd; // IFC-10
pub(crate) mod lageplan; // LAND-12
type Id = usize;

fn real(x: f64) -> String {
    let n = format!("{:.10}", if x.abs() < 5e-11 { 0. } else { x });
    n.trim_end_matches('0').to_owned()
}
fn text(s: &str) -> String {
    let mut t = String::from("'");
    for c in s.chars() {
        match c {
            '\'' => t.push_str("''"),
            '\\' => t.push_str("\\\\"),
            ' '..='~' => t.push(c),
            _ if (c as u32) <= 0xffff => write!(t, "\\X2\\{:04X}\\X0\\", c as u32).unwrap(),
            _ => write!(t, "\\X4\\{:08X}\\X0\\", c as u32).unwrap(),
        }
    }
    t.push('\'');
    t
}
fn label(s: &str) -> String {
    text(&s.chars().take(255).collect::<String>())
}
fn refs(ids: &[Id]) -> String {
    ids.iter()
        .map(|n| format!("#{n}"))
        .collect::<Vec<_>>()
        .join(",")
}

// UUID v5 mit URL-Namensraum. SHA-1 dient ausschließlich der normierten
// Namensableitung. Die 128 Bits werden mit dem IFC-Zeichensatz kodiert.
fn uuid5(name: &str) -> u128 {
    let mut bytes = 0x6ba7b8119dad11d180b400c04fd430c8u128
        .to_be_bytes()
        .to_vec();
    bytes.extend_from_slice(name.as_bytes());
    let len = bytes.len() as u64 * 8;
    bytes.push(128);
    while bytes.len() % 64 != 56 {
        bytes.push(0)
    }
    bytes.extend_from_slice(&len.to_be_bytes());
    let mut h = [
        0x67452301u32,
        0xefcdab89,
        0x98badcfe,
        0x10325476,
        0xc3d2e1f0,
    ];
    for block in bytes.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, b) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes(b.try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, x) in w.into_iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a827999),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(x);
            (a, b, c, d, e) = (next, a, b.rotate_left(30), c, d);
        }
        for (i, v) in [a, b, c, d, e].into_iter().enumerate() {
            h[i] = h[i].wrapping_add(v);
        }
    }
    let raw = h[..4].iter().fold(0u128, |a, &v| (a << 32) | v as u128);
    (raw & !(15u128 << 76 | 3u128 << 62)) | (5u128 << 76) | (2u128 << 62)
}
pub fn legacy_namespace(bytes: &[u8]) -> String {
    format!("K-ALT-{:032x}", uuid5(&String::from_utf8_lossy(bytes)))
}
fn compressed(n: u128) -> String {
    const C: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";
    (0..22)
        .rev()
        .map(|i| C[((n >> (i * 6)) & 63) as usize] as char)
        .collect()
}
fn timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut days = secs / 86400;
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut year = 1970;
    while days >= 365 + leap(year) as u64 {
        days -= 365 + leap(year) as u64;
        year += 1;
    }
    let mut month = 1;
    for n in [
        31,
        28 + leap(year) as u64,
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < n {
            break;
        }
        days -= n;
        month += 1;
    }
    format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}",
        days + 1,
        secs / 3600 % 24,
        secs / 60 % 60,
        secs % 60
    )
}

const PLASTER: u32 = 0xebe9e1;
const GLASS: u32 = 0x9dcad3;
const FRAME: u32 = 0x466270;
const OAK: u32 = 0xdbaf7d;
const CONCRETE: u32 = 0xc3cace;
const SPACE: u32 = 0xe0f3f5;

mod netz;
mod raumtypen; // BIM-35
#[derive(Default)]
struct File {
    schema: Schema,
    systems: BTreeMap<String, Vec<Id>>,
    data: String,
    next: Id,
    up: Id,
    body: Id,
    uid: String,
    identity: crate::identitaet::Registry,
    colors: BTreeMap<u32, Id>,
    axis_view: Id,
    model: Id, // BIM-33
    wall_groups: BTreeMap<u32, (String, Id, Vec<Id>)>,
    /// BIM-34: Geschriebene Räume mit ihrem Raumbuchschlüssel.
    raeume: BTreeMap<String, Id>,
    window_groups: BTreeMap<String, (String, Vec<Id>)>,
    materials: BTreeMap<String, Id>,
    guids: HashSet<String>,
    duplicate: bool,
    /// Bauteile nach Schlüssel für die Gruppen der Raumtypen.
    elemente: BTreeMap<String, Id>,
    /// BIM-40: Wände, die zu einem anderen Haus zählen.
    fremd: std::collections::BTreeSet<u32>,
    /// LAND-09 · Grundstück für die Freianlagen.
    grund: Option<Location>,
    /// BIM-37: einmal je Ausgabe gerechnet.
    keller: Option<std::rc::Rc<crate::keller::Stand>>,
    schornstein: Option<std::rc::Rc<crate::schornstein::Stand>>,
    /// IFC-10: Kennungen und externe Angaben übernommener Bauteile.
    fach: fremd::Fach,
    /// Schon geschriebene Sätze der Quelldateien.
    zeilen: HashMap<String, Id>,
    /// Offene Bauteile, die das Zielschema nicht aufnehmen kann.
    fehlt: Vec<String>,
}
fn measure(kind: &str, v: f64) -> String {
    format!("IFC{kind}MEASURE({})", real(v))
}
fn length(v: f64) -> String {
    measure("LENGTH", v)
}
fn area(v: f64) -> String {
    measure("AREA", v)
}
fn volume(v: f64) -> String {
    measure("VOLUME", v)
}
fn identifier(v: &str) -> String {
    format!("IFCIDENTIFIER({})", label(v))
}
impl File {
    fn entity(&mut self, step: String) -> Id {
        self.next += 1;
        writeln!(self.data, "#{}={step};", self.next).unwrap();
        self.next
    }
    fn root(&mut self, kind: &str, key: &str, name: &str, tail: &str) -> Id {
        let (guid, name, tail) = self.fremder_kopf(kind, key, name, tail).unwrap_or_else(|| {
            let guid = global_id(&self.uid, kind, &self.identity.key(key));
            let name = if name.is_empty() { "$".into() } else { label(name) };
            (guid, format!("{name},$"), tail.to_owned())
        });
        if !self.guids.insert(guid.clone()) {
            self.duplicate = true;
        }
        let id = self.entity(format!("IFC{kind}('{guid}',$,{name},{tail})"));
        if raumtypen::merken(kind, key) {
            self.elemente.insert(key.into(), id);
        }
        id
    }
    fn group(&mut self, key: &str, parent: Id, items: &[Id]) {
        if !items.is_empty() {
            self.root(
                "RELAGGREGATES",
                key,
                "",
                &format!("#{parent},({})", refs(items)),
            );
        }
    }
    fn properties(&mut self, obj: Id, key: &str, tag: &str, values: &[(&str, String)]) {
        let mut ids = vec![self.entity(format!(
            "IFCPROPERTYSINGLEVALUE('KIONOV-ID',$,{},$)",
            identifier(tag)
        ))];
        for (name, value) in values {
            ids.push(self.entity(format!(
                "IFCPROPERTYSINGLEVALUE({},$,{value},$)",
                label(name)
            )));
        }
        let set = self.root("PROPERTYSET", key, "KIONOV", &format!("({})", refs(&ids)));
        self.root(
            "RELDEFINESBYPROPERTIES",
            key,
            "",
            &format!("(#{obj}),#{set}"),
        );
    }
    fn axis(&mut self, x: f64, y: f64, z: f64, dir: Option<Pt>) -> Id {
        let a = self.entity(format!(
            "IFCCARTESIANPOINT(({},{},{}))",
            real(x),
            real(y),
            real(z)
        ));
        if let Some(u) = dir {
            let d = self.entity(format!("IFCDIRECTION(({},{},0.))", real(u.x), real(-u.y)));
            self.entity(format!("IFCAXIS2PLACEMENT3D(#{a},#{},#{d})", self.up))
        } else {
            self.entity(format!("IFCAXIS2PLACEMENT3D(#{a},$,$)"))
        }
    }
    fn place(&mut self, parent: Id, x: f64, y: f64, z: f64, dir: Option<Pt>) -> Id {
        let pos = self.axis(x, y, z, dir);
        let from = if parent == 0 {
            "$".into()
        } else {
            format!("#{parent}")
        };
        self.entity(format!("IFCLOCALPLACEMENT({from},#{pos})"))
    }
    fn color(&mut self, item: Id, rgb: u32) {
        let style = if let Some(&v) = self.colors.get(&rgb) {
            v
        } else {
            let ch = |n: u32| real(((rgb >> n) & 255) as f64 / 255.);
            let c = self.entity(format!("IFCCOLOURRGB($,{},{},{})", ch(16), ch(8), ch(0)));
            let alpha = match rgb {
                GLASS => "0.68",
                SPACE => "0.94",
                _ => "0.",
            };
            let shade = self.entity(format!("IFCSURFACESTYLESHADING(#{c},{alpha})"));
            let style = self.entity(format!("IFCSURFACESTYLE($,.BOTH.,(#{shade}))"));
            self.colors.insert(rgb, style);
            style
        };
        self.entity(format!("IFCSTYLEDITEM(#{item},(#{style}),$)"));
    }
    fn body(&mut self, solids: &[Id]) -> Id {
        let rep = self.entity(format!(
            "IFCSHAPEREPRESENTATION(#{},'Body','SweptSolid',({}))",
            self.body,
            refs(solids)
        ));
        self.entity(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
    }
    fn extrude(&mut self, profile: Id, position: Id, h: f64, color: u32) -> Id {
        let solid = self.entity(format!(
            "IFCEXTRUDEDAREASOLID(#{profile},#{position},#{},{})",
            self.up,
            real(h)
        ));
        if color != 0 {
            self.color(solid, color);
        }
        solid
    }
    fn brick(&mut self, origin: [f64; 3], dimensions: [f64; 3], color: u32) -> Id {
        let [x, y, z] = origin;
        let [w, d, h] = dimensions;
        let pos = self.axis(x + w * 0.5, y + d * 0.5, z, None);
        let rect = self.entity(format!(
            "IFCRECTANGLEPROFILEDEF(.AREA.,$,$,{},{})",
            real(w),
            real(d)
        ));
        self.extrude(rect, pos, h, color)
    }
    // Profilpunkte sind hier bereits im rechtshändigen IFC-System.
    fn ring(&mut self, mut points: Vec<Pt>, outer: bool) -> Id {
        let a = points[0];
        let sign = points
            .windows(2)
            .map(|p| {
                let u = p[0] - a;
                let v = p[1] - a;
                u.x * v.y - v.x * u.y
            })
            .sum::<f64>();
        if (sign > 0.) != outer {
            points.reverse();
        }
        let mut ids: Vec<_> = points
            .into_iter()
            .map(|p| self.entity(format!("IFCCARTESIANPOINT(({},{}))", real(p.x), real(p.y))))
            .collect();
        ids.push(ids[0]);
        self.entity(format!("IFCPOLYLINE(({}))", refs(&ids)))
    }
    fn profile(&mut self, outline: &[Pt], loecher: &[(Pt, Pt)]) -> Id {
        let outer = self.ring(outline.iter().map(|p| Pt::new(p.x, -p.y)).collect(), true);
        if loecher.is_empty() {
            return self.entity(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{outer})"));
        }
        let mut inner = Vec::new();
        for (a, b) in loecher {
            inner.push(self.ring(
                vec![
                    Pt::new(a.x, -a.y),
                    Pt::new(a.x, -b.y),
                    Pt::new(b.x, -b.y),
                    Pt::new(b.x, -a.y),
                ],
                false,
            ));
        }
        self.entity(format!(
            "IFCARBITRARYPROFILEDEFWITHVOIDS(.AREA.,$,#{outer},({}))",
            refs(&inner)
        ))
    }
    fn prism(&mut self, profile: Id, h: f64, rgb: u32) -> Id {
        let pos = self.axis(0., 0., 0., None);
        let solid = self.extrude(profile, pos, h, rgb);
        self.body(&[solid])
    }
}

fn tr(m: &Meta, names: [&'static str; 4]) -> &'static str {
    names.get(m.lang).copied().unwrap_or(names[0])
}

#[derive(Clone, Copy)]
struct Location {
    obj: Id,
    place: Id,
}
impl File {
    fn project(&mut self, m: &Meta, geo: Option<&crate::vermessung::System>) -> Location {
        let units = [
            ("LENGTH", "METRE"),
            ("AREA", "SQUARE_METRE"),
            ("VOLUME", "CUBIC_METRE"),
            ("PLANEANGLE", "RADIAN"),
        ]
        .map(|(unit, name)| self.entity(format!("IFCSIUNIT(*,.{unit}UNIT.,$,.{name}.)")));
        let unit = self.entity(format!("IFCUNITASSIGNMENT(({}))", refs(&units)));
        self.up = self.entity("IFCDIRECTION((0.,0.,1.))".into());
        let origin = self.axis(0., 0., 0., None);
        let north = geo
            .and_then(crate::vermessung::System::true_north)
            .map(|[x, y]| {
                format!(
                    "#{}",
                    self.entity(format!("IFCDIRECTION(({},{}))", real(x), real(y)))
                )
            })
            .unwrap_or_else(|| "$".into());
        let model = self.entity(format!(
            "IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-7,#{origin},{north})"
        ));
        // IfcMapConversion setzt eine einheitliche Skalierung voraus. Einen
        // Faktor nur für X und Y kennt erst IfcMapConversionScaled in IFC4.3.
        let scaled = self.schema == Schema::Ifc4x3;
        if let Some(g) = geo.filter(|g| g.exact_ifc() || scaled) {
            // Das lokale Modell ist bereits in Metern und rechtshändig.
            let crs = self.entity(format!(
                "IFCPROJECTEDCRS({},$,$,{},$,$,#{})",
                text(&g.crs),
                text(&g.height),
                units[0]
            ));
            let [e, n, h] = g.placement.map([0.; 3]);
            let [x, y] = g.placement.axes();
            let base = format!(
                "#{model},#{crs},{},{},{},{},{},1.",
                real(e),
                real(n),
                real(h),
                real(x),
                real(y)
            );
            self.entity(if g.exact_ifc() {
                format!("IFCMAPCONVERSION({base})")
            } else {
                let k = real(g.placement.scale);
                format!("IFCMAPCONVERSIONSCALED({base},{k},{k},1.)")
            });
        }
        self.model = model; // BIM-33
        self.body=self.entity(format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#{model},$,.MODEL_VIEW.,$)"));
        self.axis_view=self.entity(format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis','Model',*,*,*,*,#{model},$,.GRAPH_VIEW.,$)"));
        let project = self.root(
            "PROJECT",
            "project",
            &m.project,
            &format!("$,$,$,(#{model}),#{unit}"),
        );
        let mut properties = vec![
            ("ProjectCode", identifier(&m.code)),
            ("Revision", identifier(&m.revision)),
            ("Author", format!("IFCTEXT({})", text(&m.author))),
            ("Date", format!("IFCTEXT({})", text(&m.date))),
        ];
        if let Some(g) = geo {
            let [e, n, h] = g.placement.map([0.; 3]);
            properties.extend([
                ("KIONOV_CRS", format!("IFCTEXT({})", text(&g.crs))),
                (
                    "KIONOV_HeightDatum",
                    format!("IFCTEXT({})", text(&g.height)),
                ),
                ("KIONOV_Easting", format!("IFCLENGTHMEASURE({})", real(e))),
                ("KIONOV_Northing", format!("IFCLENGTHMEASURE({})", real(n))),
                (
                    "KIONOV_OrthogonalHeight",
                    format!("IFCLENGTHMEASURE({})", real(h)),
                ),
                (
                    "KIONOV_RotationDegreesCCW",
                    format!("IFCREAL({})", real(g.placement.angle)),
                ),
                (
                    "KIONOV_HorizontalFactor",
                    format!("IFCREAL({})", real(g.placement.scale)),
                ),
                (
                    "KIONOV_MapTransform",
                    identifier(if g.exact_ifc() {
                        "IfcMapConversion"
                    } else if scaled {
                        "IfcMapConversionScaled"
                    } else {
                        "LOCAL_ONLY_XY_SCALE"
                    }),
                ),
            ]);
        }
        self.properties(project, "project", &m.uid, &properties);
        let site_pos = self.place(0, 0., 0., 0., None);
        let site = self.root(
            "SITE",
            "site",
            tr(m, ["Grundstück", "Lotto", "Site", "Site"]),
            &format!("$,#{site_pos},$,$,.ELEMENT.,$,$,$,$,$"),
        );
        self.group("project", project, &[site]);
        self.grund = Some(Location { obj: site, place: site_pos }); // LAND-09
        Location { obj: site, place: site_pos }
    }

    // Lokales +Y zeigt nach der Spiegelung des Bildschirms nach außen.
    // Die Lagen laufen ab der Außenfläche entlang der negativen Y-Achse.
    fn layered_representation(&mut self, len: f64, solid: Id) -> Id {
        let a = self.entity("IFCCARTESIANPOINT((0.,0.))".into());
        let b = self.entity(format!("IFCCARTESIANPOINT(({},0.))", real(len)));
        let line = self.entity(format!("IFCPOLYLINE((#{a},#{b}))"));
        let axis = self.entity(format!(
            "IFCSHAPEREPRESENTATION(#{},'Axis','Curve2D',(#{line}))",
            self.axis_view
        ));
        let body = self.entity(format!(
            "IFCSHAPEREPRESENTATION(#{},'Body','SweptSolid',(#{solid}))",
            self.body
        ));
        self.entity(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{body},#{axis}))"))
    }
    // BIM-46: Ohne `gerade` hat die Wand einen freien Körper, die Schichten
    // stehen dann ohne Lage zur Achse.
    fn wall_material(&mut self, wall: &Item, id: Id, book: &Book, s: &Spec, key: &str, gerade: bool) {
        let binding = book.types.typed_wall(wall.id);
        let class = binding.filter(|(_, _, local)| !*local);
        let group = class.map(|(n, _, _)| n);
        let layers = if let Some(cached) = group.and_then(|n| self.wall_groups.get_mut(&n)) {
            cached.2.push(id);
            cached.1
        } else {
            let mut rows = vec![];
            // IFC-10: Eine übernommene Wand behält die Schichtnamen der Datei.
            let codes: Vec<&str> = s.layers().iter().filter(|l| l.2 != 0.).map(|l| l.0).collect();
            let fremd = if class.is_none() { self.fremde_schichten(key, &codes) } else { None };
            for (index,(code, name, t)) in s.layers().into_iter().enumerate() {
                if t == 0. { continue; }
                if let Some(l) = fremd.as_ref().and_then(|f| f.1.get(rows.len())?.as_ref()) {
                    rows.push(self.fremde_schicht(l, t as f64 / 1000.));
                    continue;
                }
                let (code, name) = if s.partition() && code == "EXTERIOR_RENDER" {
                    ("INTERIOR_PLASTER", "Innenputz")
                } else { (code, name) };
                let desc = if s.material().envelope() && code == s.material().code() {
                    label("Assembly envelope. Individual material fractions are not specified.")
                } else {
                    "$".into()
                };
                let specific = s.layer_material(index);
                let name = specific.map_or(name,|m|m.name.as_str());
                // Das Kurzzeichen allein unterscheidet keine Materialstände.
                let identity = specific.and_then(|m|serde_json::to_string(m).ok()).unwrap_or_else(||code.to_owned());
                let material = if let Some(&v) = self.materials.get(&identity) {
                    v
                } else {
                    let v = self.entity(format!(
                        "IFCMATERIAL({},{desc},{})",
                        label(name),
                        label(code)
                    ));
                    self.materials.insert(identity, v);
                    v
                };
                rows.push(self.entity(format!(
                    "IFCMATERIALLAYER(#{material},{},$,{},$,{},$)",
                    real(t as f64 / 1000.),
                    label(name),
                    label(code)
                )));
            }
            let title = class.map_or_else(
                || match &fremd {
                    Some((name, _)) if !name.is_empty() => name.clone(),
                    _ => format!("W-{:02} · {}", wall.id, s.core_name()),
                },
                |(_, n, _)| n.to_owned(),
            );
            let set = self.entity(format!(
                "IFCMATERIALLAYERSET(({}),{},$)",
                refs(&rows),
                label(&title)
            ));
            if let Some(n) = group {
                self.wall_groups.insert(n, (title, set, vec![id]));
            }
            set
        };
        let usage = if gerade {
            self.entity(format!(
                "IFCMATERIALLAYERSETUSAGE(#{layers},.AXIS2.,.NEGATIVE.,{},$)",
                real(wall.thick * 0.5)
            ))
        } else {
            layers
        };
        self.root(
            "RELASSOCIATESMATERIAL",
            key,
            "",
            &format!("(#{id}),#{usage}"),
        );
    }
    fn wall_types(&mut self) {
        for (series, (name, instances)) in std::mem::take(&mut self.window_groups) {
            let key = format!("window-series/{series}");
            let t = self.root(
                "WINDOWTYPE",
                &key,
                &name,
                &format!("$,$,$,'F-{series}',$,.WINDOW.,.DOUBLE_PANEL_VERTICAL.,.F.,$"),
            );
            self.root(
                "RELDEFINESBYTYPE",
                &key,
                "",
                &format!("({}),#{t}", refs(&instances)),
            );
        }
        for (n, (name, set, instances)) in std::mem::take(&mut self.wall_groups) {
            let key = format!("wall-type/{n}");
            let t = self.root(
                "WALLTYPE",
                &key,
                &name,
                &format!("$,$,$,'W-T{n:02}',$,.NOTDEFINED."),
            );
            self.root("RELASSOCIATESMATERIAL", &key, "", &format!("(#{t}),#{set}"));
            self.root(
                "RELDEFINESBYTYPE",
                &key,
                "",
                &format!("({}),#{t}", refs(&instances)),
            );
        }
    }

    fn wall(
        &mut self,
        level: Location,
        m: &Meta,
        doc: &Doc,
        wall: &Item,
        openings: &[&Item],
        book: &Book,
        contained: &mut Vec<Id>,
    ) -> Id {
        let len = wall.a.dist(wall.b);
        let u = (wall.b - wall.a) * (1. / len);
        let tag = wall.id.to_string();
        let key = format!("item/{tag}");
        let at = self.place(level.place, wall.a.x, -wall.a.y, 0., Some(u));
        // BIM-46: Eine Wand mit eigener Gestalt bringt ihren Körper mit.
        let form = crate::baukoerper::wandform::schichtung::geformt(book, wall, openings);
        let frei = form.as_ref().and_then(|f| self.wandkoerper(f, wall, u));
        let form = form.filter(|_| frei.is_some());
        let layers = book
            .walls
            .get(&wall.id)
            .filter(|s| (s.total() as f64 / 1000. - wall.thick).abs() < 0.00001);
        let rep = frei.unwrap_or_else(|| {
            let solid = self.brick(
                [0., -wall.thick / 2., 0.],
                [len, wall.thick, wall.height],
                PLASTER,
            );
            if layers.is_some() {
                self.layered_representation(len, solid)
            } else {
                self.body(&[solid])
            }
        });
        let name = format!(
            "{} {:02}",
            tr(m, ["Wand", "Parete", "Wall", "Mur"]),
            wall.id
        );
        let id = self.root(
            "WALL",
            &key,
            &name,
            &format!("$,#{at},#{rep},'{tag}',.NOTDEFINED."),
        );
        contained.push(id);
        let mut net = len * wall.height;
        for o in openings {
            net -= o.a.dist(o.b) * o.height;
            let fill = self.opening(Location { obj: id, place: at }, m, book, wall, u, o, form.as_ref());
            contained.push(fill);
        }
        let mut fields = match &form {
            Some(f) => wandform::angaben(f),
            None => vec![
                ("Length", length(len)),
                ("Height", length(wall.height)),
                ("Thickness", length(wall.thick)),
                ("NetSideArea", area(net.max(0.))),
                ("NetVolume", volume(net.max(0.) * wall.thick)),
            ],
        };
        if let Some(foot) = book.feet.get(&wall.id) {
            use crate::platte::boden::Foot;
            let surface = if *foot == Foot::Estrich { "Screed" } else { "StructuralSlab" };
            fields.push(("WallBaseSurface", identifier(surface)));
            // Eine Entwurfsmarkierung darf keine nachgewiesene Tragfunktion behaupten.
            if *foot == Foot::Tragabsicht {
                fields.push(("BearingDesignIntent", identifier("PlannedUnverified")));
            }
        }
        if let Some((source, name, local)) = book.types.typed_wall(wall.id) {
            fields.extend([
                ("ConstructionType", identifier(&format!("W-T{source:02}"))),
                ("ConstructionName", identifier(name)),
                (
                    "AssemblyOverride",
                    format!("IFCBOOLEAN(.{}.)", if local { "T" } else { "F" }),
                ),
            ]);
        }
        if let Some(s) = layers {
            // BIM-46: Bei veränderlicher Dicke gilt keine gemeinsame Schichtliste.
            if form.as_ref().is_none_or(|f| f.taper().abs() < 1e-9) {
                self.wall_material(wall, id, book, s, &key, form.is_none());
            }
            fields.extend([
                ("CoreMaterial", identifier(s.material().code())),
                (
                    "QuantityBasis",
                    identifier(if s.material().envelope() {
                        "ASSEMBLY_ENVELOPE"
                    } else {
                        "LAYER_VOLUME"
                    }),
                ),
                ("DefaultFrameRecess", length(s.recess as f64 / 1000.)),
                ("DefaultInstallationGap", length(s.gap as f64 / 1000.)),
                ("DefaultOverlap", length(s.overlap as f64 / 1000.)),
            ]);
            fields.extend([
                ("Core", length(s.core as f64 / 1000.)),
                ("Insulation", length(s.insulation as f64 / 1000.)),
                ("InteriorFinish", length(s.inside as f64 / 1000.)),
                ("ExteriorFinish", length(s.outside as f64 / 1000.)),
            ]);
            fields.extend(wandform::schichtmengen(doc, book, wall, openings)); // BIM-48
        }
        self.properties(id, &key, &tag, &fields);
        self.fremde_angaben(&key, id); // IFC-10
        id
    }
    #[allow(clippy::too_many_arguments)]
    fn opening(
        &mut self,
        wall: Location,
        m: &Meta,
        book: &Book,
        w: &Item,
        u: Pt,
        o: &Item,
        form: Option<&crate::baukoerper::wandform::Wall>, // BIM-46
    ) -> Id {
        let width = o.a.dist(o.b);
        let h = o.height;
        let delta = (o.a + o.b) * 0.5 - w.a;
        let center = delta.x * u.x + delta.y * u.y;
        let at = self.place(wall.place, center, 0., o.sill, None);
        let frei = form.and_then(|f| self.aussparung(f, w, u, o, center));
        let shape = frei.unwrap_or_else(|| {
            let void = self.brick(
                [-width / 2., -w.thick / 2. - 0.005, 0.],
                [width, w.thick + 0.01, h],
                0,
            );
            self.body(&[void])
        });
        let id = o.id;
        let key = format!("cut/{id}");
        let name = format!(
            "{} {id:02}",
            tr(m, ["Öffnung", "Apertura", "Opening", "Ouverture"])
        );
        let cut = self.root(
            "OPENINGELEMENT",
            &key,
            &name,
            &format!("$,#{at},#{shape},'O-{id}',.OPENING."),
        );
        self.root(
            "RELVOIDSELEMENT",
            &key,
            "",
            &format!("#{},#{cut}", wall.obj),
        );
        self.properties(
            cut,
            &key,
            &format!("O-{id}"),
            &[("Host", identifier(&w.id.to_string()))],
        );
        self.fremde_angaben(&key, cut); // IFC-10
        let window = o.kind == Kind::Window;
        let mut props = book
            .walls
            .get(&w.id)
            .cloned()
            .unwrap_or_else(|| Spec::for_wall((w.thick * 1000.) as f32));
        if let Some(q) = book.windows.get(&id) {
            props.window_from(q)
        }
        let frame = crate::schichten::rahmen_an(w, book, o);
        let depth = frame.map_or(w.thick.min(0.11), |r| 2. * r.halb);
        let offset = frame.map_or(0., |r| -r.mitte);
        let gap = frame.map_or(0., |r| r.fuge);
        let frame_width = width - 2. * gap;
        // DET-05: Sohlbank und Sturz haben eigene Fugen.
        let (bottom, top) = frame.map_or((0., 0.), |r| (r.unten, r.oben));
        let frame_height = h - bottom - top;
        let pos = self.place(at, 0., offset, bottom, None);
        let einbau = form.map(|f| wandform::Einbau::neu(f, w, u, o, center, [offset, bottom]));
        let e = einbau.as_ref();
        let division = frame.and_then(|p| p.division);
        let f = division.map_or(
            0.065_f64.min(frame_width * 0.2).min(frame_height * 0.19),
            |p| p.rim,
        );
        let a = -frame_width / 2.;
        let inner = frame_width - 2. * f;
        let color = if window { FRAME } else { 0x9d7350 };
        let mut solids = vec![
            self.stein(e, [a, -depth / 2., 0.], [f, depth, frame_height], color),
            self.stein(e, [-a - f, -depth / 2., 0.], [f, depth, frame_height], color),
            self.stein(
                e,
                [a + f, -depth / 2., frame_height - f],
                [inner, depth, f],
                color,
            ),
        ];
        let (kind, word, suffix) = if window {
            solids.push(self.stein(e, [a + f, -depth / 2., 0.], [inner, depth, f], FRAME));
            let glass = (props.glass as f64 / 1000.).min(depth);
            if let Some(q) = division {
                let x = a + f;
                let mid = x + q.left;
                solids.push(self.stein(e, [x, -glass * 0.5, f], [q.left, glass, q.height], GLASS));
                solids.push(self.stein(e, [mid, -depth * 0.5, f], [q.post, depth, q.height], FRAME));
                solids.push(self.stein(
                    e,
                    [mid + q.post, -glass * 0.5, f],
                    [q.right, glass, q.height],
                    GLASS,
                ));
            } else {
                let panes = ((frame_width / 1.30).ceil() as usize).clamp(1, 20);
                let mid = f * 0.86;
                let light = (inner - mid * (panes - 1) as f64) / panes as f64;
                for j in 0..panes {
                    let x = a + f + (light + mid) * j as f64;
                    solids.push(self.stein(
                        e,
                        [x, -glass / 2., f],
                        [light, glass, frame_height - 2. * f],
                        GLASS,
                    ));
                    if j + 1 < panes {
                        solids.push(self.stein(
                            e,
                            [x + light, -depth / 2., f],
                            [mid, depth, frame_height - 2. * f],
                            FRAME,
                        ));
                    }
                }
            }
            (
                "WINDOW",
                tr(m, ["Fenster", "Finestra", "Window", "Fenêtre"]),
                if division.is_some() {
                    ".WINDOW.,.DOUBLE_PANEL_VERTICAL.,$"
                } else {
                    ".WINDOW.,.NOTDEFINED.,$"
                },
            )
        } else {
            let d = 0.048_f64.min(depth);
            let glas = book.oeffnungen.zu(id).is_some_and(crate::tuer::glasblatt); // BIM-39
            solids.push(self.stein(e, [a + f, -d / 2., 0.], [inner, d, h - f], if glas { GLASS } else { OAK }));
            for (p, mass, rgb) in crate::tuer::ansicht::wandteile(book, w, o) {
                solids.push(self.stein(e, [p[0], p[1] - offset, p[2] - bottom], mass, rgb));
            }
            (
                "DOOR",
                tr(m, ["Tür", "Porta", "Door", "Porte"]),
                ".DOOR.,.NOTDEFINED.,$",
            )
        };
        let rep = if e.is_some() { self.tessellation(&solids) } else { self.body(&solids) };
        let key = format!("item/{id}");
        let elem = self.root(
            kind,
            &key,
            &format!("{word} {id:02}"),
            &format!(
                "$,#{pos},#{rep},'{id}',{},{},{suffix}",
                real(h),
                real(width)
            ),
        );
        self.root("RELFILLSELEMENT", &key, "", &format!("#{cut},#{elem}"));
        let mut data = vec![
            ("Host", identifier(&w.id.to_string())),
            ("SillHeight", length(o.sill)),
            ("Width", length(width)),
            ("Height", length(h)),
            ("FrameDepth", length(depth)),
        ];
        if !window {
            let along = (o.b.x - o.a.x) * u.x + (o.b.y - o.a.y) * u.y > 0.;
            data.push((
                "HingeTowardHostStart",
                format!("IFCBOOLEAN(.{}.)", if along { "T" } else { "F" }),
            ));
            data.push((
                "OpensAgainstPlanNormal",
                format!("IFCBOOLEAN(.{}.)", if o.back_swing { "T" } else { "F" }),
            ));
        }
        if let (Some(q), Some((_, release, local))) = (division, book.types.opening_family(o.id)) {
            self.window_groups
                .entry(release.series().into())
                .or_insert_with(|| (release.title(), vec![]))
                .1
                .push(elem);
            data.extend([
                ("WindowSeriesId", identifier(release.series())),
                (
                    "WindowSeriesRevision",
                    format!("IFCINTEGER({})", release.revision()),
                ),
                ("WindowSeriesSha256", identifier(&release.digest)),
                ("WindowPrimaryLeaf", identifier(release.active())),
                (
                    "WindowLeftSharePermille",
                    format!("IFCINTEGER({})", release.share()),
                ),
                ("WindowLocalMask", format!("IFCINTEGER({local})")),
                ("WindowFrameFace", length(q.rim)),
                ("WindowMeetingStile", length(q.post)),
                ("WindowMeetingAxis", length(q.from_frame)),
                ("WindowLeftLight", length(q.left)),
                ("WindowRightLight", length(q.right)),
                ("WindowClearHeight", length(q.height)),
                ("WindowGlassArea", area(q.glass_area())),
            ]);
        }
        if window {
            // DET-05: Weicht der Abstand oben oder unten ab, steht er eigens da.
            let einbau = crate::anschlusskante::einbaulage(book, id, w.id, &props);
            for (name, abstand) in [("FrameOffsetBottom", bottom), ("FrameOffsetTop", top)] {
                if (abstand - gap).abs() > 1e-9 {
                    data.push((name, length(abstand)));
                }
            }
            data.extend([
                ("FrameRecess", length(props.recess as f64 / 1000.)),
                ("InstallationGap", length(einbau.fuge_seitlich)),
                ("ModeledInstallationGap", length(gap)),
                ("FrameOuterWidth", length(frame_width)),
                ("FrameOuterHeight", length(frame_height)),
                ("FrameBottom", length(o.sill + bottom)),
                (
                    "InstallationDetailAvailable",
                    format!("IFCBOOLEAN(.{}.)", if frame.is_some() { "T" } else { "F" }),
                ),
                ("Overlap", length(einbau.anschlag_seitlich)),
                ("GlazingThickness",length(props.glass as f64/1000.)),
                ("SillProjection",length(props.projection as f64/1000.)),
                ("SillSlopeDegrees",format!("IFCREAL({})",real(props.slope as f64))),
                (
                    "ConnectionOverride",
                    format!(
                        "IFCBOOLEAN(.{}.)",
                        if book.windows.contains_key(&id) {
                            "T"
                        } else {
                            "F"
                        }
                    ),
                ),
            ]);
        }
        glaswand::tuerangaben(book, w, o, &mut data); // BIM-39
        self.properties(elem, &key, &id.to_string(), &data);
        self.fremde_angaben(&key, elem); // IFC-10
        elem
    }

    fn deck(
        &mut self,
        m: &Meta,
        book: &Book,
        h: &House,
        i: usize,
        level: Location,
        roof: bool,
        founding: bool,
        raeume: &crate::ausbau::geometrie::Flaeche, // BIM-41: raumbezogene Fußböden
        contained: &mut Vec<Id>,
    ) {
        let f = &h.levels[i];
        let (p, z, role) = if roof {
            (&h.roof, f.clear, "ROOF")
        } else {
            (
                &f.plate,
                -f.plate.depth(),
                if i == 0 || founding {
                    "BASESLAB"
                } else {
                    "FLOOR"
                },
            )
        };
        let loecher = if roof { vec![] } else { h.loecher(i) };
        let gross = platte::flaeche(&p.outline);
        let deducted = if roof {
            crate::dacheinbau::platte::abzug(book) // BIM-24
        } else {
            h.cut_area(i) + erschliessung::offene_flaeche(book, i, &p.outline, &loecher) // BIM-16
        };
        let net = gross - deducted;
        let profile = self.profile(&p.outline, &loecher);
        let key = if roof {
            "roof-slab".to_string()
        } else {
            format!("slab/{i}")
        };
        let (parent, tag, title) = if roof {
            let pos = self.place(level.place, 0., 0., z, None);
            let id = self.root(
                "ROOF",
                "roof",
                tr(m, ["Dach", "Tetto", "Roof", "Toiture"]),
                &format!("$,#{pos},$,'ROOF',.FLAT_ROOF."),
            );
            self.properties(id, "roof", "ROOF", &[]);
            contained.push(id);
            (
                Location {
                    obj: id,
                    place: pos,
                },
                "ROOF-SLAB".to_string(),
                tr(
                    m,
                    [
                        "Dachplatte",
                        "Soletta di copertura",
                        "Roof slab",
                        "Dalle de toiture",
                    ],
                ),
            )
        } else {
            (
                level,
                format!("SLAB-{i}"),
                tr(m, ["Tragplatte", "Solaio", "Slab", "Dalle"]),
            )
        };
        let at = self.place(parent.place, 0., 0., if roof { 0. } else { z }, None);
        let body = self.prism(profile, p.slab, CONCRETE);
        let id = self.root(
            "SLAB",
            &key,
            title,
            &format!("$,#{at},#{body},'{tag}',.{role}."),
        );
        self.properties(
            id,
            &key,
            &tag,
            &[
                ("Thickness", length(p.slab)),
                ("GrossArea", area(gross)),
                ("OpeningArea", area(deducted)),
                ("NetArea", area(net)),
                ("NetVolume", volume(net * p.slab)),
            ],
        );
        if roof {
            self.group("roof", parent.obj, &[id]);
            self.dachplattenloecher(book, m, Location { obj: id, place: at }, p.slab); // BIM-24
            self.zugoeffnungen(book, h.levels.len(), Location { obj: id, place: at }, p.slab, "roof"); // BIM-37
        } else {
            contained.push(id);
            self.deckenoeffnungen(book, i, Location { obj: id, place: at }, p.slab, "slab"); // BIM-16
        }
        if p.finish > 0. {
            let at = self.place(level.place, 0., 0., -p.finish, None);
            let (body, raumweise) = if raeume.is_empty() {
                (Some(self.prism(profile, p.finish, 0xe5d6be)), 0.)
            } else {
                self.restboden(&p.outline, &loecher, raeume, p.finish, 0xe5d6be)
            };
            let Some(body) = body else { return };
            let tag = format!("FLOOR-{i}");
            let key = format!("floor/{i}");
            let id = self.root(
                "COVERING",
                &key,
                tr(
                    m,
                    [
                        "Bodenaufbau",
                        "Pavimento",
                        "Floor build-up",
                        "Complexe de sol",
                    ],
                ),
                &format!("$,#{at},#{body},'{tag}',.FLOORING."),
            );
            self.properties(
                id,
                &key,
                &tag,
                &[
                    ("Thickness", length(p.finish)),
                    ("Finish", length(p.top)),
                    ("Screed", length(p.screed)),
                    ("ImpactInsulation", length(p.finish - p.top - p.screed)),
                    ("NetArea", area(net - raumweise)),
                ],
            );
            contained.push(id);
            if !roof {
                self.deckenoeffnungen(book, i, Location { obj: id, place: at }, p.finish, "floor"); // BIM-16
            }
        }
    }

    fn stair(&mut self, m: &Meta, h: &House, i: usize, level: Location, contained: &mut Vec<Id>) {
        for s in h.laeufe(i) {
            self.treppe(m, h, s, level, contained);
        }
    }

    fn treppe(
        &mut self,
        m: &Meta,
        h: &House,
        s: &crate::treppe::Stair,
        level: Location,
        contained: &mut Vec<Id>,
    ) {
        // BIM-27: Die erste Treppe behält Schlüssel, Name und Kennzeichen.
        let i = s.kennung().schluessel();
        let tag = i.replace('/', "-");
        let zusatz = if s.nr > 0 { format!(" {}", s.nr + 1) } else { String::new() };
        let at = self.place(level.place, s.start.x, -s.start.y, 0., Some(s.axis()));
        let key = format!("stair/{i}");
        let name = format!("{}{zusatz}", tr(m, ["Treppe", "Scala", "Stair", "Escalier"]));
        let stair = self.root(
            "STAIR",
            &key,
            &name,
            &format!("$,#{at},$,'STAIR-{tag}',.STRAIGHT_RUN_STAIR."),
        );
        self.properties(
            stair,
            &key,
            &format!("STAIR-{tag}"),
            &[
                ("Width", length(s.width)),
                ("Rise", length(s.height(h))),
                ("OpeningArea", area(s.area())),
                ("ClearHeight", length(s.air(h))),
            ],
        );
        contained.push(stair);
        let at = self.place(at, 0., 0., 0., None);
        let rise = s.rise(h);
        let run = s.going();
        let timber = 0.04_f64.min(rise * 0.48);
        let width = s.width - 0.09;
        let mut solids = Vec::new();
        for j in 0..s.rises - 1 {
            let x = j as f64 * run;
            let z = j as f64 * rise;
            solids.push(self.brick(
                [x, -width / 2., z + rise - timber],
                [run, width, timber],
                OAK,
            ));
            solids.push(self.brick([x, -width / 2., z], [0.02, width, rise - timber], 0xbd9161));
        }
        solids.push(self.brick(
            [s.len() - 0.02, -width / 2., s.height(h) - rise],
            [0.02, width, rise],
            0xbd9161,
        ));
        // Wangenprofil in der X/Z-Ebene. Lokales +Z zeigt dafür nach -Y.
        let mut side = vec![Pt::new(0., 0.)];
        let toe = 0.10 * run / rise;
        if toe < s.len() - 1e-8 {
            side.push(Pt::new(toe, 0.));
        }
        side.extend([
            Pt::new(s.len(), (s.height(h) - rise - 0.10).max(0.)),
            Pt::new(s.len(), s.height(h)),
            Pt::new(0., rise),
        ]);
        let ring = self.ring(side, true);
        let profile = self.entity(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{ring})"));
        let normal = self.entity("IFCDIRECTION((0.,-1.,0.))".into());
        let x = self.entity("IFCDIRECTION((1.,0.,0.))".into());
        for y in [s.width / 2., -s.width / 2. + 0.045] {
            let pt = self.entity(format!("IFCCARTESIANPOINT((0.,{},0.))", real(y)));
            let ax = self.entity(format!("IFCAXIS2PLACEMENT3D(#{pt},#{normal},#{x})"));
            solids.push(self.extrude(profile, ax, 0.045, FRAME));
        }
        let rep = self.body(&solids);
        let id = self.root(
            "STAIRFLIGHT",
            &format!("flight/{i}"),
            &format!("{}{zusatz}", tr(m, ["Treppenlauf", "Rampa", "Stair flight", "Volée"])),
            &format!(
                "$,#{at},#{rep},'FLIGHT-{tag}',{},{},{},{},.STRAIGHT.",
                s.rises,
                s.rises - 1,
                real(rise),
                real(run)
            ),
        );
        self.properties(
            id,
            &format!("flight/{i}"),
            &format!("FLIGHT-{tag}"),
            &[("Width", length(s.width)), ("Length", length(s.len()))],
        );
        self.group(&key, stair, &[id]);
    }

    fn rooms(
        &mut self,
        d: &Doc,
        m: &Meta,
        book: &Book,
        i: usize,
        level: Location,
        clear: f64,
        walls: &HashMap<u32, Id>,
    ) {
        let mut rooms = Vec::new();
        let h = book.house.as_ref();
        let oeffnungen = h.map_or(vec![], |h| h.loecher(i));
        let geometry = raeume::im_projekt(d, book, i);
        let stamps = crate::raumdaten::stamps(book, i, &geometry);
        for (n, (stamp, r)) in stamps.into_iter().zip(&geometry).enumerate() {
            if !r.innen || r.punkte.len() < 3 || clear <= 0. {
                continue;
            }
            let key = stamp.key;
            let info = stamp.info;
            let tag = if stamp.custom {
                info.number.clone()
            } else {
                format!("R-{i}-{:02}", n + 1)
            };
            let name = if stamp.custom {
                info.number.clone()
            } else {
                format!("{} {:02}", tr(m, ["Raum", "Vano", "Room", "Pièce"]), n + 1)
            };
            let title = if info.name.is_empty() {
                "$".to_owned()
            } else {
                label(&info.name)
            };
            let mut loecher = oeffnungen.clone();
            loecher.retain(|&(a, b)| platte::loch_ok(&r.punkte, a, b).is_ok());
            let net = r.flaeche;
            let prof = self.profile(&r.punkte, &loecher);
            // BIM-48: Neben einer geneigten Wand ist der Raum kein Prisma.
            let schraeg = r.schraege_umrisse(clear).filter(|_| loecher.is_empty());
            let rep = match schraeg {
                Some(u) => self.triangulated(&wandform::raumkoerper(&u), SPACE),
                None => self.prism(prof, clear, SPACE),
            };
            let at = self.place(level.place, 0., 0., 0., None);
            let id = self.root(
                "SPACE",
                &key,
                &name,
                &format!("$,#{at},#{rep},{title},.ELEMENT.,.NOTDEFINED.,$"),
            );
            rooms.push(id);
            self.raeume.insert(key.clone(), id); // BIM-34
            let mut props = vec![
                ("NetFloorArea", area(net)),
                ("Height", length(clear)),
            ];
            props.extend(r.inhalt(net, 0., clear).map(|v| ("Volume", volume(v)))); // BIM-48
            if stamp.custom {
                props.push(("RoomNumber", identifier(&info.number)));
                for (field, value) in [
                    ("RoomName", &info.name),
                    ("Usage", &info.usage),
                    ("FloorFinish", &info.finish),
                ] {
                    if !value.is_empty() {
                        props.push((field, format!("IFCTEXT({})", text(value))));
                    }
                }
                if info.target > 0. {
                    props.push(("TargetArea", area(info.target)));
                }
                props.push(("HeightOffset", length(info.offset)));
                props.push((
                    "ReferenceElevation",
                    length(h.map_or(0., |h| h.z(i)) + info.offset),
                ));
            }
            self.properties(id, &key, &tag, &props);
            for w in &r.waende {
                if let Some(wall) = walls.get(w) {
                    self.root(
                        "RELSPACEBOUNDARY",
                        &format!("{key}/wall/{}", self.identity.part("item", w)),
                        "",
                        &format!("#{id},#{wall},$,.PHYSICAL.,.NOTDEFINED."),
                    );
                }
            }
        }
        self.group(&format!("rooms/{i}"), level.obj, &rooms);
    }
    fn marker(&mut self, m: &Meta, level: Location, it: &Item, clear: f64) -> Id {
        let (kind, title, size, color) = if it.kind == Kind::Light {
            (
                "LIGHTFIXTURE",
                tr(
                    m,
                    [
                        "Leuchte",
                        "Apparecchio di illuminazione",
                        "Light fixture",
                        "Luminaire",
                    ],
                ),
                0.20,
                0xffe6a4,
            )
        } else {
            (
                "AIRTERMINAL",
                tr(m, ["Luftauslass", "Diffusore", "Air terminal", "Diffuseur"]),
                0.30,
                0x82bdc8,
            )
        };
        let z = (clear - 0.08).max(0.06);
        let pos = self.place(level.place, it.a.x, -it.a.y, z, None);
        let solid = self.brick(
            [-size * 0.5, -size * 0.5, -0.015],
            [size, size, 0.03],
            color,
        );
        let rep = self.body(&[solid]);
        let key = format!("item/{}", it.id);
        let name = format!("{title} {:02}", it.id);
        let id = self.root(
            kind,
            &key,
            &name,
            &format!("$,#{pos},#{rep},'{}',.NOTDEFINED.", it.id),
        );
        self.properties(
            id,
            &key,
            &it.id.to_string(),
            &[("Symbolic", "IFCBOOLEAN(.T.)".into())],
        );
        id
    }
    /// IFC4.3 ergänzt die Punktliste um das freigestellte Attribut TagList.
    fn point_list(&mut self, points: &str) -> Id {
        let tags = match self.schema {
            Schema::Ifc4 => "",
            Schema::Ifc4x3 => ",$",
        };
        self.entity(format!("IFCCARTESIANPOINTLIST3D(({points}){tags})"))
    }
    fn triangulated(&mut self, triangles: &[crate::baukoerper::Face], rgb: u32) -> Id {
        let surface = self.faceset(triangles, rgb);
        self.tessellation(&[surface])
    }
    fn faceset(&mut self, triangles: &[crate::baukoerper::Face], rgb: u32) -> Id {
        let mut points = Vec::new();
        let mut index = HashMap::new();
        let mut faces = Vec::new();
        for tri in triangles {
            let [a, b, c] = tri.points.map(|(p, z)| {
                let point = format!("({},{},{})", real(p.x), real(-p.y), real(z));
                *index.entry(point.clone()).or_insert_with(|| {
                    points.push(point);
                    points.len()
                })
            });
            // Durch das Spiegeln der Y-Achse wechselt der Umlaufsinn.
            if a != b && b != c && a != c {
                faces.push(format!("({a},{c},{b})"));
            }
        }
        let vertices = self.point_list(&points.join(","));
        let surface = self.entity(format!(
            "IFCTRIANGULATEDFACESET(#{vertices},$,$,({}),$)",
            faces.join(",")
        ));
        if rgb != 0 {
            self.color(surface, rgb);
        }
        surface
    }
    fn tessellation(&mut self, surfaces: &[Id]) -> Id {
        let rep = self.entity(format!(
            "IFCSHAPEREPRESENTATION(#{},'Body','Tessellation',({}))",
            self.body,
            refs(surfaces)
        ));
        self.entity(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
    }
    fn free_body(
        &mut self,
        v: &crate::baukoerper::Body,
        // BIM-24: Dachkörper ohne die Öffnungen, die eigene Objekte sind.
        form: &crate::baukoerper::Body,
        dachform: &'static str,
        is_base: bool,
        level: Location,
        z: f64,
        contained: &mut Vec<Id>,
    ) {
        use crate::baukoerper::Kind as Form;
        let key = format!("free/{}", v.id);
        let mut properties = vec![
            ("GrossArea", area(v.gross())),
            ("NetArea", area(v.net())),
            ("Thickness", length(v.depth)),
            ("Volume", volume(v.net() * v.depth)),
            ("VoidCount", format!("IFCINTEGER({})", v.cuts.len())),
        ];
        let (kind, role, at, rep) = if v.kind == Form::Roof {
            let rep = self.triangulated(&form.mesh(0.), 0x7898a2);
            properties.push(("PitchDegrees", format!("IFCREAL({})", real(v.pitch))));
            properties.push(("RidgeHeight", length(v.summit())));
            (
                "ROOF",
                dachform,
                self.place(level.place, 0., 0., z, None),
                rep,
            )
        } else {
            let ring = |this: &mut Self, pts: &[Pt], outer| {
                this.ring(pts.iter().map(|p| Pt::new(p.x, -p.y)).collect(), outer)
            };
            let outer = ring(self, &v.ring, true);
            let holes = v
                .cuts
                .iter()
                .map(|c| ring(self, &c.ring(), false))
                .collect::<Vec<_>>();
            let profile = if holes.is_empty() {
                self.entity(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{outer})"))
            } else {
                self.entity(format!(
                    "IFCARBITRARYPROFILEDEFWITHVOIDS(.AREA.,$,#{outer},({}))",
                    refs(&holes)
                ))
            };
            if v.kind == Form::Basement {
                if let Ok(inside) = v.inner() {
                    let inner = ring(self, &inside, false);
                    let walls = self.entity(format!(
                        "IFCARBITRARYPROFILEDEFWITHVOIDS(.AREA.,$,#{outer},(#{inner}))"
                    ));
                    let shape = self.prism(walls, v.clear, CONCRETE);
                    let pos = self.place(level.place, 0., 0., z, None);
                    let wall_key = format!("{key}/walls");
                    let w = self.root(
                        "WALL",
                        &wall_key,
                        &v.label,
                        &format!("$,#{pos},#{shape},$,.NOTDEFINED."),
                    );
                    self.properties(
                        w,
                        &wall_key,
                        &format!("{}-W", v.id),
                        &[
                            ("Volume", volume(v.wall_volume())),
                            ("Height", length(v.clear)),
                        ],
                    );
                    contained.push(w);
                }
            }
            let rep = self.prism(profile, v.depth, CONCRETE);
            (
                "SLAB",
                if is_base || v.kind == Form::Basement {
                    "BASESLAB"
                } else {
                    "FLOOR"
                },
                self.place(level.place, 0., 0., z - v.depth, None),
                rep,
            )
        };
        let obj = self.root(
            kind,
            &key,
            &v.label,
            // BIM-36: Ein eigener Typ braucht seinen Namen im ObjectType.
            &format!("{},#{at},#{rep},{},.{role}.", if role == "USERDEFINED" { label("Sheddach") } else { "$".into() }, label(&v.id)),
        );
        self.properties(obj, &key, &v.id, &properties);
        contained.push(obj);
    }
    fn storey(
        &mut self,
        (doc, d): (&Doc, &Doc),
        book: &Book,
        m: &Meta,
        building: Location,
        i: usize,
        network: &[crate::netze::fachmodell::Product],
        profiles: &[profilkoerper::Product],
    ) -> Id {
        let house = book.house.as_ref();
        let z = house.map_or(0., |h| h.z(i));
        let clear = house.map_or_else(
            || {
                d.items
                    .iter()
                    .filter(|t| t.kind == Kind::Wall)
                    .map(|t| t.height)
                    .fold(0., f64::max)
            },
            |h| h.levels[i].clear,
        );
        let place = self.place(building.place, 0., 0., z, None);
        let key = format!("storey/{i}");
        let obj = self.root(
            "BUILDINGSTOREY",
            &key,
            &book.level_label(i, m.lang, false),
            &format!("$,#{place},$,$,.ELEMENT.,{}", real(z)),
        );
        self.properties(
            obj,
            &key,
            &format!("LEVEL-{i}"),
            &[("Elevation", length(z)), ("ClearHeight", length(clear))],
        );
        let level = Location { obj, place };
        let mut walls = HashMap::new();
        let mut openings: HashMap<u32, Vec<&Item>> = HashMap::new();
        for item in d.items.iter().filter(|o| o.kind.is_opening()) {
            openings.entry(item.host).or_default().push(item);
        }
        let mut contained = Vec::new();
        for item in &d.items {
            match item.kind {
                Kind::Wall if self.fremd.contains(&item.id) => {} // BIM-40
                Kind::Wall => {
                    let cuts = openings
                        .get(&item.id)
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    // BIM-39: Glastrennwände mit Pfosten, Riegeln und Glasfeldern.
                    let id = match self.glastrennwand(level, m, d, item, cuts, book, &mut contained) {
                        Some(id) => id,
                        None => self.wall(level, m, d, item, cuts, book, &mut contained),
                    };
                    walls.insert(item.id, id);
                }
                Kind::Light | Kind::Air if !network.iter().any(|v| v.anchor == Some(item.id)) => {
                    contained.push(self.marker(m, level, item, clear))
                }
                _ => {}
            }
        }
        if let Some(h) = house {
            self.deck(
                m,
                book,
                h,
                i,
                level,
                false,
                book.volumes
                    .footings
                    .is_base(&crate::baukoerper::gruendung::Base::floor(book, i)),
                &ausbau::raumboeden(d, book, i),
                &mut contained,
            );
            if i + 1 == h.levels.len() {
                self.deck(m, book, h, i, level, true, false, &vec![], &mut contained);
            }
            self.stair(m, h, i, level, &mut contained);
        }
        self.profile_bodies(level, i, profiles, &mut contained);
        self.tragwerk(level, book, i, &mut contained);
        self.erschliessung(level, book, i, &mut contained); // BIM-16
        self.vorbauten(doc, book, level, i, &mut contained); // BIM-38
        self.hallenbau(level, book, i, &mut contained); // BIM-42
        self.balkone(level, d, book, i, &mut contained); // BIM-32
        // LAND-10: Der Außenbereich gehört einmal zum untersten Geschoss.
        if i == 0 {
            self.aussenleitungen(level, d, book, z, &mut contained);
        }
        if let Some(s) = self.keller.clone() {
            self.keller(&s, m, level, i, z, &mut contained); // BIM-37
        }
        if let Some(s) = self.schornstein.clone() {
            self.schornstein(&s, m, level, i, z, &mut contained); // BIM-37
        }
        self.heizkreise(doc, book, level, i, z, &mut contained);
        self.solaranlage(m, level, book, i, &mut contained); // BIM-22
        for f in book.volumes.furniture.iter().filter(|f| f.ix(book) == Some(i)) {
            let position = self.place(level.place, 0., 0., 0., None);
            let shape = self.triangulated(&f.mesh(0.), f.rgb());
            let key = format!("furniture/{}", f.id);
            let obj = self.root("FURNISHINGELEMENT", &key, f.name(),
                &format!("$,#{position},#{shape},{}", label(&f.id)));
            self.properties(obj, &key, &f.id, &[
                ("Width", length(f.size[0])), ("Depth", length(f.size[1])),
                ("Height", length(f.size[2])), ("ReferenceOffset", length(f.offset)),
                ("Finish", identifier(f.material())),
                ("PlacementMode", identifier(if f.automatic { "Automatic" } else { "Manual" })),
            ]);
            contained.push(obj);
        }
        for f in &book.volumes.footings.items {
            let Ok(reference) = f.base.resolve(book) else {
                continue;
            };
            if reference.level != i {
                continue;
            }
            let elevation = reference.z - f.drop;
            let position = self.place(level.place, 0., 0., elevation - z, None);
            let shape = self.triangulated(&f.mesh(0.), CONCRETE);
            let key = format!("footing/{}", f.id);
            let role = match f.form {
                crate::baukoerper::gruendung::Form::Pad => "PAD_FOOTING",
                crate::baukoerper::gruendung::Form::Strip => "STRIP_FOOTING",
            };
            let obj = self.root(
                "FOOTING",
                &key,
                &f.label,
                &format!("$,#{position},#{shape},{},.{role}.", label(&f.id)),
            );
            let mut props = vec![
                ("ReferenceLevel", identifier(&reference.title)),
                ("TopElevation", length(elevation)),
                ("BottomElevation", length(elevation - f.lowest())),
                ("ReferenceOffset", length(f.drop)),
                ("Width", length(f.width)),
                ("Length", length(f.length())),
                ("StepCount", format!("IFCINTEGER({})", f.steps.len())),
                ("BearingArea", area(f.length() * f.width)),
                ("NetVolume", volume(f.volume())),
            ];
            if let Some(t) = &f.tie {
                props.push(("WallReference", identifier(&t.token)));
                props.push(("WallNumber", identifier(&t.number.to_string())));
            }
            self.properties(obj, &key, &f.id, &props);
            contained.push(obj);
        }
        self.shedglas(book, m, i, level, &mut contained); // BIM-36
        for v in &book.volumes.bodies {
            if v.kind != crate::baukoerper::Kind::Basement && v.ix(book).unwrap_or(0) == i {
                // BIM-36: Ein Tonnendach ist ein Bauteil, nicht eines je Streifen.
                if let Some(dach) = crate::baukoerper::dach::tonne::ganzes(book, v) {
                    if let Some(d) = dach {
                        self.tonnendach(book, m, d, v, level, &mut contained);
                    }
                    continue;
                }
                self.free_body(
                    v,
                    &dacheinbau::huelle(book, v), // BIM-24
                    dachform(book, v),
                    book.volumes
                        .footings
                        .is_base(&crate::baukoerper::gruendung::Base::body(&v.id)),
                    level,
                    v.z(book) - z,
                    &mut contained,
                );
                if let Some(&dach) = contained.last().filter(|_| v.kind == crate::baukoerper::Kind::Roof) {
                    self.dacheinbauten(book, m, v, dach, level, &mut contained); // BIM-24
                }
                if let Ok(Some(mut g)) = v.gable(book) {
                    for f in &mut g.faces {
                        for (_, h) in &mut f.points {
                            *h -= z;
                        }
                    }
                    let shape = self.triangulated(&g.faces, 0xfaf9f2);
                    let pos = self.place(level.place, 0., 0., 0., None);
                    let key = format!("free/{}/gable", v.id);
                    let id = self.root(
                        "WALL",
                        &key,
                        "Giebel und Dachrand",
                        &format!("$,#{pos},#{shape},$,.NOTDEFINED."),
                    );
                    self.properties(
                        id,
                        &key,
                        &format!("{}-G", v.id),
                        &[
                            ("Volume", volume(g.volume)),
                            ("OutsideArea", area(g.facade)),
                            ("Thickness", length(g.thickness)),
                            ("RoofBody", identifier(&v.id)),
                        ],
                    );
                    contained.push(id);
                }
            }
        }
        // BIM-13: Außenwände zwischen Wandkrone und Dachunterseite.
        for k in crate::schichten::dachkoepfe(d, book) {
            let faces = crate::baukoerper::dach::wand::dreiecke(k.ganz(), 0., [0; 3]);
            let shape = self.triangulated(&faces, 0xfaf9f2);
            let pos = self.place(level.place, 0., 0., 0., None);
            let key = format!("roof/{}/wall/{}", k.dach, k.wand);
            let id = self.root(
                "WALL",
                &key,
                &format!("Wand {} bis Dach", k.wand),
                &format!("$,#{pos},#{shape},$,.NOTDEFINED."),
            );
            self.properties(
                id,
                &key,
                &format!("W-{:02}-D", k.wand),
                &[
                    ("Volume", volume(k.volumen())),
                    ("Thickness", length(k.dicke)),
                    ("TopElevation", length(k.hoechste())),
                    ("WallNumber", identifier(&k.wand.to_string())),
                    ("Roof", identifier(&k.dach)),
                ],
            );
            contained.push(id);
            self.giebelfenster(Location { obj: id, place: pos }, m, &k, &mut contained);
        }
        self.gruendach(level, book, i, &mut contained); // BIM-23
        self.innenausbau(level, d, book, i, z, &mut contained); // BIM-41
        self.traufhoelzer(level, book, i, &mut contained); // BIM-13
        for t in &book.volumes.turns {
            let lower = t
                .base
                .as_ref()
                .and_then(|id| book.volumes.bodies.iter().find(|p| &p.id == id))
                .and_then(|p| p.ix(book))
                .unwrap_or(0);
            if lower != i {
                continue;
            }
            let Ok(run) = t.layout(&book.volumes, book) else {
                continue;
            };
            let key = format!("turn/{}", t.id);
            let kind = match t.form {
                crate::baukoerper::Form::L => "QUARTER_TURN_STAIR",
                crate::baukoerper::Form::U => "HALF_TURN_STAIR",
            };
            let at = self.place(level.place, 0., 0., run.low - z, None);
            let shape = self.triangulated(&run.mesh(false, -run.low), 0xe0b476);
            let object = self.root(
                "STAIR",
                &key,
                t.form.label(),
                &format!("$,#{at},#{shape},{},.{kind}.", label(&t.id)),
            );
            self.properties(
                object,
                &key,
                &t.id,
                &[
                    ("Risers", format!("IFCINTEGER({})", t.count)),
                    ("Width", length(t.width)),
                    ("RiserHeight", length(run.height)),
                    ("TreadLength", length(t.going)),
                    ("LandingDepth", length(t.landing)),
                    ("OpeningArea", area(run.cut.area())),
                    ("HostPlate", identifier(&t.host)),
                    ("MinimumClearanceTarget", length(t.head)),
                ],
            );
            contained.push(object);
            if t.guard.enabled {
                let rail_key = format!("rail/{}", t.guard.id);
                let shape = self.triangulated(&run.mesh(true, -run.low), 0x365364);
                let rail = self.root(
                    "RAILING",
                    &rail_key,
                    "Geländer",
                    &format!("$,#{at},#{shape},{},.BALUSTRADE.", label(&t.guard.id)),
                );
                self.properties(
                    rail,
                    &rail_key,
                    &t.guard.id,
                    &[
                        ("Height", length(t.guard.height)),
                        ("Stair", identifier(&t.id)),
                        ("LengthIncludingPosts", length(run.rail_length())),
                    ],
                );
                contained.push(rail);
            }
        }
        for v in network.iter().filter(|v| v.ix == i) {
            contained.push(self.net_product(level, v));
        }
        self.offene_bauteile(level, z, i, &mut contained); // IFC-10
        self.rooms(d, m, book, i, level, clear, &walls);
        if !contained.is_empty() {
            self.root(
                "RELCONTAINEDINSPATIALSTRUCTURE",
                &key,
                "",
                &format!("({}),#{obj}", refs(&contained)),
            );
        }
        obj
    }
}

/// BIM-13: Dachform nach IfcRoofTypeEnum. Jede Dachfläche nennt die Form des
/// ganzen Dachs. Das kombinierte Dach zählt nach seinem Hauptdach als Walm.
fn dachform(book: &Book, v: &crate::baukoerper::Body) -> &'static str {
    use crate::baukoerper::dach::{daecher, Form};
    let dach = daecher(book).iter().find(|d| d.flaechen.contains(&v.id));
    let giebel = dach.is_some_and(|d| d.formmasse().giebel == Some(true));
    match dach.map(|d| d.form) {
        Some(Form::Flach) => "FLAT_ROOF",
        Some(Form::Pult) => "SHED_ROOF",
        Some(Form::Sattel) => "GABLE_ROOF",
        Some(Form::Walm | Form::Kombiniert) => "HIP_ROOF",
        // BIM-36. `SHED_ROOF` ist im Schema das Pultdach. Für das Sheddach gibt
        // es keinen eigenen Wert, sein Name steht im ObjectType.
        Some(Form::Zelt) => "PAVILION_ROOF",
        Some(Form::Krueppelwalm) => "HIPPED_GABLE_ROOF",
        Some(Form::Mansard) if giebel => "GAMBREL_ROOF",
        Some(Form::Mansard) => "MANSARD_ROOF",
        Some(Form::Tonne) => "BARREL_ROOF",
        Some(Form::Shed) => "USERDEFINED",
        // Einzelner Dachkörper ohne Dachmodell.
        None if v.pitch.abs() < 1e-9 => "FLAT_ROOF",
        None if v.ridge <= 1e-9 || v.ridge >= 1. - 1e-9 => "SHED_ROOF",
        None => "GABLE_ROOF",
    }
}
pub fn global_id(uid: &str, kind: &str, key: &str) -> String {
    compressed(uuid5(&format!(
        "urn:kionov:{}:{uid}/{kind}/{key}",
        uid.len()
    )))
}
pub fn write(doc: &Doc, book: &Book, meta: &Meta) -> Result<String, String> {
    write_schema(doc, book, meta, Schema::Ifc4)
}
/// IFC-09: derselbe Modellstand in IFC4 oder IFC4.3. Die GlobalIds hängen
/// nicht vom Schema ab.
pub fn write_schema(
    doc: &Doc,
    book: &Book,
    meta: &Meta,
    schema: Schema,
) -> Result<String, String> {
    // BIM-40: Alle Häuser des Projekts in einer Datei.
    if !book.hausgruppe.is_empty() {
        return hausgruppe::schreiben(doc, book, meta, schema, None);
    }
    gepruft(doc, book, meta)?;
    let mut file = File {
        schema,
        uid: meta.uid.clone(),
        identity: book.identity.clone(),
        ..Default::default()
    };
    if let Some(g) = &book.coordinates {
        g.validate()?
    }
    let site = file.project(meta, book.coordinates.as_ref());
    let building = file.building(tr(meta, ["Gebäude", "Edificio", "Building", "Bâtiment"]), site, None);
    file.group("site", site.obj, &[building.obj]);
    inhalt(&mut file, doc, book, meta, building)?;
    ausgeben(file, meta)
}
/// BIM-40: ein einzelnes Haus der Gruppe an seiner Stelle im Projekt.
pub(crate) fn write_house(
    doc: &Doc,
    book: &Book,
    meta: &Meta,
    schema: Schema,
    haus: &str,
) -> Result<String, String> {
    hausgruppe::schreiben(doc, book, meta, schema, Some(haus))
}
/// Prüft alles, was der Export eines Hauses voraussetzt.
fn gepruft(doc: &Doc, book: &Book, meta: &Meta) -> Result<(), String> {
    meta.validate()?;
    book.types.validate(doc, book.house.as_ref())?;
    book.types.validate_assemblies(&book.walls)?;
    book.types.validate_families(doc, book)?;
    book.volumes.validate()?;
    book.volumes.validate_levels(book)?;
    book.volumes.footings.verify(doc, book)?;
    for spec in book.walls.values().chain(book.windows.values()) {
        spec.range()?;
    }
    if let Some(h) = &book.house {
        h.check(doc)?;
        // Ein innen liegender Durchbruch ist als Profil mit Loch abbildbar.
        // Ein angeschnittener Raum benötigt dagegen eine neue Außenkontur.
        for stair in &h.stairs {
            let ix = stair.lower + 1;
            let (lo, hi) = stair.hole();
            for room in raeume::im_modell(h.doc(doc, ix), book) {
                if room.innen
                    && crate::mengen::room_cut(&room.punkte, (lo, hi)) > 1.0e-7_f64
                    && platte::loch_ok(&room.punkte, lo, hi).is_err()
                {
                    return Err(format!("Die Treppenöffnung berührt eine Raumkante im {}. Der IFC-Export kann diesen Raum noch nicht korrekt ausschneiden.",h.name(ix)));
                }
            }
        }
    } else {
        kern::validate(doc)?;
        if book.volumes.is_empty()
            && book.solids.is_empty()
            && book.fachbauteile.is_empty() // IFC-10
            && !doc
                .items
                .iter()
                .any(|i| matches!(i.kind, Kind::Wall | Kind::Light | Kind::Air))
        {
            return Err("Für den IFC-Export fehlt ein Bauteil.".into());
        }
    }
    Ok(())
}
/// Geschosse und Bauteile eines Hauses.
fn inhalt(file: &mut File, doc: &Doc, book: &Book, meta: &Meta, building: Location) -> Result<(), String> {
    file.fremd = crate::hausgruppe::fremde_waende(doc, book); // BIM-40
    file.fach = fremd::Fach::aus(doc, book); // IFC-10
    // BIM-37: je Haus einmal gerechnet.
    let keller = (!book.keller.is_empty()).then(|| crate::keller::auswerten(doc, book)).transpose()?;
    let schornstein = (!book.schornsteine.is_empty()).then(|| crate::schornstein::auswerten(doc, book)).transpose()?;
    file.keller = keller.map(std::rc::Rc::new);
    file.schornstein = schornstein.map(std::rc::Rc::new);
    let mut storeys = Vec::new();
    for v in book
        .volumes
        .bodies
        .iter()
        .filter(|v| v.kind == crate::baukoerper::Kind::Basement)
    {
        let key = format!("basement/{}", v.id);
        let place = file.place(building.place, 0., 0., v.z, None);
        let obj = file.root(
            "BUILDINGSTOREY",
            &key,
            &v.label,
            &format!("$,#{place},$,$,.ELEMENT.,{}", real(v.z)),
        );
        let mut contained = Vec::new();
        file.free_body(v, v, "NOTDEFINED", true, Location { obj, place }, 0., &mut contained);
        file.root(
            "RELCONTAINEDINSPATIALSTRUCTURE",
            &key,
            "",
            &format!("({}),#{obj}", refs(&contained)),
        );
        storeys.push(obj);
    }
    let network = book.network.products(doc, book)?;
    let profiles = profilkoerper::products(book)?;
    for i in 0..book.house.as_ref().map_or(1, |h| h.levels.len()) {
        let d = book.house.as_ref().map_or(doc, |h| h.doc(doc, i));
        storeys.push(file.storey((doc, d), book, meta, building, i, &network, &profiles));
    }
    file.achsraster(book, building); // BIM-33
    file.wall_types();
    file.net_systems();
    file.fremde_gruppen(); // IFC-10
    file.raumtypen(book);
    file.nutzungseinheiten(doc, book); // BIM-34
    file.garten(book); // LAND-09
    file.group("building", building.obj, &storeys);
    Ok(())
}
fn ausgeben(file: File, meta: &Meta) -> Result<String, String> {
    let schema = file.schema;
    if file.duplicate {
        return Err("Eine IFC-Kennung wäre doppelt. Modellbezüge prüfen.".into());
    }
    if let Some(titel) = file.fehlt.first() {
        return Err(format!("Der Originalkörper von {titel} passt nicht zu {}.", schema.titel())); // IFC-10
    }
    let mut out = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('KIONOV CAD NG {}'),'2;1');\n",
        schema.kennung()
    );
    writeln!(
        out,
        "FILE_NAME({},'{}',({}),('KIONOV'),'KIONOV CAD NG','KIONOV CAD NG','');",
        text(&format!("{}.ifc", meta.stem())),
        timestamp(),
        text(&meta.author)
    )
    .unwrap();
    writeln!(out, "FILE_SCHEMA(('{}'));\nENDSEC;\nDATA;", schema.kennung()).unwrap();
    out.push_str(&file.data);
    out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> (Doc, Book, Meta) {
        let d = crate::beispiel::haus();
        let mut h = House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        h.stairs.push(crate::treppe::Stair::sample());
        let mut book = Book::default();
        book.house = Some(h);
        let mut meta = Meta::default();
        meta.uid = "test-haus".into();
        meta.project = "École d'été, Süd".into();
        (d, book, meta)
    }

    fn ids(data: &str) -> Vec<String> {
        data.lines()
            .filter_map(|line| {
                let (_, rest) = line.split_once("=IFC")?;
                let (_, after) = rest.split_once("('")?;
                let id = after.split_once('\'')?.0;
                (id.len() == 22 && id.as_bytes()[0].is_ascii_digit()).then(|| id.to_string())
            })
            .collect()
    }
    #[test]
    fn step_escapes_und_komprimierte_uuid() {
        assert_eq!(
            text("Été d'Alba\\A\n🚲"),
            r"'\X2\00C9\X0\t\X2\00E9\X0\ d''Alba\\A\X2\000A\X0\\X4\0001F6B2\X0\'"
        );
        assert_eq!(real(-0.), "0.");
        assert_eq!(real(12.345), "12.345");
        assert_eq!(uuid5("urn:kionov:test"), 0xa0e8ea991906588f95c8f0d65acd7d39);
        assert_eq!(
            compressed(uuid5("urn:kionov:test")),
            "2WwEgP6GPOZvN8yDPQpNqv"
        );
    }
    #[test]
    fn geschosswechsel_und_revision_aendern_keine_ids() {
        let (mut doc, mut book, mut meta) = sample();
        let first = write(&doc, &book, &meta).unwrap();
        let before = ids(&first);
        assert!(before.len() > 100 && before.iter().all(|i| i.as_bytes()[0] <= b'3'));
        assert_eq!(before.iter().collect::<HashSet<_>>().len(), before.len());
        book.house.as_mut().unwrap().switch(&mut doc, 1);
        let other = write(&doc, &book, &meta).unwrap();
        assert_eq!(
            first.split_once("\nDATA;").unwrap().1,
            other.split_once("\nDATA;").unwrap().1
        );
        meta.lang = 3;
        meta.revision = "B".into();
        meta.code = "B-12".into();
        assert_eq!(before, ids(&write(&doc, &book, &meta).unwrap()));
        meta.uid = "zweites-haus".into();
        assert_ne!(before, ids(&write(&doc, &book, &meta).unwrap()));
    }
    #[test]
    fn modell_und_oeffnungen_werden_zugeordnet() {
        let (doc, book, meta) = sample();
        let out = write(&doc, &book, &meta).unwrap();
        assert!(out.is_ascii() && out.starts_with("ISO-10303-21;"));
        assert!(out.contains("FILE_SCHEMA(('IFC4'));"));
        assert!(out.contains("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)"));
        assert!(out.contains("IFCCARTESIANPOINT((0.,-8.,0.))"));
        assert!(out.contains("IFCCARTESIANPOINT((0.,0.,3.33))"));
        assert!(out.contains("IFCPROPERTYSINGLEVALUE('KIONOV-ID',$,IFCIDENTIFIER('19'),$)"));
        assert!(out.contains(",18,17,0.185,0.24,.STRAIGHT.)"));
        assert!(out.contains("IFCAREAMEASURE(3.4944)"));
        let count = |kind: &str| out.matches(&format!("=IFC{kind}(")).count();
        for (kind, num) in [
            ("PROJECT", 1),
            ("SITE", 1),
            ("BUILDING", 1),
            ("BUILDINGSTOREY", 2),
            ("WALL", 24),
            ("OPENINGELEMENT", 24),
            ("RELVOIDSELEMENT", 24),
            ("RELFILLSELEMENT", 24),
            ("WINDOW", 14),
            ("DOOR", 10),
            ("SLAB", 3),
            ("COVERING", 2),
            ("ROOF", 1),
            ("STAIR", 1),
            ("STAIRFLIGHT", 1),
        ] {
            assert_eq!(count(kind), num, "{kind}");
        }
        assert!(count("ARBITRARYPROFILEDEFWITHVOIDS") >= 1);
        assert!(count("SPACE") > 0 && count("RELSPACEBOUNDARY") >= count("SPACE"));
        for (index, line) in out.lines().filter(|l| l.starts_with('#')).enumerate() {
            let (id, body) = line.split_once('=').unwrap();
            assert_eq!(id, format!("#{}", index + 1));
            assert!(line.ends_with(");"));
            // Der Schreiber erzeugt Hilfsobjekte vor ihren Nutzern.
            for part in body.split('#').skip(1) {
                let n = part.bytes().take_while(u8::is_ascii_digit).count();
                let reference = part[..n].parse::<usize>().unwrap();
                assert!((1..=index).contains(&reference), "{line}");
            }
        }
    }
    #[test]
    fn einzelgeschoss_ohne_erfundene_platten_und_ungueltiger_bezug() {
        let (mut doc, _, meta) = sample();
        let book = Book::default();
        let out = write(&doc, &book, &meta).unwrap();
        assert_eq!(out.matches("=IFCBUILDINGSTOREY(").count(), 1);
        assert!(!out.contains("=IFCSLAB("));
        doc.items
            .iter_mut()
            .find(|i| i.kind == Kind::Window)
            .unwrap()
            .host = 99999;
        assert!(write(&doc, &book, &meta).is_err());
    }
}
