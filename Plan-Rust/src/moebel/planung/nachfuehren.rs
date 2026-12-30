//! Möbel bleiben bei der Wandbearbeitung im bisherigen Raum. Eine Änderung
//! liefert einen Vorschlag ohne Seiteneffekte für Typvorschau, CAD und Gespräch.
use super::{wege::Grid, *};
use std::collections::BTreeMap;

#[derive(Default, Clone)]
pub(crate) struct Reflow {
    pub moves: Vec<(Piece, Piece)>,
    pub blocked: Vec<(Piece, String)>,
}
impl Reflow {
    pub(crate) fn follow_fridges(&self,d:&Doc,b:&mut Book,ix:usize)->Result<String,String>{
        if !self.moves.iter().any(|(_,f)|f.family==Fridge){return Ok(String::new())}
        let mut network=b.network.clone();
        let mut report=String::new();
        at_level(d,b,ix,|plan,level|->Result<(),String>{
            for (_,f) in self.moves.iter().filter(|(_,f)|f.family==Fridge){
                if network.fridge_point(&f.id,ix)?.is_none(){continue}
                let room=spaces(plan,level).into_iter().find(|r|r.contains(f.centre))
                    .ok_or("Kühlschrank ohne eindeutigen Raum.")?;
                report.push_str(&network.fridge_supply(plan,level,f,&room.room.punkte)?);
            }
            Ok(())
        })?;
        b.network=network;
        Ok(report)
    }
    pub fn merge(&mut self, mut other: Self) {
        self.moves.append(&mut other.moves);
        self.blocked.append(&mut other.blocked);
    }
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.blocked.is_empty()
    }
    pub fn services(&self) -> bool {
        self.moves.iter().any(|(f, _)| {
            matches!(
                f.family,
                Kitchen | Fridge | Basin | Toilet | Shower | Washer
            )
        })
    }
    pub fn hold(&mut self) {
        self.blocked.extend(
            self.moves
                .drain(..)
                .map(|(f, _)| (f, "Mitführen ausgeschaltet".into())),
        );
    }
    pub fn describe(&self) -> String {
        let mut lines: Vec<String> = self
            .moves
            .iter()
            .map(|(a, b)| {
                format!(
                    "{} · {:.1} cm · {:.2} / {:.2} → {:.2} / {:.2} m",
                    a.name(),
                    a.centre.dist(b.centre) * 100.,
                    a.centre.x,
                    a.centre.y,
                    b.centre.x,
                    b.centre.y
                )
            })
            .collect();
        if !self.blocked.is_empty() {
            lines.push(self.obstacles());
        }
        if self.services() {
            lines.push("Anschlüsse vor Ort und im Fachmodell prüfen.".into());
        }
        lines.join("\n")
    }
    pub fn obstacles(&self) -> String {
        self.blocked
            .iter()
            .map(|(a, s)| {
                format!(
                    "{} bei {:.2} / {:.2} m · {s}",
                    a.name(),
                    a.centre.x,
                    a.centre.y
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn spoken(&self, it: bool) -> String {
        let mut reply = match (self.moves.len(), it) {
            (0, _) => String::new(),
            (1, true) => " Ho spostato un mobile.".into(),
            (1, false) => " Ein Möbelstück wurde mitverschoben.".into(),
            (n, true) => format!(" Ho spostato {n} mobili."),
            (n, false) => format!(" {n} Möbelstücke wurden mitverschoben."),
        };
        if self.services() {
            reply.push_str(if it {
                " Verificare gli allacciamenti."
            } else {
                " Anschlüsse prüfen."
            });
        }
        reply
    }
    pub fn summary(&self, it: bool) -> String {
        let n = self.moves.len();
        let k = self.blocked.len();
        let mut label = if it {
            format!("Arredi spostati · {n} · posizioni da verificare · {k}")
        } else {
            format!("{n} Möbel verschoben · {k} Stellplätze offen")
        };
        if self.services() {
            label.push_str(if it {
                " · Verificare gli allacciamenti"
            } else {
                " · Anschlüsse prüfen"
            });
        }
        label
    }
    // Nur einzelne Objekte ersetzen. Arbeit in anderen Geschossen bleibt erhalten.
    pub fn apply(&self, b: &mut Book, undo: bool) -> Result<(), String> {
        let mut edits = Vec::new();
        for (before, after) in &self.moves {
            let (old, new) = if undo {
                (after, before)
            } else {
                (before, after)
            };
            let index = b
                .volumes
                .furniture
                .iter()
                .position(|v| v.id == old.id && v == old && v.automatic)
                .ok_or_else(|| {
                    format!(
                        "{} wurde inzwischen bearbeitet. Wand und Möbel bleiben unverändert.",
                        old.name()
                    )
                })?;
            edits.push((index, new));
        }
        if !edits.is_empty() {
            let mut neu = b.volumes.furniture.clone();
            for (index, f) in edits {
                neu[index] = f.clone();
            }
            crate::moebel::sanitaer::anschluesse(b, &neu)?;
            b.volumes.furniture = neu;
        }
        Ok(())
    }
    pub fn restore(&self, d: &Doc, b: &mut Book, ix: usize) -> Result<(), String> {
        if self.moves.is_empty() {
            return Ok(());
        }
        self.apply(b, true)?;
        at_level(d, b, ix, |doc, book| {
            let rooms = spaces(doc, book);
            for (f, _) in &self.moves {
                if !rooms.iter().any(|r| {
                    (r.info.offset - f.offset).abs() < 0.001
                        && r.fits(f, doc, book, &book.volumes.furniture, false)
                }) {
                    return Err(format!(
                        "{} · Alter Stellplatz nicht mehr frei. Keine Rücknahme.",
                        f.name()
                    ));
                }
            }
            Ok(())
        })
    }
}
fn at_level<T>(d: &Doc, b: &Book, ix: usize, run: impl FnOnce(&Doc, &Book) -> T) -> T {
    if b.index() == ix {
        return run(d, b);
    }
    let (mut doc, mut book) = (d.clone(), b.clone());
    if let Some(h) = book.house.as_mut() {
        h.switch(&mut doc, ix)
    }
    run(&doc, &book)
}
pub(crate) fn follow(d: &Doc, b: &Book, next: &Doc, out: &Book, ix: usize) -> Reflow {
    if b.volumes.furniture.is_empty() {
        return Reflow::default();
    }
    let level = b.identity.part("storey", ix);
    if !b.volumes.furniture.iter().any(|f| f.level == level) {
        return Reflow::default();
    }
    at_level(d, b, ix, |d, b| {
        at_level(next, out, ix, |next, out| {
            let relevant =
                |i: &&crate::kern::Item| matches!(i.kind, Kind::Wall | Kind::Door | Kind::Window);
            if d.items
                .iter()
                .filter(relevant)
                .eq(next.items.iter().filter(relevant))
            {
                return Reflow::default();
            }
            assess(Some((d, b)), next, out, None)
        })
    })
}
pub(in crate::moebel) fn repair(d: &Doc, b: &Book, key: Option<&str>) -> Reflow {
    assess(None, d, b, key)
}
// Die automatische Planung lässt hinter einer Küchenzeile 20 mm Luft.
// Nur eindeutige Rückwände mit unveränderter Richtung und Stärke binden.
fn kitchen_shift(f: &Piece, old: &Doc, next: &Doc) -> Option<Pt> {
    if !f.automatic || !matches!(f.family, Kitchen | Fridge) {
        return None;
    }
    let u = f.axis();
    let n = normal(u);
    let mut walls = old.items.iter().filter(|w| {
        if w.kind != Kind::Wall || dot(w.b - w.a, n).abs() > 1e-6 {
            return false;
        }
        let a = dot(w.a - f.centre, u);
        let b = dot(w.b - f.centre, u);
        let gap = dot(f.centre - w.a, n) - (f.size[1] + w.thick) * 0.5;
        (gap - 0.02).abs() < 0.001 && a.min(b) <= -f.size[0] * 0.5 && a.max(b) >= f.size[0] * 0.5
    });
    let wall = walls.next()?;
    if walls.next().is_some() {
        return None;
    }
    let new = next
        .items
        .iter()
        .find(|i| i.id == wall.id && i.kind == Kind::Wall)?;
    let delta = new.a - wall.a;
    let distance = dot(delta, n);
    if delta.dist(new.b - wall.b) > 1e-6
        || dot(delta, u).abs() > 1e-6
        || (new.thick - wall.thick).abs() > 1e-6
        || !(0.001..=1.2).contains(&distance.abs())
    {
        return None;
    }
    Some(n * distance)
}

fn assess(before: Option<(&Doc, &Book)>, d: &Doc, b: &Book, key: Option<&str>) -> Reflow {
    let mut result = Reflow::default();
    let rooms = spaces(d, b);
    let mut problems = conflicts(d, b, &rooms);
    let mut attached = BTreeMap::new();
    if let Some((old, _)) = before {
        for (i, f) in b.volumes.furniture.iter().enumerate() {
            if f.ix(b) != Some(b.index()) {
                continue;
            }
            if let Some(step) = kitchen_shift(f, old, d) {
                attached.insert(i, step);
                if !problems.iter().any(|other| other.id == f.id) {
                    problems.push(f);
                }
            }
        }
    }
    if problems.is_empty() {
        return result;
    }
    let (old_doc, old_book) = before.unwrap_or((d, b));
    let old_rooms = spaces(old_doc, old_book);
    let items = &b.volumes.furniture;
    let mut work = BTreeMap::<usize, Vec<usize>>::new();
    for piece in problems {
        let Some(k) = items.iter().position(|p| p.id == piece.id) else {
            continue;
        };
        let Some(old) = old_rooms
            .iter()
            .position(|s| s.contains(piece.centre) && (s.info.offset - piece.offset).abs() < 0.001)
        else {
            if before.is_none() && key.is_none() {
                result
                    .blocked
                    .push((piece.clone(), "Raumzuordnung offen".into()))
            }
            continue;
        };
        let room = &old_rooms[old];
        if key.is_some_and(|id| id != room.key) {
            continue;
        }
        if before.is_some()
            && !room.fits(piece, old_doc, old_book, &old_book.volumes.furniture, false)
        {
            continue;
        }
        if !piece.automatic {
            result
                .blocked
                .push((piece.clone(), "Position fixiert".into()));
            continue;
        }
        work.entry(old).or_default().push(k);
    }
    let mut placed = items.clone();
    for (old, indices) in work {
        let origin = &old_rooms[old];
        let room = rooms.iter().find(|s| {
            s.key == origin.key
                && s.room.waende == origin.room.waende
                && (s.info.offset - origin.info.offset).abs() < 0.001
        });
        let outcome = match room {
            Some(room) => relocate(
                (origin, old_doc, old_book),
                (room, d, b),
                &placed,
                &indices,
                &attached,
            ),
            None => Err("Raumgrenze neu zuordnen".into()),
        };
        match outcome {
            Ok(values) => {
                for (k, new) in indices.into_iter().zip(values) {
                    result.moves.push((items[k].clone(), new.clone()));
                    placed[k] = new;
                }
            }
            Err(msg) => {
                for k in indices {
                    result.blocked.push((items[k].clone(), msg.clone()));
                }
            }
        }
    }
    result
}

// Versatz in Möbelachsen und senkrecht zu den betroffenen Raumkanten.
// Größere Entwurfsänderungen bleiben dem expliziten Variantenvergleich vorbehalten.
fn shifts(f: &Piece, s: &Space) -> Vec<Pt> {
    let u = f.axis();
    let mut dirs = vec![u, normal(u)];
    for (a, b) in edges(&s.room.punkte) {
        if dirs.len() >= 8 {
            break;
        }
        if a.dist(b) < 1e-8 {
            continue;
        }
        let n = normal((b - a) * (1. / a.dist(b)));
        if dirs.iter().all(|v| dot(*v, n).abs() < 0.9999) {
            dirs.push(n)
        }
    }
    // Bei zwei gleichzeitig betroffenen Wänden aus der Ecke herausrücken.
    // Auch für schiefe Wände die Winkelhalbierenden beider Sektoren prüfen.
    let axes = dirs.len();
    for i in 0..axes {
        for j in i + 1..axes {
            for sign in [1., -1.] {
                let v = dirs[i] + dirs[j] * sign;
                let len = dot(v, v).sqrt();
                if len > 1e-6 && dirs.len() < 16 {
                    let n = v * (1. / len);
                    if dirs.iter().all(|v| dot(*v, n).abs() < 0.9999) {
                        dirs.push(n)
                    }
                }
            }
        }
    }
    let mut steps = Vec::new();
    for cm in (1..=20)
        .chain((22..=60).step_by(2))
        .chain((65..=120).step_by(5))
    {
        for &v in &dirs {
            for sign in [1., -1.] {
                steps.push(v * (cm as f64 * sign / 100.))
            }
        }
    }
    steps
}
type Room<'a> = (&'a Space, &'a Doc, &'a Book);
fn relocate(
    (source, old_doc, old_book): Room,
    (room, d, b): Room,
    items: &[Piece],
    indices: &[usize],
    attached: &BTreeMap<usize, Pt>,
) -> Result<Vec<Piece>, String> {
    let level = b.identity.part("storey", b.index());
    let occupants: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, f)| f.level == level && source.contains(f.centre))
        .map(|(i, _)| i)
        .collect();
    if occupants.len() > 128
        || indices.len() > 16
        || d.items.len().saturating_mul(indices.len()) > 32000
    {
        return Err("Raum einzeln prüfen".into());
    }
    let list = |values: &[Piece]| {
        occupants
            .iter()
            .map(|&i| values[i].clone())
            .collect::<Vec<_>>()
    };
    let original = list(items);
    let before = Grid::new(source, old_doc, old_book, 60)?.trace(source, &original);
    let grid = Grid::new(room, d, b, 60)?;
    let allowed = |values: &[Piece]| {
        let after = grid.trace(room, &list(values));
        after
            .blocked
            .iter()
            .all(|(_, name)| before.blocked.iter().any(|(_, old)| old == name))
    };
    let mut positions = items.to_vec();
    let bound = indices.iter().any(|i| attached.contains_key(i));
    if bound {
        for &i in indices {
            if let Some(step) = attached.get(&i) {
                positions[i].centre = items[i].centre + *step;
            }
        }
        if indices
            .iter()
            .all(|&i| room.fits(&positions[i], d, b, &positions, true))
            && allowed(&positions)
        {
            return Ok(indices.iter().map(|&i| positions[i].clone()).collect());
        }
        if indices.iter().all(|i| attached.contains_key(i)) {
            if let [a, z] = indices {
                let (k, f) = if items[*a].family == Kitchen { (*a,*z) } else { (*z,*a) };
                if items[k].family == Kitchen && items[f].family == Fridge
                    && attached[&k].dist(attached[&f]) < 1e-6
                    && kuechenwand::slide_pair((old_doc,old_book), (room,d,b),
                        &items[k], &mut positions, (k,f), allowed)
                {
                    return Ok(indices.iter().map(|&i| positions[i].clone()).collect());
                }
            }
            // Bei einem einzelnen Gerät die Rückfuge halten und entlang
            // der Wand nach dem nächstgelegenen freien Zugang suchen.
            if let [i] = indices {
                if items[*i].family == Fridge {
                    let at = positions[*i].centre;
                    let axis = items[*i].axis();
                    let mut paths = 0;
                    for cm in 1..=120 {
                        for sign in [-1.,1.] {
                            positions[*i].centre = at + axis * (cm as f64 * sign / 100.);
                            if room.fits(&positions[*i],d,b,&positions,true) {
                                if allowed(&positions) {
                                    return Ok(vec![positions[*i].clone()]);
                                }
                                paths += 1;
                            }
                        }
                        if paths >= 12 { break; }
                    }
                }
            }
            return Err("Wandversatz der Küche prüfen. Stellplatz oder Zugang blockiert.".into());
        }
    }
    let mut checks = 0;
    let free = indices
        .iter()
        .copied()
        .filter(|i| !attached.contains_key(i))
        .collect::<Vec<_>>();
    for step in shifts(&items[free[0]], room) {
        for &i in &free {
            positions[i].centre = items[i].centre + step;
        }
        if !indices
            .iter()
            .all(|&i| room.fits(&positions[i], d, b, &positions, true))
        {
            continue;
        }
        if allowed(&positions) {
            return Ok(indices.iter().map(|&i| positions[i].clone()).collect());
        }
        checks += 1;
        if checks >= 6 {
            break;
        }
    }
    if !bound && indices.len() > 1 {
        // Verschiedene Seiten einer Ecke können unterschiedliche Richtungen benötigen.
        for reverse in [false, true] {
            let mut placed: Vec<Piece> = items
                .iter()
                .enumerate()
                .filter(|(i, _)| !indices.contains(i))
                .map(|(_, f)| f.clone())
                .collect();
            let mut order = indices.to_vec();
            if reverse {
                order.reverse();
            }
            for i in order {
                let mut f = items[i].clone();
                if !shifts(&f, room).into_iter().any(|step| {
                    f.centre = items[i].centre + step;
                    room.fits(&f, d, b, &placed, true)
                }) {
                    break;
                }
                positions[i] = f.clone();
                placed.push(f);
            }
            if placed.len() == items.len() && allowed(&positions) {
                return Ok(indices.iter().map(|&i| positions[i].clone()).collect());
            }
        }
    }
    Err("Kein passender Versatz mit freiem Zugang".into())
}
