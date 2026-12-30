//! Türzugänge und zusammenhängende Bewegungsfläche im lichten Raum.
//! Gemeinsame Rasterbasis für alle Varianten. Abstände und Punkte in Metern.
use super::*;
use std::collections::VecDeque;
const STEP: f64 = 0.05;
const NONE: usize = usize::MAX;

#[derive(Default, Clone)]
pub(in crate::moebel) struct Paths {
    pub lines: Vec<Vec<Pt>>,
    pub blocked: Vec<(Pt, String)>,
    pub cells: usize,
    pub length: f64,
    pub doors: usize,
}
impl Paths {
    pub fn merge(&mut self, mut other: Paths) {
        self.lines.append(&mut other.lines);
        self.blocked.append(&mut other.blocked);
        self.length += other.length;
        self.cells += other.cells;
        self.doors += other.doors;
    }
    pub fn area(&self) -> f64 {
        self.cells as f64 * STEP * STEP
    }
}
impl Box2 {
    pub(super) fn distance2(self, p: Pt) -> f64 {
        let d = p - self.c;
        let x = (dot(d, self.u).abs() - self.w).max(0.);
        let y = (dot(d, normal(self.u)).abs() - self.d).max(0.);
        x * x + y * y
    }
}
mod gebaeudewege;
pub(in crate::moebel) use gebaeudewege::pruefen;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Durchgang {
    Tuer(usize, u32),
    Treppe(crate::treppe::Kennung),
}
struct Entry {
    durchgang: Durchgang,
    centre: Pt,
    next: Option<usize>,
    label: String,
}
pub(super) struct Grid {
    points: Vec<Pt>,
    columns: usize,
    entries: Vec<Entry>,
    doors: usize,
    clear2: f64,
    radius: f64,
    middle: Pt,
}
impl Grid {
    pub fn new(s: &Space, d: &Doc, b: &Book, width: u16) -> Result<Self, String> {
        let poly = &s.room.punkte;
        let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in poly {
            lo.x = lo.x.min(p.x);
            lo.y = lo.y.min(p.y);
            hi.x = hi.x.max(p.x);
            hi.y = hi.y.max(p.y)
        }
        let columns = ((hi.x - lo.x) / STEP).ceil() as usize;
        let rows = ((hi.y - lo.y) / STEP).ceil() as usize;
        let n = columns.saturating_mul(rows);
        if n == 0 || n > 160000 || n.saturating_mul(poly.len()) > 2_000_000 {
            return Err(format!(
                "{} · Für die Wegeprüfung einen kleineren Raum wählen.",
                s.title()
            ));
        }
        let radius = width as f64 / 200.;
        // Auch die Verbindung zweier freier Nachbarpunkte muss die Breite halten.
        let clear2 = radius * radius + STEP * STEP / 4.;
        let mut walls: Vec<_> = edges(poly).map(|(a, b)| Box2::segment(a, b, 0.)).collect();
        let mut doorways = Vec::new();
        for i in &d.items {
            match i.kind {
                Kind::Wall if !s.room.waende.contains(&i.id) => {
                    walls.push(Box2::segment(i.a, i.b, i.thick / 2.));
                }
                Kind::Door => {
                    let centre = (i.a + i.b) * 0.5;
                    if !s.room.waende.contains(&i.host) {
                        continue;
                    }
                    let half = d
                        .items
                        .iter()
                        .find(|w| w.id == i.host)
                        .map_or(0., |w| w.thick / 2.);
                    let u = normal((i.b - i.a) * (1. / i.a.dist(i.b).max(1e-8)));
                    let Some(inward) = [u, u * (-1.)]
                        .into_iter()
                        .find(|u| s.contains(centre + *u * (half + 0.02)))
                    else {
                        continue;
                    };
                    walls.push(Box2::segment(i.a, i.leaf(), 0.015));
                    doorways.push((
                        centre,
                        inward,
                        half,
                        i.a.dist(i.b),
                        format!("Tür {}", i.id),
                        Durchgang::Tuer(b.index(), i.id),
                    ));
                }
                _ => {}
            }
        }
        let doors = doorways.len();
        if let Some(h) = &b.house {
            let ix = b.index();
            for (t, upper) in h
                .laeufe(ix)
                .map(|t| (t, false))
                .chain(h.treppen_in(ix).map(|t| (t, true)))
            {
                let (point, u, label) = if upper {
                    (t.end, t.exit_axis(), "Austritt")
                } else {
                    (t.start, t.axis() * (-1.), "Antritt")
                };
                if s.contains(point + u * 0.05) {
                    doorways.push((
                        point,
                        u,
                        0.,
                        t.width,
                        format!("Treppe · {label}"),
                        Durchgang::Treppe(t.kennung()),
                    ));
                }
            }
            for (a, b) in h.laeufe(ix).map(|t| t.bounds()).chain(h.loecher(ix)) {
                walls.push(Box2 {
                    c: (a + b) * 0.5,
                    u: Pt::new(1., 0.),
                    w: (a.x - b.x).abs() * 0.5,
                    d: (a.y - b.y).abs() * 0.5,
                })
            }
        }
        walls.retain(|w| {
            w.c.x + w.radius(Pt::new(1., 0.)) + radius + STEP >= lo.x
                && w.c.x - w.radius(Pt::new(1., 0.)) - radius - STEP <= hi.x
                && w.c.y + w.radius(Pt::new(0., 1.)) + radius + STEP >= lo.y
                && w.c.y - w.radius(Pt::new(0., 1.)) - radius - STEP <= hi.y
        });
        if n.saturating_mul(walls.len()) > 3_000_000 {
            return Err("Zu viele Hindernisse für die Wegeprüfung.".into());
        }
        let mut points = vec![Pt::new(f64::NAN, f64::NAN); n];
        for (i, p) in points.iter_mut().enumerate() {
            let q = lo + Pt::new((i % columns) as f64 + 0.5, (i / columns) as f64 + 0.5) * STEP;
            if s.contains(q) && walls.iter().all(|w| w.distance2(q) >= clear2) {
                *p = q
            }
        }
        let mut entries = Vec::new();
        for (centre, u, half, span, id, durchgang) in doorways {
            let target = centre + u * (half + radius + 0.06);
            let next = points
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    let lateral = dot(**p - centre, normal(u)).abs();
                    lateral + radius <= span / 2. + 1e-8 && target.dist(**p) < STEP * 1.6
                })
                .min_by(|(_, a), (_, b)| target.dist(**a).total_cmp(&target.dist(**b)))
                .map(|(i, _)| i);
            entries.push(Entry {
                durchgang,
                centre,
                next,
                label: format!("{} · {}", s.title(), id),
            });
        }
        Ok(Self {
            points,
            columns,
            entries,
            doors,
            radius,
            clear2,
            middle: s.room.mitte,
        })
    }
    fn zugaenge(&self, items: &[Piece]) -> (Vec<Box2>, Vec<bool>, Vec<Option<usize>>) {
        let blocks: Vec<_> = items.iter().map(|f| Box2::new(f, 0.)).collect();
        let open: Vec<_> = self
            .points
            .iter()
            .map(|p| p.x.is_finite() && blocks.iter().all(|w| w.distance2(*p) >= self.clear2))
            .collect();
        let starts: Vec<_> = self
            .entries
            .iter()
            .map(|door| {
                door.next.filter(|&i| {
                    open[i]
                        && blocks.iter().all(|w| {
                            !w.overlaps(
                                Box2::segment(door.centre, self.points[i], self.radius),
                                0.001,
                            )
                        })
                })
            })
            .collect();
        (blocks, open, starts)
    }
    fn nachbarn(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        [
            i.wrapping_sub(self.columns),
            i + self.columns,
            i.wrapping_sub(1),
            i + 1,
        ]
        .into_iter()
        .filter(move |&next| {
            next < self.points.len()
                && (next / self.columns == i / self.columns
                    || next % self.columns == i % self.columns)
        })
    }
    pub fn trace(&self, s: &Space, items: &[Piece]) -> Paths {
        let mut result = Paths {
            doors: self.doors,
            ..Paths::default()
        };
        if self.entries.is_empty() {
            result.blocked.push((
                self.middle,
                format!("{} · Keine zugeordnete Tür", s.title()),
            ));
            return result;
        }
        let (blocks, open, starts) = self.zugaenge(items);
        let Some((origin, &Some(start))) = starts.iter().enumerate().find(|(_, i)| i.is_some())
        else {
            for door in &self.entries {
                result.blocked.push((door.centre, door.label.clone()))
            }
            return result;
        };
        let mut prev = vec![NONE; open.len()];
        let mut q = VecDeque::from([start]);
        let mut access = vec![NONE; blocks.len()];
        prev[start] = start;
        while let Some(i) = q.pop_front() {
            result.cells += 1;
            let p = self.points[i];
            for (j, w) in blocks.iter().enumerate() {
                if access[j] != NONE || w.distance2(p) > (self.radius + 0.17).powi(2) {
                    continue;
                }
                let delta = p - w.c;
                let x = dot(w.u, delta).abs();
                let y = dot(normal(w.u), delta);
                let front = x <= w.w && y > w.d;
                let side = x > w.w && y.abs() <= w.d;
                let usable = match items[j].family {
                    Bed | Single => side,
                    Night | Dining | Coffee | Bench | Shower => {
                        side || front || (x <= w.w && y < -w.d)
                    }
                    _ => front,
                };
                if usable {
                    access[j] = i;
                }
            }
            for next in self.nachbarn(i) {
                if open[next] && prev[next] == NONE {
                    prev[next] = i;
                    q.push_back(next)
                }
            }
        }
        let mut route = |mut i: usize, at: Pt, name: String, door: bool| {
            if i == NONE || prev[i] == NONE {
                result.blocked.push((at, name));
                return;
            }
            let mut line = Vec::new();
            if door {
                line.push(at)
            }
            loop {
                line.push(self.points[i]);
                if i == start {
                    break;
                }
                i = prev[i];
            }
            line.push(self.entries[origin].centre);
            result.length += line.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>();
            result.lines.push(line);
        };
        for (j, door) in self.entries.iter().enumerate() {
            if j != origin {
                route(
                    starts[j].unwrap_or(NONE),
                    door.centre,
                    door.label.clone(),
                    true,
                )
            }
        }
        for (index, (f, i)) in items.iter().zip(access).enumerate() {
            let duplicate = items.iter().filter(|v| v.family == f.family).count() > 1;
            let ordinal = if duplicate {
                format!(
                    " {}",
                    1 + items[..index]
                        .iter()
                        .filter(|v| v.family == f.family)
                        .count()
                )
            } else {
                String::new()
            };
            route(
                i,
                f.centre,
                format!("{} · {}{}", s.title(), f.name(), ordinal),
                false,
            )
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn door() -> crate::kern::Item {
        crate::kern::Item {
            id: 9,
            a: Pt::new(0., 2.5),
            b: Pt::new(0., 1.5),
            host: 1,
            kind: Kind::Door,
            height: 2.1,
            sill: 0.,
            thick: 0.1,
            back_swing: false,
        }
    }
    #[test]
    fn moebel_schwenkbereich_und_spiegelung() {
        let mut d = door();
        let body = Box2::segment(Pt::new(0.90, 2.4), Pt::new(0.98, 2.4), 0.05);
        assert!(body.in_swing(&d));
        d.back_swing = true;
        assert!(!body.in_swing(&d));
        d.back_swing = false;
        assert!(!Box2::segment(Pt::new(0.93, 1.55), Pt::new(0.99, 1.55), 0.05).in_swing(&d));
    }
    #[test]
    fn moebel_gangbreite_und_unerreichbare_tuer() -> Result<(), String> {
        let v = vec![
            Pt::new(0.1, 0.),
            Pt::new(5.9, 0.),
            Pt::new(5.9, 4.),
            Pt::new(0.1, 4.),
        ];
        let s = Space {
            room: Raum::gerade(v, vec![1, 2, 3, 4], Pt::new(3., 2.), 23.2),
            key: "A".into(),
            info: Default::default(),
        };
        let host = crate::kern::Item {
            id: 1,
            kind: Kind::Wall,
            host: 0,
            thick: 0.2,
            a: Pt::new(0., 0.),
            b: Pt::new(0., 4.),
            ..door()
        };
        let mut d = Doc {
            items: vec![host, door()],
        };
        let b = Book::default();
        let mut target = Piece::new(Shelf, "0".into());
        target.centre = Pt::new(5.6, 2.);
        target.angle = std::f64::consts::FRAC_PI_2;
        let mut divider = Piece::new(Wardrobe, "0".into());
        divider.centre = Pt::new(3., 1.60);
        divider.size = [0.6, 3.2, 2.];
        let items = [divider, target];
        let small = Grid::new(&s, &d, &b, 60)?.trace(&s, &items);
        assert!(small
            .blocked
            .iter()
            .all(|(_, name)| !name.contains("Regal")));
        assert!(small
            .lines
            .iter()
            .any(|points| points.iter().any(|p| p.y > 3.5)));
        let wide = Grid::new(&s, &d, &b, 90)?.trace(&s, &items);
        assert!(wide.blocked.iter().any(|(_, name)| name.contains("Regal")));
        assert!(wide.area() < small.area());
        d.items.clear();
        let no_door = Grid::new(&s, &d, &b, 60)?.trace(&s, &items);
        assert!(no_door.lines.is_empty() && !no_door.blocked.is_empty());
        Ok(())
    }
}
