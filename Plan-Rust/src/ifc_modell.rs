//! Lokale IFC-Referenz. Die Dreiecke stammen aus der STEP-Datei, nicht aus
//! dem aktuellen Grundriss. Vorausgesetzt ist die Inventur in ifc_check.
use crate::{
    app::{bold, txt, Plan, EDGE, INK, RED, SUB, TEAL, WHITE},
    ifc_check::{
        lesebericht::{Lesebericht, ZEILEN},
        referenz::{Facts, Unit},
    },
    kern::{self, Item, Kind, Op, Pt},
};
use eframe::egui::*;
use ifc_lite_core::{
    declared_schema_bounded, entity_info_for_schema, is_subtype_of_for_schema, parse_entity,
    EntityDecoder, EntityScanner, Token,
};
use ifc_lite_geometry::{GeometryRouter, Mesh};
use rustc_hash::FxHashMap;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    thread,
    time::Duration,
};

type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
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
fn unit(a: V) -> V {
    let l = dot(a, a).sqrt().max(1e-14);
    a.map(|x| x / l)
}

#[derive(Clone, Copy)]
struct Bounds {
    lo: V,
    hi: V,
}
impl Default for Bounds {
    fn default() -> Self {
        Self {
            lo: [f64::INFINITY; 3],
            hi: [f64::NEG_INFINITY; 3],
        }
    }
}
impl Bounds {
    fn add(&mut self, v: V) {
        for (i, x) in v.into_iter().enumerate() {
            self.lo[i] = self.lo[i].min(x);
            self.hi[i] = self.hi[i].max(x)
        }
    }
    fn center(&self) -> V {
        std::array::from_fn(|i| 0.5 * (self.lo[i] + self.hi[i]))
    }
    fn size(&self) -> V {
        sub(self.hi, self.lo)
    }
}
struct Info {
    step: u32,
    class: String,
    guid: String,
    name: String,
}
struct Body {
    info: Info,
    tri: Vec<[V; 3]>,
    bounds: Bounds,
    openings: usize,
}
impl Body {
    fn is_wall(&self) -> bool {
        matches!(
            self.info.class.as_str(),
            "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCWALLELEMENTEDCASE"
        )
    }
    fn visible(&self, filter: usize) -> bool {
        let k = self.info.class.as_str();
        match filter {
            1 => !matches!(
                k,
                "IFCSPACE" | "IFCROOF" | "IFCSLAB" | "IFCSLABSTANDARDCASE" | "IFCCOVERING"
            ),
            2 => self.is_wall(),
            3 => k == "IFCSPACE",
            _ => k != "IFCSPACE",
        }
    }
    fn read(info: Info, m: Mesh, openings: usize) -> Option<Self> {
        if m.indices.len() % 3 != 0 || m.indices.len() > 3 * MAX_TRI {
            return None;
        }
        let mut tri = Vec::with_capacity(m.indices.len() / 3);
        let mut bounds = Bounds::default();
        for face in m.indices.chunks_exact(3) {
            let mut t = [[0.; 3]; 3];
            for (p, &id) in t.iter_mut().zip(face) {
                let i = id as usize;
                if i >= m.positions.len() / 3 {
                    return None;
                }
                *p = std::array::from_fn(|k| m.origin[k] + m.positions[3 * i + k] as f64);
                if !p.iter().all(|v| v.abs() < 1e9) {
                    return None;
                }
            }
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            if dot(n, n) < 1e-22 {
                continue;
            }
            for p in t {
                bounds.add(p)
            }
            tri.push(t);
        }
        (!tri.is_empty()).then_some(Self {
            info,
            tri,
            bounds,
            openings,
        })
    }
    // Nur vollständige Quader mit sechs Seiten und acht Ecken übernehmen.
    // Die Achse ergibt sich aus der längeren Grundkante, auch bei Drehung.
    fn wall(&self) -> Option<Item> {
        if !self.is_wall() || self.openings != 0 || self.tri.len() != 12 {
            return None;
        }
        const EPS: f64 = 0.00005;
        let mut corners = Vec::<V>::new();
        for &p in self.tri.iter().flatten() {
            if !corners
                .iter()
                .any(|&v| dot(sub(p, v), sub(p, v)) < EPS * EPS)
            {
                corners.push(p);
            }
        }
        if corners.len() != 8 {
            return None;
        }
        let base = self.bounds.lo[2];
        let height = self.bounds.size()[2];
        let bottom: Vec<_> = corners
            .iter()
            .copied()
            .filter(|v| v[2] - base < EPS)
            .collect();
        if bottom.len() != 4 || height < 0.1 {
            return None;
        }
        let p = bottom[0];
        let mut edges = [sub(bottom[1], p), sub(bottom[2], p), sub(bottom[3], p)];
        edges.sort_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b)));
        let mut u = edges[1];
        u[2] = 0.;
        let u = unit(u);
        let v = [-u[1], u[0], 0.];
        let origin = self.bounds.center();
        let coord = |p: V| {
            let d = sub(p, origin);
            [dot(d, u), dot(d, v), d[2]]
        };
        let mut local = Bounds::default();
        for p in corners {
            local.add(coord(p))
        }
        let size = local.size();
        let [length, thick, _] = size;
        if thick < 0.01 || thick > 2. || length < 1.1 * thick {
            return None;
        }
        let mut seen = 0u16;
        let mut faces = [0u8; 6];
        let mut volumes = 0.;
        let mut triangles = std::collections::BTreeSet::new();
        for tri in &self.tri {
            let points = tri.map(coord);
            let mut ids = [0u8; 3];
            for (j, p) in points.iter().enumerate() {
                for k in 0..3 {
                    if (p[k].abs() - size[k] * 0.5).abs() > EPS {
                        return None;
                    }
                    if p[k] > 0. {
                        ids[j] |= 1 << k;
                    }
                }
                seen |= 1 << ids[j];
            }
            ids.sort();
            if ids[0] == ids[1] || ids[1] == ids[2] || !triangles.insert(ids) {
                return None;
            }
            let mask = (ids[0] ^ ids[1]) | (ids[0] ^ ids[2]);
            let axis = match mask {
                6 => 0,
                5 => 1,
                3 => 2,
                _ => return None,
            };
            faces[2 * axis + ((ids[0] >> axis) & 1) as usize] += 1;
            volumes += dot(points[0], cross(points[1], points[2])) / 6.;
        }
        if seen != 255
            || faces != [2; 6]
            || (volumes.abs() - length * thick * height).abs() > length * thick * height * 0.0001
        {
            return None;
        }
        // Keine offenen Netze oder doppelt belegten Dreieckskanten.
        let mut links = [[0u8; 8]; 8];
        for [a, b, c] in triangles {
            for (i, j) in [(a, b), (b, c), (a, c)] {
                links[i as usize][j as usize] += 1;
            }
        }
        if links.iter().flatten().any(|&n| n != 0 && n != 2) {
            return None;
        }
        let end = |k: f64| Pt::new(origin[0] + u[0] * k, -(origin[1] + u[1] * k));
        Some(Item {
            kind: Kind::Wall,
            a: end(-length * 0.5),
            b: end(length * 0.5),
            thick,
            height,
            ..Default::default()
        })
    }
}
const MAX_TRI: usize = 350_000;
struct Scene {
    bodies: Vec<Body>,
    triangles: usize,
    skipped: usize,
    misses: Vec<String>,
    unit: Unit,
    suspect: Option<String>,
    bericht: Option<Lesebericht>,
}
impl Scene {
    fn skip(&mut self, step: u32, class: &str, reason: &str) {
        self.skipped += 1;
        if let Some(b) = &mut self.bericht {
            b.nicht_darstellbar(step, class, reason);
        }
        if self.misses.len() < 8 {
            self.misses.push(format!("#{step} {class} · {reason}"));
        }
    }

    fn partial(&self) -> Option<String> {
        let first = self.misses.first()?;
        Some(format!(
            "Teilmodell · {} ausgelassen. {first}",
            self.skipped
        ))
    }

    // Unplausible Dimensionen niemals stillschweigend skalieren. Die Anzeige
    // bleibt prüfbar, die Wandübernahme wird bis zur Korrektur gesperrt.
    fn check_dimensions(&mut self, body: &Body) {
        if self.suspect.is_some() {
            return;
        }
        let [w, d, h] = body.bounds.size();
        let span = w.max(d).max(h);
        let abnormal = if body.is_wall() {
            !(0.025..=200.).contains(&h)
        } else if matches!(
            body.info.class.as_str(),
            "IFCWINDOW" | "IFCDOOR" | "IFCSPACE"
        ) {
            !(0.015..=200.).contains(&h)
        } else if body.info.class == "IFCSLAB" {
            !(0.001..=50.).contains(&h)
        } else {
            false
        };
        if abnormal || !(0.002..=2000.).contains(&span) {
            self.suspect=Some(format!("Maßstab prüfen · #{} misst {:.4} × {:.4} × {:.4} m. Stimmen m und mm? Wandübernahme gesperrt.",body.info.step,w,d,h));
        }
    }
}
fn string(t: Option<&Token>) -> String {
    if let Some(Token::String(raw)) = t {
        ifc_lite_core::decode_ifc_string(&String::from_utf8_lossy(raw).replace("''", "'"))
            .chars()
            .filter(|c| !c.is_control())
            .take(96)
            .collect()
    } else {
        String::new()
    }
}
fn decode(bytes: Vec<u8>, stop: &AtomicBool) -> Result<Scene, String> {
    if bytes.len() > 64 * 1024 * 1024 {
        return Err("Die Referenz ist größer als 64 MiB.".into());
    }
    let data = bytes.as_slice();
    let text =
        std::str::from_utf8(data).map_err(|_| "3D benötigt IFC-STEP in ASCII oder UTF-8.")?;
    let schema = declared_schema_bounded(data).ok_or("Kein IFC-STEP-Dateikopf.")?;
    let mut holes = FxHashMap::<u32, Vec<u32>>::default();
    let mut candidates = Vec::new();
    let mut facts = Facts::default();
    let mut scanner = EntityScanner::new(data);
    while let Some((id, raw, a, b)) = scanner.next_entity() {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        let Some(info) = entity_info_for_schema(&schema, &raw.to_ascii_uppercase()) else {
            continue;
        };
        let class = info.name;
        let relation = class.eq_ignore_ascii_case("IFCRELVOIDSELEMENT");
        let metadata = Facts::metadata(class);
        if !relation && !metadata && !is_subtype_of_for_schema(&schema, class, "IfcProduct") {
            continue;
        }
        let (_, _, t) =
            parse_entity(&data[a..b]).map_err(|_| format!("STEP-Eintrag #{id} ist unlesbar."))?;
        facts.record(&schema, id, class, &t);
        if metadata || is_subtype_of_for_schema(&schema, class, "IfcFeatureElementSubtraction") {
            continue;
        }
        if relation {
            if let (Some(Token::EntityRef(host)), Some(Token::EntityRef(hole))) =
                (t.get(4), t.get(5))
            {
                holes.entry(*host).or_default().push(*hole);
            } else {
                return Err(format!("Öffnungsbezug #{id} ist unvollständig."));
            }
        } else if matches!(t.get(6), Some(Token::EntityRef(_))) {
            if candidates.len() >= 15_000 {
                return Err("3D unterstützt maximal 15.000 Produkte mit Darstellung. Die Liste bleibt verfügbar.".into());
            }
            candidates.push(Info {
                step: id,
                class: class.to_ascii_uppercase(),
                guid: string(t.first()),
                name: string(t.get(2)),
            });
        }
    }
    let unit = facts.unit()?;
    let mut decoder = EntityDecoder::new(text);
    let router = GeometryRouter::with_units(text, &mut decoder);
    if router.length_unit_refused() || (router.unit_scale() - unit.metres).abs() > 1e-10 {
        return Err(format!("Maßstab unklar. Die Geometrieauswertung stimmt nicht mit der Projektangabe {} überein.",unit.label));
    }
    let mut scene = Scene {
        bodies: Vec::new(),
        triangles: 0,
        skipped: 0,
        misses: Vec::new(),
        unit,
        suspect: None,
        bericht: Some(Lesebericht::lesen(data)),
    };
    for (id, class) in facts.missing() {
        scene.skip(id, class, "Geometrie fehlt");
    }
    drop(facts);
    for info in candidates {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        let count = holes.get(&info.step).map_or(0, Vec::len);
        let step = info.step;
        let class = info.class.clone();
        let body = (|| {
            let entity = decoder.decode_by_id(info.step).ok()?;
            let mesh = if count == 0 {
                router.process_element(&entity, &mut decoder)
            } else {
                router.process_element_with_voids(&entity, &mut decoder, &holes)
            }
            .ok()?;
            Body::read(info, mesh, count)
        })();
        if let Some(body) = body {
            scene.triangles += body.tri.len();
            if scene.triangles > MAX_TRI {
                return Err(
                    "Mehr als 350.000 Dreiecke. Für diese Datei bitte die Liste verwenden.".into(),
                );
            }
            scene.check_dimensions(&body);
            scene.bodies.push(body);
        } else {
            scene.skip(step, &class, "kein lesbares Dreiecksnetz");
        }
    }
    if scene.bodies.is_empty() {
        return Err(format!(
            "Keine darstellbaren 3D-Körper. {}",
            scene.partial().unwrap_or_else(|| {
                "Die Datei enthält keine unterstützten Produkte mit 3D-Darstellung.".into()
            })
        ));
    }
    Ok(scene)
}

#[derive(Clone, Copy, PartialEq)]
struct Camera {
    yaw: f64,
    pitch: f64,
    zoom: f64,
    pan: Vec2,
    filter: usize,
    selected: Option<usize>,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: -0.62,
            pitch: 0.51,
            zoom: 1.,
            pan: Vec2::ZERO,
            filter: 0,
            selected: None,
        }
    }
}
const EMPTY: u32 = u32::MAX;
struct Pixels {
    ids: Vec<u32>,
    image: ColorImage,
    bounds: Bounds,
    visible: usize,
}
struct Cache {
    cam: Camera,
    tex: TextureHandle,
    ids: Vec<u32>,
    bounds: Bounds,
    visible: usize,
}
fn paint(scene: &Scene, cam: Camera, width: usize, height: usize) -> Pixels {
    paint_tinted(scene, cam, width, height, &[])
}
fn paint_tinted(
    scene: &Scene,
    cam: Camera,
    width: usize,
    height: usize,
    colors: &[[f64; 3]],
) -> Pixels {
    let (a, b) = cam.yaw.sin_cos();
    let (s, c) = cam.pitch.sin_cos();
    let right = [b, a, 0.];
    let down = [a * s, -b * s, -c];
    let eye = [a * c, -b * c, s];
    let mut bounds = Bounds::default();
    let mut visible = 0;
    for body in &scene.bodies {
        if body.visible(cam.filter) {
            bounds.add(body.bounds.lo);
            bounds.add(body.bounds.hi);
            visible += 1;
        }
    }
    if visible == 0 {
        bounds.add([0.; 3])
    }
    let center = bounds.center();
    let size = bounds.size();
    let span = |v: V| dot(v.map(f64::abs), size).max(0.001);
    let w = width as f64;
    let h = height as f64;
    let scale = (w / span(right)).min(h / span(down)) * 0.84 * cam.zoom;
    let project = |p: V| {
        let d = sub(p, center);
        [
            (0.5 + cam.pan.x as f64) * w + dot(d, right) * scale,
            (0.50 + cam.pan.y as f64) * h + dot(d, down) * scale,
            dot(d, eye) * scale,
        ]
    };
    let light = unit([-0.58, -0.47, 1.]);
    let n = width * height;
    let mut ids = vec![EMPTY; n];
    let mut z = vec![f32::NEG_INFINITY; n];
    let mut rgb = vec![0u8; 3 * n];
    for (i, body) in scene.bodies.iter().enumerate() {
        if !body.visible(cam.filter) {
            continue;
        }
        let selected = cam.selected == Some(i);
        let base = if selected {
            [8., 169., 181.]
        } else if let Some(color) = colors.get(i) {
            *color
        } else {
            match body.info.class.as_str() {
                "IFCWINDOW" | "IFCWINDOWSTANDARDCASE" | "IFCCURTAINWALL" => [115., 180., 204.],
                "IFCDOOR" | "IFCDOORSTANDARDCASE" | "IFCSTAIR" | "IFCSTAIRFLIGHT" => {
                    [224., 174., 118.]
                }
                "IFCSLAB" | "IFCSLABSTANDARDCASE" | "IFCROOF" | "IFCBEAM" => [192., 205., 216.],
                "IFCCOVERING" => [226., 216., 197.],
                "IFCSPACE" => [136., 207., 204.],
                "IFCLIGHTFIXTURE" | "IFCAIRTERMINAL" => [215., 142., 49.],
                _ if body.is_wall() => [252., 249., 237.],
                _ => [177., 195., 202.],
            }
        };
        for &face in &body.tri {
            let [p, q, r] = face.map(project);
            let x0 = p[0].min(q[0]).min(r[0]).max(0.) as usize;
            let x1 = p[0].max(q[0]).max(r[0]).ceil().min(w) as usize;
            let y0 = p[1].min(q[1]).min(r[1]).max(0.) as usize;
            let y1 = p[1].max(q[1]).max(r[1]).ceil().min(h) as usize;
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            let u = sub(q, p);
            let v = sub(r, p);
            let det = u[0] * v[1] - u[1] * v[0];
            if det.abs() < 1e-8 {
                continue;
            }
            let mut norm = unit(cross(sub(face[1], face[0]), sub(face[2], face[0])));
            if dot(norm, eye) < 0. {
                norm = norm.map(|v| -v)
            }
            let k = (0.79 + 0.20 * dot(norm, light) + 0.055 * norm[2]).clamp(0.56, 1.0);
            let col = base.map(|v| (v * k) as u8);
            let du = v[1] / det;
            let dv = -u[1] / det;
            for y in y0..y1 {
                let dy = y as f64 + 0.5 - p[1];
                let dx = x0 as f64 + 0.5 - p[0];
                let mut a = dx * du - dy * v[0] / det;
                let mut b = dx * dv + dy * u[0] / det;
                let mut j = y * width + x0;
                for _ in x0..x1 {
                    if a >= -1e-8 && b >= -1e-8 && a + b <= 1.00000001 {
                        let d = (p[2] + a * u[2] + b * v[2]) as f32;
                        if d > z[j] {
                            z[j] = d;
                            ids[j] = i as u32;
                            rgb[3 * j..3 * j + 3].copy_from_slice(&col);
                        }
                    }
                    j += 1;
                    a += du;
                    b += dv;
                }
            }
        }
    }
    // Konturen aus Tiefensprüngen und Produktgrenzen. Keine sichtbaren
    // Dreiecksdiagonalen und keine durchscheinenden rückseitigen Kanten.
    for y in 0..height {
        let shade = (y as f64 / h * 10.) as u8;
        let bg = [246 - shade, 249 - shade, 252 - shade];
        for x in 0..width {
            let j = y * width + x;
            if ids[j] == EMPTY {
                rgb[j * 3..j * 3 + 3].copy_from_slice(&bg);
            } else if x > 0 && x + 1 < width && y > 0 && y + 1 < height {
                let mut shade = 1.;
                for k in [j - 1, j + 1, j - width, j + width] {
                    if ids[k] != ids[j] || z[j] - z[k] > 7. {
                        shade = 0.61;
                        break;
                    }
                    if z[k] - z[j] > 7. {
                        shade = 0.82
                    }
                }
                if shade < 1. {
                    for value in &mut rgb[j * 3..j * 3 + 3] {
                        *value = (*value as f32 * shade) as u8
                    }
                }
            }
        }
    }
    Pixels {
        ids,
        image: ColorImage::from_rgb([width, height], &rgb),
        bounds,
        visible,
    }
}

/// IFC-08 · Abschnitte des Leseberichts, eingeklappt unter der Werkzeugleiste.
fn lesebericht(ui: &mut Ui, b: &Lesebericht) {
    CollapsingHeader::new(bold(format!("Lesebericht {}", b.schema), 12.))
        .id_salt("ifc-lesebericht")
        .default_open(false)
        .show(ui, |ui| {
            for (title, lines) in b.abschnitte() {
                berichtsabschnitt(ui, title, lines);
            }
        });
    // IFC-09 · Georeferenz, Typbezüge, GlobalIds und Abdeckung je Schema.
    CollapsingHeader::new(bold(format!("Austausch und Abdeckung {}", b.schema), 12.))
        .id_salt("ifc-austausch")
        .default_open(false)
        .show(ui, |ui| {
            for (title, lines) in b.austausch.abschnitte() {
                berichtsabschnitt(ui, title, lines);
            }
        });
}
fn berichtsabschnitt(ui: &mut Ui, title: &str, lines: &[String]) {
    let color = if title == "Nicht unterstützt" && !lines.is_empty() {
        RED
    } else {
        INK
    };
    ui.label(bold(format!("{title} · {}", lines.len()), 12.).color(color));
    for line in lines.iter().take(ZEILEN) {
        ui.label(txt(line).color(SUB));
    }
    if lines.len() > ZEILEN {
        ui.label(txt(format!("… {} weitere", lines.len() - ZEILEN)).color(SUB));
    }
}
/// Die Inventur prüft das STEP-Dokument vor dem Zugriff auf die Geometrie.
pub(crate) struct ReferenceMesh {
    pub unit: Unit,
    pub bodies: Vec<(String, Vec<[V; 3]>)>,
    pub warnings: Vec<String>,
}
pub(crate) fn reference_mesh(bytes: Vec<u8>, stop: &AtomicBool) -> Result<ReferenceMesh, String> {
    let scene = decode(bytes, stop)?;
    let mut warnings = Vec::new();
    if let Some(msg) = scene.partial() {
        warnings.push(msg)
    }
    if let Some(msg) = scene.suspect {
        warnings.push(msg)
    }
    Ok(ReferenceMesh {
        unit: scene.unit,
        warnings,
        bodies: scene
            .bodies
            .into_iter()
            .map(|b| (b.info.guid, b.tri))
            .collect(),
    })
}
/// IFC-13: ein Bauteil mit Kennung, Klasse, Name und Netz in Metern.
pub(crate) struct Netz {
    pub step: u32,
    pub klasse: String,
    pub kennung: String,
    pub name: String,
    pub tri: Vec<[V; 3]>,
}
/// Alle Netze einer IFC-Datei und Hinweise zu ausgelassenen Bauteilen.
pub(crate) fn netze(
    bytes: Vec<u8>,
    stop: &AtomicBool,
) -> Result<(Vec<Netz>, Vec<String>), String> {
    let scene = decode(bytes, stop)?;
    let hinweise = scene
        .partial()
        .into_iter()
        .chain(scene.suspect.clone())
        .collect();
    let netz = |b: Body| Netz {
        step: b.info.step,
        klasse: b.info.class,
        kennung: b.info.guid,
        name: b.info.name,
        tri: b.tri,
    };
    Ok((scene.bodies.into_iter().map(netz).collect(), hinweise))
}
/// Die Vergleichsansicht nutzt dieselbe Projektion und Tiefenprüfung. Die
/// Reihenfolge der Netze bleibt erhalten und ist der Index im Trefferpuffer.
pub(crate) fn reference_image(
    layers: Vec<(Vec<[V; 3]>, [f64; 3])>,
    view: [f64; 3],
    pan: Vec2,
    width: usize,
    height: usize,
) -> (ColorImage, Vec<u32>) {
    let mut scene = Scene {
        bodies: Vec::new(),
        triangles: 0,
        skipped: 0,
        misses: Vec::new(),
        unit: Unit {
            label: "m",
            metres: 1.,
        },
        suspect: None,
        bericht: None,
    };
    let mut colors = Vec::new();
    for (tri, color) in layers {
        let mut bounds = Bounds::default();
        for &v in tri.iter().flatten() {
            bounds.add(v)
        }
        scene.triangles += tri.len();
        scene.bodies.push(Body {
            info: Info {
                step: 0,
                class: String::new(),
                guid: String::new(),
                name: String::new(),
            },
            tri,
            bounds,
            openings: 0,
        });
        colors.push(color)
    }
    let cam = Camera {
        yaw: view[0],
        pitch: view[1],
        zoom: view[2],
        pan,
        ..Default::default()
    };
    let pixels = paint_tinted(&scene, cam, width, height, &colors);
    (pixels.image, pixels.ids)
}

#[derive(Default)]
pub struct Viewer {
    worker: Option<Receiver<Result<Scene, String>>>,
    stop: Arc<AtomicBool>,
    scene: Option<Scene>,
    error: Option<String>,
    cam: Camera,
    cache: Option<Cache>,
    confirm: bool,
}
impl Drop for Viewer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Viewer {
    /// Der Aufrufer hat die Bytes bereits mit ifc_check::read geprüft.
    pub fn load(&mut self, bytes: Vec<u8>) {
        *self = Self::default();
        let stop = self.stop.clone();
        let (tx, rx) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("IFC-Geometrie".into())
            .stack_size(12 * 1024 * 1024)
            .spawn(move || {
                let result =
                    std::panic::catch_unwind(|| decode(bytes, &stop)).unwrap_or_else(|_| {
                        Err("Die 3D-Geometrie konnte nicht ausgewertet werden.".into())
                    });
                let _ = tx.send(result);
            });
        if worker.is_ok() {
            self.worker = Some(rx)
        } else {
            self.error = Some("3D-Ladevorgang konnte nicht gestartet werden.".into())
        }
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.worker else { return true };
        match rx.try_recv() {
            Ok(Ok(scene)) => {
                if scene.bodies.iter().all(|v| !v.visible(0)) {
                    self.cam.filter = 3
                }
                self.scene = Some(scene);
            }
            Ok(Err(err)) => self.error = Some(err),
            Err(TryRecvError::Disconnected) => {
                self.error = Some("3D-Ladevorgang abgebrochen.".into())
            }
            Err(TryRecvError::Empty) => return false,
        }
        self.worker = None;
        true
    }
    pub fn stats(&self) -> Option<(usize, usize, usize)> {
        self.scene
            .as_ref()
            .map(|s| (s.bodies.len(), s.triangles, s.skipped))
    }

    fn reset(&mut self) {
        self.cam = Camera {
            selected: self.cam.selected,
            filter: self.cam.filter,
            ..Default::default()
        };
    }
    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["Bauwerk", "Ohne Decken", "Wände", "Räume"]
                .iter()
                .enumerate()
            {
                if ui.selectable_label(self.cam.filter == i, *t).clicked() {
                    self.cam = Camera {
                        filter: i,
                        ..Default::default()
                    };
                    self.confirm = false;
                }
            }
            ui.separator();
            if ui.button("−").on_hover_text("Verkleinern").clicked() {
                self.cam.zoom = (self.cam.zoom / 1.22).max(0.25);
            }
            if ui.button("+").on_hover_text("Vergrößern").clicked() {
                self.cam.zoom = (self.cam.zoom * 1.22).min(8.);
            }
            if ui.button("Einpassen").clicked() {
                self.reset();
            }
            if let Some((n, t, _)) = self.stats() {
                ui.label(txt(format!("{n} Körper   ·   {t} Dreiecke")));
            }
            if let Some(scene) = &self.scene {
                ui.label(bold(format!("IFC in {}", scene.unit.label), 12.).color(TEAL))
                    .on_hover_text("Koordinaten und Abmessungen werden in Meter umgerechnet.");
            }
        });
        if let Some(scene) = &self.scene {
            if let Some(note) = scene.partial() {
                ui.label(txt(note).color(RED))
                    .on_hover_text(scene.misses.join("\n"));
            }
            if let Some(note) = &scene.suspect {
                ui.label(txt(note).color(RED));
            }
            if let Some(b) = &scene.bericht {
                lesebericht(ui, b);
            }
        }
    }
    fn canvas(&mut self, ui: &mut Ui, size: Vec2) {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let resp = resp.on_hover_cursor(CursorIcon::Grab);
        if resp.double_clicked() {
            self.reset();
        }
        let drag = resp.drag_delta();
        if resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle) {
            self.cam.pan.x = (self.cam.pan.x + drag.x / size.x).clamp(-4., 4.);
            self.cam.pan.y = (self.cam.pan.y + drag.y / size.y).clamp(-4., 4.);
        } else if resp.dragged() {
            self.cam.yaw += drag.x as f64 * 0.009;
            self.cam.pitch = (self.cam.pitch + drag.y as f64 * 0.008).clamp(-1.50, 1.56);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y) as f64;
            if scroll.abs() > 0.01 {
                let prev = self.cam.zoom;
                self.cam.zoom = (prev * (scroll * 0.005).exp()).clamp(0.25, 8.);
                if let Some(pos) = resp.hover_pos() {
                    let offset = pos - rect.center();
                    let anchor = vec2(offset.x / size.x, offset.y / size.y);
                    self.cam.pan = anchor + (self.cam.pan - anchor) * (self.cam.zoom / prev) as f32;
                }
            }
        }
        let density = (if resp.dragged() { 0.72_f32 } else { 1.6_f32 })
            .min(1450. / size.x)
            .min(1024. / size.y);
        let wh = [
            (size.x * density).max(2.) as usize,
            (size.y * density).max(2.) as usize,
        ];
        if !self
            .cache
            .as_ref()
            .is_some_and(|c| c.cam == self.cam && c.tex.size() == wh)
        {
            let scene = self.scene.as_ref().unwrap();
            let Pixels {
                ids,
                image,
                bounds,
                visible,
            } = paint(scene, self.cam, wh[0], wh[1]);
            self.cache = Some(Cache {
                cam: self.cam,
                tex: ui
                    .ctx()
                    .load_texture("IFC · Referenz", image, TextureOptions::LINEAR),
                ids,
                bounds,
                visible,
            });
        }
        let cache = self.cache.as_ref().unwrap();
        let p = ui.painter_at(rect);
        p.image(
            cache.tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
        p.rect_stroke(rect, 5, Stroke::new(1.0_f32, EDGE), StrokeKind::Inside);
        let font = FontId::proportional(11.5);
        if cache.visible == 0 {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Keine Körper in dieser Auswahl",
                FontId::proportional(14.),
                SUB,
            );
        } else {
            let [w, d, h] = cache.bounds.size();
            p.text(
                rect.left_top() + vec2(13., 12.),
                Align2::LEFT_TOP,
                format!(
                    "{} sichtbar   ·   {:.2} × {:.2} × {:.2} m",
                    cache.visible, w, d, h
                ),
                font.clone(),
                SUB,
            );
        }
        let hint = if size.x > 430. {
            "Ziehen dreht   ·   Mausrad zoomt   ·   Rechts ziehen verschiebt"
        } else {
            "Ziehen dreht   ·   Mausrad zoomt"
        };
        p.text(
            rect.left_bottom() + vec2(13., -11.),
            Align2::LEFT_BOTTOM,
            hint,
            font.clone(),
            SUB,
        );
        let axis = rect.right_top() + vec2(-39., 39.);
        let (a, b) = (self.cam.yaw as f32).sin_cos();
        let (s, c) = (self.cam.pitch as f32).sin_cos();
        for (dir, t, color) in [
            (vec2(b, a * s), "X", SUB),
            (vec2(a, -b * s), "Y", SUB),
            (vec2(0., -c), "Z", TEAL),
        ] {
            p.line_segment([axis, axis + dir * 20.], Stroke::new(1.6_f32, color));
            p.text(
                axis + dir * 28.,
                Align2::CENTER_CENTER,
                t,
                font.clone(),
                color,
            );
        }
        if resp.clicked() && !resp.double_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let r = pos - rect.min;
                let x = (r.x / size.x * wh[0] as f32) as usize;
                let y = (r.y / size.y * wh[1] as f32) as usize;
                let id = cache.ids[x.min(wh[0] - 1) + y.min(wh[1] - 1) * wh[0]];
                self.cam.selected = (id != EMPTY).then_some(id as usize);
                self.confirm = false;
                ui.ctx().request_repaint();
            }
        }
    }
}

fn overlaps(doc: &kern::Doc, wall: &Item) -> bool {
    let length = wall.a.dist(wall.b);
    let v = (wall.b - wall.a) * (1. / length);
    doc.items.iter().filter(|w| w.kind == Kind::Wall).any(|w| {
        let p = w.a - wall.a;
        let q = w.b - wall.a;
        let dist = |p: Pt| p.y * v.x - p.x * v.y;
        if (dist(p) - dist(q)).abs() > 0.0005
            || dist(p).abs() > (w.thick + wall.thick) * 0.5 - 0.0001
        {
            return false;
        }
        let (a, b) = (p.x * v.x + p.y * v.y, q.x * v.x + q.y * v.y);
        a.max(b).min(length) - a.min(b).max(0.) > 0.0005
    })
}

impl Plan {
    /// Für den Bereich Ausgabe → IFC. Keine Dokumentmutation beim Laden,
    /// Drehen, Auswählen oder beim Erstellen einer Vorschau.
    pub fn reference_ui(&mut self, ui: &mut Ui) {
        if !self.ifc_view.poll() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt("IFC-Geometrie und Öffnungen werden berechnet …"));
            });
            ui.ctx().request_repaint_after(Duration::from_millis(75));
            return;
        }
        if let Some(err) = &self.ifc_view.error {
            ui.label(txt(err).color(RED));
            return;
        }
        if self.ifc_view.scene.is_none() {
            ui.label(txt("Eine lokale IFC-Datei als Referenz öffnen."));
            return;
        }
        self.ifc_view.toolbar(ui);
        ui.add_space(4.);
        let space = ui.available_size();
        let side = (space.x * 0.285).clamp(209., 266.);
        let h = (space.y - 2.).max(130.);
        ui.horizontal_top(|ui| {
            let w = (space.x - side - ui.spacing().item_spacing.x).max(100.);
            self.ifc_view.canvas(ui, vec2(w, h));
            ui.allocate_ui_with_layout(vec2(side, h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                if self.ifc_view.cam.selected.is_none() {
                    self.ifc_view.list(ui, h);
                } else {
                    ScrollArea::vertical()
                        .id_salt(("ifc_details", self.ifc_view.cam.selected))
                        .max_height(h)
                        .show(ui, |ui| self.reference_details(ui));
                }
            });
        });
    }
    fn reference_details(&mut self, ui: &mut Ui) {
        let viewer = &self.ifc_view;
        let scene = viewer.scene.as_ref().unwrap();
        let Some(body) = viewer.cam.selected.and_then(|i| scene.bodies.get(i)) else {
            return;
        };
        let info = &body.info;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("#{}   {}", info.step, info.class), 14.).color(TEAL));
        });
        if !info.name.is_empty() {
            ui.label(bold(&info.name, 13.));
        }
        ui.label(txt(&info.guid)).on_hover_text("IFC GlobalId");
        let bounds = body.bounds;
        let wall = body.is_wall();
        let suspect = scene.suspect.is_some();
        let candidate = body.wall();
        let openings = body.openings;
        ui.label(txt(format!(
            "{} Dreiecke  ·  {openings} Öffnungen",
            body.tri.len()
        )));
        ui.separator();
        ui.label(bold("Weltgrenzen in m", 12.));
        Grid::new("ifc_welt")
            .num_columns(3)
            .spacing(vec2(13., 4.))
            .show(ui, |ui| {
                ui.label(txt("Achse"));
                ui.label(txt("Von"));
                ui.label(txt("Bis"));
                ui.end_row();
                for (i, label) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.label(bold(*label, 12.));
                    ui.label(txt(format!("{:.3}", bounds.lo[i])));
                    ui.label(txt(format!("{:.3}", bounds.hi[i])));
                    ui.end_row();
                }
            });
        ui.separator();
        if ui.button("Zur Bauteilliste").clicked() {
            self.ifc_view.cam.selected = None;
            self.ifc_view.confirm = false;
            return;
        }
        if !wall {
            return;
        }
        if suspect {
            ui.label(txt("Bitte die Längeneinheit in der Quelldatei prüfen.").color(RED));
            self.ifc_view.confirm = false;
            return;
        }
        let Some(item) = candidate else {
            ui.label(txt(
                "Nur gerade, rechteckige Vollwände ohne Öffnungen sind übernehmbar.",
            ));
            return;
        };
        ui.add_space(5.);
        ui.label(bold("Wand im Grundriss", 13.));
        ui.label(txt(format!(
            "L {:.3}   ·   B {:.3}   ·   H {:.3} m",
            item.a.dist(item.b),
            item.thick,
            item.height
        )));
        let level = self.book.house.as_ref().map_or(0, |h| h.active);
        let z = self.book.house.as_ref().map_or(0., |h| h.z(level));
        let level_name = self.book.level_name(level);
        let blocked = if self.proposal.is_some() || self.job.is_some() {
            Some("Bitte zuerst den laufenden Entwurf abschließen.")
        } else if (bounds.lo[2] - z).abs() > 0.0001 {
            Some("Unterkante stimmt nicht mit dem aktiven Geschoss überein.")
        } else if overlaps(&self.doc, &item) {
            Some("Hier steht bereits eine parallele Wand.")
        } else {
            None
        };
        if let Some(reason) = blocked {
            ui.label(txt(reason));
            self.ifc_view.confirm = false;
            return;
        }
        if !self.ifc_view.confirm {
            if ui.button("Übernahme prüfen …").clicked() {
                self.ifc_view.confirm = true
            }
            return;
        }
        let plan = kern::apply(&self.doc, &[Op::Add { item: item.clone() }])
            .and_then(|d| self.checked_plan(d));
        match plan {
            Err(e) => {
                ui.label(txt(e).color(RED));
            }
            Ok(d) => {
                ui.label(bold(format!("{level_name}  ·  Eine neue Wand"), 12.).color(TEAL));
                ui.label(txt(format!("Achse ({:.3} / {:.3}) bis ({:.3} / {:.3}) m. IFC-Y ist gespiegelt. Neue ID, ohne Materialien oder Verknüpfung.",item.a.x,item.a.y,item.b.x,item.b.y)));
                if ui
                    .add(Button::new(bold("Wand übernehmen", 12.).color(WHITE)).fill(crate::app::HAUPT))
                    .clicked()
                {
                    let id = d.items.last().map(|w| w.id);
                    self.commit(d);
                    self.select(id);
                    self.fit = true;
                    self.ifc_view.confirm = false;
                    self.note(
                        format!("Wand in {level_name} übernommen. Rückgängig mit Strg+Z."),
                        false,
                    );
                    return;
                }
            }
        }
        if ui.button("Abbrechen").clicked() {
            self.ifc_view.confirm = false;
        }
    }
}

impl Viewer {
    fn list(&mut self, ui: &mut Ui, h: f32) {
        ui.label(bold("Bauteil auswählen", 15.));
        ui.label(txt(
            "Im Modell anklicken oder aus der Liste wählen. Alle Maße in Metern.",
        ));
        ui.add_space(4.);
        let Some(scene) = &self.scene else { return };
        let shown: Vec<_> = scene
            .bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| b.visible(self.cam.filter))
            .collect();
        ScrollArea::vertical()
            .id_salt(("ifc_auswahl", self.cam.filter))
            .max_height((h - 62.).max(40.))
            .show_rows(ui, 22., shown.len(), |ui, range| {
                for idx in range {
                    let (i, b) = shown[idx];
                    let title = if b.info.name.is_empty() {
                        b.info.class.as_str()
                    } else {
                        &b.info.name
                    };
                    let (row, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::click());
                    let painter = ui.painter_at(row);
                    if response.hovered() {
                        painter.rect_filled(row, 4, crate::app::SOFT);
                    }
                    painter.text(
                        row.left_center() + vec2(4., 0.),
                        Align2::LEFT_CENTER,
                        format!("#{}", b.info.step),
                        FontId::proportional(11.),
                        SUB,
                    );
                    painter.text(
                        row.left_center() + vec2(62., 0.),
                        Align2::LEFT_CENTER,
                        title,
                        FontId::proportional(12.),
                        INK,
                    );
                    if response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!("{}   ·   {title}", b.info.class))
                        .clicked()
                    {
                        self.cam.selected = Some(i);
                        self.confirm = false;
                        ui.ctx().request_repaint();
                    }
                }
            });
    }
}

#[cfg(test)]
mod ifc_02;
#[cfg(test)]
mod ifc_08;
#[cfg(test)]
mod ifc_09;
#[cfg(test)]
mod tests {
    use super::*;
    fn read(doc: &kern::Doc, book: &crate::detail::Book) -> Scene {
        let (step, _) = crate::ifc_check::checked(doc, book, &book.meta).unwrap();
        decode(step.into_bytes(), &AtomicBool::new(false)).unwrap()
    }
    #[test]
    fn stair_house_projects_and_cuts_windows() {
        let mut p = Plan::new(&Context::default());
        p.sample_stair();
        let d = p.doc.clone();
        let scene = read(&d, &p.book);
        assert_eq!(scene.bodies.iter().filter(|b| b.is_wall()).count(), 23);
        assert_eq!(scene.bodies.iter().map(|b| b.openings).sum::<usize>(), 23);
        assert!(scene
            .bodies
            .iter()
            .any(|b| b.is_wall() && b.openings > 0 && b.tri.len() > 12 && b.wall().is_none()));
        assert!(scene
            .bodies
            .iter()
            .any(|b| b.info.class == "IFCSTAIRFLIGHT"));
        let view = paint(&scene, Camera::default(), 420, 290);
        assert!(view.ids.iter().filter(|&&id| id != EMPTY).count() > 6000);
        let view = paint(
            &scene,
            Camera {
                yaw: 1.75,
                filter: 2,
                ..Default::default()
            },
            420,
            290,
        );
        assert_eq!(view.visible, 23);
        assert!(view.ids.iter().any(|&id| id != EMPTY));
        assert!(view
            .ids
            .iter()
            .all(|&id| id == EMPTY || scene.bodies[id as usize].is_wall()));
        assert_eq!(p.doc, d);
    }
    #[test]
    fn rotated_wall_can_be_rebuilt_without_mirroring_it_twice() {
        let mut wall = Item {
            kind: Kind::Wall,
            id: 1,
            a: Pt::new(0.5, -1.),
            b: Pt::new(4.5, 2.),
            thick: 0.21,
            height: 2.9,
            ..Default::default()
        };
        let d = kern::Doc {
            items: vec![wall.clone()],
        };
        let scene = read(&d, &Default::default());
        let candidate = scene.bodies[0].wall().unwrap();
        if candidate.a.dist(wall.b) < candidate.a.dist(wall.a) {
            std::mem::swap(&mut wall.a, &mut wall.b)
        }
        assert!(candidate.a.dist(wall.a) < 1e-5 && candidate.b.dist(wall.b) < 1e-5);
        assert!((wall.thick - candidate.thick).abs() < 1e-5);
        assert!((wall.height - candidate.height).abs() < 1e-5);
        assert!(overlaps(&d, &candidate));
        let empty = kern::Doc::default();
        let next = kern::apply(&empty, &[Op::Add { item: candidate }]).unwrap();
        assert_eq!(next.items.len(), 1);
        assert!(empty.items.is_empty());
    }
    #[test]
    fn invalid_file_and_cancelled_job_do_not_yield_a_model() {
        assert!(decode(b"kein IFC".to_vec(), &AtomicBool::new(false)).is_err());
        let book = crate::detail::Book::default();
        let bytes = crate::ifc::write(&crate::beispiel::haus(), &book, &book.meta)
            .unwrap()
            .into_bytes();
        assert!(decode(bytes, &AtomicBool::new(true)).is_err());
    }
}
