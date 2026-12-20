use super::*;
#[test]
fn originalprofil_ohne_hilfskanten() {
    let mut deck = rectangle(18., 1., 10., 7.);
    deck.holes.push(rectangle(19., 5., 1.35, 2.4).outside);
    let obj = solid(&deck, -0.26, 0.26);
    let q = GeometryKernel::prism_boundary(obj).unwrap();
    close(q.volume, 66.76 * 0.26);
    assert!(q.closed());
    close(q.horizontal(-0.15).unwrap().area, 66.76);
    assert_eq!(q.edges.len(), 24);
    let mut bad = deck;
    bad.holes.push(Path::circle(p(21., 2.), 0.1).unwrap());
    assert_eq!(
        GeometryKernel::prism_boundary(solid(&bad, 0., 0.26)),
        Err(Error::Curved)
    );
}
#[test]
fn senkrechter_schnitt_entlang_der_schachtneigung() {
    let slab = rectangle(18., 1., 10., 7.);
    let tool = rectangle(21., 2.8, 1.2, 0.8);
    let offset = p(1.2, 0.5);
    for (z, h) in [(-0.26, 0.26), (3.11, 0.22)] {
        let a = solid(&slab, z, h);
        let b = make(&tool, -0.6, 4.53, offset.x, offset.y);
        let origin = p(21.6, 3.2);
        let cut = inspect(a, b, Intersection, 0.96 * h);
        let body = inspect(a, b, Difference, 69.04 * h);
        let s = cut.vertical(origin, offset).unwrap();
        let v = body.vertical(origin, offset).unwrap();
        close(s.area, h * 1.3);
        close(v.area, h * (10. * 1.3 / 1.2 - 1.3));
        assert_eq!(v.rings.len(), 2);
        assert_eq!(s.rings[0].points.len(), 4);
        for q in &s.rings[0].points {
            let center = (q.y + 0.6) / 4.53 * 1.3;
            close((q.x - center).abs(), 0.65);
        }
        let r = body.vertical(origin, -offset).unwrap();
        close(r.area, v.area);
        assert!(body.vertical(origin, p(0., 0.)).is_err());
    }
}

// Unabhängige Flächenrechnung für zwei konvexe Vierecke in einer horizontalen Ebene.
// Jede Schnittkante wird über zwei skalare Vorzeichenänderungen gefunden.
fn common(mut poly: Vec<Point>, other: &[Point]) -> f64 {
    for i in 0..other.len() {
        if poly.is_empty() {
            return 0.;
        }
        let a = other[i];
        let edge = other[(i + 1) % other.len()] - a;
        let inside = |x: Point| edge.cross(x - a);
        let mut last = *poly.last().unwrap();
        let mut next = vec![];
        for p in poly {
            let (before, after) = (inside(last), inside(p));
            if before * after < 0. {
                next.push(last.lerp(p, before / (before - after)))
            }
            if after >= 0. {
                next.push(p)
            }
            last = p;
        }
        poly = next
    }
    poly.windows(2)
        .map(|p| (p[0] - poly[0]).cross(p[1] - poly[0]))
        .sum::<f64>()
        * 0.5
}
fn shifted(q: Operand<'_>, at: f64) -> Vec<Point> {
    let Motion::Extrude { height, offset } = q.form.motion else {
        unreachable!()
    };
    q.drawing
        .outside
        .edges
        .iter()
        .map(|e| e.end() + offset * ((at - q.form.base) / height))
        .collect()
}
#[test]
fn gegeneinander_geneigte_wuerfel() {
    let mut state = 1_000_123_456u64;
    let mut random = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(17);
        (state >> 12) as f64 / 4503599627370496.
    };
    for k in 0..96 {
        let angle = random() * 2.;
        let angle2 = random() * 2.;
        let delta = p(random() * 4. - 2., random() * 4. - 2.);
        let first = rectangle(-2., -1., 4., 2.).transform(|pt| pt.rotate(angle));
        let second = rectangle(-1.5, -1.5, 3., 3.).transform(|pt| pt.rotate(angle2) + delta);
        let a = make(&first, 0., 1., random() - 0.5, random() - 0.5);
        let b = make(&second, -0.5, 2., random() * 6. - 3., random() * 6. - 3.);
        let mut edges = None;
        for (u, v) in [(a, b), (b, a)] {
            let overlap = GeometryKernel::combine(u, v, Intersection)
                .unwrap_or_else(|e| panic!("Fall {k} {e:?} {u:?} {v:?}"));
            assert!(overlap.closed());
            if let Some((vol, area)) = edges {
                close(overlap.volume, vol);
                close(overlap.area, area)
            }
            edges = Some((overlap.volume, overlap.area));
            let (av, bv) = if u.form.base == 0. {
                (8., 18.)
            } else {
                (18., 8.)
            };
            let merged = inspect(u, v, Union, 26. - overlap.volume);
            let d = inspect(u, v, Difference, av - overlap.volume);
            for z in [0.013, 0.12, 0.29, 0.5, 0.76, 0.94, 0.992] {
                let exact = common(shifted(a, z), &shifted(b, z));
                close(overlap.horizontal(z).unwrap().area, exact);
                close(
                    d.horizontal(z).unwrap().area,
                    if bv == 18. { 8. - exact } else { 9. - exact },
                );
                close(merged.horizontal(z).unwrap().area, 17. - exact);
            }
        }
    }
}
#[test]
fn nichtkonvexes_profil_mit_innenhof_und_mehreren_materialinseln() {
    let mut u = Profile::new(
        Path::polygon(&[
            p(0., 0.),
            p(9., 0.),
            p(9., 8.),
            p(6., 8.),
            p(6., 3.),
            p(3., 3.),
            p(3., 8.),
            p(0., 8.),
        ])
        .unwrap(),
    );
    u.holes.push(rectangle(1., 1., 1., 1.).outside);
    let r = rectangle(-1., 4., 12., 1.);
    let a = solid(&u, -0.25, 0.25);
    let b = solid(&r, -1., 2.);
    let d = inspect(a, b, Difference, 12.5);
    assert_eq!(d.shells, 3);
    let plan = d.horizontal(-0.2).unwrap();
    close(plan.area, 50.);
    assert_eq!(plan.rings.len(), 4);
    let q = inspect(a, b, Intersection, 1.5);
    assert_eq!(q.shells, 2);
    close(q.horizontal(-0.21).unwrap().area, 6.);
    inspect(a, b, Union, 36.5);
}
#[test]
fn schachtverschiebung_erhaelt_alle_randverweise() {
    let mut keys: Option<BTreeMap<EdgeKey, Position>> = None;
    let mut val: Option<f64> = None;
    for dx in [0., 0.00001, 0.005, 0.35] {
        let slab = rectangle(0., 0., 10., 7.);
        let shaft = rectangle(1. + dx, 1.75, 2., 3.);
        let q = inspect(
            solid(&slab, 2., 0.4),
            make(&shaft, -1., 6., 1., 1.),
            Difference,
            25.6,
        );
        let map = q
            .edges
            .iter()
            .map(|s| (s.key, s.start))
            .collect::<BTreeMap<_, _>>();
        if let Some(old) = keys {
            for (key, pt) in old {
                let new = map[&key];
                let shift = if key.pair.iter().any(|id| id.tool) {
                    dx - val.unwrap()
                } else {
                    0.
                };
                for k in 0..3 {
                    close(new[k] - pt[k], if k == 0 { shift } else { 0. })
                }
            }
        }
        keys = Some(map);
        val = Some(dx);
    }
}
#[test]
fn schneiden_auch_bei_splitterflaechen_quer_zur_ebene() {
    for d in [0.000002, 0.00009, 0.15, 0.5] {
        let a = rectangle(0., 0., 2., 3.);
        let b = rectangle(2. - d, -1., 2., 5.);
        let exact = 0.5 * d * 3.;
        let (a, b) = (solid(&a, 0., 1.), make(&b, 0., 1., d, 0.));
        inspect(a, b, Intersection, exact);
        inspect(a, b, Difference, 6. - exact);
        inspect(a, b, Union, 16. - exact);
    }
}

use crate::Path;
use Operation::*;
fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn rectangle(x: f64, y: f64, w: f64, h: f64) -> Profile {
    Profile::new(Path::polygon(&[p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)]).unwrap())
}
fn make(d: &Profile, base: f64, height: f64, x: f64, y: f64) -> Operand<'_> {
    Operand {
        drawing: d,
        form: Form {
            base,
            motion: Motion::Extrude {
                height,
                offset: p(x, y),
            },
        },
    }
}
fn solid(d: &Profile, z: f64, h: f64) -> Operand<'_> {
    make(d, z, h, 0., 0.)
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-8 * b.abs().max(1.), "{a:?} / {b:?}");
}
fn inspect(a: Operand<'_>, b: Operand<'_>, op: Operation, volume: f64) -> Boundary {
    let q = GeometryKernel::combine(a, b, op)
        .unwrap_or_else(|e| panic!("{op:?} {e:?}, expected {volume}, {a:?} {b:?}"));
    assert!(q.closed());
    assert_eq!(q.empty(), volume == 0.);
    close(q.volume, volume);
    let mut keys = BTreeSet::new();
    for e in &q.edges {
        assert_ne!(e.key.pair[0], e.key.pair[1]);
        assert_ne!(e.start, e.end);
        assert!(keys.insert(e.key));
    }
    q
}
#[test]
fn schraeger_schacht_durch_zwei_geschossdecken() {
    let base = rectangle(-2., -3., 8., 9.);
    let tool = rectangle(-1., 1., 1.4, 1.8);
    let s = make(&tool, -1., 7., 1.4, -0.7);
    let mut keys = None;
    for (z, h) in [(-0.2, 0.2), (3.1, 0.33)] {
        let slab = solid(&base, z, h);
        let q = inspect(slab, s, Difference, (72. - 2.52) * h);
        assert_eq!(q.shells, 1);
        assert_eq!(q.edges.len(), 24);
        close(
            q.area,
            2. * (72. - 2.52) + 34. * h + 2. * h * (1.4 * 1.01_f64.sqrt() + 1.8 * 1.04_f64.sqrt()),
        );
        let refs = q.edges.iter().map(|e| e.key).collect::<Vec<_>>();
        if let Some(old) = keys {
            assert_eq!(refs, old)
        }
        keys = Some(refs);
        for i in 0..=20 {
            let height = z + i as f64 / 20. * h;
            let q = q.horizontal(height).unwrap();
            close(q.area, 72. - 2.52);
            close(q.perimeter, 34. + 6.4);
            assert_eq!(q.rings.len(), 2);
            let r = &q.rings[1];
            close(r.signed_area, -2.52);
            assert_eq!(r.points.len(), 4);
            close(
                r.points.iter().map(|p| p.x).fold(f64::INFINITY, f64::min),
                -1. + 0.2 * (height + 1.),
            );
        }
        let piece = inspect(slab, s, Intersection, 2.52 * h);
        assert_eq!(piece.edges.len(), 12);
        inspect(slab, s, Union, 72. * h + 2.52 * (7. - h));
    }
}
#[test]
fn voll_deckung_und_verschiedene_hoehen() {
    let square = rectangle(0., 0., 2., 2.);
    let a = solid(&square, 0., 1.);
    for op in [Difference, Union, Intersection] {
        let identical = inspect(a, a, op, if op == Difference { 0. } else { 4. });
        assert!(identical.faces.iter().all(|f| !f.source.tool));
        assert_eq!(identical.edges.len(), if op == Difference { 0 } else { 12 });
        for d in [0.000002, 0.0001, 0.2, 0.5, 0.99999, 1., 1.01] {
            let b = solid(&square, d, 1.);
            let common = 4. * (1. - d).max(0.);
            let v = match op {
                Difference => 4. - common,
                Intersection => common,
                Union => 8. - common,
            };
            let r = inspect(a, b, op, v);
            let rev = inspect(b, a, op, v);
            close(r.area, rev.area);
        }
    }
}
#[test]
fn beruehrungen_sind_kein_material() {
    let a = rectangle(0., 0., 2., 2.);
    for (x, y, z, joined) in [
        (2., 0., 0., true),
        (2., 0.4, 0., true),
        (0., 0., 1., true),
        (0.5, 1.5, 1., true),
        (2., 2., 0., false),
        (2., 0., 1., false),
        (2., 2., 1., false),
        (2.05, 2., 0., false),
    ] {
        let b = rectangle(x, y, 2., 2.);
        let (a, b) = (solid(&a, 0., 1.), solid(&b, z, 1.));
        inspect(a, b, Intersection, 0.);
        let outside = inspect(a, b, Difference, 4.);
        close(outside.area, 16.);
        let together = inspect(a, b, Union, 8.);
        assert_eq!(together.shells, if joined { 1 } else { 2 }, "{x} {y} {z}");
        if !joined {
            close(together.area, 32.)
        }
    }
}
#[test]
fn rechtecke_mit_und_ohne_loch() {
    let mut a = rectangle(-5., -4., 10., 8.);
    let b = rectangle(-3., -1., 4., 3.);
    let mut c = rectangle(-1., -2., 4., 3.);
    a.holes.push(b.outside.reversed());
    c.outside = c.outside.reversed();
    let a = solid(&a, 0., 1.);
    let c = solid(&c, 0., 1.);
    for (op, vol) in [(Difference, 60.), (Union, 72.), (Intersection, 8.)] {
        let result = inspect(a, c, op, vol);
        for z in [0., 0.1, 0.5, 1.] {
            close(result.horizontal(z).unwrap().area, vol)
        }
    }
    let b = solid(&b, 0., 1.);
    let all = inspect(a, b, Union, 80.);
    assert_eq!(all.shells, 1);
    let q = all.horizontal(0.5).unwrap();
    close(q.perimeter, 36.);
    assert_eq!(q.rings.len(), 1);
    assert_eq!(q.rings[0].points.len(), 4)
}
#[test]
fn allseitig_abgeschlossener_hohlraum() {
    let outer = rectangle(0., 0., 4., 4.);
    let inner = rectangle(1., 1., 1., 1.);
    let q = inspect(
        solid(&outer, 0., 4.),
        solid(&inner, 1., 1.),
        Difference,
        63.,
    );
    assert_eq!(q.shells, 2);
    close(q.area, 102.);
    for (z, v) in [
        (0.01, 16.),
        (1., 15.),
        (1.9, 15.),
        (2., 16.),
        (3., 16.),
        (4., 16.),
        (4.01, 0.),
    ] {
        close(q.horizontal(z).unwrap().area, v);
    }
}
#[test]
fn hohes_rechtsmass_haelt_kleinen_versatz() {
    for z in [0., 800000., -600000.] {
        let a = rectangle(z, z, 4., 4.);
        let b = rectangle(z + 0.00002, z, 4., 4.);
        let result = inspect(
            solid(&a, z, 0.24),
            solid(&b, z, 0.24),
            Difference,
            0.00002 * 4. * 0.24,
        );
        close(result.horizontal(z + 0.11).unwrap().area, 0.00002 * 4.);
    }
}
#[test]
fn nicht_geradkantige_formen_werden_nie_still_polygonisiert() {
    let a = rectangle(0., 0., 3., 5.);
    let b = Profile::new(Path::circle(p(1., 1.), 0.4).unwrap());
    assert_eq!(
        GeometryKernel::combine(solid(&a, 0., 2.), solid(&b, 0., 4.), Difference),
        Err(Error::Curved)
    );
    let mut q = solid(&a, 0., 2.);
    q.form.motion = Motion::Sweep { offset: 0. };
    assert_eq!(
        GeometryKernel::combine(q, solid(&a, 0., 2.), Union),
        Err(Error::Motion)
    );
    assert!(GeometryKernel::combine(solid(&a, 0., 2.), solid(&a, f64::NAN, 1.), Union).is_err());
}
