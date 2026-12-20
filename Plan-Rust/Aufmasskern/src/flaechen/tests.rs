use super::*;
fn single(x0: f64) -> Vec<Point> {
    (0..1000)
        .map(|i| Point {
            xyz: [x0 + (i % 40) as f64 * 0.06, 5.1, (i / 40) as f64 * 0.06],
            row: i + 1,
            rgb: None,
            scan: 0,
        })
        .collect()
}
#[test]
fn schräge_waende_freies_fenster_boden_und_stoerungen() {
    let cloud = beispiel::room();
    let mut faces = detect(&cloud, 0.008, 4, || Ok(())).unwrap();
    faces.sort_by(|a, b| a.slope().total_cmp(&b.slope()));
    for f in &faces {
        println!(
            "{} · {:?} · n={:?} · {:.3}° · {:.5}m",
            f.rows.len(),
            f.size(),
            f.normal,
            f.slope(),
            f.rms
        );
    }
    assert_eq!(faces.len(), 3);
    let [base, a, b] = [&faces[0], &faces[1], &faces[2]];
    assert!(base.slope() < 0.1);
    assert!((a.slope() - (90. - beispiel::SLOPE.atan().to_degrees())).abs() < 0.05);
    assert!(b.slope() > 89.95);
    assert!(a.rows.len() > 8900 && b.rows.len() > 6800);
    assert!((a.size()[0] - 6.).abs() < 0.08 && (a.size()[1] - 2.8).abs() < 0.08);
    let e = edge(a, b).unwrap();
    println!("{e:?}");
    assert!((e.angle - 103.).abs() < 0.2 && (e.length() - 2.8).abs() < 0.13);
    let [u, v, _] = a.local([1.25 + 2.35, 2.50 + 1.6 * 0.024, -0.16 + 1.6]);
    assert_eq!(a.support.counts[a.cell([u, v]).unwrap()], 0);
    let mut rows = BTreeSet::new();
    for f in &faces {
        f.validate().unwrap();
        assert!(f.rows.iter().all(|i| rows.insert(*i)));
        assert!(f.rms <= 0.002);
    }
    assert!(rows.len() + 1200 < cloud.len());
}
#[test]
fn manuelle_flaeche_und_automatik_grosse_ostwerte() {
    let pts = single(38_443_122.765);
    let mut a = from_three(&pts, [1, 40, 961], 0.001).unwrap();
    let b = detect(&pts, 0.001, 1, || Ok(())).unwrap().remove(0);
    a.seeds = None;
    assert_eq!(a, b);
    assert_eq!(a.rows.len(), pts.len());
    assert!((a.size()[0] - 2.34).abs() < 1e-7 && (a.size()[1] - 1.44).abs() < 1e-7);
    assert!(edge(&a, &b).is_none());
    a.rows[2] = a.rows[1];
    assert!(a.validate().is_err());
    let mut c = b.clone();
    c.normal[0] = 0.1;
    assert!(c.validate().is_err());
    let mut c = b;
    c.support.counts[0] += 1;
    assert!(c.validate().is_err());
}
#[test]
fn keine_eindeutige_geometrie_aus_gleichen_oder_kollinearen_punkten() {
    let mut pts = single(1.);
    assert!(from_three(&pts, [1, 1, 2], 0.005).is_err());
    assert!(from_three(&pts, [1, 20, 40], 0.005).is_err());
    assert!(from_three(&pts, [1, 20, 1001], 0.005).is_err());
    assert!(detect(&pts, 0.005, 3, || Err("Stopp".into())).is_err());
    for x in &mut pts {
        x.xyz = [0., 0., x.row as f64]
    }
    assert!(detect(&pts, 0.005, 1, || Ok(())).is_err());
    for x in &mut pts {
        x.xyz = [1., 2., 3.]
    }
    assert!(detect(&pts, 0.005, 1, || Ok(())).is_err());
    assert!(detect(&[], 0.005, 1, || Ok(())).is_err());
}
#[test]
fn getrennte_flaechen_werden_nicht_verbunden() {
    let mut pts = single(3.);
    pts.extend(single(12.).into_iter().map(|mut p| {
        p.row += 1000;
        p
    }));
    let a = from_three(&pts, [1001, 1040, 1961], 0.002).unwrap();
    assert_eq!(a.rows[0], 1001);
    assert!(from_three(&pts, [1, 1040, 1961], 0.002).is_err());
    let b = detect(&pts, 0.002, 4, || Ok(())).unwrap();
    assert_eq!(b.len(), 2);
    assert!(b.iter().all(|q| q.rows.len() == 1000));
}
