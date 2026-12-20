use super::*;
use eframe::egui::Context;
fn home() -> Plan {
    let mut p = Plan::new(&Context::default());
    probe::home(&mut p).unwrap();
    p
}
fn commit(p: &mut Plan, q: Request) -> R<Receipt> {
    let b = Basis::selected(p)?;
    let v = Receipt::prepare(p, &b, q)?;
    v.apply(p, &b, q)?;
    Ok(v)
}
#[test]
fn richtung_und_anschlag_auch_auf_schraeger_achse() {
    for deg in [15., 50., 87., 101., -11.] {
        let mut p = home();
        let original = p.doc.clone();
        let op = Change::Reflect {
            through: Point::new(25., 21.),
            bearing: (deg as f64).to_radians(),
        };
        let basis = Basis::selected(&p).unwrap();
        let v = basis
            .preview(
                &p,
                Request {
                    act: Act::Map { op, copy: true },
                    linked: false,
                },
            )
            .unwrap();
        assert_eq!(v.copies.len(), 8);
        for (&id, &target) in &v.copies {
            let i = find(&original, id).unwrap();
            let n = &v.next[&target];
            let end = pos(op.apply(xy(i.a)));
            assert!(end.dist(if i.kind == Kind::Wall { n.b } else { n.a }) < 1e-10);
            assert!((len(i) - len(n)).abs() < 1e-11);
            if i.kind == Kind::Door {
                assert!(pos(op.apply(xy(i.leaf()))).dist(n.leaf()) < 1e-10)
            }
        }
        let fixed = p.book.clone();
        let applied = commit(
            &mut p,
            Request {
                act: Act::Map {
                    op: Change::Reflect {
                        through: Point::new(18., 4.25),
                        bearing: 87f64.to_radians(),
                    },
                    copy: true,
                },
                linked: false,
            },
        )
        .unwrap();
        for (&from, &to) in &applied.preview.copies {
            assert_eq!(p.book.types.label(from), p.book.types.label(to));
            assert_ne!(
                p.book.identity.part("item", from),
                p.book.identity.part("item", to)
            );
            assert_eq!(p.book.walls.get(&from), p.book.walls.get(&to));
            assert_eq!(p.book.windows.get(&from), p.book.windows.get(&to));
        }
        let (doc, book) = (p.doc.clone(), p.book.clone());
        p.history(false);
        assert!(p.doc == original && p.book == fixed);
        p.history(true);
        assert!(p.doc == doc && p.book == book);
    }
}
#[test]
fn trennung_laesst_kennung_und_localen_aufbau_am_fenster() {
    let mut p = home();
    p.select(Some(122));
    let before = p.book.identity.part("item", 125);
    let version = p.revision.current();
    let d = p.doc.clone();
    for at in [-0.1, 0., 0.0001, 0.8001, 3.5999, 6., f64::NAN] {
        assert!(commit(
            &mut p,
            Request {
                act: Act::Split { at },
                linked: false
            }
        )
        .is_err());
        assert_eq!(p.doc, d);
        assert_eq!(p.revision.current(), version);
    }
    let change = commit(
        &mut p,
        Request {
            act: Act::Split { at: 0.5 },
            linked: false,
        },
    )
    .unwrap();
    let w = change.preview.copies[&122];
    assert_eq!(find(&p.doc, 125).unwrap().host, w);
    assert_eq!(p.book.identity.part("item", 125), before);
    assert_eq!(p.book.types.label(w), p.book.types.label(122));
    assert_eq!(p.book.walls[&122], p.book.walls[&w]);
    assert_eq!(p.book.windows[&125].gap, 19.);
    p.history(false);
    assert_eq!(p.doc, d);
}
#[test]
fn verknuepfung_bleibt_einstellbar_kein_stilles_abschneiden() {
    let mut p = home();
    p.select(Some(122));
    let old = p.doc.clone();
    assert!(commit(
        &mut p,
        Request {
            act: Act::Extend {
                delta: -2.5,
                start: false
            },
            linked: true
        }
    )
    .is_err());
    let proof = commit(
        &mut p,
        Request {
            act: Act::Extend {
                delta: 0.45,
                start: false,
            },
            linked: true,
        },
    )
    .unwrap();
    assert!(proof.preview.following.contains(&123));
    assert_eq!(find(&p.doc, 125), find(&old, 125));
    assert_eq!(find(&p.doc, 122).unwrap().b, find(&p.doc, 123).unwrap().a);
    p.history(false);
    p.select(Some(122));
    let proof = commit(
        &mut p,
        Request {
            act: Act::Extend {
                delta: 0.45,
                start: false,
            },
            linked: false,
        },
    )
    .unwrap();
    assert!(proof.preview.interrupted.contains(&123));
    assert_eq!(find(&p.doc, 123), find(&old, 123));
}
#[test]
fn streckrahmen_und_feste_fensterbreite() {
    let mut p = home();
    let q = |x: f64| Request {
        act: Act::Map {
            op: Change::Stretch {
                a: Point::new(x, 1.3),
                b: Point::new(16.6, 8.5),
                delta: Point::new(0.65, 0.),
            },
            copy: false,
        },
        linked: true,
    };
    assert!(commit(&mut p, q(14.1)).unwrap_err().contains("Rahmen"));
    let old = p.doc.clone();
    commit(&mut p, q(15.7)).unwrap();
    for k in [124, 125, 126, 127] {
        let was = find(&old, k).unwrap();
        let now = find(&p.doc, k).unwrap();
        assert!(
            was.a
                .dist(now.a - Pt::new(if k == 125 { 0.65 } else { 0. }, 0.))
                < 1e-10
        );
        assert!((len(was) - len(now)).abs() < 1e-10);
    }
}
#[test]
fn pruefstand_und_werte_binden_die_freigabe() {
    let mut p = home();
    p.select(Some(122));
    let b = Basis::selected(&p).unwrap();
    let q = |at| Request {
        act: Act::Split { at },
        linked: false,
    };
    let v = Receipt::prepare(&p, &b, q(0.5)).unwrap();
    assert!(v.apply(&mut p, &b, q(0.53)).is_err());
    p.select(Some(121));
    assert!(v.apply(&mut p, &b, q(0.5)).is_err());
    p.select(Some(122));
    p.doc.items.iter_mut().find(|i| i.id == 125).unwrap().sill += 0.1;
    assert!(v.apply(&mut p, &b, q(0.5)).is_err());
    assert!(p.back.is_empty());
}
#[test]
fn auftrag_in_zwei_sprachen_mit_einheiten() {
    use auftrag::direct;
    let a = direct(auftrag::EXAMPLE).unwrap();
    assert_eq!(
        a.act,
        direct("Specchia come copia X 1800 cm Y 4250 mm angolo 87 gradi")
            .unwrap()
            .act
    );
    assert_eq!(
        direct("Drehen 23,5 Grad X 350 cm Y −15 mm").unwrap().act,
        direct("Ruota X 3,5 m Y -0,015 m 23,5°").unwrap().act
    );
    assert_eq!(
        direct("Kürzen an Ende A um 45 mm").unwrap().act,
        Act::Extend {
            delta: -0.045,
            start: true
        }
    );
    assert_eq!(
        direct("Allunga estremo B di 25,5 cm").unwrap().act,
        Act::Extend {
            delta: 0.255,
            start: false
        }
    );
    assert_eq!(
        direct("Teilen bei 80 cm ab A").unwrap().act,
        Act::Split { at: 0.80 }
    );
    assert!(direct("Strecken X 15,7 m Y 1,3 m X2 16,6 m Y2 8,5 m DX 65 cm DY 0 mm").is_ok());
    for x in [
        "Drehen oder spiegeln um 45°",
        "Teilen ab B bei 2 m",
        "Nicht teilen bei 250 mm",
        "Verlängern um 1 m",
        "Spiegeln X 1 m X 2 m 90°",
        "Spiegeln 1 m 2 m 45°",
        "Drehen X 3 mm Y 5 m 30 m",
        "Strecken 15 m 16 m und weiter",
    ] {
        assert!(direct(x).is_err(), "{x}");
    }
}
