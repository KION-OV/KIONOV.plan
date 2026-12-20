//! Zwei orthogonale Schnitte durch die gespeicherten Wand- und Öffnungsgeometrien.
use super::*;
use crate::querschnitt::Axis;
#[derive(Clone, Copy)]
struct Patch {
    r: Rect,
    s: Stage,
}
fn minus(a: Rect, b: Rect) -> Vec<Rect> {
    let q = a.intersect(b);
    if !q.is_positive() {
        return vec![a];
    }
    let r = |l, t, x, y| Rect::from_min_max(pos2(l, t), pos2(x, y));
    [
        r(a.left(), a.top(), q.left(), a.bottom()),
        r(q.right(), a.top(), a.right(), a.bottom()),
        r(q.left(), a.top(), q.right(), q.top()),
        r(q.left(), q.bottom(), q.right(), a.bottom()),
    ]
    .into_iter()
    .filter(|v| v.is_positive())
    .collect()
}
fn difference(mut original: Vec<Rect>, other: &[Rect]) -> Vec<Rect> {
    for &r in other {
        original = original.into_iter().flat_map(|x| minus(x, r)).collect();
    }
    original
}
pub(super) fn paper_scale(bounds: Rect) -> (f32, u32) {
    let needed = (bounds.width() / 0.38).max(bounds.height() / 0.225);
    let n = [100, 200, 500, 1000, 2000, 5000]
        .into_iter()
        .find(|&n| n as f32 >= needed)
        .unwrap_or_else(|| needed.ceil() as u32);
    (10000. / n as f32, n)
}
impl Stage {
    pub(super) fn ink(self) -> &'static str {
        match self {
            Removed => "#ffd000",
            Added => "#cf1e25",
            _ => "#1c1c1c",
        }
    }
    pub(super) fn legend(self) -> &'static str {
        match self {
            Stock => "Bestandsreferenz · Genehmigungsstand separat prüfen",
            Final => "Endstand · nach Ausführung der geplanten Änderungen",
            _ => "Schwarz = bleibt    /    Gelb = Abbruch    /    Rot = Neubau",
        }
    }
}
impl Report {
    pub(super) fn axes(&self, b: &Book) -> [Axis; 2] {
        let mut bounds = Rect::NOTHING;
        for r in &self.rows {
            for p in [r.item.a, r.item.b] {
                bounds.extend_with(pos2(p.x as f32, p.y as f32))
            }
        }
        if !bounds.is_finite() {
            bounds = Rect::from_min_size(Pos2::ZERO, vec2(1., 1.))
        }
        let c = bounds.center();
        let m = Pt::new(c.x as f64, c.y as f64);
        let size = bounds.size().length() as f64 + 1.;
        let a = b.section.filter(|a| a.valid()).unwrap_or(Axis {
            a: m - Pt::new(0., size),
            b: m + Pt::new(0., size),
        });
        let n = Pt::new(a.b.y - a.a.y, a.a.x - a.b.x) * (size / a.a.dist(a.b));
        let mid = self
            .rows
            .iter()
            .find(|r| r.stage == Removed && r.item.kind == Kind::Wall)
            .map_or(m, |r| (r.item.a + r.item.b) * 0.5);
        [
            a,
            Axis {
                a: mid - n,
                b: mid + n,
            },
        ]
    }
    fn material(&self, axis: Axis, current: bool) -> Vec<Rect> {
        let mut out = vec![];

        let mut holes = BTreeMap::<(usize, u32), Vec<&Item>>::new();
        let selected = |r: &&Row| {
            !r.cut
                && if current {
                    r.stage == Added || r.stage == Stock && r.reason == "bleibt"
                } else {
                    r.stage == Stock
                }
        };
        for r in self
            .rows
            .iter()
            .filter(selected)
            .filter(|r| r.item.kind.is_opening())
        {
            holes.entry((r.ix, r.host)).or_default().push(&r.item);
        }
        for r in self
            .rows
            .iter()
            .filter(selected)
            .filter(|r| r.item.kind == Kind::Wall)
        {
            let w = &r.item;
            let z = if current {
                self.elevations[r.ix].1
            } else {
                self.elevations[r.ix].0
            };
            let half = Pt::new(w.a.y - w.b.y, w.b.x - w.a.x) * (w.thick * 0.5 / width(w));
            let rect = |a: f64, b: f64, s: f64, h: f64| {
                Rect::from_min_max(
                    pos2(a as f32, (-z - s - h) as f32),
                    pos2(b as f32, (-z - s) as f32),
                )
            };
            let spans = |i: &Item| {
                crate::platte::strecken(
                    &[i.a - half, i.b - half, i.b + half, i.a + half],
                    axis.a,
                    axis.b,
                )
            };
            let mut voids = vec![];
            for i in holes.get(&(r.ix, w.id)).into_iter().flatten() {
                for (a, b) in spans(i) {
                    voids.push(rect(a, b, i.sill, i.height));
                }
            }
            for (a, b) in spans(w) {
                out.extend(difference(vec![rect(a, b, 0., w.height)], &voids));
            }
        }
        out
    }
    fn section(&self, axis: Axis, stage: Stage) -> (Rect, Vec<Patch>) {
        let old = self.material(axis, false);
        let end = self.material(axis, true);
        let bounds = old
            .iter()
            .chain(&end)
            .fold(Rect::NOTHING, |b, &r| b.union(r));
        let mut patches = vec![];
        let mut add = |vec: Vec<Rect>, s| patches.extend(vec.into_iter().map(|r| Patch { r, s }));
        if stage == Final {
            add(end, Stock)
        } else {
            add(old.clone(), Stock);
            if stage != Stock {
                if stage != Added {
                    add(difference(old.clone(), &end), Removed)
                }
                if stage != Removed {
                    add(difference(end, &old), Added)
                }
            }
        }
        (bounds, patches)
    }
    pub(super) fn paint_cut(&self, ui: &mut Ui, stage: Stage, h: f32, axis: Axis) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let p = ui.painter_at(r);
        let (b, parts) = self.section(axis, stage);
        if b.is_finite() {
            let scale = ((r.width() - 36.) / b.width()).min((h - 58.) / b.height());
            for patch in parts {
                let q = Rect::from_center_size(
                    r.center() + (patch.r.center() - b.center()) * scale,
                    patch.r.size() * scale,
                );
                p.rect_filled(q, 0., patch.s.color());
            }
        }
        p.text(
            r.left_bottom(),
            Align2::LEFT_BOTTOM,
            "Wandschnitt · ohne Decken, Dach und Gelände",
            FontId::proportional(13.),
            INK,
        );
    }
    pub(super) fn section_files(&self, b: &Book) -> ausgabe::Files {
        let mut files = vec![];
        for (axis, name) in self.axes(b).into_iter().zip(["A-A", "B-B"]) {
            for stage in [Stock, Compare, Final] {
                let (bounds, parts) = self.section(axis, stage);
                let (scale, n) = paper_scale(bounds);
                let mut svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="420mm" height="297mm" viewBox="0 0 4200 2970"><rect width="100%" height="100%" fill="white"/><g font-family="sans-serif" fill="black"><text x="160" y="160" font-size="68">KIONOV.plan   /   Wandschnitt {name}   /   {}   /   1:{n}</text><text x="160" y="260" font-size="38">Achse ({:.2}, {:.2}) bis ({:.2}, {:.2}) m · nur geschnittene Wände und Öffnungen</text><text x="160" y="2820" font-size="42">{} · Entwurf</text></g>"#,
                    stage.title(),
                    axis.a.x,
                    axis.a.y,
                    axis.b.x,
                    axis.b.y,
                    stage.legend()
                );
                for patch in parts {
                    let p = pos2(2100., 1485.) + (patch.r.min - bounds.center()) * scale;
                    let _ = write!(
                        svg,
                        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#,
                        p.x,
                        p.y,
                        patch.r.width() * scale,
                        patch.r.height() * scale,
                        patch.s.ink()
                    );
                }
                svg.push_str("</svg>");
                files.push((
                    format!("Schnitt-{name}-{}.svg", stage.title()),
                    svg.into_bytes(),
                ));
            }
        }
        files
    }
}
#[test]
fn schnitt_hat_teilflaechen() {
    let a = Rect::from_min_size(Pos2::ZERO, vec2(3., 3.));
    let b = Rect::from_min_size(pos2(1., 1.), vec2(1., 1.));
    assert_eq!(minus(a, b).iter().map(Rect::area).sum::<f32>(), 8.);
}
