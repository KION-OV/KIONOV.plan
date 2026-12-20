use super::*;
#[test]
fn schrank_3d_keine_zusatzwerte() -> R<()> {
    let invalid = Change::decode(r#"{"winkel_grad":55,"front":"offen"}"#)?;
    assert!(!invalid.supported_by("cambia angolo di apertura a 55 gradi"));
    let invented = Change::decode(r#"{"auszug_prozent":70,"schubladen":5}"#)?;
    assert!(!invented.supported_by("bitte den auszugsweg auf 70 % setzen"));
    Ok(())
}
fn send(p: &mut Plan, s: &str) -> R<String> {
    match p.cabinet_task(s, false) {
        Some(Task::Done(out)) => out,
        _ => panic!("Kein lokaler Auftrag {s}"),
    }
}

#[test]
fn schrank_3d_freiraum_und_sprache() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    let base = p.book.volumes.furniture.clone();
    let json = serde_json::to_string(&base).unwrap();
    assert!(!json.contains("\"pull\":"));
    let load: Vec<Piece> = serde_json::from_str(&json).unwrap();
    assert_eq!(base, load);
    let out = send(
        &mut p,
        "In dieser Spalte Öffnungswinkel auf 60° und drei Schubladen unten und Auszugsweg auf 75 %",
    )?;
    assert!(out.contains("60°") && out.contains("75 %"), "{out}");
    let manual = p.book.volumes.furniture.clone();
    assert!(send(&mut p, "In dieser Spalte Maße?")?.contains("465 mm"));
    let Some(Task::Done(r)) = p.cabinet_task("In dieser Spalte Freiraum?", true) else {
        panic!()
    };
    assert!(r?.contains("Keine Kollision"));
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (_, b, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).unwrap();
    assert_eq!(b.volumes.furniture, manual);
    p.undo_cabinet(false)?;
    assert_eq!(p.book.volumes.furniture, base);
    let italian="In questa colonna angolo di apertura a 60 gradi e tre cassetti in basso e estrazione al 75 %";
    let Some(Task::Astra(a)) = p.cabinet_task(italian, true) else {
        panic!()
    };
    assert!(a
        .apply(
            &mut p,
            Change::decode(
                r#"{"winkel_grad":65,"auszug_prozent":75,"schubladen":3,"block_oben":false}"#
            )?
        )
        .is_err());
    assert_eq!(base, p.book.volumes.furniture);
    a.apply(
        &mut p,
        Change::decode(
            r#"{"winkel_grad":60,"auszug_prozent":75,"schubladen":3,"block_oben":false}"#,
        )?,
    )?;
    assert_eq!(manual, p.book.volumes.furniture);
    p.undo_cabinet(true)?;
    send(&mut p, italian)?;
    assert_eq!(manual, p.book.volumes.furniture);
    p.undo_cabinet(false)?;
    for s in [
        "Öffnungswinkel 91 Grad",
        "Auszugsweg 70 %",
        "offen und Öffnungswinkel 45 Grad",
        "Schubladen unten Auszugsweg 10 mm",
    ] {
        p.cabinet_perspective(false)?;
        assert!(send(&mut p, &format!("In dieser Spalte {s}")).is_err());
    }
    Ok(())
}

#[test]
fn schrank_3d_hocker_unter_auszug() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    let mut f = p.furnishing.cabinet.focus.as_ref().unwrap().piece.clone();
    f.automatic = false;
    let mut stool = Piece::new(Family::Chair, f.level.clone());
    stool.centre = f.centre + normal(f.axis()) * (f.size[1] / 2. + 0.34);
    stool.offset = f.offset;
    stool.size = [0.16, 0.16, 0.40];
    let room = planung::spaces(&p.doc, &p.book)
        .into_iter()
        .find(|r| r.contains(f.centre))
        .unwrap();
    p.book.volumes.furniture = vec![f.clone(), stool.clone()];
    p.pick_model_cabinet(Some(Pick::surface(&f, f.centre)));
    let cmd = "In dieser Spalte offen und drei Schubladen oben und Auszugsweg 80 %";
    send(&mut p, cmd)?;
    let above = p.book.volumes.furniture.clone();
    let mut below = above[0].clone();
    below.asset.as_mut().unwrap().bays[1]
        .stack
        .as_mut()
        .unwrap()
        .above = false;
    assert!(room
        .opening_conflict(&above[0], &p.doc, &p.book, &above)
        .is_none());
    let step = p.cabinet_step();
    let msg = send(&mut p, "In dieser Spalte unten").unwrap_err();
    assert!(
        msg.contains("Spalte 2") && msg.contains("Auszug") && msg.contains(stool.name()),
        "{msg}"
    );
    assert_eq!(above, p.book.volumes.furniture);
    assert_eq!(step, p.cabinet_step());
    assert!(!room.fits(&stool, &p.doc, &p.book, &[below.clone()], false));
    assert!(room.fits(&stool, &p.doc, &p.book, &above, false));
    let mut other = stool.clone();
    other.level = "anderes-geschoss".into();
    assert!(room
        .opening_conflict(&below, &p.doc, &p.book, &[other])
        .is_none());
    send(&mut p, "In dieser Spalte unten und Auszugsweg 25 %")?;
    let now = &p.book.volumes.furniture[0];
    assert_eq!(now.front_reach_mm(1), 155);
    assert!(room.fits(now, &p.doc, &p.book, &p.book.volumes.furniture, false));
    let short = p.book.volumes.furniture.clone();
    assert!(send(&mut p, "Schublade 1 Auszugsweg 80 %").is_err());
    assert_eq!(short, p.book.volumes.furniture);
    send(&mut p, "Schublade 3 Auszugsweg 80 %")?;
    let long = &p.book.volumes.furniture[0];
    assert_eq!(long.front_reach_mm(1), 496);
    let mut drawn = 0_f64;
    long.opening_lines(1, |line| {
        for pt in line {
            drawn = drawn.max(dot(pt - long.centre, normal(long.axis())) - 0.5 * long.size[1]);
        }
    });
    assert!(drawn > 0.46 && drawn <= 0.496001);
    p.undo_cabinet(false)?;
    assert_eq!(short, p.book.volumes.furniture);
    let Some(Task::Done(out)) = p.cabinet_task("In dieser Spalte Auszugsweg maximieren", true)
    else {
        panic!()
    };
    let msg = out?;
    assert!(msg.contains("41 %"), "{msg}");
    let fit = p.book.volumes.furniture.clone();
    assert!(send(&mut p, "In dieser Spalte Auszugsweg 42 %").is_err());
    assert_eq!(fit, p.book.volumes.furniture);
    p.undo_cabinet(false)?;
    assert_eq!(short, p.book.volumes.furniture);
    send(&mut p, "In questa colonna massimizza l’estrazione")?;
    assert_eq!(fit, p.book.volumes.furniture);
    p.undo_cabinet(false)?;
    p.undo_cabinet(false)?;
    assert_eq!(above, p.book.volumes.furniture);
    Ok(())
}
