//! Der Bodenaufbau wird über der Rohplatte am tatsächlichen Wandfuß geteilt.
use super::*;
pub(crate) mod versatz;
pub(crate) mod belag;
pub(crate) mod schwelle;
use crate::{detail::Book, gebaeude::Plate};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

/// Die Tragabsicht ist eine Vorgabe, kein statischer Nachweis.
/// Fehlende Einträge stehen für den bisherigen, angenommenen Rohdeckenanschluss.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum Foot {
    Rohdecke,
    Estrich,
    Tragabsicht,
}
impl Foot {
    pub fn label(self) -> &'static str {
        match self {
            Self::Estrich => "Estrich",
            Self::Rohdecke => "Rohdecke",
            Self::Tragabsicht => "Rohdecke · tragend geplant",
        }
    }
}

pub(crate) fn check(doc: &Doc, book: &Book) -> Result<(), String> {
    if book.feet.is_empty() {
        return Ok(());
    }
    let mut found = 0;
    for ix in 0..book.house.as_ref().map_or(1, |h| h.levels.len()) {
        let d = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        for w in &d.items {
            let Some(foot) = book.feet.get(&w.id) else {
                continue;
            };
            if w.kind != Kind::Wall {
                return Err(format!("Wandfuß #{} ohne Wand.", w.id));
            }
            found += 1;
            if *foot != Foot::Estrich {
                continue;
            }
            let h = book
                .house
                .as_ref()
                .ok_or("Estrich braucht eine Geschossplatte.")?;
            let plate = &h.levels[ix].plate;
            let u = (w.b - w.a) * (w.thick * 0.5 / w.a.dist(w.b).max(EPS));
            let n = Pt::new(-u.y, u.x);
            if plate.screed <= EPS
                || plate.top <= EPS
                || !crate::gelaende::contains_path(
                    &plate.outline,
                    &[w.a + n, w.b + n, w.b - n, w.a - n],
                )
                || h.treppen_in(ix).any(|s| crate::treppe::hits(w, s.hole()))
            {
                return Err(format!("Wand #{} braucht einen durchgehenden Estrich unter dem Wandfuß. Plattenrand, Bodenaufbau und Öffnungen prüfen.",w.id));
            }
        }
    }
    if found != book.feet.len() {
        return Err("Wandfuß ohne zugehörige Wand.".into());
    }
    Ok(())
}

pub(crate) fn set(doc: &Doc, book: &mut Book, id: u32, choice: Option<Foot>) -> Result<(), String> {
    let old = book.feet.get(&id).copied();
    if let Some(foot) = choice {
        book.feet.insert(id, foot);
    } else {
        book.feet.remove(&id);
    }
    if let Err(e) = check(doc, book) {
        if let Some(foot) = old {
            book.feet.insert(id, foot);
        } else {
            book.feet.remove(&id);
        }
        return Err(e);
    }
    Ok(())
}

type Ring = Vec<[f64; 2]>;
type Shape = Vec<Ring>;

#[derive(Default)]
pub(crate) struct Field {
    pub faces: Vec<[Pt; 3]>,
    pub sides: Vec<(Pt, Pt)>,
}
impl Field {
    fn build(shapes: Vec<Shape>) -> Option<Self> {
        let mut field = Self::default();
        for shape in shapes {
            let mut points = Vec::new();
            let mut holes = Vec::new();
            for (i, ring) in shape.into_iter().enumerate() {
                if i > 0 {
                    holes.push(points.len());
                }
                let path = ring
                    .into_iter()
                    .map(|[x, y]| Pt::new(x, y))
                    .collect::<Vec<_>>();
                field.sides.extend(edges(&path));
                points.extend(path);
            }
            let o = *points.first()?;
            let xy = points
                .iter()
                .flat_map(|p| [p.x - o.x, p.y - o.y])
                .collect::<Vec<_>>();
            for t in earcutr::earcut(&xy, &holes, 2).ok()?.chunks_exact(3) {
                let mut tri = [points[t[0]], points[t[1]], points[t[2]]];
                if signed(&tri) < 0. {
                    tri.swap(1, 2);
                }
                if flaeche(&tri) > EPS * EPS {
                    field.faces.push(tri);
                }
            }
        }
        Some(field)
    }
    pub fn area(&self) -> f64 {
        self.faces.iter().map(|face| flaeche(face)).sum()
    }
    pub fn spans(&self, a: Pt, b: Pt) -> Vec<(f64, f64)> {
        let mut all = self
            .faces
            .iter()
            .flat_map(|face| strecken(face, a, b))
            .collect::<Vec<_>>();
        all.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut result: Vec<(f64, f64)> = Vec::new();
        for (x, y) in all {
            if let Some(last) = result.last_mut() {
                if x <= last.1 + EPS {
                    last.1 = last.1.max(y);
                    continue;
                }
            }
            result.push((x, y));
        }
        result
    }
}

pub(crate) struct FootLayer {
    pub field: Field,
    pub material: &'static str,
    pub raised: bool,
    pub rank: u8,
}

type Masks = std::collections::BTreeMap<(u8, &'static str), Vec<Ring>>;

// Jede Lage ist ein senkrechtes Prisma ab Rohdecke bzw. OK Estrich.
// Kern vor Dämmung vor Putz. Gleichrangige Materialkonflikte bleiben offen.
fn partition(
    mut rest: Vec<Shape>,
    masks: Masks,
    raised: bool,
    out: &mut Vec<FootLayer>,
) -> Option<()> {
    let clip = |a: &Vec<Shape>, b: &Vec<Ring>, op| a.overlay_as::<i64>(b, op, FillRule::NonZero);
    for rank in 0..=2 {
        if rest.is_empty() {
            break;
        }
        let mut occupied = Vec::new();
        let mut conflict = Vec::new();
        let mut fields = Vec::new();
        for (&(r, material), rings) in &masks {
            if r != rank {
                continue;
            }
            let area = clip(&rest, rings, OverlayRule::Intersect);
            if area.is_empty() {
                continue;
            }
            if !occupied.is_empty() {
                conflict.extend(
                    clip(&area, &occupied, OverlayRule::Intersect)
                        .into_iter()
                        .flatten(),
                );
            }
            occupied.extend(area.iter().flatten().cloned());
            fields.push((area, material));
        }
        if occupied.is_empty() {
            continue;
        }
        rest = clip(&rest, &occupied, OverlayRule::Difference);
        if !conflict.is_empty() {
            for (area, _) in &mut fields {
                *area = clip(area, &conflict, OverlayRule::Difference);
            }
            fields.push((
                clip(&vec![occupied], &conflict, OverlayRule::Intersect),
                "Ungeklärt",
            ));
        }
        for (area, material) in fields {
            if !area.is_empty() {
                out.push(FootLayer {
                    field: Field::build(area)?,
                    material,
                    raised,
                    rank,
                });
            }
        }
    }
    Some(())
}

pub(crate) struct Layout {
    pub layers: Vec<FootLayer>,
    pub floor: Field,
    #[cfg(test)]
    pub base: Field,
    pub raised: Field,
    pub lower_edges: Option<Vec<(Pt, Pt)>>,
}

fn ring(points: &[Pt], hole: bool) -> Ring {
    let mut r = points.iter().map(|p| [p.x, p.y]).collect::<Ring>();
    if (signed(points) < 0.) != hole {
        r.reverse();
    }
    r
}

fn footprints(doc: &Doc, book: &Book, mut emit: impl FnMut([Pt; 4], bool, u8, &'static str)) {
    crate::schichten::for_each(doc, book, |wall| {
        let raised = book.feet.get(&wall.wall().id) == Some(&Foot::Estrich);
        let built = wall.build();
        // BIM-46: Eine gebogene Wand steht auf ihrem Bogen.
        let teile = crate::baukoerper::wandform::schichtung::grundriss(book, wall.wall(), wall.openings, &built.teile);
        for s in teile.unwrap_or(built.teile) {
            // Über einem Durchgang beginnt der Sturz höher. Randdämmung und
            // Sockel gehören zur Stirnseite und liegen unterhalb von OK FFB.
            if s.unten.abs() <= EPS && s.oben > EPS && !s.laibung && flaeche(&s.polygon) > EPS * EPS
            {
                use crate::schichten::Lage;
                let rank = match s.lage {
                    Lage::Kern | Lage::Massiv => 0,
                    Lage::Daemmung => 1,
                    _ => 2,
                };
                let name = built
                    .lagen
                    .iter()
                    .find(|l| l.0 == s.lage)
                    .map_or("Ungeschichtet", |l| l.1);
                emit(s.polygon, raised, rank, name);
            }
        }
    });
}

/// Nennfläche der einzelnen Wand abzüglich bodentiefer Öffnungen und ihr
/// Schnitt mit der Platte. Keine Aufteilung von Kreuzungen wie bei layout().
#[cfg(test)]
fn contact(
    wall: &crate::kern::Item,
    openings: &[[f64; 4]],
    plate: &Plate,
    hole: Option<(Pt, Pt)>,
) -> Option<(f64, f64)> {
    let (total, field) = contact_field(wall, openings, plate, hole.as_slice())?;
    Some((total, field.area().min(total)))
}

/// Schnittfläche in Modellkoordinaten, einschließlich der Öffnungsaussparungen.
pub(crate) fn contact_field(
    wall: &crate::kern::Item,
    openings: &[[f64; 4]],
    plate: &Plate,
    loecher: &[(Pt, Pt)],
) -> Option<(f64, Field)> {
    let len = wall.a.dist(wall.b);
    if len <= EPS || wall.thick <= EPS || plate.outline.len() < 3 {
        return None;
    }
    let u = (wall.b - wall.a) * (1. / len);
    let n = Pt::new(-u.y, u.x) * (wall.thick / 2.);
    let mut support = vec![ring(&plate.outline, false)];
    for &(lo, hi) in loecher {
        loch_ok(&plate.outline, lo, hi).ok()?;
        support.push(ring(&rechteck(lo, hi), true));
    }
    let mut masks = Vec::new();
    let mut total = 0.;
    let mut start = 0.;
    let mut span = |a: f64, b: f64| {
        if b - a > EPS {
            let (p, q) = (wall.a + u * a, wall.a + u * b);
            masks.push(ring(&[p + n, q + n, q - n, p - n], false));
            total += (b - a) * wall.thick;
        }
    };
    // Bereits im Wandbericht von A nach B sortiert.
    for &[a, b, sill, _] in openings {
        if sill <= EPS {
            span(start, a);
            start = b;
        }
    }
    span(start, len);
    if masks.is_empty() {
        return Some((0., Field::default()));
    }
    let clipped = vec![support].overlay_as::<i64>(&masks, OverlayRule::Intersect, FillRule::NonZero);
    let field = Field::build(clipped)?;
    (field.area() <= total + 1e-6).then_some((total, field))
}

mod achse;
pub(crate) mod auflage;
pub(crate) use achse::FootprintIndex;

pub(crate) fn layout(
    doc: &Doc,
    book: &Book,
    plate: &Plate,
    loecher: &[(Pt, Pt)],
) -> Option<Layout> {
    if plate.finish <= EPS || plate.outline.len() < 3 {
        return None;
    }
    let mut shape = vec![ring(&plate.outline, false)];
    let mut expected = flaeche(&plate.outline);
    for &(lo, hi) in loecher {
        loch_ok(&plate.outline, lo, hi).ok()?;
        shape.push(ring(
            &[lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)],
            true,
        ));
        expected -= (hi.x - lo.x) * (hi.y - lo.y);
    }
    let mut groups = [Masks::new(), Masks::new()];
    let mut masks = Vec::new();
    let mut raised_masks = Vec::new();
    footprints(doc, book, |polygon, raised, rank, name| {
        let path = ring(&polygon, false);
        groups[raised as usize]
            .entry((rank, name))
            .or_default()
            .push(path.clone());
        if raised {
            raised_masks.push(path);
        } else {
            masks.push(path);
        }
    });
    let clip = |a: &Vec<Shape>, b: &Vec<Ring>, op| a.overlay_as::<i64>(b, op, FillRule::NonZero);
    let whole = vec![shape];
    let [deep, high] = groups;
    let mut layers = Vec::new();
    let (substrate, base) = if masks.is_empty() {
        (whole, Field::default())
    } else {
        (clip(&whole, &masks, OverlayRule::Difference), {
            let area = clip(&whole, &masks, OverlayRule::Intersect);
            partition(area.clone(), deep, false, &mut layers)?;
            Field::build(area)?
        })
    };
    // Bei Kreuzungen hat der tiefere Wandfuß Vorrang. Die Oberseite des
    // Estrichs bildet die zweite Schnittebene für den Belag.
    let (floor, raised, lower_edges) = if raised_masks.is_empty() || substrate.is_empty() {
        (Field::build(substrate)?, Field::default(), None)
    } else {
        let cover = Field::build(clip(&substrate, &raised_masks, OverlayRule::Difference))?;
        let area = clip(&substrate, &raised_masks, OverlayRule::Intersect);
        partition(area.clone(), high, true, &mut layers)?;
        let foot = Field::build(area)?;
        let lower = Field::build(substrate)?;
        (cover, foot, Some(lower.sides))
    };
    let sum = floor.area() + base.area() + raised.area();
    if !sum.is_finite() || (expected - sum).abs() > 1e-7 * expected.max(1.) {
        return None;
    }
    for (up, field) in [(false, &base), (true, &raised)] {
        let area: f64 = layers
            .iter()
            .filter(|l| l.raised == up)
            .map(|l| l.field.area())
            .sum();
        if !area.is_finite() || (area - field.area()).abs() > 1e-6 * field.area().max(1.) {
            layers.retain(|l| l.raised != up);
            layers.push(FootLayer {
                field: Field {
                    faces: field.faces.clone(),
                    sides: field.sides.clone(),
                },
                material: "Ungeklärt",
                raised: up,
                rank: 0,
            });
        }
    }
    Some(Layout {
        layers,
        floor,
        #[cfg(test)]
        base,
        raised,
        lower_edges,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::Item;
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} ≠ {b}");
    }
    fn rectangle() -> Plate {
        Plate::from_outline(
            vec![
                Pt::new(0., 0.),
                Pt::new(8., 0.),
                Pt::new(8., 6.),
                Pt::new(0., 6.),
            ],
            false,
        )
    }
    fn wall() -> Item {
        Item {
            id: 1,
            kind: Kind::Wall,
            a: Pt::new(1., 3.),
            b: Pt::new(7., 3.),
            thick: 0.25,
            height: 3.,
            ..Default::default()
        }
    }
    #[test]
    fn wandfuss_ueberdeckung_mit_durchgang_und_loch() {
        let p = rectangle();
        let mut w = wall();
        let hole = Some((Pt::new(3., 2.), Pt::new(5., 4.)));
        let openings = [[0.2, 1., 0.8, 2.], [2.55, 3.45, 0., 2.1]];
        let (total, on) = contact(&w, &openings, &p, hole).unwrap();
        close(total, 1.275);
        close(on, 1.);
        std::mem::swap(&mut w.a, &mut w.b);
        close(contact(&w, &openings, &p, hole).unwrap().1, 1.);
        w.a.y = 0.;
        w.b.y = 0.;
        close(contact(&w, &openings, &p, hole).unwrap().1, 0.6375);
        w.a.y = -1.;
        w.b.y = -1.;
        close(contact(&w, &openings, &p, hole).unwrap().1, 0.);
    }
    #[test]
    fn wandfuss_konflikt_nur_im_schnittbereich() {
        let rect = |x, y| {
            ring(
                &[
                    Pt::new(x, 0.),
                    Pt::new(y, 0.),
                    Pt::new(y, 1.),
                    Pt::new(x, 1.),
                ],
                false,
            )
        };
        let masks = Masks::from([
            ((0, "Beton"), vec![rect(0., 2.)]),
            ((0, "Mauerwerk"), vec![rect(1., 3.)]),
            ((2, "Innenputz"), vec![rect(0., 4.)]),
        ]);
        let mut fields = Vec::new();
        partition(vec![vec![rect(0., 4.)]], masks, false, &mut fields).unwrap();
        assert_eq!(fields.len(), 4);
        for (i, name) in ["Beton", "Ungeklärt", "Mauerwerk", "Innenputz"]
            .iter()
            .enumerate()
        {
            let layer = fields.iter().find(|f| f.material == *name).unwrap();
            close(layer.field.area(), 1.);
            let spans = layer.field.spans(Pt::new(0., 0.5), Pt::new(4., 0.5));
            assert_eq!(spans.len(), 1);
            close(spans[0].0, i as f64);
            close(spans[0].1, i as f64 + 1.);
        }
    }

    #[test]
    fn wandfuss_tuer_fenster_und_treppenloch() {
        let p = rectangle();
        let hole = Some((Pt::new(1., 1.), Pt::new(3., 2.)));
        let mut d = Doc {
            items: vec![
                wall(),
                Item {
                    id: 2,
                    kind: Kind::Door,
                    host: 1,
                    a: Pt::new(3.55, 3.),
                    b: Pt::new(4.45, 3.),
                    thick: 0.25,
                    height: 2.1,
                    sill: 0.,
                    ..Default::default()
                },
            ],
        };
        let mut b = Book::default();
        let mut spec = crate::detail::Spec::for_wall(280.);
        spec.core = 250.;
        spec.inside = 15.;
        spec.outside = 15.;
        spec.insulation = 0.;
        spec.concrete = false;
        spec.range().unwrap();
        b.walls.insert(1, spec);
        d.items[0].thick = 0.28;
        for up in [false, true] {
            b.feet
                .insert(1, if up { Foot::Estrich } else { Foot::Tragabsicht });
            let plan = layout(&d, &b, &p, hole.as_slice()).unwrap();
            assert_eq!(plan.layers.len(), 2);
            for layer in plan.layers {
                assert_eq!(layer.raised, up);
                let width = match layer.material {
                    "Mauerwerk" => 0.25,
                    "Innenputz" => 0.03,
                    other => panic!("{other}"),
                };
                close(layer.field.area(), 5.1 * width);
                assert!(layer
                    .field
                    .spans(Pt::new(4., 0.), Pt::new(4., 6.))
                    .is_empty());
                close(
                    layer
                        .field
                        .spans(Pt::new(2., 0.), Pt::new(2., 6.))
                        .iter()
                        .map(|(a, b)| b - a)
                        .sum(),
                    width,
                );
            }
        }
        d.items[0].thick = 0.25;
        let b = Book::default();
        let m = layout(&d, &b, &p, hole.as_slice()).unwrap();
        close(m.base.area(), 5.1 * 0.25);
        close(m.floor.area(), 46. - 5.1 * 0.25);
        let cut = |x| m.base.spans(Pt::new(x, 0.), Pt::new(x, 6.));
        assert!(cut(4.).is_empty());
        let spans = cut(2.);
        assert_eq!(spans.len(), 1);
        close(spans[0].0, 2.875);
        close(spans[0].1, 3.125);
        let floor = m.floor.spans(Pt::new(2., 0.), Pt::new(2., 6.));
        assert_eq!(floor.len(), 3);
        close(floor[0].1, 1.);
        close(floor[1].0, 2.);
        d.items[1].kind = Kind::Window;
        d.items[1].sill = 0.8;
        let window = layout(&d, &b, &p, hole.as_slice()).unwrap();
        close(window.base.area(), 1.5);
        close(window.floor.area(), 44.5);
    }
    #[test]
    fn wandfuss_schraeg_und_umgekehrt() {
        let mut w = wall();
        w.a = Pt::new(2., 1.);
        w.b = Pt::new(5., 5.);
        for _ in 0..2 {
            let d = Doc {
                items: vec![w.clone()],
            };
            let m = layout(&d, &Book::default(), &rectangle(), &[]).unwrap();
            close(m.base.area(), 1.25);
            close(m.floor.area(), 46.75);
            std::mem::swap(&mut w.a, &mut w.b);
        }
    }
    #[test]
    fn wandfuss_kreuzung_einmal_abziehen() {
        let mut v = wall();
        v.id = 2;
        v.a = Pt::new(4., 1.);
        v.b = Pt::new(4., 5.);
        let d = Doc {
            items: vec![v, wall()],
        };
        let m = layout(&d, &Book::default(), &rectangle(), &[]).unwrap();
        close(m.base.area(), 2.5 - 0.25 * 0.25);
        close(m.floor.area() + m.base.area(), 48.);
        let mut b = Book::default();
        b.feet.insert(2, Foot::Estrich);
        let mixed = layout(&d, &b, &rectangle(), &[]).unwrap();
        close(mixed.floor.area(), m.floor.area());
        close(mixed.base.area(), 1.5);
        close(mixed.raised.area(), 1. - 0.25 * 0.25);
    }
}
