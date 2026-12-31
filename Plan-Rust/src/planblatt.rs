//! Grundrissblätter. Das gemeinsame Zeichenmodell verwendet Papiermillimeter,
//! die Vorschau skaliert das fertige Blatt, der PDF-Druck nur mm in Punkte.
use crate::{
    ausgabe::Meta,
    detail::Book,
    kern::{Doc, Kind, Pt},
    raeume,
    text::anordnung::Spielraum,
    text::schild::{Abbildung, Ansicht, Hand, Name, Sichtbar},
};
use eframe::egui::{
    pos2, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, TextStyle, Vec2,
};
use std::{collections::HashMap, fmt::Write};

const INK: u32 = 0x172b3b;
const BLUE: u32 = 0x00788c;
const SUB: u32 = 0x536b79;
const RULE: u32 = 0xb9c9ce;
const ICE: u32 = 0xe7f4f4;
const PAPER: u32 = 0xffffff;
const PT_MM: f64 = 72.0 / 25.4;
pub(crate) const SIZES: [(f32, f32); 3] = [(420., 297.), (594., 420.), (841., 594.)];

fn perpendicular(v: Vec2) -> Vec2 {
    vec2(-v.y, v.x)
}
fn decimal(m: &Meta, n: f64, d: usize) -> String {
    let s = format!("{n:.d$}");
    if m.lang == 2 {
        s
    } else {
        s.replace('.', ",")
    }
}
#[cfg(test)]
fn floor(m: &Meta, ix: usize) -> String {
    if ix == 0 {
        m.t(
            "Erdgeschoss",
            "Piano terra",
            "Ground floor",
            "Rez-de-chaussée",
        )
        .into()
    } else {
        match m.lang {
            1 => format!("Piano {ix}"),
            2 => format!("Level {ix}"),
            3 => format!("Étage {ix}"),
            _ => format!("{ix}. Obergeschoss"),
        }
    }
}
fn orientation(p: Pos2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(c * p.x - s * p.y, s * p.x + c * p.y)
}
/// Textbreite in der Schrift Inter, mit der Bildschirm und PDF zeichnen.
pub(crate) fn width(t: &str, size: f32, bold: bool) -> f32 {
    static BREITEN: std::sync::OnceLock<[std::collections::HashMap<char, f32>; 2]> = std::sync::OnceLock::new();
    let breiten = BREITEN.get_or_init(|| {
        [crate::planbuch::schriftbreiten(false), crate::planbuch::schriftbreiten(true)]
    });
    let breite = &breiten[usize::from(bold)];
    t.chars().map(|c| breite.get(&c).copied().unwrap_or(0.6)).sum::<f32>() * size
}

/// Breiten der beiden Helvetica-Schnitte in 1/1000 em, nur für [`document`].
fn helvetica(t: &str, size: f32, bold: bool) -> f32 {
    let style = |r: usize, b: usize| if bold { b } else { r };
    let units: usize = t
        .chars()
        .map(|c| match c {
            ' ' | '.' | ',' | '/' | '\\' | 'I' | '·' => 278,
            ':' | ';' | '!' | 'f' | 't' => style(278, 333),
            'i' | 'j' | 'l' | 'ì'..='ï' => style(222, 278),
            'r' => style(333, 389),
            '(' | ')' | '-' | '²' => 333,
            'm' => style(833, 889),
            'M' => 833,
            'W' | 'œ' => 944,
            'w' => style(722, 778),
            'Œ' | '…' | '—' => 1000,
            '@' => style(1015, 975),
            'A' | 'À'..='Å' | 'B' | 'K' | 'X' => style(667, 722),
            'C' | 'Ç' | 'D' | 'H' | 'N' | 'Ñ' | 'R' | 'U' | 'Ù'..='Ü' => 722,
            'E' | 'È'..='Ë' | 'P' | 'S' | 'V' | 'Y' | 'Ÿ' => 667,
            'G' | 'O' | 'Q' | 'Ò'..='Ö' | 'Ø' => 778,
            'F' | 'T' | 'Z' => 611,
            'z' => 500,
            'J' | 's' | 'c' | 'ç' | 'k' | 'x' | 'v' | 'y' => style(500, 556),
            'L' | 'b' | 'd' | 'g' | 'h' | 'n' | 'o' | 'p' | 'q' | 'u' | 'ò'..='ö' | 'ù'..='ü' => {
                style(556, 611)
            }
            '±' | '+' | '×' | '=' => 584,
            '%' => 889,
            _ => 556,
        })
        .sum();
    units as f32 * size / 1000.
}

#[derive(Clone, Debug)]
pub(crate) enum Mark {
    // Strichstärke 0 bezeichnet eine geschlossene Füllfläche ohne Löcher.
    Path(Vec<Pos2>, u32, f32),
    Text(Pos2, String, f32, u32, bool, f32),
}
#[derive(Default, Clone)]
pub(crate) struct Drawing {
    pub(crate) marks: Vec<Mark>,
    /// PLN-07: Kennungen für die gemeinsame Textanordnung.
    pub(crate) namen: Vec<Name>,
    /// Alle Beschriftungen nach der Anordnung.
    pub(crate) schilder: Vec<Sichtbar>,
    /// Flächen, die erst später belegt werden, etwa von Verweiszeichen.
    pub(crate) sperren: Vec<Rect>,
    /// Maßlinien der Ausführungspläne. Texte halten sich davon fern.
    pub(crate) masslinien: Vec<[Pos2; 2]>,
    pub(crate) geordnet: bool,
}
impl Drawing {
    /// PLN-07: In dieser Fläche steht nach der Anordnung kein Text.
    pub(crate) fn freihalten(&mut self, r: Rect) {
        self.sperren.push(r);
    }
    /// Benennt alles ab Marke `von` als eine Beschriftung.
    pub(crate) fn benennen(&mut self, von: usize, schluessel: impl Into<String>, anker: Option<Pos2>) {
        self.namen.push(Name::neu(von, self.marks.len(), schluessel, anker));
    }
    /// Wohin die zuletzt benannte Beschriftung auf Ausführungsplänen ausweicht.
    pub(crate) fn spielraum(&mut self, s: Spielraum) {
        if let Some(n) = self.namen.last_mut() {
            n.spiel = s;
        }
    }
    /// Die zuletzt benannte Beschriftung gleitet entlang `u` in einer Strecke
    /// der Länge `lang`. `breit` ist die Breite des Texts.
    pub(crate) fn gleiten(&mut self, u: Vec2, lang: f32, breit: f32) {
        self.spielraum(Spielraum::Schiene(u.normalized(), ((lang - breit) * 0.5 - 0.8).max(0.)));
    }
    /// Texte ab Marke `von` bleiben stehen, andere weichen ihnen aus.
    pub(crate) fn feststellen(&mut self, von: usize) {
        self.namen.push(Name { fest: true, ..Name::neu(von, self.marks.len(), "", None) });
    }
    pub(crate) fn path(&mut self, pts: impl Into<Vec<Pos2>>, color: u32, w: f32) {
        self.marks.push(Mark::Path(pts.into(), color, w));
    }
    pub(crate) fn line(&mut self, a: Pos2, b: Pos2, w: f32, c: u32) {
        self.path([a, b], c, w)
    }
    pub(crate) fn fill(&mut self, r: Rect, c: u32) {
        self.path(
            [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ],
            c,
            0.,
        );
    }
    pub(crate) fn border(&mut self, r: Rect, c: u32, w: f32) {
        self.path(
            [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ],
            c,
            w,
        );
    }
    pub(crate) fn circle(&mut self, p: Pos2, r: f32, c: u32, w: f32) {
        let count = (r * 3.).ceil().clamp(20., 360.) as usize;
        self.path(
            (0..=count)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / count as f32;
                    p + Vec2::angled(a) * r
                })
                .collect::<Vec<_>>(),
            c,
            w,
        );
    }
    pub(crate) fn text(
        &mut self,
        x: f32,
        y: f32,
        t: impl Into<String>,
        size: f32,
        c: u32,
        bold: bool,
        align: i8,
    ) {
        let t = t.into();
        let offset = width(&t, size, bold) * (align as f32) * 0.5;
        self.marks
            .push(Mark::Text(pos2(x - offset, y), t, size, c, bold, 0.));
    }
    pub(crate) fn field(&mut self, x: f32, y: f32, t: &str, size: f32, max: f32, bold: bool) {
        let t = t.trim();
        let fs = size
            .min(max * size / width(t, size, bold).max(0.01))
            .max(2.45);
        let mut display = String::new();
        if width(t, fs, bold) > max {
            for ch in t.chars() {
                if width(&display, fs, bold) + fs * 1.9 > max {
                    break;
                }
                display.push(ch);
            }
            display.push('…');
        } else {
            display.push_str(t);
        }
        self.text(x, y, display, fs, INK, bold, -1);
    }
    pub(crate) fn bounds(&self) -> Rect {
        let mut r = Rect::NOTHING;
        for mark in &self.marks {
            match mark {
                Mark::Path(pts, _, w) => {
                    for &p in pts {
                        r = r.union(Rect::from_center_size(p, Vec2::splat(*w)));
                    }
                }
                Mark::Text(p, t, fs, _, bold, angle) => {
                    let a = width(t, *fs, *bold) * 0.5;
                    for x in [-a, a] {
                        for y in [-0.65 * fs, 0.65 * fs] {
                            r.extend_with(*p + orientation(pos2(x, y), *angle));
                        }
                    }
                }
            }
        }
        r
    }
    pub(crate) fn translate(&mut self, d: Vec2) {
        for mark in &mut self.marks {
            match mark {
                Mark::Path(points, ..) => {
                    for p in points {
                        *p += d;
                    }
                }
                Mark::Text(p, ..) => *p += d,
            }
        }
        for n in &mut self.namen {
            if let Some(a) = n.anker.as_mut() {
                *a += d;
            }
            if let Spielraum::Raum(r) = &mut n.spiel {
                *r = r.translate(d);
            }
        }
        for p in self.masslinien.iter_mut().flatten() {
            *p += d;
        }
        for s in &mut self.schilder {
            s.feld.mitte += d;
        }
        for r in &mut self.sperren {
            *r = r.translate(d);
        }
    }
}

pub(crate) struct Page {
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) d: Drawing,
}
struct View {
    origin: Pt,
    mm: f32,
}
impl View {
    fn neu(model: &Doc, scale: u32) -> Self {
        Self {
            origin: model.items.first().map_or(Pt::default(), |i| i.a),
            mm: 1000. / scale as f32,
        }
    }
    fn at(&self, p: Pt) -> Pos2 {
        let q = p - self.origin;
        pos2(q.x as f32 * self.mm, q.y as f32 * self.mm)
    }
}

pub(crate) fn dimension(d: &mut Drawing, m: &Meta, a: Pos2, b: Pos2, meters: f64, building: Option<Pos2>) {
    let len = a.distance(b);
    if len < 0.0001 {
        return;
    }
    let mut u = (b - a) / len;
    if u.x < 0. || (u.x.abs() < 1e-6 && u.y > 0.) {
        u = -u;
    }
    let normal = perpendicular(u);
    let tick = (u - normal) * 0.98;
    // Bei kleinen Maßstäben würden rechts und unten nach innen gesetzte
    // Maßzahlen sonst direkt auf dem Wandschnitt liegen.
    let mid = a + (b - a) * 0.5;
    let v = if building.is_some_and(|c| (c - mid).dot(normal) < 0.) {
        -normal
    } else {
        normal
    };
    d.line(a, b, 0.17, SUB);
    for q in [a, b] {
        d.line(q - v * 1.7, q + v * 1.7, 0.15, SUB);
        d.line(q - tick, q + tick, 0.3, INK);
    }
    let t = decimal(
        m,
        meters,
        if (meters * 100. - (meters * 100.).round()).abs() > 0.00001 {
            3
        } else {
            2
        },
    );
    let size = 2.65;
    let mut label = mid - v * 2.35;
    let mut faden = None;
    if width(&t, size, false) + 0.8 > len {
        label += u * ((len + width(&t, size, false)) * 0.5 + 1.5);
        faden = Some(d.marks.len());
        d.line(mid, label + v * 1.55, 0.14, SUB);
    }
    d.marks
        .push(Mark::Text(label, t, size, INK, false, u.angle()));
    let n = d.marks.len();
    d.namen.push(Name { faden, ..Name::neu(n - 1, n, "", Some(mid)) });
}

// Die Maßkette beruht auf den tatsächlichen Achsen der Wände. Zu kurze
// Papierintervalle werden mit der nächsten Teilstrecke zusammengefasst.
fn chain(d: &mut Drawing, doc: &Doc, v: &View, m: &Meta, vertical: bool) {
    let mut stations = Vec::new();
    for i in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        for p in [i.a, i.b] {
            stations.push(if vertical { p.y } else { p.x });
        }
    }
    stations.sort_by(f64::total_cmp);
    let (Some(&first), Some(&last)) = (stations.first(), stations.last()) else {
        return;
    };
    let step = 10.4 / v.mm as f64;
    if last - first < step {
        return;
    }
    let mut ticks = vec![first];
    for p in stations {
        if p - ticks[ticks.len() - 1] >= step && last - p >= step {
            ticks.push(p);
        }
    }
    ticks.push(last);
    let r = d.bounds();
    let at = |n: f64| {
        if vertical {
            pos2(r.left() - 5.5, (n - v.origin.y) as f32 * v.mm)
        } else {
            pos2((n - v.origin.x) as f32 * v.mm, r.bottom() + 8.)
        }
    };
    for &p in &ticks {
        let q = at(p);
        d.line(
            q,
            q + if vertical {
                vec2(4., 0.)
            } else {
                vec2(0., -6.)
            },
            0.12,
            RULE,
        );
    }
    for s in ticks.windows(2) {
        dimension(d, m, at(s[0]), at(s[1]), s[1] - s[0], None);
        nennen(d, if vertical { "kette:y" } else { "kette:x" });
    }
    if ticks.len() == 2 {
        return;
    }
    let existing = doc.items.iter().any(|i| {
        i.kind == Kind::Dim && {
            let (a, b, other) = if vertical {
                (i.a.y, i.b.y, i.a.x - i.b.x)
            } else {
                (i.a.x, i.b.x, i.a.y - i.b.y)
            };
            other.abs() < 1e-6 && (a.min(b) - first).abs() < 1e-6 && (a.max(b) - last).abs() < 1e-6
        }
    });
    if !existing {
        let offset = if vertical {
            vec2(-7., 0.)
        } else {
            vec2(0., 7.)
        };
        for p in [first, last] {
            d.line(at(p), at(p) + offset, 0.14, SUB);
        }
        dimension(
            d,
            m,
            at(first) + offset,
            at(last) + offset,
            last - first,
            None,
        );
        nennen(d, if vertical { "gesamt:y" } else { "gesamt:x" });
    }
}

/// Kennung für das zuletzt gezeichnete Maß.
fn nennen(d: &mut Drawing, schluessel: impl Into<String>) {
    if let Some(n) = d.namen.last_mut() {
        n.schluessel = schluessel.into();
    }
}

fn structures(d: &mut Drawing, doc: &Doc, book: &Book, v: &View, m: &Meta) -> Vec<Rect> {
    let mut avoid = Vec::new();
    let mut windows = HashMap::new();
    let mut wall = HashMap::new();
    let mut joins = HashMap::new();
    let formen = crate::baukoerper::wandform::schichtung::Planlage::neu(book, doc); // BIM-46
    for i in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
        let a = v.at(i.a);
        let b = v.at(i.b);
        let u = (b - a).normalized();
        let half = i.thick as f32 * v.mm * 0.5;
        let n = perpendicular(u) * half;
        if let Some(streifen) = formen.wand(i.id) {
            for q in streifen {
                d.path(q.map(|p| v.at(p)), INK, 0.);
            }
            wall.insert(i.id, half);
            windows.insert(i.id, i);
            continue;
        }
        d.path([a - n, b - n, b + n, a + n], INK, 0.);
        wall.insert(i.id, half);
        windows.insert(i.id, i);
        for q in [a, b] {
            let key = ((q.x * 1000.).round() as i32, (q.y * 1000.).round() as i32);
            if let Some((dir, r)) = joins.insert(key, (u, half)) {
                if dir.dot(u).abs() < 0.0001 {
                    let along = u * r;
                    d.path(
                        [q - n - along, q - n + along, q + n + along, q + n - along],
                        INK,
                        0.,
                    );
                }
            }
        }
    }
    let center = (!wall.is_empty()).then(|| d.bounds().center());
    for i in doc.items.iter().filter(|i| i.kind != Kind::Wall) {
        let am_bogen = formen.oeffnung(i);
        let i = am_bogen.as_ref().unwrap_or(i);
        let (a, b) = (v.at(i.a), v.at(i.b));
        let delta = b - a;
        let span = Rect::from_two_pos(a, b);
        match i.kind {
            Kind::Window | Kind::Door => {
                let half = wall
                    .get(&i.host)
                    .copied()
                    .unwrap_or(i.thick as f32 * v.mm * 0.5);
                let n = perpendicular(delta.normalized()) * half;
                let clear = n * 1.04;
                d.path([a - clear, b - clear, b + clear, a + clear], PAPER, 0.);
                for p in [a, b] {
                    d.line(p - n, p + n, 0.26, INK);
                }
                if i.kind == Kind::Window {
                    if let Some((w, f, q)) = windows.get(&i.host).and_then(|&w| {
                        let f = crate::schichten::rahmen_an(w, book, i)?;
                        Some((w, f, f.division?))
                    }) {
                        let reverse = w.a.dist(i.a) > w.a.dist(i.b);
                        let u = delta.normalized();
                        let normal = perpendicular(u);
                        let g = normal * (f.halb as f32 * v.mm);
                        let base = a
                            + normal * (if reverse { -1. } else { 1. }) * f.mitte as f32 * v.mm
                            + u * f.fuge as f32 * v.mm;
                        let at = |x: f64| base + u * x as f32 * v.mm;
                        let right = at(q.frame_width());
                        d.path([base - g, right - g, right + g, base + g], ICE, 0.);
                        for shift in [-g, g] {
                            d.line(base + shift, right + shift, 0.21, INK)
                        }
                        d.line(base, right, 0.15, BLUE);
                        let post = q.start(reverse);
                        for (x, y) in [
                            (0., q.rim),
                            (post - q.post * 0.5, post + q.post * 0.5),
                            (q.frame_width() - q.rim, q.frame_width()),
                        ] {
                            d.path([at(x) - g, at(y) - g, at(y) + g, at(x) + g], INK, 0.)
                        }
                    } else {
                        let g = n * 0.42;
                        d.path([a - g, b - g, b + g, a + g], ICE, 0.);
                        for shift in [-g, g] {
                            d.line(a + shift, b + shift, 0.21, INK);
                        }
                        d.line(a, b, 0.15, BLUE);
                        let count = (i.a.dist(i.b) / 1.30).ceil().clamp(1., 20.) as usize;
                        for k in 1..count {
                            let q = a + delta * (k as f32 / count as f32);
                            d.line(q - g, q + g, 0.32, INK);
                        }
                    }
                    avoid.push(span.expand(half));
                } else {
                    let leaf = perpendicular(delta) * i.swing() as f32;
                    d.line(a, a + leaf, 0.52, INK);
                    let pts = (0..=32)
                        .map(|j| {
                            let (s, c) = (std::f32::consts::FRAC_PI_2 * j as f32 / 32.).sin_cos();
                            a + delta * c + leaf * s
                        })
                        .collect::<Vec<_>>();
                    d.path(pts, SUB, 0.18);
                    avoid.push(span.union(span.translate(leaf)));
                }
            }
            Kind::Dim => {
                if delta.length() >= 0.0001 {
                    dimension(d, m, a, b, i.a.dist(i.b), center);
                    nennen(d, format!("mass:{}", i.id));
                }
                avoid.push(span.expand(3.));
            }
            Kind::Circle => {
                d.circle(a, delta.length(), INK, 0.25);
                avoid.push(Rect::from_center_size(a, Vec2::splat(2. * delta.length())));
            }
            Kind::Line => {
                d.line(a, b, 0.25, INK);
                avoid.push(span.expand(0.5));
            }
            Kind::Light | Kind::Air => {
                let light = i.kind == Kind::Light;
                let radius = (v.mm * if light { 0.12 } else { 0.15 }).max(1.05);
                let color = if light { 0x925c18 } else { BLUE };
                let r = Rect::from_center_size(a, Vec2::splat(radius * 2.));
                if light {
                    d.circle(a, radius, color, 0.23);
                } else {
                    d.border(r, color, 0.22);
                }
                let z = if light { r.shrink(radius * 0.3) } else { r };
                d.line(z.left_top(), z.right_bottom(), 0.18, color);
                d.line(z.right_top(), z.left_bottom(), 0.18, color);
                avoid.push(r);
            }
            Kind::Wall => {}
        }
    }
    avoid
}

fn stairs(d: &mut Drawing, book: &Book, ix: usize, v: &View, avoid: &mut Vec<Rect>) {
    let Some(h) = &book.house else { return };
    for s in h
        .stairs
        .iter()
        .filter(|s| s.lower == ix || s.lower + 1 == ix)
    {
        let upper = s.lower != ix;
        let (lo, hi) = if upper { s.hole() } else { s.bounds() };
        let r = Rect::from_two_pos(v.at(lo), v.at(hi));
        avoid.push(r);
        d.fill(r, if upper { ICE } else { 0xf6f2e9 });
        let n = s.perp() * (s.width / 2.);
        let start = if upper { s.covered } else { 0 };
        for j in start..s.rises {
            let q = s.at(j);
            d.line(
                v.at(q - n),
                v.at(q + n),
                0.17,
                if upper { SUB } else { 0x846e53 },
            );
        }
        d.border(r, if upper { BLUE } else { INK }, 0.32);
        let a = v.at(s.at(start));
        let b = v.at(s.end);
        let u = (b - a).normalized();
        let v = perpendicular(u);
        let len = (b - a).length();
        let tip = b - u * (len * 0.06);
        let r = (len * 0.12).min(2.4);
        d.line(a + u * (0.05 * len), tip, 0.42, BLUE);
        d.circle(a + u * (0.05 * len), r * 0.28, BLUE, 0.);
        d.path(
            [
                tip,
                tip - u * r + v * (0.45 * r),
                tip - u * r - v * (0.45 * r),
            ],
            BLUE,
            0.,
        );
    }
}

pub(crate) fn contains(poly: &[Pos2], p: Pos2) -> bool {
    let mut inside = false;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) > p.x {
            inside = !inside;
        }
    }
    inside
}

/// Freie Stelle für ein Schild ganz im Polygon, möglichst nah an der Mitte.
pub(crate) fn platz(poly: &[Pos2], mid: Pos2, size: Vec2, avoid: &[Rect]) -> Option<Pos2> {
    let mut r = Rect::NOTHING;
    for &p in poly {
        r.extend_with(p);
    }
    let inset = r.shrink2(size * 0.5 + Vec2::splat(0.55));
    if !inset.is_positive() {
        return None;
    }
    let fits = |c: Pos2| {
        let box_ = Rect::from_center_size(c, size).expand(0.50);
        [
            box_.left_top(),
            box_.left_bottom(),
            box_.right_top(),
            box_.right_bottom(),
            c,
        ]
        .into_iter()
        .all(|p| contains(poly, p))
            && !avoid.iter().any(|a| a.intersects(box_))
            && !poly.iter().any(|&p| box_.contains(p))
    };
    let mut candidates = vec![mid];
    for j in 0..=12 {
        for i in 0..=12 {
            candidates.push(
                inset.min
                    + vec2(
                        inset.width() * i as f32 / 12.,
                        inset.height() * j as f32 / 12.,
                    ),
            );
        }
    }
    candidates.sort_by(|p, q| p.distance_sq(mid).total_cmp(&q.distance_sq(mid)));
    candidates.into_iter().find(|&c| fits(c))
}

fn room_tags(
    d: &mut Drawing,
    m: &Meta,
    v: &View,
    rooms: &[raeume::Raum],
    stamps: &[crate::raumdaten::Stamp],
    avoid: &mut Vec<Rect>,
    versetzt: impl Fn(&str) -> bool,
) {
    for (stamp, room) in stamps.iter().zip(rooms) {
        let poly = room.punkte.iter().map(|&p| v.at(p)).collect::<Vec<_>>();
        let mid = v.at(room.mitte);
        let area = format!(
            "{} m²{}",
            decimal(m, room.flaeche, 2),
            if room.innen { "" } else { "*" }
        );
        let schluessel = format!("raum:{}", stamp.key);
        // PLN-07: Passt nichts in den Raum, steht die Nummer mit Hinweislinie
        // daneben. Die Fläche bleibt im Verzeichnis lesbar. Von Hand versetzte
        // Schilder zeigen immer alles.
        let hand = versetzt(&schluessel);
        for variant in 0..4 {
            if variant == 0 && stamp.info.name.is_empty() {
                continue;
            }
            let compact = variant >= 2;
            let number = if variant == 0 {
                stamp.info.label()
            } else {
                stamp.info.number.clone()
            };
            let nw = width(&number, 2.45, true);
            let size = if compact {
                vec2(nw + 1.5, 3.8)
            } else {
                vec2(width(&area, 2.95, true).max(nw) + 2.5, 8.2)
            };
            let c = if hand || variant == 3 { Some(mid) } else { platz(&poly, mid, size, avoid) };
            if let Some(c) = c.filter(|_| !compact || !number.trim().is_empty()) {
                if !hand && variant < 3 {
                    avoid.push(Rect::from_center_size(c, size));
                }
                let von = d.marks.len();
                d.text(
                    c.x,
                    c.y - if compact { 0. } else { 1.95 },
                    number.clone(),
                    2.45,
                    BLUE,
                    true,
                    0,
                );
                if !compact {
                    d.text(c.x, c.y + 1.65, area.clone(), 2.95, INK, true, 0);
                }
                d.benennen(von, schluessel.as_str(), Some(mid));
                if let Some(n) = d.namen.last_mut() {
                    n.eng = !hand && variant == 3;
                }
                break;
            }
        }
    }
}

fn scale_bar(d: &mut Drawing, m: &Meta, x: f32, y: f32) {
    let meters = match m.scale {
        20 => 1.,
        50 => 2.,
        100 => 5.,
        _ => 10.,
    };
    let span = meters * 1000. / m.scale as f32;
    let n = if m.scale == 50 { 4 } else { 5 };
    for i in 0..n {
        let step = span / n as f32;
        let bar = Rect::from_min_size(pos2(x + step * i as f32, y), vec2(step, 1.9));
        if i % 2 == 0 {
            d.fill(bar, INK);
        }
        d.border(bar, INK, 0.17);
    }
    d.text(x, y - 2.8, "0", 2.5, SUB, false, 0);
    d.text(
        x + span,
        y - 2.8,
        format!("{meters:.0} m"),
        2.5,
        SUB,
        false,
        0,
    );
}

fn title_block(
    page: &mut Page,
    book: &Book,
    m: &Meta,
    ix: usize,
    rooms: &[raeume::Raum],
    rail: f32,
) -> Result<(), String> {
    let Page { d, w, h } = page;
    let (x, right, bottom) = (rail + 6., *w - 16., *h - 10.);
    let avail = right - x;
    let heading = m.t("Grundriss", "Pianta", "Floor plan", "Plan");
    let storey = book.level_label(ix, m.lang, true);
    d.border(
        Rect::from_min_max(pos2(10., 10.), pos2(*w - 10., bottom)),
        INK,
        0.35,
    );
    d.line(pos2(rail, 10.), pos2(rail, bottom), 0.35, INK);
    d.line(pos2(10., 10.), pos2(rail, 10.), 0.72, BLUE);
    d.text(
        20.,
        22.,
        format!("{heading}   /   {storey}"),
        5.25,
        INK,
        true,
        -1,
    );
    let elevation = book.house.as_ref().map_or(0., |h| h.z(ix));
    let sign = if elevation.abs() < 0.0005 {
        "±"
    } else if elevation > 0. {
        "+"
    } else {
        ""
    };
    d.text(
        rail - 10.,
        22.,
        format!(
            "{}  {}{} m",
            m.t(
                "OK Fertigboden",
                "Quota pavimento finito",
                "Finished floor",
                "Sol fini"
            ),
            sign,
            decimal(m, elevation, 3)
        ),
        3.1,
        BLUE,
        true,
        1,
    );
    d.line(pos2(20., 30.), pos2(rail - 10., 30.), 0.18, RULE);
    d.line(
        pos2(20., bottom - 20.),
        pos2(rail - 10., bottom - 20.),
        0.18,
        RULE,
    );
    scale_bar(d, m, 23., bottom - 8.);
    d.text(
        rail - 10.,
        bottom - 10.,
        m.t(
            "Maße in m   ·   Druck bei 100 %",
            "Quote in m   ·   Stampa al 100 %",
            "Dimensions in m   ·   Print at 100%",
            "Cotes en m   ·   Impression à 100 %",
        ),
        2.9,
        SUB,
        false,
        1,
    );
    d.fill(
        Rect::from_min_max(pos2(rail, 10.), pos2(*w - 10., 32.)),
        INK,
    );
    d.text(x, 21., "KIONOV", 6.4, PAPER, true, -1);
    d.text(right, 21., "CAD NG", 3.1, 0x63d9de, true, 1);
    d.text(
        x,
        41.,
        m.t("PROJEKT", "PROGETTO", "PROJECT", "PROJET"),
        2.55,
        BLUE,
        true,
        -1,
    );
    d.field(x, 49., &m.project, 4.6, avail, true);
    d.line(pos2(x, 56.), pos2(right, 56.), 0.2, RULE);
    d.text(
        x,
        65.,
        m.t("Raum", "Vano", "Room", "Pièce"),
        3.,
        INK,
        true,
        -1,
    );
    d.text(
        right,
        65.,
        m.t(
            "Nettofläche",
            "Superficie netta",
            "Net area",
            "Surface nette",
        ),
        3.,
        INK,
        true,
        1,
    );
    let stop = bottom - 104.;
    let rows = (((stop - 73.) / 7.6).floor() as usize).max(1);
    let columns = rooms.len().max(1).div_ceil(rows);
    if avail / (columns as f32) < 28. {
        return Err(m
            .t(
                "Raumliste zu lang für dieses Blatt.",
                "Elenco vani troppo lungo per il foglio.",
                "Room schedule exceeds the sheet size.",
                "Tableau des pièces trop long pour la feuille.",
            )
            .to_owned());
    }
    let col = (avail + 4.) / columns as f32;
    let stamps = crate::raumdaten::stamps(book, ix, rooms);
    for (n, r) in rooms.iter().enumerate() {
        let a = x + (n / rows) as f32 * col;
        let y = 73. + (n % rows) as f32 * 7.6;
        d.line(pos2(a, y - 3.8), pos2(a + col - 4., y - 3.8), 0.13, RULE);
        let area = format!(
            "{} m²{}",
            decimal(m, r.flaeche, 2),
            if r.innen { "" } else { "*" }
        );
        let label = stamps[n].info.label();
        let space = col - 6. - width(&area, 2.85, false);
        if width(&label, 2.85, true) <= space {
            d.text(a, y, label, 2.85, BLUE, true, -1);
        } else {
            d.field(a, y, &label, 2.85, space, true);
        }
        d.text(a + col - 4., y, area, 2.85, INK, false, 1);
    }
    let foot = (73. + rooms.len().min(rows) as f32 * 7.6).min(stop);
    if rooms.is_empty() {
        d.text(
            x,
            foot,
            m.t(
                "Keine geschlossenen Räume",
                "Nessun vano chiuso",
                "No enclosed rooms",
                "Aucune pièce fermée",
            ),
            2.8,
            SUB,
            false,
            -1,
        );
    } else if rooms.iter().all(|r| r.innen) {
        let total: f64 = rooms.iter().map(|r| r.flaeche).sum();
        d.fill(
            Rect::from_min_max(pos2(x - 1., foot - 3.6), pos2(right + 1., foot + 5.)),
            ICE,
        );
        d.text(
            x,
            foot + 0.6,
            m.t("Summe", "Totale", "Total", "Total"),
            3.,
            INK,
            true,
            -1,
        );
        d.text(
            right,
            foot + 0.6,
            format!("{} m²", decimal(m, total, 2)),
            3.,
            INK,
            true,
            1,
        );
    } else {
        d.text(
            x,
            foot,
            m.t(
                "* Bis Wandachse",
                "* Fino all'asse del muro",
                "* To wall centre line",
                "* Jusqu'à l'axe du mur",
            ),
            2.7,
            SUB,
            false,
            -1,
        );
    }
    if let Some(house) = &book.house {
        let mut y = foot + 12.;
        let offen = house.cut_area(ix);
        // BIM-27: Eine Zeile je Treppe, solange über dem Schriftfeld Platz ist.
        let grenze = bottom - 75. - if offen > 0. { 10. } else { 3. };
        for (n, s) in house.laeufe(ix).enumerate() {
            if n > 0 && y > grenze {
                break;
            }
            d.text(
                x,
                y,
                m.t("Treppe", "Scala", "Stair", "Escalier"),
                2.75,
                BLUE,
                true,
                -1,
            );
            d.text(
                right,
                y,
                format!(
                    "{} × {} / {} cm",
                    s.rises,
                    decimal(m, s.rise(house) * 100., 1),
                    decimal(m, s.going() * 100., 1)
                ),
                2.75,
                INK,
                false,
                1,
            );
            y += 7.;
        }
        if offen > 0. {
            d.text(
                x,
                y,
                m.t("Deckenöffnung", "Foro solaio", "Floor opening", "Trémie"),
                2.75,
                BLUE,
                true,
                -1,
            );
            d.text(
                right,
                y,
                format!("–{} m²", decimal(m, offen, 2)),
                2.75,
                INK,
                false,
                1,
            );
        }
    }
    let title = bottom - 75.;
    d.line(pos2(rail, title), pos2(*w - 10., title), 0.38, INK);
    d.text(x, title + 7., heading, 3., BLUE, true, -1);
    d.field(x, title + 15., &storey, 4.8, avail, true);
    let scale = format!("1 : {}", m.scale);
    for (i, (left, value, label, other)) in [
        (
            m.t("Plannummer", "Tavola", "Sheet code", "N° de plan"),
            m.code.as_str(),
            m.t("Index", "Rev.", "Rev.", "Indice"),
            m.revision.clone(),
        ),
        (
            m.t("Maßstab", "Scala", "Scale", "Échelle"),
            scale.as_str(),
            m.t("Format", "Formato", "Size", "Format"),
            format!("A{}", 3 - m.format),
        ),
        (
            m.t("Gezeichnet", "Disegno", "Drawn by", "Dessiné par"),
            m.author.as_str(),
            m.t("Datum", "Data", "Date", "Date"),
            m.date.clone(),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = title + 21. + 14. * i as f32;
        let second = x + avail * 0.62;
        d.line(pos2(x, y), pos2(right, y), 0.17, RULE);
        d.text(x, y + 3.8, left, 2.45, SUB, false, -1);
        d.text(second, y + 3.8, label, 2.45, SUB, false, -1);
        d.field(x, y + 9.4, value, 3.2, second - x - 2., true);
        d.field(second, y + 9.4, &other, 3.1, right - second, true);
    }
    d.fill(
        Rect::from_min_max(pos2(rail, bottom - 12.), pos2(*w - 10., bottom)),
        BLUE,
    );
    d.text(
        x,
        bottom - 6.,
        m.t("ENTWURF", "BOZZA", "DRAFT", "ÉTUDE"),
        2.9,
        PAPER,
        true,
        -1,
    );
    d.text(
        right,
        bottom - 6.,
        format!(
            "{:02} / {:02}",
            ix + 1,
            book.house.as_ref().map_or(1, |h| h.levels.len())
        ),
        3.,
        PAPER,
        true,
        1,
    );
    Ok(())
}

/// BIM-15: geschnittene Fassade 1 m über OK FFB.
fn fassaden(d: &mut Drawing, doc: &Doc, book: &Book, ix: usize, v: &View) {
    for t in crate::fassade::ansicht::grundriss(doc, book, ix) {
        let [a, b, c, e] = t.ecken.map(|p| v.at(p));
        let [r, g, bl] = t.farbe.map(u32::from);
        d.path([a, b, c, e], r << 16 | g << 8 | bl, 0.);
        d.path([a, b, c, e, a], INK, if t.profil { 0.09 } else { 0.12 });
    }
}

fn handlagen<'a>(book: &'a Book, ebene: usize, v: &View) -> Hand<'a> {
    let abbildung = Abbildung { null: v.at(Pt::default()), je_m: Vec2::splat(v.mm) };
    Hand { ansicht: Ansicht::Grundriss { ebene }, texte: &book.texte, abbildung }
}

/// Grundrissausschnitt ohne eigenen Blattrand, für frei platzierte Ansichten.
/// PLN-05: Lage eines Modellpunkts im Grundriss eines Geschosses.
pub(crate) fn lage(model: &Doc, scale: u32) -> impl Fn(Pt) -> Pos2 {
    let v = View::neu(model, scale);
    move |p| v.at(p)
}
pub(crate) fn grundriss(doc: &Doc, book: &Book, m: &Meta, ix: usize) -> Result<Drawing, String> {
    let mut d = grundriss_offen(doc, book, m, ix)?;
    grundriss_ordnen(&mut d, doc, book, m, ix);
    Ok(d)
}
/// PLN-07: Ordnet die Texte eines Grundrisses mit den Handlagen des Geschosses.
pub(crate) fn grundriss_ordnen(d: &mut Drawing, doc: &Doc, book: &Book, m: &Meta, ix: usize) {
    let model = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
    let v = View {
        origin: model.items.first().map_or(Pt::default(), |i| i.a),
        mm: 1000. / m.scale as f32,
    };
    crate::text::papierbild::ordnen(d, Some(&handlagen(book, ix, &v)), None);
}
/// PLN-19: Bauteile eines Geschosses ohne Maßketten, Raumstempel und freie
/// Texte, als Unterlage für die Pläne der Haustechnik. Lage wie [`lage`].
pub(crate) fn unterlage(doc: &Doc, book: &Book, m: &Meta, ix: usize) -> Result<Drawing, String> {
    let model = match &book.house {
        Some(h) if ix < h.levels.len() => h.doc(doc, ix),
        None if ix == 0 => doc,
        _ => return Err("Das Geschoss fehlt.".into()),
    };
    // Gezeichnete Maße, Leuchten und Auslässe stehen im jeweiligen Fachplan.
    let mut bau = model.clone();
    bau.items.retain(|i| !matches!(i.kind, Kind::Dim | Kind::Light | Kind::Air));
    let mut d = Drawing::default();
    bauteile(&mut d, doc, book, &bau, m, ix, &View::neu(model, m.scale));
    Ok(d)
}
/// Zeichnet alle Bauteile eines Geschosses und liefert die belegten Flächen.
fn bauteile(d: &mut Drawing, doc: &Doc, book: &Book, model: &Doc, m: &Meta, ix: usize, v: &View) -> Vec<Rect> {
    let hallen = crate::halle::drucken(d, (doc, book), ix, v.mm, |p| v.at(p)); // BIM-42
    let mut blocked = structures(d, model, book, v, m);
    blocked.extend(hallen);
    for (id, wall) in crate::schichten::modell(model, book) {
        use crate::schichten::Lage;
        // BIM-46: Bogen, Enddicke und schräge Laibung.
        let form = crate::baukoerper::wandform::schichtung::plan(book, model, id, &wall.teile);
        for t in form.as_ref().unwrap_or(&wall.teile).iter().filter(|t| t.im_plan) {
            let c = match t.lage {
                Lage::Aussen => 0xced2d2,
                Lage::Daemmung => 0xefd9a5,
                Lage::Kern => 0x425968,
                Lage::Innen => 0xcfd7db,
                Lage::Glas => 0xcfe7f0, // BIM-39
                Lage::Profil => 0x425968,
                _ => continue,
            };
            let [a, b, c1, d1] = t.polygon.map(|p| v.at(p));
            d.path([a, b, c1, d1], c, 0.);
            d.path([a, b, c1, d1, a], INK, 0.12);
        }
    }
    fassaden(d, doc, book, ix, v); // BIM-15
    crate::erschliessung::drucken(d, model, book, ix, v.mm, &mut blocked, |p| v.at(p)); // BIM-16
    crate::vorbau::drucken(d, doc, book, ix, v.mm, |p| v.at(p)); // BIM-38
    crate::balkon::drucken(d, doc, book, ix, v.mm, &mut blocked, |p| v.at(p)); // BIM-32
    crate::aussenleitungen::drucken(d, doc, book, ix, |p| v.at(p)); // LAND-10
    crate::keller::drucken(d, doc, book, ix, v.mm, &mut blocked, |p| v.at(p)); // BIM-37
    crate::schornstein::drucken(d, doc, book, ix, v.mm, &mut blocked, |p| v.at(p)); // BIM-37
    stairs(d, book, ix, v, &mut blocked);
    blocked
}
/// Grundriss vor der Anordnung der Texte. Wer noch Zeichen ergänzt, hält erst
/// deren Platz mit [`Drawing::freihalten`] frei und ordnet danach.
pub(crate) fn grundriss_offen(doc: &Doc, book: &Book, m: &Meta, ix: usize) -> Result<Drawing, String> {
    let model = match &book.house {
        Some(h) if ix < h.levels.len() => h.doc(doc, ix),
        None if ix == 0 => doc,
        _ => return Err("Das Geschoss fehlt.".into()),
    };
    let v = View::neu(model, m.scale);
    let mut d = Drawing::default();
    let einheiten = crate::einheiten::Blattplan::neu(doc, book, m, ix); // BIM-34
    if let Some(e) = &einheiten {
        e.flaechen(&mut d, |p| v.at(p));
    }
    let mut blocked = bauteile(&mut d, doc, book, model, m, ix, &v);
    if d.marks.is_empty() {
        return Err("Der Grundriss ist leer.".into());
    }
    chain(&mut d, model, &v, m, false);
    chain(&mut d, model, &v, m, true);
    crate::achsen::ansicht::drucken(&mut d, book, m, |p| v.at(p)); // BIM-33
    let rooms = raeume::im_projekt(model, book, ix);
    let stamps = crate::raumdaten::stamps(book, ix, &rooms);
    let hand = handlagen(book, ix, &v);
    room_tags(&mut d, m, &v, &rooms, &stamps, &mut blocked, |s| book.texte.versetzt(hand.ansicht, s));
    if let Some(e) = &einheiten {
        let fehlt = e.namen(&mut d, |p| v.at(p), &mut blocked);
        let r = d.bounds();
        let von = d.marks.len();
        for (i, t) in e.hinweis(&fehlt, r.width()).iter().enumerate() {
            let y = r.bottom() + 4. + 3.6 * i as f32;
            d.field(r.left(), y, t, crate::einheiten::HINWEIS, r.width(), false);
        }
        d.feststellen(von);
    }
    // CAD-14: Texte und Beschriftungen in Papier-mm.
    let von = d.marks.len();
    crate::text::zeichnen::ausgabe(&mut d, doc, book, ix, |p| v.at(p));
    d.feststellen(von);
    Ok(d)
}

fn compose(doc: &Doc, book: &Book, m: &Meta, ix: usize) -> Result<Page, String> {
    let &(w, h) = SIZES.get(m.format).ok_or("Format A3, A2 oder A1 wählen.")?;
    if !matches!(m.scale, 20 | 50 | 100 | 200) {
        return Err("Maßstab 1:20, 1:50, 1:100 oder 1:200 wählen.".into());
    }
    let model = if let Some(house) = &book.house {
        if ix >= house.levels.len() {
            return Err("Geschoss fehlt.".into());
        }
        house.doc(doc, ix)
    } else {
        doc
    };
    let rail = w - 10. - [78., 88., 98.][m.format];
    let window = Rect::from_min_max(pos2(20., 36.), pos2(rail - 10., h - 35.));
    let v = View {
        origin: model.items.first().map_or(Pt::default(), |i| i.a),
        mm: 1000. / m.scale as f32,
    };
    let mut d = Drawing::default();
    if let Some(house) = &book.house {
        let outline = &house.levels[ix].plate.outline;
        if let Some(&first) = outline.first() {
            let mut poly = outline.iter().map(|&q| v.at(q)).collect::<Vec<_>>();
            poly.push(v.at(first));
            d.path(poly, SUB, 0.2);
        }
    }
    let einheiten = crate::einheiten::Blattplan::neu(doc, book, m, ix); // BIM-34
    if let Some(e) = &einheiten {
        e.flaechen(&mut d, |p| v.at(p));
    }
    let hallen = crate::halle::drucken(&mut d, (doc, book), ix, v.mm, |p| v.at(p)); // BIM-42
    let mut blocked = structures(&mut d, model, book, &v, m);
    blocked.extend(hallen);
    fassaden(&mut d, doc, book, ix, &v); // BIM-15
    crate::erschliessung::drucken(&mut d, model, book, ix, v.mm, &mut blocked, |p| v.at(p)); // BIM-16
    crate::vorbau::drucken(&mut d, doc, book, ix, v.mm, |p| v.at(p)); // BIM-38
    crate::balkon::drucken(&mut d, doc, book, ix, v.mm, &mut blocked, |p| v.at(p)); // BIM-32
    crate::aussenleitungen::drucken(&mut d, doc, book, ix, |p| v.at(p)); // LAND-10
    crate::keller::drucken(&mut d, doc, book, ix, v.mm, &mut blocked, |p| v.at(p)); // BIM-37
    crate::schornstein::drucken(&mut d, doc, book, ix, v.mm, &mut blocked, |p| v.at(p)); // BIM-37
    stairs(&mut d, book, ix, &v, &mut blocked);
    if d.marks.is_empty() {
        return Err(m
            .t(
                "Der Grundriss ist leer.",
                "La pianta è vuota.",
                "The floor plan is empty.",
                "Le plan est vide.",
            )
            .into());
    }
    chain(&mut d, model, &v, m, false);
    chain(&mut d, model, &v, m, true);
    crate::achsen::ansicht::drucken(&mut d, book, m, |p| v.at(p)); // BIM-33
    let extent = d.bounds();
    if !extent.is_finite() || extent.width() > window.width() || extent.height() > window.height() {
        return Err(format!(
            "{} · A{} · 1:{} · {}",
            book.level_label(ix, m.lang, true),
            3 - m.format,
            m.scale,
            m.t(
                "Größeres Blatt oder kleineren Maßstab wählen.",
                "Scegli un foglio più grande o una scala più piccola.",
                "Choose a larger sheet or a smaller scale.",
                "Choisissez une feuille plus grande ou une échelle plus petite."
            )
        ));
    }
    let rooms = raeume::im_projekt(model, book, ix);
    let stamps = crate::raumdaten::stamps(book, ix, &rooms);
    let hand = handlagen(book, ix, &v);
    room_tags(&mut d, m, &v, &rooms, &stamps, &mut blocked, |s| book.texte.versetzt(hand.ansicht, s));
    let fehlt = einheiten.as_ref().map(|e| e.namen(&mut d, |p| v.at(p), &mut blocked));
    // PLN-07: Versetzte Texte bleiben neben Schriftfeld und Verzeichnis.
    let grenze = Rect::from_center_size(extent.center(), window.size());
    crate::text::papierbild::ordnen(&mut d, Some(&hand), Some(grenze));
    d.translate(window.center() - extent.center());
    if let (Some(e), Some(fehlt)) = (&einheiten, fehlt) {
        // Zwischen Zeichnung und Maßstabsleiste ist Platz für zwei Zeilen.
        // Mehr Text kürzt `field`, die Anzahl steht am Anfang der Zeile.
        let zeilen = e.hinweis(&fehlt, rail - 30.);
        let rest = zeilen[1..].join(" ");
        for (t, y) in [(zeilen[0].as_str(), h - 28.), (rest.as_str(), h - 24.4)] {
            d.field(20., y, t, crate::einheiten::HINWEIS, rail - 30., false);
        }
    }
    let mut page = Page { w, h, d };
    title_block(&mut page, book, m, ix, &rooms, rail)?;
    Ok(page)
}

pub fn fits(doc: &Doc, book: &Book, meta: &Meta) -> Result<(), String> {
    compose(doc, book, meta, book.index()).map(|_| ())
}

fn color(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
pub fn paint(p: &Painter, rect: Rect, doc: &Doc, book: &Book, meta: &Meta) -> Result<(), String> {
    let page = compose(doc, book, meta, book.index())?;
    paint_page(p, rect, page)
}
pub(crate) fn paint_page(p: &Painter, rect: Rect, page: Page) -> Result<(), String> {
    let k = (rect.width() / page.w).min(rect.height() / page.h);
    if k <= 0. || !k.is_finite() {
        return Ok(());
    }
    let paper = Rect::from_center_size(rect.center(), vec2(page.w, page.h) * k);
    let p = p.with_clip_rect(p.clip_rect().intersect(paper));
    p.rect_filled(paper, 0, Color32::WHITE);
    let at = |q: Pos2| paper.min + q.to_vec2() * k;
    for mark in page.d.marks {
        match mark {
            Mark::Path(pts, c, w) => {
                let points = pts.into_iter().map(at).collect::<Vec<_>>();
                if w == 0. {
                    crate::papier::fill_poly(&p, &points, color(c));
                } else {
                    p.add(Shape::line(
                        points,
                        Stroke::new((w * k).max(0.52), color(c)),
                    ));
                }
            }
            Mark::Text(q, t, fs, c, bold, angle) => {
                let mut font = if bold {
                    p.ctx()
                        .style()
                        .text_styles
                        .get(&TextStyle::Button)
                        .cloned()
                        .unwrap_or_else(|| FontId::proportional(fs * k))
                } else {
                    FontId::proportional(fs * k)
                };
                font.size = fs * k;
                let g = p.layout_no_wrap(t, font, color(c));
                let pos = at(q) - orientation(pos2(g.size().x / 2., g.size().y / 2.), angle);
                p.add(eframe::egui::epaint::TextShape::new(pos, g, color(c)).with_angle(angle));
            }
        }
    }
    Ok(())
}

// Drucktext in WinAnsi. Oktale Escape-Sequenzen halten sämtliche PDF-Streams
// ASCII-kompatibel und schützen Klammern und Backslashes in den Projektdaten.
pub(crate) fn literal(t: &str) -> Result<String, String> {
    let mut s = String::new();
    for c in t.chars() {
        let n = match c {
            '\n' | '\r' | '\t' => b' ',
            ' '..='~' | ' '..='ÿ' => c as u8,
            '€' => 128,
            '‚' => 130,
            'ƒ' => 131,
            '„' => 132,
            '…' => 133,
            '†' => 134,
            '‡' => 135,
            'ˆ' => 136,
            '‰' => 137,
            'Š' => 138,
            '‹' => 139,
            'Œ' => 140,
            'Ž' => 142,
            '‘' => 145,
            '’' => 146,
            '“' => 147,
            '”' => 148,
            '•' => 149,
            '–' | '−' => 150,
            '—' => 151,
            '˜' => 152,
            '™' => 153,
            'š' => 154,
            '›' => 155,
            'œ' => 156,
            'ž' => 158,
            'Ÿ' => 159,
            _ => {
                return Err(format!(
                    "Das Zeichen „{c}“ lässt sich in der PDF-Schrift nicht abbilden."
                ))
            }
        };
        if (32..=126).contains(&n) && !matches!(n, b'(' | b')' | b'\\') {
            s.push(n as char);
        } else {
            write!(s, "\\{n:03o}").unwrap();
        }
    }
    Ok(s)
}

fn stream(page: &Page) -> Result<String, String> {
    let mut s = format!("q\n{PT_MM:.9} 0 0 {PT_MM:.9} 0 0 cm\n1 J 1 j\n");
    for mark in &page.d.marks {
        let (c, mode) = match mark {
            Mark::Path(_, c, w) => (*c, if *w == 0. { "rg" } else { "RG" }),
            Mark::Text(_, _, _, c, ..) => (*c, "rg"),
        };
        let channel = |i: u32| ((c >> i) & 255) as f32 / 255.;
        writeln!(
            s,
            "{:.4} {:.4} {:.4} {mode}",
            channel(16),
            channel(8),
            channel(0)
        )
        .unwrap();
        match mark {
            Mark::Path(pts, _, w) => {
                if *w > 0. {
                    writeln!(s, "{w:.4} w").unwrap();
                }
                for (n, p) in pts.iter().enumerate() {
                    writeln!(
                        s,
                        "{:.4} {:.4} {}",
                        p.x,
                        page.h - p.y,
                        if n == 0 { "m" } else { "l" }
                    )
                    .unwrap();
                }
                s.push_str(if *w == 0. { "h f\n" } else { "S\n" });
            }
            Mark::Text(q, t, size, _, bold, angle) => {
                let (sin, cos) = (-*angle).sin_cos();
                let half = width(t, *size, *bold) * 0.5;
                let x = q.x - half * cos + 0.34 * size * sin;
                let y = page.h - q.y - half * sin - 0.34 * size * cos;
                let font = if *bold { "F2" } else { "F1" };
                let text = literal(t)?;
                // Das Blatt ist mit den Breiten von Inter gesetzt. Helvetica
                // läuft schmaler und wird auf dieselbe Breite gestreckt.
                let streckung = 200. * half / helvetica(t, *size, *bold).max(0.01);
                writeln!(s,"BT /{font} {size:.4} Tf {streckung:.2} Tz {cos:.6} {sin:.6} {:.6} {cos:.6} {x:.4} {y:.4} Tm ({text}) Tj ET",-sin).unwrap();
            }
        }
    }
    s.push_str("Q\n");
    Ok(s)
}

pub(crate) fn document(pages: Vec<Page>) -> Result<Vec<u8>, String> {
    let n = pages.len();
    if n == 0 {
        return Err("Keine druckbaren Geschosse.".into());
    }
    let kids = (0..n)
        .map(|i| format!("{} 0 R", 5 + 2 * i))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Count {n} /Kids [{kids}] >>"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .to_owned(),
    ];
    for page in pages {
        let stream_id = objects.len() + 2;
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.6} {:.6}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {stream_id} 0 R >>",page.w as f64*PT_MM,page.h as f64*PT_MM));
        let data = stream(&page)?;
        objects.push(format!(
            "<< /Length {} >>\nstream\n{data}endstream",
            data.len()
        ));
    }
    let mut out = String::from("%PDF-1.4\n");
    let count = objects.len() + 1;
    let mut xref = format!("xref\n0 {count}\n0000000000 65535 f \n");
    for (i, obj) in objects.into_iter().enumerate() {
        writeln!(xref, "{:010} 00000 n ", out.len()).unwrap();
        writeln!(out, "{} 0 obj\n{obj}\nendobj", i + 1).unwrap();
    }
    let start = out.len();
    write!(
        out,
        "{xref}trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .unwrap();
    Ok(out.into_bytes())
}

pub fn pdf(doc: &Doc, book: &Book, meta: &Meta) -> Result<Vec<u8>, String> {
    document(vec![compose(doc, book, meta, book.index())?])
}

pub fn pdf_all(doc: &Doc, book: &Book, meta: &Meta) -> Result<Vec<u8>, String> {
    let count = book.house.as_ref().map_or(1, |h| h.levels.len());
    document(
        (0..count)
            .map(|ix| compose(doc, book, meta, ix))
            .collect::<Result<Vec<_>, _>>()?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{beispiel, gebaeude::House, kern::Item, treppe::Stair};

    fn two_levels() -> (Doc, Book) {
        let doc = beispiel::haus();
        let mut h = House::new(&doc).unwrap();
        h.add(&doc, true).unwrap();
        h.stairs.push(Stair::sample());
        (
            doc,
            Book {
                house: Some(h),
                ..Book::default()
            },
        )
    }

    #[test]
    fn papiermillimeter_und_massstaebe() {
        let doc = Doc {
            items: vec![Item {
                id: 1,
                kind: Kind::Line,
                a: Pt::new(240., -320.),
                b: Pt::new(244., -320.),
                ..Item::default()
            }],
        };
        let book = Book::default();
        for (format, (w, h)) in SIZES.into_iter().enumerate() {
            for scale in [20, 50, 100, 200] {
                let m = Meta {
                    format,
                    scale,
                    ..Meta::default()
                };
                let page = compose(&doc, &book, &m, 0).unwrap();
                let Mark::Path(line, _, _) = &page.d.marks[0] else {
                    panic!("Modelllinie fehlt")
                };
                assert!((line[0].distance(line[1]) - 4000. / scale as f32).abs() < 0.0001);
                let file = String::from_utf8(pdf(&doc, &book, &m).unwrap()).unwrap();
                assert!(file.contains(&format!(
                    "/MediaBox [0 0 {:.6} {:.6}]",
                    w as f64 * PT_MM,
                    h as f64 * PT_MM
                )));
                assert!(file.contains("2.834645669 0 0 2.834645669 0 0 cm"));
            }
        }
    }

    #[test]
    fn ueberlauf_verhindert_druck_ohne_verkleinerung() {
        let (doc, mut book) = two_levels();
        let mut m = Meta {
            scale: 20,
            format: 0,
            ..Meta::default()
        };
        assert!(fits(&doc, &book, &m).is_err());
        assert!(pdf(&doc, &book, &m).is_err());
        m.format = 2;
        fits(&doc, &book, &m).unwrap();
        m.scale = 40;
        assert!(pdf(&doc, &book, &m).is_err());
        m.scale = 50;
        m.format = 0;
        book.house.as_mut().unwrap().levels[1]
            .plan
            .items
            .push(Item {
                id: 999,
                kind: Kind::Line,
                b: Pt::new(160., 0.),
                ..Item::default()
            });
        fits(&doc, &book, &m).unwrap();
        assert!(pdf_all(&doc, &book, &m)
            .unwrap_err()
            .contains("Obergeschoss"));
    }

    #[test]
    fn geschosswechsel_und_treppenloch() {
        let (mut doc, mut book) = two_levels();
        let m = Meta::default();
        let eg = String::from_utf8(pdf(&doc, &book, &m).unwrap()).unwrap();
        assert!(eg.contains("(Treppe)"));
        assert!(!eg.contains(&literal("Deckenöffnung").unwrap()));
        let area: f64 = raeume::erkennen(&doc).iter().map(|r| r.flaeche).sum();
        book.house.as_mut().unwrap().switch(&mut doc, 1);
        let og = String::from_utf8(pdf(&doc, &book, &m).unwrap()).unwrap();
        assert!(og.contains(&literal("Deckenöffnung").unwrap()));
        assert!(!og.contains("(Treppe)"));
        let net = format!("{} m²", decimal(&m, area - Stair::sample().area(), 2));
        assert!(og.contains(&literal(&net).unwrap()));
        let both = String::from_utf8(pdf_all(&doc, &book, &m).unwrap()).unwrap();
        assert_eq!(both.matches("/Type /Page ").count(), 2);
        assert!(both.find("Erdgeschoss").unwrap() < both.find("Obergeschoss").unwrap());
    }

    #[test]
    fn winansi_und_pdf_verweise() {
        assert_eq!(
            literal("ÄßèŒœ€(\\)").unwrap(),
            r"\304\337\350\214\234\200\050\134\051"
        );
        assert!(literal("🏠").is_err());
        let (doc, book) = two_levels();
        for lang in 0..4 {
            let m = Meta {
                lang,
                project: "Hof (A) / L'été".into(),
                ..Meta::default()
            };
            let file = String::from_utf8(pdf_all(&doc, &book, &m).unwrap()).unwrap();
            assert!(file.starts_with("%PDF-1.4\n"));
            assert!(file.is_ascii());
            assert!(file.contains(&literal(&m.project).unwrap()));
            assert!(file.contains(&literal(&floor(&m, 0)).unwrap()));
            let start: usize = file
                .rsplit_once("startxref\n")
                .unwrap()
                .1
                .lines()
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let index = &file[start..];
            assert!(index.starts_with("xref\n0 9\n"));
            for (i, line) in index.lines().skip(3).take(8).enumerate() {
                let offset = line[..10].parse::<usize>().unwrap();
                assert!(file[offset..].starts_with(&format!("{} 0 obj\n", i + 1)));
            }
            for data in file.split("<< /Length ").skip(1) {
                let (size, rest) = data.split_once(" >>\nstream\n").unwrap();
                assert_eq!(
                    size.parse::<usize>().unwrap(),
                    rest.find("endstream").unwrap()
                );
            }
        }
    }
}
