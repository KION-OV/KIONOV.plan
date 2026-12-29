//! Gebäudeschnitt A–A. Koordinaten im Modell in m, Details in mm, Seite 1000 × 520.
use crate::{
    detail::{Book, Cut, Spec},
    kern::{Doc, Item, Kind, Pt},
    papier::Bild,
    schnitt::Profil,
};
use crate::schnitt::Elements;
mod plattenrand;
mod geschosse;
mod leitungen;
mod einrichtung;
mod zellen;
mod dachschnitt; // BIM-21
mod dachrand;
mod gruendach; // BIM-23
mod dachsicherheit; // BIM-26
mod flachdach; // BIM-25
mod ausbau; // BIM-17
mod wandform; // BIM-46
use zellen::{Art, Zellen};
#[cfg(test)]
mod wanddecke;
#[cfg(test)]
mod randfuss; // BIM-04
mod holzdecke; // BIM-04
mod treppenansicht; // BIM-16
pub(crate) mod ausfuehrung; // PLN-14
pub(crate) use geschosse::Prepared;
const INK: u32 = 0x172b37;
const SUB: u32 = 0x465f6c;
const FINE: u32 = 0x899da6;
const BLUE: u32 = 0x00788c;
const NONE: u32 = 0xffffffff;
const WHITE: u32 = 0xffffff;
const CORE: u32 = 0xe0e7e9;
const WOOL: u32 = 0xffe6ae;

#[derive(Clone, Copy, Debug)]
pub struct Treffer {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub cut: Cut,
    pub point: [f32; 2],
    pub scale: f32,
}

struct Page {
    left: f64,
    k: f32,
    ff: f32,
    top: f32,
}
impl Page {
    fn x(&self, q: f64) -> f32 {
        500. + (q - self.left) as f32 * self.k
    }
    fn y(&self, h: f64) -> f32 {
        self.ff - self.k * h as f32
    }
}
fn num(m: f64) -> String {
    let v = (m * 1000.).round() / 1000.;
    if (v * 100. - (v * 100.).round()).abs() < 1e-5 {
        format!("{v:.2}")
    } else {
        format!("{v:.3}")
    }
    .replace('.', ",")
}
fn slash(b: &mut Bild, x: f32, y: f32) {
    b.line([x - 3.6, y + 3.6], [x + 3.6, y - 3.6], 1.45, INK);
}
// BIM-21: Schematische Decken im Einzelschnitt aus denselben Zellen.
fn floors(b: &mut Bild, z: &mut Zellen, v: &Page, l: f32, r: f32, h: f64, s: &Spec) {
    let k = v.k * 0.001;
    let thick = s.slab * k;
    let top = v.y(h);
    z.add(b, l, r, top - thick, top, Art::Beton, None);
    let mut y = v.ff;
    for (mm, art) in [(s.finish, Art::Belag(0xcfac80)), (s.screed, Art::Estrich), (s.impact, Art::Trittschall)] {
        z.add(b, l, r, y, y + mm * k, art, None);
        y += mm * k;
    }
    z.add(b, l, r, y, y + thick, Art::Beton, None);
}
// Tatsächliche Tiefe ab Außenkante an beiden Enden eines Teilintervalls.
// Bei einem Streifschuss durch die Laibung liegen die Schichtgrenzen
// teilweise außerhalb des Intervalls. Sie werden an dessen Rändern gekappt.
#[derive(Clone, Copy)]
struct Band {
    l: f32,
    r: f32,
    start: f32,
    end: f32,
}
impl Band {
    fn new(p: &Profil, wall: &Item, q: &crate::schnitt::Teil, v: &Page) -> Self {
        let d = wall.b - wall.a;
        let normal = Pt::new(-d.y, d.x) * (1. / wall.a.dist(wall.b).max(0.001));
        let mm = |x: f64| {
            let a = p.a + (p.b - p.a) * (x / p.len) - wall.a;
            ((0.5 * wall.thick + a.x * normal.x + a.y * normal.y) * 1000.) as f32
        };
        Self {
            l: v.x(q.x0),
            r: v.x(q.x1),
            start: mm(q.x0),
            end: mm(q.x1),
        }
    }
    fn x(self, mm: f32) -> f32 {
        if (self.end - self.start).abs() < 0.001 {
            if mm <= self.start {
                self.l
            } else {
                self.r
            }
        } else {
            self.l + (self.r - self.l) * ((mm - self.start) / (self.end - self.start)).clamp(0., 1.)
        }
    }
    fn span(self, a: f32, z: f32) -> (f32, f32) {
        let (x, y) = (self.x(a), self.x(z));
        (x.min(y), (x - y).abs())
    }
}
// BIM-21: Schichten der Wand als Zellen. Umriss und Schichtgrenzen entstehen
// gemeinsam mit Decke und Rand aus der Nachbarschaft.
fn masonry(b: &mut Bild, z: &mut Zellen, band: Band, top: f32, end: f32, s: &Spec, layers: bool, wall: u32) {
    if end - top < 0.01 {
        return;
    }
    if !layers {
        z.add(b, band.l, band.r, top, end, Art::kern(s), Some(wall));
        return;
    }
    for (a, e, art) in [
        (0., s.outside, Art::Putz),
        (s.outside, s.outside + s.insulation, Art::daemmung(s)),
        (s.outside + s.insulation, s.total() - s.inside, Art::kern(s)),
        (s.total() - s.inside, s.total(), Art::Putz),
    ] {
        let (x, w) = band.span(a, e);
        if w > 0.01 {
            z.add(b, x, x + w, top, end, art, Some(wall));
        }
    }
}

fn window(
    b: &mut Bild,
    v: &Page,
    band: Band,
    top: f32,
    end: f32,
    s: &Spec,
    e: [f32; 3],
    left: bool,
    selected: bool,
) {
    let (l, r) = (band.l, band.r);
    let col = if selected { BLUE } else { INK };
    let k = v.k * 0.001;
    // DET-05: Rohbau bis Stock oben und unten, Unterkante der äußeren Laibung.
    let [oben, gap, laibung] = [
        (e[0] * k).min((end - top) * 0.45),
        (e[1] * k).min((end - top) * 0.1),
        e[2] * k,
    ];
    let profile = (100. * k).min((end - top) * 0.34);
    let wing = s.recess + s.frame * 0.2;
    let edge = (s.recess + s.frame + 10.).max(wing + s.glass + 22.);
    let glass = (wing + edge - s.glass) * 0.5;
    let (a, w) = band.span(glass, glass + s.glass);
    if w > 0.01 {
        b.rect(a, top + oben, w, end - top - oben - gap, 0xc0eaf0, BLUE, 0.78);
        if w > 1.5 && (band.end - band.start).abs() > 0.01 {
            b.line(
                [a + 0.5 * w, top + oben],
                [a + 0.5 * w, end - gap],
                0.6,
                BLUE,
            );
        }
    }
    for (y, dir, gap) in [(top, 1., oben), (end, -1., gap)] {
        for (start, stop, t, q) in [
            (s.recess, s.recess + s.frame, 0., 0.54),
            (wing, edge, 0.5, 1.),
        ] {
            let (a, width) = band.span(start, stop);
            if width < 0.01 {
                continue;
            }
            let h = profile * (q - t);
            b.rect(
                a,
                y + dir * (gap + profile * t) + if dir < 0. { -h } else { 0. },
                width,
                h,
                if selected { 0x71d9e3 } else { 0xdfe5e8 },
                col,
                0.7, // BIM-14: Profilschnitt mittel, unter der Schnittkante der Wand.
            );
        }
    }
    let sign = if left { 1. } else { -1. };
    let dx = (band.end - band.start).abs();
    let (start, stop) = (band.start.min(band.end), band.start.max(band.end));
    let outer = start < 0.01 && dx > 0.01;
    let bank = band.x(0.)
        - if outer {
            sign * (s.projection * (r - l) / dx).min(18.)
        } else {
            0.
        };
    let frame = band.x(s.recess);
    let back = band.x(s.recess + s.frame);
    let y = end - gap - 14. * k;
    if start < s.recess {
        let slope = s.slope.to_radians().tan() * k;
        let drop = (s.recess + if outer { s.projection } else { -start }) * slope;
        b.line(
            [frame, y + (s.recess - stop).max(0.) * slope],
            [bank, y + drop],
            0.8,
            col,
        );
        if outer {
            b.line([bank, y + drop], [bank, y + drop + 2.2], 0.8, col);
        }
        let cover = top + laibung;
        b.line([band.x(0.), cover], [frame, cover], 0.8, col);
    }
    if stop > s.recess + s.frame {
        b.line(
            [back, y],
            [
                band.x(s.total())
                    + if stop > s.total() - 0.01 {
                        sign * 20. * k
                    } else {
                        0.
                    },
                y,
            ],
            0.9,
            col,
        );
    }
    if selected {
        b.rect(
            l - 2.,
            top - 2.,
            r - l + 4.,
            end - top + 4.,
            NONE,
            BLUE,
            1.55,
        );
    }
}

// Sichtflächen in Blickrichtung (dy,-dx). Die Tiefenprobe entscheidet nur
// über die Verdeckung. Fenster und Türen bleiben Vektoren auf der Wandfläche.
struct Face {
    id: u32,
    shift: f32,
    depth: f64,
    /// BIM-46: Oberkante einer Wand mit eigener Gestalt.
    oben: f64,
}
fn background(
    b: &mut Bild,
    v: &Page,
    p: &Profil,
    doc: &Doc,
    book: &Book,
    by_id: &Elements,
    formen: &wandform::Formen,
) -> Vec<(f32, f32)> {
    let mut mask = Vec::new();
    let mut depth: Vec<Option<Face>> = (0..1000).map(|_| None).collect();
    let dir = (p.b - p.a) * (1. / p.len);
    let u = |a: Pt| {
        let q = a - p.a;
        q.x * dir.x + q.y * dir.y
    };
    let z = |a: Pt| {
        let q = a - p.a;
        q.x * dir.y - q.y * dir.x
    };
    for i in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        // BIM-46: Bogen und Enddicke am Wandfuß, die Oberkante je Spalte.
        if let Some(form) = formen.get(i.id) {
            for (a, c, h) in wandform::flaechen(form) {
                let (l, r) = (v.x(u(a)), v.x(u(c)));
                let lo = l.min(r).round().clamp(0., 1000.) as usize;
                let hi = l.max(r).round().clamp(0., 1000.) as usize;
                for (t, slot) in depth[lo..hi].iter_mut().enumerate() {
                    let q = (((lo + t) as f32 + 0.5 - l) / (r - l)) as f64;
                    let dist = z(a) + (z(c) - z(a)) * q;
                    if dist > 0.0001 && slot.as_ref().is_none_or(|s| dist < s.depth) {
                        let oben = h[0] + (h[1] - h[0]) * q;
                        *slot = Some(Face { id: i.id, shift: f32::NAN, depth: dist, oben });
                    }
                }
            }
            continue;
        }
        let d = i.b - i.a;
        let norm = Pt::new(-d.y, d.x) * (0.5 * i.thick / i.a.dist(i.b).max(0.001));
        let f = [i.a + norm, i.b + norm, i.b - norm, i.a - norm];
        for j in 0..4 {
            let a = f[j];
            let c = f[(j + 1) % 4];
            let l = v.x(u(a));
            let r = v.x(u(c));
            let lo = l.min(r).round().clamp(0., 1000.) as usize;
            let hi = l.max(r).round().clamp(0., 1000.) as usize;
            if hi <= lo || z(a).max(z(c)) < 0.0001 {
                continue;
            }
            let shift = match j {
                0 => l - v.x(u(i.a)),
                2 => l - v.x(u(i.b)),
                _ => f32::NAN,
            };
            for (t, slot) in depth[lo..hi].iter_mut().enumerate() {
                let q = ((lo + t) as f32 + 0.5 - l) / (r - l);
                let dist = z(a) + (z(c) - z(a)) * q as f64;
                if dist > 0.0001 && slot.as_ref().is_none_or(|s| dist < s.depth) {
                    *slot = Some(Face {
                        id: i.id,
                        shift,
                        depth: dist,
                        oben: i.height,
                    });
                }
            }
        }
    }
    for zone in p.rooms.iter().filter(|a| a.innen) {
        let first = v.x(zone.x0).round().clamp(0., 1000.) as usize;
        let end = v.x(zone.x1).round().clamp(0., 1000.) as usize;
        let mut ix = first;
        while ix < end {
            let Some(face) = &depth[ix] else {
                ix += 1;
                continue;
            };
            let l = ix as f32;
            ix += 1;
            while ix < end
                && depth[ix]
                    .as_ref()
                    .is_some_and(|s| s.id == face.id && s.shift.to_bits() == face.shift.to_bits())
            {
                ix += 1;
            }
            let r = ix as f32;
            let Some(wall) = by_id.get(&face.id) else { continue };
            let top = v.y(wall.height).max(v.top);
            let fill = if face.depth < 1.6 { 0xf0f3f4 } else { 0xf8fafa };
            if let Some(form) = formen.get(wall.id) {
                let oben: Vec<_> = depth[l as usize..ix].iter().flatten().map(|f| f.oben).collect();
                mask.extend(wandform::hinten(b, v, form, by_id, u, z, l, &oben, fill));
                continue;
            }
            b.rect(l, top, r - l, v.ff - top, fill, 0xb7c6cb, 0.65);
            if !face.shift.is_finite() {
                continue;
            }
            // BIM-39: Glas, Pfosten und Riegel einer Trennwand in der Ansicht.
            if let Some(raster) = crate::glaswand::raster(doc, book, wall) {
                let e = (wall.b - wall.a) * (1. / wall.a.dist(wall.b).max(1e-9));
                for t in &raster.teile {
                    let [a, z] = t.x.map(|x| v.x(u(wall.a + e * x)) + face.shift);
                    let (x0, x1) = (a.min(z).max(l), a.max(z).min(r));
                    let (y0, y1) = (v.y(t.z[1]).max(top), v.y(t.z[0]));
                    if x1 - x0 > 0.05 && y1 - y0 > 0.05 {
                        let glas = t.art == crate::glaswand::Teilart::Glas;
                        let farbe = if glas { crate::glaswand::ansicht::GLAS } else { crate::glaswand::ansicht::PROFIL };
                        b.rect(x0, y0, x1 - x0, y1 - y0, farbe, 0x98aab1, 0.4);
                    }
                }
            }
            for o in by_id.children(face.id) {
                let a = v.x(u(o.a)) + face.shift;
                let z = v.x(u(o.b)) + face.shift;
                let x = a.min(z).max(l);
                let w = a.max(z).min(r) - x;
                let y = v.y(o.height + o.sill).max(top);
                let h = v.y(o.sill) - y;
                if w < 1. || h < 2. {
                    continue;
                }
                mask.push((x, x + w));
                let door = o.kind == Kind::Door;
                b.rect(
                    x,
                    y,
                    w,
                    h,
                    if door { 0xe8e5de } else { 0xddeff4 },
                    0x788f98,
                    1.,
                );
                if w > 7. && h > 8. {
                    let t = (v.k * 0.065).clamp(0.8, 3.);
                    b.rect(
                        x + t,
                        y + t,
                        w - 2. * t,
                        h - 2. * t,
                        if door { 0xf5f4f0 } else { 0xedf8fc },
                        0x98aab1,
                        0.85,
                    );
                    if !door {
                        b.line([x + t, y + t], [x + w - t, y + t], 1.7, WHITE);
                        b.line([x, y + h], [x + w, y + h], 1.5, 0x879ca5);
                    }
                }
            }
        }
    }
    mask
}
fn tick(b: &mut Bild, x: f32, y: f32) {
    b.line([x, y - 6.], [x, y + 6.], 0.7, SUB);
    slash(b, x, y);
}
fn chain(b: &mut Bild, v: &Page, mut marks: Vec<f64>, offset: f32) {
    marks.sort_by(f64::total_cmp);
    marks.dedup_by(|a, b| (*a - *b).abs() < 0.0005);
    if marks.len() < 2 {
        return;
    }
    let l = v.x(marks[0]);
    let r = v.x(*marks.last().unwrap());
    for &q in &marks {
        let x = v.x(q);
        b.line([x, 388. + offset], [x, 410. + offset], 0.65, FINE);
        tick(b, x, 406. + offset);
    }
    b.line([l, 406. + offset], [r, 406. + offset], 0.8, SUB);
    for s in marks.windows(2) {
        let a = v.x(s[0]);
        let z = v.x(s[1]);
        let t = num(s[1] - s[0]);
        let width = t.len() as f32 * 7.7 + 6.;
        let x = if z - a > width {
            (a + z) * 0.5
        } else if a == l {
            l - width * 0.6
        } else if z == r {
            r + width * 0.6
        } else if z - a >= 10. {
            // PLN-07: Die gemeinsame Anordnung rückt die Zahl neben die Kette.
            (a + z) * 0.5
        } else {
            continue;
        };
        let von = b.marks.len();
        b.text(x, 395. + offset, t, 12., INK, true, 0);
        b.gruppe(von, "schnittkette", [(a + z) * 0.5, 402. + offset]);
    }
    if marks.len() > 2 {
        for x in [l, r] {
            b.line([x, 412. + offset], [x, 445. + offset], 0.7, FINE);
            tick(b, x, 439. + offset);
        }
        b.line([l, 439. + offset], [r, 439. + offset], 0.9, SUB);
        let von = b.marks.len();
        b.text(
            (l + r) * 0.5,
            426. + offset,
            format!("{} m", num(marks.last().unwrap() - marks[0])),
            13.,
            INK,
            true,
            0,
        );
        b.gruppe(von, "schnittgesamt", [(l + r) * 0.5, 435. + offset]);
    }
}
fn levels(b: &mut Bild, v: &Page, mut values: Vec<f64>, mut right: Vec<f64>, l: f32, r: f32) {
    values.sort_by(f64::total_cmp);
    let mut prev = 999.;
    for &height in &values {
        let y = v.y(height);
        if prev - y < 1. {
            continue;
        }
        prev = y;
        let val = if height.abs() < 0.0005 {
            "±0,000".into()
        } else {
            format!("{height:+.3}").replace('.', ",")
        };
        b.line([28., y], [l - 5., y], 0.8, FINE);
        let von = b.marks.len();
        b.text(80., y - 10., val, 12., SUB, true, 1);
        b.poly(&[[87., y], [82., y - 8.], [92., y - 8.]], BLUE, NONE, 0.);
        b.gruppe(von, "hoehe", [87., y]);
    }
    right.sort_by(f64::total_cmp);
    for pair in right.windows(2) {
        let a = v.y(pair[0]);
        let z = v.y(pair[1]);
        if a - z < 0.01 {
            continue;
        }
        for y in [a, z] {
            b.line([r + 5., y], [932., y], 0.65, FINE);
            slash(b, 924., y);
        }
        b.line([924., a], [924., z], 0.82, SUB);
        if a - z > 8. {
            let von = b.marks.len();
            b.text(
                934.,
                (a + z) * 0.5,
                num(pair[1] - pair[0]),
                12.,
                INK,
                true,
                -1,
            );
            b.gruppe(von, "hoehenmass", [924., (a + z) * 0.5]);
        }
    }
}

// Ein gemeinsames Fach pro Bauteil. Bei sehr engem Raster entfallen
// zunächst die Langtexte. Die Kreise behalten ihre Trefferkoordinaten.
struct Ref {
    id: u32,
    x: f32,
    top: f32,
    end: f32,
    window: bool,
}
fn references(b: &mut Bild, mut spots: Vec<Ref>, selected: Option<u32>, v: &Page) -> Vec<Treffer> {
    let mut hits = Vec::new();
    spots.sort_by(|a, b| a.x.total_cmp(&b.x));
    let n = spots.len().min(22);
    let pitch = (900. / n.max(1) as f32).min(169.);
    let mut last = 20. - pitch;
    for (ix, sp) in spots.iter().take(n).enumerate() {
        let x = (sp.x + if sp.x < 500. { -36. } else { 36. })
            .max(last + pitch)
            .clamp(46., 954. - (n - ix - 1) as f32 * pitch);
        last = x;
        for (upper, cut, ty) in if sp.window {
            [(true, Cut::Head, sp.top), (false, Cut::Sill, sp.end)]
        } else {
            [(true, Cut::Slab, sp.top), (false, Cut::Base, sp.end)]
        } {
            let y = if upper { 43. } else { 365. };
            let offset = if upper { 24. } else { -18. };
            let active = selected == Some(sp.id);
            let sign = if x < sp.x { -1. } else { 1. };
            let target = sp.x + sign * 16.;
            b.line([x, y], [x, y + offset], 0.92, BLUE);
            b.line([x, y + offset], [target, ty], 0.92, BLUE);
            b.line([target, ty], [sp.x, ty], 0.92, BLUE);
            b.circle([sp.x, ty], 3., BLUE, WHITE, 0.8);
            let von = b.marks.len();
            b.circle([x, y], 15., if active { BLUE } else { WHITE }, BLUE, 1.35);
            b.text(
                x,
                y,
                format!("D{}", cut.code()),
                10.8,
                if active { WHITE } else { BLUE },
                true,
                0,
            );
            b.gruppe_fest(von, [x, y]);
            let von = b.marks.len();
            let side = if x < 500. { 1. } else { -1. };
            let label = x + side * 22.;
            if pitch > 138.
                && !hits
                    .iter()
                    .any(|h: &Treffer| h.y == y && (h.x - x).abs() < 250. && x > 500. && h.x < 500.)
            {
                b.text(
                    label,
                    y - 7.,
                    cut.name(),
                    12.7,
                    INK,
                    true,
                    if side > 0. { -1 } else { 1 },
                );
                b.text(
                    label,
                    y + 9.,
                    format!(
                        "{} {:02}   ·   {:+.3} m",
                        if sp.window { "F" } else { "W" },
                        sp.id,
                        (v.ff - ty) / v.k
                    )
                    .replace('.', ","),
                    11.8,
                    SUB,
                    false,
                    if side > 0. { -1 } else { 1 },
                );
                b.gruppe(von, "", [x, y]);
            }
            hits.push(Treffer {
                id: sp.id,
                x,
                y,
                cut,
                point: [sp.x, ty],
                scale: v.k,
            });
        }
    }
    hits
}

fn legend(b: &mut Bild, s: &Spec, id: u32, schematic: bool) {
    b.line([27., 457.], [973., 457.], 0.7, 0xc0cdd2);
    let von = b.marks.len();
    b.text(
        28.,
        477.,
        format!("W {:02}   ·   {:.0} mm", id, s.total()),
        12.5,
        INK,
        true,
        -1,
    );
    b.text(28., 494., if s.partition() { "Seite A → B" } else { "Außen → innen" }, 11.6, SUB, false, -1);
    for (x, c, title, value) in [
        (165., 0xebe4da, if s.partition() { "Innenputz" } else { "Außenputz" }, s.outside),
        (285., WOOL, s.insulation_name(), s.insulation),
        (435., CORE, s.core_name(), s.core),
        (570., 0xebe4da, "Innenputz", s.inside),
    ] {
        if value <= 0. { continue; }
        b.rect(x, 472., 9., 26., c, FINE, 0.7);
        b.text(x + 15., 477., title, 12., SUB, false, -1);
        b.text(x + 15., 494., format!("{value:.0} mm"), 12., INK, true, -1);
    }
    if schematic {
        b.text(
            972.,
            477.,
            "Boden und Decke schematisch",
            12.,
            SUB,
            false,
            1,
        );
        b.text(972., 494., "Maße und Höhen in m", 12., SUB, false, 1);
    }
    b.gruppe_fest(von, [28., 457.]);
}

// Wand- und Fenstergeometrie ist in beiden Blattvarianten identisch.
fn parts(
    b: &mut Bild,
    z: &mut Zellen,
    doc: &Doc,
    v: &Page,
    p: &Profil,
    by_id: &Elements,
    book: &Book,
    formen: &wandform::Formen,
    selected: Option<u32>,
) -> (Vec<Ref>, Option<Vec<f64>>, Vec<f64>) {
    let mut left_levels = None;
    let mut right_levels = Vec::new();
    let spec = |wall: &Item| {
        book.walls
            .get(&wall.id)
            .cloned()
            .unwrap_or_else(|| Spec::for_wall(wall.thick as f32 * 1000.))
    };
    let k = v.k;
    let mut refs = Vec::new();
    for part in &p.parts {
        let Some(wall) = by_id.get(&part.wall) else {
            continue;
        };
        let band = Band::new(p, wall, part, v);
        let a = v.x(part.x0);
        let c = v.x(part.x1);
        let top = v.y(wall.height);
        let mut s = spec(wall);
        let layered = (wall.thick >= 0.165 || (book.walls.contains_key(&wall.id) && s.partition()))
            && (s.total() - wall.thick as f32 * 1000.).abs() < 0.05 && s.range().is_ok();
        let left = part.outside_left;
        let glas = book.glaswaende.zu(wall.id).is_some(); // BIM-39
        let center = (a + c) * 0.5;
        let form = formen.get(wall.id); // BIM-46
        let mut elevations = vec![0., formen.oberkante(p, part).unwrap_or(wall.height)];
        if let Some(o) = part.opening.and_then(|id| by_id.get(&id)) {
            elevations.extend([o.sill, o.sill + o.height]);
        }
        left_levels.get_or_insert_with(|| elevations.clone());
        right_levels = elevations;
        if let Some(o) = part.opening.and_then(|id| by_id.get(&id)) {
            let y = v.y(o.sill + o.height);
            let end = v.y(o.sill);
            // BIM-39: Glastrennwände zeichnen ihr eigenes Raster.
            if !glas && form.is_none() {
                masonry(b, z, band, top, y, &s, layered, wall.id);
                masonry(b, z, band, end, v.ff, &s, layered, wall.id);
            }
            let on = selected == Some(o.id);
            if o.kind == Kind::Window {
                if let Some(win) = book.windows.get(&o.id) {
                    s.window_from(win);
                }
                // DET-05: Fugen, Anschlag und Rahmentiefe wie im Wandmodell.
                let m = crate::anschlusskante::einbaulage(book, o.id, wall.id, &s);
                if s.recess + m.rahmentiefe as f32 * 1000. + 10. <= s.total() {
                    s.frame = m.rahmentiefe as f32 * 1000.;
                }
                let einbau = [m.fuge_oben + m.aufsatz, m.fuge_unten, m.fuge_oben + m.anschlag_oben]
                    .map(|v| v as f32 * 1000.);
                let valid = layered
                    && s.floor() < wall.height as f32 * 1000.
                    && s.recess + s.frame + 10. <= s.total()
                    && s.glass < s.frame
                    && o.a.dist(o.b) > 2. * (m.fuge_seitlich + 0.065)
                    && o.height as f32 * 1000. > einbau[0] + einbau[1] + 130.;
                if !valid {
                    let thickness = wall.thick as f32 * 1000.;
                    s.frame = s.frame.min(thickness * 0.65);
                    s.glass = s.glass.min(s.frame * 0.5);
                    s.recess = (thickness - s.frame) * 0.5;
                }
                if form.is_none() {
                    window(b, v, band, y, end, &s, einbau, left, on);
                }
                // Die Details zeigen eine lotrechte Wand.
                if valid && form.is_none_or(|f| f.profile.lean == 0.) {
                    let (x, w) = band.span(s.recess, s.recess + s.frame);
                    refs.push(Ref {
                        id: o.id,
                        x: if w > 0. { x + w * 0.5 } else { center },
                        top: y,
                        end,
                        window: true,
                    });
                }
            } else if form.is_none() {
                let w = (k * 0.045).min(c - a);
                b.rect(
                    center - w / 2.,
                    y,
                    w,
                    end - y,
                    0xe3c8a9,
                    if on { BLUE } else { INK },
                    if on { 2. } else { 1. },
                );
                b.rect(a, y, c - a, (k * 0.055).min(end - y), 0xd2bd9e, INK, 1.);
            }
        } else {
            if !glas && form.is_none() {
                masonry(b, z, band, top, v.ff, &s, layered, wall.id);
            }
            if layered
                && form.is_none_or(|f| f.profile.lean == 0.)
                && s.floor() < wall.height as f32 * 1000.
                && !p
                    .parts
                    .iter()
                    .any(|q| q.wall == part.wall && q.opening.is_some())
                && !refs.iter().any(|q| q.id == wall.id)
            {
                refs.push(Ref {
                    id: wall.id,
                    x: center,
                    top,
                    end: v.ff,
                    window: false,
                });
            }
        }
    }

    // Nach den Wandflächen einmal je Wand zeichnen, auch bei schrägem
    // Schnitt durch Leibung und Auflager. Grundlage ist der reale Kernkörper.
    let mut seen = std::collections::BTreeSet::new();
    for part in &p.parts {
        let Some(wall) = by_id.get(&part.wall) else { continue };
        if formen.get(part.wall).is_some() || !book.walls.get(&part.wall).is_some_and(|s| s.lintel_mm.is_some() || s.lintels.is_some())
            || !seen.insert(part.wall) { continue; }
        let openings = by_id.children(part.wall).collect::<Vec<_>>();
        for t in crate::schichten::stuerze(doc,book,wall,&openings) {
            if let Some((l,r)) = crate::schnitt::solid_span(p,&t.polygon) {
                b.rect(v.x(l),v.y(t.oben),v.x(r)-v.x(l),v.y(t.unten)-v.y(t.oben),
                    0xc68945,if selected == Some(wall.id) { BLUE } else { INK },0.8);
            }
        }
    }
    wandform::zeichnen(b, z, doc, v, p, by_id, book, formen, selected); // BIM-46
    (refs, left_levels, right_levels)
}

fn body_spans(b: &mut Bild, v: &Page, spans: &[crate::baukoerper::Span]) {
    for s in spans {
        let paper = if s.wall {
            0xb7c9cd
        } else if s.kind == crate::baukoerper::Kind::Roof {
            0xe8caaa
        } else {
            0xd6e8ed
        };
        b.poly(
            &[
                [v.x(s.x0), v.y(s.z0)],
                [v.x(s.x1), v.y(s.z1)],
                [v.x(s.x1), v.y(s.underside(s.z1))],
                [v.x(s.x0), v.y(s.underside(s.z0))],
            ],
            paper,
            INK,
            0.95,
        );
    }
}
pub fn zeichne(doc: &Doc, book: &Book, p: &Profil, selected: Option<u32>) -> (Bild, Vec<Treffer>) {
    drawing(doc,book,p,selected,true,None)
}
#[cfg(test)]
pub(crate) fn canvas(doc: &Doc, book: &Book, p:&Profil, selected:Option<u32>) -> (Bild,Vec<Treffer>) {
    drawing(doc,book,p,selected,false,None)
}
fn drawing(doc: &Doc, book: &Book, p:&Profil, selected:Option<u32>, print:bool, mut targets:Option<&mut ModelView>) -> (Bild,Vec<Treffer>) {
    if let Some(house) = book.house.as_ref().filter(|h| h.active < h.levels.len()) {
        return stack(doc, book, p, selected, house, print, targets, None, false);
    }
    let mut b = Bild::default();
    let by_id = Elements::new(doc);
    let formen = wandform::Formen::neu(book, &by_id); // BIM-46
    let angepasst = formen.profil(p, || std::borrow::Cow::Owned(crate::raeume::im_modell(doc, book)));
    let p = angepasst.as_ref().unwrap_or(p);
    let first = p.parts.iter().find_map(|q| by_id.get(&q.wall));
    let extra = book.volumes.sections(book, p.a, p.b);
    let hallen = crate::halle::schnitt(book, p.a, p.b); // BIM-42
    if p.len <= 0.0001 || (first.is_none() && p.rooms.is_empty() && extra.is_empty() && hallen.is_empty()) {
        b.text(
            500.,
            249.,
            "Die Schnittlinie trifft kein Bauteil.",
            15.,
            SUB,
            true,
            0,
        );
        b.text(
            500.,
            273.,
            "Linie im Grundriss durch eine Wand oder einen Raum legen.",
            13.,
            SUB,
            false,
            0,
        );
        return (b, Vec::new());
    }
    let mut marks = Vec::new();
    let mut height = 0_f64;
    let mut chosen = None;
    for q in &p.parts {
        marks.extend([q.x0, q.x1]);
        if let Some(wall) = by_id.get(&q.wall) {
            height = height.max(formen.oberkante(p, q).unwrap_or(wall.height));
            if (wall.thick >= 0.165 || book.walls.get(&wall.id).is_some_and(Spec::partition))
                && (chosen.is_none()
                    || selected == Some(q.wall)
                    || selected.is_some() && selected == q.opening)
            {
                chosen = Some(wall)
            }
        }
    }
    for z in &p.rooms {
        marks.extend([z.x0, z.x1]);
    }
    if height == 0. {
        height = doc
            .items
            .iter()
            .filter(|i| i.kind == Kind::Wall)
            .map(|i| i.height)
            .fold(0., f64::max);
    }
    let mut bottom = 0f64;
    let mut upper = height;
    for s in &extra {
        bottom = bottom.min(s.underside(s.z0.min(s.z1)));
        upper = upper.max(s.z0.max(s.z1));
        marks.extend([s.x0, s.x1]);
    }
    for (q, _) in &hallen {
        marks.extend([q[0][0], q[1][0]]);
        upper = upper.max(q[2][1]);
    }
    let lo = marks.iter().copied().fold(p.len, f64::min);
    let hi = marks.iter().copied().fold(0., f64::max);
    let k = (786. / (hi - lo).max(0.001) as f32).min(248. / ((upper - bottom) as f32 + 0.9));
    b.units_per_mm = k / 1000.;
    b.nullpunkt = Some([500. - ((lo + hi) * 0.5) as f32 * k, 209. + (upper + bottom) as f32 * k / 2.]);
    let zero = 209. + (upper + bottom) as f32 * k / 2.;
    let v = Page {
        left: (lo + hi) * 0.5,
        k,
        ff: zero,
        top: zero - height as f32 * k,
    };
    if let Some(view) = targets.as_deref_mut() { view.walls(0, &v, p, &by_id, &formen); }
    let l = v.x(lo);
    let r = v.x(hi);
    let spec = |wall: &Item| {
        book.walls
            .get(&wall.id)
            .cloned()
            .unwrap_or_else(|| Spec::for_wall(wall.thick as f32 * 1000.))
    };
    let fallback = chosen.or(first).map(spec).unwrap_or_default();
    let mask = background(&mut b, &v, p, doc, book, &by_id, &formen);
    body_spans(&mut b, &v, &extra);
    let mut zellen = Zellen::neu(selected);
    let stamps = if book.rooms.is_empty() {
        Vec::new()
    } else {
        crate::raumdaten::stamps(book, 0, &crate::raeume::im_modell(doc, book))
    };
    for z in &p.rooms {
        let a = v.x(z.x0);
        let c = v.x(z.x1);
        let mut h = height;
        let mut near = None;
        for q in &p.parts {
            if (q.x0 - z.x1).abs() < 0.002 || (q.x1 - z.x0).abs() < 0.002 {
                if let Some(w) = by_id.get(&q.wall) {
                    h = h.min(w.height);
                    if near.is_none() || w.thick >= 0.165 {
                        near = Some(w);
                    }
                }
            }
        }
        let floor = near
            .filter(|w| w.thick >= 0.165)
            .map(spec)
            .unwrap_or_else(|| fallback.clone());
        if z.innen {
            floors(&mut b, &mut zellen, &v, a, c, h, &floor);
        }
        let area = format!("{:.2} m²", z.area).replace('.', ",");
        let label = room_number(&stamps, z.nr);
        let ww = (area.chars().count() as f32 * 8.6 + 10.)
            .max(84.)
            .max(label.chars().count() as f32 * 8.5 + 10.);
        if c - a > ww + 8. && h as f32 * k > 65. {
            let cy = v.y(h * 0.52);
            let cx = (0..=24)
                .map(|i| a + ww * 0.5 + (c - a - ww) * i as f32 / 24.)
                .filter(|x| {
                    !mask
                        .iter()
                        .any(|&(u, w)| *x + ww / 2. > u && *x - ww / 2. < w)
                })
                .min_by(|x, y| (2. * x - a - c).abs().total_cmp(&(2. * y - a - c).abs()))
                .unwrap_or((a + c) * 0.5);
            b.rect(
                cx - ww * 0.5,
                cy - 24.,
                ww,
                if z.innen { 48. } else { 61. },
                WHITE,
                NONE,
                0.,
            );
            b.text(cx, cy - 11., label, 12.4, BLUE, true, 0);
            b.line([cx - ww * 0.38, cy], [cx + ww * 0.38, cy], 0.8, FINE);
            b.text(cx, cy + 12., area, 14., INK, true, 0);
            if !z.innen {
                b.text(cx, cy + 28., "Achsfläche", 11., SUB, false, 0);
            }
        }
    }
    let (refs, left_levels, right_levels) = parts(&mut b, &mut zellen, doc, &v, p, &by_id, book, &formen, selected);
    zellen.kanten(&mut b);
    if let Some(left) = left_levels {
        levels(&mut b, &v, left, right_levels, l, r);
    }
    chain(&mut b, &v, marks, 0.);
    if let Some(w) = chosen {
        if (fallback.total() - w.thick as f32 * 1000.).abs() < 0.1 {
            legend(&mut b, &fallback, w.id, p.rooms.iter().any(|q| q.innen));
        }
    } else if !p.rooms.is_empty() {
        b.text(
            972.,
            484.,
            "Boden und Decke schematisch   ·   Maße in m",
            12.,
            SUB,
            false,
            1,
        );
    }
    einrichtung::draw(&mut b, book, p, &v);
    for (q, farbe) in crate::platte::decke::ansicht::schnitt(book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [v.x(x), v.y(z)]), farbe, SUB, 0.64);
    }
    // BIM-11: Höhenkote der Halbebenen.
    for (x, z, t) in crate::teilgeschoss::ansicht::schnittkoten(book, p.a, p.b) {
        b.line([v.x(x) - 5., v.y(z)], [v.x(x) + 5., v.y(z)], 0.9, INK);
        b.text(v.x(x), v.y(z) - 6., t, 10., INK, false, 0);
    }
    // CAD-13: geschnittene Stützen und Träger.
    for (q, farbe) in crate::stuetze::ansicht::schnitt(book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [v.x(x), v.y(z)]), farbe, INK, 1.2);
    }
    // BIM-42: geschnittene Wand- und Dachplatten.
    for (q, farbe) in &hallen {
        b.poly(&q.map(|[x, z]| [v.x(x), v.y(z)]), *farbe, INK, 0.7);
    }
    // BIM-16: geschnittene Rampen, Schachtwände und Kabinen.
    for (q, farbe) in crate::erschliessung::schnitt(book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [v.x(x), v.y(z)]), farbe, INK, 0.9);
    }
    // BIM-32: geschnittene Balkone.
    for (q, farbe) in crate::balkon::schnitt(doc, book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [v.x(x), v.y(z)]), farbe, INK, 0.7);
    }
    // LAND-10: Rohre und Schächte im Außenbereich.
    for (q, farbe) in crate::aussenleitungen::schnitt(doc, book, p.a, p.b) {
        let q: Vec<_> = q.iter().map(|&[x, z]| [v.x(x), v.y(z)]).collect();
        b.poly(&q, farbe, INK, 0.7);
    }
    // BIM-14: geschnittene Verschattungskästen, mittlere Linie wie die Rahmenprofile.
    for (q, farbe) in crate::oeffnung::ansicht::schnitt(doc, book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [v.x(x), v.y(z)]), farbe, INK, 0.7);
    }
    // BIM-15: geschnittene Bekleidung, Tragprofile, Pfosten und Riegel.
    for (q, farbe) in crate::fassade::ansicht::schnitt(doc, book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [v.x(x), v.y(z)]), farbe, INK, 0.7);
    }
    // BIM-39: geschnittene Glastrennwände.
    for (q, farbe) in crate::glaswand::ansicht::schnitt(doc, book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [v.x(x), v.y(z)]), farbe, INK, 0.7);
    }
    crate::brandschutz::ansicht::schnitt_zeichnen(&mut b, doc, book, [p.a, p.b], &|[x, z]| [v.x(x), v.y(z)]); // BRA-01
    crate::achsen::ansicht::schnitt_zeichnen(&mut b, book, [p.a, p.b], |s| v.x(s), v.y(upper), v.y(bottom)); // BIM-33
    leitungen::draw(&mut b,book,p,&v,[lo,hi],targets);
    let marks = b.marks.len();
    let hits = references(&mut b, refs, selected, &v);
    if !print {
        b.marks.truncate(marks);
        b.gruppen.retain(|g| g.bis <= marks);
    }
    (b, hits)
}

// In der gestapelten Ansicht bleiben alle Geschosse in derselben Projektion.
// Nur der aktive Grundriss liefert Anfasser und die untere Maßkette.
use crate::gebaeude::{House, Plate};
use crate::treppe::Stair;

/// Stationen ab Schnittbeginn A. a,b sind immer in Aufstiegsrichtung geordnet.
/// u,w messen den Abstand vom Steigungsanfang längs des jeweiligen Auftritts.
#[derive(Clone, Copy, Debug)]
struct Step {
    j: usize,
    a: f64,
    b: f64,
    u: f64,
    w: f64,
    top: f64,
    /// BIM-16: Podest einer L- oder U-Treppe, waagrecht ohne Laufplatte.
    podest: bool,
}
fn steps(s: &Stair, rise_total: f64, p: &Profil) -> Vec<Step> {
    if !s.gerade() {
        return form_steps(s, rise_total, p);
    }
    let mut result: Vec<Step> = Vec::new();
    let len = s.start.dist(s.end);
    if p.len < 1e-8 || s.rises < 2 || len < 1e-8 {
        return result;
    }
    let pitch = s.going();
    let rise = rise_total / s.rises as f64;
    let dir = s.axis();
    let at = |q: f64| {
        let pt = p.a + (p.b - p.a) * (q / p.len) - s.start;
        pt.x * dir.x + pt.y * dir.y
    };
    for j in 0..s.rises - 1 {
        let (lo, hi) = s.tread(j);
        let ring = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
        let Some((mut a, mut b)) = crate::platte::strecken(&ring, p.a, p.b).into_iter().next()
        else {
            continue;
        };
        if at(a) > at(b) {
            std::mem::swap(&mut a, &mut b);
        }
        // Auf einer gemeinsamen Vorderkante zählt nur der höhere Auftritt.
        if result
            .last()
            .is_some_and(|st| (st.a - a).abs() < 1e-7 && (st.b - b).abs() < 1e-7)
        {
            result.pop();
        }
        let local = |q: f64| (at(q) - j as f64 * pitch).clamp(0., pitch);
        result.push(Step {
            j,
            a,
            b,
            u: local(a),
            w: local(b),
            top: (j + 1) as f64 * rise,
            podest: false,
        });
    }
    result
}

/// BIM-16: Schnitt durch L-, U- und gewendelte Treppen. Jede Stufenfläche
/// wird mit der Schnittlinie verschnitten. u und w geben die Lage zwischen
/// Vorder- und Hinterkante, auf das mittlere Auftrittsmaß skaliert, damit
/// Laufplatte und Setzstufe wie bei der geraden Treppe gezeichnet werden.
fn form_steps(s: &Stair, rise_total: f64, p: &Profil) -> Vec<Step> {
    let mut result: Vec<Step> = Vec::new();
    if p.len < 1e-8 || s.rises < 2 {
        return result;
    }
    let pitch = s.going();
    let rise = rise_total / s.rises as f64;
    let at = |q: f64| p.a + (p.b - p.a) * (q / p.len);
    for (j, t) in s.abschnitte().iter().enumerate() {
        let Some((mut a, mut b)) = crate::platte::strecken(&t.ecken, p.a, p.b).into_iter().next()
        else {
            continue;
        };
        let (mut fa, mut fb) = (t.anteil(at(a)), t.anteil(at(b)));
        if fa > fb + 1e-9 {
            std::mem::swap(&mut a, &mut b);
            std::mem::swap(&mut fa, &mut fb);
        }
        if result
            .last()
            .is_some_and(|st| (st.a - a).abs() < 1e-7 && (st.b - b).abs() < 1e-7)
        {
            result.pop();
        }
        result.push(Step {
            j,
            a,
            b,
            u: fa * pitch,
            w: fb * pitch,
            top: (j + 1) as f64 * rise,
            podest: t.podest,
        });
    }
    result
}

fn plate_spans(house: &House, ix: usize, p: &Profil) -> Vec<(f64, f64)> {
    let outline = &house.levels[ix].plate.outline;
    crate::platte::schnitt_mit_loechern(outline, &house.loecher(ix), p.a, p.b)
}

/// Die Wange liegt in Ansicht hinter den geschnittenen Tritt- und Setzstufen.
/// Der seitliche Anschnitt beginnt mit dem tatsächlich getroffenen Auftritt.
fn stair_section(
    b: &mut Bild,
    v: &Page,
    s: &Stair,
    run: &[Step],
    rise_total: f64,
) -> Vec<(f32, f32)> {
    let mut reserved = Vec::new();
    let pitch = s.going();
    let rise = rise_total / s.rises as f64;
    let mid = (v.top + v.ff) * 0.5;
    let wood = 0xe6bb83;
    for t in run {
        let a = v.x(t.a);
        let c = v.x(t.b);
        let y = v.y(t.top);
        if t.podest {
            // Podest waagrecht geschnitten: Platte nach Bauart, darüber der Belag.
            let d = s.art.bauart.laufplatte().max(0.04);
            let z = v.y(t.top - d);
            b.rect(a.min(c), y, (c - a).abs(), z - y, 0xd7e0e2, NONE, 0.);
            b.line([a, z], [c, z], 1.45, SUB);
            b.rect(a.min(c), y, (c - a).abs(), 0.04 * v.k, wood, INK, 0.75);
            b.line([a, y], [c, y], 1.15, INK);
            continue;
        }
        let low = t.top - rise;
        let base = |q: f64| low + q / pitch * rise;
        let y0 = v.y(base(t.u) + rise);
        let y1 = v.y(base(t.w) + rise);
        let z0 = v.y((base(t.u) - 0.10).max(0.));
        let z1 = v.y((base(t.w) - 0.10).max(0.));
        if y1 < mid + 23. && z0 > mid - 23. {
            reserved.push((a.min(c) - 2., a.max(c) + 2.));
        }
        if t.w - t.u > 1e-8 {
            b.poly(&[[a, y0], [c, y1], [c, z1], [a, z0]], 0xd7e0e2, NONE, 0.);
            b.line([a, y0], [c, y1], 0.72, FINE);
            b.line([a, z0], [c, z1], 1.45, SUB);
            if v.k > 28. {
                let u = 0.6;
                let x = a + (c - a) * u;
                let z = z0 + (z1 - z0) * u;
                let h = ((z - y) * 0.6).clamp(0., 3.2);
                b.line(
                    [x, z - 0.8],
                    [x + (c - a).signum() * h, z - h - 0.8],
                    0.65,
                    FINE,
                );
            }
        }
        // Auftritt 40 mm, Setzstufe 20 mm. Für den Schrägschnitt wird die
        // Setzstufenbreite entlang der Schnittlinie projiziert.
        let thick = 0.04 * v.k;
        if t.u < 0.020 - 1e-8 {
            let d = if t.w <= 0.020 {
                c
            } else {
                a + (c - a) * ((0.020 - t.u) / (t.w - t.u)) as f32
            };
            b.rect(a.min(d), y, (a - d).abs(), v.y(low) - y, wood, INK, 0.76);
        }
        b.rect(a.min(c), y, (c - a).abs(), thick, wood, INK, 0.75);
        b.line([a, y], [c, y], 1.15, INK);
        if t.j + 2 == s.rises && (t.w - pitch).abs() < 1e-7 && t.w > t.u + 1e-8 {
            b.line([c, y], [c, v.y(rise_total)], 1.5, INK);
        }
    }
    // Das Maß liegt auf dem letzten vollständig überdeckten Auftritt.
    // Bei Querschnitten oder Anschnitten bleibt die Höhenkette außen.
    if let Some(t) = run
        .iter()
        .find(|t| t.j + 1 == s.covered && t.u < 1e-7 && (t.w - pitch).abs() < 1e-7)
    {
        let x = v.x((t.a + t.b) * 0.5);
        let foot = v.y(t.top);
        let height = foot - v.top;
        if height > 64. && (v.x(t.a) - v.x(t.b)).abs() > 6. {
            let cy = (foot + v.top) * 0.5;
            let label = format!("{} m", num(height as f64 / v.k as f64));
            let width = label.chars().count() as f32 * 6.8 + 9.;
            let l = x - width * 0.5;
            let r = x + width * 0.5;
            if !run.iter().any(|q| {
                v.x(q.a.min(q.b)) < r
                    && v.x(q.a.max(q.b)) > l
                    && v.y(q.top + rise) < cy + 9.
                    && v.y(q.top - rise - 0.1) > cy - 9.
            }) {
                b.line([x, v.top], [x, foot], 0.85, BLUE);
                for y in [v.top, foot] {
                    b.line([x - 3.1, y + 3.1], [x + 3.1, y - 3.1], 1.45, BLUE);
                }
                b.rect(l, cy - 8.5, width, 17., WHITE, NONE, 0.);
                b.text(x, cy, label, 11.3, BLUE, true, 0);
                reserved.push((l, r));
            }
        }
    }
    reserved
}

// BIM-21: Tragplatte und Fußbodenaufbau als Zellen. Die Wandfüße unter
// OK FFB bleiben zunächst frei und folgen nach den Wänden, damit sie deren
// Schicht übernehmen. Der Estrich endet so an der Innenseite der Wand.
fn plate_section(
    b: &mut Bild,
    z: &mut Zellen,
    v: &Page,
    p: &Plate,
    spans: &[(f64, f64)],
    active: bool,
    feet: &[(f64, f64, bool, u32)],
    line: &holzdecke::Linie,
) -> Vec<(f64, f64, bool, u32)> {
    // v.ff ist immer die Oberkante des Belags, auch auf der Dachplatte.
    let finish = p.finish as f32 * v.k;
    let core = p.slab as f32 * v.k;
    let mut later = Vec::new();
    for &(a, c) in spans {
        let l = v.x(a);
        let r = v.x(c);
        if r - l < 0.01 {
            continue;
        }
        if let Some(h) = &p.holz {
            holzdecke::rohdecke(b, z, v, p, h, line, (a, c)); // BIM-04
        } else {
            z.add(b, l, r, v.ff + finish, v.ff + finish + core, Art::Beton, None);
        }
        let mut cursor = a;
        for &(from, to, raised, color) in feet {
            let start = from.max(cursor);
            let stop = to.min(c);
            if start >= stop {
                continue;
            }
            if start > cursor {
                floor_section(b, z, v, p, v.x(cursor), v.x(start), active);
            }
            later.push((start, stop, raised, color));
            cursor = stop;
        }
        if cursor < c {
            floor_section(b, z, v, p, v.x(cursor), r, active);
        }
    }
    later
}

fn floor_section(b: &mut Bild, z: &mut Zellen, v: &Page, p: &Plate, l: f32, r: f32, active: bool) {
    // Beim Übergang von Modell- zu Blattkoordinaten können die Enden
    // eines Rundungsspalts zusammenfallen. Kein Strich ohne Breite.
    if r <= l {
        return;
    }
    let mut y = v.ff;
    for (m, art) in [
        (p.top, Art::Belag(0xd7b485)),
        (p.screed, Art::Estrich),
        (p.finish - p.top - p.screed, Art::Trittschall),
    ] {
        let h = m as f32 * v.k;
        z.add(b, l, r, y, y + h, art, None);
        y += h.max(0.);
    }
    // Bedienzeichen: das aktive Geschoss nur in der Arbeitsansicht.
    if active {
        b.line([l, v.ff], [r, v.ff], 2.1, BLUE);
    }
}

/// Wandfuß zwischen OK FFB und OK Rohdecke aus dem Bodenaufbau des Modells
/// (`platte::boden::layout`). Er übernimmt die Schicht der Wand darüber.
/// Steht die Wand auf dem Estrich, liegt nur die Belagsebene unter ihr.
fn wall_feet(b: &mut Bild, z: &mut Zellen, v: &Page, p: &Plate, feet: &[(f64, f64, bool, u32)]) {
    for &(a, c, raised, color) in feet {
        let (l, r) = (v.x(a), v.x(c));
        if r - l < 0.01 {
            continue;
        }
        let h = (if raised { p.top } else { p.finish }) as f32 * v.k;
        let fallback = match color {
            WOOL => Art::Daemmung,
            0xf7f8f4 => Art::Putz,
            _ => Art::Kern(0),
        };
        let above: Vec<_> = z
            .liste
            .iter()
            .filter(|q| q.wand.is_some() && (q.u - v.ff).abs() < 0.1 && q.su.abs() < 0.1 && q.r > l && q.l < r)
            .map(|q| (q.l.max(l), q.r.min(r), q.art, q.wand))
            .collect();
        let mut cuts = vec![l, r];
        for &(x0, x1, ..) in &above {
            cuts.extend([x0, x1]);
        }
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|p, q| (*p - *q).abs() < 0.005);
        for pair in cuts.windows(2) {
            let m = (pair[0] + pair[1]) * 0.5;
            let (art, wand) = above
                .iter()
                .find(|q| q.0 <= m && q.1 >= m)
                .map_or((fallback, None), |q| (q.2, q.3));
            z.add(b, pair[0], pair[1], v.ff, v.ff + h, art, wand);
        }
        if raised {
            let mut y = v.ff + h;
            for (m, art) in [(p.screed, Art::Estrich), (p.finish - p.top - p.screed, Art::Trittschall)] {
                let d = m as f32 * v.k;
                z.add(b, l, r, y, y + d, art, None);
                y += d.max(0.);
            }
        }
    }
}
fn kote(z: f64) -> String {
    if z.abs() < 0.0005 {
        "±0,000".into()
    } else {
        format!("{z:+.3}").replace('.', ",")
    }
}
fn datum(b: &mut Bild, y: f32, z: f64, label: &str, schluessel: &str, active: bool, left: f32) {
    let c = if active { BLUE } else { SUB };
    b.line(
        [22., y],
        [left - 4., y],
        if active { 1.1 } else { 0.72 },
        if active { BLUE } else { FINE },
    );
    let von = b.marks.len();
    b.poly(&[[101., y], [96., y - 8.], [106., y - 8.]], c, NONE, 0.);
    b.text(90., y - 9.5, kote(z), 12.4, c, true, 1);
    b.text(22., y - 24., label, 11.8, c, true, -1);
    b.gruppe(von, schluessel, [101., y]);
}
fn vert(b: &mut Bild, x: f32, a: f32, c: f32, value: f64, active: bool) {
    if c - a < 0.1 {
        return;
    }
    let col = if active { BLUE } else { SUB };
    b.line([x, a], [x, c], 0.85, col);
    for y in [a, c] {
        b.line([x - 6., y], [x + 5., y], 0.7, FINE);
        slash(b, x, y);
    }
    if c - a >= 8. {
        let von = b.marks.len();
        b.rect(x - 18., (a + c) * 0.5 - 7.5, 36., 15., WHITE, NONE, 0.);
        b.text(x, (a + c) * 0.5, num(value), 11.8, col, true, 0);
        b.gruppe(von, "hoehenmass", [x, (a + c) * 0.5]);
    }
}

fn stack_links(
    v: &Page,
    mut spots: Vec<Ref>,
    selected: Option<u32>,
    ix: usize,
    outer: (f32, f32),
) -> Vec<Treffer> {
    let mut hits = Vec::new();
    spots.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut order: Vec<_> = (0..spots.len()).collect();
    order.sort_by_key(|&j| {
        (
            Some(spots[j].id) != selected,
            j != 0 && j + 1 != spots.len(),
        )
    });
    // Randverweise außerhalb der Schnittkontur, weitere Verweise im
    // nächstgelegenen freien Streifen. Die Punkte bleiben exakt am Bauteil.
    for j in order {
        let s = &spots[j];
        let to_left = if spots.len() == 1 {
            s.x < 500.
        } else {
            j == 0 || (j + 1 != spots.len() && s.x < 500.)
        };
        let sign = if to_left { -1. } else { 1. };
        let preferred = if j == 0 && to_left {
            outer.0 - 35.
        } else if j + 1 == spots.len() && !to_left {
            outer.1 + 35.
        } else {
            s.x + sign * 35.
        };
        let mut x = None;
        for i in 0..=46 {
            let at = preferred + if i % 2 == 0 { 1. } else { -1. } * ((i + 1) / 2) as f32 * 34.;
            if (123. ..877.).contains(&at)
                && (at - s.x).abs() > 19.
                && hits.iter().all(|q: &Treffer| (q.x - at).abs() >= 33.)
                && spots.iter().all(|q| (q.x - at).abs() > 17.)
            {
                x = Some(at);
                break;
            }
        }
        let Some(x) = x else { continue };
        let mut add = |cut, y, ty| {
            hits.push(Treffer {
                id: s.id,
                x,
                y,
                cut,
                point: [s.x, ty],
                scale: v.k,
            })
        };
        if s.window {
            let center = ((s.top + s.end) * 0.5).clamp(43., 369.);
            let half = ((s.end - s.top) * 0.5).max(17.);
            add(Cut::Head, (center - half).max(21.), s.top);
            add(Cut::Sill, (center + half).min(388.), s.end);
        } else {
            add(
                if ix == 0 { Cut::Base } else { Cut::Slab },
                s.end.min(388.),
                s.end,
            );
        }
    }
    hits.sort_by(|a, b| {
        a.point[0]
            .total_cmp(&b.point[0])
            .then(a.point[1].total_cmp(&b.point[1]))
    });
    hits
}
fn draw_links(b: &mut Bild, hits: &[Treffer], selected: Option<u32>) {
    for h in hits {
        let elbow = [h.point[0] + (h.x - h.point[0]).signum() * 10., h.point[1]];
        b.line(h.point, elbow, 1., BLUE);
        b.line(elbow, [h.x, h.y], 1., BLUE);
    }
    for h in hits {
        let active = selected == Some(h.id);
        b.circle(h.point, if active { 3.5 } else { 3. }, BLUE, WHITE, 0.8);
        let von = b.marks.len();
        b.circle([h.x, h.y], 15., WHITE, WHITE, 2.);
        b.circle(
            [h.x, h.y],
            14.5,
            if active { BLUE } else { WHITE },
            BLUE,
            1.3,
        );
        b.text(
            h.x,
            h.y,
            format!("D{}", h.cut.code()),
            10.7,
            if active { WHITE } else { BLUE },
            true,
            0,
        );
        b.gruppe_fest(von, [h.x, h.y]);
    }
}

fn room_number(stamps: &[crate::raumdaten::Stamp], nr: usize) -> String {
    stamps
        .get(nr.saturating_sub(1))
        .map_or_else(|| format!("R {nr:02}"), |r| r.info.number.clone())
}
fn stamps(
    b: &mut Bild,
    p: &Profil,
    labels: &[crate::raumdaten::Stamp],
    v: &Page,
    active: bool,
    mask: &[(f32, f32)],
    hits: &[Treffer],
    stairs: &[(f32, f32)],
) {
    let height = v.ff - v.top;
    if height < 24. {
        return;
    }
    for zone in &p.rooms {
        let a = v.x(zone.x0);
        let z = v.x(zone.x1);
        let area = format!("{:.2} m²", zone.area).replace('.', ",");
        let nr = room_number(labels, zone.nr);
        let min_width = nr.chars().count() as f32 * 7.7 + 10.;
        let full = height >= 54. && z - a > 92. && zone.innen;
        let width = if full {
            (area.chars().count() as f32 * 8.6 + 10.)
                .max(82.)
                .max(min_width)
        } else {
            min_width
        };
        if z - a < width + 8. {
            continue;
        }
        let cy = (v.ff + v.top) * 0.5;
        let hh = if full { 20. } else { 9. };
        let cx = (0..=32)
            .map(|i| a + 4. + width / 2. + (z - a - width - 8.) * i as f32 / 32.)
            .filter(|&x| {
                !stairs
                    .iter()
                    .any(|&(l, r)| x + width / 2. > l && x - width / 2. < r)
            })
            .filter(|&x| {
                !hits
                    .iter()
                    .any(|q| (q.x - x).abs() < width / 2. + 18. && (q.y - cy).abs() < hh + 17.)
            })
            .min_by_key(|&x| {
                let collision = mask
                    .iter()
                    .any(|&(l, r)| x + width / 2. + 2. > l && x - width / 2. - 2. < r);
                (collision, ((2. * x - a - z).abs() * 100.) as i32)
            });
        let Some(x) = cx else { continue };
        let von = b.marks.len();
        b.rect(x - width / 2., cy - hh, width, hh * 2., WHITE, NONE, 0.);
        let col = if active { BLUE } else { SUB };
        b.text(x, cy - if full { 9.5 } else { 0. }, nr, 11.8, col, true, 0);
        if full {
            b.text(x, cy + 9.5, area, 12.8, INK, true, 0);
        }
        let schluessel = labels.get(zone.nr.saturating_sub(1)).map_or_else(String::new, |r| format!("raum:{}", r.key));
        b.gruppe(von, schluessel, [x, cy]);
    }
}

mod arbeitsansicht;
pub(crate) use arbeitsansicht::{working, ModelView, Pick};

fn stack(
    doc: &Doc,
    book: &Book,
    p: &Profil,
    selected: Option<u32>,
    house: &House,
    print: bool,
    mut model: Option<&mut ModelView>,
    prepared: Option<&Prepared>,
    compact: bool,
) -> (Bild, Vec<Treffer>) {
    let mut b = Bild::default();
    let mut hits = Vec::new();
    let ix = house.active;
    let mut profiles = Vec::new();
    let mut wandformen = Vec::new(); // BIM-46
    let mut room_labels = Vec::new();
    let mut spans = Vec::new();
    let mut rims = Vec::new();
    let mut runs = Vec::new();
    let mut marks = Vec::new();
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut extents = |a: f64, c: f64| {
        lo = lo.min(a);
        hi = hi.max(c);
    };
    for i in 0..house.levels.len() {
        let level = prepared.map(|cache| cache.level(i));
        let mut drawn = if i == ix {
            p.clone()
        } else if let Some(data) = level {
            crate::schnitt::with_rooms(house.doc(doc,i),p.a,p.b,&data.rooms,Some(&data.elements))
        } else {
            crate::schnitt::berechne(house.doc(doc, i), p.a, p.b)
        };
        let formen = if book.volumes.forms.is_empty() {
            Default::default()
        } else if let Some(data) = level {
            wandform::Formen::neu(book, &data.elements)
        } else {
            wandform::Formen::neu(book, &Elements::new(house.doc(doc, i)))
        };
        // BIM-48: Räume mit den Kanten geformter Wände.
        let raeume = || match level {
            Some(data) => std::borrow::Cow::Borrowed(data.geformt.as_slice()),
            None => std::borrow::Cow::Owned(crate::raeume::im_modell(house.doc(doc, i), book)),
        };
        if let Some(neu) = formen.profil(&drawn, raeume) {
            drawn = neu;
        }
        wandformen.push(formen);
        let offen = house.cut_area(i) > 0.
            || !book.teilebenen.bereiche.is_empty()
            || !book.schornsteine.zuege.is_empty(); // BIM-47
        if !compact && (offen || !book.rooms.is_empty()) {
            // BIM-11, BIM-16: ohne Lufträume, Schächte und Rampenöffnungen.
            let rooms = crate::teilgeschoss::raeume(house.doc(doc, i), book, i);
            room_labels.push(crate::raumdaten::stamps(book, i, &rooms));
            for z in &mut drawn.rooms {
                if let Some(room) = rooms.get(z.nr - 1) {
                    z.area = room.flaeche;
                }
            }
        } else {
            room_labels.push(Vec::new());
        }
        let rim = match level {
            Some(data) => plattenrand::intersect(&data.rim, p),
            None => plattenrand::cut(house.doc(doc, i), book, &house.levels[i].plate, i == 0, p),
        };
        for band in &rim {
            extents(band.start, band.end);
        }
        rims.push(rim);
        // BIM-11: Über Lufträumen und Rücksprüngen ist die Geschossplatte offen.
        let cut = crate::teilgeschoss::platte::strecken(book, i, plate_spans(house, i, p), p.a, p.b);
        // BIM-27: Eine Schnittlinie kann mehrere Treppen des Geschosses treffen.
        let run: Vec<_> = house
            .laeufe(i)
            .filter(|_| i + 1 < house.levels.len())
            .filter_map(|s| {
                // BIM-16: Steighöhe, auch bis zu einem Teilgeschoss.
                let rise_total = s.height(house);
                let steps = steps(s, rise_total, p);
                let start = steps.first()?.a;
                let end = steps.last()?.b;
                extents(start.min(end), start.max(end));
                if ix == i {
                    marks.extend([start, end]);
                }
                Some((s, steps, rise_total))
            })
            .collect();
        runs.push(run);
        for &(a, c) in &cut {
            extents(a, c);
        }
        for t in &drawn.parts {
            extents(t.x0, t.x1);
            if i == ix {
                marks.extend([t.x0, t.x1]);
            }
        }
        for r in &drawn.rooms {
            extents(r.x0, r.x1);
            if i == ix && r.innen {
                marks.extend([r.x0, r.x1]);
            }
        }
        if i == ix && (marks.is_empty() || house.stairs.iter().any(|s| s.lower + 1 == i)) {
            for &(a, c) in &cut {
                marks.extend([a, c]);
            }
        }
        profiles.push(drawn);
        spans.push(cut);
    }
    let roof = crate::platte::strecken(&house.roof.outline, p.a, p.b);
    // BIM-24, BIM-37: Dacheinbauten und Schornsteine öffnen auch die Dachplatte.
    let roof = crate::dacheinbau::platte::strecken(book, roof, p.a, p.b);
    let extra = book.volumes.sections(book, p.a, p.b);
    for s in &extra {
        extents(s.x0, s.x1);
    }
    for &(a, c) in &roof {
        extents(a, c);
    }
    // BIM-40: geschnittene Nachbarhäuser und Gebäudefugen.
    let nachbarn = crate::hausgruppe::ansicht::schnitt(doc, book, p.a, p.b);
    for [x, _] in nachbarn.iter().flat_map(|n| &n.0) {
        extents(*x, *x);
    }
    let balkone = crate::balkon::schnitt(doc, book, p.a, p.b); // BIM-32
    for [s, _] in balkone.iter().flat_map(|(q, _)| q) {
        extents(*s, *s);
    }
    let dachrand_teile = dachrand::schneiden(doc, book, p.a, p.b); // BIM-13
    let dachrand_grenzen = dachrand::grenzen(&dachrand_teile);
    if let Some((a, c, ..)) = dachrand_grenzen {
        extents(a, c);
    }
    let hallen = crate::halle::schnitt(book, p.a, p.b); // BIM-42
    for (q, _) in &hallen {
        extents(q[0][0], q[1][0]);
    }
    if !lo.is_finite() || hi <= lo || p.len <= 0.0001 {
        b.text(
            500.,
            250.,
            "Die Schnittlinie trifft kein Geschoss.",
            15.,
            SUB,
            true,
            0,
        );
        b.text(
            500.,
            273.,
            "Linie im Grundriss durch das Gebäude legen.",
            13.,
            SUB,
            false,
            0,
        );
        return (b, hits);
    }
    let upper = house.top();
    let base = &house.levels[0].plate;
    let mut lower = house.z(0) - base.slab - base.finish;
    let mut peak = upper;
    for s in &extra {
        lower = lower.min(s.underside(s.z0.min(s.z1)));
        peak = peak.max(s.z0.max(s.z1));
    }
    let begruenung = crate::gruendach::schnitt(book, p.a, p.b); // BIM-23
    peak = crate::gruendach::hoechster_punkt(&begruenung).map_or(peak, |h| peak.max(h));
    let keile = crate::flachdach::schnitt(book, p.a, p.b); // BIM-25
    peak = keile.hoechster_punkt().map_or(peak, |h| peak.max(h));
    // BIM-24: Ein Kamin braucht Platz im Bild, die Kote gilt weiter dem First.
    let first = peak;
    let einbauten = crate::dacheinbau::schnitt(book, p.a, p.b);
    peak = einbauten.iter().flat_map(|e| &e.0).map(|q| q[1]).fold(peak, f64::max);
    let vorbauten = crate::vorbau::schnitt(doc, book, p.a, p.b); // BIM-38
    peak = vorbauten.iter().flat_map(|e| &e.0).map(|q| q[1]).fold(peak, f64::max);
    let sicherung = crate::dachsicherheit::schnitt(book, p.a, p.b); // BIM-26
    peak = crate::dachsicherheit::hoechster_punkt(&sicherung).map_or(peak, |h| peak.max(h));
    // BIM-16: Schachtgrube und Schachtkopf können über das Gebäude hinausreichen.
    let erschliessung = crate::erschliessung::schnitt(book, p.a, p.b);
    let (grube, kopf) = crate::erschliessung::spanne(&erschliessung).unwrap_or((lower, peak));
    let grube_unten = grube < lower;
    (lower, peak) = (lower.min(grube), peak.max(kopf));
    peak = crate::erschliessung::spanne(&hallen).map_or(peak, |(_, oben)| peak.max(oben)); // BIM-42
    // BIM-13: Fallrohr und Abdeckung brauchen Platz, die Höhenkoten bleiben
    // an First und Platte.
    let sohle = lower;
    // BIM-37: Drainage und Lichtschächte unter der Platte, der Zug über Dach.
    let keller = crate::keller::schnitt(doc, book, p.a, p.b);
    lower = keller.iter().flat_map(|k| &k.0).map(|q| q[1]).fold(lower, f64::min);
    let schornstein = crate::schornstein::schnitt(doc, book, p.a, p.b);
    peak = schornstein.iter().flat_map(|k| &k.0).map(|q| q[1]).fold(peak, f64::max);
    if let Some((unten, oben)) = crate::balkon::spanne(&balkone) {
        lower = lower.min(unten);
        peak = peak.max(oben);
    }
    if let Some((.., unten, oben)) = dachrand_grenzen {
        lower = lower.min(unten);
        peak = peak.max(oben);
    }
    for [_, z] in nachbarn.iter().flat_map(|n| &n.0) {
        (lower, peak) = (lower.min(*z), peak.max(*z)); // BIM-40
    }
    // LAND-10: Leitungen unter dem Haus brauchen ebenfalls Platz.
    let aussenleitungen = crate::aussenleitungen::schnitt(doc, book, p.a, p.b);
    if let Some((unten, oben)) = crate::aussenleitungen::spanne(&aussenleitungen) {
        (lower, peak) = (lower.min(unten), peak.max(oben));
    }
    let k = (676. / (hi - lo) as f32).min(358. / (peak - lower).max(0.01) as f32);
    b.units_per_mm = k / 1000.;
    let ordinate = |e: f64| 213. + ((peak + lower) * 0.5 - e) as f32 * k;
    let left = (lo + hi) * 0.5;
    b.nullpunkt = Some([500. - left as f32 * k, ordinate(0.)]);
    let cap = Page {
        left,
        k,
        ff: ordinate(upper),
        top: ordinate(upper),
    };
    let outline = (cap.x(lo), cap.x(hi));
    if let Some(view) = model.as_deref_mut() {
        if compact { view.size = [outline.1 - outline.0, ordinate(lower) - ordinate(peak)]; }
    }
    let mut labels = Vec::new();
    let mut opening_levels = Vec::new();
    // BIM-21: alle geschnittenen Schichten über alle Geschosse.
    let mut zellen = Zellen::neu(selected);
    for (i, f) in house.levels.iter().enumerate() {
        let active = i == ix;
        let z = house.z(i);
        let v = Page {
            left,
            k,
            ff: ordinate(z),
            top: ordinate(z + f.clear),
        };
        let d = house.doc(doc, i);
        let profile = &profiles[i];
        let fresh;
        let by_id=match prepared {
            Some(data)=> &data.level(i).elements,
            None=>{fresh=Elements::new(d); &fresh}
        };
        let mut mask = background(&mut b, &v, profile, d, book, by_id, &wandformen[i]);
        // BIM-16: Läufe hinter der Schnittebene, vor allem Geschnittenen.
        let laeufe = treppenansicht::sichtbar(house, doc, book, p, i, (lo, hi));
        mask.extend(treppenansicht::zeichnen(&mut b, &v, &laeufe));
        let color = |rank| match rank { 1 => WOOL, 2 => 0xf7f8f4, _ => CORE };
        let mut feet=Vec::new();
        if let Some(cache)=prepared {
            feet.extend(cache.level(i).feet.spans(p.a,p.b).into_iter()
                .map(|(a,b,raised,rank)|(a,b,raised,color(rank))));
        } else if let Some(layout)=crate::platte::boden::layout(d,book,&f.plate,&house.loecher(i)) {
            for layer in &layout.layers {
                feet.extend(layer.field.spans(p.a,p.b).into_iter().map(|(a,b)|(a,b,layer.raised,color(layer.rank))));
            }
            feet.sort_by(|a,b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        }
        let mut later = plate_section(&mut b, &mut zellen, &v, &f.plate, &spans[i], active && !print, &feet, &holzdecke::Linie::geschoss(house, book, i, p));
        // BIM-04: Vor der Plattenkante steht der Wandkern ebenfalls auf der
        // Rohdecke. Er übernimmt wie der übrige Wandfuß die Schicht darüber.
        later.extend(plattenrand::fuesse(&rims[i]).map(|(a, c)| (a, c, false, CORE)));
        // Nur den sichtbaren Deckstreifen zeichnen. Die Verankerung im
        // Untergrund ist kein Bestandteil des bündigen Oberflächenentwurfs.
        if !book.thresholds.is_empty() && f.plate.finish>0. {
            use crate::platte::boden::schwelle::{installed,Profile};
            for (door,record) in installed(d,book){
                let color=match record.kind{Profile::Cork=>0x956b3f,Profile::Steel=>0x687d8a,Profile::Brass=>0xbd903d};
                for (a,z) in crate::platte::strecken(&record.strip(door),p.a,p.b){
                    for &(l,r) in &spans[i]{
                        let (start,end)=(a.max(l),z.min(r));
                        if end>start{b.line([v.x(start),v.ff],[v.x(end),v.ff],1.85,color);}
                    }
                }
            }
        }
        plattenrand::draw(&mut b, &mut zellen, &v, &rims[i], |x| {
            profile
                .parts
                .iter()
                .find(|t| t.x0 <= x && x <= t.x1)
                .and_then(|t| book.walls.get(&t.wall))
                .is_some_and(|s| s.wood)
        });
        let mut protected = Vec::new();
        for (s, steps, total) in &runs[i] {
            if let Some(view) = model.as_deref_mut() {
                for step in steps {
                    view.add(i, Pick::Stair(s.nr), [v.x(step.a), v.y(step.top)], [v.x(step.b), v.y(step.top - 0.04)]);
                }
            }
            protected.extend(stair_section(&mut b, &v, s, steps, *total));
        }
        let (spots, _, mut edge) = parts(
            &mut b,
            &mut zellen,
            d,
            &v,
            profile,
            by_id,
            book,
            &wandformen[i],
            if active { selected } else { None },
        );
        wall_feet(&mut b, &mut zellen, &v, &f.plate, &later);
        ausbau::draw(&mut b, &mut zellen, &v, doc, book, i, p.a, p.b); // BIM-17
        if let Some(view) = model.as_deref_mut() {
            view.walls(i, &v, profile, by_id, &wandformen[i]);
            for &(a,c) in &spans[i] {
                view.add(i,Pick::Plate,[v.x(a),v.ff],[v.x(c),v.y(-f.plate.depth())]);
            }
            if compact && active {
                hits = stack_links(&v, spots, selected, i, outline);
                continue;
            }
            if compact { continue; }
        }
        if active {
            hits = stack_links(&v, spots, selected, i, outline);
            stamps(
                &mut b,
                profile,
                &room_labels[i],
                &v,
                true,
                &mask,
                &hits,
                &protected,
            );
        } else {
            stamps(
                &mut b,
                profile,
                &room_labels[i],
                &v,
                false,
                &mask,
                &[],
                &protected,
            );
        }
        // Geschossband: das aktive Geschoss nur in der Arbeitsansicht betont.
        let marked = active && !print;
        b.line(
            [14., v.top + 2.],
            [14., v.ff - 1.],
            if marked { 3.4 } else { 0.85 },
            if marked { BLUE } else { FINE },
        );
        labels.push((v.ff, z, format!("{}  ·  FFB", house.name(i)), format!("hoehe:{i}"), active));
        if let Some(o) = profile
            .parts
            .first()
            .and_then(|part| part.opening)
            .and_then(|id| by_id.get(&id))
        {
            for h in [o.sill, o.sill + o.height] {
                if h > 0. && h < f.clear {
                    opening_levels.push((v.y(h), z + h));
                }
            }
        }
        // Rechte Maßketten: Öffnungsabschnitte bzw. lichte Geschosshöhe.
        let right = outline.1;
        for y in [v.top, v.ff] {
            b.line([right + 5., y], [971., y], 0.64, FINE);
        }
        edge.retain(|q| *q >= 0. && *q <= f.clear);
        edge.extend([0., f.clear]);
        edge.sort_by(f64::total_cmp);
        edge.dedup_by(|a, b| (*a - *b).abs() < 0.0005);
        if edge.len() > 2 && v.ff - v.top > 58. {
            for pair in edge.windows(2) {
                let a = v.y(pair[1]);
                let c = v.y(pair[0]);
                if pair[0] > 0. {
                    b.line([right + 5., c], [911., c], 0.63, FINE);
                }
                vert(&mut b, 912., a, c, pair[1] - pair[0], false);
            }
        }
        vert(&mut b, 964., v.top, v.ff, f.clear, marked);
        let plate_height = f.plate.finish + f.plate.slab;
        let bottom = ordinate(z - plate_height);
        b.line([964., v.ff], [964., bottom], 0.85, SUB);
        if i == 0 {
            b.line([right + 5., bottom], [971., bottom], 0.63, FINE);
            slash(&mut b, 964., bottom);
        }
        if bottom - v.ff >= 15. {
            b.rect(945., (bottom + v.ff) * 0.5 - 6.5, 38., 13., WHITE, NONE, 0.);
            b.text(
                964.,
                (bottom + v.ff) * 0.5,
                num(plate_height),
                10.8,
                SUB,
                false,
                0,
            );
        }
    }
    if !roof.is_empty() {
        plate_section(&mut b, &mut zellen, &cap, &house.roof, &roof, false, &[], &holzdecke::Linie::dach(p));
        if let Some(view) = model.as_deref_mut() {
            for &(a,c) in &roof {
                view.add(house.levels.len()-1,Pick::Roof,[cap.x(a),cap.ff],[cap.x(c),cap.y(-house.roof.depth())]);
            }
        }
    }
    // BIM-21: Die Fassade läuft vor der Dachplatte bis OK Dachplatte durch.
    let oben = house.levels.len() - 1;
    let og = Page {
        left,
        k,
        ff: ordinate(house.z(oben)),
        top: ordinate(house.z(oben) + house.levels[oben].clear),
    };
    let dachrand = plattenrand::intersect(&crate::schichten::dachrandkoerper(house.doc(doc, oben), book), p);
    plattenrand::draw(&mut b, &mut zellen, &og, &dachrand, |x| {
        profiles[oben]
            .parts
            .iter()
            .find(|t| t.x0 <= x && x <= t.x1)
            .and_then(|t| book.walls.get(&t.wall))
            .is_some_and(|s| s.wood)
    });
    // BIM-21: Dächer aus BIM-13 in Schichten, zum Dach geführte Wände bis
    // an die Dachunterseite. Wo die Schnittlinie im Bauteil endet, steht
    // eine Bruchlinie.
    let absolut = Page { left, k, ff: ordinate(0.), top: ordinate(peak) };
    let dach = dachschnitt::spuren(book, p.a, p.b);
    let platte: Vec<_> = roof.iter().map(|&(a, c)| (cap.x(a), cap.x(c), cap.ff)).collect();
    dachschnitt::wandkoepfe(&mut b, &mut zellen, &absolut, &dach, book, og.top, &platte);
    dachschnitt::dachwaende(&mut b, &mut zellen, &absolut, doc, book, p.a, p.b);
    dachschnitt::zeichnen(&mut b, &mut zellen, &absolut, &dach);
    flachdach::zeichnen(&mut b, &mut zellen, &absolut, &keile); // BIM-25
    gruendach::zeichnen(&mut b, &mut zellen, &absolut, &begruenung); // BIM-23
    zellen.bruch = vec![cap.x(0.), cap.x(p.len)];
    zellen.kanten(&mut b);
    if let Some(view) = model.as_deref_mut() {
        view.zellen = std::mem::take(&mut zellen.liste); // PLN-14
    }
    dachsicherheit::zeichnen(&mut b, &absolut, &sicherung); // BIM-26
    dachrand::zeichnen(&mut b, &absolut, &dachrand_teile); // BIM-13
    if !roof.is_empty() && !compact {
        labels.push((cap.ff, upper, "OK Dach".to_string(), "hoehe:dach".into(), false));
        b.line([outline.1 + 5., cap.ff], [971., cap.ff], 0.65, FINE);
        b.line(
            [964., cap.ff],
            [964., ordinate(upper - house.roof.finish - house.roof.slab)],
            0.82,
            SUB,
        );
        slash(&mut b, 964., cap.ff);
    }
    // BIM-21: Dachflächen aus BIM-13 stehen schon als Schichten im Schnitt.
    let extra: Vec<_> = extra.iter().filter(|s| !dach.iter().any(|d| d.gleich(s))).copied().collect();
    body_spans(
        &mut b,
        &Page {
            left,
            k,
            ff: ordinate(0.),
            top: ordinate(peak),
        },
        &extra,
    );
    let view = Page { left, k, ff: ordinate(0.), top: ordinate(peak) };
    einrichtung::draw(&mut b, book, p, &view);
    // BIM-40: Die Fuge steht nach den Häusern in der Liste und bleibt sichtbar.
    for (q, farbe) in &nachbarn {
        let q: Vec<_> = q.iter().map(|&[x, z]| [view.x(x), view.y(z)]).collect();
        b.poly(&q, *farbe, INK, 0.7);
    }
    // BIM-12: Schichten mehrschichtiger Decken.
    for (q, farbe) in crate::platte::decke::ansicht::schnitt(book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [view.x(x), view.y(z)]), farbe, SUB, 0.64);
    }
    // BIM-11: Höhenkote der Halbebenen.
    for (x, z, t) in crate::teilgeschoss::ansicht::schnittkoten(book, p.a, p.b) {
        b.line([view.x(x) - 5., view.y(z)], [view.x(x) + 5., view.y(z)], 0.9, INK);
        let von = b.marks.len();
        b.text(view.x(x), view.y(z) - 6., t, 10., INK, false, 0);
        b.gruppe(von, "halbebene", [view.x(x), view.y(z)]);
    }
    // CAD-13: geschnittene Stützen und Träger.
    for (q, farbe) in crate::stuetze::ansicht::schnitt(book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [view.x(x), view.y(z)]), farbe, INK, 1.2);
    }
    // BIM-24: geschnittene Dachfenster, Lichtkuppeln und Durchdringungen.
    // BIM-38: ebenso Vordächer und Glasdächer der Wintergärten.
    for (q, farbe) in einbauten.iter().chain(&vorbauten) {
        let q: Vec<_> = q.iter().map(|&[x, z]| [view.x(x), view.y(z)]).collect();
        b.poly(&q, *farbe, INK, 0.7);
    }
    // BIM-42: geschnittene Wand- und Dachplatten.
    for (q, farbe) in &hallen {
        b.poly(&q.map(|[x, z]| [view.x(x), view.y(z)]), *farbe, INK, 0.7);
    }
    // BIM-16: geschnittene Rampen, Schachtwände und Kabinen.
    for (q, farbe) in &erschliessung {
        b.poly(&q.map(|[x, z]| [view.x(x), view.y(z)]), *farbe, INK, 0.9);
    }
    // BIM-32: geschnittene Balkone.
    for (q, farbe) in &balkone {
        b.poly(&q.map(|[x, z]| [view.x(x), view.y(z)]), *farbe, INK, 0.7);
    }
    // LAND-10: Rohre und Schächte im Außenbereich.
    for (q, farbe) in &aussenleitungen {
        let q: Vec<_> = q.iter().map(|&[x, z]| [view.x(x), view.y(z)]).collect();
        b.poly(&q, *farbe, INK, 0.7);
    }
    // BIM-37: Abdichtung, Lichtschächte, Drainage, Schornstein und Feuerstätten.
    for (q, farbe) in keller.iter().chain(&schornstein) {
        let q: Vec<_> = q.iter().map(|&[x, z]| [view.x(x), view.y(z)]).collect();
        b.poly(&q, *farbe, INK, 0.7);
    }
    // BIM-14: geschnittene Verschattungskästen, mittlere Linie wie die Rahmenprofile.
    for (q, farbe) in crate::oeffnung::ansicht::schnitt(doc, book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [view.x(x), view.y(z)]), farbe, INK, 0.7);
    }
    // BIM-15: geschnittene Bekleidung, Tragprofile, Pfosten und Riegel.
    for (q, farbe) in crate::fassade::ansicht::schnitt(doc, book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [view.x(x), view.y(z)]), farbe, INK, 0.7);
    }
    // BIM-39: geschnittene Glastrennwände.
    for (q, farbe) in crate::glaswand::ansicht::schnitt(doc, book, p.a, p.b) {
        b.poly(&q.map(|[x, z]| [view.x(x), view.y(z)]), farbe, INK, 0.7);
    }
    crate::brandschutz::ansicht::schnitt_zeichnen(&mut b, doc, book, [p.a, p.b], &|[x, z]| [view.x(x), view.y(z)]); // BRA-01
    crate::achsen::ansicht::schnitt_zeichnen(&mut b, book, [p.a, p.b], |s| view.x(s), ordinate(peak), ordinate(lower)); // BIM-33
    leitungen::draw(&mut b, book, p, &view, [lo, hi], model);
    if compact { return (b, hits); }
    if first > upper + 0.001 {
        labels.push((ordinate(first), first, "OK First".into(), "hoehe:first".into(), false));
    }
    if sohle < house.z(0) - base.slab - base.finish - 0.001 {
        let text = if grube_unten { "UK Schachtgrube" } else { "UK Platte" }; // BIM-16
        labels.push((ordinate(sohle), sohle, text.into(), "hoehe:sohle".into(), false));
    }
    // PLN-05: Traufe der geschnittenen Dächer.
    for d in crate::planbuch::hoehen::geschnitten(book, p.a, p.b) {
        if labels.iter().all(|l| (l.1 - d.traufe).abs() >= 0.0005) {
            let text = if d.flach { "Dachrand" } else { "Traufe" };
            labels.push((ordinate(d.traufe), d.traufe, text.into(), format!("hoehe:traufe:{}", d.name), false));
        }
    }
    // PLN-07: Jede Höhe bekommt ihre Kote. Liegen sie zu dicht, rückt die
    // gemeinsame Anordnung sie mit Hinweislinie auseinander. Die aktive Kote
    // sucht zuerst. Dieselbe Höhe steht nur einmal.
    labels.sort_by_key(|l| !l.4);
    let mut reserved: Vec<f32> = vec![];
    let mut gezeigt: Vec<f64> = vec![];
    for (y, z, text, schluessel, active) in labels {
        if gezeigt.iter().all(|other| (z - *other).abs() >= 0.0005) {
            datum(&mut b, y, z, &text, &schluessel, active && !print, outline.0);
            reserved.push(y);
            gezeigt.push(z);
        }
    }
    for (y, z) in opening_levels {
        if reserved.iter().all(|other| (y - *other).abs() >= 1.) {
            b.line([40., y], [outline.0 - 4., y], 0.65, FINE);
            let von = b.marks.len();
            b.poly(
                &[[101., y], [96., y - 7.], [106., y - 7.]],
                WHITE,
                FINE,
                0.82,
            );
            b.text(90., y - 8.5, kote(z), 11.5, SUB, false, 1);
            b.gruppe(von, "oeffnung", [101., y]);
            reserved.push(y);
        }
    }
    if print { draw_links(&mut b, &hits, selected); }
    chain(&mut b, &cap, marks, 20.);
    let floor = &house.levels[ix];
    b.line([22., 471.], [978., 471.], 0.75, 0xb7c7ce);
    let tafel = b.marks.len();
    // Ein langer Geschossname schiebt die folgenden Spalten weiter.
    let mut ende = 0f32;
    let mut spalte = |x: f32, titel: &str, wert: &str| {
        let x = x.max(ende);
        ende = x + (titel.chars().count() as f32 * 6.8).max(wert.chars().count() as f32 * 7.8) + 12.;
        x
    };
    let cols = [
        (
            23.,
            "Aktives Geschoss",
            format!("{}   ·   FFB {} m", house.name(ix), kote(house.z(ix))),
        ),
        (242., "Lichte Höhe", format!("{} m", num(floor.clear))),
        (
            392.,
            "Tragplatte",
            format!("{:.0} mm", 1000. * floor.plate.slab),
        ),
        (
            522.,
            "Bodenaufbau",
            format!("{:.0} mm", 1000. * floor.plate.finish),
        ),
    ];
    for (i, (x, label, t)) in cols.into_iter().enumerate() {
        let x = spalte(x, label, &t);
        b.text(x, 485., label, 11.8, SUB, false, -1);
        b.text(
            x,
            502.,
            t,
            12.8,
            if i == 0 { BLUE } else { INK },
            true,
            -1,
        );
    }
    if let Some((s, _, total)) = runs[ix]
        .first()
        .or_else(|| ix.checked_sub(1).and_then(|i| runs[i].first()))
    {
        let rise = total * 100. / s.rises as f64;
        let pitch = s.going() * 100.;
        let (titel, wert) = (format!("{} Steigungen", s.rises), format!("{rise:.1} / {pitch:.1} cm").replace('.', ","));
        let x = spalte(673., &titel, &wert);
        b.text(
            x,
            485.,
            titel,
            11.8,
            SUB,
            false,
            -1,
        );
        b.text(
            x,
            502.,
            wert,
            12.8,
            INK,
            true,
            -1,
        );
    } else {
        let wert = format!("{:.0} mm", 1000. * house.roof.slab);
        let x = spalte(673., "Dachplatte", &wert);
        b.text(x, 485., "Dachplatte", 11.8, SUB, false, -1);
        b.text(
            x,
            502.,
            wert,
            12.8,
            INK,
            true,
            -1,
        );
    }
    let x = 977f32.max(spalte(0., "", "") + 134.);
    b.text(x, 485., "Maße und Höhen in m", 11.6, SUB, false, 1);
    b.text(x, 502., "Flächen in m²", 11.6, SUB, false, 1);
    b.gruppe_fest(tafel, [22., 471.]);
    (b, hits)
}

// BIM-16: Schnitt durch Formtreppen.
#[cfg(test)]
#[path = "treppe/schnitttest.rs"]
mod treppe_schnitttest;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::schnitt::berechne;
    #[test]
    fn treppenschnitt_steigt_in_beiden_blickrichtungen_bis_zum_austritt() {
        let doc = crate::beispiel::haus();
        let mut house = House::new(&doc).unwrap();
        house.add(&doc, true).unwrap();
        house.stairs.push(Stair::sample());
        let stair = &house.stairs[0];
        let total = house.z(1) - house.z(0);
        let a = Pt::new(10.65, 9.);
        let c = Pt::new(10.65, 1.);
        let length = |v: &[(f64, f64)]| v.iter().map(|(x, y)| y - x).sum::<f64>();
        for (u, w, sign) in [(a, c, 1.), (c, a, -1.)] {
            let p = berechne(&doc, u, w);
            let run = steps(stair, total, &p);
            assert_eq!(run.len(), stair.rises - 1);
            for (j, t) in run.iter().enumerate() {
                assert!((t.b - t.a) * sign > 0.);
                assert!((t.top - total * (j + 1) as f64 / stair.rises as f64).abs() < 1e-8);
                if j > 0 {
                    assert!((t.a - run[j - 1].b).abs() < 1e-8);
                }
            }
            assert!((run.first().unwrap().a - u.dist(stair.start)).abs() < 1e-8);
            assert!((run.last().unwrap().b - u.dist(stair.end)).abs() < 1e-8);
            let eg = plate_spans(&house, 0, &p);
            assert_eq!(
                eg,
                crate::platte::strecken(&house.levels[0].plate.outline, u, w)
            );
            let og = plate_spans(&house, 1, &p);
            let full = crate::platte::strecken(&house.levels[1].plate.outline, u, w);
            let (lo, hi) = stair.hole();
            assert_eq!(og.len(), 2);
            assert!((length(&full) - length(&og) - (hi.y - lo.y)).abs() < 1e-8);
        }
    }

    #[test]
    fn quer_zum_lauf_wird_nur_der_getroffene_auftritt_gezeichnet() {
        let stair = Stair::sample();
        let (lo, hi) = stair.tread(2);
        let y = 0.5 * (lo.y + hi.y);
        let axis = berechne(
            &Doc::default(),
            Pt::new(lo.x - 1., y),
            Pt::new(hi.x + 1., y),
        );
        let run = steps(&stair, 3.33, &axis);
        assert_eq!(run.len(), 1);
        assert_eq!(run[0].j, 2);
        assert!(((run[0].a - run[0].b).abs() - stair.width).abs() < 1e-7);
    }
    #[test]
    fn gestapelte_griffe_folgen_dem_fertigfussboden() {
        let mut d = crate::beispiel::haus();
        let mut h = House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        let mut book = Book {
            house: Some(h),
            ..Book::default()
        };
        let mut eg = None;
        for ix in [0, 1] {
            book.house.as_mut().unwrap().switch(&mut d, ix);
            let p = berechne(&d, Pt::new(-1., 4.), Pt::new(13., 4.));
            let (_, links) = zeichne(&d, &book, &p, None);
            assert_eq!(links.len(), 4);
            for pair in links.chunks_exact(2) {
                let i = d.items.iter().find(|t| t.id == pair[0].id).unwrap();
                assert_eq!(i.kind, Kind::Window);
                assert_eq!((pair[0].cut, pair[1].cut), (Cut::Head, Cut::Sill));
                assert_eq!(pair[0].id, pair[1].id);
                assert!(
                    ((pair[1].point[1] - pair[0].point[1]) / pair[0].scale - i.height as f32).abs()
                        < 0.0001
                );
            }
            let sill = links[1];
            if let Some(ground) = eg {
                let ground: Treffer = ground;
                let level = book.house.as_ref().unwrap().z(ix) as f32;
                assert_eq!(sill.scale, ground.scale);
                assert!(((ground.point[1] - sill.point[1]) / sill.scale - level).abs() < 0.0001);
            }
            eg = Some(sill);
            let p = berechne(&d, Pt::new(-1., 3.), Pt::new(0.5, 3.));
            let (_, join) = zeichne(&d, &book, &p, None);
            assert_eq!(join.len(), 1);
            assert_eq!(join[0].cut, if ix == 0 { Cut::Base } else { Cut::Slab });
            assert!(join[0].point[1].is_finite());
        }
    }
    #[test]
    fn fensterverweise_folgen_der_blickrichtung() {
        let doc = crate::beispiel::haus();
        let a = Pt::new(-1., 4.);
        let z = Pt::new(13., 4.);
        for (u, v, ids) in [(a, z, [19, 24]), (z, a, [24, 19])] {
            let p = berechne(&doc, u, v);
            let (_, links) = zeichne(&doc, &Book::default(), &p, Some(19));
            assert_eq!(links.len(), 4);
            assert!(links[0].x < links[2].x);
            for (pair, id) in links.chunks_exact(2).zip(ids) {
                assert!(pair.iter().all(|q| q.id == id
                    && (16. ..984.).contains(&q.x)
                    && (16. ..504.).contains(&q.y)));
                assert_eq!((pair[0].cut, pair[1].cut), (Cut::Head, Cut::Sill));
            }
        }
    }

    #[test]
    fn tuer_und_innenwand_ohne_detailverweis() {
        let doc = crate::beispiel::haus();
        for (a, b) in [
            (Pt::new(9., 1.5), Pt::new(9., 2.8)),
            (Pt::new(2., 2.9), Pt::new(2., 3.8)),
        ] {
            let p = berechne(&doc, a, b);
            assert!(!p.parts.is_empty());
            assert!(zeichne(&doc, &Book::default(), &p, None).1.is_empty());
        }
    }
}
