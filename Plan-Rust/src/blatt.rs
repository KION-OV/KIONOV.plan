//! Fensteranschlüsse in Millimetern. Das Profil ist eine freie Detailstudie.
//! Lokale Achsen: x von der Außen- zur Innenfläche, z von der Rohbaukante
//! in die Öffnung. Nur die Projektion und der Ausbau wechseln je Schnitt.
use crate::detail::{Basis, Cut, Spec};
use crate::papier::Bild;
type P = [f32; 2];
const NONE: u32 = 0xffff_ffff;
const INK: u32 = 0x192631;
const SUB: u32 = 0x455b6b;
const RULE: u32 = 0x7d919e;
const FINE: u32 = 0x9caab1;
const PAPER: u32 = 0xffffff;
const TEAL: u32 = 0x00788c;
const OUT: u32 = 0x008595;
const IN: u32 = 0xa35033;
const WOOL: u32 = 0xfaf0d5;
const FIBRE: u32 = 0xb59654;
const GLASS: u32 = 0xb8e0e9;
const FRAME: u32 = 0xe0e8ec;
const HATCH: u32 = 0x9aa9ae;

// Indizes in detail::FIELDS. Ein Maß gehört zum Bauteil, auch wenn
// mehrere Schichten oder Fugen zufällig denselben Zahlenwert haben.
const OUTSIDE: usize = 0;
const INSULATION: usize = 1;
const CORE: usize = 2;
const INSIDE: usize = 3;
const FRAME_DEPTH: usize = 4;
const RECESS: usize = 5;
const GAP: usize = 6;
const OVERLAP: usize = 7;
const GLASS_DEPTH: usize = 8;
const PROJECTION: usize = 9;
const SLOPE: usize = 10;

fn n(v: f32) -> String {
    if (v - v.round()).abs() < 0.005 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}").replace('.', ",")
    }
}
fn level(mm: f32) -> String {
    let t = if mm.abs() < 0.5 {
        "±0,000".to_owned()
    } else {
        format!("{:+.3}", mm / 1000.).replace('.', ",")
    };
    format!("{t} m")
}
fn cross(b: &mut Bild, x: f32, y: f32) {
    b.line([x - 3.6, y + 3.6], [x + 3.6, y - 3.6], 1.45, INK);
}
fn chain(b: &mut Bild, points: &[(f32, f32)], y: f32, above: bool, fields: &[Option<usize>]) {
    if points.len() < 2 {
        return;
    }
    debug_assert_eq!(fields.len(), points.len() - 1);
    let ytext = y + if above { -12. } else { 12. };
    let mut last_text = -100.;
    for &(x, _) in points {
        b.line([x, y - 6.], [x, y + 6.], 0.7, RULE);
        cross(b, x, y);
    }
    for (j, pair) in points.windows(2).enumerate() {
        let (a, t) = pair[0];
        let (z, q) = pair[1];
        b.line([a, y], [z, y], 0.78, SUB);
        let text = n(q - t);
        let need = 9. * text.len() as f32 + 8.;
        let mut x = (a + z) * 0.5;
        if z - a < need {
            if j == 0 {
                x = a - need * 0.52;
            } else if j + 2 == points.len() {
                x = z + need * 0.52;
            }
        }
        x = x.max(last_text + need * 0.5 + 5.);
        last_text = x + need * 0.5;
        b.text(x, ytext, text, 13., INK, true, 0);
        if let Some(k) = fields[j] {
            b.param(k);
        }
    }
}
fn extend(b: &mut Bild, x: f32, a: f32, z: f32) {
    b.line([x, a], [x, z], 0.63, FINE);
}
fn note(b: &mut Bild, left: bool, y: f32, main: &str, sub: &str, q: P, col: u32) {
    // Freie Textspalten außerhalb des Bauteils. Hinweise verlaufen in
    // der Reihenfolge ihrer Schnittpunkte und enden exakt am Material.
    let (a, k, tx, elbow, dir) = if left {
        (28., 207., 41., 218., 1.)
    } else {
        (972., 793., 803., 782., -1.)
    };
    b.line([a, y], [k, y], 0.72, RULE);
    let pivot = [elbow, y];
    b.line([k, y], pivot, 0.72, RULE);
    let end = [q[0] - dir * 6., q[1]];
    b.line(pivot, end, 0.78, SUB);
    b.line(end, q, 0.85, SUB);
    b.circle(q, 2.7, col, 0xffffff, 0.65);
    b.rect(
        if left { 28. } else { 792. },
        y - 17.,
        5.3,
        9.,
        col,
        NONE,
        0.,
    );
    b.text(tx, y - 12., main, 13.2, INK, true, -1);
    b.text(tx, y + 12.5, sub, 12.25, SUB, false, -1);
}
fn zone(b: &mut Bild, x: f32, y: f32, t: &str, dir: f32) {
    b.text(x, y, t, 12., TEAL, true, if dir > 0. { -1 } else { 1 });
    let a = x + dir * 68.;
    let c = a + dir * 30.;
    b.line([a, y], [c, y], 1.1, TEAL);
    b.line([c, y], [c - dir * 6., y - 3.], 1.1, TEAL);
    b.line([c, y], [c - dir * 6., y + 3.], 1.1, TEAL);
}

#[derive(Copy, Clone)]
enum View {
    Sill,
    Head,
    Jamb,
}
struct Drawing<'a> {
    b: &'a mut Bild,
    view: View,
    ox: f32,
    oy: f32,
    k: f32,
    wall: f32,
    end: f32,
    /// Profilkammern zeichnen.
    fein: bool,
}
impl Drawing<'_> {
    fn p(&self, x: f32, z: f32) -> P {
        let (u, v) = match self.view {
            View::Sill => (x, -z),
            View::Head => (x, z),
            View::Jamb => (z, x),
        };
        [self.ox + u * self.k, self.oy + v * self.k]
    }
    fn line(&mut self, a: P, c: P, w: f32, col: u32) {
        self.b.line(self.p(a[0], a[1]), self.p(c[0], c[1]), w, col);
    }
    fn trace(&mut self, pts: &[P], w: f32, col: u32) {
        for v in pts.windows(2) {
            self.line(v[0], v[1], w, col);
        }
    }
    fn dash(&mut self, a: P, c: P, w: f32, col: u32) {
        let (dx, dz) = (c[0] - a[0], c[1] - a[1]);
        let len = dx.hypot(dz) * self.k;
        if len < 0.1 {
            return;
        }
        let f = |v: f32| [a[0] + dx * v / len, a[1] + dz * v / len];
        let mut u = 0.;
        while u < len {
            self.line(f(u), f((u + 4.5).min(len)), w, col);
            u += 7.8;
        }
    }
    fn poly(&mut self, pts: &[P], fill: u32, stroke: u32, w: f32) {
        let pts = pts.iter().map(|u| self.p(u[0], u[1])).collect::<Vec<_>>();
        self.b.poly(&pts, fill, stroke, w);
    }
    fn rect(&mut self, x: f32, z: f32, x1: f32, z1: f32, col: u32, stroke: u32, w: f32) {
        let a = self.p(x, z);
        let c = self.p(x1, z1);
        let (dx, dy) = ((c[0] - a[0]).abs(), (c[1] - a[1]).abs());
        if dx > 0.05 && dy > 0.05 {
            self.b
                .rect(a[0].min(c[0]), a[1].min(c[1]), dx, dy, col, stroke, w);
        }
    }
    fn hole(&mut self, x: f32, z: f32, x1: f32, z1: f32) {
        if self.fein && x1 > x && z1 > z {
            self.rect(x, z, x1, z1, PAPER, INK, 0.8);
        }
    }
    fn dot(&mut self, x: f32, z: f32, r: f32, col: u32, stroke: u32, w: f32) {
        self.b.circle(self.p(x, z), r * self.k, col, stroke, w);
    }
    // Parallele Schraffur mit exakten Schnittpunkten, auch unter Gefälle.
    fn hatch(&mut self, ring: &[P], slope: f32, step: f32, col: u32) {
        let f = |p: P| p[1] - slope * p[0];
        let lo = ring.iter().map(|&p| f(p)).fold(f32::INFINITY, f32::min);
        let high = ring.iter().map(|&p| f(p)).fold(f32::NEG_INFINITY, f32::max);
        let mut level = lo + step * 0.46;
        while level < high {
            let mut first = None;
            for j in 0..ring.len() {
                let a = ring[j];
                let c = ring[(j + 1) % ring.len()];
                let (u, v) = (f(a), f(c));
                if (u > level) != (v > level) {
                    let t = (level - u) / (v - u);
                    let q = [a[0] + t * (c[0] - a[0]), a[1] + t * (c[1] - a[1])];
                    if let Some(p) = first {
                        self.line(p, q, 0.6, col);
                        break;
                    }
                    first = Some(q);
                }
            }
            level += step;
        }
    }
    // Schleifen zwischen beiden Begrenzungen der Dämmlage. u und v liegen
    // normiert quer zur Schicht und längs der Schicht.
    fn loops(&mut self, ring: [P; 4], count: usize, col: u32) {
        let at = |u: f32, v: f32| {
            let f = |i: usize| {
                (1. - v) * ((1. - u) * ring[0][i] + u * ring[1][i])
                    + v * ((1. - u) * ring[3][i] + u * ring[2][i])
            };
            [f(0), f(1)]
        };
        let mut prev = at(0.5, 0.);
        for j in 1..=count * 16 {
            let t = j as f32 / 16.;
            let a = t * std::f32::consts::TAU;
            let u = 0.5 + 0.474 * a.sin();
            let v = (t - 0.123 * (2. * a).sin()) / count as f32;
            let q = at(u, v.clamp(0., 1.));
            self.line(prev, q, 0.78, col);
            prev = q;
        }
    }
    fn leader(&mut self, left: bool, y: f32, main: &str, sub: &str, x: f32, z: f32, col: u32) {
        let q = self.p(x, z);
        note(self.b, left, y, main, sub, q, col);
    }
}

// Kleine unregelmäßige Zuschlagkörner für Beton. Festes Muster für Druck und Bildschirm.
fn concrete(d: &mut Drawing, x: f32, w: f32, z: f32, h: f32) {
    let mut state = 0x83a1_2f29_u32;
    let mut rnd = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        state as f32 / u32::MAX as f32
    };
    let count = ((w * h * d.k * d.k / 395.) as usize).min(225);
    for _ in 0..count {
        let q = (1.1 + rnd() * 2.9) / d.k;
        if h < q * 4. || w < q * 4. {
            continue;
        }
        let u = x + q * 2. + rnd() * (w - q * 4.);
        let v = z + q * 2. + rnd() * (h - q * 4.);
        if rnd() > 0.44 {
            let sign = if rnd() > 0.5 { 1. } else { -1. };
            d.poly(
                &[
                    [u - q, v],
                    [u + q * 0.4, v + q * sign],
                    [u + q, v - q * sign],
                ],
                NONE,
                HATCH,
                0.6,
            );
        } else {
            d.dot(u, v, 0.62 / d.k, HATCH, NONE, 0.);
        }
    }
}
fn layers(d: &mut Drawing, s: &Spec) {
    let wall = d.wall;
    let x = s.outside;
    let y = x + s.insulation;
    let z = y + s.core;
    let t = s.total();
    let r = s.recess;
    let step = 7.6 / d.k;
    let sill = matches!(d.view, View::Sill);
    let head = matches!(d.view, View::Head);
    let bank = |a: f32| s.gap + 14. - (r - a) * s.slope.to_radians().tan();
    let top = |a: f32| if sill { (bank(a) - 10.).min(0.) } else { 0. };
    let panel = |a: f32, b: f32| [[a, top(a)], [b, top(b)], [b, -wall], [a, -wall]];
    for (a, b) in [(0., x), (z, t)] {
        let coat = panel(a, b);
        d.poly(&coat, 0xeeeae4, INK, 1.);
        d.hatch(&coat, -0.86, step * 0.64, 0xa69b8a);
    }
    let wool = panel(x, y);
    d.poly(&wool, if s.wood { 0xf6e6c9 } else { WOOL }, INK, 1.05);
    if s.wood {
        d.hatch(&wool, 0.73, step, FIBRE);
        d.hatch(&wool, -0.73, step * 2.35, 0xd1b47e);
    } else {
        let bays = (s.insulation * d.k / 115.).ceil().max(1.) as usize;
        for i in 0..bays {
            let a = x + s.insulation * i as f32 / bays as f32;
            let b = x + s.insulation * (i + 1) as f32 / bays as f32;
            let band = [[a, top(a)], [b, top(b)], [b, -wall], [a, -wall]];
            d.loops(band, ((wall * d.k / 24.).round() as usize).max(3), FIBRE);
            if i > 0 {
                d.dash([a, top(a)], [a, -wall], 0.57, FIBRE);
            }
        }
    }
    let core = panel(y, z);
    d.poly(&core, 0xf2f4f4, INK, 1.1);
    use crate::detail::material::System;
    if s.material() == System::Reinforced {
        d.hatch(&core, 1., step * 4.5, 0xc0c9cc);
        concrete(d, y, s.core, -wall, wall + top(y));
    } else if s.material() == System::Masonry {
        d.hatch(&core, 1., step * 1.52, HATCH);
        let mut h = if head { 114_f32.min(wall * 0.6) } else { 83. };
        while h < wall {
            d.rect(y, -h - 1., z, -h + 1., PAPER, RULE, 0.6);
            h += 84.;
        }
        if head {
            let height = 114_f32.min(wall * 0.6);
            d.rect(y, -height, z, 0., 0xe9edef, INK, 1.1);
            concrete(d, y, s.core, -height, height);
        }
    } else {
        let material = s.material();
        d.hatch(
            &core,
            if material == System::Clt { 0.5 } else { 1. },
            step * 1.6,
            material.color(),
        );
        if material.envelope() {
            d.hatch(&core, -1., step * 2.9, material.color());
        }
    }
    d.line([0., top(0.)], [0., -wall], 1.65, INK);
    d.line([t, 0.], [t, -wall], 1.65, INK);
    // Zeichenbruch an der abgeschnittenen Wand.
    let m = (x + y) * 0.5;
    let k = 1. / d.k;
    let path = [
        [0., -wall],
        [m - 9. * k, -wall],
        [m - 4. * k, -wall + 6. * k],
        [m + 3. * k, -wall - 6. * k],
        [m + 8. * k, -wall],
        [t, -wall],
    ];
    d.trace(&path, 3.8, PAPER);
    d.trace(&path, 0.93, INK);
}

fn seal(d: &mut Drawing, s: &Spec) {
    let r = s.recess;
    let u = r + s.frame;
    let g = s.gap;
    let e = s.total();
    let filler = [[r, 0.], [r, g], [u, g], [u, 0.]];
    d.poly(&filler, 0xf7edd6, INK, 0.9);
    d.loops(filler, ((s.frame / 10.).round() as usize).max(4), FIBRE);
    if matches!(d.view, View::Sill) {
        // Druckstück in der Montagefuge. Die Auflagerbreite ist beispielhaft.
        let a = r + s.frame * 0.34;
        let b = r + s.frame * 0.66;
        d.rect(a, 0., b, g, 0xabb9c0, INK, 0.9);
        d.hatch(&[[a, 0.], [a, g], [b, g], [b, 0.]], -1., 5.6, SUB);
        let x = -s.projection;
        let tan = s.slope.to_radians().tan();
        let bank = |q: f32| g + 14. - (r - q) * tan;
        let z = bank(x);
        let pad = 8_f32.min(s.outside);
        // Unterlage unter der geneigten, zweifach gekanteten Außenbank.
        let layer = [
            [pad, bank(pad) - 2.5],
            [r, bank(r) - 2.5],
            [r, 0.],
            [pad, (bank(pad) - 10.).min(0.)],
        ];
        d.poly(&layer, WOOL, INK, 0.9);
        d.hatch(&layer, -0.84, 8. / d.k, FIBRE);
        d.trace(
            &[
                [r, g + 24.],
                [r - 2., g + 24.],
                [r - 2., bank(r)],
                [x, z],
                [x, z - 23.],
                [x + 5., z - 27.],
                [x + 7., z - 25.],
            ],
            3.8,
            INK,
        );
        d.trace(
            &[
                [r - 2., g + 24.],
                [r - 2., bank(r)],
                [x, z],
                [x, z - 23.],
                [x + 5., z - 27.],
            ],
            1.65,
            0xafbdc4,
        );
        d.trace(
            &[
                [x + 7., z - 1.],
                [x + 8., z - 9.],
                [x + 14., z - 9.],
                [x + 14., z + 14. * tan - 2.],
            ],
            1.,
            SUB,
        );
        d.line(
            [x + 14., z + 14. * tan - 2.],
            [r - 3., bank(r) - 2.],
            1.,
            SUB,
        );
        d.dash([x, z], [r, z], 0.72, RULE);
        // Fertige Innenbank mit einer gefasten Vorderkante und Mörtelbett.
        let lower = g + 2.;
        d.rect(u, 0., e, lower, 0xe6e1d8, INK, 0.95);
        d.hatch(
            &[[u, 0.], [u, lower], [e, lower], [e, 0.]],
            0.85,
            8. / d.k,
            0xa69b8a,
        );
        let plate = [
            [u + 2., lower],
            [u + 2., lower + 16.],
            [e + 19., lower + 16.],
            [e + 22., lower + 13.],
            [e + 22., lower],
        ];
        d.poly(&plate, 0xe1e7eb, INK, 1.25);
        d.line([u + 2., lower + 13.], [e + 22., lower + 13.], 0.58, RULE);
        d.rect(u, lower, u + 2., lower + 16., INK, NONE, 0.);
        d.trace(
            &[
                [r - 2.6, g + 10.],
                [r - 2.6, 2.4],
                [r - 7., 2.4],
                [r - 10., 5.],
                [r - 13., 2.5],
                [(r - 32.).max(1.), 2.5],
            ],
            2.25,
            OUT,
        );
    } else {
        let height = s.gap + s.overlap;
        let coat = s.outside.min(height * 0.46).min(9.);
        let j = (r - 3.).max(1.);
        let slab = [[0., 0.], [0., height - coat], [j, height - coat], [j, 0.]];
        d.poly(&slab, WOOL, INK, 1.);
        if height - coat > 6. {
            d.loops(slab, ((r * d.k / 18.).round() as usize).max(2), FIBRE);
        }
        d.rect(0., height - coat, j, height, 0xefe9e2, INK, 1.);
        d.hatch(
            &[
                [0., height - coat],
                [0., height],
                [j, height],
                [j, height - coat],
            ],
            0.9,
            5. / d.k,
            0xb4a58c,
        );
        d.rect(j, 0., r, height, 0x4a5b65, INK, 0.75);
        d.trace(
            &[
                [r - 2., height - 1.],
                [r - 2., 2.],
                [r - 6., 2.],
                [r - 9., 5.],
                [r - 12., 2.],
                [(r - 36.).max(0.), 2.],
            ],
            2.5,
            OUT,
        );
        let cover = s.inside.min(g + 10.);
        d.rect(u, 0., e, cover, 0xf0ede9, INK, 1.);
        d.hatch(
            &[[u, 0.], [u, cover], [e, cover], [e, 0.]],
            0.85,
            5. / d.k,
            0xb4a58c,
        );
        d.rect(u, 0., u + 2.6, cover, INK, NONE, 0.);
        if matches!(d.view, View::Head) {
            // Putzabschluss am Sturz mit vorgezogener Tropfkante.
            d.trace(
                &[
                    [0., height - 20.],
                    [0., height],
                    [-5., height + 4.],
                    [-5., height + 10.],
                    [1., height + 6.],
                    [3., height],
                    [18., height],
                ],
                1.8,
                INK,
            );
            d.line([1., height - 2.], [18., height - 2.], 0.9, SUB);
        } else {
            d.trace(&[[0., height - 26.], [0., height], [19., height]], 1.9, INK);
            d.dash([3., height - 28.], [3., height - 3.], 0.83, SUB);
        }
    }
    let leg = ((e - u) * 0.78).min(40.);
    d.trace(
        &[
            [u + 1.6, g + 6.],
            [u + 1.6, 2.],
            [u + leg * 0.21, 2.],
            [u + leg * 0.31, 5.],
            [u + leg * 0.43, 2.],
            [u + leg, 2.],
        ],
        2.45,
        IN,
    );
}

// Blendrahmen, zwei Falze, Kammern, Dichtlippen, Flügel, Glasleiste und Abstandhalter.
fn profile(d: &mut Drawing, s: &Spec) {
    let r = s.recess;
    let f = s.frame;
    let g = s.gap;
    let x = |q: f32| r + q * f;
    let z = |q: f32| g + q;
    d.rect(r, z(0.), x(1.), z(42.), FRAME, INK, 1.35);
    d.poly(
        &[
            [r, z(41.)],
            [r, z(56.)],
            [x(0.055), z(62.)],
            [x(0.16), z(62.)],
            [x(0.16), z(41.)],
        ],
        FRAME,
        INK,
        1.28,
    );
    d.line([r + 1., z(42.)], [x(0.16) - 1., z(42.)], 2.1, FRAME);
    d.hole(r + 2.6, z(3.), x(0.15) - 1.5, z(36.));
    d.hole(r + 2.6, z(39.), x(0.16) - 2., z(54.));
    d.hole(x(0.18), z(2.6), x(0.32), z(17.));
    d.hole(x(0.18), z(20.), x(0.32), z(39.));
    d.hole(x(0.35), z(3.), x(0.68), z(39.));
    d.hole(x(0.71), z(3.), x(0.83), z(26.));
    d.hole(x(0.86), z(3.), x(1.) - 2.6, z(26.));
    d.hole(x(0.71), z(29.), x(1.) - 2.6, z(39.));
    d.trace(
        &[
            [x(0.40), z(30.)],
            [x(0.40), z(6.)],
            [x(0.64), z(6.)],
            [x(0.64), z(30.)],
        ],
        2.25,
        SUB,
    );
    d.dash([x(0.515), z(4.)], [x(0.515), z(37.)], 0.7, RULE);
    d.poly(
        &[
            [x(0.135), z(61.)],
            [x(0.19), z(66.)],
            [x(0.22), z(59.)],
            [x(0.16), z(55.)],
        ],
        INK,
        INK,
        0.72,
    );
    d.poly(
        &[
            [x(0.5), z(42.)],
            [x(0.57), z(42.)],
            [x(0.62), z(48.)],
            [x(0.55), z(46.)],
        ],
        INK,
        INK,
        0.75,
    );

    let (a, b, ga, gb) = wings(s);
    let w = b - a;
    d.rect(a, z(47.), b, z(88.), FRAME, INK, 1.4);
    d.rect(b - 8., z(32.), b, z(47.), FRAME, INK, 1.05);
    d.line([b - 7., z(47.)], [b - 1., z(47.)], 2.0, FRAME);
    d.poly(
        &[[b - 8., z(33.)], [b - 11., z(38.)], [b - 8., z(43.)]],
        INK,
        INK,
        0.8,
    );
    d.hole(a + 2.8, z(50.), a + w * 0.21, z(74.));
    d.hole(a + w * 0.21 + 2.4, z(50.), a + w * 0.70, z(74.));
    d.hole(a + w * 0.70 + 2.4, z(50.), b - 2.7, z(74.));
    d.hole(a + 2.8, z(77.), b - 2.7, z(85.));
    d.trace(
        &[
            [a + w * 0.30, z(54.)],
            [a + w * 0.30, z(70.)],
            [a + w * 0.64, z(70.)],
            [a + w * 0.64, z(54.)],
        ],
        2.,
        SUB,
    );
    d.line([a + 0.22 * w, z(77.)], [a + 0.22 * w, z(85.)], 1., INK);
    d.line([a + 0.72 * w, z(77.)], [a + 0.72 * w, z(85.)], 1., INK);
    d.dot(a + 0.46 * w, z(62.), 2.9, PAPER, SUB, 1.0);
    d.line(
        [a + 0.46 * w - 2., z(62.)],
        [a + 0.46 * w + 2., z(62.)],
        0.85,
        SUB,
    );
    d.line([a + 0.46 * w, z(60.)], [a + 0.46 * w, z(64.)], 0.85, SUB);

    d.poly(
        &[
            [a, z(88.)],
            [a, z(101.)],
            [ga - 3., z(105.)],
            [ga - 3., z(88.)],
        ],
        FRAME,
        INK,
        1.25,
    );
    d.poly(
        &[
            [gb + 3., z(88.)],
            [gb + 3., z(105.)],
            [b - 5., z(103.)],
            [b, z(98.)],
            [b, z(88.)],
        ],
        FRAME,
        INK,
        1.25,
    );
    d.hole(a + 2.4, z(91.), ga - 5.3, z(99.));
    d.hole(gb + 5.4, z(91.), b - 2.5, z(98.));
    d.rect(ga - 1., z(88.), gb + 1., z(92.), 0x62747d, INK, 0.9);
    let thick = (s.glass * 0.14).min(4.);
    let mid = (ga + gb) * 0.5;
    let pane_z = z(92.);
    let end = d.end;
    d.rect(ga, pane_z, gb, end, 0xf5fbfe, NONE, 0.);
    for xx in [ga, mid - thick * 0.5, gb - thick] {
        d.rect(xx, pane_z, xx + thick, end, GLASS, 0x296177, 0.83);
        d.line(
            [xx + thick * 0.34, z(100.)],
            [xx + thick * 0.34, end],
            0.62,
            0xffffff,
        );
    }
    for (a, b) in [
        (ga + thick, mid - thick * 0.5),
        (mid + thick * 0.5, gb - thick),
    ] {
        d.rect(a, z(92.), b, z(100.), 0x738a98, INK, 0.8);
        d.hole(a + 1.15, z(93.7), b - 1.15, z(98.4));
        d.line([a, z(101.3)], [b, z(101.3)], 1.0, SUB);
    }
    for (q, sign) in [(ga, -1.), (gb, 1.)] {
        d.poly(
            &[[q, z(100.)], [q + sign * 5.2, z(104.)], [q, z(109.)]],
            INK,
            INK,
            0.65,
        );
    }
    let h = 1. / d.k;
    let cut = [
        [ga - 4. * h, end],
        [mid - 7. * h, end],
        [mid - 3. * h, end - 4. * h],
        [mid + 3. * h, end + 4. * h],
        [mid + 7. * h, end],
        [gb + 4. * h, end],
    ];
    d.trace(&cut, 2.4, PAPER);
    d.trace(&cut, 0.88, INK);
}
pub(crate) fn wings(s: &Spec) -> (f32, f32, f32, f32) {
    let a = s.recess + 0.20 * s.frame;
    let b = (s.recess + s.frame + 10.).max(a + s.glass + 22.);
    let ga = (a + b - s.glass) * 0.5;
    (a, b, ga, ga + s.glass)
}

fn datum(b: &mut Bild, x: f32, y: f32, text: &str, altitude: f32) {
    b.poly(
        &[[x, y], [x + 5., y - 8.], [x - 5., y - 8.]],
        TEAL,
        NONE,
        0.,
    );
    b.line([x - 9., y], [x + 163., y], 0.78, TEAL);
    b.text(x + 7., y - 11., text, 12., SUB, false, -1);
    b.text(x + 163., y - 11., level(altitude), 12.8, INK, true, 1);
}
fn elevation_notes(d: &mut Drawing, s: &Spec, b: &Basis) {
    let sill = matches!(d.view, View::Sill);
    let y = |u: f32| if sill { u } else { 660. - u };
    let core = s.outside + s.insulation;
    let t = s.total();
    let r = s.recess;
    let f = s.frame;
    let g = s.gap;
    let (_, b1, ga, gb) = wings(s);
    let span = |q: f32| format!("{} mm", n(q));
    let end = d.end;
    let wall = d.wall;
    let slab = s.insulation_name();
    let glass_label = format!("Dreifach · {} mm", n(s.glass));
    d.leader(
        true,
        y(130.),
        "Isolierglas",
        &glass_label,
        ga + 1.4,
        end - 24. / d.k,
        GLASS,
    );
    d.b.param(GLASS_DEPTH);
    d.leader(
        true,
        y(211.),
        "Glasrand",
        "Abstandhalter",
        ga + s.glass * 0.25,
        g + 97.,
        SUB,
    );
    d.leader(
        true,
        y(287.),
        "Außendichtung",
        "Falz am Flügel",
        r + f * 0.17,
        g + 60.,
        INK,
    );
    if sill {
        d.leader(
            true,
            y(361.),
            "Außenfensterbank",
            &format!("Aluminium · {}°", n(s.slope)),
            -s.projection,
            g + 14. - (r + s.projection) * s.slope.to_radians().tan() - 11.,
            SUB,
        );
        d.b.param(SLOPE);
    } else {
        d.leader(
            true,
            y(360.),
            "Tropfkante",
            &format!("Überdämmung {}", span(s.overlap)),
            -4.,
            g + s.overlap + 6.,
            INK,
        );
        d.b.param(OVERLAP);
    }
    d.leader(
        true,
        y(437.),
        "Dämmung",
        &format!("{slab} · {} mm", n(s.insulation)),
        s.outside + s.insulation * 0.40,
        -wall * 0.43,
        FIBRE,
    );
    d.b.param(INSULATION);
    d.leader(
        true,
        y(518.),
        "Außenputz",
        &span(s.outside),
        s.outside * 0.5,
        -wall * 0.81,
        RULE,
    );
    d.b.param(OUTSIDE);

    d.leader(
        false,
        y(129.),
        "Glasleiste",
        "Raumseitig",
        gb + (b1 - gb) * 0.52,
        g + 99.,
        SUB,
    );
    d.leader(
        false,
        y(207.),
        "Flügelprofil",
        "Profilkammer",
        b1 - 7.,
        g + 60.,
        SUB,
    );
    d.leader(
        false,
        y(283.),
        "Blendrahmen",
        &format!("Bautiefe {}", span(f)),
        r + 0.77 * f,
        g + 20.,
        SUB,
    );
    d.b.param(FRAME_DEPTH);
    d.leader(
        false,
        y(360.),
        "Anschluss innen",
        "Luftdichtes Band",
        r + f + 1.6,
        g * 0.64,
        IN,
    );
    d.leader(
        false,
        y(438.),
        if sill { "Tragschicht" } else { "Sturzbereich" },
        &format!(
            "{} · {} mm",
            if !sill && s.material() == crate::detail::material::System::Masonry {
                "Stahlbeton"
            } else {
                s.core_name()
            },
            n(s.core)
        ),
        core + s.core * 0.71,
        -wall * 0.34,
        INK,
    );
    d.b.param(CORE);
    d.leader(
        false,
        y(518.),
        "Innenputz",
        &span(s.inside),
        t - s.inside * 0.5,
        -wall * 0.78,
        RULE,
    );
    d.b.param(INSIDE);

    // Bezugswerte stehen neben der geschlossenen Wand, frei von Maßhilfslinien.
    let row = if sill { 615. } else { 60. };
    if sill {
        datum(d.b, 36., row, "Brüstung", b.sill);
    } else {
        datum(d.b, 36., row, "UK Sturz", b.sill + b.height);
    }
    datum(d.b, 812., row, "OK Wand", b.wall_height);
}

fn elevation(d: &mut Drawing, s: &Spec, b: &Basis) {
    let sill = matches!(d.view, View::Sill);
    let at = |q: f32| if sill { q } else { 660. - q };
    let t = s.total();
    let r = s.recess;
    let u = r + s.frame;
    let ext = s.outside;
    let k = d.k;
    let x0 = d.ox;
    let x = |q: f32| x0 + k * q;
    let wall_y = at(548.);
    let chain1 = at(579.);
    let chain2 = at(622.);
    let mut pts = Vec::new();
    for q in [0., ext, ext + s.insulation, t - s.inside, t] {
        extend(
            d.b,
            x(q),
            wall_y,
            if q == 0. || q == t { chain2 } else { chain1 },
        );
        pts.push((x(q), q));
    }
    chain(
        d.b,
        &pts,
        chain1,
        sill,
        &[Some(OUTSIDE), Some(INSULATION), Some(CORE), Some(INSIDE)],
    );
    chain(d.b, &[(x(0.), 0.), (x(t), t)], chain2, sill, &[None]);
    let (_, _, ga, gb) = wings(s);
    // Projektionen des Rahmens enden an der ersten sichtbaren Kontur.
    let top = at(52.);
    let mut segments = Vec::new();
    if sill {
        segments.push((x(-s.projection), -s.projection));
        extend(d.b, x(-s.projection), top, at(318.));
    }
    for q in [0., r, u, t] {
        segments.push((x(q), q));
        let z = if q == r || q == u {
            s.gap + 70.
        } else if sill {
            s.gap + 26.
        } else {
            s.gap + s.overlap + 14.
        };
        let m = d.p(q, z);
        extend(d.b, x(q), top, m[1]);
    }
    let fields = [Some(PROJECTION), Some(RECESS), Some(FRAME_DEPTH), None];
    chain(
        d.b,
        &segments,
        top,
        sill,
        if sill { &fields } else { &fields[1..] },
    );
    let glass_at = at(104.);
    for xx in [ga, gb] {
        extend(d.b, x(xx), glass_at, at(120.));
    }
    chain(
        d.b,
        &[(x(ga), ga), (x(gb), gb)],
        glass_at,
        sill,
        &[Some(GLASS_DEPTH)],
    );

    let mark_y = at(60.);
    zone(d.b, 28., mark_y, "AUSSEN", 1.);
    zone(d.b, 972., mark_y, "INNEN", -1.);
    // Die Fuge und das äußere Anschlussband werden gemeinsam bemaßt.
    let y = at(573.);
    d.b.line([27., y], [38., y], 2.65, OUT);
    d.b.text(44., y, "Band außen", 12., SUB, false, -1);
    d.b.text(202., y, format!("Fuge {}", n(s.gap)), 12., INK, true, 1);
    d.b.param(GAP);
    let y = at(570.);
    d.b.text(
        972.,
        y,
        if sill {
            format!("Überstand {} mm", n(s.projection))
        } else {
            format!("Laibung {} mm", n(s.recess))
        },
        12.,
        SUB,
        false,
        1,
    );
    d.b.param(if sill { PROJECTION } else { RECESS });
    elevation_notes(d, s, b);
}

fn jamb(d: &mut Drawing, s: &Spec, b: &Basis) {
    let r = s.recess;
    let k = d.k;
    let t = s.total();
    let f = s.frame;
    let g = s.gap;
    let x0 = d.ox;
    let y0 = d.oy;
    let x = |z: f32| x0 + z * k;
    let y = |v: f32| y0 + v * k;
    let core = s.outside + s.insulation;
    let (_, b1, ga, gb) = wings(s);
    let wall = d.wall;
    let end = d.end;
    let last = x(end);
    let first = x(-wall);
    // Maßkette quer durch den Bauteil. Zahlen bleiben waagrecht lesbar.
    let chain_x = first - 22.;
    let ticks = [0., s.outside, core, t - s.inside, t];
    d.b.line([chain_x, y(0.)], [chain_x, y(t)], 0.8, SUB);
    for a in ticks {
        d.b.line([chain_x - 5., y(a)], [first - 4., y(a)], 0.68, RULE);
        cross(d.b, chain_x, y(a));
    }
    let far = last + 20.;
    d.b.line([far, y(0.)], [far, y(t)], 0.8, SUB);
    for (q, start) in [
        (0., x(g + s.overlap) + 5.),
        (r, x(g + 69.) + 3.),
        (r + f, x(g + 91.) + 3.),
        (t, x(s.inside) + 6.),
    ] {
        d.b.line([start, y(q)], [far + 6., y(q)], 0.65, FINE);
        cross(d.b, far, y(q));
    }
    // Anschlussfuge und Überdämmung parallel zur Fensterachse.
    let ydim = 54.;
    let chain_pts = [(x(0.), 0.), (x(g), g), (x(g + s.overlap), g + s.overlap)];
    for &(z, _) in &chain_pts {
        extend(d.b, z, ydim, y(0.) - 4.);
    }
    if s.overlap > 0. {
        chain(d.b, &chain_pts, ydim, true, &[Some(GAP), Some(OVERLAP)]);
    } else {
        chain(d.b, &chain_pts[..2], ydim, true, &[Some(GAP)]);
    }
    d.b.text(
        500.,
        617.,
        format!("Rohbauöffnung   {} × {} mm", n(b.width), n(b.height)),
        13.,
        INK,
        true,
        0,
    );

    // Kurze Führungslinien am linken Rand bleiben vor der Bemaßung.
    // Auf der rechten Seite werden Glas und Profilteile im Detail benannt.
    let value = |v: f32| format!("{} mm", n(v));
    let xl = -wall * 0.70;
    let xr = end - 37. / k;
    d.leader(
        true,
        115.,
        "Außenputz",
        &value(s.outside),
        s.outside / 2.,
        xl,
        RULE,
    );
    d.b.param(OUTSIDE);
    d.leader(
        true,
        197.,
        s.insulation_name(),
        &value(s.insulation),
        s.outside + s.insulation * 0.56,
        xl,
        FIBRE,
    );
    d.b.param(INSULATION);
    d.leader(
        true,
        283.,
        "Anschluss außen",
        "Schlagregendichtes Band",
        r - 6.,
        2.,
        OUT,
    );
    d.leader(
        true,
        368.,
        "Montagefuge",
        &format!("Gedämmt · {} mm", n(g)),
        r + 0.38 * f,
        g * 0.50,
        FIBRE,
    );
    d.b.param(GAP);
    d.leader(
        true,
        453.,
        s.core_name(),
        &value(s.core),
        core + 0.66 * s.core,
        xl,
        INK,
    );
    d.b.param(CORE);
    d.leader(
        true,
        538.,
        "Innenputz",
        &value(s.inside),
        t - s.inside * 0.5,
        xl,
        RULE,
    );
    d.b.param(INSIDE);

    d.leader(
        false,
        115.,
        "Überdämmung",
        &value(s.overlap),
        r * 0.52,
        g + s.overlap - 1.,
        FIBRE,
    );
    d.b.param(OVERLAP);
    d.leader(
        false,
        198.,
        "Glasrand",
        "Abstandhalter",
        ga + s.glass * 0.25,
        g + 97.,
        SUB,
    );
    d.leader(
        false,
        284.,
        "Isolierglas",
        &format!("Dreifach · {}", value(s.glass)),
        ga + 2.,
        xr,
        GLASS,
    );
    d.b.param(GLASS_DEPTH);
    d.leader(
        false,
        369.,
        "Flügelprofil",
        "Glasleiste innen",
        gb + (b1 - gb) * 0.54,
        g + 99.,
        SUB,
    );
    d.leader(
        false,
        454.,
        "Blendrahmen",
        &format!("Bautiefe {}", value(f)),
        r + f * 0.88,
        g + 31.,
        SUB,
    );
    d.b.param(FRAME_DEPTH);
    d.leader(
        false,
        538.,
        "Anschluss innen",
        "Luftdichtes Band",
        r + f + 1.6,
        g * 0.58,
        IN,
    );
    // Zahlen nach den Führungslinien zeichnen, damit sich bei geänderter
    // Einrückung oder Wanddicke kein Strich durch eine Zahl schiebt.
    let center = y(t * 0.5);
    d.b.rect(chain_x - 16., center - 10., 32., 20., PAPER, NONE, 0.);
    d.b.text(chain_x, center, n(t), 12.8, INK, true, 0);
    for (lo, hi, field) in [
        (0., r, Some(RECESS)),
        (r, r + f, Some(FRAME_DEPTH)),
        (r + f, t, None),
    ] {
        if (hi - lo) * k < 26. {
            continue;
        }
        let cy = y((lo + hi) * 0.5);
        d.b.rect(far - 17., cy - 9.5, 34., 19., PAPER, NONE, 0.);
        d.b.text(far, cy, n(hi - lo), 12.6, INK, true, 0);
        if let Some(k) = field {
            d.b.param(k);
        }
    }
    d.b.text(30., 46., "AUSSEN", 12., TEAL, true, -1);
    d.b.text(970., 616., "INNEN", 12., TEAL, true, 1);
    datum(d.b, 36., 620., "Brüstung", b.sill);
    d.b.text(
        970.,
        46.,
        format!("Einrückung   {} mm", n(r)),
        12.5,
        SUB,
        false,
        1,
    );
    d.b.param(RECESS);
}

pub fn draw(b: &mut Bild, cut: Cut, s: &Spec, base: &Basis) {
    let view = match cut {
        Cut::Sill => View::Sill,
        Cut::Head => View::Head,
        Cut::Jamb => View::Jamb,
        _ => return,
    };
    let t = s.total();
    let (ox, oy, k, wall, end) = match view {
        View::Jamb => {
            let k = (453. / t).min(1.48);
            (432., 330. - t * k / 2., k, 166. / k, 303. / k)
        }
        View::Sill | View::Head => {
            let sill = matches!(view, View::Sill);
            let e = if sill { s.projection } else { 6. };
            let k = (524. / (t + e + 28.)).min(1.46);
            (
                500. - (t + 28. - e) * k * 0.5,
                if sill { 371. } else { 289. },
                k,
                173. / k,
                245. / k,
            )
        }
    };
    b.units_per_mm = k;
    let mut d = Drawing {
        b,
        view,
        ox,
        oy,
        k,
        wall,
        end,
        fein: true,
    };
    layers(&mut d, s);
    seal(&mut d, s);
    profile(&mut d, s);
    match view {
        View::Jamb => jamb(&mut d, s, base),
        _ => elevation(&mut d, s, base),
    }
}

/// DET-05: Ausschnitt um eine Rohbaukante, die im Ursprung der Zeichnung liegt.
pub(crate) struct Ausschnitt {
    /// Zeicheneinheiten je Millimeter im Modell.
    pub k: f32,
    /// Sichtbare Länge der Wand ab Rohbaukante und des Fensters in die Öffnung.
    pub wand: f32,
    pub ende: f32,
    /// Höhe eines Kastens zwischen Fuge und Stock.
    pub kasten: f32,
}
/// Zeichnungstiefe des Körpers. Die Kanten sind in jeder Tiefe dieselben.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tiefe {
    /// Nur die Wandschichten bis zur Rohbaukante.
    Schichten,
    /// Dazu das Rahmenprofil ohne Kammern.
    Profil { kammern: bool },
    /// Dazu Bänder, Dämmung der Fuge, Putzkanten und Fensterbänke.
    Anschluss { kammern: bool },
}
/// Körper eines Fensteranschlusses ohne Maße und Beschriftung.
pub(crate) fn koerper(b: &mut Bild, cut: Cut, s: &Spec, a: &Ausschnitt, tiefe: Tiefe) {
    let view = match cut {
        Cut::Sill => View::Sill,
        Cut::Head => View::Head,
        Cut::Jamb => View::Jamb,
        _ => return,
    };
    let (profil, anschluss, fein) = match tiefe {
        Tiefe::Schichten => (false, false, false),
        Tiefe::Profil { kammern } => (true, false, kammern),
        Tiefe::Anschluss { kammern } => (true, true, kammern),
    };
    let mut d = Drawing { b, view, ox: 0., oy: 0., k: a.k, wall: a.wand, end: a.ende, fein };
    layers(&mut d, s);
    if anschluss {
        seal(&mut d, s);
    }
    if profil {
        // Unter einem Aufsatzkasten beginnt der Stock entsprechend tiefer.
        let mut rahmen = s.clone();
        rahmen.gap += a.kasten;
        profile(&mut d, &rahmen);
    }
}
