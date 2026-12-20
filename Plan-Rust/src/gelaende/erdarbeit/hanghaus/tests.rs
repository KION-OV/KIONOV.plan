use super::*;
#[test]
fn hanghaus_uebernahme_und_datei() {
    let (doc, book) = project().unwrap();
    let mut p = Plan::new(&Default::default());
    p.show_hill(doc, book);
    let initial = p.book.site.clone();
    let stale = panel::Trial::create(&p, 30).unwrap();
    let trial = panel::Trial::create(&p, 19).unwrap();
    trial.apply(&mut p).unwrap();
    assert_eq!(p.book.site.hill_cm(), Some(19));
    assert!(stale.apply(&mut p).is_err());
    let path = std::env::temp_dir().join(format!(
        "kionov-hang-{}-{}.kplan",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (d, b, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(p.doc, d);
    assert_eq!(b.site.hill_cm(), Some(19));
    assert_eq!(b.site.land, initial.land);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, initial);
    assert!(stale.apply(&mut p).is_err());
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.book.site, b.site);
}

#[test]
fn hanghaus_bestand_und_bauteile() {
    let (d, b) = project().unwrap();
    assert_eq!(b.house.as_ref().unwrap().levels.len(), 3);
    assert!(b
        .rooms
        .named_rooms()
        .any(|(_, _, name)| name.contains("Garage")));
    assert_eq!(
        d.items
            .iter()
            .filter(|v| v.id >= 201 && v.id <= 207)
            .count(),
        7
    );
    assert_eq!(b.site.hill_cm(), Some(0));
    let (doc, book) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
    assert_eq!(doc, d);
    assert_eq!(book.site, b.site);
    assert_eq!(book.site.hill_cm(), Some(0));
    let mut p = Plan::new(&Default::default());
    p.show_hill(doc, book);
    assert!(p.sel.is_none());
    assert!(p.perspective);
}
#[test]
fn hanghaus_kontrolle_getrennt_vom_bestand() {
    let base = survey().unwrap();
    let list = check_points(base, CHECKS).unwrap();
    assert_eq!(list.len(), 4);
    for (v, err) in list.iter().zip([-4., 3., -8., 0.]) {
        assert!(
            (v.error_mm() - err).abs() < 0.001,
            "{}: {}",
            v.id,
            v.error_mm()
        );
    }
    for bad in [
        "K;Tor;-10;-10;640",
        "K;X;450;450;640",
        "K;X;5;3;NaN",
        "K;X;5;3;640\nK;Y;5;3;639",
        "K;X;5;3;640\nK;X;6;4;640",
        "",
    ] {
        assert!(check_points(base, bad).is_err());
    }
}
#[test]
fn hanghaus_hoehen_und_mengen() {
    let (_, b) = project().unwrap();
    let s = b.site;
    let high = s.hill_variant(30).unwrap();
    high.validate().unwrap();
    assert_eq!(s.land, high.land);
    assert_eq!(high.hill_cm(), Some(30));
    let a = s.masses().unwrap();
    let b = high.masses().unwrap();
    assert!((a.common - 900.).abs() < 1e-6);
    assert!(a.fill < b.fill && a.cut > b.cut);
    let at = |s: &Site, x, y| {
        let net = s.visible_surface().unwrap();
        net.height(&net.triangulate().unwrap(), Pt::new(x, y))
            .unwrap()
    };
    for (p, z) in [
        ((-5., -10.), 640.95),
        ((-5., -2.), 640.26),
        ((9.2, 2.), 640.26),
        ((14., 8.), 640.26),
        ((14., 11.5), 640.19),
    ] {
        assert!((at(&high, p.0, p.1) - z).abs() < 1e-7);
    }
    let h = s.balance_height().unwrap();
    let best = s.hill_variant(h).unwrap().masses().unwrap();
    for cm in [h - 1, h + 1] {
        assert!(best.surplus.abs() < s.hill_variant(cm).unwrap().masses().unwrap().surplus.abs());
    }
    for cm in [-40, 0, 40] {
        let variant = s.hill_variant(cm).unwrap();
        assert!((at(&variant, 4., 0.) - variant.datum + 0.18).abs() < 1e-7);
        // Unabhängige Integration. Das Bestandsnetz ist eine geneigte
        // Ebene, daher genügt pro Zieldreieck sein Schwerpunkt.
        let net = variant.visible_surface().unwrap();
        let sum: f64 = net
            .triangulate()
            .unwrap()
            .into_iter()
            .map(|tri| {
                let [a, b, c] = net.xyz(tri);
                let area =
                    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.;
                area * [a, b, c]
                    .into_iter()
                    .map(|[x, y, z]| 640.10 - 0.09 * y + 0.01 * x - z)
                    .sum::<f64>()
                    / 3.
            })
            .sum();
        assert!((sum - variant.masses().unwrap().surplus).abs() < 1e-6);
    }
    assert!(best.surplus.abs() <= a.surplus.abs());
    println!("H1: {a:?} +30: {b:?} Saldo bei {h} cm: {best:?}");
    assert!(s.hill_variant(41).is_err());
}
