use super::*;
fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn near(x: f64, y: f64) {
    assert!((x - y).abs() < 2e-8, "{x} ≠ {y}")
}
fn rect() -> Profile {
    let mut g = Profile::new(Path::polygon(&[p(0., 0.), p(6., 0.), p(6., 4.), p(0., 4.)]).unwrap());
    g.holes.push(Path::circle(p(2., 2.), 0.5).unwrap());
    g
}
#[test]
fn beide_richtungen_alle_ecken_und_innenring() {
    let mut profile = rect();
    for _ in 0..2 {
        let before = profile.measure().unwrap();
        for i in 0..4 {
            let (r, fillet) = profile.rounded(Index::new(0, i), 0.28).unwrap();
            let q = r.outside.curve(i + 1).unwrap();
            assert!(r.outside.closed());
            assert_eq!(r.holes, profile.holes);
            let prev = r.outside.curve(i).unwrap();
            let next = r.outside.curve((i + 2) % 5).unwrap();
            near(
                prev.derivative(1.)
                    .unit()
                    .unwrap()
                    .dot(q.derivative(0.).unit().unwrap()),
                1.,
            );
            near(
                next.derivative(0.)
                    .unit()
                    .unwrap()
                    .dot(q.derivative(1.).unit().unwrap()),
                1.,
            );
            near(fillet.setback, 0.28);
            near(q.circle().unwrap().radius, 0.28);
            let after = r.measure().unwrap();
            near(after.area, before.area - 0.28 * 0.28 * (1. - PI / 4.));
            near(after.length, before.length - 0.28 * (2. - PI / 2.));
        }
        profile.outside = profile.outside.reversed();
    }
    let mut h = rect();
    h.holes[0] = Path::polygon(&[p(1., 1.), p(3., 1.), p(3., 3.), p(1., 3.)])
        .unwrap()
        .reversed();
    let (r, _) = h.rounded(Index::new(1, 3), 0.3).unwrap();
    near(r.measure().unwrap().area, 20. + 0.09 * (1. - PI / 4.))
}
#[test]
fn radius_gehrung_ueber_schraege_und_weit_entfernte_punkte() {
    for x in [0., 1.29, -2.36] {
        for k in -17..=17 {
            if k == 0 {
                continue;
            }
            let t = k as f64 * PI / 18.;
            let a = p(20073., -41716.);
            let b = a + Point::polar(x) * 5.;
            let c = b + Point::polar(x + t) * 5.;
            let q = Fillet::new(a, b, c, 0.25).unwrap();
            near(q.turn, t);
            near(q.setback, 0.25 * (t / 2.).tan().abs());
            near(q.first.dist(q.center), 0.25);
            near(q.last.dist(q.center), 0.25);
            near((q.first - q.center).dot(b - a), 0.);
            near((q.last - q.center).dot(c - b), 0.)
        }
    }
}
#[test]
fn unloesbare_ecke_bleibt_unveraendert() {
    let f = rect();
    let mut path = f.outside.clone();
    for radius in [f64::NAN, -1., 0., 4., 5., 1e12] {
        assert!(path.fillet(0, radius).is_err());
        assert_eq!(path, f.outside)
    }
    assert!(f.rounded(Index::new(1, 1), 0.1).is_err());
    assert!(f.rounded(Index::new(0, 0), 3.99).is_ok());
    assert!(Fillet::new(p(1., 1.), p(2., 2.), p(3., 3.), 0.1).is_err());
    let mut open = Path::new(p(0., 0.));
    open.edges.push(Edge::line(p(4., 0.)));
    open.edges.push(Edge::line(p(4., 2.)));
    assert!(open.fillet(1, 0.5).is_err());
    open.fillet(0, 0.5).unwrap();
    assert!(!open.closed())
}
#[test]
fn spiegelung_wendet_bogen_und_flaechensinn_exakt() {
    let mut g = rect();
    g.outside.edges[0] = Edge::Cubic {
        first: p(0., -1.),
        last: p(6., -1.),
        end: p(6., 0.),
    };
    let before = g.measure().unwrap();
    for bearing in [-1.4, 0., 0.23, 1.3, 1.7, PI] {
        let change = Change::Reflect {
            through: p(0.7, 1.4),
            bearing,
        };
        let turned = change.profile(&g).unwrap();
        let aft = turned.measure().unwrap();
        near(aft.area, before.area);
        near(aft.length, before.length);
        near(aft.center.dist(change.apply(before.center)), 0.);
        for (a, b) in before.rings.iter().zip(&aft.rings) {
            near(a.signed_area, -b.signed_area)
        }
        let again = change.profile(&turned).unwrap();
        for (a, b) in again.rings().zip(g.rings()) {
            for i in 0..a.edges.len() {
                for j in 0..40 {
                    let f = j as f64 / 39.;
                    near(
                        a.curve(i).unwrap().at(f).dist(b.curve(i).unwrap().at(f)),
                        0.,
                    )
                }
            }
        }
    }
}
#[test]
fn streckfenster_bewegt_die_eingeschlossenen_punkte_einmal() {
    let g = rect();
    let change = Change::Stretch {
        a: p(6.5, 4.4),
        b: p(5., -1.),
        delta: p(1., 0.25),
    };
    let r = change.profile(&g).unwrap();
    near(r.measure().unwrap().area, g.measure().unwrap().area + 4.);
    assert_eq!(r.holes, g.holes);
    assert_eq!(r.outside.edges[0].end(), p(7., 0.25));
    assert_eq!(r.outside.edges[1].end(), p(7., 4.25));
    let spin = Change::Rotate {
        center: p(1., 2.),
        angle: 0.73,
    };
    near(
        spin.profile(&r).unwrap().measure().unwrap().area,
        r.measure().unwrap().area,
    );
    assert!(Change::Stretch {
        a: p(6., 5.),
        b: p(5., -1.),
        delta: p(-6., 0.)
    }
    .profile(&g)
    .is_err())
}
