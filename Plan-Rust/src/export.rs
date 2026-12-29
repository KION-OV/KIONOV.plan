//! Zweidimensionaler Vektorexport. Eine Zeichnungseinheit entspricht einem Meter.
use crate::{
    detail::Book,
    kern::{Doc, Kind, Pt},
    treppe::Stair,
};
use std::{collections::HashMap, fmt::Write};

// Name, SVG-Farbe, DXF-Farbindex und Strichstärke in Modellmetern.
const BASE_LAYERS: usize = 8;
const BELOW: usize = 8;
const HOLE: usize = 9;
const FLIGHT: usize = 10;
const ARROW: usize = 11;
const FURNITURE: usize = 12;
const LAYERS: [(&str, &str, u8, f64); 13] = [
    ("WAND", "#263846", 7, 0.021),
    ("LINIE", "#405260", 7, 0.012),
    ("KREIS", "#405260", 7, 0.012),
    ("TUER", "#475e70", 5, 0.013),
    ("FENSTER", "#166a94", 4, 0.014),
    ("BEMASSUNG", "#526776", 8, 0.009),
    ("ELEKTRO", "#ab5d18", 1, 0.016),
    ("LUEFTUNG", "#087568", 3, 0.016),
    ("TREPPE_UNTEN", "#778b9c", 8, 0.010),
    ("TREPPENOEFFNUNG", "#173248", 7, 0.023),
    ("TREPPE", "#40566a", 5, 0.014),
    ("LAUFRICHTUNG", "#007489", 4, 0.021),
    ("MOEBEL", "#586d76", 8, 0.009),
];

#[derive(Clone, Copy)]
enum Shape {
    Line(Pt, Pt),
    Circle(Pt, f64),
    Arc(Pt, Pt, Pt),     // Mittelpunkt, Start und Ende eines Viertelkreises
    Label(Pt, f64, f64), // Mittelpunkt, Winkel und Messwert
}
use Shape::*;
type Plan = [Vec<Shape>; LAYERS.len()];

/// IFC-13: Kopfangaben und Ebenen, die neben dem Grundriss mit ausgegeben
/// werden. Ohne Zusatz bleiben die Dateien wie bisher.
#[derive(Default)]
pub(crate) struct Zusatz {
    /// Zeilen wie „Einheit: Meter“. SVG führt sie als Beschreibung, DXF als Kommentar.
    pub kopf: Vec<String>,
    pub ebenen: Vec<Ebene>,
}
/// Eine benannte Ebene in Modellmetern, Y nach unten.
pub(crate) struct Ebene {
    pub name: &'static str,
    pub svg: &'static str,
    pub dxf: u8,
    /// Strichstärke in Modellmetern.
    pub strich: f64,
    pub linien: Vec<(Pt, Pt)>,
    pub kreise: Vec<(Pt, f64)>,
    pub texte: Vec<Schrift>,
}
impl Ebene {
    pub fn is_empty(&self) -> bool {
        self.linien.is_empty() && self.kreise.is_empty() && self.texte.is_empty()
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Seite {
    Links,
    Mitte,
    Rechts,
}
/// Einzeiliger Text. Der Ort liegt auf halber Höhe der Großbuchstaben.
pub(crate) struct Schrift {
    pub ort: Pt,
    /// Grad gegen den Uhrzeigersinn.
    pub drehung: f64,
    /// Schriftgröße in Modellmetern.
    pub groesse: f64,
    pub seite: Seite,
    pub text: String,
}
/// Höhe der Großbuchstaben je Schriftgröße in Helvetica. DXF misst Text an
/// den Großbuchstaben, SVG und PDF an der Schriftgröße.
pub(crate) const VERSAL: f64 = 0.718;

fn outline(out: &mut Vec<Shape>, a: Pt, b: Pt, n: Pt) {
    out.extend([
        Line(a - n, b - n),
        Line(b - n, b + n),
        Line(b + n, a + n),
        Line(a + n, a - n),
    ]);
}

fn drawing(doc: &Doc) -> Plan {
    drawing_with(doc, None)
}
fn drawing_with(doc: &Doc, book: Option<&Book>) -> Plan {
    let walls: HashMap<_, _> = if book.is_some_and(|b| b.types.uses_families()) {
        doc.items
            .iter()
            .filter(|w| w.kind == Kind::Wall)
            .map(|w| (w.id, w))
            .collect()
    } else {
        HashMap::new()
    };
    let mut plan = Plan::default();
    let mut openings = HashMap::new();
    for i in doc.items.iter().filter(|i| i.kind.is_opening()) {
        openings.entry(i.host).or_insert_with(Vec::new).push(i);
    }
    for i in &doc.items {
        let (a, b) = (i.a, i.b);
        let len = a.dist(b);
        let u = (b - a) * (1.0 / len.max(1e-12));
        let v = Pt::new(-u.y, u.x);
        match i.kind {
            Kind::Wall => {
                let mut cuts: Vec<_> = openings
                    .get(&i.id)
                    .into_iter()
                    .flatten()
                    .map(|o| {
                        let x = o.a.dist(a);
                        let y = o.b.dist(a);
                        (x.min(y), x.max(y))
                    })
                    .collect();
                cuts.sort_by(|l, r| l.0.total_cmp(&r.0));
                let mut start = 0.0;
                for (end, next) in cuts.into_iter().chain([(len, len)]) {
                    if end - start > 1e-8 {
                        outline(
                            &mut plan[0],
                            a + u * start,
                            a + u * end,
                            v * (i.thick / 2.0),
                        );
                    }
                    start = next;
                }
            }
            Kind::Line => plan[1].push(Line(a, b)),
            Kind::Circle => plan[2].push(Circle(a, len)),
            Kind::Door => {
                let leaf = i.leaf();
                plan[3].extend([
                    Line(a, leaf),
                    if i.back_swing {
                        Arc(a, leaf, b)
                    } else {
                        Arc(a, b, leaf)
                    },
                ]);
            }
            Kind::Window => {
                if let Some((w, f, d)) = walls.get(&i.host).and_then(|&w| {
                    let f = crate::schichten::rahmen_an(w, book?, i)?;
                    Some((w, f, f.division?))
                }) {
                    let rev = w.a.dist(a) > w.a.dist(b);
                    let p = a + v * (if rev { -f.mitte } else { f.mitte }) + u * f.fuge;
                    let n = v * f.halb;
                    let at = |x: f64| p + u * x;
                    let end = d.frame_width();
                    let post = d.start(rev);
                    let window = &mut plan[4];
                    outline(window, p, at(end), n);
                    for x in [d.rim, post - d.post * 0.5, post + d.post * 0.5, end - d.rim] {
                        window.push(Line(at(x) - n, at(x) + n))
                    }
                    window.extend([
                        Line(at(d.rim), at(post - 0.5 * d.post)),
                        Line(at(post + 0.5 * d.post), at(end - d.rim)),
                    ]);
                } else {
                    outline(&mut plan[4], a, b, v * (i.thick * 0.22))
                }
            }
            Kind::Dim => {
                let upright = if u.x < 0.0 || (u.x == 0.0 && u.y > 0.0) {
                    u * (-1.0)
                } else {
                    u
                };
                let normal = Pt::new(-upright.y, upright.x);
                let tick = (upright - normal) * 0.065;
                let angle = upright.y.atan2(upright.x).to_degrees();
                plan[5].extend([
                    Line(a, b),
                    Line(a - tick, a + tick),
                    Line(b - tick, b + tick),
                    Label((a + b) * 0.5 - normal * 0.16, angle, len),
                ]);
            }
            Kind::Light => {
                let x = Pt::new(0.085, 0.085);
                let y = Pt::new(-0.085, 0.085);
                plan[6].extend([Circle(a, 0.12), Line(a - x, a + x), Line(a - y, a + y)]);
            }
            Kind::Air => {
                let x = Pt::new(0.15, 0.0);
                let y = Pt::new(0.0, 0.15);
                outline(&mut plan[7], a - x, a + x, y);
                plan[7].extend([Line(a - x - y, a + x + y), Line(a - x + y, a + x - y)]);
            }
        }
    }
    plan
}

// Sichtbare Laufkanten in der oberen Ebene auf die tatsächliche Öffnung
// zuschneiden. Die Öffnungskante selbst erhält keine zweite, deckungsgleiche Linie.
fn through_hole(a: Pt, b: Pt, lo: Pt, hi: Pt) -> Option<Shape> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, step, min, max) in [(a.x, d.x, lo.x, hi.x), (a.y, d.y, lo.y, hi.y)] {
        if step.abs() < 1e-10 {
            if p <= min + 1e-8 || p >= max - 1e-8 {
                return None;
            }
        } else {
            let (s, t) = ((min - p) / step, (max - p) / step);
            t0 = t0.max(s.min(t));
            t1 = t1.min(s.max(t));
        }
    }
    (t1 > t0 && (t1 - t0) * a.dist(b) > 1e-8).then(|| Line(a + d * t0, a + d * t1))
}

fn stair(plan: &mut Plan, s: &Stair, upper: bool) {
    let len = s.start.dist(s.end);
    if !(3..=48).contains(&s.rises)
        || !len.is_finite()
        || len <= 1e-8
        || !s.width.is_finite()
        || s.width <= 0.
    {
        return;
    }
    let u = s.axis();
    let v = s.perp();
    let side = v * (0.5 * s.width);
    let hole = upper.then(|| s.hole());
    if let Some((lo, hi)) = hole {
        let tr = Pt::new(hi.x, lo.y);
        let bl = Pt::new(lo.x, hi.y);
        plan[HOLE].extend([Line(lo, tr), Line(tr, hi), Line(hi, bl), Line(bl, lo)]);
    }
    let mut edge = |a: Pt, b: Pt| {
        if let Some((lo, hi)) = hole {
            if let Some(shape) = through_hole(a, b, lo, hi) {
                plan[BELOW].push(shape);
            }
        } else {
            plan[FLIGHT].push(Line(a, b));
        }
    };
    edge(s.start - side, s.end - side);
    edge(s.start + side, s.end + side);
    // Eine gemeinsame Setzstufe pro Auftritt statt doppelter Rechteckkanten.
    for j in 0..s.rises - 1 {
        let (lo, hi) = s.tread(j);
        if u.x.abs() > u.y.abs() {
            let x = if u.x > 0. { lo.x } else { hi.x };
            edge(Pt::new(x, lo.y), Pt::new(x, hi.y));
        } else {
            let y = if u.y > 0. { lo.y } else { hi.y };
            edge(Pt::new(lo.x, y), Pt::new(hi.x, y));
        }
    }
    edge(s.end - side, s.end + side);
    if upper {
        return;
    }

    // Der Pfeil zeigt vom ersten Auftritt zum oberen Fertigfußboden.
    let step = s.going();
    let inset = (step * 0.5).min(len * 0.18);
    let tail = s.start + u * inset;
    let tip = s.end - u * inset;
    let head = 0.20_f64.min(len * 0.25).min(s.width * 0.38);
    let base = tip - u * head;
    let wing = v * (head * 0.46);
    let radius = 0.035_f64.min(head * 0.25).min(inset * 0.5);
    plan[ARROW].extend([
        Circle(tail, radius),
        Line(tail + u * radius, tip),
        Line(tip, base - wing),
        Line(tip, base + wing),
    ]);
}

fn with_stairs(doc: &Doc, book: &Book) -> Plan {
    let mut plan = drawing_with(doc, Some(book));
    for f in book.volumes.furniture.iter().filter(|f| f.ix(book) == Some(book.index())) {
        for [a,b,c,d] in f.outlines() {
            plan[FURNITURE].extend([Line(a,b),Line(b,c),Line(c,d),Line(d,a)]);
        }
    }
    if let Some(h) = &book.house {
        for s in &h.stairs {
            let Some(top) = s.lower.checked_add(1) else {
                continue;
            };
            if top < h.levels.len() && (h.active == s.lower || h.active == top) {
                stair(&mut plan, s, h.active == top);
            }
        }
    }
    plan
}

fn bounds(plan: &Plan, curves: &[&crate::profil::Drawing], z: &Zusatz) -> (Pt, Pt) {
    if curves.is_empty() && plan.iter().all(Vec::is_empty) && z.ebenen.iter().all(Ebene::is_empty) {
        return (Pt::new(0.0, 0.0), Pt::new(10.0, 7.0));
    }
    let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut include = |p: Pt, r: f64| {
        lo.x = lo.x.min(p.x - r);
        lo.y = lo.y.min(p.y - r);
        hi.x = hi.x.max(p.x + r);
        hi.y = hi.y.max(p.y + r);
    };
    for &s in plan.iter().flatten() {
        match s {
            Line(a, b) => {
                include(a, 0.0);
                include(b, 0.0);
            }
            Circle(p, r) => include(p, r),
            Arc(p, a, _) => include(p, p.dist(a)),
            Label(p, _, _) => include(p, 0.85),
        }
    }
    for e in &z.ebenen {
        for &(a, b) in &e.linien {
            include(a, 0.);
            include(b, 0.);
        }
        for &(p, r) in &e.kreise {
            include(p, r);
        }
        for t in &e.texte {
            // Beide Enden der Zeile, in Schreibrichtung gedreht.
            let breit = crate::planblatt::width(&t.text, 100., false) as f64 / 100. * t.groesse;
            let (s, c) = (-t.drehung.to_radians()).sin_cos();
            let (von, bis) = match t.seite {
                Seite::Links => (0., breit),
                Seite::Mitte => (-breit * 0.5, breit * 0.5),
                Seite::Rechts => (-breit, 0.),
            };
            for x in [von, bis] {
                include(t.ort + Pt::new(c * x, s * x), t.groesse * 0.5);
            }
        }
    }
    for d in curves {
        for ring in d.shape.rings() {
            if let Ok(t) = ring.trace() {
                include(Pt::new(t.bounds.lo.x, t.bounds.lo.y), 0.);
                include(Pt::new(t.bounds.hi.x, t.bounds.hi.y), 0.);
            }
        }
    }
    let pad = Pt::new(0.25, 0.25);
    (lo - pad, hi + pad)
}

fn number(v: f64) -> String {
    if v.abs() < 0.0000005 {
        return "0".into();
    }
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
pub fn svg(doc: &Doc) -> String {
    svg_plan(drawing(doc), vec![], &Zusatz::default())
}

pub fn svg_book(doc: &Doc, book: &Book) -> String {
    svg_mit(doc, book, &Zusatz::default())
}
/// IFC-13: Grundriss des offenen Geschosses mit Kopfangaben und weiteren Ebenen.
pub(crate) fn svg_mit(doc: &Doc, book: &Book, z: &Zusatz) -> String {
    svg_plan(with_stairs(doc, book), crate::profil::export::paths(book), z)
}

pub(crate) fn profile_file(q: &crate::profil::Drawing, svg: bool) -> String {
    let plan = drawing(&Doc::default());
    if svg {
        svg_plan(plan, vec![q], &Zusatz::default())
    } else {
        dxf_plan(plan, vec![q], &Zusatz::default())
    }
}
fn svg_plan(plan: Plan, curves: Vec<&crate::profil::Drawing>, z: &Zusatz) -> String {
    let (a, b) = bounds(&plan, &curves, z);
    let d = b - a;
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}mm" height="{}mm" viewBox="{} {} {} {}" fill="none" stroke-linecap="round">
<title>KIONOV.plan · Grundriss in Metern</title>
"#,
        number(d.x * 1000.0),
        number(d.y * 1000.0),
        number(a.x),
        number(a.y),
        number(d.x),
        number(d.y)
    );
    if !z.kopf.is_empty() {
        writeln!(out, "<desc>{}</desc>", crate::papier::escape(&z.kopf.join("\n"))).unwrap();
    }
    for ((name, color, _, weight), shapes) in LAYERS.into_iter().zip(plan) {
        if shapes.is_empty() {
            continue;
        }
        writeln!(
            out,
            r#"<g id="{name}" stroke="{color}" stroke-width="{weight}">"#
        )
        .unwrap();
        for s in shapes {
            match s {
                Line(p,q)=>writeln!(out,r#"<path d="M{} {} L{} {}"/>"#,number(p.x),number(p.y),number(q.x),number(q.y)),
                Circle(p,r)=>writeln!(out,r#"<circle cx="{}" cy="{}" r="{}"/>"#,number(p.x),number(p.y),number(r)),
                Arc(p,s,e)=>{
                    let r=number(p.dist(s));
                    writeln!(out,r#"<path d="M{} {} A{r} {r} 0 0 1 {} {}"/>"#,number(s.x),number(s.y),number(e.x),number(e.y))
                }
                Label(p,angle,len)=>writeln!(out,r#"<text transform="translate({} {}) rotate({})" stroke="none" fill="{color}" font-family="sans-serif" font-size="0.15" text-anchor="middle" dominant-baseline="central">{} m</text>"#,number(p.x),number(p.y),number(angle),number(len).replace('.',",")),
            }.unwrap();
        }
        out.push_str("</g>\n");
    }
    for c in curves {
        crate::profil::export::svg_body(&mut out, c)
    }
    for e in z.ebenen.iter().filter(|e| !e.is_empty()) {
        svg_ebene(&mut out, e);
    }
    out.push_str("</svg>\n");
    out
}
fn svg_ebene(out: &mut String, e: &Ebene) {
    writeln!(out, r#"<g id="{}" stroke="{}" stroke-width="{}">"#, e.name, e.svg, e.strich).unwrap();
    for (p, q) in &e.linien {
        writeln!(out, r#"<path d="M{} {} L{} {}"/>"#, number(p.x), number(p.y), number(q.x), number(q.y)).unwrap();
    }
    for (p, r) in &e.kreise {
        writeln!(out, r#"<circle cx="{}" cy="{}" r="{}"/>"#, number(p.x), number(p.y), number(*r)).unwrap();
    }
    for t in &e.texte {
        let anker = match t.seite {
            Seite::Links => "start",
            Seite::Mitte => "middle",
            Seite::Rechts => "end",
        };
        writeln!(
            out,
            r#"<text transform="translate({} {}) rotate({})" y="{}" stroke="none" fill="{}" font-family="Helvetica, Arial, sans-serif" font-size="{}" text-anchor="{anker}">{}</text>"#,
            number(t.ort.x),
            number(t.ort.y),
            number(-t.drehung),
            number(VERSAL * 0.5 * t.groesse),
            e.svg,
            number(t.groesse),
            crate::papier::escape(&t.text)
        )
        .unwrap();
    }
    out.push_str("</g>\n");
}

// DXF hat eine nach oben wachsende Y-Achse. Die Spiegelung kehrt auch den
// Drehsinn von Kreisbögen und die Orientierung der Maßtexte um.
fn point(out: &mut String, n: u8, p: Pt) {
    writeln!(
        out,
        "{}\n{}\n{}\n{}\n{}\n0",
        10 + n,
        number(p.x),
        20 + n,
        number(-p.y),
        30 + n
    )
    .unwrap();
}

#[cfg(test)]
pub fn dxf(doc: &Doc) -> String {
    dxf_plan(drawing(doc), vec![], &Zusatz::default())
}

pub fn dxf_book(doc: &Doc, book: &Book) -> String {
    dxf_mit(doc, book, &Zusatz::default())
}
/// IFC-13: wie `svg_mit`, mit Y nach oben und je Ebene einem Layer.
pub(crate) fn dxf_mit(doc: &Doc, book: &Book, z: &Zusatz) -> String {
    dxf_plan(with_stairs(doc, book), crate::profil::export::paths(book), z)
}
/// Reines ASCII. Alle anderen Zeichen stehen als `\U+XXXX`, auch `%` und `^`,
/// weil sie in DXF-Texten Steuerzeichen einleiten.
pub(crate) fn dxf_text(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars().map(|c| if c.is_control() { ' ' } else { c }) {
        if (c.is_ascii_graphic() || c == ' ') && !matches!(c, '\\' | '^' | '%') {
            out.push(c);
        } else {
            for u in c.encode_utf16(&mut [0; 2]) {
                write!(out, "\\U+{u:04X}").unwrap();
            }
        }
    }
    out
}

/// Kopf und Tabellen einer DXF-Datei in Metern bis zum Beginn der Objekte.
/// Die Ecken zählen wie die Zeichnung mit Y nach unten. `programme` meldet
/// Namen für eigene Zusatzdaten an.
pub(crate) fn dxf_anfang(lo: Pt, hi: Pt, layers: &[(&str, u8)], programme: &[&str]) -> String {
    let mut out=String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n6\n9\n$MEASUREMENT\n70\n1\n9\n$EXTMIN\n");
    point(&mut out, 0, Pt::new(lo.x, hi.y));
    out.push_str("9\n$EXTMAX\n");
    point(&mut out, 0, Pt::new(hi.x, lo.y));
    out.push_str("0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLTYPE\n5\n1\n100\nAcDbSymbolTable\n70\n1\n0\nLTYPE\n5\n2\n100\nAcDbSymbolTableRecord\n100\nAcDbLinetypeTableRecord\n2\nCONTINUOUS\n70\n0\n3\nSolid\n72\n65\n73\n0\n40\n0\n0\nENDTAB\n");
    writeln!(
        out,
        "0\nTABLE\n2\nLAYER\n5\n3\n100\nAcDbSymbolTable\n70\n{}",
        layers.len() + 1
    )
    .unwrap();
    for (idx, (name, color)) in std::iter::once(&("0", 7)).chain(layers).enumerate() {
        writeln!(out,"0\nLAYER\n5\n{:X}\n100\nAcDbSymbolTableRecord\n100\nAcDbLayerTableRecord\n2\n{name}\n70\n0\n62\n{color}\n6\nCONTINUOUS",idx+16).unwrap();
    }
    out.push_str("0\nENDTAB\n");
    if !programme.is_empty() {
        writeln!(
            out,
            "0\nTABLE\n2\nAPPID\n5\n4\n100\nAcDbSymbolTable\n70\n{}",
            programme.len()
        )
        .unwrap();
        for (idx, name) in programme.iter().enumerate() {
            writeln!(out,"0\nAPPID\n5\n{:X}\n100\nAcDbSymbolTableRecord\n100\nAcDbRegAppTableRecord\n2\n{name}\n70\n0",idx+5).unwrap();
        }
        out.push_str("0\nENDTAB\n");
    }
    out.push_str("0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    out
}
pub(crate) const DXF_ENDE: &str = "0\nENDSEC\n0\nEOF\n";

fn dxf_plan(plan: Plan, curves: Vec<&crate::profil::Drawing>, z: &Zusatz) -> String {
    let (a, b) = bounds(&plan, &curves, z);
    let mut layers: Vec<_> = LAYERS
        .iter()
        .enumerate()
        .filter(|(i, _)| *i < BASE_LAYERS || !plan[*i].is_empty())
        .map(|(_, l)| (l.0, l.2))
        .collect();
    if !curves.is_empty() {
        layers.extend([("KIONOV_PROFILE", 4), ("KIONOV_CUT", 5)]);
    }
    layers.extend(z.ebenen.iter().filter(|e| !e.is_empty()).map(|e| (e.name, e.dxf)));
    let mut out = String::new();
    for zeile in &z.kopf {
        writeln!(out, "999\n{}", dxf_text(zeile)).unwrap();
    }
    out.push_str(&dxf_anfang(a, b, &layers, &[]));
    let mut handle = 256u32;
    for ((name, _, _, _), shapes) in LAYERS.into_iter().zip(plan) {
        for s in shapes {
            let entity = match s {
                Line(..) => "LINE",
                Circle(..) => "CIRCLE",
                Arc(..) => "ARC",
                Label(..) => "TEXT",
            };
            writeln!(
                out,
                "0\n{entity}\n5\n{handle:X}\n100\nAcDbEntity\n8\n{name}"
            )
            .unwrap();
            handle += 1;
            match s {
                Line(p, q) => {
                    out.push_str("100\nAcDbLine\n");
                    point(&mut out, 0, p);
                    point(&mut out, 1, q);
                }
                Circle(p, r) => {
                    out.push_str("100\nAcDbCircle\n");
                    point(&mut out, 0, p);
                    writeln!(out, "40\n{}", number(r)).unwrap();
                }
                Arc(p, start, end) => {
                    let angle =
                        |q: Pt| number((p.y - q.y).atan2(q.x - p.x).to_degrees().rem_euclid(360.0));
                    out.push_str("100\nAcDbCircle\n");
                    point(&mut out, 0, p);
                    writeln!(
                        out,
                        "40\n{}\n100\nAcDbArc\n50\n{}\n51\n{}",
                        number(p.dist(start)),
                        angle(end),
                        angle(start)
                    )
                    .unwrap();
                }
                Label(p, angle, len) => {
                    out.push_str("100\nAcDbText\n");
                    point(&mut out, 0, p);
                    writeln!(
                        out,
                        "40\n0.15\n1\n{} m\n50\n{}\n72\n1",
                        number(len).replace('.', ","),
                        number(-angle)
                    )
                    .unwrap();
                    point(&mut out, 1, p);
                    out.push_str("100\nAcDbText\n73\n2\n");
                }
            }
        }
    }
    for c in curves {
        crate::profil::export::dxf_body(&mut out, c, &mut handle)
    }
    for e in &z.ebenen {
        dxf_ebene(&mut out, e, &mut handle);
    }
    out.push_str(DXF_ENDE);
    out.replace('\n', "\r\n")
}
fn dxf_ebene(out: &mut String, e: &Ebene, handle: &mut u32) {
    let mut objekt = |out: &mut String, art: &str, klasse: &str| {
        writeln!(out, "0\n{art}\n5\n{handle:X}\n100\nAcDbEntity\n8\n{}\n100\n{klasse}", e.name).unwrap();
        *handle += 1;
    };
    for &(p, q) in &e.linien {
        objekt(out, "LINE", "AcDbLine");
        point(out, 0, p);
        point(out, 1, q);
    }
    for &(p, r) in &e.kreise {
        objekt(out, "CIRCLE", "AcDbCircle");
        point(out, 0, p);
        writeln!(out, "40\n{}", number(r)).unwrap();
    }
    for t in &e.texte {
        objekt(out, "TEXT", "AcDbText");
        point(out, 0, t.ort);
        let seite = match t.seite {
            Seite::Links => 0,
            Seite::Mitte => 1,
            Seite::Rechts => 2,
        };
        writeln!(
            out,
            "40\n{}\n1\n{}\n50\n{}\n72\n{seite}",
            number(t.groesse * VERSAL),
            dxf_text(&t.text),
            number(t.drehung)
        )
        .unwrap();
        point(out, 1, t.ort);
        out.push_str("100\nAcDbText\n73\n2\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::Item;
    #[test]
    fn empty_is_bounded() {
        let doc = Doc::default();
        assert!(svg(&doc).contains("viewBox=\"0 0 10 7\""));
        let txt = dxf(&doc);
        assert!(txt.ends_with("0\r\nEOF\r\n"));
        assert!(!txt.contains("inf"));
    }
    #[test]
    fn scale_orientation_and_layers() {
        let doc = Doc {
            items: vec![Item {
                kind: Kind::Line,
                id: 1,
                a: Pt::new(-1.0, 2.0),
                b: Pt::new(3.0, 4.0),
                ..Default::default()
            }],
        };
        let img = svg(&doc);
        assert!(img.contains("width=\"4500mm\""));
        assert!(img.contains("M-1 2 L3 4"));
        let txt = dxf(&doc).replace('\r', "");
        assert!(txt.contains("$INSUNITS\n70\n6\n"));
        assert!(txt.contains("8\nLINIE\n100\nAcDbLine\n10\n-1\n20\n-2\n30\n0\n11\n3\n21\n-4\n"));
        assert_eq!(txt.lines().count() % 2, 0);
    }
    #[test]
    fn wall_gap_and_door_swing() {
        let doc = Doc {
            items: vec![
                Item {
                    id: 1,
                    b: Pt::new(5.0, 0.0),
                    ..Default::default()
                },
                Item {
                    id: 2,
                    kind: Kind::Door,
                    host: 1,
                    a: Pt::new(1.0, 0.0),
                    b: Pt::new(2.0, 0.0),
                    height: 2.1,
                    ..Default::default()
                },
            ],
        };
        assert_eq!(drawing(&doc)[0].len(), 8);
        assert!(svg(&doc).contains("M2 0 A1 1 0 0 1 1 1"));
        assert!(dxf(&doc)
            .replace('\r', "")
            .contains("AcDbArc\n50\n270\n51\n0\n"));
    }

    fn pair() -> (Doc, Book) {
        let doc = crate::beispiel::haus();
        let mut h = crate::gebaeude::House::new(&doc).unwrap();
        h.add(&doc, false).unwrap();
        h.stairs.push(Stair::sample());
        h.check(&doc).unwrap();
        (
            doc,
            Book {
                house: Some(h),
                ..Default::default()
            },
        )
    }

    #[test]
    fn active_storey_controls_svg_groups_and_dxf_layers() {
        let (mut doc, mut book) = pair();
        let svg0 = svg_book(&doc, &book);
        let dxf0 = dxf_book(&doc, &book).replace('\r', "");
        for layer in ["TREPPE", "LAUFRICHTUNG"] {
            assert!(svg0.contains(&format!("<g id=\"{layer}\"")));
            assert!(dxf0.contains(&format!("\n2\n{layer}\n70\n0\n")));
            assert!(dxf0.contains(&format!("\n8\n{layer}\n")));
        }
        assert!(!svg0.contains("TREPPENOEFFNUNG") && !dxf0.contains("TREPPE_UNTEN"));
        let s = Stair::sample();
        assert_eq!(dxf0.matches("\n8\nTREPPE\n").count(), s.rises + 2);
        assert_eq!(dxf0.matches("\n8\nLAUFRICHTUNG\n").count(), 4);

        book.house.as_mut().unwrap().switch(&mut doc, 1);
        assert!(doc.items.is_empty());
        let svg1 = svg_book(&doc, &book);
        let dxf1 = dxf_book(&doc, &book).replace('\r', "");
        assert!(!svg1.contains("LAUFRICHTUNG") && !dxf1.contains("\n8\nTREPPE\n"));
        assert!(svg1.contains(r#"<g id="TREPPE_UNTEN""#));
        assert!(svg1.contains(r#"<g id="TREPPENOEFFNUNG""#));
        assert_eq!(dxf1.matches("\n8\nTREPPENOEFFNUNG\n").count(), 4);
        assert_eq!(
            dxf1.matches("\n8\nTREPPE_UNTEN\n").count(),
            s.rises - s.covered
        );
        // Die Öffnung bestimmt auf dem sonst leeren Blatt auch die Grenzen.
        let (lo, hi) = s.hole();
        assert!(svg1.contains(&format!(
            "M{} {} L{} {}",
            number(lo.x),
            number(lo.y),
            number(hi.x),
            number(lo.y)
        )));
        assert!(svg1.contains(&format!(
            "width=\"{}mm\"",
            number((hi.x - lo.x + 0.5) * 1000.)
        )));
        assert!(dxf1.contains(&format!(
            "8\nTREPPENOEFFNUNG\n100\nAcDbLine\n10\n{}\n20\n{}\n30\n0\n11\n{}\n21\n{}\n",
            number(lo.x),
            number(-lo.y),
            number(hi.x),
            number(-lo.y)
        )));
        assert_eq!(dxf1.lines().count() % 2, 0);
    }

    #[test]
    fn four_directions_preserve_arrow_and_clip_hidden_steps() {
        for dir in [
            Pt::new(1., 0.),
            Pt::new(-1., 0.),
            Pt::new(0., 1.),
            Pt::new(0., -1.),
        ] {
            let mut s = Stair::sample();
            s.end = s.start + dir * 4.08;
            let mut lower = Plan::default();
            stair(&mut lower, &s, false);
            let Line(tail, tip) = lower[ARROW][1] else {
                panic!("Pfeil fehlt")
            };
            assert!(tip.dist(s.end) < tail.dist(s.end));
            assert_eq!(lower[FLIGHT].len(), s.rises + 2);
            let mut upper = Plan::default();
            stair(&mut upper, &s, true);
            let (lo, hi) = s.hole();
            assert!(!upper[BELOW].is_empty());
            for &shape in &upper[BELOW] {
                let Line(a, b) = shape else {
                    panic!("Nur Stufenkanten erwartet")
                };
                assert!(a.dist(b) > 1e-8);
                for p in [a, b] {
                    assert!(
                        p.x >= lo.x - 1e-8
                            && p.x <= hi.x + 1e-8
                            && p.y >= lo.y - 1e-8
                            && p.y <= hi.y + 1e-8
                    );
                }
            }
        }
    }

    #[test]
    fn drawings_without_stairs_or_on_unrelated_storeys_do_not_change() {
        let (mut doc, mut book) = pair();
        assert_eq!(svg(&doc), svg_book(&doc, &Book::default()));
        assert_eq!(dxf(&doc), dxf_book(&doc, &Book::default()));
        let h = book.house.as_mut().unwrap();
        h.add(&doc, false).unwrap();
        h.switch(&mut doc, 2);
        assert_eq!(svg(&doc), svg_book(&doc, &book));
        assert_eq!(dxf(&doc), dxf_book(&doc, &book));
    }
}
