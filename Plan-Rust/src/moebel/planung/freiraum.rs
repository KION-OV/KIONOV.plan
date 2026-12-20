//! Bewegte Fronten und Griffe. Bauteile in mm, Raumkoordinaten in m.
//! Weitere Möbel stehen geschlossen. Jedes Fach wird separat bedient.
use super::*;
use crate::moebel::assets::Motion;

#[test]
fn schrank_3d_schwenkweg_zwischen_endstellungen() {
    for rotation in [0., 1.26, 3.8] {
        let mut f = Piece::new(Family::Wardrobe, "EG".into());
        f.centre = Pt::new(415., -19.);
        f.angle = rotation;
        f.size = [1., 0.6, 2.1];
        let x = f.axis();
        let y = normal(x);
        let right = Moving::new(
            &f,
            (
                0,
                Motion::Swing([1000., 570., -std::f64::consts::FRAC_PI_2]),
                [0., 570., 80., 1000., 590., 2080.],
            ),
        );
        let left = Moving::new(
            &f,
            (
                0,
                Motion::Swing([0., 570., std::f64::consts::FRAC_PI_2]),
                [0., 570., 80., 1000., 590., 2080.],
            ),
        );
        let probe = |a: f64, b: f64| Box2 {
            c: f.centre + x * a + y * b,
            u: x,
            w: 0.001,
            d: 0.001,
        };
        let pin = probe(-0.355, 0.889);
        // 2-mm-Hindernis auf der Bandseite, weit von beiden Endlagen.
        assert!(!left.position(0.).overlaps(pin, 0.));
        assert!(!left.position(1.).overlaps(pin, 0.));
        assert!(left.against(pin));
        assert!(!right.against(pin));
        assert!(right.against(probe(0.355, 0.889)));
        assert!(!left.against(probe(0.43, 1.21)));
        let mut partial = left;
        if let Path::Turn { angle, .. } = &mut partial.path {
            *angle = 0.4;
        }
        assert!(!partial.against(pin));
        let wall = Box2::segment(pin.c - x * 0.02, pin.c + x * 0.02, 0.025);
        assert!(left.against(wall));
        let door = crate::kern::Item {
            kind: Kind::Door,
            a: pin.c - x * 0.1 - y * 0.1,
            b: pin.c + x * 0.1 - y * 0.1,
            ..Default::default()
        };
        assert!(left.hits(|q| q.in_swing(&door)));
    }
}

#[derive(Clone, Copy)]
enum Path {
    Turn { hinge: Pt, angle: f64, radius: f64 },
    Pull(f64),
}
#[derive(Clone, Copy)]
struct Moving {
    body: Box2,
    path: Path,
    bottom: f64,
    top: f64,
    bay: usize,
}
impl Moving {
    fn new(f: &Piece, (bay, m, [x, y, z, r, s, t]): (usize, Motion, [f64; 6])) -> Self {
        let u = f.axis();
        let base = f.centre - u * (0.5 * f.size[0]) - normal(u) * (0.5 * f.size[1]);
        let at = |x: f64, y: f64| base + u * (0.001 * x) + normal(u) * (0.001 * y);
        let body = Box2 {
            c: at((x + r) * 0.5, (y + s) * 0.5),
            u,
            w: (r - x) * 0.0005,
            d: (s - y) * 0.0005,
        };
        let path = match m {
            Motion::Slide(a) => Path::Pull(a * 0.001),
            Motion::Swing([a, b, angle]) => Path::Turn {
                hinge: at(a, b),
                angle,
                radius: ((x - a).abs().max((r - a).abs())).hypot((y - b).abs().max((s - b).abs()))
                    * 0.001,
            },
        };
        Self {
            body,
            path,
            bottom: f.offset + z * 0.001,
            top: f.offset + t * 0.001,
            bay,
        }
    }
    fn position(self, fraction: f64) -> Box2 {
        let b = self.body;
        match self.path {
            Path::Pull(d) => Box2 {
                c: b.c + normal(b.u) * (d * fraction),
                ..b
            },
            Path::Turn { hinge, angle, .. } => {
                let (s, c) = (angle * fraction).sin_cos();
                let rotate = |a: Pt| a * c + normal(a) * s;
                Box2 {
                    c: hinge + rotate(b.c - hinge),
                    u: rotate(b.u),
                    ..b
                }
            }
        }
    }
    fn travel(self) -> f64 {
        match self.path {
            Path::Turn { radius, angle, .. } => radius * angle.abs(),
            Path::Pull(d) => d,
        }
    }
    // Ein Punkt bewegt sich auf einem Kreisbogen höchstens um dessen Länge.
    // Das aufgeweitete Rechteck um die Intervallmitte enthält den gesamten
    // Teilbogen. Nur mögliche Treffer teilen, bis der Zuschlag <= 0,25 mm ist.
    fn hits(self, test: impl Fn(Box2) -> bool) -> bool {
        fn visit(m: Moving, mid: f64, half: f64, test: &impl Fn(Box2) -> bool) -> bool {
            let b = m.position(mid);
            let extra = m.travel() * half;
            let area = match m.path {
                Path::Pull(_) => Box2 {
                    d: b.d + extra,
                    ..b
                },
                Path::Turn { .. } => Box2 {
                    w: b.w + extra,
                    d: b.d + extra,
                    ..b
                },
            };
            if !test(area) {
                return false;
            }
            if matches!(m.path, Path::Pull(_)) || extra <= 0.00025 || test(b) {
                return true;
            }
            let step = half / 2.;
            visit(m, mid - step, step, test) || visit(m, mid + step, step, test)
        }
        visit(self, 0.5, 0.5, &test)
    }
    fn against(self, rect: Box2) -> bool {
        if rect.distance2(self.body.c) > (self.travel() + self.body.w + self.body.d + 0.002).powi(2)
        {
            return false;
        }
        self.hits(|b| b.overlaps(rect, 0.001))
    }
    fn meets(self, other: &Piece) -> bool {
        self.top > other.offset
            && self.bottom < other.offset + other.size[2]
            && self.against(Box2::new(other, 0.))
    }
    fn conflict(self, f: &Piece, obstacle: (&str, &str)) -> Conflict {
        Conflict {
            owner: f.name().into(),
            bay: self.bay,
            door: matches!(self.path, Path::Turn { .. }),
            obstacle: [obstacle.0.into(), obstacle.1.into()],
        }
    }
}

pub(in crate::moebel) struct Conflict {
    owner: String,
    bay: usize,
    door: bool,
    obstacle: [String; 2],
}
impl Conflict {
    pub(super) fn brief(&self) -> &'static str {
        if self.door {
            "Schranktür kann nicht vollständig öffnen."
        } else {
            "Schublade kann nicht vollständig ausfahren."
        }
    }
    pub(in crate::moebel) fn message(&self, it: bool) -> String {
        let motion = match (it, self.door) {
            (false, true) => "Schranktür trifft auf",
            (false, false) => "Auszug trifft auf",
            (true, true) => "L’anta urta",
            (true, false) => "Il cassetto urta",
        };
        format!(
            "{} · {} {} · {motion} {}",
            self.owner,
            if it { "Colonna" } else { "Spalte" },
            self.bay + 1,
            self.obstacle[usize::from(it)]
        )
    }
}
impl Piece {
    // Größter Überstand über die geschlossene Nennfront, inklusive Griff.
    // Das Maximum einer Ecke kann vor dem Endwinkel liegen.
    pub(in crate::moebel) fn front_reach_mm(&self, column: usize) -> u32 {
        let depth = self.size[1] * 1000.;
        let mut extra = 0_f64;
        for (_, path, [x, _, _, r, s, _]) in self.moving_parts().filter(|(i, _, _)| *i == column) {
            let far = match path {
                Motion::Slide(travel) => s + travel,
                Motion::Swing([a, b, angle]) => {
                    let width = if angle > 0. { r - a } else { a - x };
                    let max_angle = width.atan2(s - b).min(angle.abs());
                    let (sn, cs) = max_angle.sin_cos();
                    b + width * sn + (s - b) * cs
                }
            };
            extra = extra.max(far - depth);
        }
        (extra - 1e-8).ceil().max(0.) as u32
    }
    fn movements(&self) -> impl Iterator<Item = Moving> + '_ {
        self.moving_parts().map(move |v| Moving::new(self, v))
    }
    // Darstellung in der aktiven Grundrissauswahl. Je Pfad nur die größte
    // Front zeigen, damit sich baugleiche Auszüge nicht überzeichnen.
    pub(in crate::moebel) fn opening_lines(&self, bay: usize, mut line: impl FnMut(Vec<Pt>)) {
        let mut door = None;
        let mut drawer = None;
        for m in self.movements().filter(|m| m.bay == bay) {
            let slot = if matches!(m.path, Path::Turn { .. }) {
                &mut door
            } else {
                &mut drawer
            };
            // Bei gleich breiten Fronten den längsten Einzelweg im Grundriss zeigen.
            if slot.as_ref().is_none_or(|q: &Moving| q.body.w < m.body.w ||
                (q.body.w == m.body.w && matches!((q.path,m.path),(Path::Pull(a),Path::Pull(b)) if a<b))) {
                *slot = Some(m);
            }
        }
        for m in [door, drawer].into_iter().flatten() {
            let end = m.position(1.);
            let u = end.u * end.w;
            let n = normal(end.u) * end.d;
            line(vec![
                end.c - u - n,
                end.c + u - n,
                end.c + u + n,
                end.c - u + n,
                end.c - u - n,
            ]);
            match m.path {
                Path::Turn { angle, .. } => line(
                    (0..=32)
                        .map(|k| {
                            let b = m.position(k as f64 / 32.);
                            b.c + b.u * (b.w * angle.signum())
                        })
                        .collect(),
                ),
                Path::Pull(_) => {
                    for s in [-1., 1.] {
                        line(vec![m.body.c + u * s, end.c + u * s]);
                    }
                }
            }
        }
    }
}
impl Space {
    pub(in crate::moebel) fn opening_conflict(
        &self,
        f: &Piece,
        d: &Doc,
        b: &Book,
        items: &[Piece],
    ) -> Option<Conflict> {
        let others = || items.iter().filter(|o| o.level == f.level && o.id != f.id);
        let ix = b.index();
        if f.has_bays() {
            for m in f.movements() {
                if let Some(o) = others().find(|o| m.meets(o)) {
                    return Some(m.conflict(f, (o.name(), o.name())));
                }
                for i in &d.items {
                    if i.height > 0. && (m.bottom >= i.sill + i.height || m.top <= i.sill) {
                        continue;
                    }
                    match i.kind {
                        Kind::Wall if m.against(Box2::segment(i.a, i.b, i.thick * 0.5)) => {
                            return Some(m.conflict(f, ("Wand", "parete")))
                        }
                        Kind::Door
                            if m.hits(|q| q.in_swing(i))
                                || m.against(Box2::segment(i.a, i.b, 0.)) =>
                        {
                            return Some(m.conflict(f, ("Zimmertür", "porta")))
                        }
                        _ => (),
                    }
                }
                if edges(&self.room.punkte).any(|(a, b)| m.against(Box2::segment(a, b, 0.))) {
                    return Some(m.conflict(f, ("Raumgrenze", "limite del locale")));
                }
                if let Some(h) = &b.house {
                    for (lo, hi) in [
                        h.stair(ix).map(|s| s.bounds()),
                        ix.checked_sub(1).and_then(|i| h.stair(i)).map(|s| s.hole()),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        if m.against(Box2 {
                            c: (lo + hi) * 0.5,
                            u: Pt::new(1., 0.),
                            w: (hi.x - lo.x).abs() * 0.5 + 0.15,
                            d: (hi.y - lo.y).abs() * 0.5 + 0.15,
                        }) {
                            return Some(m.conflict(f, ("Treppenbereich", "vano scala")));
                        }
                    }
                }
            }
        }
        // Auch beim späteren Platzieren eines Hockers den Schrank schützen.
        let body = Box2::new(f, 0.);
        for o in others().filter(|o| o.has_bays()) {
            let [w, d, _] = o.size;
            if body.distance2(o.centre) > (0.5 * w.hypot(d) + w.max(d) + 0.01).powi(2) {
                continue;
            }
            if let Some(m) = o.movements().find(|m| m.meets(f)) {
                return Some(m.conflict(o, (f.name(), f.name())));
            }
        }
        None
    }
}
