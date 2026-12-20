use super::*;
#[test]
fn hanghaus_rohr_laibung_ohne_achstreffer() -> Result<(), String> {
    let mut p = Plan::new(&Context::default());
    p.kitchen_wall_case()?;
    let old = p.book.network.clone();
    let tap = old
        .points
        .values()
        .find(|n| n.s == Water && n.role == Tap)
        .unwrap();
    // Linke Laibung 10 mm neben der Achse, aber innerhalb von R 12,5 mm.
    let mut w = crate::kern::opening(&p.doc, 9, tap.p + Pt::new(0., 0.21), Kind::Window, 0.40)?;
    w.sill = 0.35;
    w.height = 0.7;
    assert!(!p.execute(&[crate::kern::Op::Add { item: w.clone() }]));
    assert!(
        p.notice.as_ref().unwrap().0.contains("Rohrhülle"),
        "{:?}",
        p.notice
    );
    assert_eq!(p.book.network, old);
    let g = &mut p.book.network;
    for l in g.links.values_mut().filter(|l| old.points[&l.a].s == Water) {
        l.size = [16., 16.];
    }
    assert!(
        p.execute(&[crate::kern::Op::Add { item: w }]),
        "{:?}",
        p.notice
    );
    Ok(())
}
#[test]
fn hanghaus_rohr_schraeg_geschlossen() {
    let b = Book::default();
    let mut g = Network::default();
    let a = g.add(Drain, 1, Source, 0, &b, Pt::new(0., 0.), 0.);
    let t = g.add(Drain, 1, Tap, 0, &b, Pt::new(3., 4.), 1.);
    g.connect(a, t, &b).unwrap();
    let mut volume = 0.;
    let mut n = 0;
    g.pipe_faces(&b, None, 0., None, |[(p, z), (q, h), (r, k)], _| {
        n += 1;
        volume += (p.x * (q.y * k - h * r.y) - p.y * (q.x * k - h * r.x)
            + z * (q.x * r.y - q.y * r.x))
            / 6.;
        for (v, w) in [(p, z), (q, h), (r, k)] {
            let d = (3. * v.x + 4. * v.y + w) / 26.;
            assert!(d.abs() < 1e-8 || (d - 1.).abs() < 1e-8);
            let radius = v.dist(Pt::new(3. * d, 4. * d)).hypot(w - d);
            assert!(radius < 1e-8 || (radius - 0.05).abs() < 1e-8);
        }
    });
    let expected = 26_f64.sqrt() * 8. * 0.05_f64.powi(2) * (std::f64::consts::TAU / 16.).sin();
    assert_eq!(n, 64);
    assert!((volume - expected).abs() < 1e-9);
}
#[test]
fn hanghaus_rohr_diagonal_und_kappe() {
    let rect = [[1., 1.], [2., 2.]];
    assert!(overlaps_opening([0., 0.], [2., 2.], rect, [25.; 2]));
    assert!(!overlaps_opening([0., 0.], [0.99, 0.99], rect, [100.; 2]));
    assert!(overlaps_opening([2., 0.99], [0., 0.99], rect, [25.; 2]));
    assert!(!overlaps_opening([2., 0.99], [0., 0.99], rect, [16.; 2]));
}
