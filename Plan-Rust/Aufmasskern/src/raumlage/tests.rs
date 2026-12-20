use super::*;
#[test]

fn gemeinsamer_ausgleich_ohne_metrische_nebenbedingung() {
    let (mut pairs, _) = sequence(6);
    for (i, pair) in pairs.iter_mut().enumerate() {
        let noise = |o: &mut Observation, k: usize| {
            for j in 0..2 {
                let px =
                    0.16 * ((o.feature as f64 * 1.114 + (k * 29 + j * 7) as f64) * 3.198).sin();
                o.pixel[j] += px;
                o.ray[j] += px / 800.;
            }
        };
        for t in &mut pair.ties {
            noise(&mut t.a, i);
            noise(&mut t.b, i + 1)
        }
    }
    let raw = solve(&pairs, || Ok(())).unwrap();
    let snapshot = raw.clone();
    let (result, record) = adjust(&raw, &pairs, || Ok(())).unwrap();
    result.validate(&pairs).unwrap();
    assert_eq!(snapshot, raw);
    assert_eq!(result.poses[0], raw.poses[0]);
    assert!((V::from(result.poses[1].center).norm() - 1.).abs() < 1e-10);
    assert_eq!(result.points.len(), raw.points.len());
    assert!(
        result.rms() < raw.rms() * 0.99999,
        "{} vs {}",
        result.rms(),
        raw.rms()
    );
    for (a, b) in raw.points.iter().zip(&result.points) {
        assert_eq!(a.views.len(), b.views.len());
        for (x, y) in a.views.iter().zip(&b.views) {
            assert_eq!(x.image, y.image);
            assert_eq!(x.camera, y.camera)
        }
    }
    let previous = record.original(&result, &pairs).unwrap();
    assert_eq!(previous.poses, raw.poses);
    assert!((previous.rms() - raw.rms()).abs() < 1e-7);
    assert!(record.costs.windows(2).all(|p| p[1] < p[0]));
    let mut broken = record.clone();
    broken.original_points[7][0] += 1.;
    assert!(broken.original(&result, &pairs).is_err());
    let mut broken = record.clone();
    broken.before[0].3 += 0.1;
    assert!(broken.original(&result, &pairs).is_err());
    let mut seen = 0;
    assert!(adjust(&raw, &pairs, || {
        seen += 1;
        if seen > 4 {
            Err("Abbruch".into())
        } else {
            Ok(())
        }
    })
    .is_err());
    assert_eq!(snapshot, raw);
}

#[test]
fn perfekter_stand_braucht_keine_kuenstliche_verbesserung() {
    let (pairs, _) = sequence(4);
    let s = solve(&pairs, || Ok(())).unwrap();
    let (t, r) = adjust(&s, &pairs, || Ok(())).unwrap();
    assert!(s.rms() < 1e-6 && t.rms() < 1e-6);
    assert!(r.original(&t, &pairs).is_ok());
    let mut other = pairs.clone();
    other[0].ties[0].b.pixel[1] += 1.;
    assert!(r.original(&t, &other).is_err());
}
#[test]
fn veraenderte_quellen_punktnummern_tiefe_und_kamera_reichen_nicht() {
    let (pairs, _) = sequence(3);
    let s = solve(&pairs, || Ok(())).unwrap();
    s.validate(&pairs).unwrap();
    for k in 0..8 {
        let mut copy = s.clone();
        match k {
            0 => copy.points[0].xyz[0] += 0.12,
            1 => copy.points[0].views[1].image.pixel[1] += 1.,
            2 => copy.points[0].views[0].image.feature += 1,
            3 => copy.poses[1].center[1] += 1.,
            4 => copy.poses[2].rotation[0][0] *= 0.1,
            5 => copy.points[0].views[0].camera = usize::MAX,
            6 => copy.steps[0].links = usize::MAX,
            _ => copy.points[0].views[0].error = f64::NAN,
        }
        assert!(copy.validate(&pairs).is_err(), "Variante {k}");
    }
}
#[test]
fn verdeckung_beim_naechsten_bild_und_sichtkonflikt() {
    let (pairs, _) = sequence(3);
    let mut scene = solve(&pairs, || Ok(())).unwrap();
    let mut back = scene.points[0].clone();
    let frame = scene.poses[2];
    let a = V::from(back.xyz);
    let c = V::from(frame.center);
    back.xyz = (c + (a - c) * 1.5).into();
    back.views.pop();
    scene.points.push(back);
    let flags = scene.visibility();
    assert_eq!(flags.last().unwrap().hidden, vec![2]);
    assert!(!flags.last().unwrap().good());
    let v = scene.points[0].views[2];
    scene.points.last_mut().unwrap().views.push(v);
    assert!(scene.visibility().last().unwrap().conflict.contains(&2));
}
pub(super) fn sequence(count: usize) -> (Vec<InputPair>, Vec<Motion>) {
    let mut frames = vec![];
    let mut cameras = vec![];
    for i in 0..count {
        let k = i as f64;
        let c = V::new(k * 0.4, (0.6 * k).sin() * 0.13, (0.4 * k).sin() * 0.05);
        let r = rotation(V::new(0.002 * k, -0.009 * k, 0.004 * k));
        frames.push(Frame {
            number: i as u32 * 3 + 1,
            focal: [800., 800.],
        });
        cameras.push(Motion { r, t: -(r * c) })
    }
    let mut steps = vec![];
    let mut points = vec![];
    for j in 0..120 {
        points.push(V::new(
            (j % 15) as f64 * 0.32 - 1.6,
            (j / 15) as f64 * 0.37 - 1.2,
            5. + (j * 31 % 13) as f64 * 0.125,
        ));
    }
    for i in 1..count {
        let obs = |k: usize, j: usize| {
            let p = cameras[k].map(points[j]);
            let ray = [p.x / p.z, p.y / p.z];
            Observation {
                feature: j as u32,
                ray,
                pixel: [ray[0] * 800. + 920., ray[1] * 800. + 540.],
            }
        };
        let ties = (0..points.len())
            .map(|j| Tie {
                id: j as u32,
                a: obs(i - 1, j),
                b: obs(i, j),
            })
            .collect();
        steps.push(InputPair {
            ties,
            left: frames[i - 1],
            right: frames[i],
            planar: false,
        })
    }
    (steps, cameras)
}
#[test]
fn vier_kameras_ohne_massstab_und_bekannte_ausrichtung() {
    let (pairs, cams) = sequence(4);
    let s = solve(&pairs, || Ok(())).unwrap();
    let lens = cams[1].center().norm();
    assert_eq!(s.poses.len(), 4);
    assert_eq!(s.points.len(), 120);
    assert_eq!(s.confirmed(), 120);
    for (p, g) in s.poses.iter().zip(&cams) {
        assert!((p.motion().r - g.r).norm() < 1e-5);
        assert!((p.motion().center() * lens - g.center()).norm() < 1e-5);
    }
    assert!(s.rms() < 1e-5);
    assert!(s.errors().iter().all(|(_, n, _, e)| *n == 120 && *e < 1e-5));
    assert!(s.steps.iter().all(|q| q.rejected.is_empty()));
    let data = serde_json::to_vec(&s).unwrap();
    assert_eq!(serde_json::from_slice::<Solution>(&data).unwrap(), s);
}
#[test]
fn drehung_ohne_parallaxe_ebene_und_doppelte_merkmale() {
    let (mut steps, _) = sequence(2);
    let r = rotation(V::new(0.1, -0.05, 0.01));
    for q in &mut steps[0].ties {
        let d = r * h(q.a.ray);
        q.b.ray = [d.x / d.z, d.y / d.z];
    }
    assert!(solve(&steps, || Ok(())).unwrap_err().contains("Drehung"));
    let (mut steps, _) = sequence(2);
    steps[0].planar = true;
    assert!(solve(&steps, || Ok(()))
        .unwrap_err()
        .contains("Perspektivwechsel"));
    steps[0].planar = false;
    steps[0].ties[0].a.feature = steps[0].ties[1].a.feature;
    assert!(solve(&steps, || Ok(())).is_err());
    assert!(solve(&[], || Ok(())).is_err());
    assert_eq!(solve(&steps, || Err("Stopp".into())).unwrap_err(), "Stopp");
}
#[test]
fn punkte_hinter_beiden_kameras_und_zu_spitze_strahlen() {
    let (p, c) = sequence(2);
    let frames = [p[0].left, p[0].right];
    let obs = |i: usize, x: V| {
        let q = c[i].map(x);
        Sight {
            camera: i,
            image: Observation {
                feature: 1,
                ray: [q[0] / q[2], q[1] / q[2]],
                pixel: [50., 50.],
            },
            error: 0.,
        }
    };
    for (z, e) in [(-5., Reason::Behind), (500., Reason::Angle)] {
        let x = V::new(0.5, -1., z);
        let hits = vec![obs(0, x), obs(1, x)];
        assert_eq!(triangulate(&c, &frames, hits).unwrap_err(), e)
    }
}
#[test]
fn fehlende_ueberdeckung_und_nicht_sichtbare_fortsetzung() {
    let (mut p, _) = sequence(3);
    for t in &mut p[1].ties {
        t.a.feature += 4000
    }
    assert!(solve(&p, || Ok(())).unwrap_err().contains("Anschluss"));
    let (mut p, _) = sequence(3);
    for j in 0..6 {
        p[1].ties[j].b.ray[1] += 0.04;
    }
    let s = solve(&p, || Ok(())).unwrap();
    assert!(s.steps[1].rejected.len() >= 6);
    assert!(s.confirmed() >= 100);
    assert!(s.points.iter().all(|t| t.peak <= REJECT));
    assert!(s
        .points
        .iter()
        .filter(|t| t.views[0].image.feature < 6)
        .all(|t| t.views.len() == 2));
}
