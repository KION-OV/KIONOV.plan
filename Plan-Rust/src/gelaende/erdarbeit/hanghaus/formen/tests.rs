use super::*;
#[test]
fn ebene_grube_analytisch() {
    let t = Terrain::parse(
        "P;A;-10;-10;640\nP;B;20;-10;640\nP;C;20;20;640\nP;D;-10;20;640\nG;A;B;C;D",
        "Test".into(),
    )
    .unwrap();
    let pit = Pit {
        center: Pt::new(0., 2.),
        width: 8.,
        length: 6.,
        depth: 2.,
        reference: None,
        run: 0.5,
        ..Pit::default()
    };
    let tin = t.triangulate().unwrap();
    let cut = pit.build(&t, &tin, 640.).unwrap();
    // Schichtfläche (8 + z)(6 + z), integriert von 0 bis 2 m.
    assert!((cut.volume - (96. + 28. + 8. / 3.)).abs() < 1e-6);
    assert!((cut.extent - 80.).abs() < 1e-6);
    assert!((cut.floor - 48.).abs() < 1e-6);
    assert!(Pit {
        center: Pt::new(-5.5, 2.),
        ..pit
    }
    .build(&t, &tin, 640.)
    .is_err());
}
#[test]
fn hanghaus_phasen_mengen_profil_und_datei() {
    let (d, b) = project().unwrap();
    let mut p = Plan::new(&Default::default());
    p.show_hill(d, b);
    let initial = p.book.site.clone();
    let forms = Forms::stages();
    let study = Study::prepare(&initial, &forms).unwrap();
    let cut = study.dig.as_ref().unwrap();
    let bills = &study.bills;
    // Unabhängige Rasterintegration erhält nur das ungeschnittene Zielnetz.
    if std::env::var_os("KIONOV_H1_TIN").is_some() {
        let surface: Vec<_> = study.terrain.iter().map(|t| t.v).collect();
        println!("H1_TIN {}", serde_json::to_string(&surface).unwrap());
    }
    assert_eq!(bills.len(), 2);
    assert!(!study.soil.section(6.).is_empty());
    assert!(study.soil.section(-12.).is_empty());
    assert!((bills[0].volume - 429.325613).abs() < 1e-5);
    assert!((bills[1].volume - 89.414507).abs() < 1e-5);
    let unknown = bills
        .iter()
        .flat_map(|b| &b.materials)
        .filter(|(s, _)| s == "Unbekannt")
        .map(|(_, n)| *n)
        .sum::<f64>();
    assert!((unknown - 17.035074).abs() < 1e-5);
    for b in bills {
        assert!(b.volume > 0.);
        println!(
            "Phase {} · {} m³ · {:?} · Vorrat {}",
            b.phase, b.volume, b.materials, b.stored
        );
        assert!((b.materials.iter().map(|(_, n)| *n).sum::<f64>() - b.volume).abs() < 1e-6);
    }
    assert!((bills[0].volume + bills[1].volume - cut.volume).abs() < 1e-6);
    assert!((bills[1].stored - (cut.volume - 185.)).abs() < 1e-6);
    let mut bad = forms.clone();
    bad.flows.get_mut(&1).unwrap().haul = cut.volume + 1.;
    assert!(Study::prepare(&initial, &bad).is_err());
    bad.flows.clear();
    bad.pit[1].phase = 1;
    assert!(Study::prepare(&initial, &bad).is_err());
    let trial = panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: study.site.clone(),
    };
    trial.apply(&mut p).unwrap();
    let path = std::env::temp_dir().join(format!(
        "kionov-phasen-{}-{}.kplan",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (_, loaded, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(loaded.site.forms(), forms);
    assert_eq!(loaded.site, study.site);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, initial);
    assert!(trial.apply(&mut p).is_err());
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.book.site, loaded.site);
    let report = Editor::new(&p).unwrap().record();
    println!("{report}");
    assert!(
        report.contains("F = 0.7791")
            && report.contains("Phase 2")
            && report.contains("Fachprüfung offen")
    );
}
#[test]
fn formen_gemeinsames_modell() {
    let (d, b) = project().unwrap();
    let mut p = Plan::new(&Default::default());
    p.show_hill(d, b);
    let initial = p.book.site.clone();
    let forms = Forms::study();
    let study = Study::prepare(&initial, &forms).unwrap();
    assert!(study.dig.as_ref().unwrap().volume > 0.);
    assert_eq!(initial.land, study.site.land);
    assert_eq!(study.site.hill_cm(), Some(0));
    assert_ne!(study.site.masses().unwrap(), initial.masses().unwrap());
    assert!(study.site.mesh().len() > initial.mesh().len());
    assert!(study.surface.points[61].z < study.surface.points[41].z);
    assert!((study.surface.points[68].z - design(0).unwrap().points[68].z - 0.25).abs() < 1e-7);
    let trial = panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: study.site.clone(),
    };
    trial.apply(&mut p).unwrap();
    let path = std::env::temp_dir().join(format!(
        "kionov-formen-{}-{}.kplan",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (_, loaded, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(loaded.site.forms(), forms);
    assert_eq!(loaded.site, study.site);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, initial);
    assert!(trial.apply(&mut p).is_err());
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.book.site, loaded.site);
    let mut invalid = loaded.site.clone();
    invalid
        .work
        .as_mut()
        .unwrap()
        .forms
        .as_mut()
        .unwrap()
        .changes
        .insert(68, 310);
    assert!(invalid.validate().is_err());
    println!(
        "Gesamt {:?} Grube {:.3} m³",
        study.site.masses().unwrap(),
        study.dig.unwrap().volume
    );
}
#[test]
fn grenzen_bleiben_geschuetzt() {
    let (_, b) = project().unwrap();
    let mut f = Forms::default();
    f.changes.insert(0, 20);
    assert!(Study::prepare(&b.site, &f).is_err());
    f.changes.clear();
    f.slope = vec![Bank {
        a: usize::MAX,
        ..Default::default()
    }];
    assert!(Study::prepare(&b.site, &f).is_err());
    f.slope.clear();
    f.wall = vec![Wall {
        a: Pt::new(-10., -10.),
        ..Default::default()
    }];
    assert!(Study::prepare(&b.site, &f).is_err());
}

fn plot() -> Site {
    let terrain=Terrain::parse("P;A;100;200;35\nP;B;145;200;35\nP;C;145;220;35\nP;D;132;220;35\nP;E;132;230;35\nP;F;100;230;35\nG;A;B;C;D;E;F","L-Hof".into()).unwrap();
    Site {
        land: Some(terrain),
        datum: 35.,
        show_land: true,
        ..Default::default()
    }
}

#[test]
fn hanghaus_freies_grundstueck_mit_mehreren_formen() {
    let site = plot();
    let mut f = Forms::default();
    for (i, (x, y)) in [(104., 203.), (111., 210.), (120., 202.), (125., 208.)]
        .into_iter()
        .enumerate()
    {
        f.nodes.push(terrain::Node {
            p: Pt::new(x, y),
            z: 35.,
            code: format!("N{i}"),
        });
    }
    f.slope = vec![
        Bank {
            a: 6,
            b: 7,
            grade: -10.,
            along_x: true,
        },
        Bank {
            a: 8,
            b: 9,
            grade: 12.,
            along_x: false,
        },
    ];
    f.wall = vec![
        Wall {
            a: Pt::new(104., 209.),
            b: Pt::new(111., 209.),
            ..Default::default()
        },
        Wall {
            a: Pt::new(121., 210.),
            b: Pt::new(126., 210.),
            ..Default::default()
        },
    ];
    f.edges = vec![[6, 9]];
    f.bores = vec![Bore {
        at: Pt::new(105., 207.),
        source: "Übungsprofil".into(),
        date: "2026-12-14".into(),
        water: Some(1.75),
        mehr: Default::default(),
        layers: vec![("A".into(), 1.), ("B".into(), 2.5)],
    }];
    f.changes.insert(6, 220);
    let st = Study::prepare(&site, &f).unwrap();
    assert!(st.tin.iter().any(|e| e.contains(&6) && e.contains(&9)));
    assert_eq!(site.land, st.site.land);
    assert!((st.surface.points[7].z - 34.30).abs() < 1e-8);
    assert!((st.surface.points[9].z - 35.72).abs() < 1e-8);
    st.site.validate().unwrap();
    let mut next = st.site.forms();
    next.changes.insert(6, 440);
    let change = Study::prepare(&st.site, &next).unwrap();
    assert!((change.surface.points[6].z - 35.44).abs() < 1e-8);
    let mut p = Plan::new(&Default::default());
    p.book.site = site.clone();
    panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: st.site.clone(),
    }
    .apply(&mut p)
    .unwrap();
    let path = std::env::temp_dir().join(format!(
        "kionov-l-hof-{}-{}.kplan",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (doc, book, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(book.site, st.site);
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, site);
    p.doc = doc;
    p.book = book;
    let e = Editor::new(&p).unwrap();
    assert!(!e.pending());
    assert_eq!(e.current.site, p.book.site);
    f.bores[0].layers[1].1 = 0.1;
    assert!(Study::prepare(&site, &f).is_err());
    f.bores.clear();
    f.edges.push([7, 8]);
    assert!(Study::prepare(&site, &f).is_err());
}

#[test]
fn hanghaus_zwei_gruben_ohne_doppelzaehlung() {
    let site = plot();
    let mut f = Forms::default();
    let first = Pit {
        center: Pt::new(110., 210.),
        width: 8.,
        length: 6.,
        depth: 2.,
        reference: None,
        run: 0.5,
        ..Pit::default()
    };
    f.pit = vec![
        first.clone(),
        Pit {
            center: Pt::new(127., 210.),
            ..first
        },
    ];
    let study = Study::prepare(&site, &f).unwrap();
    let cut = study.dig.unwrap();
    assert!((cut.volume - 2. * (124. + 8. / 3.)).abs() < 1e-6);
    assert!((cut.extent - 160.).abs() < 1e-6);
    assert_eq!(cut.volumes.len(), 2);
    study.site.validate().unwrap();
    f.pit[1].center = Pt::new(119., 210.);
    assert!(Study::prepare(&site, &f).is_err());
    f.pit[1].center = Pt::new(132., 220.);
    assert!(Study::prepare(&site, &f).is_err());
    f.pit.clear();
    f.wall.push(Wall {
        a: Pt::new(140., 218.),
        b: Pt::new(130., 228.),
        ..Default::default()
    });
    assert!(Study::prepare(&site, &f).is_err());
}

#[test]
fn hanghaus_einzelformen_aus_altem_dateiformat() {
    let bytes = r#"{"changes":{"68":250},"slope":{"a":41,"b":63,"grade":-22.0,"along_x":false},"wall":{"a":{"x":-7.0,"y":11.5},"b":{"x":0.0,"y":11.5},"height":1.1,"width":0.28},"pit":{"center":{"x":6.0,"y":4.0},"width":13.0,"length":9.0,"depth":3.4,"run":0.65}}"#;
    let f: Forms = serde_json::from_str(bytes).unwrap();
    assert_eq!(f, Forms::study());
    let (_, b) = project().unwrap();
    let mut g = f;
    g.pit.push(Pit {
        center: Pt::new(15.5, 14.),
        width: 2.,
        length: 2.,
        depth: 1.5,
        reference: None,
        run: 0.5,
        ..Pit::default()
    });
    assert!(Study::prepare(&b.site, &g).unwrap().dig.unwrap().volume > 510.36);
}

#[test]
fn hanghaus_hof_mit_zwei_gruben() {
    let (_, b) = project().unwrap();
    let study = Study::prepare(&b.site, &Forms::courtyard()).unwrap();
    study.site.validate().unwrap();
    let q = study.dig.unwrap();
    assert_eq!(q.volumes.len(), 2);
    assert!((q.volume - q.volumes.iter().sum::<f64>()).abs() < 1e-6);
    println!(
        "Hof {:?} · Aushub {:?} · Sohle {} · Eingriff {}",
        study.site.masses().unwrap(),
        q.volumes,
        q.floor,
        q.extent
    );
    assert_eq!(
        Study::prepare(&study.site, &study.site.forms())
            .unwrap()
            .site,
        study.site
    );
}

#[test]
fn hanghaus_hoehenbezug_je_grube_und_planum() {
    let mut site = plot();
    site.datum = 0.;
    let mut f = Forms::default();
    f.pit.push(Pit {
        center: Pt::new(110., 210.),
        width: 8.,
        length: 6.,
        depth: 2.,
        reference: Some(35.),
        run: 0.5,
        ..Pit::default()
    });
    let st = Study::prepare(&site, &f).unwrap();
    assert!((st.dig.unwrap().volume - 126.666666667).abs() < 1e-6);
    assert_eq!(st.site.datum, 0.);
    let mut plane = st.site;
    let work = plane.work.as_mut().unwrap();
    work.forms = None;
    work.design = Target::Plane(Grade {
        x: 100.,
        y: 200.,
        z: 35.,
        sx: 0.,
        sy: 0.,
    });
    let edited = Study::prepare(&plane, &f).unwrap();
    edited.site.validate().unwrap();
    let reset = Study::prepare(&edited.site, &Forms::default()).unwrap();
    assert_eq!(
        reset.site.work.as_ref().unwrap().design,
        plane.work.as_ref().unwrap().design
    );
}

#[test]
fn hanghaus_csv_standort_bis_grubensohle() {
    let mut p = Plan::new(&Default::default());
    let mut import = crate::gelaende::dialog::Editor::start(&p.doc, &p.book);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/LAND-02/L-Hof.csv");
    import.load(&path, false).unwrap();
    import.apply(&mut p).unwrap();
    let mut e = Editor::new(&p).unwrap();
    let center = Pt::new(110., 210.);
    let reference = e.current.surface.height(&e.current.tin, center);
    assert_eq!(reference, Some(35.));
    e.params.pit.push(Pit {
        center,
        reference,
        width: 8.,
        length: 6.,
        depth: 2.,
        run: 0.5,
        ..Pit::default()
    });
    let next = Study::prepare(&e.base, &e.params).unwrap();
    assert!((next.dig.unwrap().volume - 126.666666667).abs() < 1e-6);
    assert_eq!(next.site.land, p.book.site.land);
}
