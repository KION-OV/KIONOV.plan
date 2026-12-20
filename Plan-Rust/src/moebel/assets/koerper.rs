use super::*;
type Color = [u8; 3];
type V = [f64; 3];
#[derive(Clone, Copy, Debug)]
pub(in crate::moebel) enum Motion {
    Swing([f64; 3]),
    Slide(f64),
}
pub(super) struct Part {
    pub bounds: [f64; 6],
    pub rgb: Color,
    pub(super) board: Option<platten::Tag>,
    round: f64,
    turn: Option<[f64; 3]>,
    pub(super) motion: Option<(usize, Motion)>,
    // Spalte, Schublade (sonst Regalboden), Nummer von unten.
    pub(super) row: Option<(usize, bool, u8)>,
}
impl Part {
    // Gleicher Aufbau wie triangles: Außenring pro Schicht und zwei Fächer.
    pub(super) fn face_count(&self) -> usize {
        let points = if self.round == 0. {
            4
        } else if self.round < 0. {
            20
        } else {
            16
        };
        let rings = if self.round == 0. { 1 } else { 3 };
        2 * points * rings + 2 * (points - 2)
    }
    pub fn path(&self) -> Vec<[f64; 2]> {
        let [x, y, _, u, v, _] = self.bounds;
        let (w, d) = (u - x, v - y);
        if self.round == 0. {
            return vec![[x, y], [u, y], [u, v], [x, v]];
        }
        if self.round < 0. {
            return (0..20)
                .map(|i| {
                    let (s, c) = (std::f64::consts::TAU * i as f64 / 20.).sin_cos();
                    [x + w * (1. + c) / 2., y + d * (1. + s) / 2.]
                })
                .collect();
        }
        let r = self.round.min(w.min(d) * 0.49);
        let mut path = Vec::with_capacity(16);
        for (i, [a, b]) in [
            [u - r, v - r],
            [x + r, v - r],
            [x + r, y + r],
            [u - r, y + r],
        ]
        .into_iter()
        .enumerate()
        {
            for j in 0..4 {
                let (s, c) = (std::f64::consts::FRAC_PI_2 * (i as f64 + j as f64 / 3.)).sin_cos();
                path.push([a + c * r, b + s * r])
            }
        }
        path
    }
    pub fn triangles(&self, mut emit: impl FnMut([V; 3], Color)) {
        let [x, y, z, u, v, t] = self.bounds;
        let (cx, cy) = ((x + u) / 2., (y + v) / 2.);
        let bevel = if self.round == 0. {
            0.
        } else {
            (t - z).min(u - x).min(v - y) * 0.12
        };
        let path = self.path();
        let layers = &[(z, bevel), (z + bevel, 0.), (t - bevel, 0.), (t, bevel)];
        let layers = if bevel > 0. {
            &layers[..]
        } else {
            &layers[1..3]
        };
        let point = |i: usize, (height, inset): (f64, f64)| {
            let [a, b] = path[i % path.len()];
            let mut px = cx + (a - cx) * (1. - 2. * inset / (u - x));
            let mut py = cy + (b - cy) * (1. - 2. * inset / (v - y));
            if let Some([ox, oy, angle]) = self.turn {
                let (s, c) = angle.sin_cos();
                (px, py) = (
                    ox + c * (px - ox) - s * (py - oy),
                    oy + s * (px - ox) + c * (py - oy),
                );
            }
            [px, py, height]
        };
        for l in layers.windows(2) {
            for i in 0..path.len() {
                let [a, b, c, d] = [
                    point(i, l[0]),
                    point(i + 1, l[0]),
                    point(i + 1, l[1]),
                    point(i, l[1]),
                ];
                emit([a, b, c], self.rgb);
                emit([a, c, d], self.rgb);
            }
        }
        let top = *layers.last().unwrap();
        for i in 1..path.len() - 1 {
            emit(
                [
                    point(0, layers[0]),
                    point(i + 1, layers[0]),
                    point(i, layers[0]),
                ],
                self.rgb,
            );
            emit([point(0, top), point(i, top), point(i + 1, top)], self.rgb);
        }
    }
}

struct Builder {
    parts: Vec<Part>,
    main: Color,
    frame: Color,
    accent: Color,
}
pub(super) fn inside(w: f64, d: f64, h: f64, lift: u16) -> (f64, f64, f64, f64) {
    let pl = h * f64::from(lift) / 100.;
    let t = 19f64.min(w * 0.025).min((h - pl) * 0.055).min(d * 0.1);
    (pl, t, pl + t, h - t)
}
fn shade(rgb: Color, k: f64) -> Color {
    rgb.map(|c| (c as f64 * k).min(255.) as u8)
}
impl Builder {
    // Breite und Höhe beziehen sich auf die einzelne bewegliche Front.
    // Ohne neue Parameter bleibt die bisherige Geometrie unverändert.
    fn grip(
        &mut self,
        b: &Bay,
        row: Option<Drawer>,
        [l, y, lo, r, end, hi]: [f64; 6],
        old: [f64; 6],
    ) {
        let settings = row.unwrap_or_default();
        let style = settings.style(b);
        let offset = settings.x(b);
        if style.is_none() && offset.is_none() {
            self.add(old, self.accent, 3.);
            return;
        }
        let w = r - l;
        let h = hi - lo;
        let bar = 14_f64.min(w * 0.14).min(h * 0.14);
        let (width, height) = match style.unwrap_or(Grip::Auto) {
            Grip::Knopf => {
                let side = 28_f64.min(w.min(h) * 0.3);
                (side, side)
            }
            Grip::Waagrecht => (192_f64.min(w * 0.55), bar),
            Grip::Senkrecht => (bar, 192_f64.min(h * 0.55)),
            Grip::Auto => (old[3] - old[0], old[5] - old[2]),
        };
        let ratio = offset.map_or_else(
            || {
                if row.is_some() {
                    0.5
                } else if b.front == Front::Left {
                    0.95
                } else {
                    0.05
                }
            },
            |x| f64::from(x) / 100.,
        );
        let x = l + ratio * (w - width);
        let z = if style.is_none() {
            old[2]
        } else {
            lo + f64::from(settings.height(b)) / 100. * (h - height)
        };
        self.add([x, y, z, x + width, end, z + height], self.accent, 3.);
    }
    fn add(&mut self, bounds: [f64; 6], rgb: Color, round: f64) {
        if (0..3).any(|i| bounds[i] >= bounds[i + 3]) {
            return;
        }
        self.parts.push(Part {
            bounds,
            rgb,
            round,
            turn: None,
            motion: None,
            row: None,
            board: None,
        })
    }
    fn feet(&mut self, x: f64, y: f64, w: f64, d: f64, z: f64, th: f64) {
        let t = th.min(w * 0.16).min(d * 0.16);
        for a in [x + w * 0.07, x + w * 0.93 - t] {
            for b in [y + d * 0.08, y + d * 0.92 - t] {
                self.add([a, b, 0., a + t, b + t, z], self.frame, 0.)
            }
        }
    }
    fn chair(&mut self, x: f64, y: f64, w: f64, d: f64, h: f64, seat: f64, far: bool, bars: usize) {
        self.feet(x, y, w, d, seat * 0.87, 36.);
        self.add([x, y, seat * 0.87, x + w, y + d, seat], self.accent, 50.);
        let v = if far { y + d * 0.92 } else { y };
        for j in 0..bars {
            let step = w / bars as f64;
            let u = x + j as f64 * step;
            self.add(
                [
                    u + step * 0.22,
                    v,
                    seat,
                    u + step * 0.78,
                    v + d * 0.08,
                    h * 0.92,
                ],
                self.frame,
                0.,
            );
        }
        self.add([x, v, h * 0.83, x + w, v + 0.08 * d, h], self.frame, 14.);
    }
    fn board(&mut self, tag: platten::Tag, bounds: [f64; 6], rgb: Color, bevel: f64) {
        let start = self.parts.len();
        self.add(bounds, rgb, bevel);
        if let Some(part) = self.parts.get_mut(start) {
            part.board = Some(tag)
        }
    }
    fn cabinet(&mut self, w: f64, d: f64, h: f64, a: &Asset, opened: Option<usize>) {
        let (pl, t, low, high) = a.inside(w, d, h);
        let Ok(widths) = a.widths(w, t) else { return };
        let back = a.boards.back(t);
        let front = a.boards.front_y(d, t);
        let ft = a.boards.front(t);
        let frame = self.frame;
        let edge = shade(frame, 0.84);
        self.add([0.06 * w, 0.06 * d, 0., 0.94 * w, d * 0.87, pl], edge, 0.);
        for (z, label) in [(pl, "Unterboden"), (h - t, "Oberboden")] {
            self.board((label, 2, 0, 0), [0., 0., z, w, front, z + t], frame, 0.)
        }
        a.back.panels(&widths, a.bays.len(), w, t, |col, l, r| {
            self.board(
                ("Rückwand", 1, col, 0),
                [l, 0., low, r, back, high],
                shade(frame, 0.76),
                0.,
            );
        });
        let mut x = 0.;
        for (i, b) in a.bays.iter().enumerate() {
            let col = i + 1;
            self.board(
                (
                    if i == 0 {
                        "Seite links"
                    } else {
                        "Trennwand links"
                    },
                    0,
                    col,
                    0,
                ),
                [x, back, low, x + t, front, high],
                frame,
                0.,
            );
            x += t;
            let u = x + widths[i];
            let ((low, high), extra) = b.zones(low, high, t);
            let gap = t * 0.09;
            let handle = f64::from(b.handle) / 100.;
            let block = if let (Some(stack), Some((lo, hi))) = (&b.stack, extra) {
                let z = if stack.above { high } else { hi };
                self.board(
                    ("Zwischenboden", 2, col, 0),
                    [x, back, z, u, front, z + t],
                    frame,
                    0.,
                );
                Some((lo, hi, &stack.stops))
            } else if b.front == Front::Drawers {
                Some((low, high, &b.stops))
            } else {
                None
            };
            if let Some((low, high, stops)) = block {
                let mut from = low;
                for (j, stop) in stops
                    .iter()
                    .copied()
                    .chain(std::iter::once(Stop::Ratio(1000)))
                    .enumerate()
                {
                    let to = low + stop.z(high - low);
                    let row = b.drawer((j + 1) as u8);
                    let handle = f64::from(row.height(b)) / 100.;
                    let travel = d * f64::from(row.travel(b)) / 100.;
                    let pull = if opened == Some(i) { travel } else { 0. };
                    let (l, r) = (x + gap, u - gap);
                    let mid = (from + to) / 2.;
                    let w = (r - l) * 0.23;
                    let p = t.min((to - from) * 0.15).min((u - x) * 0.12);
                    let y = back + pull;
                    let end = front + pull;
                    let base = from + gap;
                    let nr = j + 1;
                    self.board(
                        ("Kastenboden", 2, col, nr),
                        [l, y, base, r, end, base + p],
                        frame,
                        0.,
                    );
                    self.board(
                        ("Kasten hinten", 1, col, nr),
                        [l, y, base + p, r, y + p, to - gap],
                        edge,
                        0.,
                    );
                    for (left, label) in [(l, "Kasten links"), (r - p, "Kasten rechts")] {
                        self.board(
                            (label, 0, col, nr),
                            [left, y + p, base + p, left + p, end, to - gap],
                            frame,
                            0.,
                        );
                    }
                    let first = self.parts.len();
                    self.board(
                        ("Schubladenfront", 1, col, nr),
                        [l, end, base, r, end + ft, to - gap],
                        self.main,
                        3.,
                    );
                    let z = mid + (handle - 0.5) * (to - from) * 0.74;
                    self.grip(
                        b,
                        Some(row),
                        [l, end + ft, base, r, d + pull, to - gap],
                        [
                            (l + r - w) / 2.,
                            end + ft,
                            z - p * 0.38,
                            (l + r + w) / 2.,
                            d + pull,
                            z + p * 0.38,
                        ],
                    );
                    for part in &mut self.parts[first..] {
                        part.motion = Some((i, Motion::Slide(travel)));
                        part.row = Some((i, true, (j + 1) as u8));
                    }
                    from = to;
                }
            }
            if b.front != Front::Drawers {
                let z_at = |k: Stop| low + k.z(high - low);
                for (j, &k) in b.stops.iter().enumerate() {
                    let z = z_at(k);
                    let inset = f64::from(b.setback((j + 1) as u8));
                    let half = a.boards.shelf(t.min((high - low) * 0.031)) * 0.5;
                    let first = self.parts.len();
                    self.board(
                        ("Regalboden", 2, col, j + 1),
                        [x, back, z - half, u, front - t * 0.12 - inset, z + half],
                        if b.doors() { frame } else { self.main },
                        0.,
                    );
                    if let Some(part) = self.parts.get_mut(first) {
                        part.row = Some((i, false, (j + 1) as u8));
                    }
                }
                if b.front == Front::Rail {
                    let upper = z_at(b.stops.last().copied().unwrap_or(Stop::Ratio(1000)));
                    let below = z_at(
                        b.stops
                            .iter()
                            .rev()
                            .nth(1)
                            .copied()
                            .unwrap_or(Stop::Ratio(0)),
                    );
                    let z = upper - ((high - low) * 0.065).min((upper - below) / 2.);
                    self.add(
                        [x, d * 0.46, z - t * 0.5, u, d * 0.46 + t, z + t * 0.5],
                        self.accent,
                        6.,
                    );
                }
                if b.doors() {
                    let left = b.front == Front::Left;
                    let off = if left {
                        u - (u - x) * 0.12
                    } else {
                        x + (u - x) * 0.12
                    };
                    let z = low + (high - low) * (0.1 + handle * 0.8);
                    let rh = (high - low).min(1650.) * 0.089;
                    let first = self.parts.len();
                    self.board(
                        (if left { "Tür links" } else { "Tür rechts" }, 1, col, 0),
                        [x + gap, front, low + gap, u - gap, front + ft, high - gap],
                        self.main,
                        3.,
                    );
                    self.grip(
                        b,
                        None,
                        [x + gap, front + ft, low + gap, u - gap, d, high - gap],
                        [
                            off - t * 0.28,
                            front + ft,
                            z - rh,
                            off + t * 0.28,
                            d,
                            z + rh,
                        ],
                    );
                    let angle = f64::from(b.angle).to_radians();
                    let turn = [
                        if left { x } else { u },
                        front,
                        if left { angle } else { -angle },
                    ];
                    for part in &mut self.parts[first..] {
                        part.motion = Some((i, Motion::Swing(turn)));
                        if opened == Some(i) {
                            part.turn = Some(turn);
                        }
                    }
                }
            }
            x = u;
        }
        self.board(
            ("Seite rechts", 0, a.bays.len(), 0),
            [w - t, back, low, w, front, high],
            frame,
            0.,
        );
    }
}
pub(super) fn build(f: &Piece, a: &Asset, form: Form, opened: Option<usize>) -> Vec<Part> {
    let [w, d, h] = f.size.map(|v| 1000. * v);
    let main = f.finish.data().1;
    let frame = a.frame.data().1;
    let accent = a.accent.data().1;
    let light = shade(main, 1.08);
    let dark = shade(main, 0.78);
    let mut m = Builder {
        parts: vec![],
        main,
        frame,
        accent,
    };
    let n = a.count.clamp(1, 12) as usize;
    let k = f64::from(a.lift) / 100.;
    let z = k * h;
    match form {
        Case | WallUnit => m.cabinet(w, d, h, a, opened),
        Lounge | Chaise | Island | Daybed => {
            let day = form == Daybed;
            let split = matches!(form, Chaise | Island);
            let depth = if split { d * 0.55 } else { d };
            let arm = (w * 0.12).min(153.);
            let rear = depth * 0.22;
            let seat = z + (h - z) * if day { 0.55 } else { 0.42 };
            let base = z + (seat - z) * 0.48;
            let edge = if day { 0. } else { arm };
            let step = (w - edge * 2.) / n as f64;
            m.feet(0., 0., w, depth, z, 58.);
            m.add([0., 0., z, w, depth, base], dark, 64.);
            if !day {
                for x in [0., w - arm] {
                    m.add(
                        [x, 0., base, x + arm, depth, seat + (h - seat) * 0.46],
                        main,
                        64.,
                    );
                }
            }
            for i in 0..n {
                let x = edge + i as f64 * step;
                let ext = split
                    && (i == if a.reverse { n - 1 } else { 0 } || form == Island && i == n - 1);
                let front = if ext { d } else { depth };
                if ext {
                    m.feet(x, depth, step, d - depth, z, 58.);
                    m.add([x, depth, z, x + step, d, base], dark, 46.);
                }
                let gap = step.min(410.) * 0.008;
                m.add(
                    [
                        x + gap,
                        if day { 0. } else { rear },
                        base,
                        x + step - gap,
                        front,
                        seat,
                    ],
                    light,
                    68.,
                );
                if !day {
                    m.add([x + gap, 0., base, x + step - gap, rear, h], main, 58.);
                    m.add(
                        [
                            x + gap,
                            rear * 0.96,
                            seat,
                            x + step - gap,
                            rear * 1.14,
                            seat + (h - seat) * 0.4,
                        ],
                        main,
                        36.,
                    );
                }
            }
            if day {
                let x = if a.reverse { w * 0.83 } else { 0. };
                m.add([x, 0., seat, x + w * 0.17, d, h], accent, 82.);
            } else if n > 1 {
                for x in [arm, w - arm - step * 0.5] {
                    m.add(
                        [
                            x,
                            rear * 1.16,
                            seat,
                            x + step * 0.5,
                            rear * 1.74,
                            seat + (h - seat) * 0.73,
                        ],
                        accent,
                        56.,
                    );
                }
            }
        }
        SlatChair | Shell => {
            m.chair(0., 0., w, d, h, z, false, n);
            m.parts[4].rgb = main;
            if form == Shell {
                m.add([0., d * 0.08, z, w, d * 0.19, h], main, 45.);
                for x in [0., w * 0.92] {
                    m.add(
                        [x, d * 0.19, z, x + w * 0.08, d * 0.81, z + (h - z) * 0.45],
                        main,
                        30.,
                    );
                }
            }
        }
        Stool | CoffeeTable | Oval | Pedestal | Trestle => {
            let under = h - z;
            let ellipse = matches!(form, Stool | Oval | Pedestal);
            m.add(
                [0., 0., under, w, d, h],
                main,
                if ellipse { -1. } else { 19. },
            );
            if form == CoffeeTable || form == Oval || form == Stool {
                let r = w.min(d) * 0.05;
                for i in 0..n {
                    let (s, c) = (std::f64::consts::TAU * (i as f64 + 0.5) / n as f64).sin_cos();
                    let m1: f64 = if ellipse { 0.34 } else { 0.53 };
                    let x = w * (0.5 + c * m1.min(0.43 / c.abs()));
                    let y = d * (0.5 + s * m1.min(0.43 / s.abs()));
                    m.add([x - r, y - r, 0., x + r, y + r, under], frame, -1.);
                }
            } else {
                for i in 0..n {
                    let x = w * (i as f64 + 0.5) / n as f64;
                    let r = (w / n as f64).min(d);
                    if form == Pedestal {
                        m.add(
                            [x - r * 0.29, d * 0.24, 0., x + r * 0.29, d * 0.76, h * 0.05],
                            frame,
                            -1.,
                        );
                        m.add(
                            [
                                x - r * 0.095,
                                d * 0.405,
                                h * 0.05,
                                x + r * 0.095,
                                d * 0.595,
                                under,
                            ],
                            frame,
                            -1.,
                        );
                    } else {
                        m.add(
                            [x - r * 0.056, d * 0.06, 0., x + r * 0.056, d * 0.94, under],
                            frame,
                            14.,
                        );
                    }
                }
            }
            if form == CoffeeTable {
                for x in [w * 0.20, w * 0.76] {
                    m.add(
                        [x, d * 0.28, under * 0.32, x + w * 0.04, d * 0.72, under],
                        frame,
                        4.,
                    );
                }
                m.add(
                    [
                        w * 0.18,
                        d * 0.18,
                        under * 0.24,
                        w * 0.82,
                        d * 0.82,
                        under * 0.32,
                    ],
                    accent,
                    14.,
                );
            }
        }
        Group | Banquette | Office | Study | ReturnDesk => {
            let dining = matches!(form, Group | Banquette);
            let start = if dining { d * 0.255 } else { 0. };
            let end = if dining { d * 0.745 } else { d * 0.54 };
            let plate = z * 0.94;
            let pedestal = form == ReturnDesk;
            let side = if pedestal { w * 0.27 } else { 0. };
            let left = if a.reverse { 0. } else { side };
            let usable = w - side;
            m.feet(left, start, usable, end - start, plate, 48.);
            m.add([0., start, plate, w, end, z], main, 22.);
            if pedestal {
                let x = if a.reverse { w - side } else { 0. };
                m.add([x, 0., 0., x + side, end * 0.94, plate], frame, 8.);
                for i in 0..n {
                    let step = plate / n as f64;
                    let level = i as f64 * step;
                    m.add(
                        [
                            x,
                            end * 0.94,
                            level + step * 0.02,
                            x + side,
                            end,
                            level + step * 0.98,
                        ],
                        main,
                        5.,
                    );
                    m.add(
                        [
                            x + side * 0.33,
                            end,
                            level + step * 0.7,
                            x + side * 0.67,
                            end + d * 0.016,
                            level + step * 0.78,
                        ],
                        frame,
                        4.,
                    );
                }
            }
            if form == Study {
                m.add([0., 0., z, w, d * 0.018, h], frame, 0.);
                for i in 0..=n {
                    let x = (w - 19f64.min(w * 0.06)) * i as f64 / n as f64;
                    m.add(
                        [
                            x,
                            d * 0.018,
                            z,
                            x + 19f64.min(w * 0.06),
                            d * 0.205,
                            h - (h - z) * 0.06,
                        ],
                        frame,
                        0.,
                    );
                }
                m.add([0., 0., h - (h - z) * 0.06, w, d * 0.21, h], main, 9.);
            }
            let seats = if pedestal || form == Study { 1 } else { n };
            let bay = usable / seats as f64;
            let width = (bay * 0.79).min(510.);
            let height = if form == Study { z * 1.14 } else { h };
            for far in [false, true] {
                if !dining && !far {
                    continue;
                }
                let depth = if far { d - end } else { start };
                let y = if far { d - depth * 0.99 } else { 0. };
                if form == Banquette && far == a.reverse {
                    m.feet(0., y, w, depth * 0.94, z * 0.52, 42.);
                    m.add(
                        [0., y, z * 0.52, w, y + depth * 0.94, z * 0.62],
                        accent,
                        35.,
                    );
                    let back = if far { d - depth * 0.08 } else { 0. };
                    m.add([0., back, z * 0.62, w, back + depth * 0.08, h], frame, 16.);
                } else {
                    for i in 0..seats {
                        m.chair(
                            left + (i as f64 + 0.5) * bay - width / 2.,
                            y,
                            width,
                            depth * 0.99,
                            height,
                            z * 0.62,
                            far,
                            3,
                        );
                    }
                }
            }
        }
        Timber | Upholstered | Bunk => {
            let bunk = form == Bunk;
            let panel = w * if bunk { 0.053 } else { 0.03 };
            let depth = d * 0.056;
            let high = if bunk { h * 0.81 } else { h };
            if bunk {
                for x in [0., w - panel] {
                    for y in [0., d - depth] {
                        m.add([x, y, 0., x + panel, y + depth, h], frame, 4.);
                    }
                }
                let x = if a.reverse { w - panel } else { 0. };
                for i in 0..n {
                    let at = h * (i + 1) as f64 * 0.81 / (n + 1) as f64;
                    m.add(
                        [x, 0.65 * d, at, x + panel, 0.87 * d, at + h * 0.021],
                        frame,
                        0.,
                    );
                }
                for y in [d * 0.63, d * 0.87] {
                    m.add([x, y, 0., x + panel, y + d * 0.02, h], frame, 0.);
                }
                for x in [0., w - panel] {
                    m.add([x, depth, h * 0.93, x + panel, d * 0.63, h], frame, 4.);
                }
            } else {
                m.feet(0., depth, w, d - depth, z, 65.);
                for i in 0..n {
                    let step = w / n as f64;
                    let x = step * i as f64;
                    let gap = step * if form == Timber { 0.10 } else { 0.008 };
                    m.add(
                        [x + gap, 0., z, x + step - gap, depth, h],
                        if form == Timber { frame } else { main },
                        if form == Timber { 7. } else { 40. },
                    );
                }
                m.add([0., 0., z, w, depth, z + (h - z) * 0.24], frame, 0.);
            }
            for at in if bunk { vec![z, h * 0.65] } else { vec![z] } {
                let unit = if bunk { high * 0.39 } else { h - z };
                let top = at + unit * 0.42;
                m.add([0., depth, at, w, d, at + unit * 0.21], frame, 12.);
                m.add(
                    [panel, depth, at + unit * 0.21, w - panel, d * 0.99, top],
                    accent,
                    42.,
                );
                m.add(
                    [
                        panel,
                        0.31 * d,
                        top,
                        w - panel,
                        0.99 * d,
                        top + unit * 0.071,
                    ],
                    main,
                    44.,
                );
                m.add(
                    [
                        panel,
                        0.28 * d,
                        top + unit * 0.071,
                        w - panel,
                        0.36 * d,
                        top + unit * 0.12,
                    ],
                    light,
                    28.,
                );
                let pillows = if f.family == Family::Bed { 2 } else { 1 };
                for i in 0..pillows {
                    let seg = w / pillows as f64;
                    let x = i as f64 * seg;
                    m.add(
                        [
                            x + seg * 0.1,
                            d * 0.08,
                            top,
                            x + seg * 0.9,
                            d * 0.265,
                            top + unit * 0.15,
                        ],
                        accent,
                        84.,
                    );
                }
            }
        }
        SlatBench | CushionBench | Hall => {
            let hall = form == Hall;
            let seat = if hall { z } else { h };
            let low = if hall { seat * 0.88 } else { h - z };
            m.feet(0., 0., w, d, low, 46.);
            for x in [w * 0.07, w * 0.90] {
                m.add([x, 0., low * 0.84, x + w * 0.03, d, low], frame, 0.);
            }
            if hall {
                m.add([0., 0., low, w, d, seat], main, 13.);
                m.add([0., 0., seat, w, d * 0.072, h], main, 5.);
                m.add([0., d * 0.072, h * 0.93, w, d * 0.76, h * 0.95], frame, 4.);
                for i in 0..n {
                    let x = w * (i as f64 + 0.5) / n as f64;
                    let r = (w / n as f64) * 0.05;
                    m.add(
                        [x - r, d * 0.072, h * 0.805, x + r, d * 0.29, h * 0.82],
                        accent,
                        3.,
                    );
                    m.add(
                        [x - r, d * 0.25, h * 0.82, x + r, d * 0.29, h * 0.84],
                        accent,
                        3.,
                    );
                }
            } else if form == SlatBench {
                for i in 0..n {
                    let y = (d - d / n as f64 * 0.91) * i as f64 / (n - 1).max(1) as f64;
                    m.add([0., y, low, w, y + d / n as f64 * 0.91, h], main, 10.);
                }
            } else {
                m.add([0., 0., low * 0.85, w, d, low], frame, 8.);
                for i in 0..n {
                    let u = w / n as f64;
                    m.add(
                        [u * (i as f64 + 0.01), 0., low, u * (i as f64 + 0.99), d, h],
                        main,
                        48.,
                    );
                }
            }
        }
    }
    m.parts
}
