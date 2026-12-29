//! Derselbe Vektorinhalt für Zeichenfläche und SVG-Ausgabe.
use crate::{app::sem, detail::*, text::bildschirm};
use eframe::egui::*;
use std::fmt::Write;
type P = [f32; 2];
const NONE: u32 = 0xffffffff;
pub(crate) enum Mark {
    Line(P, P, f32, u32),
    Poly(Vec<P>, u32, u32, f32),
    Circle(P, f32, u32, u32, f32),
    Text(P, String, f32, u32, bool, i8),
}
#[derive(Default)]
pub struct Bild {
    pub(crate) marks: Vec<Mark>,
    /// Zeicheneinheiten je Modellmillimeter, 0 bei einer leeren Grafik.
    pub(crate) units_per_mm: f32,
    /// Alle Texte stehen schon in der Sprache des Blatts. Das Planbuch lässt
    /// Wortlaut und Schriftgröße dann stehen.
    pub(crate) fest: bool,
    /// PLN-07: Lage von Station 0 und Höhe 0 in Zeicheneinheiten. Nur bei
    /// einem Schnitt durch das Gebäude gesetzt.
    pub(crate) nullpunkt: Option<P>,
    pub(crate) gruppen: Vec<Gruppe>,
    links: Vec<(usize, usize)>,
}
/// Zusammengehörige Marken einer Beschriftung, etwa Höhenkote mit Dreieck.
pub(crate) struct Gruppe {
    pub von: usize,
    pub bis: usize,
    pub schluessel: String,
    pub anker: P,
    pub fest: bool,
    /// DET-06: Marken der eigenen Bezugslinie. Sie entfällt, sobald der Text
    /// wandert, die Anordnung zeichnet dann eine neue.
    pub faden: Option<std::ops::Range<usize>>,
}
fn color(c: u32) -> Color32 {
    if c == NONE {
        Color32::TRANSPARENT
    } else {
        Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
    }
}
fn ink(c: u32) -> String {
    if c == NONE {
        "none".into()
    } else {
        format!("#{c:06x}")
    }
}
pub(crate) fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
impl Bild {
    /// Alles ab Marke `von` ist eine Beschriftung mit Bezugspunkt `anker`.
    pub(crate) fn gruppe(&mut self, von: usize, schluessel: impl Into<String>, anker: P) {
        self.gruppen.push(Gruppe { von, bis: self.marks.len(), schluessel: schluessel.into(), anker, fest: false, faden: None });
    }
    /// Wie [`Self::gruppe`], die Texte bleiben an ihrer Stelle.
    pub(crate) fn gruppe_fest(&mut self, von: usize, anker: P) {
        self.gruppe(von, "", anker);
        if let Some(g) = self.gruppen.last_mut() {
            g.fest = true;
        }
    }
    pub fn param(&mut self, field: usize) {
        if field < FIELDS.len() && matches!(self.marks.last(), Some(Mark::Text(..))) {
            self.links.push((self.marks.len() - 1, field))
        }
    }
    pub fn handles(&self, p: &Painter, page: Rect) -> Vec<(usize, Rect)> {
        let k = page.width() / 1000.;
        self.links
            .iter()
            .filter_map(|&(idx, field)| {
                let Mark::Text([x, y], s, size, _, bold, anchor) = &self.marks[idx] else {
                    return None;
                };
                let font = if *bold {
                    sem((*size * k).max(6.))
                } else {
                    FontId::proportional((*size * k).max(6.))
                };
                let z = p.layout_no_wrap(s.clone(), font, Color32::WHITE).size();
                let a = match anchor {
                    -1 => Align2::LEFT_CENTER,
                    0 => Align2::CENTER_CENTER,
                    _ => Align2::RIGHT_CENTER,
                };
                let r = a.anchor_size(page.min + vec2(*x, *y) * k, z);
                Some((field, r.expand2(vec2(3., 2.))))
            })
            .collect()
    }
    pub fn line(&mut self, a: P, b: P, w: f32, c: u32) {
        self.marks.push(Mark::Line(a, b, w, c))
    }
    pub fn poly(&mut self, v: &[P], f: u32, c: u32, w: f32) {
        self.marks.push(Mark::Poly(v.into(), f, c, w))
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, f: u32, c: u32, s: f32) {
        self.poly(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], f, c, s)
    }
    pub fn circle(&mut self, a: P, r: f32, f: u32, c: u32, w: f32) {
        self.marks.push(Mark::Circle(a, r, f, c, w))
    }
    pub fn text(&mut self, x: f32, y: f32, t: impl Into<String>, s: f32, c: u32, b: bool, a: i8) {
        self.marks.push(Mark::Text([x, y], t.into(), s, c, b, a))
    }
    pub fn build(cut: Cut, s: &Spec, b: &Basis) -> Self {
        let mut out = Bild::default();
        if cut.opening() {
            crate::blatt::draw(&mut out, cut, s, b)
        } else {
            crate::wandblatt::draw(&mut out, cut, s, b)
        }
        out
    }
    pub fn paint(&self, p: &Painter, r: Rect, small: bool) {
        let k = r.width() / 1000.;
        let pos = |a: &P| r.min + vec2(a[0], a[1]) * k;
        let pen = |w: f32, c: u32| {
            if w <= 0. || c == NONE {
                Stroke::NONE
            } else {
                Stroke::new((k * w).max(if small { 0.42 } else { 0.65 }), color(c))
            }
        };
        let laeuft = !self.gruppen.is_empty() && bildschirm::aktiv();
        let mut stellen = Vec::new();
        for mark in &self.marks {
            if laeuft {
                stellen.push(bildschirm::stelle(p));
            }
            match mark {
                Mark::Line(a, b, w, c) => {
                    p.line_segment([pos(a), pos(b)], pen(*w, *c));
                }
                Mark::Circle(a, t, f, c, w) => {
                    p.circle(pos(a), (*t * k).max(0.1), color(*f), pen(*w, *c));
                }
                Mark::Poly(v, f, c, w) => {
                    let pts = v.iter().map(pos).collect::<Vec<_>>();
                    if pts.len() < 2 {
                        continue;
                    }
                    if *f != NONE && pts.len() >= 3 {
                        fill_poly(p, &pts, color(*f));
                    }
                    if *c != NONE && *w > 0. {
                        p.add(Shape::closed_line(pts, pen(*w, *c)));
                    }
                }
                Mark::Text(a, t, size, c, bold, side) => {
                    if !small {
                        let align = match side {
                            -1 => Align2::LEFT_CENTER,
                            0 => Align2::CENTER_CENTER,
                            _ => Align2::RIGHT_CENTER,
                        };
                        let s = (*size * k).max(6.);
                        p.text(
                            pos(a),
                            align,
                            t,
                            if *bold {
                                sem(s)
                            } else {
                                FontId::proportional(s)
                            },
                            color(*c),
                        );
                    }
                }
            }
        }
        if laeuft {
            stellen.push(bildschirm::stelle(p));
            bildschirm::uebernehmen(&self.gruppen, &stellen, |a| pos(&a));
        }
    }
    pub(crate) fn svg_body(&self) -> String {
        let mut out = String::new();
        for m in &self.marks {
            match m {
                Mark::Line([x, y], [u, v], w, c) => {
                    let _ = writeln!(
                        out,
                        r#"<line x1="{x}" y1="{y}" x2="{u}" y2="{v}" stroke="{}" stroke-width="{w}"/>"#,
                        ink(*c)
                    );
                }
                Mark::Circle([x, y], r, f, c, w) => {
                    let _ = writeln!(
                        out,
                        r#"<circle cx="{x}" cy="{y}" r="{r}" fill="{}" stroke="{}" stroke-width="{w}"/>"#,
                        ink(*f),
                        ink(*c)
                    );
                }
                Mark::Poly(v, f, c, w) => {
                    let pts = v
                        .iter()
                        .map(|[x, y]| format!("{x:.3},{y:.3}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    let _ = writeln!(
                        out,
                        r#"<polygon points="{pts}" fill="{}" stroke="{}" stroke-width="{w}"/>"#,
                        ink(*f),
                        ink(*c)
                    );
                }
                Mark::Text([x, y], t, s, c, b, a) => {
                    let _ = writeln!(
                        out,
                        r#"<text x="{x}" y="{y}" font-size="{s}" font-weight="{}" dominant-baseline="central" text-anchor="{}" fill="{}">{}</text>"#,
                        if *b { 600 } else { 400 },
                        match a {
                            -1 => "start",
                            0 => "middle",
                            _ => "end",
                        },
                        ink(*c),
                        escape(t)
                    );
                }
            }
        }
        out
    }
}
pub(crate) fn fill_poly(p: &Painter, v: &[Pos2], f: Color32) {
    let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let n = v.len();
    let sign = v
        .iter()
        .enumerate()
        .map(|(i, a)| a.x * v[(i + 1) % n].y - a.y * v[(i + 1) % n].x)
        .sum::<f32>()
        .signum();
    if (0..n).all(|i| cross(v[i], v[(i + 1) % n], v[(i + 2) % n]) * sign >= -0.001) {
        p.add(Shape::convex_polygon(v.to_vec(), f, Stroke::NONE));
        return;
    }
    let mut mesh = Mesh::default();
    let mut indices = (0..n).collect::<Vec<usize>>();
    for pt in v {
        mesh.colored_vertex(*pt, f)
    }
    while indices.len() > 2 {
        let mut found = false;
        let l = indices.len();
        for j in 0..l {
            let (a, b, c) = (indices[(j + l - 1) % l], indices[j], indices[(j + 1) % l]);
            let det = cross(v[a], v[b], v[c]) * sign;
            if det < -0.001 {
                continue;
            }
            if det > 0.001
                && indices.iter().any(|&k| {
                    k != a
                        && k != b
                        && k != c
                        && cross(v[a], v[b], v[k]) * sign > 0.
                        && cross(v[b], v[c], v[k]) * sign > 0.
                        && cross(v[c], v[a], v[k]) * sign > 0.
                })
            {
                continue;
            }
            mesh.add_triangle(a as u32, b as u32, c as u32);
            indices.remove(j);
            found = true;
            break;
        }
        if !found {
            break;
        }
    }
    p.add(Shape::mesh(mesh));
}
pub fn sheet(title: &str, b: &Basis, s: &Spec, state: &str, cuts: &[Cut]) -> String {
    sheet_mit(title, b, s, state, cuts, |cut| Bild::build(cut, s, b))
}
/// DET-05: Detailserie mit eigener Zeichnung je Schnitt.
pub(crate) fn sheet_mit(
    title: &str,
    b: &Basis,
    s: &Spec,
    state: &str,
    cuts: &[Cut],
    bild: impl Fn(Cut) -> Bild,
) -> String {
    let n = cuts.len();
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1120" height="{}" viewBox="0 0 1120 {}" font-family="Inter,Segoe UI,sans-serif"><rect width="100%" height="100%" fill="#eef2f5"/>"##,
        840 * n,
        840 * n
    );
    for (i, &cut) in cuts.iter().enumerate() {
        let _ = write!(
            out,
            r##"<g transform="translate(30 {})"><rect width="1060" height="790" fill="white"/><text x="30" y="36" fill="#00788c" font-size="16" font-weight="600">KIONOV  /  CAD NG    ·    {}   /   {}   ·   {}</text><text x="1030" y="36" fill="#132336" text-anchor="end" font-size="15">{}   ·   {}</text><path d="M30 54H1030M30 730H1030" stroke="#bfd3da"/><g transform="translate(30 62)">{}</g><text x="30" y="766" font-size="14" fill="#244156">Wand {:02}   ·   {} mm   ·   {} {} / {} {} / Putz {} + {}</text><text x="1030" y="766" text-anchor="end" font-size="13" fill="#56697a">Entwurfsstudie   ·   Maße in mm   ·   ohne festen Maßstab</text></g>"##,
            25 + 840 * i,
            b.code(),
            cut.code(),
            cut.name(),
            escape(&title.chars().take(26).collect::<String>()),
            escape(state),
            bild(cut).svg_body(),
            b.wall,
            s.total(),
            s.core_name(),
            s.core,
            s.insulation_name(),
            s.insulation,
            s.outside,
            s.inside
        );
    }
    out.push_str("</svg>");
    out
}
