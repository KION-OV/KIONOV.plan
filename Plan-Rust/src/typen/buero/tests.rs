use super::*;
use crate::detail::{decode, encode};
use crate::typen::tests::project;

fn inner(d: &Doc, b: &Book) -> Edit {
    let mut e = Edit::start(d, b, Kind::Wall, None, Some(3));
    let mut spec = Spec::default();
    spec.core = 250.;
    spec.set_partition(true);
    e.def.name = "Ziegel 25".into();
    e.bind_assembly(&spec);
    for r in &mut e.rows {
        r.selected = r.item.id == 3
    }
    e
}
#[test]
fn buero_stand_mit_versionen_und_ausnahmen() -> R<()> {
    let dir = std::env::temp_dir().join(crate::ausgabe::uid());
    fs::create_dir(&dir).unwrap();
    let (d, b) = project();
    let mut e = inner(&d, &b);
    let path = e.publish(&dir, false)?;
    let v1 = Stand::read(&path)?;
    assert_eq!(v1.assembly.mm(), 280.);
    assert_eq!(v1.assembly.spec().core, 250.);
    assert!(v1.assembly.spec().partition());
    assert!(e.publish(&dir, false).is_err());
    let mut second = Edit::start(&d, &b, Kind::Wall, None, Some(3));
    for r in &mut second.rows {
        r.selected = matches!(r.item.id, 3 | 4);
        if r.item.id == 4 {
            r.local = 1;
        }
    }
    let height = second.def.mm[1];
    second.import(v1.clone())?;
    assert_eq!(second.def.mm[1], height);
    let original = second.trial(&d, &b)?;
    let copy = encode(&original.doc, &original.book);
    assert!(!copy.contains(dir.to_str().unwrap()));
    let mut s = v1.assembly.spec();
    s.core = 240.;
    e.def.name = "Ziegel 24".into();
    e.def.assembly = Some(Assembly::from_spec(&s));
    e.def.mm[0] = 270.;
    let path2 = e.publish(&dir, false)?;
    let v2 = Stand::read(&path2)?;
    assert_eq!(v2.number(), 2);
    let mut shelf = Shelf::scan(&dir)?;
    assert_eq!(shelf.matches().next().unwrap().number(), 2);
    shelf.search = "mauerwerk 250".into();
    assert_eq!(shelf.matches().collect::<Vec<_>>(), vec![&v1]);
    assert_eq!(Stand::read(&path)?, v1);
    assert!(v2.save(&dir).is_err());
    let mut corrupted = v2.clone();
    corrupted.assembly = Assembly::from_spec(&Spec::default());
    assert!(corrupted.check().is_err());
    let (doc, book) = decode(copy.as_bytes())?;
    assert!(book.types.label(3).unwrap().contains("V1"));
    assert_eq!(book.walls[&3].core, 250.);
    assert_eq!(find(&doc, 11).unwrap().thick, 0.28);
    let mut update = Edit::start(&doc, &book, Kind::Wall, Some(1), Some(3));
    update.def.name = "Eigene Variante".into();
    assert!(update.import(v2.clone()).is_err());
    update.def.name = "Ziegel 25".into();
    let unrelated = update.def.new_release(true)?;
    assert!(update.import(unrelated).is_err());
    update.import(v2)?;
    assert!(update.import(v1).is_err());
    let next = update.trial(&doc, &book)?;
    assert_eq!(next.book.walls[&3].core, 240.);
    assert_eq!(find(&next.doc, 11).unwrap().thick, 0.27);
    assert_eq!(find(&next.doc, 4), find(&doc, 4));
    let mut p = Plan::new(&Context::default());
    p.load_project(doc, book, "Büroprobe");
    p.try_commit_all(next.doc, next.book, true)?;
    assert!(p.book.types.label(3).unwrap().contains("V2"));
    p.history(false);
    assert!(p.book.types.label(3).unwrap().contains("V1"));
    let file = dir.join("Wand.kplan");
    p.save_to(&file, "kplan")?;
    fs::remove_file(path).unwrap();
    fs::remove_file(path2).unwrap();
    let (d, b, _) = crate::modellkern::load(&file)?;
    assert_eq!((&d, &b), (&p.doc, &p.book));
    drop(p);
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
    assert!(decode(copy.as_bytes())?
        .1
        .types
        .label(3)
        .unwrap()
        .contains("V1"));
    Ok(())
}

#[test]
fn buero_aufbau_im_editor_ohne_daemmung() -> R<()> {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 620.)] {
        let ctx = Context::default();
        let mut p = Box::new(Plan::new(&ctx));
        let (d, b) = project();
        p.load_project(d, b, "Wandprobe");
        p.sel = Some(3);
        p.open_types();
        let mut e = inner(&p.doc, &p.book);
        e.def.office = Some(Box::new(e.def.new_release(false)?));
        p.types.edit = Some(e);
        let mut labels = Vec::new();
        for _ in 0..5 {
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| p.ui(ctx),
            );
            labels = out
                .shapes
                .into_iter()
                .filter_map(|s| {
                    if let Shape::Text(t) = s.shape {
                        s.clip_rect
                            .contains(t.pos + t.galley.size() * 0.5)
                            .then(|| t.galley.text().to_owned())
                    } else {
                        None
                    }
                })
                .collect();
        }
        let e = p.types.edit.as_ref().unwrap();
        assert_eq!(e.def.mm[0], 280.);
        assert!(e.def.assembly.as_ref().unwrap().spec().partition());
        assert!(
            labels.iter().any(|s| s == "Version laden …"),
            "{size:?} {labels:?}"
        );
        assert!(labels.iter().any(|s| s == "Typ übernehmen"));
        assert!(e.trial(&p.doc, &p.book).is_ok());
    }
    Ok(())
}
#[test]
fn buero_hanghaus_moebelkollision() -> R<()> {
    let mut p = Box::new(Plan::new(&Context::default()));
    // Ursprünglicher Fall ohne Schichtbindung, danach H1 mit Katalogwänden.
    p.room_design_case()?;
    p.furnish_floor(false)?;
    probe_stellplaetze(&mut p, false)?;
    p.furniture_demo()?;
    probe_stellplaetze(&mut p, true)
}

fn probe_stellplaetze(p: &mut Plan, catalogued: bool) -> R<()> {
    let original = p.book.volumes.furniture.clone();
    let mut hits = 0;
    for wall in p.doc.items.iter().filter(|w| w.kind == Kind::Wall) {
        let mut e = Edit::start(&p.doc, &p.book, Kind::Wall, None, Some(wall.id));
        e.def.mm[0] = 520.;
        for r in &mut e.rows {
            r.selected = r.item.id == wall.id;
        }
        if catalogued && wall.id <= 4 {
            assert!(e.trial(&p.doc,&p.book).is_err(),"Keine pauschale Dicke bei bestehendem Wanddetail");
            e.def.assembly=Some(Assembly::from_spec(&Spec::for_wall(520.)));
        }
        if let Ok(preview) = e.trial(&p.doc, &p.book) {
            for msg in &preview.changes.furniture {
                assert!(msg.contains("Stellplatz prüfen"));
                assert_eq!(preview.book.volumes.furniture, original);
                hits += 1;
                println!("W-{} {msg}", wall.id);
            }
        }
    }
    assert!(hits >= 7);
    assert_eq!(p.book.volumes.furniture, original);
    let mut edit = Edit::start(&p.doc, &p.book, Kind::Wall, None, Some(9));
    edit.def.mm[0] = 280.;
    for r in &mut edit.rows {
        r.selected = r.item.id == 9;
    }
    let before = p.doc.clone();
    let preview = edit.trial(&p.doc, &p.book)?;
    assert_eq!(preview.changes.shift.moves.len(), 3);
    assert!(preview.changes.shift.blocked.is_empty());
    assert_eq!(preview.book.volumes.furniture, original);
    p.accept_kind(preview)?;
    assert_ne!(p.book.volumes.furniture, original);
    p.history(false);
    assert_eq!(p.book.volumes.furniture, original);
    assert_eq!(p.doc, before);
    Ok(())
}
