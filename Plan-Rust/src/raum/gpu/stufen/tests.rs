use super::*;
fn s(scale: f32) -> Screen {
    Screen {
        right: V(scale, 0., 0.),
        up: V(0., 0., scale),
        rate: scale,
    }
}
fn cube(w: f32, d: f32, h: f32) -> Vec<mesh::Point> {
    [
        [0., 0., 0.],
        [w, 0., 0.],
        [w, d, 0.],
        [0., d, 0.],
        [0., 0., h],
        [w, 0., h],
        [w, d, h],
        [0., d, h],
    ]
    .map(|p| mesh::Point {
        p,
        rgb: [123, 134, 144, 255],
    })
    .to_vec()
}
#[test]
fn projizierte_breite_bei_schmalem_profil_von_vorn_und_von_der_seite() {
    let pts = cube(0.055, 0.011, 1.8);
    let front = Shape::from(1, [1., 0.], &pts);
    let side = Shape::from(1, [0., 1.], &pts);
    assert!((front.pixels(s(10.)) - 0.555).abs() < 0.00001);
    assert!((side.pixels(s(10.)) - 0.115).abs() < 0.00001);
    for i in 1..36 {
        let (t, k) = (i as f32 * 0.17).sin_cos();
        let v = Shape::from(1, [k, t], &pts);
        let expected = (0.055 * k.abs() + 0.011 * t.abs() + 0.0005) * 19.;
        assert!((v.pixels(s(19.)) - expected).abs() < 0.0002);
    }
}
#[test]
fn hysterese_bei_schwankendem_massstab_und_getrennten_ansichten() {
    let mut m = Mesh::default();
    let body = cube(0.055, 0.011, 1.8);
    m.shared.points = body;
    m.shared.placed = vec![
        mesh::Placement {
            xyz: [0.; 3],
            axis: [1., 0.],
            id: 5
        };
        8
    ];
    m.shared.groups.push(instanzen::Family {
        counts: [0, 1, 1, 1],
        instances: 8,
        ..Default::default()
    });
    let steps = Levels::from(&m);
    let sample = |rate: f32, full: bool, i: usize| {
        let u = Uniform {
            right: [2. * rate / 900., 0., 0., 0.],
            up: [0., 0., -2. * rate / 600., 0.],
            depth: [0., -1., 0., 0.5],
            pixels: [2. / 900., 2. / 600., rate, 0.],
            lo: [0.; 4],
            hi: [0.; 4],
            keys: [0, 0, 0, 3],
        };
        steps.choose(&u, [900., 600.], i, full).member[0]
    };
    assert_eq!(sample(8., false, 1), 0);
    assert_eq!(sample(11., false, 1), 1);
    for _ in 0..21 {
        for x in [7.6, 8., 9.2, 9.9999] {
            assert_eq!(sample(x, false, 1), 1);
            assert_eq!(sample(x, false, 0), 0)
        }
    }
    assert_eq!(sample(6., false, 1), 0);
    assert_eq!(sample(8., true, 1), 3);
    assert_eq!(sample(8., false, 1), 0);
    assert_eq!(sample(50., false, 1), 3)
}
#[test]
fn echte_pixelzahlen_bei_verschiedener_skalierung_und_blickrichtung() {
    for pitch in [0.07f32, 0.5, 1.5] {
        for yaw in [-0.5f32, 0.6, 3.] {
            let mut c = Camera::new(&Scene::default(), yaw, pitch, 1024, 728);
            c.scale = 21.5;
            let u = Uniform::new(&c, [1024, 728], 1024., false);
            for k in [1., 1.25, 1.5] {
                let mut z = u;
                z.depth[3] = -1_000_000.;
                let a = Screen::new(&u, [1024. * k, 728. * k]);
                let b = Screen::new(&z, [1024. * k, 728. * k]);
                let proj = a.project(V(0.1, 0.3, 1.5));
                assert_eq!(proj, b.project(V(0.1, 0.3, 1.5)));
                assert!((a.rate - 21.5 * k).abs() < 0.0001);
            }
        }
    }
}
#[test]
fn keine_luecken_beim_ueberspringen_von_detailstufen() {
    assert_eq!(detail(0, [0., 0., 0.58]), 3);
    assert_eq!(detail(3, [0., 0., 0.39]), 3);
    assert_eq!(detail(3, [0.25, 0.39, 0.22]), 2);
    assert_eq!(detail(2, [0.26, 0.36, 0.55]), 0);
    assert_eq!(detail(0, [0.2, f32::NAN, 0.2]), 2);
    assert_eq!(steps(2, &[2.6, 9.], 7.3), 2);
    assert_eq!(steps(0, &[2.6, 9.], 7.3), 1);
}
#[test]
fn viele_orientierungen_waehlen_vollstaendige_geometrie() {
    let mut m = Mesh::default();
    m.shared.points = cube(0.033, 0.027, 0.1);
    m.shared.placed = (1..=15)
        .map(|i| {
            let (t, k) = (i as f32 * 0.34).sin_cos();
            mesh::Placement {
                xyz: [i as f32, 0., 0.],
                axis: [k, t],
                id: i,
            }
        })
        .collect();
    m.shared.groups.push(instanzen::Family {
        counts: [0, 0, 1, 1],
        instances: 15,
        ..Default::default()
    });
    let levels = Levels::from(&m);
    let c = Camera::new(&Scene::default(), 0., 0.5, 1000, 800);
    let u = Uniform::new(&c, [1000, 800], 50., false);
    let q = levels.choose(&u, [1., 1.], 1, false);
    assert_eq!(q.member[0], 3);
}
