//! Geschossübergreifende Einrichtung. Ein gemeinsamer Änderungsstand ohne
//! sichtbaren Wechsel des aktiven Grundrisses oder der Auswahl.
use super::*;
use crate::{kern::Item, treppe::Stair};

pub(super) fn place(
    r: &Space,
    piece: &mut Piece,
    d: &Doc,
    b: &Book,
    items: &[Piece],
    grid: Option<&wege::Grid>,
) -> bool {
    let Some(grid) = grid else {
        return r.place(piece, d, b, items);
    };
    let mut list = items
        .iter()
        .filter(|v| v.level == piece.level && r.contains(v.centre))
        .cloned()
        .collect::<Vec<_>>();
    let prior = grid.trace(r, &list);
    let mut seen = Vec::new();
    for seed in 0..=r.room.punkte.len().min(12) * 4 {
        if !r.arrange(piece, d, b, items, seed) {
            break;
        }
        if seen.contains(&(piece.centre, piece.angle)) {
            continue;
        }
        seen.push((piece.centre, piece.angle));
        list.push(piece.clone());
        let next = grid.trace(r, &list);
        list.pop();
        if next.blocked.iter().all(|(p, name)| {
            prior
                .blocked
                .iter()
                .any(|(q, was)| p.dist(*q) < 1e-6 && name == was)
        }) {
            return true;
        }
    }
    false
}

// In engen Räumen hängen Couchtisch, Sitzplatz und Essgruppe voneinander ab.
// Nur erreichbare Teilanordnungen weiterverfolgen. Budget pro Raum begrenzen.
struct Seating<'a> {
    room: &'a Space,
    doc: &'a Doc,
    book: &'a Book,
    grid: &'a wege::Grid,
    start: usize,
    budget: usize,
}
impl Seating<'_> {
    fn fit(&mut self, rest: &[Piece], all: &mut Vec<Piece>) -> bool {
        let Some((first, tail)) = rest.split_first() else {
            return true;
        };
        let mut f = first.clone();
        let [w, depth, _] = f.size;
        let mut options = Vec::new();
        if f.family == Coffee {
            let seat = &all[self.start];
            let u = seat.axis();
            for gap in [0.42, 0.78] {
                for shift in [0., -0.35, 0.35, -0.65, 0.65] {
                    options.push((
                        seat.centre
                            + normal(u) * ((depth + seat.size[1]) * 0.5 + gap)
                            + u * (shift * seat.size[0]),
                        u,
                    ));
                }
            }
        } else {
            let poly = &self.room.room.punkte;
            let sign = edges(poly)
                .map(|(a, b)| a.x * b.y - b.x * a.y)
                .sum::<f64>()
                .signum();
            for (a, b) in edges(poly) {
                let len = a.dist(b);
                if len < w + 0.04 {
                    continue;
                }
                let u = (b - a) * (sign / len);
                let span = (len - w) * 0.5 - 0.02;
                let offsets: &[f64] = if f.family == Dining {
                    &[0.4, 0.7, 0.2, 1.0, 1.4]
                } else {
                    &[0.02]
                };
                for off in offsets {
                    for t in [-1., 1., 0., -0.5, 0.5, -0.75, 0.75, -0.25, 0.25] {
                        options.push((
                            (a + b) * 0.5 + u * (span * t) + normal(u) * (depth * 0.5 + off),
                            u,
                        ));
                    }
                }
            }
        }
        for (c, u) in options {
            if self.budget == 0 {
                return false;
            }
            f.centre = c;
            f.angle = u.y.atan2(u.x);
            if !self.room.fits(&f, self.doc, self.book, all, true) {
                continue;
            }
            self.budget -= 1;
            all.push(f.clone());
            if self
                .grid
                .trace(self.room, &all[self.start..])
                .blocked
                .is_empty()
                && self.fit(tail, all)
            {
                return true;
            }
            all.pop();
        }
        false
    }
}

/// Ganze Räume optimieren, ohne bestehende Möbel zu verändern.
pub(super) fn arrange_room(
    r: &Space,
    d: &Doc,
    b: &Book,
    items: &[Piece],
    program: &[Family],
    level: &str,
    grid: &wege::Grid,
) -> Result<(Vec<Piece>, Vec<String>), String> {
    let mut defaults = Vec::new();
    for &family in program {
        let mut f = Piece::new(family, level.into());
        f.use_default_asset();
        if family == Kitchen {
            werkstatt::Design::line().install(&mut f)?;
        }
        f.offset = r.info.offset;
        f.automatic = true;
        defaults.push(f);
    }
    let mut best = (
        vec![],
        defaults
            .iter()
            .map(|f| f.name().to_owned())
            .collect::<Vec<_>>(),
    );
    let base = grid.trace(r, &[]);
    let mut all = items.to_vec();
    for compact in [false, true] {
        for seed in 0..=16 {
            let mut order = defaults.clone();
            if seed % 3 == 1 {
                order.sort_by_key(|f| match f.family {
                    Dining | Wardrobe | Shower => 0,
                    Bed | Single | Sofa | Kitchen => 1,
                    _ => 2,
                });
            } else if seed % 3 == 2 {
                order.sort_by_key(|f| match f.family {
                    Sofa | Bed | Single | Kitchen => 0,
                    Desk | Dining | Night | Coffee => 2,
                    _ => 1,
                });
            }
            all.truncate(items.len());
            let mut omitted = Vec::new();
            for (j, mut f) in order.into_iter().enumerate() {
                if compact {
                    let limit = match f.family {
                        Dining => Some([1.35, 1.65, 0.87]),
                        Desk => Some([1.10, 1.15, 0.9]),
                        Coffee => Some([0.75, 0.45, 0.4]),
                        Shelf => Some([0.8, 0.30, 1.9]),
                        _ => f.family.compact(2),
                    };
                    if let Some(limit) = limit {
                        for (v, max) in f.size.iter_mut().zip(limit) {
                            *v = v.min(max)
                        }
                    }
                }
                let bias = if seed == 0 { 0 } else { seed + j % 3 };
                if r.arrange(&mut f, d, b, &all, bias) {
                    all.push(f)
                } else {
                    omitted.push(f.name().to_owned())
                }
            }
            let trial = &all[items.len()..];
            if trial.len() <= best.0.len() {
                continue;
            }
            let paths = grid.trace(r, trial);
            if paths.blocked.iter().any(|(p, label)| {
                !base
                    .blocked
                    .iter()
                    .any(|(q, was)| p.dist(*q) < 1e-6 && label == was)
            }) {
                continue;
            }
            best = (trial.to_vec(), omitted);
            if best.1.is_empty() {
                return Ok(best);
            }
        }
    }
    if program.contains(&Coffee) && program.iter().any(|k| matches!(k, Sofa | Chair)) {
        all.truncate(items.len());
        let mut group = defaults.clone();
        let sofa = program.contains(&Sofa);
        group.sort_by_key(|f| match f.family {
            Sofa => 0,
            Chair if !sofa => 0,
            Coffee => 1,
            Dining => 2,
            Chair => 3,
            _ => 4,
        });
        for f in &mut group {
            let dims = match f.family {
                Sofa => [1.88, 0.84],
                Chair => [0.75, 0.76],
                Coffee => [0.72, 0.42],
                Dining => [1.35, 1.65],
                Shelf => [0.8, 0.30],
                _ => continue,
            };
            for (v, limit) in f.size.iter_mut().zip(dims) {
                *v = v.min(limit)
            }
        }
        let mut plan = Seating {
            room: r,
            doc: d,
            book: b,
            grid,
            start: items.len(),
            budget: 450,
        };
        if plan.fit(&group, &mut all) {
            return Ok((all.split_off(items.len()), vec![]));
        }
    }
    all.truncate(items.len());
    let mut omitted = Vec::new();
    for mut f in defaults {
        if place(r, &mut f, d, b, &all, Some(grid)) {
            all.push(f)
        } else {
            omitted.push(f.name().to_owned())
        }
    }
    if omitted.len() < best.1.len() {
        best = (all.split_off(items.len()), omitted)
    }
    Ok(best)
}

impl Plan {
    pub(crate) fn furnish_kitchen(&mut self, key: &str) -> Result<(), String> {
        self.furnish(Some(key), Use::Kitchen, false).map(|_| ())
    }
    pub(crate) fn furnish_house(&mut self, it: bool) -> Result<String, String> {
        if self.proposal.is_some()
            || self.drag.is_some()
            || self.anchor.is_some()
            || self.group_active()
            || self.section.panes.placing()
        {
            return Err("Zeichenschritt zuerst beenden.".into());
        }
        let (mut d, mut b) = (self.doc.clone(), self.book.clone());
        let count = b.house.as_ref().map_or(1, |h| h.levels.len());
        let mut items = b.volumes.furniture.clone();
        let mut reports = Vec::new();
        for ix in 0..count {
            if let Some(h) = b.house.as_mut() {
                h.switch(&mut d, ix)
            }
            let name = b.level_name(ix);
            let report = Self::plan_furniture(&d, &b, &mut items, None, Use::Auto, it, true)?;
            reports.push(format!("{name} · {report}"));
        }
        self.set_pieces(items)?;
        Ok(reports.join("\n"))
    }

    pub(crate) fn furnished_house_case(&mut self) -> Result<(), String> {
        self.room_design_case()?;
        let mut b = self.book.clone();
        let wall = self
            .doc
            .items
            .iter()
            .find(|i| i.kind == Kind::Wall && i.id == 9)
            .ok_or("H1 · Küchenwand fehlt.")?;
        let wall_id = wall.id;
        let right = wall.a.x - 1.55;
        let y = wall.a.y.max(wall.b.y) - 0.97;
        let h = b.house.as_mut().ok_or("H1 · Geschosse fehlen.")?;
        if h.levels.len() != 3 || !h.stairs.is_empty() {
            return Err("H1 · Drei Ebenen ohne vorhandene Treppe erwartet.".into());
        }
        for lower in [0, 1] {
            let mut s = Stair {
                lower,
                nr: 0,
                start: Pt::new(right - 4.32, y),
                end: Pt::new(right, y),
                width: 1.0,
                rises: 17,
                covered: 0,
                margin: 0.04,
                art: Default::default(),
            };
            s.optimize(h, 2.10)?;
            for (ix, upper) in [(lower, false), (lower + 1, true)] {
                let (lo, hi) = s.landing(upper);
                crate::platte::loch_ok(&h.levels[ix].plate.outline, lo, hi)?;
                if h.doc(&self.doc, ix).items.iter().any(|i| {
                    matches!(i.kind, Kind::Wall | Kind::Door)
                        && (crate::treppe::hits(i, (lo, hi))
                            || i.kind == Kind::Door
                                && crate::treppe::hits(
                                    &Item {
                                        b: i.leaf(),
                                        ..i.clone()
                                    },
                                    (lo, hi),
                                ))
                }) {
                    return Err(format!("H1 · Treppenzugang im {} blockiert.", h.name(ix)));
                }
            }
            h.set_stair(lower, Some(s));
        }
        h.check(&self.doc)?;
        b.rooms = crate::raumdaten::RoomBook::h1_levels(&self.doc, &b)?;
        self.try_commit_all(self.doc.clone(), b, false)?;
        let kitchen = spaces(&self.doc, &self.book)
            .into_iter()
            .find(|r| r.info.name == "Küche")
            .ok_or("H1 · Raum Küche fehlt.")?;
        self.setup_kitchen_wall(Some(&kitchen.key))?;
        let report = self.kitchen_door(900)?;
        let door = self
            .doc
            .items
            .iter()
            .find(|o| o.kind == Kind::Door && o.host == wall_id)
            .ok_or("Küchentür fehlt.")?
            .clone();
        self.section_at(&door);
        self.select(None);
        let mut b = self.book.clone();
        let link = crate::querschnitt::Link::stair(&b, 1);
        let axis = link
            .axis(&self.doc, &b)
            .ok_or("H1 · Treppenschnitt fehlt.")?;
        b.section_lines.insert("Treppenhaus".into(), axis);
        b.section_links.insert("Treppenhaus".into(), link);
        self.try_commit_all(self.doc.clone(), b, false)?;
        let levels = self.furnish_house(false)?;
        self.note(format!("{levels}\n{report}"), false);
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn audit_house(p: &Plan) -> Result<(), String> {
    let b = &p.book;
    let h = b.house.as_ref().unwrap();
    assert_eq!(h.stairs.len(), 2);
    h.check(&p.doc)?;
    crate::querschnitt::check_links(&p.doc, b)?;
    assert!(b.section_lines.contains_key("Treppenhaus"));
    let mut plan = p.doc.clone();
    let mut next = b.clone();
    for ix in 0..3 {
        next.house.as_mut().unwrap().switch(&mut plan, ix);
        assert_eq!(next.rooms.named_rooms().filter(|v| v.0 == ix).count(), 6);
        let areas = spaces(&plan, &next);
        let mut count = 0;
        for room in &areas {
            let items = next
                .volumes
                .furniture
                .iter()
                .filter(|f| f.ix(&next) == Some(ix) && room.contains(f.centre))
                .cloned()
                .collect::<Vec<_>>();
            count += items.len();
            let paths = wege::Grid::new(room, &plan, &next, 60)?.trace(room, &items);
            println!(
                "{ix} {} · {} · {:?}",
                room.title(),
                items.len(),
                paths.blocked
            );
            assert!(paths.blocked.is_empty(), "{:?}", paths.blocked);
        }
        assert!(count >= 6);
        assert_eq!(
            count,
            next.volumes
                .furniture
                .iter()
                .filter(|f| f.ix(&next) == Some(ix))
                .count()
        );
    }
    Ok(())
}
