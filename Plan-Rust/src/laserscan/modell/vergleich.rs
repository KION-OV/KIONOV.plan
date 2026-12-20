//! Modellabstand zur gemessenen Seite und Restfehler an Öffnungskanten.
//! Keine unabhängigen Kontrollmaße. Die Punkte stammen aus der Anpassung.
use super::*;
#[derive(Clone, Debug, Serialize)]
pub(super) struct Line {
    pub item: u32,
    pub area: usize,
    pub wall: usize,
    pub cut: Option<usize>,
    pub face: usize,
    pub exists: bool,
    pub modified: bool,
    pub host_changed: bool,
    pub joint_changed: bool,
    pub span_m: Option<[f64; 2]>,
    pub installed: Item,
    pub now: Option<Item>,
    pub floor: Option<f64>,
    pub points: usize,
    pub p95_mm: Option<f64>,
    pub max_mm: Option<f64>,
    pub blocking: usize,
    pub delta_mm: Option<[f64; 4]>,
    pub edge_rows: [Option<u64>; 4],
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Plate {
    pub area: usize,
    pub id: String,
    pub top: bool,
    pub modified: bool,
    pub exists: bool,
    pub points: usize,
    pub outside: usize,
    pub p95_mm: Option<f64>,
    pub max_mm: Option<f64>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Comparison {
    pub frame_current: bool,
    pub original: String,
    pub count: usize,
    pub receipt: String,
    pub lines: Vec<Line>,
    pub plates: Vec<Plate>,
    pub verified_original: bool,
}
fn stats(mut a: Vec<f64>) -> (Option<f64>, Option<f64>) {
    if a.is_empty() {
        return (None, None);
    }
    a.sort_unstable_by(f64::total_cmp);
    (Some(a[(a.len() * 95).div_ceil(100) - 1]), a.last().copied())
}
impl Line {
    pub fn state(&self) -> &'static str {
        if !self.exists {
            "Bauteil fehlt"
        } else if self.joint_changed && self.now.as_ref() == Some(&self.installed) {
            "Anschluss geändert"
        } else if self.host_changed {
            "Wandbezug prüfen"
        } else if self.modified {
            "Geändert"
        } else {
            "Wie übernommen"
        }
    }
}
pub(super) fn project(w: &Wall, room: &Room, t: &Transform, item: &Item, z: f64) -> [f64; 4] {
    let start = t.map(w.a);
    let end = t.map(w.b);
    let u = (end - start) * (1. / end.dist(start).max(1e-12));
    let a = dot(item.a - start, u);
    let b = dot(item.b - start, u);
    let low = item.sill + z - (room.floor + t.z);
    [a.min(b), a.max(b), low, low + item.height]
}
pub(super) fn delta(
    w: &Wall,
    room: &Room,
    t: &Transform,
    o: &Opening,
    item: &Item,
    z: f64,
) -> [f64; 4] {
    let x = project(w, room, t, item, z);
    let q = [o.start * t.scale, o.end * t.scale, o.sill, o.head];
    std::array::from_fn(|i| (x[i] - q[i]) * 1000.)
}
pub(super) fn blocked(item: &Item, floor: f64, t: &Transform, pts: &[Point]) -> usize {
    let length = item.a.dist(item.b);
    let unit = (item.b - item.a) * (1. / length.max(1e-12));
    let low = floor + item.sill;
    pts.iter()
        .filter(|p| {
            let z = p.xyz[2] + t.z;
            let s = dot(t.map([p.xyz[0], p.xyz[1]]) - item.a, unit);
            z > low && z < low + item.height && s > 0. && s < length
        })
        .count()
}
// Für den Abstand zählt die Strecke auf der gemessenen Wandseite.
// Am Rücksprung kann sie länger sein als die Achse, am Außeneck kürzer.
pub(super) fn ranges(
    d: &Doc,
    b: &Book,
    basis: &Bundle,
    t: &Transform,
    items: &[Recorded],
) -> BTreeMap<u32, [f64; 2]> {
    let wanted = items
        .iter()
        .filter(|v| v.cut.is_none())
        .map(|r| (r.item.id, r))
        .collect::<BTreeMap<_, _>>();
    let mut bounds = BTreeMap::new();
    if !d.items.iter().any(|i| wanted.contains_key(&i.id)) {
        return bounds;
    }
    crate::schichten::for_each(d, b, |cut| {
        let v = cut.wall();
        let Some(q) = wanted.get(&v.id) else { return };
        let w = &basis.rooms[q.room].walls[q.wall];
        let offsets = cut.limits();
        let same = dot(dy(v.a, v.b), dy(t.map(w.a), t.map(w.b))) >= 0.;
        let [a, z] = if same {
            offsets.last()
        } else {
            offsets.first()
        }
        .copied()
        .unwrap_or([0.; 2]);
        bounds.insert(v.id, [a, v.a.dist(v.b) + z]);
    });
    bounds
}
pub(super) fn plane_error(
    span: [f64; 2],
    a: Pt,
    b: Pt,
    thick: f64,
    h: f64,
    floor: f64,
    t: &Transform,
    pts: &[Point],
    w: &Wall,
) -> (Option<f64>, Option<f64>) {
    let u = dy(a, b);
    let u = if dot(u, dy(t.map(w.a), t.map(w.b))) < 0. {
        u * (-1.)
    } else {
        u
    };
    let axis = (b - a) * (1. / a.dist(b).max(1e-12));
    let values = pts
        .iter()
        .map(|p| {
            let v = t.map([p.xyz[0], p.xyz[1]]) - a;
            let pos = dot(v, axis);
            let z = p.xyz[2] + t.z - floor;
            let zerr = z - z.clamp(0., h);
            let xerr = pos - pos.clamp(span[0].min(span[1]), span[0].max(span[1]));
            let offset = dot(v, u) + thick * 0.5;
            (xerr * xerr + zerr * zerr + offset * offset).sqrt() * 1000.
        })
        .collect();
    stats(values)
}
impl Comparison {
    pub fn calculate(receipt: &Receipt, p: &Plan, proof: &Proof, current: bool) -> Result<Self> {
        let q = &receipt.snapshot;
        let t = &q.recipe.transform;
        q.basis.validate(proof)?;
        let frame_current = q.basis.frame.current(p)
            && (!current
                || p.book
                    .scans
                    .0
                    .iter()
                    .find(|r| r.reference == q.basis.scan)
                    .is_some_and(|r| r.frame == q.basis.frame));
        let mut edges = BTreeMap::new();
        if current {
            for k in 0..p.book.house.as_ref().map_or(1, |b| b.levels.len()) {
                let d = p.book.house.as_ref().map_or(&p.doc, |h| h.doc(&p.doc, k));
                edges.extend(ranges(d, &p.book, &q.basis, t, &q.items));
            }
        }
        let mut lines = vec![];
        for v in &q.items {
            let room = &q.basis.rooms[v.room];
            let w = &room.walls[v.wall];
            let pts = proof.face(w.plane.face);
            let mut line = Line {
                item: v.item.id,
                area: v.room,
                wall: v.wall,
                cut: v.cut,
                face: w.plane.face,
                exists: false,
                modified: true,
                host_changed: false,
                joint_changed: false,
                span_m: None,
                installed: v.item.clone(),
                now: None,
                floor: None,
                points: pts.len(),
                p95_mm: None,
                max_mm: None,
                blocking: 0,
                delta_mm: None,
                edge_rows: [None; 4],
            };
            let visible = if current {
                v.live(p)
            } else {
                Some((&v.item, q.elevation))
            };
            if let Some((i, z)) = visible {
                line.exists = true;
                line.modified = *i != v.item || (z - q.elevation).abs() > 1e-7;
                line.now = Some(i.clone());
                line.floor = Some(z);
                if let Some(k) = v.cut {
                    let choice = &q.recipe.rooms[v.room].walls[v.wall].cuts[k];
                    let parent = q
                        .items
                        .iter()
                        .find(|r| r.item.id == i.host && r.cut.is_none());
                    line.host_changed = i.host != v.item.host
                        || parent.is_none()
                        || (current && parent.is_some_and(|a| a.live(p).is_none()));
                    if let Some(g) = choice.source.and_then(|n| w.gaps.get(n)) {
                        line.delta_mm = Some(delta(w, room, t, g, i, z));
                        line.edge_rows = g.evidence.map(|p| p.map(|v| v.row));
                    }
                    line.blocking = blocked(i, z, t, pts);
                } else {
                    let span = if current {
                        edges.get(&i.id).copied()
                    } else {
                        v.span
                    }
                    .unwrap_or([0., i.a.dist(i.b)]);
                    line.span_m = Some(span);
                    line.joint_changed = v.span.is_some_and(|q| {
                        (q[0] - span[0]).abs() > 1e-6 || (q[1] - span[1]).abs() > 1e-6
                    });
                    line.modified |= line.joint_changed;
                    (line.p95_mm, line.max_mm) =
                        plane_error(span, i.a, i.b, i.thick, i.height, z, t, pts, w);
                    line.edge_rows = [
                        Some(w.ends[0].row),
                        Some(w.ends[1].row),
                        room.base.as_ref().map(|p| p.reference.row),
                        Some(w.top.row),
                    ];
                }
            }
            lines.push(line);
        }
        let mut plates = vec![];
        for (i, top, original) in &q.plates {
            let r = &q.basis.rooms[*i];
            let pts = if *top { &r.ceiling } else { &r.base }
                .as_ref()
                .map(|s| proof.face(s.face))
                .unwrap_or_default();
            let body = if current {
                p.book.volumes.bodies.iter().find(|v| v.id == original.id)
            } else {
                Some(original)
            };
            let mut plate = Plate {
                area: *i,
                id: original.id.clone(),
                top: *top,
                modified: true,
                exists: body.is_some(),
                points: pts.len(),
                outside: 0,
                p95_mm: None,
                max_mm: None,
            };
            if let Some(v) = body {
                let z = v.z(&p.book) - if *top { v.depth } else { 0. };
                plate.modified = v != original
                    || (z
                        - (q.elevation
                            + if *top {
                                original.z - original.depth
                            } else {
                                original.z
                            }))
                    .abs()
                        > 1e-6;
                let ring = v.ring.iter().copied().map(xy).collect::<Vec<_>>();
                let mut values = Vec::new();
                for a in pts {
                    let loc = t.map([a.xyz[0], a.xyz[1]]);
                    if !bestand::inside(&ring, xy(loc))
                        || v.cuts.iter().any(|c| {
                            loc.x > c.lo.x && loc.x < c.hi.x && loc.y > c.lo.y && loc.y < c.hi.y
                        })
                    {
                        plate.outside += 1;
                        continue;
                    }
                    values.push((a.xyz[2] + t.z - z).abs() * 1000.);
                }
                (plate.p95_mm, plate.max_mm) = stats(values)
            }
            plates.push(plate);
        }
        Ok(Self {
            lines,
            plates,
            frame_current,
            original: q.basis.scan.hash.clone(),
            count: proof.count(),
            receipt: receipt.sum.clone(),
            verified_original: current,
        })
    }
    pub fn files(&self, receipt: &Receipt) -> Result<crate::ausgabe::Files> {
        use std::fmt::Write as _;
        if !self.verified_original || self.receipt != receipt.sum {
            return Err("Zuerst das Original gegen den Beleg prüfen.".into());
        }
        let mut s=String::from("\u{feff}Objekt;Bereich;Wand;Flaeche;Stand;Punkte;P95_mm;Maximum_mm;In_Oeffnung;Links_mm;Rechts_mm;Unten_mm;Oben_mm;Quelle_L;Quelle_R;Quelle_U;Quelle_O\r\n");
        let num = |n: Option<f64>| {
            n.map(|v| format!("{v:.6}").replace('.', ","))
                .unwrap_or_default()
        };
        for r in &self.lines {
            let e = (0..4)
                .map(|k| num(r.delta_mm.map(|v| v[k])))
                .collect::<Vec<_>>()
                .join(";");
            let rows = r
                .edge_rows
                .map(|n| n.map(|k| k.to_string()).unwrap_or_default())
                .join(";");
            let _ = write!(
                s,
                "{};{};{};{};{};{};{};{};{};{};{}\r\n",
                r.item,
                r.area + 1,
                r.wall + 1,
                r.face,
                r.state(),
                r.points,
                num(r.p95_mm),
                num(r.max_mm),
                r.blocking,
                e,
                rows
            );
        }
        let data=serde_json::to_vec_pretty(&serde_json::json!({"vergleich":self,"beleg":receipt,"art":"Anpassung an dieselben Punkte. Keine unabhängige Maßkontrolle."})).map_err(|e|e.to_string())?;
        Ok(vec![
            ("Scanvergleich.csv".into(), s.into_bytes()),
            ("Bestandsbeleg.json".into(), data),
        ])
    }
}
