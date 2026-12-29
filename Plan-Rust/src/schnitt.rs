//! Schnitt durch das endliche Segment A–B. Alle Stationen sind Weglängen ab A
//! in Metern. Verschiedene Wände bleiben auch an einer Kreuzung getrennt.
use crate::{
    kern::{Doc, Item, Kind, Pt},
    raeume,
};
use std::collections::HashMap;

const EPS: f64 = 1e-8;

#[derive(Clone, Debug, Default)]
pub struct Profil {
    pub a: Pt,
    pub b: Pt,
    pub len: f64,
    pub parts: Vec<Teil>,
    pub rooms: Vec<Zone>,
}

#[derive(Clone, Debug, Default)]
pub struct Teil {
    pub wall: u32,
    /// None bedeutet Vollwand, sonst ID der geschnittenen Tür oder des Fensters.
    pub opening: Option<u32>,
    pub x0: f64,
    pub x1: f64,
    /// Die Außenfläche liegt im Profil auf der Seite des kleineren x.
    pub outside_left: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Zone {
    /// Entspricht der Nummer des Raumstempels im Grundriss, beginnend mit 1.
    pub nr: usize,
    pub x0: f64,
    pub x1: f64,
    /// Fläche des gesamten Raums. Ein konkaver Raum kann mehrfach vorkommen.
    pub area: f64,
    pub innen: bool,
}

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

#[derive(Clone, Copy)]
struct Span(f64, f64);

impl Span {
    // Schnitt mit lo <= start + slope * x <= hi.
    fn clip(self, start: f64, slope: f64, lo: f64, hi: f64) -> Option<Self> {
        if slope.abs() < 1e-14 {
            return (start >= lo - EPS && start <= hi + EPS).then_some(self);
        }
        let a = (lo - start) / slope;
        let b = (hi - start) / slope;
        let left = self.0.max(a.min(b));
        let right = self.1.min(a.max(b));
        (right - left > EPS).then_some(Self(left, right))
    }
}

/// Die Wand erhält lokale Längs- und Tiefenkoordinaten. Dadurch können auch
/// Längsschnitte und Schnitte, die nur ein Stück der Laibung treffen, entstehen.
#[derive(Default)]
pub(crate) struct Elements {
    pub walls: Vec<Item>,
    pub openings: Vec<Item>,
    ids: HashMap<u32, usize>,
    hosts: HashMap<u32, Vec<usize>>,
}

impl Elements {
    pub fn new(doc: &Doc) -> Self {
        let walls: Vec<_> = doc
            .items
            .iter()
            .filter(|w| w.kind == Kind::Wall)
            .cloned()
            .collect();
        let openings: Vec<_> = doc
            .items
            .iter()
            .filter(|o| o.kind.is_opening())
            .cloned()
            .collect();
        let ids = walls
            .iter()
            .chain(&openings)
            .enumerate()
            .map(|(i, w)| (w.id, i))
            .collect();
        let mut hosts = HashMap::<_, Vec<_>>::new();
        for (i, o) in openings.iter().enumerate() {
            hosts.entry(o.host).or_default().push(i);
        }
        Self {
            walls,
            openings,
            ids,
            hosts,
        }
    }

    pub fn get(&self, id: &u32) -> Option<&Item> {
        let i = *self.ids.get(id)?;
        if i < self.walls.len() {
            self.walls.get(i)
        } else {
            self.openings.get(i - self.walls.len())
        }
    }

    pub fn children(&self, host: u32) -> impl Iterator<Item = &Item> {
        self.hosts
            .get(&host)
            .into_iter()
            .flatten()
            .map(|&i| &self.openings[i])
    }
}

fn wall_parts<'a, I>(profile: &mut Profil, dir: Pt, wall: &Item, openings: impl FnOnce() -> I)
where
    I: Iterator<Item = &'a Item>,
{
    let length = wall.a.dist(wall.b);
    if !length.is_finite() || length <= EPS || !wall.thick.is_finite() || wall.thick <= 0. {
        return;
    }
    let axis = (wall.b - wall.a) * length.recip();
    // Bildschirm-Y wächst nach unten. Bei einer Wand nach rechts ist außen oben.
    let outside = Pt::new(axis.y, -axis.x);
    let local = profile.a - wall.a;
    let along = dot(local, axis);
    let rate = dot(dir, axis);
    let depth = dot(local, outside);
    let across = dot(dir, outside);
    let half = 0.5 * wall.thick;
    let Some(span) = Span(0., profile.len)
        .clip(along, rate, 0., length)
        .and_then(|s| s.clip(depth, across, -half, half))
    else {
        return;
    };

    // Bei exakt paralleler Führung ist die Außenseite nicht im Profil ablesbar.
    // Als reproduzierbare Konvention dient dann die Richtung der Wandachse.
    let outside_left = if across.abs() < 1e-14 {
        rate > 0.
    } else {
        across < 0.
    };
    let mut cuts = Vec::new();
    for window in openings() {
        let u = dot(window.a - wall.a, axis);
        let v = dot(window.b - wall.a, axis);
        let (lo, hi) = (u.min(v), u.max(v));
        // Genau entlang der Leibung wird das begrenzende Mauerwerk dargestellt.
        if rate.abs() < 1e-14 && (along <= lo + EPS || along >= hi - EPS) {
            continue;
        }
        if let Some(part) = span.clip(along, rate, lo, hi) {
            cuts.push((part, window.id));
        }
    }
    cuts.sort_by(|(a, _), (b, _)| a.0.total_cmp(&b.0));
    let mut push = |x0: f64, x1: f64, opening| {
        if x1 - x0 > EPS {
            profile.parts.push(Teil {
                wall: wall.id,
                opening,
                x0,
                x1,
                outside_left,
            });
        }
    };
    let mut cursor = span.0;
    for (Span(left, right), id) in cuts {
        push(cursor, left, None);
        push(cursor.max(left), right, Some(id));
        cursor = cursor.max(right);
    }
    push(cursor, span.1, None);
}

/// Gerade und Polygon in das Koordinatensystem des Schnitts überführen.
/// Die halboffene Kantenregel zählt einen gemeinsamen Eckpunkt nur einmal.
/// Strecken exakt auf dem Rand sind keine lichte Raumweite.
fn intervals(points: &[Pt], origin: Pt, dir: Pt, length: f64) -> Vec<Span> {
    if points.len() < 3 {
        return Vec::new();
    }
    let normal = Pt::new(-dir.y, dir.x);
    let ring: Vec<_> = points
        .iter()
        .map(|&q| {
            let v = q - origin;
            let y = dot(v, normal);
            Pt::new(dot(v, dir), if y.abs() <= EPS { 0. } else { y })
        })
        .collect();
    let mut crossings = Vec::new();
    let mut boundary = Vec::new();
    let mut stations = vec![0., length];
    for (&p, &q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        if p.y == 0. && q.y == 0. {
            boundary.push(Span(p.x.min(q.x), p.x.max(q.x)));
            stations.extend([p.x.clamp(0., length), q.x.clamp(0., length)]);
        } else if (p.y > 0.) != (q.y > 0.) {
            let x = p.x + (q.x - p.x) * (-p.y / (q.y - p.y));
            crossings.push(x);
            stations.push(x.clamp(0., length));
        }
    }
    stations.sort_unstable_by(f64::total_cmp);
    stations.dedup_by(|a, b| (*a - *b).abs() <= EPS);
    let mut result: Vec<Span> = Vec::new();
    for pair in stations.windows(2) {
        let (x0, x1) = (pair[0], pair[1]);
        let mid = (x0 + x1) * 0.5;
        if x1 - x0 <= EPS
            || boundary.iter().any(|b| b.0 <= mid && mid <= b.1)
            || crossings.iter().filter(|&&x| x > mid).count() % 2 == 0
        {
            continue;
        }
        if let Some(last) = result.last_mut() {
            if (last.1 - x0).abs() <= EPS {
                last.1 = x1;
                continue;
            }
        }
        result.push(Span(x0, x1));
    }
    result
}

pub(crate) fn solid_span(p: &Profil, polygon: &[Pt; 4]) -> Option<(f64,f64)> {
    if p.len <= EPS { return None; }
    let dir = (p.b-p.a) * p.len.recip();
    intervals(polygon,p.a,dir,p.len).first().map(|s| (s.0,s.1))
}

pub fn berechne(doc: &Doc, a: Pt, b: Pt) -> Profil {
    with_rooms(doc, a, b, &raeume::erkennen(doc), None)
}

/// Geschnittene Räume von A nach B.
pub(crate) fn zonen(rooms: &[raeume::Raum], a: Pt, b: Pt) -> Vec<Zone> {
    let len = a.dist(b);
    let dir = (b - a) * len.recip();
    let mut out = Vec::new();
    for (i, room) in rooms.iter().enumerate() {
        for Span(x0, x1) in intervals(&room.punkte, a, dir, len) {
            out.push(Zone { nr: i + 1, x0, x1, area: room.flaeche, innen: room.innen });
        }
    }
    out.sort_by(|u, v| u.x0.total_cmp(&v.x0).then_with(|| u.nr.cmp(&v.nr)));
    out
}

pub(crate) fn with_rooms(
    doc: &Doc,
    a: Pt,
    b: Pt,
    rooms: &[raeume::Raum],
    elements: Option<&Elements>,
) -> Profil {
    let len = a.dist(b);
    if !len.is_finite() || len <= EPS {
        return Profil {
            a,
            b,
            ..Default::default()
        };
    }
    let dir = (b - a) * len.recip();
    let mut profile = Profil {
        a,
        b,
        len,
        ..Default::default()
    };
    if let Some(items) = elements {
        for wall in &items.walls {
            wall_parts(&mut profile, dir, wall, || items.children(wall.id));
        }
    } else {
        let mut openings: HashMap<u32, Vec<&Item>> = HashMap::new();
        for item in doc.items.iter().filter(|i| i.kind.is_opening()) {
            openings.entry(item.host).or_default().push(item);
        }
        for wall in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
            wall_parts(&mut profile, dir, wall, || {
                openings.get(&wall.id).into_iter().flatten().copied()
            });
        }
    }
    profile.parts.sort_by(|u, v| {
        u.x0.total_cmp(&v.x0)
            .then_with(|| u.x1.total_cmp(&v.x1))
            .then_with(|| u.wall.cmp(&v.wall))
    });
    profile.rooms = zonen(rooms, a, b);
    profile
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::validate;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-7, "{a} != {b}");
    }
    fn segment(p: &Teil, wall: u32, opening: Option<u32>, x0: f64, x1: f64) {
        assert_eq!((p.wall, p.opening), (wall, opening));
        near(p.x0, x0);
        near(p.x1, x1);
        assert!(p.x0 < p.x1);
    }
    fn example() -> Doc {
        let doc = Doc {
            items: vec![
                Item {
                    id: 1,
                    kind: Kind::Wall,
                    a: Pt::new(0., 0.),
                    b: Pt::new(10., 0.),
                    thick: 0.4,
                    ..Default::default()
                },
                Item {
                    id: 2,
                    kind: Kind::Door,
                    host: 1,
                    a: Pt::new(2., 0.),
                    b: Pt::new(3., 0.),
                    thick: 0.4,
                    height: 2.1,
                    ..Default::default()
                },
                Item {
                    id: 3,
                    kind: Kind::Window,
                    host: 1,
                    a: Pt::new(8., 0.),
                    b: Pt::new(6., 0.),
                    thick: 0.4,
                    height: 1.5,
                    sill: 0.9,
                    ..Default::default()
                },
            ],
        };
        validate(&doc).unwrap();
        doc
    }

    #[test]
    fn horizontal_section_hits_both_windows_and_same_room_in_reverse() {
        let doc = crate::beispiel::haus();
        let a = Pt::new(-1., 4.);
        let b = Pt::new(13., 4.);
        let p = berechne(&doc, a, b);
        assert_eq!((p.a, p.b), (a, b));
        near(p.len, 14.);
        assert_eq!(p.parts.len(), 2);
        let half = doc.items[5].thick * 0.5;
        segment(&p.parts[0], 6, Some(19), 1. - half, 1. + half);
        segment(&p.parts[1], 4, Some(24), 13. - half, 13. + half);
        assert!(p.parts[0].outside_left && !p.parts[1].outside_left);
        assert_eq!(p.rooms.len(), 1);
        let z = &p.rooms[0];
        assert!(z.innen);
        near(z.x0, 1. + half);
        near(z.x1, 13. - half);
        let all = raeume::erkennen(&doc);
        assert!(all[z.nr - 1].waende.contains(&6));
        near(z.area, all[z.nr - 1].flaeche);
        let reverse = berechne(&doc, b, a);
        assert_eq!(reverse.rooms[0].nr, z.nr);
        for (u, v) in p.parts.iter().zip(reverse.parts.iter().rev()) {
            assert_ne!(u.outside_left, v.outside_left);
            segment(v, u.wall, u.opening, p.len - u.x1, p.len - u.x0);
        }
    }

    #[test]
    fn diagonal_cut_enters_masonry_and_leaves_through_door() {
        let doc = example();
        let p = berechne(&doc, Pt::new(1., -1.), Pt::new(3., 1.));
        let d = 2_f64.sqrt();
        assert_eq!(p.parts.len(), 2);
        segment(&p.parts[0], 1, None, 0.8 * d, d);
        segment(&p.parts[1], 1, Some(2), d, 1.2 * d);
        assert!(p.parts.iter().all(|t| t.outside_left));
        let r = berechne(&doc, p.b, p.a);
        segment(&r.parts[0], 1, Some(2), 0.8 * d, d);
        segment(&r.parts[1], 1, None, d, 1.2 * d);
        assert!(r.parts.iter().all(|t| !t.outside_left));
    }

    #[test]
    fn section_along_wall_is_bounded_and_keeps_each_reveal() {
        let p = berechne(&example(), Pt::new(1., 0.07), Pt::new(7., 0.07));
        assert_eq!(p.parts.len(), 4);
        segment(&p.parts[0], 1, None, 0., 1.);
        segment(&p.parts[1], 1, Some(2), 1., 2.);
        segment(&p.parts[2], 1, None, 2., 5.);
        segment(&p.parts[3], 1, Some(3), 5., 6.);
    }

    #[test]
    fn rotated_wall_respects_axis_orientation() {
        let mut doc = Doc {
            items: vec![Item {
                id: 1,
                kind: Kind::Wall,
                a: Pt::default(),
                b: Pt::new(6., 8.),
                thick: 0.4,
                ..Default::default()
            }],
        };
        let (a, b) = (Pt::new(3.8, 3.4), Pt::new(2.2, 4.6));
        let p = berechne(&doc, a, b);
        segment(&p.parts[0], 1, None, 0.8, 1.2);
        assert!(p.parts[0].outside_left);
        let wall = &mut doc.items[0];
        std::mem::swap(&mut wall.a, &mut wall.b);
        let r = berechne(&doc, a, b);
        segment(&r.parts[0], 1, None, 0.8, 1.2);
        assert!(!r.parts[0].outside_left);
    }

    #[test]
    fn finite_segments_do_not_extend_to_infinite_lines() {
        let doc = example();
        let p = berechne(&doc, Pt::new(2.5, -1.), Pt::new(2.5, -0.21));
        assert!(p.parts.is_empty());
        let p = berechne(&doc, Pt::new(2.5, -0.1), Pt::new(2.5, 0.05));
        segment(&p.parts[0], 1, Some(2), 0., 0.15);
        let house = crate::beispiel::haus();
        let p = berechne(&house, Pt::new(4., 4.), Pt::new(6., 4.));
        assert!(p.parts.is_empty());
        assert_eq!(p.rooms.len(), 1);
        near(p.rooms[0].x0, 0.);
        near(p.rooms[0].x1, 2.);
        let p = berechne(&house, Pt::default(), Pt::default());
        assert!(p.parts.is_empty() && p.rooms.is_empty() && p.len == 0.);
    }

    #[test]
    fn concave_room_yields_two_intervals_with_one_number() {
        let corners = [
            (0., 0.),
            (6., 0.),
            (6., 5.),
            (4., 5.),
            (4., 2.),
            (2., 2.),
            (2., 5.),
            (0., 5.),
        ];
        let mut doc = Doc::default();
        for (i, (&(x, y), &(u, v))) in corners
            .iter()
            .zip(corners.iter().cycle().skip(1))
            .enumerate()
        {
            doc.items.push(Item {
                id: i as u32 + 1,
                kind: Kind::Wall,
                a: Pt::new(x, y),
                b: Pt::new(u, v),
                thick: 0.2,
                ..Default::default()
            });
        }
        let p = berechne(&doc, Pt::new(-1., 3.), Pt::new(7., 3.));
        assert_eq!(p.rooms.len(), 2);
        assert_eq!((p.rooms[0].nr, p.rooms[1].nr), (1, 1));
        near(p.rooms[0].x0, 1.1);
        near(p.rooms[0].x1, 2.9);
        near(p.rooms[1].x0, 5.1);
        near(p.rooms[1].x1, 6.9);
        near(p.rooms[0].area, p.rooms[1].area);
    }
}
