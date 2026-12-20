use super::*;
use std::f64::consts::FRAC_PI_2;
fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn near(x: f64, y: f64) {
    assert!((x - y).abs() < 2e-8 * y.abs().max(1.), "{x:.14} vs {y:.14}")
}
fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    Path::polygon(&[p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)]).unwrap()
}
fn pull(height: f64) -> Form {
    Form {
        base: -0.6,
        motion: Motion::Extrude {
            height,
            offset: p(0., 0.),
        },
    }
}
fn spin(angle: f64) -> Form {
    Form {
        base: 2.,
        motion: Motion::Revolve {
            axis: p(11., -2.),
            inner: 1.,
            start: 0.31,
            angle,
        },
    }
}
fn run(dx: f64) -> Form {
    Form {
        base: 0.7,
        motion: Motion::Sweep { offset: dx },
    }
}
fn rail() -> Path {
    let mut l = Path::new(p(0., 0.));
    l.edges = vec![
        Edge::line(p(3., 0.)),
        Edge::arc(p(3. + 2f64.sqrt(), 2. - 2f64.sqrt()), p(5., 2.)),
        Edge::line(p(5., 6.)),
    ];
    l
}
fn square() -> Profile {
    Profile::new(rect(2., 2., 0.4, 0.6))
}
fn arch() -> Profile {
    let mut a = Path::new(p(0., 0.));
    a.edges = vec![
        Edge::line(p(6., 0.)),
        Edge::line(p(6., 5.)),
        Edge::line(p(4., 5.)),
        Edge::arc(p(3., 6.), p(2., 5.)),
        Edge::line(p(0., 5.)),
        Edge::cubic(p(0.5, 4.), p(0.5, 1.), p(0., 0.)),
    ];
    let mut profile = Profile::new(a);
    profile.holes.push(Path::circle(p(4., 2.), 0.65).unwrap());
    profile
}
#[test]
fn prism_keeps_circular_void_and_orthogonal_height() {
    let mut f = Profile::new(rect(-3., -4., 6., 5.));
    f.holes.push(Path::circle(p(1., -2.), 0.65).unwrap());
    let mut form = pull(0.8);
    form.motion = Motion::Extrude {
        height: 0.8,
        offset: p(1.2, 0.6),
    };
    let solid = GeometryKernel::construct(&f, form, None).unwrap();
    let q = solid.quantities;
    near(q.gross, 24.);
    near(q.deduction, PI * 0.65f64.powi(2) * 0.8);
    near(q.volume, q.gross - q.deduction);
    near(q.travel, (1.2f64 * 1.2 + 0.6 * 0.6 + 0.8 * 0.8).sqrt());
    near(q.effective_length, 0.8);
    let sec = solid.horizontal(-0.2).unwrap();
    assert_eq!(sec[0].holes.len(), 1);
    near(sec[0].measure().unwrap().rings[1].center.x, 1.6);
    assert!(!sec[0].contains(p(1.6, -1.7)).unwrap());
    near(solid.horizontal_area(0.3).unwrap(), 0.);
    let exact = q.volume;
    let rough = solid.skin(0.02, 20000).unwrap();
    assert!(rough.closed());
    let fine = solid.skin(0.00005, 20000).unwrap();
    assert!(fine.closed());
    assert!(fine.faces.len() > rough.faces.len());
    assert!((exact - fine.signed_volume()).abs() < 0.00025);
    assert!(fine.signed_volume() < rough.signed_volume());
    near(exact, solid.quantities.volume);
}
#[test]
fn arc_and_cubic_are_cut_analytically() {
    let f = arch();
    let a = f.spans_at(5.5).unwrap();
    assert_eq!(a.len(), 1);
    near(a[0][0], 3. - 0.75f64.sqrt());
    near(a[0][1], 3. + 0.75f64.sqrt());
    assert!(f.spans_at(6.).unwrap().is_empty());
    let b = f.spans_at(2.5).unwrap();
    assert_eq!(b.len(), 2);
    near(b[0][0], 0.375);
    near(b[0][1], 4. - (0.65f64.powi(2) - 0.25).sqrt());
    let c = f.spans_at(2.65).unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(f.spans_at(2.65 - 1e-9).unwrap().len(), 2);
    assert_eq!(f.spans_at(2.65 + 1e-9).unwrap().len(), 1);
    let s = GeometryKernel::construct(&f, spin(-1.75 * PI), None).unwrap();
    let plane = s.horizontal(5.5).unwrap();
    assert_eq!(plane.len(), 2);
    let total = b
        .iter()
        .map(|[a, x]| 1.75 * PI * 0.5 * ((x + 1.).powi(2) - (a + 1.).powi(2)))
        .sum::<f64>();
    near(s.horizontal_area(5.5).unwrap(), total);
    let net = s.quantities.volume;
    let skin = s.skin(0.003, 100000).unwrap();
    assert!(skin.closed());
    assert!((skin.signed_volume() / net - 1.).abs() < 0.001);
}
#[test]
fn right_and_left_ring_share_exact_seam_and_common_volume() {
    let f = square();
    for a in [TAU, -TAU, FRAC_PI_2, -FRAC_PI_2, PI, PI * 1.5, -PI * 1.9] {
        let s = GeometryKernel::construct(&f, spin(a), None).unwrap();
        near(s.quantities.volume, a.abs() * 1.2 * 0.24);
        near(s.horizontal_area(2.3).unwrap(), a.abs() * 1.2 * 0.4);
        near(s.quantities.travel, a.abs());
        near(s.quantities.height, 0.6);
        let skin = s.skin(0.00005, 40000).unwrap();
        assert!(skin.closed());
        assert!((skin.signed_volume() / s.quantities.volume - 1.).abs() < 0.0001);
        if a.abs() == TAU {
            assert_eq!(s.frame(0.).unwrap(), s.frame(1.).unwrap());
            assert!(skin.faces.iter().all(|f| f.side == Side::Outer));
            assert_eq!(s.horizontal(2.4).unwrap()[0].holes.len(), 1)
        } else {
            assert_eq!(skin.faces.iter().filter(|f| f.side == Side::End).count(), 2)
        }
    }
}
#[test]
fn eccentric_opening_uses_its_own_first_moment() {
    let mut f = Profile::new(rect(15., 10., 4., 3.));
    f.holes
        .push(Path::circle(p(18., 12.), 0.3).unwrap().reversed());
    for form in [spin(PI), spin(-PI), spin(TAU)] {
        let s = GeometryKernel::construct(&f, form, None).unwrap();
        let q = s.quantities;
        let angle = if s.periodic() { TAU } else { PI };
        near(q.gross, angle * 3. * 12.);
        near(q.deduction, angle * 4. * PI * 0.09);
        near(q.volume, q.gross - q.deduction);
        let m = s.skin(0.001, 300000).unwrap();
        assert!(m.faces.iter().any(|f| f.side == Side::Inner(0)));
        assert!(m.closed());
    }
}
#[test]
fn guided_profile_tracks_bend_and_signed_radius() {
    let f = square();
    for sign in [1., -1.] {
        let l = rail().transform(|q| p(q.x, sign * q.y));
        for d in [0., 0.4, -0.6] {
            let s = GeometryKernel::construct(&f, run(d), Some(&l)).unwrap();
            let len = 7. + PI;
            near(s.quantities.travel, len);
            near(s.quantities.effective_length, len + sign * d * FRAC_PI_2);
            near(s.quantities.volume, 0.24 * (len + sign * d * FRAC_PI_2));
            near(
                s.horizontal_area(1.1).unwrap(),
                0.4 * (len + sign * d * FRAC_PI_2),
            );
            let end = s.frame(1.).unwrap().place(p(2.2, 2.6));
            near(end[0], 5. + sign * d);
            near(end[1], 6. * sign);
            near(end[2], 0.7);
            let m = s.skin(0.0004, 10000).unwrap();
            assert!(m.closed());
            assert!((m.signed_volume() / s.quantities.volume - 1.).abs() < 0.0002);
        }
    }
}
#[test]
fn curved_rail_refuses_non_tangent_cusps_and_overshoot() {
    let f = square();
    let g = rail();
    let result =
        |motion, guide: Option<&Path>| GeometryKernel::construct(&f, motion, guide).err().unwrap();
    assert_eq!(result(run(-1.95), Some(&g)), Error::InsideBend(1));
    assert_eq!(result(run(0.), None), Error::MissingRail);
    assert_eq!(result(pull(1.), Some(&g)), Error::ExtraRail);
    let mut path = g.clone();
    path.edges[1] = Edge::line(p(5., 2.));
    assert_eq!(result(run(0.), Some(&path)), Error::Corner(1));
    let mut path = g.clone();
    path.edges[0] = Edge::cubic(p(1., 0.), p(2., 0.), p(3., 0.));
    assert_eq!(result(run(0.), Some(&path)), Error::CurvedRail(0));
    assert_eq!(
        result(run(0.), Some(&rect(0., 0., 1., 1.))),
        Error::ClosedRail
    );
    let mut crossed = Path::new(p(0., 0.));
    crossed.edges = vec![
        Edge::line(p(4., 0.)),
        Edge::arc(p(5., 1.), p(4., 2.)),
        Edge::line(p(2., 2.)),
        Edge::arc(p(1., 1.), p(2., 0.)),
    ];
    assert!(matches!(
        result(run(0.), Some(&crossed)),
        Error::Crossing(_) | Error::Profile(_)
    ));
}
#[test]
fn invalid_axes_inputs_and_budgets_are_never_silently_adjusted() {
    let f = square();
    let s = GeometryKernel::construct(&f, pull(2.), None).unwrap();
    for form in [
        spin(0.),
        spin(TAU + 1e-8),
        spin(0.00000012),
        spin(-TAU + 1e-9),
        spin(f64::NAN),
        pull(-0.2),
        pull(0.),
        pull(1e9),
    ] {
        assert!(GeometryKernel::construct(&f, form, None).is_err())
    }
    for d in [0., -1., f64::NAN] {
        let mut e = spin(1.);
        if let Motion::Revolve { inner, .. } = &mut e.motion {
            *inner = d
        }
        assert!(matches!(
            GeometryKernel::construct(&f, e, None),
            Err(Error::Axis)
        ))
    }
    assert!(matches!(s.skin(0.02, 10), Err(Error::Limit)));
    assert!(matches!(s.skin(0., 2000), Err(Error::Parameters)));
    assert!(
        s.frame(-0.02).is_err()
            && s.frame(1.01).is_err()
            && s.frame(f64::NAN).is_err()
            && s.horizontal(f64::NAN).is_err()
    );
}
#[test]
fn collinear_vertices_and_holes_stay_watertight() {
    let mut f = Profile::new(rect(30000., -70000., 4., 5.).reversed());
    f.outside.split(0, 0.5).unwrap();
    f.outside.split(2, 0.2).unwrap();
    for x in [30001., 30002., 30003.] {
        f.holes.push(rect(x, -69999., 0.4, 0.4))
    }
    let s = GeometryKernel::construct(&f, pull(0.3), None).unwrap();
    let skin = s.skin(0.01, 1000).unwrap();
    near(skin.signed_volume(), (20. - 0.48) * 0.3);
    near(skin.area(), 2. * (20. - 0.48) + (18. + 4.8) * 0.3);
    assert!(skin.closed());
    let mut broken = skin.clone();
    broken.faces[3].nodes.swap(0, 1);
    assert!(!broken.closed());
}
#[test]
fn three_form_serialization_and_shared_sense() {
    let original = square();
    for motion in [pull(0.38), spin(-3.2), run(0.105)] {
        let b = serde_json::to_string(&motion).unwrap();
        let parsed: Form = serde_json::from_str(&b).unwrap();
        assert_eq!(parsed, motion);
        let path = rail();
        let l = if matches!(motion.motion, Motion::Sweep { .. }) {
            Some(&path)
        } else {
            None
        };
        let first = GeometryKernel::construct(&original, motion, l).unwrap();
        let r = Profile::new(original.outside.reversed());
        let second = GeometryKernel::construct(&r, motion, l).unwrap();
        near(first.quantities.volume, second.quantities.volume);
        near(
            first.skin(0.001, 10000).unwrap().signed_volume(),
            second.skin(0.001, 10000).unwrap().signed_volume(),
        );
    }
}
