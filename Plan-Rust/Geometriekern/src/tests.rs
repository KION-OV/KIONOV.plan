use super::*;
fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn near(x: f64, y: f64, e: f64) {
    assert!((x - y).abs() <= e, "{x:.14} vs {y:.14} at {e}")
}
fn rect(x: f64, y: f64, a: f64, b: f64) -> Path {
    Path::polygon(&[p(x, y), p(x + a, y), p(x + a, y + b), p(x, y + b)]).unwrap()
}
fn house() -> Profile {
    let mut path = Path::new(p(0., 0.));
    path.edges = vec![
        Edge::line(p(6., 0.)),
        Edge::line(p(6., 2.)),
        Edge::arc(p(7., 3.), p(6., 4.)),
        Edge::line(p(6., 5.)),
        Edge::line(p(4., 5.)),
        Edge::cubic(p(10. / 3., 6.), p(8. / 3., 6.), p(2., 5.)),
        Edge::line(p(2., 4.4)),
        Edge::line(p(1., 4.4)),
        Edge::line(p(1., 5.)),
        Edge::line(p(0., 5.)),
        Edge::line(p(0., 0.)),
    ];
    Profile {
        outside: path,
        holes: vec![Path::circle(p(2., 2.), 0.65).unwrap()],
    }
}
#[test]
fn nische_kreisbogen_bezier_und_schacht_analytisch() {
    let q = house();
    let s = q.measure().unwrap();
    let g = 30.4 + PI * 0.5;
    let h = 0.65 * 0.65 * PI;
    near(s.gross, g, 1e-12);
    near(s.deductions, h, 1e-12);
    near(s.area, g - h, 1e-12);
    near(
        s.center.x,
        (90. + 3. * PI + 2. / 3. + 3. - 0.9 - 2. * h) / (g - h),
        1e-12,
    );
    near(
        s.center.y,
        (75. + 1.5 * PI + 5.3 - 2.82 - 2. * h) / (g - h),
        1e-12,
    );
    near(
        s.length,
        19.2 + 2.3 * PI + 13f64.sqrt() / 2. + (2. / 3.) * 1.5f64.asinh(),
        1e-9,
    );
    near(s.bounds.hi.x, 7., 1e-14);
    near(s.bounds.hi.y, 5.75, 1e-14);
    let mut rev = q.clone();
    rev.outside = q.outside.reversed();
    near(rev.measure().unwrap().area, s.area, 1e-12);
    rev.holes[0] = q.holes[0].reversed();
    assert!(rev.measure().unwrap().center.dist(s.center) < 1e-11);
}
#[test]
fn gleiche_flaeche_bei_verschiedenen_anzeigegenauigkeiten() {
    let q = house();
    let m = q.measure().unwrap();
    let mut count = 0;
    for eps in [0.2, 0.01, 0.001, 0.00005, 0.000001] {
        let lines = q.outside.polyline(eps, 1_000_000).unwrap();
        assert_eq!(lines.first(), lines.last());
        assert!(lines.len() > count);
        count = lines.len();
        assert_eq!(m, q.measure().unwrap());
    }
    assert!(q.outside.polyline(1e-7, 40).is_err());
    let json = serde_json::to_string(&q).unwrap();
    assert_eq!(q, serde_json::from_str::<Profile>(&json).unwrap());
}
#[test]
fn bogen_vor_und_zurueck_grosse_und_kleine_sweepwinkel() {
    for t in [0.0001, 0.1, PI * 0.5, PI, PI * 1.8, TAU - 0.0001] {
        for sign in [-1., 1.] {
            let o = p(40., -72.);
            let f = |v: f64| o + Point::polar(0.35 + sign * t * v) * 3.;
            let c = Curve::new(f(0.), Edge::arc(f(0.33), f(1.))).unwrap();
            near(c.length(), 3. * t, 1e-6);
            assert!(c.at(0.33).dist(f(0.33)) < 1e-7);
            assert!(c.circle().unwrap().sweep * sign > 0.);
            let (a, b) = c.split(0.5).unwrap();
            near(
                Curve::new(c.start(), a).unwrap().length()
                    + Curve::new(a.end(), b).unwrap().length(),
                c.length(),
                1e-6,
            );
            let d = Curve::new(c.end(), c.edge().reverse(c.start())).unwrap();
            near(d.length(), c.length(), 1e-6);
        }
    }
}
#[test]
fn versatz_rotation_spiegelung_massstab_und_grosse_koordinaten() {
    let orig = house();
    let s = orig.measure().unwrap();
    for i in 0..96 {
        let v = i as f64;
        let turn = v * TAU / 97.;
        let t = p(735068. + v, -521876. + v);
        let f = 0.1 + v / 6.;
        let change = |q: Point| t + p(if i % 2 == 0 { q.x } else { -q.x }, q.y).rotate(turn) * f;
        let m = orig.transform(change).measure().unwrap();
        near(m.area, s.area * f * f, 1e-7);
        near(m.length, s.length * f, 1e-8);
        assert!(m.center.dist(change(s.center)) < 1e-8)
    }
}
#[test]
fn kreisring_bleibt_rund_auch_mit_sehr_geringem_abstand() {
    let c = p(-4., 2.);
    let mut ann = Profile::new(Path::circle(c, 1.).unwrap());
    ann.holes.push(Path::circle(c, 1. - 0.000005).unwrap());
    let m = ann.measure().unwrap();
    near(m.area, PI * (1. - 0.999995_f64.powi(2)), 1e-13);
    assert!(m.center.dist(c) < 1e-8);
    ann.holes[0] = Path::circle(c, 1. - GAP * 0.45).unwrap();
    assert!(ann.measure().is_err());
}
#[test]
fn kontrollpunkt_im_feld_in_der_nische_oder_auf_dem_rand() {
    let q = house();
    for (x, y, inside) in [
        (0.8, 2., true),
        (6.75, 3., true),
        (7.000005, 3., false),
        (6.999995, 3., true),
        (3., 5.74999, true),
        (3., 5.75001, false),
        (2., 2., false),
        (1.5, 4.9, false),
        (1.5, 4.399, true),
    ] {
        assert_eq!(q.contains(p(x, y)), Ok(inside))
    }
    for a in [p(0., 0.), p(7., 3.), p(3., 5.75), p(2.65, 2.)] {
        assert!(q.contains(a).is_err())
    }
}
#[test]
fn unterteilung_aller_kanten_bewahrt_alle_masse() {
    let mut q = house();
    let s = q.measure().unwrap();
    for r in 0..2 {
        let path = q.get_mut(r).unwrap();
        for i in (0..path.edges.len()).rev() {
            path.split(i, 0.31875).unwrap()
        }
    }
    let m = q.measure().unwrap();
    near(m.area, s.area, 1e-12);
    near(m.length, s.length, 1e-9);
    assert!(m.center.dist(s.center) < 1e-12);
    for i in 0..q.outside.edges.len() {
        let c = q.outside.curve(i).unwrap();
        let k = c.at_distance(c.length_to(0.372)).unwrap();
        assert!(k.dist(c.at(0.372)) < 1e-9)
    }
}
#[test]
fn offenes_ende_ungueltiger_bogen_und_schleife_sperren_die_uebernahme() {
    let mut q = house();
    q.outside.edges.pop();
    assert_eq!(q.measure().unwrap_err().why, Problem::Open);
    let mut q = house();
    q.outside.edges[2] = Edge::arc(p(6., 3.), p(6., 4.));
    let err = q.measure().unwrap_err();
    assert_eq!(err.why, Problem::Arc);
    assert_eq!(err.at.unwrap().edge, 2);
    let path = Path::polygon(&[p(0., 0.), p(2., 2.), p(0., 2.), p(2., 0.)]).unwrap();
    assert_eq!(
        Profile::new(path).measure().unwrap_err().why,
        Problem::Crossing
    );
    let mut back = rect(0., 0., 2., 3.);
    back.edges.insert(1, Edge::line(p(1.8, 0.)));
    assert!(Profile::new(back).measure().is_err());
    let mut q = Profile::new(rect(0., 0., 5., 4.));
    q.outside.edges[0] = Edge::cubic(p(8., -6.), p(-3., -6.), p(5., 0.));
    let bad = q.measure().unwrap_err();
    assert_eq!(bad.at.unwrap(), Index::new(0, 0));
    assert_eq!(bad.other, bad.at);
}
#[test]
fn beruehrende_verschachtelte_und_aussenliegende_aussparungen() {
    let mut q = Profile::new(rect(0., 0., 5., 5.));
    q.holes.push(Path::circle(p(1.25, 1.25), 1.25).unwrap());
    assert!(q.measure().is_err());
    q.holes[0] = Path::circle(p(2., 2.), 1.).unwrap();
    q.holes.push(rect(1.9, 1.9, 0.1, 0.1));
    assert_eq!(q.measure().unwrap_err().why, Problem::Nested);
    q.holes[1] = rect(5.1, 3., 0.1, 0.1);
    assert_eq!(q.measure().unwrap_err().why, Problem::Outside);
    q.holes[1] = Path::circle(p(4., 2.), 1.).unwrap();
    assert!(q.measure().is_err());
    q.holes[1] = Path::circle(p(4., 2.), 0.99999).unwrap();
    assert!(q.measure().is_ok());
}
#[test]
fn falsche_zahlen_zu_viele_kanten_und_kleine_sehnen() {
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, LIMIT + 0.1] {
        assert!(Curve::new(p(0., 0.), Edge::line(p(x, 1.))).is_err())
    }
    assert!(Curve::new(p(0., 0.), Edge::line(p(GAP * 0.4, 0.))).is_err());
    let mut q = house();
    q.holes = vec![q.holes[0].clone(); MAX_RINGS];
    assert_eq!(q.measure().unwrap_err().why, Problem::Budget)
}
