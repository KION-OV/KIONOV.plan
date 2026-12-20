use super::staende::R;
use super::*;
use crate::baukoerper::{Body, Kind as BodyKind};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Edit {
    Cut(u32, f64, f64),
    Move(u32, f64, f64),
    Replace(u32, f64),
    Open(u32, f64, f64),
    Keep(u32),
    Wing(u32, f64, f64, f64),
}
impl Edit {
    pub fn id(&self) -> u32 {
        match *self {
            Self::Cut(id, ..)
            | Self::Keep(id)
            | Self::Move(id, ..)
            | Self::Open(id, ..)
            | Self::Replace(id, ..)
            | Self::Wing(id, ..) => id,
        }
    }
}
fn wall(d: &Doc, id: u32) -> R<Item> {
    d.items
        .iter()
        .find(|i| i.id == id && i.kind == Kind::Wall)
        .cloned()
        .ok_or("Im aktiven Geschoss eine Wand wählen.".into())
}
fn fresh(d: &Doc, b: &Book) -> R<u32> {
    d.items
        .iter()
        .chain(
            b.house
                .iter()
                .flat_map(|h| h.levels.iter().flat_map(|f| f.plan.items.iter())),
        )
        .map(|i| i.id)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or("Objektnummern erschöpft.".into())
}
fn project(w: &Item, p: Pt) -> f64 {
    let u = (w.b - w.a) * (1. / width(w));
    let v = p - w.a;
    u.x * v.x + u.y * v.y
}
fn partial(d: &mut Doc, b: &mut Book, id: u32, l: f64, r: f64) -> R<String> {
    let w = wall(d, id)?;
    if !(l >= 0.15 && r - l >= 0.1 && r <= width(&w) - 0.15) {
        return Err(
            "Schnittbereich innerhalb der Wand wählen. Beidseits mindestens 15 cm stehen lassen."
                .into(),
        );
    }
    let u = (w.b - w.a) * (1. / width(&w));
    let mut end = w.clone();
    end.id = fresh(d, b)?;
    end.a = w.a + u * r;
    for v in &mut d.items {
        if v.id == id {
            v.b = w.a + u * l
        }
        if v.host == id {
            let a = project(&w, v.a);
            let c = project(&w, v.b);
            if a.min(c) >= r - 1e-8 {
                v.host = end.id
            } else if a.max(c) > l + 1e-8 {
                return Err(format!(
                    "Öffnung {} im Rückbauabschnitt. Zuerst über die Öffnung entscheiden.",
                    v.id
                ));
            }
        }
    }
    if let Some(foot) = b.feet.get(&id).copied() { b.feet.insert(end.id, foot); }
    if let Some(spec) = b.walls.get(&id).cloned() {
        b.walls.insert(end.id, spec);
    }
    d.items.push(end);
    Ok(format!(
        "Wand {id} · {:.2}–{:.2} m entfernen · {:.3} m³ · zwei Reststücke",
        l,
        r,
        (r - l) * w.height * w.thick
    ))
}
// Nur bei eindeutiger geometrischer Zuordnung den ursprünglichen Wandabschnitt
// für die Bilanz partitionieren. Die archivierte Referenz wird nie verändert.
pub(super) fn split_stock(old: &Baseline, new: &Baseline) -> Option<Baseline> {
    let mut partition = None;
    for (ix, f) in old.0.iter().enumerate() {
        let Some(g) = new
            .0
            .get(ix)
            .filter(|g| f.uid == g.uid && (f.z - g.z).abs() < 1e-7)
        else {
            continue;
        };
        let current: BTreeMap<_, _> = g
            .doc
            .items
            .iter()
            .filter(|v| v.kind == Kind::Wall)
            .map(|v| (v.id, v))
            .collect();
        let mut spare = f
            .keys
            .keys()
            .chain(g.keys.keys())
            .copied()
            .max()
            .unwrap_or(0);
        for w in f.doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            let Some(&left) = current.get(&w.id) else {
                continue;
            };
            let aligned =
                |v: &Item| (v.height - w.height).abs() < 1e-7 && (v.thick - w.thick).abs() < 1e-7;
            if f.keys.get(&w.id) != g.keys.get(&w.id)
                || !aligned(left)
                || left.a.dist(w.a) > 1e-7
                || width(left) >= width(w) - 1e-7
            {
                continue;
            }
            let mut candidates = current.values().copied().filter(|v| {
                !f.keys.contains_key(&v.id)
                    && aligned(v)
                    && v.b.dist(w.b) < 1e-7
                    && (width(left) + left.b.dist(v.a) + width(v) - width(w)).abs() < 1e-7
            });
            let Some(right) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some() || left.b.dist(right.a) < 1e-7 {
                continue;
            }
            let r = project(w, right.a);
            if f.doc.items.iter().any(|v| {
                v.host == w.id
                    && project(w, v.a).max(project(w, v.b)) > width(left) + 1e-7
                    && project(w, v.a).min(project(w, v.b)) < r - 1e-7
            }) {
                continue;
            }
            spare = spare.checked_add(1)?;
            let target = &mut partition.get_or_insert_with(|| old.clone()).0[ix];
            for v in &mut target.doc.items {
                if v.id == w.id {
                    v.b = left.b
                }
                if v.host == w.id && project(w, v.a).min(project(w, v.b)) >= r - 1e-7 {
                    v.host = right.id
                }
            }
            target.keys.insert(right.id, g.keys[&right.id].clone());
            target.doc.items.push(right.clone());
            let mut gap = w.clone();
            gap.id = spare;
            gap.a = left.b;
            gap.b = right.a;
            target.keys.insert(spare, format!("teil/{ix}/{}", w.id));
            target.doc.items.push(gap);
        }
    }
    partition
}
fn wing(d: &mut Doc, b: &mut Book, id: u32, at: f64, span: f64, depth: f64) -> R<String> {
    let w = wall(d, id)?;
    let h = b.house.as_ref().ok_or("Geschossbezug fehlt.")?;
    if h.active != h.datum.ground
        || w.b.y <= w.a.y
        || (w.a.x - w.b.x).abs() > 1e-7
        || d.items
            .iter()
            .filter(|i| i.kind == Kind::Wall)
            .any(|i| i.a.x.max(i.b.x) > w.a.x + 1e-7)
        || !(at >= 0.2
            && at + span < width(&w) - 0.15
            && (2.4..=8.).contains(&span)
            && (1.8..=8.).contains(&depth))
    {
        return Err(
            "Für H1 die östliche EG-Außenwand von Nord nach Süd und einen freien Abschnitt wählen."
                .into(),
        );
    }
    let a = w.a + Pt::new(0., at);
    let e = a + Pt::new(0., span);
    let c = a + Pt::new(depth, 0.);
    let f = e + Pt::new(depth, 0.);
    let ring = vec![a, c, f, e];
    if !b.site.covers_roof(&ring) {
        return Err("Anbau liegt außerhalb der Grundstücksgrenze.".into());
    }
    if d.items
        .iter()
        .filter(|i| i.host == id)
        .any(|i| i.a.y.max(i.b.y) > a.y - 0.15 && i.a.y.min(i.b.y) < e.y + 0.15)
    {
        return Err("Öffnung im Anschlussbereich prüfen.".into());
    }
    let height = h.levels[h.active].clear;
    let mut door = kern::opening(d, id, (a + e) * 0.5, Kind::Door, 1.)?;
    door.id = fresh(d, b)?;
    d.items.push(door);
    let mut outer = 0;
    for (p, q) in [(a, c), (c, f), (f, e)] {
        let mut v = w.clone();
        v.id = fresh(d, b)?;
        v.a = p;
        v.b = q;
        v.height = height;
        if p == c {
            outer = v.id
        }
        if let Some(s) = b.walls.get(&id).cloned() {
            b.walls.insert(v.id, s);
        }
        d.items.push(v);
    }
    let mut win = kern::opening(d, outer, (c + f) * 0.5, Kind::Window, 1.4)?;
    win.id = fresh(d, b)?;
    d.items.push(win);
    for (label, z) in [
        ("Anbau · Bodenplatte", 0.),
        ("Anbau · Flachdach", height + 0.22),
    ] {
        let mut v = Body::new(BodyKind::Slab, ring.clone(), b);
        v.z = z;
        v.depth = 0.22;
        v.label = label.into();
        b.volumes.bodies.push(v);
    }
    Ok(format!("Ostanbau {span:.2} × {depth:.2} m · drei Wände, Tür, Fenster, Boden und Flachdach · Gründung und Gelände separat prüfen"))
}
pub(super) struct Review {
    pub d: Doc,
    pub b: Book,
    pub notes: Vec<String>,
    epoch: u64,
    ix: usize,
    uid: String,
}
impl Review {
    pub fn apply(self, p: &mut Plan) -> R<()> {
        p.floor_change_ready()?;
        if self.epoch != p.revision.epoch()
            || self.ix != p.book.index()
            || self.uid != p.book.identity.part("storey", self.ix)
        {
            return Err("Planstand geändert. Erneut prüfen.".into());
        }
        p.commit_identified(self.d, self.b, false)?;
        p.fit = true;
        p.select(None);
        Ok(())
    }
}
pub(super) fn preview(p: &Plan, edits: &[Edit]) -> R<Review> {
    p.floor_change_ready()?;
    if edits.is_empty() || p.book.phases.is_empty() {
        return Err("Bestand und mindestens einen Eingriff wählen.".into());
    }
    let mut d = p.doc.clone();
    let mut b = p.book.clone();
    let mut notes = vec![];
    for e in edits {
        let msg = match *e {
            Edit::Cut(id, l, r) => partial(&mut d, &mut b, id, l, r)?,
            Edit::Wing(id, at, span, depth) => wing(&mut d, &mut b, id, at, span, depth)?,
            Edit::Move(id, dx, dy) => {
                let from = d
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .ok_or("Bauteil fehlt.")?
                    .a;
                d = kern::apply(&d, &[kern::Op::Move { id, dx, dy }])?;
                let to = d
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .ok_or("Bauteil fehlt.")?
                    .a;
                if (from + Pt::new(dx, dy)).dist(to) > 1e-6 {
                    return Err("Versatz außerhalb der Wandachse oder des freien Bereichs.".into());
                }
                format!("Nr. {id} versetzen · ΔX {dx:.2} m, ΔY {dy:.2} m")
            }
            Edit::Open(id, at, size) => {
                let w = wall(&d, id)?;
                if !(0.3..=4.).contains(&size)
                    || !(size * 0.5..=width(&w) - size * 0.5).contains(&at)
                {
                    return Err("Türposition und Breite prüfen.".into());
                }
                let mut door = kern::opening(
                    &d,
                    id,
                    w.a + (w.b - w.a) * (at / width(&w)),
                    Kind::Door,
                    size,
                )?;
                door.id = fresh(&d, &b)?;
                d.items.push(door);
                format!("Tür in Wand {id} · Mitte {at:.2} m · Breite {size:.2} m")
            }
            Edit::Replace(id, t) => {
                let mut w = wall(&d, id)?;
                let old = w.thick;
                w.thick = t;
                if b.walls.contains_key(&id) {
                    return Err("Wand mit Schichtaufbau im Detailwerkzeug ersetzen.".into());
                }
                d = kern::apply(&d, &[kern::Op::Set { item: w }])?;
                format!(
                    "Wand {id} ersetzen · {:.0} → {:.0} mm",
                    old * 1000.,
                    t * 1000.
                )
            }
            Edit::Keep(id) => {
                let f = b
                    .phases
                    .0
                    .get(b.index())
                    .ok_or("Geschoss im Bestand fehlt.")?;
                let i = f
                    .doc
                    .items
                    .iter()
                    .find(|v| v.id == id)
                    .ok_or("Objekt im Bestand fehlt.")?
                    .clone();
                if d.items.iter().any(|v| v.id == id) {
                    if f.keys.get(&id) != Some(&b.identity.key(&format!("item/{id}"))) {
                        return Err("Lokale Nummer neu vergeben.".into());
                    }
                    if i.kind == Kind::Wall {
                        let live = Baseline::read(&d, &b);
                        if let Some(split) = split_stock(&b.phases, &live) {
                            let ix = b.index();
                            let part = &split.0[ix];
                            if let Some(gap) =
                                part.doc.items.iter().find(|v| {
                                    part.keys.get(&v.id) == Some(&format!("teil/{ix}/{id}"))
                                })
                            {
                                let right = part
                                    .doc
                                    .items
                                    .iter()
                                    .find(|v| v.kind == Kind::Wall && v.a == gap.b && v.b == i.b)
                                    .ok_or("Reststück prüfen.")?
                                    .id;
                                if b.feet.get(&right) != b.feet.get(&id) || b.walls.get(&right) != b.walls.get(&id) {
                                    return Err("Reststück hat einen eigenen Wandaufbau.".into());
                                }
                                // Erst die gesamte Achse wiederherstellen, dann Öffnungen umhängen.
                                *d.items
                                    .iter_mut()
                                    .find(|v| v.id == id)
                                    .ok_or("Wand fehlt.")? = i.clone();
                                d.items.retain(|v| v.id != right);
                                for child in d.items.iter_mut().filter(|v| v.host == right) {
                                    child.host = id
                                }
                                b.feet.remove(&right);
                                b.walls.remove(&right);
                            }
                        }
                    }
                    d = kern::apply(&d, &[kern::Op::Set { item: i }])?;
                } else {
                    d.items.push(i);
                    for child in f.doc.items.iter().filter(|i| i.host == id) {
                        d.items.push(child.clone());
                    }
                }
                format!("Nr. {id} auf Bestandsgeometrie zurückführen")
            }
        };
        notes.push(msg);
    }
    kern::validate(&d)?;
    crate::bindungen::follow(&p.doc, &p.book, &mut d, &mut b)?;
    crate::identitaet::reconcile(&p.doc, &p.book, &d, &mut b);
    for edit in edits {
        if let Edit::Keep(id) = *edit {
            let f = &b.phases.0[b.index()];
            for v in f.doc.items.iter().filter(|i| i.id == id || i.host == id) {
                if d.items.iter().any(|i| i.id == v.id) && !p.doc.items.iter().any(|i| i.id == v.id)
                {
                    b.identity
                        .journal_slots()
                        .insert(format!("item/{}", v.id), f.keys[&v.id].clone());
                }
            }
        }
    }
    b.sync(&d);
    b = Plan::checked_identified(&p.doc, &p.book, &d, b)?;
    crate::detail::validate_geometry_edit(&d, &b)?;
    crate::modellkern::BuildingModel::new(&d, &b)?;
    let ix = p.book.index();
    Ok(Review {
        d,
        b,
        notes,
        epoch: p.revision.epoch(),
        ix,
        uid: p.book.identity.part("storey", ix),
    })
}
