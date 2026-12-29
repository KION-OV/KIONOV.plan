//! KOD-01 / KI-04. Geometrisch geprüfte Varianten vor einer Freigabe.
//! Kein Baukörper, keine Wand und keine Öffnung werden hier verändert.
use super::*;
mod ansicht;
pub(crate) mod durchbruch;
pub(crate) mod gesamt; // KOD-05
mod koerper; // KOD-06
pub(crate) mod oeffnungen;
mod route;
pub(crate) mod umleitung;
#[cfg(test)]
mod tests;
const EPS: f64 = 1e-8;
const ORANGE: Color32 = Color32::from_rgb(183, 94, 18);
const INDIGO: Color32 = Color32::from_rgb(70, 87, 171);
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Inquiry {
    link: Id,
    object: String,
    label: String,
    p: Pt,
    z: f64,
    size: [f64; 2],
    depth: f64,
    tray_mm: f64,
    part_mm: f64,
}
pub(super) fn validate(requests: &[Inquiry]) -> Result<(), String> {
    if requests.len() > 5000 {
        return Err("Zu viele Durchbruchsanfragen.".into());
    }
    for r in requests {
        if r.link == 0
            || r.object.is_empty()
            || r.label.is_empty()
            || r.label.len() > 256
            || r.object.len() > 256
            || ![r.p.x, r.p.y, r.z].iter().all(|n| n.abs() <= 200000.)
            || !r.size.iter().all(|n| (1.0..=20000.).contains(n))
            || !(0.0..=1000.).contains(&r.depth)
            || ![r.tray_mm, r.part_mm]
                .iter()
                .all(|n| (0.0..=2000.).contains(n))
        {
            return Err("Fehlerhafte Durchbruchsanfrage.".into());
        }
    }
    Ok(())
}
#[derive(Clone, Debug)]
struct Hit {
    key: String,
    title: String,
    p: Pt,
    z: f64,
    depth: f64,
    hard: bool,
    structure: bool,
    /// KOD-05: Gemessener Abstand in m, nur in der Gesamtprüfung.
    abstand: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Edge {
    a: Pt,
    b: Pt,
    z0: f64,
    z1: f64,
}
impl Edge {
    fn at(self, t: f64) -> Pt {
        self.a + (self.b - self.a) * t
    }
    fn elevation(self, t: f64) -> f64 {
        self.z0 + (self.z1 - self.z0) * t
    }
    fn length(self) -> f64 {
        self.a.dist(self.b).hypot(self.z1 - self.z0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Config {
    from: Id,
    to: Id,
    link: Option<Id>,
    size: [f64; 2],
    tray: f64,
    part: f64,
    lo: Pt,
    hi: Pt,
    priority: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            from: 0,
            to: 0,
            link: None,
            size: [250., 150.],
            tray: 40.,
            part: 60.,
            lo: Pt::new(0., 0.),
            hi: Pt::new(12., 8.),
            priority: 0,
        }
    }
}
impl Config {
    fn radius(self) -> f64 {
        (self.size[0] * 0.5 + self.tray + self.part) * 0.001
    }
    fn axis(self, g: &Network, b: &Book) -> Result<Edge, String> {
        let a = g
            .points
            .get(&self.from)
            .ok_or("Startpunkt im Netz wählen.")?;
        let t = g.points.get(&self.to).ok_or("Zielpunkt im Netz wählen.")?;
        if a.group != t.group || a.s != t.s {
            return Err("Start und Ziel müssen im selben Strang liegen.".into());
        }
        if !a.level_ok(b) || !t.level_ok(b) {
            return Err("Geschossbezug der Punkte prüfen.".into());
        }
        let axis = Edge {
            a: a.p,
            b: t.p,
            z0: a.height(b),
            z1: t.height(b),
        };
        if axis.length() < 0.001 {
            return Err("Start und Ziel liegen übereinander.".into());
        }
        Ok(axis)
    }
}
#[derive(Default)]
pub(super) struct State {
    #[cfg(test)]
    test_handle: Option<Pos2>,
    cfg: Config,
    initialized: bool,
    study: Option<Study>,
    index: usize,
    drag: Option<usize>,
    message: String,
    finding: usize,
    manual: bool,
}
#[derive(Clone, Debug)]
struct Way {
    title: String,
    via: Vec<Pt>,
    manual: bool,
}
struct Study {
    cfg: Config,
    g: Network,
    d: Doc,
    b: Book,
    ways: Vec<Way>,
}
impl State {
    pub(super) fn proposed(&self) -> bool {
        self.study
            .as_ref()
            .is_some_and(|study| !study.ways.is_empty())
    }
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn normal(v: Pt) -> Pt {
    Pt::new(-v.y, v.x)
}
fn direction(a: Pt, b: Pt) -> Pt {
    let length = a.dist(b);
    if length < EPS {
        Pt::new(1., 0.)
    } else {
        (b - a) * (1. / length)
    }
}
// Schneiden des Streckenparameters gegen ein lineares Intervall. Dieselbe
// Methode gilt für schräge Wandachsen und für ein geneigtes Dach.
fn clip(t: &mut [f64; 2], a: f64, b: f64, low: f64, high: f64) -> bool {
    let d = b - a;
    if d.abs() < EPS {
        return a > low + EPS && a < high - EPS;
    }
    let l = (low - a) / d;
    let h = (high - a) / d;
    t[0] = t[0].max(l.min(h));
    t[1] = t[1].min(l.max(h));
    t[1] - t[0] > EPS
}
fn wall_hit(e: Edge, r: f64, h: f64, w: &crate::kern::Item, z: f64, clear: f64) -> Option<f64> {
    let u = direction(w.a, w.b);
    let v = normal(u);
    let cross = normal(direction(e.a, e.b));
    let a = e.a - w.a;
    let b = e.b - w.a;
    let mut t = [0., 1.];
    let vertical = e.a.dist(e.b) < EPS;
    // Breite quer zur Trasse, Dicke quer zur Wand. Bei Steigleitungen liegt
    // der gesamte rechteckige Querschnitt in der XY-Ebene.
    let project = |axis: Pt| {
        if vertical {
            r * axis.x.abs() + h * axis.y.abs()
        } else {
            r * dot(axis, cross).abs()
        }
    };
    let x = project(u) + clear;
    let y = project(v) + clear + w.thick * 0.5;
    let half_z = if vertical { 0. } else { h };
    if !clip(&mut t, dot(a, u), dot(b, u), -x, w.a.dist(w.b) + x)
        || !clip(&mut t, dot(a, v), dot(b, v), -y, y)
        || !clip(
            &mut t,
            e.z0,
            e.z1,
            z - half_z - clear,
            z + w.height + half_z + clear,
        )
    {
        return None;
    }
    // Bei schrägen Achsen genügen die beiden Wandnormalen allein nicht.
    // Auch die Trennachsen der (ggf. höhenbeschnittenen) Leitung testen.
    let half_len = w.a.dist(w.b) * 0.5;
    let center = w.a + u * half_len;
    let axes = if vertical {
        [Pt::new(1., 0.), Pt::new(0., 1.)]
    } else {
        [cross, normal(cross)]
    };
    for axis in axes {
        let r = half_len * dot(axis, u).abs()
            + w.thick * 0.5 * dot(axis, v).abs()
            + project(axis)
            + clear;
        let pa = dot(e.at(t[0]) - center, axis);
        let pb = dot(e.at(t[1]) - center, axis);
        if pa.min(pb) >= r - EPS || pa.max(pb) <= -r + EPS {
            return None;
        }
    }
    Some((t[0] + t[1]) * 0.5)
}
// Zwischen zwei Querprojektionen der Polygonkanten bleibt die Topologie
// gleich. Eine zusätzliche Mittellinie erfasst auch schmale Reststreifen.
fn offsets(e: Edge, extent: f64, outline: &[Pt], extra: impl Iterator<Item = Pt>) -> Vec<f64> {
    let n = normal(direction(e.a, e.b));
    let mut offsets = vec![-extent, 0., extent];
    for p in outline.iter().copied().chain(extra) {
        let v = dot(p - e.a, n);
        if v.abs() < extent {
            offsets.push(v)
        }
    }
    offsets.sort_by(f64::total_cmp);
    offsets.dedup_by(|a, b| (*a - *b).abs() < EPS);
    let mut cuts = vec![0.];
    cuts.extend(offsets.windows(2).map(|w| (w[0] + w[1]) * 0.5));
    cuts.extend([-extent + EPS, extent - EPS]);
    cuts
}
fn volume_hit(
    e: Edge,
    r: f64,
    h: f64,
    v: &crate::baukoerper::Body,
    b: &Book,
) -> Option<(f64, f64)> {
    let length = e.a.dist(e.b);
    let n = normal(direction(e.a, e.b));
    let vertical = length < EPS;
    let extent = if vertical { h } else { r };
    for side in offsets(e, extent, &v.ring, v.cuts.iter().flat_map(|c| c.ring())) {
        let run = if vertical {
            Pt::new(r, 0.)
        } else {
            Pt::default()
        };
        let a = e.a + n * side - run;
        let end = e.b + n * side + run;
        for span in v.sections(v.z(b), a, end) {
            if vertical {
                let mut range = [0., 1.];
                if clip(
                    &mut range,
                    e.z0,
                    e.z1,
                    span.z0.min(span.z1) - span.depth,
                    span.z0.max(span.z1),
                ) {
                    return Some(((range[0] + range[1]) * 0.5, span.depth));
                }
                continue;
            }
            let (s, t) = (span.x0 / length, span.x1 / length);
            let mut range = [0., 1.];
            if clip(
                &mut range,
                e.elevation(s) - span.z0,
                e.elevation(t) - span.z1,
                -h - span.depth,
                h,
            ) {
                return Some((s + (t - s) * (range[0] + range[1]) * 0.5, span.depth));
            }
        }
    }
    None
}
fn plate_hit(
    e: Edge,
    r: f64,
    h: f64,
    plate: &crate::gebaeude::Plate,
    top: f64,
    loecher: &[(Pt, Pt)],
    ringe: &[Vec<Pt>],
) -> Option<f64> {
    let mut t = [0., 1.];
    let length = e.a.dist(e.b);
    let half_z = if length < EPS { 0. } else { h };
    if !clip(
        &mut t,
        e.z0,
        e.z1,
        top - plate.depth() - half_z,
        top + half_z,
    ) {
        return None;
    }
    let n = normal(direction(e.a, e.b));
    if length < EPS {
        let lo = e.a - Pt::new(r, h);
        let hi = e.a + Pt::new(r, h);
        if loecher.iter().any(|(x, y)| {
            lo.x >= x.x - EPS && lo.y >= x.y - EPS && hi.x <= y.x + EPS && hi.y <= y.y + EPS
        }) {
            return None;
        }
        if !ringe.is_empty() && !steht_auf(lo, hi, &plate.outline, loecher, ringe) {
            return None;
        }
        let overlaps = inside(e.a, &plate.outline)
            || plate
                .outline
                .iter()
                .zip(plate.outline.iter().cycle().skip(1))
                .any(|(a, b)| {
                    let mut range = [0., 1.];
                    clip(&mut range, a.x, b.x, lo.x, hi.x) && clip(&mut range, a.y, b.y, lo.y, hi.y)
                });
        return overlaps.then_some((t[0] + t[1]) * 0.5);
    }
    for side in offsets(e, r, &plate.outline, ringe.iter().flatten().copied()) {
        let delta = n * side;
        let a = e.a + delta;
        let end = e.b + delta;
        let spans = crate::platte::strecken(&plate.outline, a, end);
        let spans = crate::teilgeschoss::platte::ohne(ringe, spans, a, end)
            .into_iter()
            .map(|(x, y)| (x / length, y / length));
        for (u, v) in spans {
            let low = u.max(t[0]);
            let high = v.min(t[1]);
            if high - low <= EPS {
                continue;
            }
            // Der Abschnitt liegt ganz in einer Treppenöffnung.
            if loecher.iter().any(|(lo, hi)| {
                [low, high].iter().all(|q| {
                    let p = e.at(*q) + delta;
                    p.x >= lo.x - EPS && p.x <= hi.x + EPS && p.y >= lo.y - EPS && p.y <= hi.y + EPS
                })
            }) {
                continue;
            }
            return Some((low + high) * 0.5);
        }
    }
    None
}
/// BIM-47: Liegt noch ein Stück Platte im Querschnitt `lo` bis `hi` einer
/// Steigleitung, wenn alle Öffnungen abgezogen sind?
fn steht_auf(lo: Pt, hi: Pt, umriss: &[Pt], loecher: &[(Pt, Pt)], ringe: &[Vec<Pt>]) -> bool {
    use crate::teilgeschoss::{platte, schnittflaeche};
    let eck = |lo: Pt, hi: Pt| vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
    let offen: Vec<_> = loecher.iter().map(|(a, b)| eck(*a, *b)).chain(ringe.iter().cloned()).collect();
    let rest = platte::dreiecke(&platte::ringe(&eck(lo, hi), &[], &offen));
    rest.iter().map(|t| schnittflaeche(t, umriss)).sum::<f64>() > EPS
}
/// Bereiche der Platte unter Geschoss `ix`, die ein Aufzug oder eine Rampe
/// ausfüllt (`gefuellt`) oder die frei bleiben.
fn bereiche(b: &Book, ix: usize, gefuellt: bool) -> Vec<Vec<Pt>> {
    use crate::teilgeschoss::Art;
    let aufzug = |id: u32| b.erschliessung.schaechte.values().any(|s| s.bereich == id && s.angabe.aufzug.is_some());
    let offen = b.teilebenen.bereiche.values().filter(|l| l.offen_auf(ix));
    offen.filter(|l| (l.art == Art::Rampe || aufzug(l.id)) == gefuellt).map(|l| l.kontur.clone()).collect()
}
/// BIM-47: Freie Öffnungen in der Platte unter Geschoss `ix`.
fn freie_oeffnungen(b: &Book, ix: usize) -> Vec<Vec<Pt>> {
    bereiche(b, ix, false)
}
/// KOD-06: Öffnungen, in denen ein Schornstein, ein Aufzug oder eine Rampe
/// steht. Das Hindernis ist dort dieses Bauteil, siehe [`koerper`].
fn gefuellte_oeffnungen(b: &Book, ix: usize) -> Vec<Vec<Pt>> {
    let mut out = bereiche(b, ix, true);
    out.extend(crate::erschliessung::grube::loecher(b, ix));
    out.extend(crate::schornstein::oeffnungen(b, ix));
    out
}
/// BIM-47: Öffnungen der Dacheinbauten in der Dachplatte.
fn dachloecher(b: &Book) -> Vec<Vec<Pt>> {
    crate::dacheinbau::platte::loecher(b).into_iter().map(|l| l.ring).collect()
}
// Zwei Leitungskörper. Höhenintervall im zweidimensionalen Parameterraum
// schneiden, dann das Minimum des horizontalen Abstands darin bestimmen.
fn pipe_hit(a: Edge, b: Edge, r: f64, h: f64) -> Option<f64> {
    let mut polygon = vec![
        Pt::new(0., 0.),
        Pt::new(1., 0.),
        Pt::new(1., 1.),
        Pt::new(0., 1.),
    ];
    for sign in [-1., 1.] {
        let side = |p: Pt| (a.elevation(p.x) - b.elevation(p.y)) * sign - h;
        let mut next = vec![];
        for (&p, &q) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            let (x, y) = (side(p), side(q));
            if x < 0. {
                next.push(p)
            }
            if (x < 0.) != (y < 0.) {
                next.push(p + (q - p) * (x / (x - y)));
            }
        }
        if next.is_empty() {
            return None;
        }
        polygon = next;
    }
    let u = a.b - a.a;
    let v = b.b - b.a;
    let det = dot(normal(u), v);
    if det.abs() > EPS {
        let shift = b.a - a.a;
        let x = dot(normal(shift), v) / det;
        let y = dot(normal(shift), u) / det;
        if (0.0..=1.).contains(&x)
            && (0.0..=1.).contains(&y)
            && (a.elevation(x) - b.elevation(y)).abs() < h
        {
            return Some(x);
        }
    }
    let mut best = (r, None);
    for (&p, &q) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let x = a.at(p.x) - b.at(p.y);
        let y = a.at(q.x) - b.at(q.y);
        let v = y - x;
        let t = (-dot(x, v) / dot(v, v).max(1e-24)).clamp(0., 1.);
        let dist = (x + v * t).dist(Pt::default());
        if dist < best.0 - EPS {
            best = (dist, Some(p.x + (q.x - p.x) * t))
        }
    }
    best.1
}
/// KOD-05: Stelle und Abstand. `hit` prüft mit einem Zuschlag in m. Ohne
/// Treffer beim Zuschlag null liegt der Abstand zwischen null und `reserve`.
fn messen(hit: &dyn Fn(f64) -> Option<f64>, reserve: f64, genau: bool) -> Option<(f64, Option<f64>)> {
    if let Some(t) = hit(0.) {
        return Some((t, None));
    }
    let mut stelle = hit(reserve)?;
    let (mut frei, mut nah) = (0., reserve);
    for _ in 0..if genau { 24 } else { 0 } {
        let mitte = (frei + nah) * 0.5;
        if let Some(t) = hit(mitte) {
            (stelle, nah) = (t, mitte);
        } else {
            frei = mitte;
        }
    }
    Some((stelle, Some(nah)))
}
fn findings(e: Edge, c: Config, g: &Network, d: &Doc, b: &Book) -> Vec<Hit> {
    befunde(e, c, g, d, b, false)
}
/// `genau` misst bei jeder Unterschreitung auch den Abstand.
fn befunde(e: Edge, c: Config, g: &Network, d: &Doc, b: &Book, genau: bool) -> Vec<Hit> {
    let mut hits = vec![];
    let width = c.size[0] * 0.0005;
    let height = c.size[1] * 0.0005;
    let reserve = (c.tray + c.part) * 0.001;
    let close_xy = |a: Pt, b: Pt, r: f64| {
        a.x.min(b.x) <= e.a.x.max(e.b.x) + r
            && a.x.max(b.x) >= e.a.x.min(e.b.x) - r
            && a.y.min(b.y) <= e.a.y.max(e.b.y) + r
            && a.y.max(b.y) >= e.a.y.min(e.b.y) - r
    };
    let step_hit = |lo: Pt, hi: Pt, top: f64, thickness: f64, clear: f64| {
        let mid = (lo.y + hi.y) * 0.5;
        let prism = crate::kern::Item {
            a: Pt::new(lo.x, mid),
            b: Pt::new(hi.x, mid),
            height: thickness,
            thick: hi.y - lo.y,
            ..Default::default()
        };
        wall_hit(e, width, height, &prism, top - thickness, clear)
    };
    let mut record = |key: String,
                      title: String,
                      depth: f64,
                      structure: bool,
                      hit: &dyn Fn(f64) -> Option<f64>| {
        if let Some((t, abstand)) = messen(hit, reserve, genau) {
            hits.push(Hit {
                key,
                title,
                p: e.at(t),
                z: e.elevation(t),
                depth,
                hard: abstand.is_none(),
                structure,
                abstand,
            })
        }
    };
    for ix in 0..b.house.as_ref().map_or(1, |house| house.levels.len()) {
        let Some(plan) = floor(d, b, ix) else {
            continue;
        };
        let z = b.house.as_ref().map_or(0., |house| house.z(ix));
        for w in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
            if !close_xy(w.a, w.b, width.max(height) + 2. * reserve + w.thick) {
                continue;
            }
            if wall_hit(e, width, height, w, z, reserve).is_none() {
                continue;
            }
            let tag = b.identity.key(&format!("item/{}", w.id));
            let cross = dot(direction(e.a, e.b), normal(direction(w.a, w.b))).abs();
            let fill = plan
                .items
                .iter()
                .filter(|o| o.kind.is_opening() && o.host == w.id)
                .find(|o| {
                    let part = crate::kern::Item {
                        a: o.a,
                        b: o.b,
                        height: o.height,
                        thick: w.thick,
                        ..Default::default()
                    };
                    wall_hit(e, width, height, &part, z + o.sill, reserve).is_some()
                });
            let mut title = format!("W-{:02} · {}", w.id, b.level_name(ix));
            if let Some(o) = fill {
                title = format!("{} · {} {}", title, name(o.kind), o.id)
            }
            record(
                tag,
                title,
                w.thick,
                // Keine schematische Anfrage bei Durchdringung einer Tür
                // oder eines Fensters, parallel oder unter spitzem Winkel.
                fill.is_none()
                    && cross > 0.99999
                    && e.a.dist(e.b) > EPS
                    && (e.z0 - e.z1).abs() < EPS,
                &|clear| wall_hit(e, width, height, w, z, clear),
            );
        }
        if let Some(h) = &b.house {
            let plate = &h.levels[ix].plate;
            let loecher = h.loecher(ix);
            let ringe = gesamt::plattenoeffnungen(b, ix);
            record(
                b.identity.key(&format!("slab/{ix}")),
                format!("Platte · {}", b.level_name(ix)),
                plate.depth(),
                e.a.dist(e.b) < EPS,
                &|clear| plate_hit(e, width + clear, height + clear, plate, z, &loecher, &ringe),
            );
            if ix + 1 == h.levels.len() {
                let top = z + h.levels[ix].clear + h.roof.depth();
                // Die Einbauten nur prüfen, wenn die Leitung die Platte trifft.
                let ringe = std::cell::OnceCell::new();
                record(
                    b.identity.key("roof-slab"),
                    "Dachplatte".into(),
                    h.roof.depth(),
                    e.a.dist(e.b) < EPS,
                    &|clear| {
                        let (r, half) = (width + clear, height + clear);
                        plate_hit(e, r, half, &h.roof, top, &[], &[])?;
                        let ringe = ringe.get_or_init(|| dachloecher(b));
                        plate_hit(e, r, half, &h.roof, top, &[], ringe)
                    },
                );
            }
            for stair in h.stairs.iter().filter(|s| s.lower == ix) {
                let (lo, hi) = stair.bounds();
                if !close_xy(lo, hi, width.max(height) + 2. * reserve) {
                    continue;
                }
                let rise = stair.rise(h);
                record(
                    b.identity.key(&format!("stair/{}", stair.kennung().schluessel())),
                    format!("{} · {}", stair.kennung().wort(), b.level_name(ix)),
                    rise,
                    false,
                    &|clear| {
                        (0..stair.rises - 1).find_map(|i| {
                            let (lo, hi) = stair.tread(i);
                            step_hit(lo, hi, z + (i + 1) as f64 * rise, rise + 0.1, clear)
                        })
                    },
                );
            }
        }
    }
    // KOD-06: Schornstein, Aufzug und Rampe mit eigenem Körper.
    for k in koerper::eigene(b, &|lo, hi| close_xy(lo, hi, width.max(height) + 2. * reserve)) {
        record(k.key.clone(), k.titel.clone(), k.tiefe, false, &|clear| k.treffer(e, width, height, clear));
    }
    for v in &b.volumes.bodies {
        record(
            v.id.clone(),
            v.label.clone(),
            v.depth,
            e.a.dist(e.b) < EPS && v.kind == crate::baukoerper::Kind::Slab,
            &|clear| volume_hit(e, width + clear, height + clear, v, b).map(|q| q.0),
        );
    }
    for turn in &b.volumes.turns {
        if let Ok(layout) = turn.layout(&b.volumes, b) {
            record(
                turn.id.clone(),
                turn.form.label().into(),
                layout.height,
                false,
                &|clear| {
                    layout
                        .steps
                        .iter()
                        .find_map(|s| step_hit(s.lo, s.hi, s.z, layout.height + 0.1, clear))
                },
            );
            if turn.guard.enabled {
                record(
                    turn.guard.id.clone(),
                    "Geländer".into(),
                    0.045,
                    false,
                    &|clear| {
                        layout.rails.iter().find_map(|r| {
                            let rail = Edge {
                                a: r.a,
                                b: r.b,
                                z0: r.z0,
                                z1: r.z1,
                            };
                            pipe_hit(e, rail, width + 0.0225 + clear, height + 0.0225 + clear)
                        })
                    },
                );
            }
        }
    }
    for link in g.links.values() {
        if c.link == Some(link.id) {
            continue;
        }
        let (a, t) = (&g.points[&link.a], &g.points[&link.b]);
        if !close_xy(a.p, t.p, width + link.size[0] * 0.0005 + reserve) {
            continue;
        }
        // Nur den gemeinsamen Anschluss ausnehmen. Spätere Abschnitte des
        // Wegs dürfen dieselbe Zuleitung nicht noch einmal kreuzen.
        if [a, t].iter().any(|n| {
            (n.id == c.from && n.p.dist(e.a) < EPS && (n.height(b) - e.z0).abs() < EPS)
                || (n.id == c.to && n.p.dist(e.b) < EPS && (n.height(b) - e.z1).abs() < EPS)
        }) {
            continue;
        }
        let other = Edge {
            a: a.p,
            b: t.p,
            z0: a.height(b),
            z1: t.height(b),
        };
        record(
            format!("route/{}", link.id),
            format!("{} · Strecke {}", a.s.title(), link.id),
            link.size[1] * 0.001,
            false,
            &|clear| {
                pipe_hit(
                    e,
                    other,
                    width + link.size[0] * 0.0005 + clear,
                    height + link.size[1] * 0.0005 + clear,
                )
            },
        );
    }
    // KOD-06: Ein hergestellter Durchbruch ist keine Überschneidung mehr.
    let rohr = gesamt::Rohr::neu(e, [width, height]);
    hits.retain(|h| !crate::durchbruch::frei(&h.key, &rohr, d, b));
    hits.sort_by(|x, y| {
        y.hard
            .cmp(&x.hard)
            .then_with(|| e.a.dist(x.p).total_cmp(&e.a.dist(y.p)))
    });
    hits
}
