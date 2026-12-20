//! Eigenständiges maßstäbliches Blatt. Der Grundriss und beide Schnitte
//! verwenden dieselben Auflagerflächen und senkrechten Stufen wie IFC.
use super::*;
use crate::{
    ausgabe::Meta,
    planblatt::{document, Drawing as Pen, Page},
};
use eframe::egui::{pos2, vec2, Pos2, Rect};
const NAVY: u32 = 0x112033;
const GRAY: u32 = 0x536b79;
const RULE: u32 = 0xb9c9ce;
const CYAN: u32 = 0x00788c;
const SOFT: u32 = 0xe6f4f4;
const LIGHT: u32 = 0xf1f5f7;
const WHITE: u32 = 0xffffff;
fn value(m: &Meta, n: f64, d: usize) -> String {
    let s = format!("{n:.d$}");
    if m.lang == 2 {
        s
    } else {
        s.replace('.', ",")
    }
}
fn depth(m: &Meta, v: f64) -> String {
    let s = format!("{:+.3}", if v.abs() < 0.0005 { 0. } else { v });
    if m.lang == 2 {
        s
    } else {
        s.replace('.', ",")
    }
}
fn scale(metres: f64, mm: f64) -> R<usize> {
    [
        5, 10, 20, 25, 50, 75, 100, 150, 200, 250, 500, 1000, 2000, 5000, 10000, 20000, 50000,
        100000,
    ]
    .into_iter()
    .find(|&n| metres * 1000. / n as f64 <= mm + 0.000001)
    .ok_or("Das Haus passt nicht auf das Gründungsblatt.".into())
}
fn box2(a: f32, b: f32, c: f32, d: f32) -> Rect {
    Rect::from_min_max(pos2(a, b), pos2(c, d))
}
fn horizontal(g: &mut Pen, y: f32, a: f32, b: f32) {
    g.line(pos2(a, y), pos2(b, y), 0.19, RULE)
}
fn dash(g: &mut Pen, p: Pos2, q: Pos2, color: u32) {
    let u = (q - p).normalized();
    let l = p.distance(q);
    let mut x = 0.;
    while x < l {
        g.line(p + u * x, p + u * (x + 3.8).min(l), 0.3, color);
        x += 5.8
    }
}
fn outline(g: &mut Pen, ring: &[Pos2], c: u32, w: f32) {
    if let Some(first) = ring.first() {
        let mut pts = ring.to_vec();
        pts.push(*first);
        g.path(pts, c, w)
    }
}
fn dimension(g: &mut Pen, a: Pos2, b: Pos2, val: String) {
    g.line(a, b, 0.17, GRAY);
    for p in [a, b] {
        g.line(p - vec2(1.05, -1.05), p + vec2(1.05, -1.05), 0.3, NAVY)
    }
    let mid = a.lerp(b, 0.5);
    let w = val.chars().count() as f32 * 1.78 + 3.;
    g.fill(Rect::from_center_size(mid, vec2(w, 5.1)), WHITE);
    g.text(mid.x, mid.y, val, 3.05, NAVY, true, 0);
}
fn index(g: &mut Pen, n: usize, p: Pos2) {
    let r = if n < 99 { 4.2 } else { 6.5 };
    g.circle(p, r, WHITE, 0.);
    g.circle(p, r, CYAN, 0.28);
    g.text(p.x, p.y, format!("{:02}", n + 1), 2.85, CYAN, true, 0)
}
fn hatch(g: &mut Pen, r: Rect) {
    g.fill(r, SOFT);
    let mut x = -r.height();
    while x < r.width() {
        let a = x.max(0.);
        let b = (x + r.height()).min(r.width());
        if a < b {
            g.line(
                pos2(r.left() + a, r.bottom() - a + x),
                pos2(r.left() + b, r.bottom() - b + x),
                0.12,
                0x92c0c5,
            )
        }
        x += 2.6;
    }
    g.border(r, NAVY, 0.45);
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Extent {
    pub lo: Pt,
    pub hi: Pt,
}
impl Extent {
    pub fn from(pts: impl IntoIterator<Item = Pt>) -> Option<Self> {
        let mut i = pts.into_iter();
        let first = i.next()?;
        let mut a = Self {
            lo: first,
            hi: first,
        };
        for p in i {
            a.push(p)
        }
        Some(a)
    }
    pub fn push(&mut self, p: Pt) {
        self.lo = Pt::new(self.lo.x.min(p.x), self.lo.y.min(p.y));
        self.hi = Pt::new(self.hi.x.max(p.x), self.hi.y.max(p.y))
    }
    pub fn size(self) -> Pt {
        self.hi - self.lo
    }
    pub fn center(self) -> Pt {
        (self.hi + self.lo) * 0.5
    }
}
#[derive(Clone)]
pub(super) struct Section {
    pub a: Pt,
    pub b: Pt,
    pub z: [f64; 2],
    pub slabs: Vec<(f64, f64, f64, f64)>,
    pub spans: Vec<(usize, Span)>,
}
impl Set {
    pub(super) fn extent(&self, b: &Book) -> Option<Extent> {
        Extent::from(
            self.items.iter().flat_map(|f| f.footprint()).chain(
                self.bases
                    .iter()
                    .filter_map(|r| r.resolve(b).ok())
                    .flat_map(|r| r.perimeter),
            ),
        )
    }
    pub(super) fn axis(&self, b: &Book) -> [Pt; 2] {
        if let Some(a) = self.section {
            return a;
        }
        let Some(v) = self.extent(b) else {
            return [Pt::new(0., 2.), Pt::new(10., 2.)];
        };
        let y = self
            .items
            .first()
            .map_or_else(|| v.center().y, |f| f.center().y);
        let x = (v.size().x * 0.04).max(0.25);
        [Pt::new(v.lo.x - x, y), Pt::new(v.hi.x + x, y)]
    }
    pub(super) fn section_data(&self, b: &Book, [a, end]: [Pt; 2]) -> R<Section> {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut slabs = vec![];
        let mut spans = vec![];
        for base in &self.bases {
            let d = base.resolve(b)?;
            let intervals = match base {
                Base::Floor { .. } => {
                    let hole = d
                        .level
                        .checked_sub(1)
                        .and_then(|i| b.house.as_ref()?.stair(i))
                        .map(|s| s.hole());
                    if let Some((l, h)) = hole {
                        platte::schnitt_mit_loch(&d.perimeter, l, h, a, end)
                    } else {
                        platte::strecken(&d.perimeter, a, end)
                    }
                }
                Base::Body { key } => {
                    let slab = b
                        .volumes
                        .bodies
                        .iter()
                        .find(|q| q.id == *key)
                        .ok_or("Platte fehlt.")?;
                    slab.sections(d.z + d.thick, a, end)
                        .into_iter()
                        .map(|s| (s.x0, s.x1))
                        .collect()
                }
                _ => vec![],
            };
            for (p, q) in intervals {
                lo = lo.min(d.z);
                hi = hi.max(d.z + d.thick);
                slabs.push((p, q, d.z, d.z + d.thick))
            }
        }
        for (i, f) in self.items.iter().enumerate() {
            let top = f.top(b)?;
            for s in f.spans(top, a, end) {
                lo = lo.min(top - s.depth);
                hi = hi.max(top);
                spans.push((i, s))
            }
        }
        if !lo.is_finite() {
            lo = -1.;
            hi = 0.
        }
        Ok(Section {
            a,
            b: end,
            z: [lo, hi],
            slabs,
            spans,
        })
    }
}
fn sheet_plan(g: &mut Pen, set: &Set, b: &Book, m: &Meta) -> R<()> {
    let mut extent = set.extent(b).ok_or("Gründung ohne Bauteil.")?;
    let actual = extent;
    let [a, end] = set.axis(b);
    extent.push(a);
    extent.push(end);
    let size = extent.size();
    let denom = scale(size.x, 353.)?.max(scale(size.y, 169.)?);
    let factor = 1000. / denom as f64;
    let center = extent.center();
    let map = |v: Pt| {
        pos2(
            218. + ((v.x - center.x) * factor) as f32,
            135. + ((v.y - center.y) * factor) as f32,
        )
    };
    g.text(
        22.,
        43.,
        m.t(
            "Gründungsplan",
            "Pianta delle fondazioni",
            "Foundation plan",
            "Plan des fondations",
        ),
        5.25,
        NAVY,
        true,
        -1,
    );
    g.text(411., 43., format!("1:{denom}"), 3.65, GRAY, true, 1);
    for key in &set.bases {
        let d = key.resolve(b)?;
        for t in d.triangles(b)? {
            g.path(t.map(map), LIGHT, 0.)
        }
    }
    for key in &set.bases {
        let r = key.resolve(b)?;
        outline(
            g,
            &r.perimeter.iter().copied().map(map).collect::<Vec<_>>(),
            GRAY,
            0.38,
        );
        for hole in r.holes(b) {
            outline(g, &hole.map(map), GRAY, 0.38);
        }
    }
    for f in &set.items {
        let quad = f.footprint().map(map);
        g.path(quad, SOFT, 0.);
        outline(g, &quad, NAVY, 0.45);
        for p in f.parts().iter().skip(1) {
            g.line(map(p.footprint[0]), map(p.footprint[3]), 0.28, CYAN);
        }
        dash(g, map(f.a), map(f.b), GRAY);
    }
    let p = map(a);
    let q = map(end);
    dash(g, p, q, CYAN);
    for (x, dx) in [(p, (p - q).normalized()), (q, (q - p).normalized())] {
        let h = x + dx * 4.8;
        g.circle(h, 3.8, CYAN, 0.);
        g.text(h.x, h.y, "A", 3.5, WHITE, true, 0);
    }
    // Marken außerhalb enger Querschnitte mit kurzer Hinweislinie.
    let mut occupied = vec![p, q];
    for (i, item) in set.items.iter().enumerate() {
        let at = map(item.center());
        let mut v = at + vec2(9., -13.);
        for delta in [
            vec2(9., -13.),
            vec2(-9., 13.),
            vec2(-13., -18.),
            vec2(16., 13.),
            vec2(-17., -3.),
        ] {
            let n = at + delta;
            if occupied.iter().all(|other| n.distance(*other) > 10.)
                && (31.0..=401.).contains(&n.x)
                && (54.0..=225.).contains(&n.y)
            {
                v = n;
                break;
            }
        }
        let v = box2(31., 54., 401., 225.).clamp(v);
        occupied.push(v);
        g.line(at, v, 0.18, CYAN);
        index(g, i, v)
    }
    let lo = map(actual.lo);
    let hi = map(actual.hi);
    for (x, y) in [(lo.x, lo.y), (hi.x, hi.y)] {
        g.line(pos2(x, y + 1.), pos2(x, 237.), 0.12, RULE)
    }
    dimension(
        g,
        pos2(lo.x, 234.),
        pos2(hi.x, 234.),
        format!("{} m", value(m, actual.size().x, 3)),
    );
    g.text(
        22.,
        244.,
        m.t(
            "Achsen und Fundamente. Punkte A in Projektkoordinaten",
            "Assi e fondazioni. Punti A in coordinate di progetto",
            "Axes and footings. Points A in project coordinates",
            "Axes et fondations. Points A en coordonnées du projet",
        ),
        2.9,
        GRAY,
        false,
        -1,
    );
    g.text(
        411.,
        244.,
        format!(
            "({} / {})    ({} / {})",
            value(m, a.x, 3),
            value(m, a.y, 3),
            value(m, end.x, 3),
            value(m, end.y, 3)
        ),
        3.,
        NAVY,
        false,
        1,
    );
    Ok(())
}
fn section(
    g: &mut Pen,
    cut: Section,
    m: &Meta,
    rect: Rect,
    heading: &str,
    secondary: bool,
) -> R<()> {
    let length = cut.a.dist(cut.b);
    if length < EPS {
        return Err("Die Schnittlinie ist zu kurz.".into());
    }
    let [lo, hi] = cut.z;
    let denom = scale(length, (rect.width() - 13.) as f64)?
        .max(scale(hi - lo, (rect.height() - 35.) as f64)?);
    let k = 1000. / denom as f64;
    g.text(
        rect.min.x,
        rect.min.y + 2.,
        heading,
        if secondary { 4.15 } else { 5.25 },
        NAVY,
        true,
        -1,
    );
    g.text(
        rect.max.x,
        rect.min.y + 2.,
        format!("1:{denom}"),
        3.4,
        GRAY,
        true,
        1,
    );
    if cut.slabs.is_empty() && cut.spans.is_empty() {
        g.text(
            rect.center().x,
            rect.center().y,
            m.t(
                "Kein Bauteil im Schnitt",
                "Sezione vuota",
                "Empty section",
                "Coupe vide",
            ),
            3.5,
            GRAY,
            false,
            0,
        );
        return Ok(());
    }
    let x = |d: f64| rect.center().x + ((d - 0.5 * length) * k) as f32;
    let y = |z: f64| rect.center().y + ((0.5 * (lo + hi) - z) * k) as f32;
    for &(a, b, bottom, top) in &cut.slabs {
        let r = box2(x(a), y(top), x(b), y(bottom));
        g.fill(r, 0xd4e0e5);
        g.border(r, GRAY, 0.28);
    }
    let mut positions = vec![];
    for (n, s) in cut.spans {
        let bottom = s.z0 - s.depth;
        let r = box2(x(s.x0), y(s.z0), x(s.x1), y(bottom));
        hatch(g, r);
        let cx = r.center().x;
        let px = cx.clamp(rect.left() + 12., rect.right() - 12.);
        let at = pos2(px, r.bottom() + 8.);
        let len = r.width();
        if positions
            .iter()
            .all(|q: &Pos2| (at.x - q.x).abs() > 21. || (at.y - q.y).abs() > 9.)
        {
            positions.push(at);
            g.line(r.center_bottom(), at - vec2(0., 2.8), 0.18, CYAN);
            g.text(at.x, at.y, depth(m, bottom), 3.1, CYAN, true, 0);
            if secondary && len > 13. {
                g.text(
                    cx,
                    r.top() - 7.,
                    value(m, s.x1 - s.x0, 3),
                    2.95,
                    NAVY,
                    true,
                    0,
                );
                g.line(
                    pos2(r.left(), r.top() - 4.),
                    pos2(r.right(), r.top() - 4.),
                    0.14,
                    RULE,
                );
            } else if !secondary {
                index(g, n, pos2(px, r.top() - 12.))
            }
        }
    }
    Ok(())
}
impl Set {
    pub(crate) fn page(&self, b: &Book, m: &Meta, n: usize) -> R<Page> {
        if self.is_empty() {
            return Err("Zuerst eine Gründung im Projekt anlegen.".into());
        }
        self.validate(b)?;
        let mut g = Pen::default();
        g.border(box2(12., 12., 582., 408.), NAVY, 0.34);
        g.fill(box2(20., 19., 23., 29.), CYAN);
        g.text(27., 24., "KIONOV.plan", 6., NAVY, true, -1);
        g.field(91., 24., &m.project, 6.1, 233., true);
        g.text(
            411.,
            24.,
            m.t("Gründung", "Fondazioni", "Foundations", "Fondations"),
            5.4,
            CYAN,
            true,
            1,
        );
        g.line(pos2(422., 12.), pos2(422., 408.), 0.23, RULE);
        horizontal(&mut g, 34., 12., 582.);
        sheet_plan(&mut g, self, b, m)?;
        horizontal(&mut g, 251., 12., 422.);
        let section_a = self.section_data(b, self.axis(b))?;
        section(
            &mut g,
            section_a,
            m,
            box2(22., 261., 411., 370.),
            m.t("Schnitt A–A", "Sezione A–A", "Section A–A", "Coupe A–A"),
            false,
        )?;
        let pages = self.items.len().max(1).div_ceil(10);
        if n >= pages {
            return Err("Blatt fehlt.".into());
        }
        g.field(432., 24., &m.code, 5., 78., true);
        g.text(
            571.,
            24.,
            format!("G-{:02}  /  {pages:02}", n + 1),
            4.6,
            NAVY,
            true,
            1,
        );
        g.text(
            432.,
            43.,
            m.t("Fundamente", "Fondazioni", "Footings", "Semelles"),
            5.25,
            NAVY,
            true,
            -1,
        );
        g.text(571., 43., "m³", 3.9, GRAY, false, 1);
        let mut y = 54.;
        let group: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .skip(n * 10)
            .take(10)
            .collect();
        for &(i, item) in &group {
            horizontal(&mut g, y - 3., 431., 572.);
            index(&mut g, i, pos2(437., y + 4.4));
            g.field(446., y + 1.5, &item.label, 3.8, 94., true);
            g.text(
                571.,
                y + 1.5,
                value(m, item.volume(), 4),
                3.6,
                NAVY,
                true,
                1,
            );
            let z = item.top(b)?;
            let dims = format!(
                "{} × {} m       {} / {}",
                value(m, item.length(), 3),
                value(m, item.width, 3),
                depth(m, z),
                depth(m, z - item.lowest())
            );
            g.text(446., y + 7.5, dims, 3.05, GRAY, false, -1);
            y += 16.;
        }
        let y = y.max(134.);
        horizontal(&mut g, y + 1., 431., 572.);
        let rows = [
            (
                m.t(
                    "Fundamente gesamt",
                    "Totale fondazioni",
                    "All footings",
                    "Total semelles",
                ),
                self.total(),
            ),
            (
                m.t("Bodenplatten", "Platee", "Base slabs", "Radiers"),
                self.plates(b)?,
            ),
            (
                m.t(
                    "Beton gesamt",
                    "Calcestruzzo totale",
                    "Total concrete",
                    "Total béton",
                ),
                self.plates(b)? + self.total(),
            ),
        ];
        for (n, (s, q)) in rows.into_iter().enumerate() {
            let c = if n == 2 { CYAN } else { NAVY };
            let y = y + 8. + 8. * n as f32;
            g.text(432., y, s, 3.55, c, n == 2, -1);
            g.text(
                571.,
                y,
                format!("{} m³", value(m, q, 4)),
                3.55,
                c,
                n == 2,
                1,
            );
        }
        g.text(
            432.,
            y + 34.,
            m.t(
                "Länge × Breite und OK / tiefste UK in m",
                "Lunghezza × larghezza e quote sup. / inf. in m",
                "Length × width and top / lowest bottom in m",
                "Longueur × largeur, niveaux sup. / inf. en m",
            ),
            3.05,
            GRAY,
            false,
            -1,
        );
        if let Some(&(i, f)) = group.iter().max_by_key(|(_, q)| q.steps.len()) {
            let u = f.tangent();
            let a = f.a - u * 0.22;
            let end = f.b + u * 0.22;
            let top = f.top(b)?;
            let spans = f.spans(top, a, end).into_iter().map(|s| (i, s)).collect();
            let detail = Section {
                a,
                b: end,
                z: [top - f.lowest(), top],
                slabs: vec![],
                spans,
            };
            let name = format!(
                "{} {:02}",
                m.t(
                    "Längsschnitt",
                    "Sezione longitudinale",
                    "Long section",
                    "Coupe longitudinale"
                ),
                i + 1
            );
            horizontal(&mut g, 251., 422., 582.);
            section(&mut g, detail, m, box2(432., 261., 571., 344.), &name, true)?;
            g.text(
                432.,
                356.,
                format!("A   {} / {}", value(m, f.a.x, 3), value(m, f.a.y, 3)),
                3.05,
                GRAY,
                false,
                -1,
            );
            g.text(
                571.,
                356.,
                format!("B   {} / {}", value(m, f.b.x, 3), value(m, f.b.y, 3)),
                3.05,
                GRAY,
                false,
                1,
            );
            g.text(
                432.,
                364.,
                format!(
                    "{}   {} m",
                    m.t("Oberkante", "Quota superiore", "Top", "Niveau supérieur"),
                    depth(m, top)
                ),
                3.15,
                CYAN,
                true,
                -1,
            );
        }
        horizontal(&mut g, 378., 12., 582.);
        g.text(
            22.,
            388.,
            m.t(
                "Entwurf · Geometrie und Mengen",
                "Progetto · Geometria e quantità",
                "Draft · Geometry and quantities",
                "Étude · Géométrie et quantités",
            ),
            4.3,
            NAVY,
            true,
            -1,
        );
        g.text(
            22.,
            398.,
            m.t(
                "Keine Bemessung. Baugrund, Tragfähigkeit und Bewehrung fachlich prüfen.",
                "Senza dimensionamento. Verificare terreno, portanza e armatura.",
                "No structural design checks. Verify ground, bearing capacity and reinforcement.",
                "Sans dimensionnement. Vérifier le terrain, la portance et les armatures.",
            ),
            3.3,
            GRAY,
            false,
            -1,
        );
        g.text(
            411.,
            388.,
            format!("A2   ·   {} × {} mm", 594, 420),
            3.55,
            NAVY,
            true,
            1,
        );
        g.text(
            411.,
            398.,
            m.t(
                "Druckgröße 100 %",
                "Stampa al 100 %",
                "Print at 100 %",
                "Imprimer à 100 %",
            ),
            3.3,
            GRAY,
            false,
            1,
        );
        g.field(432., 388., &m.author, 4., 72., true);
        g.text(
            571.,
            388.,
            format!("Rev. {}", m.revision),
            3.75,
            NAVY,
            true,
            1,
        );
        g.text(432., 398., &m.date, 3.6, GRAY, false, -1);
        g.text(
            571.,
            398.,
            format!("{} / {}", n + 1, pages),
            3.6,
            GRAY,
            false,
            1,
        );
        if !box2(0., 0., 594., 420.).contains_rect(g.bounds()) {
            return Err("Inhalt außerhalb des Gründungsblatts.".into());
        }
        Ok(Page {
            w: 594.,
            h: 420.,
            d: g,
        })
    }
    pub fn pdf(&self, b: &Book, m: &Meta) -> R<Vec<u8>> {
        let count = self.items.len().max(1).div_ceil(10);
        document(
            (0..count)
                .map(|i| self.page(b, m, i))
                .collect::<R<Vec<_>>>()?,
        )
    }
}
