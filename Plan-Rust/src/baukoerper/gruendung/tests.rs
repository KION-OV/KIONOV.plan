use super::*;
use crate::app::Plan;
fn house() -> Plan {
    let mut p = Plan::new(&eframe::egui::Context::default());
    let (d, b) = crate::baukoerper::giebelprobe::demo().unwrap();
    p.show_residence(d, b);
    p.ng.auto = false;
    p.select(None);
    p
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-7, "{a} {b}")
}
fn empty() -> Footing {
    Footing::new(
        Base::Level { key: "eg".into() },
        Form::Strip,
        Pt::new(0., 0.),
        Pt::new(6., 0.),
        "F1".into(),
    )
}
#[test]
fn abgestufte_sohle_ist_ein_geschlossener_koerper() {
    for turn in [0., 0.22, 1.32, -1.7] {
        let mut f = empty();
        f.width = 0.7;
        f.oriented(Pt::new(812_135., -855_410.), 6., turn);
        f.steps = vec![
            Step {
                at: 2.4,
                depth: 0.75,
            },
            Step {
                at: 4.2,
                depth: 0.45,
            },
        ];
        f.check().unwrap();
        let wanted = 0.7 * (2.4 * 0.50 + 1.8 * 0.75 + 1.8 * 0.45);
        near(f.volume(), wanted);
        let mut edges = BTreeMap::new();
        let mut vol = 0.;
        let mesh = f.mesh(-0.24);
        for face in &mesh {
            let points = face.points.map(|(v, z)| [v.x - f.a.x, v.y - f.a.y, z]);
            let [a, b, c] = points;
            vol += (a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.;
            for i in 0..3 {
                let p = points[i].map(|n| (n * 1e8).round() as i64);
                let q = points[(i + 1) % 3].map(|n| (n * 1e8).round() as i64);
                assert_ne!(p, q);
                *edges.entry((p, q)).or_insert(0_u32) += 1;
            }
        }
        for (&(a, b), &count) in &edges {
            assert_eq!(count, 1);
            assert_eq!(edges.get(&(b, a)), Some(&1))
        }
        near(vol, wanted);
        let spans = f.spans(-0.24, f.a - f.tangent(), f.b + f.tangent());
        assert_eq!(spans.len(), 3);
        for (s, (x, y, z)) in
            spans
                .into_iter()
                .zip([(1., 3.4, -0.74), (3.4, 5.2, -0.99), (5.2, 7., -0.69)])
        {
            near(s.x0, x);
            near(s.x1, y);
            near(s.underside(s.z0), z);
        }
        let fixed = f.a + f.tangent() * 2.4;
        let v = normal(f.tangent());
        let cross = f.spans(-0.24, fixed - v, fixed + v);
        assert_eq!(cross.len(), 1);
        near(cross[0].depth, 0.75);
    }
}
#[test]
fn zwei_platten_drei_fundamente_und_gemeinsame_ruecknahme() {
    let mut p = house();
    let old = (p.doc.clone(), p.book.clone());
    let mut s = Work::new(&p);
    s.reference(&p).unwrap();
    let r = s.prepare(&p).unwrap();
    near(r.total, 6.56);
    near(r.marked, 25.12);
    near(r.new_plate, 0.);
    assert_eq!(r.rows.len(), 3);
    near(r.rows[0].z, -3.21);
    near(r.rows[1].z, -0.24);
    near(r.rows[2].bottom, -0.84);
    let mut change = s.clone();
    change.data.items[0].width = 0.85;
    assert!(r.apply(&mut p, &change).is_err());
    r.apply(&mut p, &s).unwrap();
    assert!(r.apply(&mut p, &s).is_err());
    let b = &p.book;
    let cut = b
        .volumes
        .footings
        .spans(b, Pt::new(-1., 4.2), Pt::new(17., 4.2));
    assert_eq!(cut.len(), 3);
    let axis = b
        .volumes
        .footings
        .spans(b, Pt::new(16., 1.), Pt::new(16., 9.));
    assert_eq!(axis.len(), 3);
    let mut moved = b.clone();
    moved.house.as_mut().unwrap().datum.offset += 0.12;
    for q in &moved.volumes.footings.items {
        near(q.top(&moved).unwrap() - q.top(b).unwrap(), 0.12)
    }
    let view = crate::raum::studio::Source {
        doc: p.doc.clone(),
        book: p.book.clone(),
    };
    let model = view
        .geometry(
            crate::raum::studio::Scope::House,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
    assert!(model.faces.len() > 12562);
    let reopened = crate::modellkern::BuildingModel::new(&p.doc, &p.book)
        .unwrap()
        .into_parts();
    assert_eq!(reopened, (p.doc.clone(), p.book.clone()));
    p.history(false);
    assert_eq!((p.doc.clone(), p.book.clone()), old);
    p.history(true);
    assert_eq!((p.doc.clone(), p.book.clone()), reopened);
}
#[test]
fn wandbindung_und_hoehenbezug_gehen_beim_wechsel_mit() {
    let mut p = house();
    let mut s = Work::new(&p);
    s.reference(&p).unwrap();
    s.prepare(&p).unwrap().apply(&mut p, &s).unwrap();
    let mut d = p.doc.clone();
    let mut b = p.book.clone();
    for q in &mut d.items {
        if q.id == 122 || q.host == 122 {
            q.a.x += 0.17;
            q.b.x += 0.17
        }
    }
    assert!(b.volumes.footings.verify(&d, &b).is_err());
    Set::bind(&d, &mut b).unwrap();
    near(b.volumes.footings.items[1].a.x, 16.17);
    b.volumes.footings.verify(&d, &b).unwrap();
    b.volumes.footings.items[1].tie.as_mut().unwrap().token = "andere-wand".into();
    assert!(Set::bind(&d, &mut b).is_err());
    let mut b = p.book.clone();
    b.volumes.bodies.retain(|v| v.label != "Bodenplatte Anbau");
    assert!(b.volumes.validate_levels(&b).is_err());
}
#[test]
fn kontakt_ist_keine_kollision_und_falsche_stationen_blockieren() {
    let p = house();
    let mut x = Work::new(&p);
    x.reference(&p).unwrap();
    let b = x.data.items[1].base.clone();
    x.add(&b, Form::Strip, Pt::new(12., 2.), Pt::new(15.65, 2.))
        .unwrap();
    x.prepare(&p).unwrap();
    x.data.items[3].b.x += 2e-6;
    assert!(x.prepare(&p).unwrap_err().contains("überschneiden"));
    x.data.items[3].b.x -= 2e-6;
    for n in [2.4, 6.2, -0.5, f64::NAN] {
        let mut y = x.clone();
        y.data.items[1].steps[1].at = n;
        assert!(y.prepare(&p).is_err())
    }
    let mut y = x.clone();
    y.data.items[2].depth = f64::NAN;
    assert!(y.prepare(&p).is_err());
    let mut y = x.clone();
    y.data.items[2].steps = vec![Step {
        at: 0.8,
        depth: 0.99,
    }];
    assert!(y.prepare(&p).is_err());
    assert!(x.unmark(&b).is_err());
    let mut y = x.clone();
    y.data.items[0].drop = -0.08;
    assert!(y.prepare(&p).is_err());
}
#[test]
fn neue_platte_einmal_eingerechnet_und_auf_doppelung_geprueft() {
    let p = house();
    let mut x = Work::new(&p);
    let outline = |dx| {
        vec![
            Pt::new(dx, 3.),
            Pt::new(dx + 3., 3.),
            Pt::new(dx + 3., 6.),
            Pt::new(dx, 6.),
        ]
    };
    let wrong = x.add_plate(&p.book, 1, outline(12.2), 0.33, 0.).unwrap();
    assert!(x.prepare(&p).unwrap_err().contains("überschneidet"));
    x.unmark(&wrong).unwrap();
    let base = x.add_plate(&p.book, 1, outline(16.), 0.33, 0.).unwrap();
    x.add(&base, Form::Pad, Pt::new(17., 4.), Pt::new(18., 4.))
        .unwrap();
    let r = x.prepare(&p).unwrap();
    near(r.marked, 2.97);
    near(r.new_plate, 2.97);
    near(r.total, 0.6)
}
#[test]
fn massauftrag_verwendet_jedes_dokumentierte_mass_genau_einmal() {
    let prior = empty();
    let m = auftrag::Order::direct(auftrag::EXAMPLE, prior.clone()).unwrap();
    m.validate().unwrap();
    let response = |s: &str| {
        auftrag::answer(
            auftrag::LIVE,
            "Probe".into(),
            &serde_json::json!({"choices":[{"finish_reason":"stop","message":{"content":s}}]}),
            prior.clone(),
        )
    };
    let a = response(r#"{"breite":4,"anfang":1,"station":2,"danach":3}"#).unwrap();
    assert_eq!(m.after, a.after);
    let mut current = prior.clone();
    a.apply(&mut current).unwrap();
    assert!(a.apply(&mut current).is_err());
    for prompt in [
        "Breite ,25 m",
        "Breite .15 cm",
        "Streifenfundament Breite 10,2003 cm",
        "ab 2 m",
        "Breite 15 cm löschen",
        "Breite -20 cm",
        "Breite 2 m und Breite 45 cm",
        "Breite 500",
    ] {
        assert!(auftrag::Order::direct(prompt, prior.clone()).is_err())
    }
    for raw in [
        r#"{"breite":1,"anfang":1,"station":2,"danach":3}"#,
        r#"{"breite":4,"anfang":0,"station":2,"danach":3}"#,
        r#"{"breite":4,"anfang":1,"station":2,"danach":3,"weiter":true}"#,
        r#"{"breite":5,"anfang":1,"station":2,"danach":3}"#,
    ] {
        assert!(response(raw).is_err())
    }
}
