use super::*;

fn wall() -> Item {
    Item {
        id: 1,
        kind: Kind::Wall,
        a: Pt::new(0., 0.),
        b: Pt::new(6., 0.),
        thick: 0.25,
        height: 3.,
        sill: 0.,
        host: 0,
        back_swing: false,
    }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}")
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn normal(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}

// Unabhängige Kontrolle am Dreiecksnetz über die orientierten Tetraeder.
// Zusätzlich jede Seite separat und die Summe aller Flächennormalen prüfen.
fn check_mesh(body: &Koerper) {
    let mut volume = 0.;
    let mut sum = [0.; 3];
    for (i, faces) in [&body.sides[0], &body.sides[1], &body.edges, &body.reveals]
        .into_iter()
        .enumerate()
    {
        let mut area = 0.;
        for &[a, b, c, d] in faces {
            for [u, v] in [[b, c], [c, d]] {
                let n = normal(sub(u, a), sub(v, a));
                for j in 0..3 {
                    volume += a[j] * n[j] / 6.;
                    sum[j] += n[j];
                }
                area += n.iter().map(|x| x * x).sum::<f64>().sqrt() * 0.5;
            }
        }
        if i < 2 {
            close(body.net[i], area)
        }
    }
    for n in sum {
        close(n, 0.)
    }
    close(volume, body.volume);
}

#[test]
fn wandform_roof_splay_and_openings() {
    let w = wall();
    let door = Item {
        id: 2,
        kind: Kind::Door,
        host: 1,
        a: Pt::new(2., 0.),
        b: Pt::new(1.1, 0.),
        height: 2.1,
        ..w.clone()
    };
    let window = Item {
        id: 3,
        kind: Kind::Window,
        host: 1,
        a: Pt::new(4., 0.),
        b: Pt::new(5.2, 0.),
        height: 1.2,
        sill: 0.9,
        ..w.clone()
    };
    let doc = Doc {
        items: vec![w.clone(), window, door],
    };
    let p = Profil::lesen(&doc, &Book::default(), &w).unwrap();
    let original = p.variante(Aenderung::default()).unwrap();
    check_mesh(&original);
    for a in p.net {
        close(a, 18. - 1.2 * 1.2 - 0.9 * 2.1)
    }
    let edit = Aenderung {
        rise: [-500, 700],
        lean: 80,
        splay: [100, 50],
    };
    let body = p.variante(edit).unwrap();
    let k = 1.0064_f64.sqrt();
    close(body.gross[0], 6. * 3.1 * k);
    close(body.net[0], (6. * 3.1 - 0.9 * 2.1 - 1.2 * 1.2) * k);
    close(body.net[1], (6. * 3.1 - 1.05 * 2.1 - 1.35 * 1.2) * k);
    close(body.volume, (6. * 3.1 - 0.975 * 2.1 - 1.275 * 1.2) * 0.25);
    close(body.clearance.unwrap(), 0.6);
    check_mesh(&body);
    for wrong in [
        Aenderung {
            rise: [-1200, -1000],
            ..edit
        },
        Aenderung {
            splay: [-500, -500],
            ..edit
        },
        Aenderung {
            splay: [0, 2000],
            ..edit
        },
    ] {
        assert!(matches!(p.variante(wrong), Err(Fehler::Oeffnung(_))));
    }
    assert!(matches!(
        p.variante(Aenderung {
            rise: [-3000, 0],
            ..edit
        }),
        Err(Fehler::Kopf)
    ));
}

#[test]
fn wandform_mitre_and_large_coordinates() {
    let w = wall();
    let adjacent = Item {
        id: 3,
        a: w.b,
        b: Pt::new(6., 5.),
        ..w.clone()
    };
    let mut doc = Doc {
        items: vec![w, adjacent],
    };
    for offset in [0., 5000000.] {
        for i in &mut doc.items {
            i.a = i.a + Pt::new(offset, offset);
            i.b = i.b + Pt::new(offset, offset);
        }
        let p = Profil::lesen(&doc, &Book::default(), &doc.items[0]).unwrap();
        close(p.net[0], 6.125 * 3.);
        close(p.net[1], 5.875 * 3.);
        check_mesh(
            &p.variante(Aenderung {
                rise: [0, 900],
                lean: -75,
                ..Default::default()
            })
            .unwrap(),
        );
    }
}
