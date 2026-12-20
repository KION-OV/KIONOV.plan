use super::*;
fn near(x: f64, y: f64) {
    assert!((x - y).abs() < 2e-8, "{x} != {y}")
}
fn rect(
    x: f64,
    y: f64,
    w: f64,
    d: f64,
    fun: impl Fn(f64, f64) -> f64,
    turn: bool,
) -> [Triangle; 2] {
    let [a, b, c, e] =
        [[x, y], [x + w, y], [x + w, y + d], [x, y + d]].map(|[a, b]| [a, b, fun(a, b)]);
    if turn {
        [[b, a, e], [e, c, b]]
    } else {
        [[a, b, c], [a, c, e]]
    }
}
fn surface(x: f64, y: f64, w: f64, d: f64, fun: impl Fn(f64, f64) -> f64, turn: bool) -> Surface {
    Surface::from_triangles(&rect(x, y, w, d, fun, turn)).unwrap()
}
fn real() -> Surface {
    surface(0., 0., 12., 8., |x, _| 127.5 + x * 0.25, false)
}
#[test]
fn keil_mit_gegensinniger_diagonale_und_umgekehrter_reihenfolge() {
    let g = real();
    let p = surface(0., 0., 12., 8., |_, _| 129., true);
    let job = Earthwork::compare(&g, &p).unwrap();
    let b = job.totals;
    near(b.common, 96.);
    near(b.cut_area, 48.);
    near(b.fill_area, 48.);
    near(b.min_rise, -1.5);
    near(b.max_rise, 1.5);
    near(b.cut, 36.);
    near(b.fill, 36.);
    near(b.surplus, 0.);
    for part in job.pieces {
        assert_eq!(part.rim.len(), 3);
        for v in part.rim {
            near(v.before, 127.5 + v.at.x * 0.25);
            near(v.after, 129.);
            match part.kind {
                Kind::Cut => assert!(v.at.x >= 6. - 1e-8),
                Kind::Fill => assert!(v.at.x <= 6. + 1e-8),
                Kind::Same => panic!(),
            }
        }
    }
    let c = Earthwork::compare(&p, &g).unwrap().totals;
    near(c.cut, b.fill);
    near(c.fill, b.cut)
}
#[test]
fn planares_gefaelle_unabhaengig_von_dreiecksteilung() {
    let g = real();
    let job = g.grade(Point::new(1., 5.), 128.3, 0.2, -0.05).unwrap();
    near(job.height(Point::new(4., 1.)).unwrap(), 129.1);
    assert!(job.height(Point::new(-1., 1.)).is_none());
    let p = surface(0., 0., 12., 8., |x, y| 128.35 + x * 0.2 - y * 0.05, true);
    let b = Earthwork::compare(&job, &p).unwrap().totals;
    near(b.fill, 0.);
    near(b.cut, 0.);
    near(b.same_area, 96.);
    near(b.surplus, 0.)
}
#[test]
fn teilueberdeckung_ohne_extrapolation_an_raendern() {
    let g = real();
    let p = surface(8., -3., 8., 9., |_, _| 129., true);
    let b = Earthwork::compare(&g, &p).unwrap().totals;
    near(b.common, 24.);
    near(b.outside_before, 72.);
    near(b.outside_after, 48.);
    near(b.cut_area, 24.);
    near(b.cut, 24.);
    near(b.fill, 0.);
    near(b.surplus, 24.);
    for x in [12., 12.001, 15.] {
        let p = surface(x, 0., 20., 20., |_, _| 129., true);
        assert_eq!(Earthwork::compare(&g, &p).unwrap_err(), Fault::Coverage);
    }
}
#[test]
fn hoehenlinien_duplikat_auf_gemeinsamer_kante_und_extrempunkt() {
    let a = surface(0., 0., 2., 2., |x, y| x - y, false);
    let q = a.contours(1., 0.).unwrap();
    assert_eq!(q.len(), 3);
    assert_eq!(q[1].height, 0.);
    near(q[1].a.dist(q[1].b), 8f64.sqrt());
    for c in q {
        near(c.a.x - c.a.y, c.height);
        near(c.b.x - c.b.y, c.height)
    }
    let flat = surface(0., 0., 2., 2., |_, _| 109., true);
    assert!(flat.contours(0.5, 0.).unwrap().is_empty());
    assert_eq!(flat.contours(0., 0.).unwrap_err(), Fault::Level);
    assert_eq!(flat.contours(0.5, f64::INFINITY).unwrap_err(), Fault::Level);
}
#[test]
fn schnittstuecke_behalten_vorzeichen_und_hoehen_bei_rotation() {
    let g = rect(0., 0., 12., 8., |x, _| 127.5 + x * 0.25, false);
    let p = rect(-2., -3., 21., 17., |x, y| 127. + 0.5 * x - 0.125 * y, true);
    for k in 0..64 {
        let trans = |v: [Triangle; 2]| {
            v.map(|a| {
                a.map(|[x, y, z]| {
                    let q = Point::new(x, y).rotate(k as f64 * 0.112) + Point::new(-417.36, 725.99);
                    [q.x, q.y, z]
                })
            })
        };
        let a = Surface::from_triangles(&trans(g)).unwrap();
        let b = Surface::from_triangles(&trans(p)).unwrap();
        let job = Earthwork::compare(&a, &b).unwrap();
        near(job.totals.common, 96.);
        near(job.totals.cut_area, 32.);
        near(job.totals.fill_area, 64.);
        near(job.totals.cut, 52. / 3.);
        near(job.totals.surplus, -48.);
        for u in job.pieces {
            for v in u.rim {
                near(v.before, a.height(v.at).unwrap());
                near(v.after, b.height(v.at).unwrap());
                match u.kind {
                    Kind::Cut => assert!(v.rise() < 1e-8),
                    Kind::Fill => assert!(v.rise() > -1e-8),
                    Kind::Same => panic!(),
                }
            }
        }
    }
}
#[test]
fn topologie_und_ungueltige_abstaende_werden_abgewiesen() {
    let mut rows = rect(0., 0., 12., 8., |x, _| x, false);
    assert_eq!(Surface::from_triangles(&[]).unwrap_err(), Fault::Empty);
    assert_eq!(
        Surface::from_triangles(&vec![rows[0]; 32769]).unwrap_err(),
        Fault::Budget
    );
    assert_eq!(
        Surface::from_triangles(&[rows[0], rows[0]]).unwrap_err(),
        Fault::Overlap(0, 1)
    );
    rows[1][1][2] += 0.01;
    assert_eq!(
        Surface::from_triangles(&rows).unwrap_err(),
        Fault::Conflict(0, 1)
    );
    rows[0][1] = rows[0][0];
    assert_eq!(
        Surface::from_triangles(&rows).unwrap_err(),
        Fault::Sliver(0)
    );
    rows[0][1][0] = f64::NAN;
    assert_eq!(Surface::from_triangles(&rows).unwrap_err(), Fault::Value);
}
