//! Synthetische Schnittstudien. Alle Maßketten folgen den Modellwerten in mm.
//! Randstreifen, Abdichtungslinien und Texturen sind zeichnerische Symbole.
use crate::detail::{Basis, Cut, Spec};
use crate::papier::Bild;

const INK: u32 = 0x18272c;
const SUB: u32 = 0x42545b;
const FINE: u32 = 0x809096;
const BLUE: u32 = 0x00788c;
const VOID: u32 = 0xffffffff;
const WALL: f32 = 410.;
const FLOOR: f32 = 245.;
const EDGE: f32 = 737.;
const TOP: f32 = 100.;
const END: f32 = 607.;

fn mm(x: f32) -> String {
    if (x - x.round()).abs() < 0.001 {
        format!("{x:.0}")
    } else {
        format!("{x:.1}").replace('.', ",")
    }
}
fn level(x: f32) -> String {
    if x.abs() < 0.5 {
        "±0,000".into()
    } else {
        format!("{:+.3}", x / 1000.).replace('.', ",")
    }
}

// Alle Schraffuren werden im jeweiligen Rechteck erzeugt. Sie brauchen keine
// besondere Maskierung durch die Bildschirm- oder Druckausgabe.
fn hatch(b: &mut Bild, x: f32, y: f32, w: f32, h: f32, step: f32, color: u32) {
    let mut t = step * 0.5;
    while t < w + h {
        let l = (t - h).max(0.);
        let r = t.min(w);
        b.line([x + l, y + t - l], [x + r, y + t - r], 0.63, color);
        t += step;
    }
}

fn putz(b: &mut Bild, x: f32, y: f32, w: f32, h: f32) {
    b.rect(x, y, w, h, 0xf3f1ea, INK, 1.);
    hatch(b, x, y, w, h, 4.2, 0x93948e);
}

fn noise(i: u32) -> f32 {
    let n = i.wrapping_mul(2654435761);
    ((n ^ (n >> 15)) % 997) as f32 / 997.
}

fn concrete(b: &mut Bild, x: f32, y: f32, w: f32, h: f32) {
    b.rect(x, y, w, h, 0xe7ebeb, INK, 1.55);
    let mut j = 0u32;
    let mut cy = y + 6.;
    while cy < y + h - 4. {
        let mut cx = x + 6. + noise(j + 18) * 5.;
        while cx < x + w - 5. {
            let a = cy + noise(j + 1) * 3. - 1.5;
            let r = 0.8 + noise(j + 3) * 1.95;
            if j % 3 == 0 {
                b.poly(
                    &[
                        [cx - r * 1.25, a],
                        [cx + r * 0.45, a - r],
                        [cx + r, a + r * 0.75],
                    ],
                    0xc3cccd,
                    0x869498,
                    0.6,
                );
            } else {
                b.circle([cx, a], 0.4 + noise(j + 7) * 0.46, 0x859397, VOID, 0.);
            }
            cx += 5. + noise(j + 2) * 8.;
            j += 1;
        }
        cy += 6.8 + noise(j + 11) * 4.3;
    }
    b.rect(x, y, w, h, VOID, INK, 1.55);
}

fn core(b: &mut Bild, x: f32, y: f32, w: f32, h: f32, scale: f32, s: &Spec) {
    use crate::detail::material::System;
    if !matches!(s.material(), System::Masonry | System::Reinforced) {
        b.rect(x, y, w, h, 0xf5f5f2, INK, 1.5);
        hatch(
            b,
            x,
            y,
            w,
            h,
            if s.material().envelope() { 10.5 } else { 6.5 },
            s.material().color(),
        );
        return;
    }
    if s.material() == System::Reinforced {
        concrete(b, x, y, w, h);
        return;
    }
    b.rect(x, y, w, h, 0xf5eee6, INK, 1.5);
    hatch(b, x, y, w, h, 8.5, 0xb39c89);
    let mut at = y + h - 125. * scale;
    while at > y + 3. {
        b.line([x + 0.9, at], [x + w - 0.9, at], 2.6, 0xfffcf8);
        b.line([x, at - 1.3], [x + w, at - 1.3], 0.7, 0x9f8d7e);
        b.line([x, at + 1.3], [x + w, at + 1.3], 0.7, 0x9f8d7e);
        at -= 125. * scale;
    }
}

// Die Zacken folgen der Schichtdicke. Auch schmale Lagen bleiben erkennbar.
fn insulation(b: &mut Bild, x: f32, y: f32, w: f32, h: f32, vertical: bool) {
    b.rect(x, y, w, h, 0xfdf3d6, INK, 1.1);
    let (long, deep) = if vertical { (h, w) } else { (w, h) };
    let n = (long / (deep * 0.23).clamp(5.5, 19.)).round().max(2.) as usize;
    let p = |i: usize| {
        let u = i as f32 * long / n as f32;
        let v = if i % 2 == 0 { 1.3 } else { deep - 1.3 };
        if vertical {
            [x + v, y + u]
        } else {
            [x + u, y + v]
        }
    };
    for i in 0..n {
        b.line(p(i), p(i + 1), 1., 0x9f7d33);
    }
}

fn rigid(b: &mut Bild, x: f32, y: f32, w: f32, h: f32) {
    b.rect(x, y, w, h, 0xf6e6c6, INK, 1.1);
    hatch(b, x, y, w, h, 9., 0xbd9552);
    let pieces = (w.max(h) / 74.).ceil() as usize;
    for i in 1..pieces {
        let d = i as f32 / pieces as f32;
        if h > w {
            b.line([x, y + d * h], [x + w, y + d * h], 0.85, 0x977541);
        } else {
            b.line([x + d * w, y], [x + d * w, y + h], 0.85, 0x977541);
        }
    }
}

fn aggregate(b: &mut Bild, x: f32, y: f32, w: f32, h: f32, gravel: bool) {
    let fill = if gravel { 0xf6f5f0 } else { 0xf1ede3 };
    b.rect(x, y, w, h, fill, VOID, 0.);
    let mut j = 0;
    let mut v = y + 6.;
    while v < y + h - 5. {
        let mut u = x + 6. + noise(j + 21) * 5.;
        while u < x + w - 5. {
            let r = 2. + noise(j) * 2.1;
            let a = v + noise(j + 44) * 2. - 1.;
            if gravel || j % 4 == 0 {
                b.poly(
                    &[
                        [u - r, a],
                        [u - r * 0.5, a - r * 0.74],
                        [u + r * 0.52, a - r * 0.75],
                        [u + r, a + 0.4 * r],
                        [u - r * 0.1, a + r * 0.76],
                    ],
                    0xfaf9f4,
                    0x998e7c,
                    0.65,
                );
            } else {
                b.line([u - r, a + 1.], [u + r, a - 1.], 0.7, 0xab9d88);
                b.circle([u, a + 2.6], 0.6, 0x948977, VOID, 0.);
            }
            j += 1;
            u += 9. + noise(j + 3) * 4.;
        }
        v += if gravel { 9. } else { 11. };
    }
}

fn tick(b: &mut Bild, x: f32, y: f32) {
    b.line([x - 3.5, y + 3.5], [x + 3.5, y - 3.5], 1.45, INK);
}

fn wall_dims(b: &mut Bild, x: [f32; 5], s: &Spec) {
    let [a, c, d, e, f] = x;
    for p in [a, f] {
        b.line([p, 43.], [p, TOP - 4.], 0.75, FINE);
        tick(b, p, 49.);
    }
    b.line([a - 6., 49.], [f + 6., 49.], 0.9, INK);
    b.text((a + f) / 2., 35., mm(s.total()), 14., INK, true, 0);
    b.line([a - 32., 83.], [f + 32., 83.], 0.85, INK);
    for p in x {
        b.line([p, 77.], [p, TOP - 4.], 0.75, FINE);
        tick(b, p, 83.);
    }
    for (p, n, field) in [
        (a - 19., s.outside, 0),
        ((c + d) / 2., s.insulation, 1),
        ((d + e) / 2., s.core, 2),
        (f + 19., s.inside, 3),
    ] {
        b.text(p, 69., mm(n), 12.5, INK, false, 0);
        b.param(field);
    }
}

fn leader(
    b: &mut Bild,
    left: bool,
    y: f32,
    text: impl Into<String>,
    target: [f32; 2],
    field: Option<usize>,
) {
    let (x, knee, align) = if left {
        (34., 232., -1)
    } else {
        (966., 770., 1)
    };
    b.text(x, y, text, 14., INK, false, align);
    if let Some(field) = field {
        b.param(field);
    }
    b.line([x, y + 11.], [knee, y + 11.], 0.8, SUB);
    b.line([knee, y + 11.], target, 0.8, SUB);
    b.circle(target, 2.25, BLUE, VOID, 0.);
}

fn vertical_dim(b: &mut Bild, x: f32, y: f32, z: f32, end: f32, value: f32, field: usize) {
    b.line([x, y - 6.], [x, z + 6.], 0.85, INK);
    for t in [y, z] {
        b.line([x - 5., t], [end, t], 0.72, FINE);
        tick(b, x, t);
    }
    b.text(x - 10., (y + z) / 2., mm(value), 13., INK, true, 1);
    b.param(field);
}

fn elevation(b: &mut Bild, x: f32, y: f32, amt: f32, title: &str) {
    b.poly(
        &[[x, y], [x - 7., y - 11.], [x + 7., y - 11.]],
        BLUE,
        BLUE,
        0.8,
    );
    b.line([x - 7., y - 11.], [966., y - 11.], 1., BLUE);
    b.text(x + 3., y - 25., title, 13., SUB, false, -1);
    b.text(966., y - 25., level(amt), 15., BLUE, true, 1);
}

fn ground(b: &mut Bild, s: &Spec, k: f32, transition: f32, bottom: f32) {
    let side = WALL - s.perimeter * k;
    let render = side - s.outside * k;
    let grade = FLOOR + s.ground * k;
    let slab_pad = bottom + s.perimeter * k;
    let toe = (grade + 101.).max(slab_pad);
    let strip = side - ((side - 194.) * 0.68).min(170. * k);
    let left = 194.;
    aggregate(b, left, grade, side - left, END - grade, false);
    aggregate(b, side, slab_pad, EDGE - side, END - slab_pad, false);
    aggregate(b, strip, grade, side - strip, 90., true);
    b.line([strip, grade], [strip, grade + 90.], 0.75, FINE);
    b.line([strip, grade + 90.], [side, grade + 90.], 0.75, FINE);
    b.line([left, grade], [side, grade], 1.8, INK);
    rigid(b, side, transition, WALL - side, toe - transition);
    rigid(b, WALL, bottom, EDGE - WALL, slab_pad - bottom);
    putz(b, render, transition, side - render, grade - transition);
    let top_x = WALL - (s.insulation + s.outside) * k;
    b.line(
        [top_x.min(render) - 2., transition],
        [WALL, transition],
        1.75,
        INK,
    );
    b.line(
        [top_x.min(render) - 2., transition],
        [top_x.min(render) - 2., transition + 5.],
        1.3,
        INK,
    );
    // Außenabdichtung und dünne Schutzlage im erdberührten Bereich.
    b.line([side - 1.5, grade], [side - 1.5, toe], 2.3, SUB);
    b.line(
        [WALL - 1.2, transition],
        [WALL - 1.2, bottom + 1.2],
        2.4,
        BLUE,
    );
    b.line([WALL - 1.2, bottom + 1.2], [EDGE, bottom + 1.2], 2.4, BLUE);
    vertical_dim(b, 246., FLOOR, grade, render - 3., s.ground, 16);
    b.line([154., grade], [left, grade], 1., INK);
    b.poly(
        &[[166., grade], [159., grade - 11.], [173., grade - 11.]],
        VOID,
        BLUE,
        1.1,
    );
    b.line([34., grade - 11.], [173., grade - 11.], 1., BLUE);
    b.text(34., grade - 25., "Gelände", 13., SUB, false, -1);
    b.text(173., grade - 25., level(-s.ground), 14., BLUE, true, 1);
    leader(
        b,
        true,
        204.,
        "Sockelabdichtung",
        [WALL - 1.2, FLOOR - 13.],
        None,
    );
    for (label, y, pt, field) in [
        (
            "Kiesstreifen".to_owned(),
            grade + 23.,
            [(strip + side) / 2., grade + 30.],
            None,
        ),
        (
            format!("Perimeter · {} mm", mm(s.perimeter)),
            grade + 69.,
            [(side + WALL) / 2., grade + 78.],
            Some(15),
        ),
        ("Tragschicht".to_owned(), 554., [272., 579.], None),
    ] {
        b.text(34., y, label, 13.5, INK, false, -1);
        if let Some(field) = field {
            b.param(field);
        }
        b.line([34., y + 11.], [182., y + 11.], 0.8, SUB);
        b.line([182., y + 11.], pt, 0.8, SUB);
        b.circle(pt, 2.25, BLUE, VOID, 0.);
    }
}

fn floor_layers(b: &mut Bild, s: &Spec, k: f32, inside: f32, sub: f32, bottom: f32) {
    let x = inside + 10. * k;
    let finish = FLOOR + s.finish * k;
    let screed = finish + s.screed * k;
    concrete(b, WALL, sub, EDGE - WALL, bottom - sub);
    b.rect(inside, FLOOR, x - inside, sub - FLOOR, 0xe4c373, INK, 0.9);
    insulation(b, x, screed, EDGE - x, sub - screed, false);
    b.rect(x, finish, EDGE - x, screed - finish, 0xeae9e4, INK, 1.);
    let mut iy = finish + 3.;
    let mut j = 2;
    while iy < screed - 2. {
        let mut ix = x + 4. + noise(j) * 6.;
        while ix < EDGE - 3. {
            b.circle(
                [ix, iy + noise(j) * 2. - 1.],
                0.45 + noise(j + 5) * 0.46,
                0x888983,
                VOID,
                0.,
            );
            ix += 5. + noise(j + 2) * 4.;
            j += 1;
        }
        iy += 5.;
    }
    b.line([x, screed], [EDGE, screed], 1.7, SUB);
    b.rect(x, FLOOR, EDGE - x, finish - FLOOR, 0xebd4b8, INK, 1.1);
    let mut start = x;
    while start < EDGE {
        let end = (start + 125. * k).min(EDGE);
        b.line([start, FLOOR], [end, finish], 0.75, 0x986b40);
        b.line([end, FLOOR], [end, finish], 0.85, INK);
        start = end;
    }
    b.line([x, FLOOR], [EDGE, FLOOR], 1.8, INK);
    b.rect(inside, FLOOR - 65. * k, 12. * k, 65. * k, 0xf2e5d6, INK, 1.);
    b.line([WALL, sub - 1.], [EDGE, sub - 1.], 1.75, INK);
    b.text(698., 187., "Randstreifen", 12.5, INK, false, 1);
    b.line([698., 198.], [inside + 30., 198.], 0.8, SUB);
    b.line(
        [inside + 30., 198.],
        [inside + 5. * k, (FLOOR + sub) * 0.5],
        0.8,
        SUB,
    );
    b.circle([inside + 5. * k, (FLOOR + sub) * 0.5], 2., BLUE, VOID, 0.);
}

fn layer_key(b: &mut Bild, s: &Spec, k: f32, base: bool, sub: f32, bottom: f32, ff: f32) {
    let finish = FLOOR + s.finish * k;
    let screed = finish + s.screed * k;
    let last = if base { s.perimeter } else { s.inside };
    let depth = bottom + last * k;
    let bounds = [FLOOR, finish, screed, sub, bottom, depth];
    let middle = ((sub + bottom) / 2.).max(FLOOR + 106.);
    let rows = [
        FLOOR + 11.,
        FLOOR + 41.,
        FLOOR + 71.,
        middle,
        ((bottom + depth) / 2.).max(middle + 32.),
    ];
    let labels = [
        ("Parkett", s.finish, 11),
        ("Estrich", s.screed, 12),
        ("Trittschall", s.impact, 13),
        (if base { "Bodenplatte" } else { "Stahlbeton" }, s.slab, 14),
        if base {
            ("Druckdämmung", last, 15)
        } else {
            ("Deckenputz", last, 3)
        },
    ];
    let x = 754.;
    b.line([x, FLOOR - 4.], [x, depth + 4.], 0.9, INK);
    for y in bounds {
        b.line([EDGE + 2., y], [x + 4., y], 0.7, FINE);
        tick(b, x, y);
    }
    for (i, (label, value, field)) in labels.into_iter().enumerate() {
        let y = rows[i];
        let center = (bounds[i] + bounds[i + 1]) / 2.;
        b.line([x + 6., center], [797., y], 0.85, SUB);
        b.line([797., y], [804., y], 0.85, SUB);
        b.text(811., y, label, 13., INK, false, -1);
        b.param(field);
        b.text(966., y, mm(value), 13.5, INK, true, 1);
        b.param(field);
    }
    elevation(b, 718., FLOOR, ff, "OK Fertigboden");
    b.line([782., 572.], [966., 572.], 0.85, FINE);
    b.text(782., 588., "Bodenaufbau", 12.8, SUB, false, -1);
    b.text(
        966.,
        588.,
        format!("{} mm", mm(s.finish + s.screed + s.impact)),
        13.,
        INK,
        true,
        1,
    );
    b.text(
        782.,
        613.,
        if base { "UK Bodenplatte" } else { "UK Decke" },
        12.8,
        SUB,
        false,
        -1,
    );
    b.text(
        966.,
        613.,
        level(ff - s.finish - s.screed - s.impact - s.slab),
        14.,
        BLUE,
        true,
        1,
    );
}

pub fn draw(b: &mut Bild, cut: Cut, s: &Spec, base: &Basis) {
    let is_base = match cut {
        Cut::Base => true,
        Cut::Slab => false,
        _ => return,
    };
    let build = s.finish + s.screed + s.impact;
    let last = if is_base { s.perimeter } else { s.inside };
    let left = if is_base {
        s.insulation.max(s.perimeter)
    } else {
        s.insulation
    };
    let mut k = 0.65_f32
        .min(136. / (left + s.outside))
        .min(162. / (s.core + s.inside))
        .min(314. / (build + s.slab + last));
    if is_base {
        k = k.min(172. / s.ground);
    } else {
        // Platz für die untere Höhenkote auch bei maximalem Deckenaufbau.
        k = k.min(285. / (build + s.slab));
    }
    b.units_per_mm = k;
    let ext = WALL - (s.insulation + s.outside) * k;
    let ins = WALL - s.insulation * k;
    let inside = WALL + s.core * k;
    let right = inside + s.inside * k;
    let sub = FLOOR + build * k;
    let bottom = sub + s.slab * k;
    let stop = if is_base { FLOOR - 100. * k } else { END };
    let ff = if is_base {
        0.
    } else {
        base.ff.unwrap_or(base.wall_height)
    };
    b.text(34., 44., "AUSSEN", 13., BLUE, true, -1);
    b.text(966., 44., "INNEN", 13., BLUE, true, 1);
    wall_dims(b, [ext, ins, WALL, inside, right], s);
    putz(b, ext, TOP, ins - ext, stop - TOP);
    insulation(b, ins, TOP, WALL - ins, stop - TOP, true);
    core(b, WALL, TOP, inside - WALL, sub - TOP, k, s);
    putz(b, inside, TOP, right - inside, sub - TOP);
    if is_base {
        ground(b, s, k, stop, bottom);
    } else {
        core(b, WALL, bottom, inside - WALL, END - bottom, k, s);
        putz(b, inside, bottom, right - inside, END - bottom);
        putz(b, right, bottom, EDGE - right, s.inside * k);
        vertical_dim(b, 246., sub, bottom, ext - 3., s.slab, 14);
        for (t, ref_y, label, value) in [
            (sub - 11., sub, "OK Rohdecke", ff - build),
            (bottom + 36., bottom, "UK Rohdecke", ff - build - s.slab),
        ] {
            b.text(34., t - 13., label, 13., SUB, false, -1);
            b.text(199., t - 13., level(value), 14., BLUE, true, 1);
            b.line([34., t], [199., t], 1., BLUE);
            b.line([199., t], [215., t], 1., BLUE);
            b.line([215., t], [215., ref_y], 0.85, BLUE);
            let wing = if t < ref_y { -8. } else { 8. };
            b.poly(
                &[[209., ref_y + wing], [215., ref_y], [221., ref_y + wing]],
                BLUE,
                VOID,
                0.,
            );
            b.line([207., ref_y], [241., ref_y], 0.75, FINE);
        }
        leader(
            b,
            true,
            204.,
            "Deckenauflager",
            [(WALL + inside) / 2., sub - 1.],
            None,
        );
        leader(
            b,
            true,
            bottom + 64.,
            "Dämmung durchgehend",
            [(ins + WALL) / 2., bottom + 12.],
            None,
        );
    }
    floor_layers(b, s, k, right, sub, bottom);
    layer_key(b, s, k, is_base, sub, bottom, ff);
    leader(
        b,
        true,
        108.,
        format!("Außenputz · {} mm", mm(s.outside)),
        [(ext + ins) / 2., 123.],
        Some(0),
    );
    leader(
        b,
        true,
        150.,
        format!("{} · {} mm", s.insulation_name(), mm(s.insulation)),
        [(ins + WALL) / 2., 162.],
        Some(1),
    );
    leader(
        b,
        false,
        108.,
        format!("{} · {} mm", s.core_name(), mm(s.core)),
        [(WALL + inside) / 2., 126.],
        Some(2),
    );
    leader(
        b,
        false,
        150.,
        format!("Innenputz · {} mm", mm(s.inside)),
        [(inside + right) / 2., 162.],
        Some(3),
    );
    b.text(
        34.,
        624.,
        "Maße in mm   ·   Höhen in m",
        12.,
        SUB,
        false,
        -1,
    );
}
