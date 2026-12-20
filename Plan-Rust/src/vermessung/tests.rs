use super::*;
use crate::app::Plan;
use eframe::egui::Context;
fn close(a: P, b: P, eps: f64) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < eps, "{a:?} ≠ {b:?}")
    }
}
#[test]
fn projektgitter_und_geografisches_nord_in_vier_quadranten() {
    for (angle, east, south) in [
        (0., [1., 0., 0.], [0., -1., 0.]),
        (90., [0., 1., 0.], [1., 0., 0.]),
        (180., [-1., 0., 0.], [0., 1., 0.]),
        (270., [0., -1., 0.], [-1., 0., 0.]),
    ] {
        let t = Placement {
            angle,
            ..Placement::default()
        };
        close(t.map([1., 0., 0.]), east, 1e-9);
        close(t.map([0., 1., 0.]), south, 1e-9);
        let mut g = System {
            placement: t,
            ..Default::default()
        };
        assert!(g.true_north().is_none());
        g.convergence = Some(-angle);
        assert_eq!(g.true_north(), Some([0., 1.]));
    }
}
#[test]
fn passpunkte_legen_die_lage_fest_kontrollen_aendern_sie_nicht() {
    let mut g = System::example();
    g.recalculate().unwrap();
    let m = g.placement;
    assert!((m.angle - 36.86989764584402).abs() < 1e-8);
    close(m.map([0.; 3]), [669994.2, 5159999.4, 261.], 1e-7);
    let (n, d, h) = g.residuals(Role::Control);
    assert_eq!(n, 2);
    assert!((d - 5.).abs() < 1e-5);
    assert!((h - 2.).abs() < 1e-5);
    g.pairs[3].grid[1] += 60.;
    g.recalculate().unwrap();
    assert_eq!(m, g.placement);
    assert!(g.residuals(Role::Control).1 > 60000.);
    assert_eq!(parse_pairs(&g.csv()).unwrap(), g.pairs);
    g.pairs[0].local[2] += 0.4;
    assert!(g.validate().is_err());
    g.recalculate().unwrap();
    g.validate().unwrap();
}
#[test]
fn millimeter_beim_millionenwert_und_horizontalem_faktor() {
    for k in [0.9996, 1., 1.00013] {
        for theta in [-176., -80., -0.1, 0., 0.015, 36.8, 90., 179.999] {
            let t = Placement {
                local: [34.2, -6., 2.86],
                grid: [38_675_893.389, 5_127_637.552, 256.482],
                angle: theta,
                scale: k,
            };
            t.validate().unwrap();
            let mut list = vec![];
            for i in 0..=500 {
                let p = [
                    i as f64 * 0.001 - 0.3,
                    (i * 17 % 41) as f64 * 2.7,
                    i as f64 * 0.175,
                ];
                let q = t.map(p);
                close(t.inverse(q), p, 1e-8);
                assert!(((q[2] - t.grid[2]) - (p[2] - t.local[2])).abs() < 1e-10);
                if i % 50 == 0 {
                    list.push(Pair {
                        name: format!("P{i}"),
                        role: Role::Tie,
                        local: p,
                        grid: q,
                    })
                }
            }
            let guess = fit(&list).unwrap();
            assert!((guess.scale - k).abs() < 1e-8);
            assert!((guess.angle - theta).abs() < 1e-7);
        }
    }
}
#[test]
fn doppelte_punkte_zu_kurze_basis_und_unsichere_listen_werden_abgewiesen() {
    let s = System::example();
    let mut v = s.pairs.clone();
    v[3].grid = v[0].grid;
    assert!(check_pairs(&v).is_err());
    assert!(fit(&s.pairs[..1]).is_err());
    assert!(fit(&s.pairs[3..]).is_err());
    for line in [
        "@ABC;Pass;0;0;0;0;0;0",
        "A;Pass;NaN;0;0;1;2;3",
        "A;Pass;1;2;3;4;5",
        "P;Kontrolle;1;2;3;4;5;6;7",
    ] {
        assert!(parse_pairs(line).is_err(), "{line}")
    }
    let tight = parse_pairs("A;Pass;0;0;0;0;0;0\nB;Pass;0,2;0;0;0,2;0;0").unwrap();
    assert!(fit(&tight).is_err());
    let mut bad = s;
    bad.crs = "EPSG:4326".into();
    assert!(bad.validate().is_err());
}
#[test]
fn ifc_uebertraegt_genau_eine_y_spiegelung_das_modell_bleibt_lokal() {
    let (d, mut b) = crate::wohnhaus::project().unwrap();
    let mut g = System::example();
    g.convergence = Some(-g.placement.angle);
    b.coordinates = Some(g.clone());
    let (ifc, _) = crate::ifc_check::checked(&d, &b, &b.meta).unwrap();
    assert!(ifc.contains("IFCPROJECTEDCRS("));
    assert!(ifc.contains("IFCDIRECTION((0.,1.))"));
    let line = ifc
        .lines()
        .find(|l| l.contains("IFCMAPCONVERSION("))
        .unwrap();
    let row = line
        .split(',')
        .skip(2)
        .map(|p| p.trim_end_matches(");").parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    close([row[0], row[1], row[2]], [669994.2, 5159999.4, 261.], 1e-7);
    close([row[3], row[4], row[5]], [0.8, 0.6, 1.], 1e-9);
    g.placement.scale = 0.9996;
    g.source = Source::Manual;
    b.coordinates = Some(g);
    let (local, _) = crate::ifc_check::checked(&d, &b, &b.meta).unwrap();
    assert!(!local.contains("IFCMAPCONVERSION("));
    assert!(local.contains("LOCAL_ONLY_XY_SCALE"));
    let (dd, bb) = crate::detail::decode(crate::detail::encode(&d, &b).as_bytes()).unwrap();
    assert_eq!((dd, bb), (d, b))
}
#[test]
fn lage_entfernen_veralteten_vorschlag_ablehnen_und_alle_stufen_zuruecknehmen() {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    let start = p.book.clone();
    let g = Some(System::example());
    p.apply_coordinates(&None, g.clone()).unwrap();
    assert!(p.apply_coordinates(&None, None).is_err());
    p.apply_coordinates(&g, None).unwrap();
    assert_eq!(p.book, start);
    p.history(false);
    assert_eq!(p.book.coordinates, g);
    p.history(false);
    assert_eq!(p.book, start);
}
