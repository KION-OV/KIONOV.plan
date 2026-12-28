//! Projizierte Kanten und Flächen aus beiden Teilmodellen.
use super::*;
#[derive(PartialEq)]
pub(super) struct Outline {
    pub ix: usize,
    pub label: String,
    z: f64,
    thickness: f64,
    pub area: f64,
    lines: Vec<Vec<Pt>>,
    stair: bool,
}
fn rect((a, b): (Pt, Pt)) -> Vec<Pt> {
    vec![a, Pt::new(b.x, a.y), b, Pt::new(a.x, b.y), a]
}
fn ring(p: &[Pt]) -> Vec<Pt> {
    p.iter().chain(p.first()).copied().collect()
}
fn collect(b: &Book) -> BTreeMap<String, Outline> {
    let mut out = BTreeMap::new();
    if let Some(h) = &b.house {
        for (ix, f) in h.levels.iter().enumerate() {
            let mut lines = vec![ring(&f.plate.outline)];
            let mut area = crate::platte::flaeche(&f.plate.outline);
            for v in h.stairs.iter().filter(|v| v.lower + 1 == ix) {
                lines.push(rect(v.hole()));
                area -= v.area();
            }
            out.insert(
                format!("Platte/{}", b.identity.part("storey", ix)),
                Outline {
                    ix,
                    label: "Geschossplatte".into(),
                    z: h.z(ix),
                    thickness: f.plate.slab,
                    area,
                    lines,
                    stair: false,
                },
            );
            if ix + 1 == h.levels.len() {
                out.insert(
                    "Dachplatte".into(),
                    Outline {
                        ix,
                        label: "Dachplatte".into(),
                        z: h.z(ix) + f.clear,
                        thickness: h.roof.slab,
                        // BIM-24: ohne die Öffnungen der Dacheinbauten.
                        area: crate::platte::flaeche(&h.roof.outline) - crate::dacheinbau::platte::abzug(b),
                        lines: std::iter::once(ring(&h.roof.outline))
                            .chain(crate::dacheinbau::platte::ringe(b).iter().map(|r| ring(r)))
                            .collect(),
                        stair: false,
                    },
                );
            }
        }
        for v in &h.stairs {
            let ix = v.lower;
            let mut lines = vec![rect(v.bounds())];
            let side = v.perp() * (v.width * 0.5);
            for j in 1..v.rises.saturating_sub(1) {
                lines.push(vec![v.at(j) - side, v.at(j) + side]);
            }
            let u = v.end - v.axis() * 0.32;
            lines.extend([
                vec![v.start, v.end],
                vec![u + side * 0.45, v.end, u - side * 0.45],
            ]);
            let mut key = format!("Treppe/{}", b.identity.part("storey", ix));
            if v.nr > 0 {
                key += &format!("/{}", v.nr); // BIM-27
            }
            out.insert(
                key,
                Outline {
                    ix,
                    label: format!("{} · Projektion", v.kennung().wort()),
                    z: h.z(ix),
                    thickness: v.height(h),
                    area: v.width * v.start.dist(v.end),
                    lines,
                    stair: true,
                },
            );
        }
    }
    for v in &b.volumes.bodies {
        let mut lines = vec![ring(&v.ring)];
        lines.extend(v.cuts.iter().map(|c| rect((c.lo, c.hi))));
        out.insert(
            v.id.clone(),
            Outline {
                ix: v.ix(b).unwrap_or(0),
                label: v.label.clone(),
                z: v.z(b),
                thickness: v.depth,
                area: crate::baukoerper::dach::brutto(b, v) - crate::baukoerper::dach::abzug(b, v), // BIM-13
                lines,
                stair: false,
            },
        );
    }
    for v in &b.volumes.footings.items {
        if let (Ok(base), Ok(z)) = (v.base.resolve(b), v.top(b)) {
            out.insert(
                v.id.clone(),
                Outline {
                    ix: base.level,
                    label: v.label.clone(),
                    z,
                    thickness: v.depth,
                    area: v.width * v.length(),
                    lines: vec![ring(&v.footprint())],
                    stair: false,
                },
            );
        }
    }
    out
}
impl Report {
    pub(super) fn with_outlines(mut self, a: &Book, b: &Book) -> Self {
        let mut target = collect(b);
        for (key, v) in collect(a) {
            if target.get(&key) == Some(&v) {
                target.remove(&key);
                self.edges.push((Stock, v))
            } else {
                self.edges.push((Removed, v))
            }
        }
        self.edges.extend(target.into_values().map(|v| (Added, v)));
        self
    }
    pub(super) fn area_csv(&self, b: &Book) -> String {
        let mut csv = String::from("\u{feff}Phase;Ebene;Bauteil;Hoehe_m;Flaeche_m2\r\n");
        for (stage, v) in &self.edges {
            let _ = writeln!(
                csv,
                "{};{};{};{:.3};{:.3}",
                if *stage == Stock {
                    "Bleibt"
                } else {
                    stage.title()
                },
                crate::kosten::quote(&b.level_name(v.ix)),
                crate::kosten::quote(&v.label),
                v.z,
                v.area
            );
        }
        csv
    }
    pub(super) fn outlines(
        &self,
        ix: usize,
        stage: Stage,
        r: Rect,
        scale: Option<f32>,
        mut emit: impl FnMut(Stage, &str, bool, Vec<Pos2>),
    ) {
        let b = self.bounds(ix);
        if !b.is_finite() {
            return;
        }
        let s = scale
            .unwrap_or_else(|| (r.width() / (b.width() + 1.)).min(r.height() / (b.height() + 1.)));
        for (st, v) in &self.edges {
            if v.ix != ix
                || match stage {
                    Stock => *st == Added,
                    Final => *st == Removed,
                    Compare => false,
                    _ => *st != Stock && *st != stage,
                }
            {
                continue;
            }
            let ink = if matches!(stage, Stock | Final) {
                Stock
            } else {
                *st
            };
            for line in &v.lines {
                emit(
                    ink,
                    &v.label,
                    v.stair,
                    line.iter()
                        .map(|p| r.center() + (pos2(p.x as f32, p.y as f32) - b.center()) * s)
                        .collect(),
                );
            }
        }
    }
}
