use super::*;
fn wall() -> Item {
    Item {
        id: 101,
        kind: Kind::Wall,
        a: Pt::new(0., 0.),
        b: Pt::new(6., 0.),
        thick: 0.36,
        height: 3.,
        sill: 0.,
        host: 0,
        back_swing: false,
    }
}
fn window() -> Item {
    Item {
        id: 202,
        kind: Kind::Window,
        a: Pt::new(2., 0.),
        b: Pt::new(4., 0.),
        thick: 0.08,
        height: 1.5,
        sill: 0.9,
        host: 101,
        back_swing: false,
    }
}
fn profile() -> Profile {
    Profile {
        key: "pruefung-101".into(),
        ..Profile::default()
    }
}
fn near(a: f64, b: f64, e: f64) {
    assert!(
        (a - b).abs() <= e,
        "Soll {b:.12}, ist {a:.12} · Fehler {:.9}",
        a - b
    )
}
fn manifold(m: &Geometry) {
    let pt = |(p, z): Point| {
        [
            (p.x * 1e8).round() as i64,
            (p.y * 1e8).round() as i64,
            (z * 1e8).round() as i64,
        ]
    };
    let mut edges = BTreeMap::new();
    for t in &m.faces {
        for i in 0..3 {
            let (a, b) = (pt(t.points[i]), pt(t.points[(i + 1) % 3]));
            assert_ne!(a, b, "Nullkante");
            let e = edges.entry((a.min(b), a.max(b))).or_insert((0, 0));
            if a < b {
                e.0 += 1
            } else {
                e.1 += 1
            }
        }
    }
    for (e, v) in edges {
        assert_eq!(v, (1, 1), "Kante {e:?}")
    }
    assert!(m.signed_volume() > 0.)
}
#[test]
fn ebene_wand_und_sturz_mit_beidseitig_anderer_laibung() {
    let mut p = profile();
    let a = wall();
    let w = window();
    p.openings.insert(
        w.id,
        Splay {
            start: 0.18,
            end: 0.09,
        },
    );
    p.change = Some(Transition {
        at: 3.1,
        surface: Finish::Timber,
    });
    let v = Wall::build(&a, &[&w], &p, None).unwrap();
    let m = v.quantify();
    let h = v.mesh(0.0002).unwrap();
    manifold(&h);
    manifold(&v.void_mesh(202, 0.0002).unwrap());
    near(m.gross[0], 18., 1e-10);
    near(m.net[0], 18. - 2.27 * 1.5, 1e-10);
    near(m.net[1], 15., 1e-10);
    near(m.finishes[0], 3.1 * 3. - (3.1 - 1.82) * 1.5, 1e-10);
    near(m.finishes.iter().sum(), m.net[0], 1e-10);
    near(m.soffits, 2.135 * 0.36, 1e-10);
    near(m.sills, m.soffits, 1e-10);
    near(
        m.jambs,
        1.5 * (0.36f64.hypot(0.18) + 0.36f64.hypot(0.09)),
        1e-10,
    );
    near(m.volume, 0.36 * (18. - 2.135 * 1.5), 1e-10);
    near(h.signed_volume(), m.volume, 1e-10);
    near(
        v.gross_mesh(0.0002).unwrap().signed_volume()
            - v.void_mesh(202, 0.0002).unwrap().signed_volume(),
        m.volume,
        1e-10,
    )
}
#[test]
fn kegelstumpf_exakte_mantelflaechen_und_bogenlaenge() {
    for sign in [-1., 1.] {
        let mut p = profile();
        p.bow = sign * (3. * (2.0_f64.sqrt() - 1.));
        p.lean = 0.075;
        let v = Wall::build(&wall(), &[], &p, None).unwrap();
        let r = 3. * 2.0_f64.sqrt();
        let k = sign / r;
        let l = r * std::f64::consts::FRAC_PI_2;
        near(v.length(), l, 1e-11);
        near(v.axis.radius().unwrap(), r, 1e-11);
        near(v.axis.station(l / 2.).0.y, p.bow, 1e-10);
        let m = v.quantify();
        let height = 3.;
        let center = 0.5 * height * p.lean;
        for i in 0..2 {
            let d = (i as f64 - 0.5) * 0.36;
            near(
                m.net[i],
                l * (1. + (d + center) * k) * height * 1f64.hypot(p.lean),
                1e-9,
            );
        }
        near(m.volume, l * 0.36 * height * (1. + k * center), 1e-9);
        let mesh = v.mesh(0.00005).unwrap();
        manifold(&mesh);
        near(mesh.signed_volume(), m.volume, 0.0004)
    }
}
#[test]
fn mehrere_oeffnungen_tuer_bogen_anlauf_dicke_und_hoehe() {
    let mut a = wall();
    a.height = 3.1;
    a.b = Pt::new(8., 0.);
    let w = window();
    let mut d = window();
    d.id = 203;
    d.kind = Kind::Door;
    d.a = Pt::new(5.2, 0.);
    d.b = Pt::new(6.7, 0.);
    d.height = 2.24;
    d.sill = 0.;
    let mut p = profile();
    p.end_depth = Some(0.245);
    p.lean = 0.045;
    p.bow = -0.67;
    p.end_height = Some(4.2);
    p.change = Some(Transition {
        at: 4.7,
        surface: Finish::Concrete,
    });
    p.openings.insert(
        w.id,
        Splay {
            start: 0.12,
            end: 0.2,
        },
    );
    p.openings.insert(
        d.id,
        Splay {
            start: -0.07,
            end: 0.1,
        },
    );
    let v = Wall::build(&a, &[&d, &w], &p, None).unwrap();
    let m = v.quantify();
    assert!(m.net[0] > 0. && m.net[1] > 0. && m.net[0] != m.net[1]);
    let mesh = v.mesh(0.00005).unwrap();
    manifold(&mesh);
    near(mesh.signed_volume(), m.volume, 0.0025);
    let g = v.gross_mesh(0.00005).unwrap();
    manifold(&g);
    let mut diff = g.signed_volume();
    for i in [202, 203] {
        let h = v.void_mesh(i, 0.00005).unwrap();
        manifold(&h);
        diff -= h.signed_volume()
    }
    near(diff, m.volume, 0.0025);
    assert!(mesh
        .faces
        .iter()
        .any(|t| t.layer == Layer::Outer(Finish::Concrete)));
    near(
        v.opening_span(v.holes[1], 0., 0.),
        v.path_length(v.holes[1].left[0], v.holes[1].right[0], 0., 0.),
        1e-10,
    )
}
fn roof() -> Body {
    Body {
        id: "dach-eins".into(),
        label: "Dach".into(),
        kind: BodyKind::Roof,
        level: None,
        z: 3.2,
        depth: 0.2,
        ring: vec![
            Pt::new(-1., -3.),
            Pt::new(15., -3.),
            Pt::new(15., 4.),
            Pt::new(-1., 4.),
        ],
        cuts: vec![],
        pitch: 17.,
        angle: 90.,
        ridge: 0.5,
        clear: 0.,
        wall: 0.,
        gable: None,
    }
}
#[test]
fn anlauf_unter_realer_dachunterseite_hoehenbezug_und_ueberstand() {
    let r = roof();
    let mut a = wall();
    a.a = Pt::new(0.2, 0.);
    a.b = Pt::new(5.7, 0.64);
    let mut p = profile();
    p.lean = 0.068;
    p.end_depth = Some(0.24);
    p.head = Some(Head {
        roof: r.id.clone(),
        gap: 0.025,
    });
    let v = Wall::build(&a, &[], &p, Some((&r, 3.2))).unwrap();
    let m = v.quantify();
    let g = v.mesh(0.0001).unwrap();
    manifold(&g);
    for f in &g.faces {
        if f.layer == Layer::Top {
            for &(x, z) in &f.points {
                let expected = 3.2 + (x.x + 1.) * 17f64.to_radians().tan()
                    - r.depth / r.pitch.to_radians().cos()
                    - 0.025;
                near(z, expected, 1e-10)
            }
        }
    }
    near(m.volume, g.signed_volume(), 1e-8);
    assert!(v.top(4., 0.) > v.top(1., 0.));
    assert!(Wall::build(&a, &[], &p, None).is_err());
    a.b = Pt::new(10., 0.);
    assert!(Wall::build(&a, &[], &p, Some((&r, 3.2))).is_err())
}
#[test]
fn ablehnung_bei_schnittueberlauf_anlauf_und_falschen_bezuegen() {
    let mut p = profile();
    let mut w = window();
    let a = wall();
    for sag in [3., f64::NAN, 77.] {
        p.bow = sag;
        assert!(Wall::build(&a, &[], &p, None).is_err())
    }
    p = profile();
    p.end_height = Some(1.);
    assert!(Wall::build(&a, &[&w], &p, None).is_err());
    p = profile();
    p.openings.insert(w.id, Splay { start: 1., end: 0. });
    assert!(Wall::build(&a, &[], &p, None).is_err());
    w.a.x = 0.9;
    assert!(Wall::build(&a, &[&w], &p, None).is_err());
    w.a.x = 2.;
    p.change = Some(Transition {
        at: 1.7,
        surface: Finish::Timber,
    });
    assert!(Wall::build(&a, &[&w], &p, None).is_err())
}
