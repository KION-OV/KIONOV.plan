use super::*;
#[test]
fn stoffe_innenwand_mit_tuer_typ_und_kopie() -> R<()> {
    use crate::kern::Pt;
    let wall = Item {
        id: 1,
        kind: Kind::Wall,
        a: Pt::new(0., 0.),
        b: Pt::new(4., 0.),
        height: 2.8,
        thick: 0.28,
        sill: 0.,
        host: 0,
        back_swing: false,
    };
    let door = Item {
        id: 2,
        kind: Kind::Door,
        a: Pt::new(1.55, 0.),
        b: Pt::new(2.45, 0.),
        height: 2.1,
        host: 1,
        ..wall.clone()
    };
    let mut p = Box::new(Plan::new(&Context::default()));
    let mut b = Book::default();
    b.types.sample_stack();
    let mut s = Spec::default();
    s.core = 250.;
    s.set_partition(true);
    s.lintel_mm = Some([200, 150]);
    assert!(!serde_json::to_string(&s).unwrap().contains("\"interior\""));
    s.interior = Some(Box::new(Interior::example()));
    s.range()?;
    b.walls.insert(1, s.clone());
    p.load_project(
        Doc {
            items: vec![wall.clone(), door],
        },
        b,
        "H1",
    );
    let records = catalog(&p.doc, &p.book, &[]);
    let core = records
        .iter()
        .find(|r| r.key.value.role == "MASONRY")
        .unwrap();
    let plaster = records
        .iter()
        .find(|r| r.key.value.role == "INTERIOR_PLASTER")
        .unwrap();
    let one = BTreeSet::from([Scope::Single(1)]);
    let typ = BTreeSet::from([Scope::Type(1)]);
    assert_eq!(core.uses.len(), 2);
    assert_eq!(core.totals(&typ), (0, 0.));
    assert!((core.totals(&one).1 - 2.3275).abs() < 1e-8);
    let report = p.layer_report(&wall, false)?;
    println!("{report}");
    assert!(report.contains("0,06 m³"));
    assert!(report.contains("2,2675 m³") && report.contains("0,2793 m³"));
    p.book.walls.get_mut(&1).unwrap().lintel_mm = Some([200, 1800]);
    assert!(p.layer_report(&wall, false).is_err());
    assert!(catalog(&p.doc, &p.book, &[])
        .iter()
        .all(|r| r.model(&one).is_none()));
    p.book.walls.get_mut(&1).unwrap().lintel_mm = s.lintel_mm;
    assert!((core.model(&one).unwrap() - 2.2675).abs() < 1e-8);
    assert!((plaster.totals(&one).1 - 0.2793).abs() < 1e-8);
    assert!((plaster.model(&one).unwrap() - 0.2793).abs() < 1e-8);
    let mut m = core.key.value.clone();
    m.name = "H1-Kern".into();
    let next = Card::new(&m)?;
    assert!(plaster.checked(&p.doc, &p.book, &one, &next).is_err());
    let by_type = core.checked(&p.doc, &p.book, &typ, &next)?;
    assert_eq!(by_type.walls[&1], s);
    assert_ne!(by_type.types, p.book.types);
    let old = (p.doc.clone(), p.book.clone());
    let epoch = p.revision.epoch();
    core.commit(&mut p, epoch, &one, &next)?;
    assert_eq!(p.book.types, old.1.types);
    assert_eq!(p.doc, old.0);
    let changed = &p.book.walls[&1];
    assert_eq!(changed.lintel_mm, s.lintel_mm);
    assert_eq!(changed.layer_material(2), Some(&m));
    for i in [0, 3] {
        assert_eq!(changed.layer_material(i), Some(&plaster.key.value))
    }
    let ifc = crate::ifc::write(&p.doc, &p.book, &p.book.meta)?;
    assert!(ifc
        .lines()
        .any(|l| l.contains("IFCMATERIAL(") && l.contains("H1-Kern")));
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (_, stored, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).unwrap();
    assert_eq!(&stored.walls[&1], changed);
    let mut edited = serde_json::to_value(changed).unwrap();
    edited["interior"]["core"]["value"]["rho"] = serde_json::json!(555.);
    assert!(serde_json::from_value::<Spec>(edited).map_or(true, |s| s.range().is_err()));
    p.history(false);
    assert_eq!((p.doc.clone(), p.book.clone()), old);
    Ok(())
}
fn wool(d: &Doc, b: &Book) -> Record {
    catalog(d, b, &[])
        .into_iter()
        .find(|r| r.key.value.role == "MINERAL_WOOL")
        .unwrap()
}
fn revised(r: &Record) -> R<Card> {
    let mut m = r.key.value.clone();
    m.name = "Wolle H1".into();
    m.source = "Synthetische Probe, V2".into();
    m.rho = 80.;
    m.lambda = 0.034;
    Card::new(&m)
}
#[test]
fn stoffe_h1_zwei_typen_undo_kplan() -> R<()> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.furniture_demo()?;
    let old = (p.doc.clone(), p.book.clone());
    let record = wool(&p.doc, &p.book);
    let next = revised(&record)?;
    let ids: BTreeSet<_> = record.uses.iter().map(|u| u.kind).collect();
    assert_eq!(ids.len(), 2);
    let (n, v) = record.totals(&ids);
    assert_eq!(n, 4);
    let mut volume = 0.;
    for w in p.doc.items.iter().filter(|w| w.id <= 4) {
        let cuts: f64 = p
            .doc
            .items
            .iter()
            .filter(|i| i.host == w.id && i.kind.is_opening())
            .map(|i| i.height * i.a.dist(i.b))
            .sum();
        volume += (w.a.dist(w.b) * w.height - cuts) * if w.id % 2 == 1 { 0.1 } else { 0.075 };
    }
    assert!((volume - v).abs() < 1e-8);
    println!("H1 · {v:.4} m³ · {:.3} → {:.3} kg", v * 65., v * 80.);
    let epoch = p.revision.epoch();
    let history = p.back.len();
    let report = record.commit(&mut p, epoch, &ids, &next)?;
    assert!(report.contains("4 Wände"));
    assert_eq!(p.back.len(), history + 1);
    assert_eq!(p.doc, old.0);
    assert_eq!(p.book.volumes.furniture, old.1.volumes.furniture);
    for id in 1..=4 {
        let after = p.book.walls[&id].library_entry().unwrap();
        assert_eq!(after.materials[1], next.value);
        assert_eq!(after.wall.layers[1], next.key().id);
        assert_eq!(p.book.walls[&id].total(), 300.);
    }
    assert!(record.commit(&mut p, epoch, &ids, &next).is_err());
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (d, b, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).unwrap();
    assert_eq!(wool(&d, &b).key, next.key());
    p.history(false);
    assert_eq!((p.doc.clone(), p.book.clone()), old);
    p.history(true);
    assert_eq!(wool(&p.doc, &p.book).key, next.key());
    Ok(())
}
#[test]
fn stoffe_ausnahmen_teilmenge_und_gleicher_name() -> R<()> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.furniture_demo()?;
    p.book.types.links.get_mut(&1).unwrap().local |= 1;
    let r = wool(&p.doc, &p.book);
    let pick = BTreeSet::from([r.uses[0].kind]);
    assert_eq!(r.uses[0].local, vec![1]);
    let separate = BTreeSet::from([Scope::Single(1)]);
    assert_eq!(r.totals(&separate).0, 1);
    let all = r.uses.iter().map(|u| u.kind).collect();
    assert_eq!(r.totals(&all).0, 4);
    let view = View::new(&p, &Context::default());
    assert!(view.selected.contains(&r.uses[0].kind));
    assert!(!view.selected.contains(&Scope::Single(1)));
    let mut next = r.key.value.clone();
    next.rho = 99.;
    next.source = "Synthetisch, andere Quelle".into();
    let card = Card::new(&next)?;
    let local = r.checked(&p.doc, &p.book, &separate, &card)?;
    assert_eq!(local.types, p.book.types);
    assert_eq!(local.walls[&1].layer_material(1), Some(&next));
    assert_eq!(local.walls[&3], p.book.walls[&3]);
    let changed = r.checked(&p.doc, &p.book, &pick, &card)?;
    for id in 1..=4 {
        assert_eq!(changed.walls[&id] != p.book.walls[&id], id == 3);
    }
    let original = p.doc.clone();
    p.try_commit_all(original, changed, true)?;
    assert!(p
        .material_report("Wo ist Mineralwolle verbaut?")
        .unwrap()
        .contains("Mehrere"));
    assert!(p.material_report("Wo ist die Küche?").is_none());
    assert!(r.checked(&p.doc, &p.book, &pick, &card).is_err());
    Ok(())
}
#[test]
fn stoffe_datei_rolle_und_pruefsumme() -> R<()> {
    let mut e = Library::examples().remove(0);
    let mut m = e.materials[1].clone();
    m.source = "Test".into();
    m.rho = 77.3;
    let card = Card::new(&m)?;
    let dir = std::env::temp_dir().join(crate::ausgabe::uid());
    std::fs::create_dir(&dir).unwrap();
    let path = card.save(&dir)?;
    assert!(card.save(&dir).is_err());
    let loaded = Card::read(&path)?;
    assert_eq!(Card::scan(&dir)?, (vec![card.clone()], 0));
    assert_eq!(loaded, card);
    assert!(loaded.replace(&e, 2).is_err());
    let next = loaded.replace(&e, 1)?;
    assert_eq!(next.materials[1], m);
    assert!(next.wall.r_db.is_none() && next.wall.r_source.is_none());
    assert_eq!(next.wall.mm, e.wall.mm);
    let mut altered = loaded;
    altered.value.mu += 1.;
    std::fs::write(&path, serde_json::to_vec(&altered).unwrap()).unwrap();
    assert!(Card::read(&path).is_err());
    assert_eq!(Card::scan(&dir)?, (vec![], 1));
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
    m.lambda = 0.;
    assert!(Card::new(&m).is_err());
    let key = Key::at(&e, 1);
    e.materials[1].rho += 1.;
    assert_eq!(key.layer(&e), None);
    Ok(())
}

/// BIM-27: Innenwand mit 220 mm Stahlbeton und 2 × 10 mm Putz. Von Hand:
/// 0,02 / 0,7 + 0,22 / 2,2 = 0,128571 m²K/W.
#[test]
fn stoffe_betoninnenwand_mit_waermewiderstand() -> R<()> {
    use crate::analyse::raumhuelle::{Aufbau, Raumhuelle};
    use crate::detail::material::System;
    let mut s = Spec::default();
    s.set_partition(true);
    (s.outside, s.inside, s.core) = (10., 10., 220.);
    s.assign_material(System::Reinforced);

    // Der Baustoff des Kerns muss zur Tragschicht passen.
    s.interior = Some(Box::new(Interior::example()));
    assert!(s.range().is_err());
    s.interior = Some(Box::new(Interior::beispiel(System::Reinforced)));
    s.range()?;
    assert_eq!(s.layer_material(2).unwrap().role, "REINFORCED_CONCRETE");

    let mut d = crate::beispiel::haus();
    let mut b = Book::default();
    let innen = |d: &Doc, b: &Book| {
        let h = Raumhuelle::lesen(d, b);
        let t = h.zonen.iter().flat_map(|z| &z.teile).find(|t| t.key.starts_with("I-")).cloned();
        t.expect("Innenwand zwischen zwei Räumen")
    };
    let t = innen(&d, &b);
    let id: u32 = t.key[2..].parse().unwrap();
    assert!(t.aufbau.is_none());
    d.items.iter_mut().find(|i| i.id == id).unwrap().thick = 0.24;
    b.walls.insert(id, s.clone());
    match innen(&d, &b).aufbau {
        Some(Aufbau::Schichten { r, .. }) => assert!((r - 0.128571).abs() < 1e-6, "{r}"),
        a => panic!("{a:?}"),
    }

    // Ein anderer Kern löst nur die Zuordnung des Kerns.
    s.kern_wechseln(System::Clt);
    s.range()?;
    assert!(s.layer_material(2).is_none());
    assert_eq!(s.layer_material(3).unwrap().role, "INTERIOR_PLASTER");
    Ok(())
}
