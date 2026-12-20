use super::*;
fn send(p: &mut Plan, s: &str) -> R<String> {
    match p.cabinet_task(s, false) {
        Some(Task::Done(out)) => out,
        _ => panic!("Kein lokaler Auftrag {s}"),
    }
}
fn focus(p: &Plan) -> &Target {
    p.furnishing.cabinet.focus.as_ref().unwrap()
}

#[test]
fn schrank_breite_anteile_fest_und_grenzen() -> R<()> {
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.cabinet_perspective(false)?;
    let mut f = focus(&p).piece.clone();
    let a = f.asset.as_mut().unwrap();
    a.bays[1].fixed_mm = Some(480);
    a.bays[0].weight = 200;
    for w in [1800., 1950., 2350.] {
        let widths = a.widths(w, 19.).map_err(|e| e.message(false))?;
        assert_eq!(widths[1], 480.);
        assert!((widths[0] - 2. * widths[2]).abs() < 1e-8);
        assert!((widths.iter().sum::<f64>() + 4. * 19. - w).abs() < 1e-8);
    }
    a.bays[0].fixed_mm = Some(600);
    a.bays[2].fixed_mm = Some(644);
    assert!(a.widths(1800., 19.).is_ok());
    assert!(a.widths(1801., 19.).is_err());
    assert!(a.widths(1799., 19.).is_err());
    a.bays[2].fixed_mm = None;
    assert!(a.widths(1206., 19.).is_ok());
    assert!(a.widths(1205., 19.).is_err());
    a.bays[0].fixed_mm = Some(49);
    assert!(validate(&[f], None).is_err());
    Ok(())
}

#[test]
fn schrank_breite_speichern_und_dialog() -> R<()> {
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.cabinet_perspective(false)?;
    let base = p.book.volumes.furniture.clone();
    assert!(!serde_json::to_string(&base).unwrap().contains("fixed_mm"));
    let cmd = "Mach diese Spalte 48 cm breit.";
    let Some(Task::Astra(a)) = p.cabinet_task(cmd, true) else {
        panic!()
    };
    for json in [
        r#"{"lichte_mm":48}"#,
        r#"{"breite_auto":true}"#,
        r#"{"lichte_mm":480,"front":"links"}"#,
    ] {
        assert!(a.apply(&mut p, Change::decode(json)?).is_err());
    }
    a.apply(&mut p, Change::decode(r#"{"lichte_mm":480}"#)?)?;
    let via_agent = p.book.volumes.furniture.clone();
    p.undo_cabinet(false)?;
    assert_eq!(base, p.book.volumes.furniture);
    send(&mut p, "In questa colonna larghezza netta a 480 mm")?;
    assert_eq!(via_agent, p.book.volumes.furniture);
    let s = send(&mut p, "In dieser Spalte Maße?")?;
    assert!(s.contains("fest 480 mm"), "{s}");
    let target = focus(&p);
    assert_eq!(target.bay().fixed_mm, Some(480));
    let f = &target.piece;
    // 1800 - 4*19 - 480 = 1244. Mittelfach von 660 bis 1140 mm.
    let solids = f.solids(None);
    assert!(solids
        .iter()
        .any(|s| (s.bounds[0] - 660.).abs() < 1e-6 && (s.bounds[3] - 1140.).abs() < 1e-6));
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (_, b, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).unwrap();
    assert_eq!(b.volumes.furniture, via_agent);
    send(
        &mut p,
        "Dupliziere diese Spalte rechts und drei Schubladen unten",
    )?;
    let target = focus(&p);
    let bays = &target.piece.asset.as_ref().unwrap().bays;
    assert_eq!(bays[1].fixed_mm, Some(480));
    assert_eq!(bays[2].fixed_mm, Some(480));
    assert_eq!(target.column, 2);
    send(&mut p, "In questa colonna larghezza automatica")?;
    assert_eq!(focus(&p).bay().fixed_mm, None);
    assert_eq!(
        focus(&p).piece.asset.as_ref().unwrap().bays[1].fixed_mm,
        Some(480)
    );
    p.undo_cabinet(true)?;
    p.undo_cabinet(false)?;
    assert_eq!(via_agent, p.book.volumes.furniture);
    send(&mut p, "In dieser Spalte Breite wieder automatisch")?;
    assert_eq!(base, p.book.volumes.furniture);
    Ok(())
}

#[test]
fn schrank_breite_unmoegliche_teilung_bleibt_unveraendert() -> R<()> {
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    p.cabinet_perspective(false)?;
    let base = p.book.volumes.furniture.clone();
    for cmd in [
        "lichte Breite 480",
        "Breite 0 cm",
        "Breite 49 mm",
        "Breite 480 mm und Breite automatisch",
        "Breite 60 cm oder vier Böden",
        "Breite 6554 cm",
    ] {
        send(
            &mut p,
            "Schrank im EG Schlafen eins Spalte zwei Aufteilung?",
        )?;
        assert!(matches!(
            p.cabinet_task(&format!("In dieser Spalte {cmd}"), true),
            Some(Task::Done(Err(_)))
        ));
    }
    send(
        &mut p,
        "Schrank im EG Schlafen eins Spalte zwei Aufteilung?",
    )?;
    let failed = send(
        &mut p,
        "Dupliziere diese Spalte rechts und lichte Breite 1600 mm und drei Schubladen",
    )
    .unwrap_err();
    assert!(failed.contains("50 mm"), "{failed}");
    assert_eq!(p.book.volumes.furniture, base);
    assert!(p.cabinet_step().is_none());
    assert_eq!(focus(&p).column, 1);
    send(&mut p, "In dieser Spalte lichte Breite auf 480 mm")?;
    assert_eq!(focus(&p).bay().fixed_mm, Some(480));
    Ok(())
}
