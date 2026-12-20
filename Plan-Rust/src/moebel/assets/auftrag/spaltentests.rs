use super::*;

fn send(p: &mut Plan, s: &str) -> R<String> {
    match p.cabinet_task(s, false) {
        Some(Task::Done(out)) => out,
        _ => panic!("Kein lokaler Auftrag {s}"),
    }
}

fn current(p: &Plan) -> &Target {
    p.furnishing.cabinet.focus.as_ref().unwrap()
}

#[test]
fn schrank_spiegel_griffe_und_anschlag() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    send(&mut p, "In dieser Spalte vier Regalböden und drei Schubladen unten und Anschlag links und Griffposition 23 Prozent von links")?;
    send(&mut p, "Schublade 2 Griffposition 60 Prozent von links")?;
    send(&mut p, "Den dritten Regalboden Rücksprung 4 cm")?;
    let initial = current(&p).clone();
    send(&mut p, "Spiegle diese Spalte")?;
    let mut expected = initial.bay().clone();
    expected.front = Front::Right;
    expected.grip_x = Some(77);
    expected.drawers.get_mut(&2).unwrap().x = Some(40);
    assert_eq!(current(&p).bay(), &expected);
    assert_eq!(current(&p).bay().drawer(1).x(&expected), Some(77));
    send(&mut p, "Specchia questa colonna")?;
    assert_eq!(current(&p).piece, initial.piece);
    send(&mut p, "Duplica questa colonna speculare a sinistra")?;
    assert_eq!(current(&p).column, 1);
    assert_eq!(current(&p).bay(), &expected);
    let before = current(&p).piece.clone();
    let Some(Task::Astra(a)) = p.cabinet_task("Spiegle den ganzen Schrank", true) else {
        panic!()
    };
    for bad in [
        r#"{"anordnung":"spiegeln"}"#,
        r#"{"anordnung":"schrank_spiegeln","boeden":1}"#,
    ] {
        assert!(a.apply(&mut p, Change::decode(bad)?).is_err());
        a.valid(&p)?;
    }
    a.apply(
        &mut p,
        Change::decode(r#"{"anordnung":"schrank_spiegeln"}"#)?,
    )?;
    assert_eq!(current(&p).column, 2);
    assert_eq!(current(&p).bay(), initial.bay());
    p.undo_cabinet(false)?;
    assert_eq!(current(&p).piece, before);
    assert!(send(&mut p, "In dieser Spalte ganzen Schrank spiegeln").is_err());
    Ok(())
}

#[test]
fn schrank_spiegel_geometrie() {
    let mut n = 0;
    for spec in ALL.iter().filter(|s| !s.layout.is_empty()) {
        n += 1;
        let f = Piece::preset(spec, String::new());
        let mut a = *f.asset.clone().unwrap();
        let len = a.bays.len();
        for (i, b) in a.bays.iter_mut().enumerate() {
            b.weight = 95 + i as u16 * 5;
            b.grip_x = Some(23);
            if b.counts().1 > 0 {
                b.drawers.entry(1).or_default().x = Some(0);
            }
        }
        let points = |a: &Asset, opened, mirror: bool| {
            let mut out = Vec::new();
            for part in koerper::build(&f, a, spec.form, opened) {
                part.triangles(|tri, color| {
                    for [x, y, z] in tri {
                        let x = if mirror { 1000. * f.size[0] - x } else { x };
                        out.push(([x, y, z], color))
                    }
                });
            }
            out.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap());
            out.dedup();
            out
        };
        let mut copy = a.clone();
        assert_eq!(
            BayLayout::SchrankSpiegeln.apply(&mut copy, 0),
            Some(len - 1)
        );
        for open in std::iter::once(None).chain((0..len).map(Some)) {
            let left = points(&a, open, true);
            let right = points(&copy, open.map(|i| len - 1 - i), false);
            // Keine Quantisierung an einer Rundungsgrenze. Koordinaten direkt in mm prüfen.
            const EPS: f64 = 1e-7;
            assert!(!left.is_empty());
            for (from, to) in [(&left, &right), (&right, &left)] {
                for (pt, color) in from {
                    let start = to.partition_point(|(q, _)| q[0] < pt[0] - EPS);
                    assert!(
                        to[start..]
                            .iter()
                            .take_while(|(q, _)| q[0] <= pt[0] + EPS)
                            .any(|(q, c)| c == color
                                && (q[1] - pt[1]).abs() <= EPS
                                && (q[2] - pt[2]).abs() <= EPS),
                        "{} {open:?} {pt:?} {color:?}",
                        spec.key
                    );
                }
            }
        }
        assert_eq!(
            BayLayout::SchrankSpiegeln.apply(&mut copy, len - 1),
            Some(0)
        );
        assert_eq!(copy, a);
    }
    assert_eq!(n, 35);
}

#[test]
fn schrank_spalten_kopie_speichern_und_bewegen() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    send(&mut p,"In dieser Spalte vier Regalböden und drei Schubladen unten und Anschlag links und Griff 65 Prozent")?;
    send(
        &mut p,
        "In dieser Spalte Regalboden 1 auf 250 mm und Fuge 1 auf 100 mm",
    )?;
    let original = current(&p).clone();
    let base = p.book.volumes.furniture.clone();
    send(&mut p, "Duplica questa colonna a sinistra")?;
    let mut bays = original.piece.asset.as_ref().unwrap().bays.clone();
    bays.insert(1, original.bay().clone());
    assert_eq!(current(&p).column, 1);
    assert_eq!(current(&p).piece.size, original.piece.size);
    assert_eq!(current(&p).piece.asset.as_ref().unwrap().bays, bays);
    send(&mut p, "In dieser Spalte Anschlag rechts")?;
    bays[1] = current(&p).bay().clone();
    assert_ne!(bays[1], bays[2]);
    for (cmd, to) in [
        ("Verschiebe diese Spalte nach rechts", 2),
        ("Sposta questa colonna a sinistra", 1),
    ] {
        send(&mut p, cmd)?;
        bays.swap(1, 2);
        assert_eq!(current(&p).column, to);
        assert_eq!(current(&p).piece.asset.as_ref().unwrap().bays, bays);
    }
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (_, b, _) = crate::modellkern::load(&file)?;
    std::fs::remove_file(file).unwrap();
    assert_eq!(b.volumes.furniture, p.book.volumes.furniture);
    for _ in 0..4 {
        p.undo_cabinet(false)?;
    }
    assert_eq!(p.book.volumes.furniture, base);
    Ok(())
}

#[test]
fn schrank_spalten_leer_einfuegen_und_entfernen() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    for (cmd, to, n, remove) in [
        (
            "Füge rechts daneben eine leere Spalte ein und vier Regalböden",
            2,
            4,
            "Entferne diese Spalte",
        ),
        (
            "Inserisci una colonna vuota a sinistra",
            1,
            0,
            "Elimina questa colonna",
        ),
    ] {
        let before = p.book.volumes.furniture.clone();
        send(&mut p, cmd)?;
        let inserted = p.book.volumes.furniture.clone();
        assert_eq!(current(&p).column, to);
        assert_eq!(current(&p).bay().counts(), (n, 0));
        assert_eq!(current(&p).bay().front, Front::Open);
        send(&mut p, remove)?;
        assert!(p.furnishing.cabinet.focus.is_none());
        assert!(send(&mut p, "In dieser Spalte zwei Regalböden").is_err());
        p.undo_cabinet(false)?;
        assert_eq!(current(&p).column, to);
        assert_eq!(p.book.volumes.furniture, inserted);
        p.undo_cabinet(false)?;
        assert_eq!(p.book.volumes.furniture, before);
    }
    Ok(())
}

#[test]
fn schrank_spalten_grenzen_und_falsche_richtung() -> R<()> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    let before = p.book.volumes.furniture.clone();
    let Some(Task::Astra(a)) = p.cabinet_task("Dupliziere diese Spalte rechts", true) else {
        panic!()
    };
    for json in [
        r#"{"anordnung":"kopie_links"}"#,
        r#"{"anordnung":"kopie_rechts","front":"rechts"}"#,
        r#"{"anordnung":"entfernen"}"#,
    ] {
        assert!(a.apply(&mut p, Change::decode(json)?).is_err());
    }
    for cmd in [
        "Dupliziere diese Spalte rechts und links",
        "Verschiebe diese Spalte nach rechts und 13 Schubladen",
        "Dupliziere diese Spalte rechts und Regalboden 1 auf 9999 mm",
    ] {
        send(
            &mut p,
            "Schrank im EG Schlafen eins Spalte zwei Aufteilung?",
        )?;
        assert!(send(&mut p, cmd).is_err());
        assert_eq!(p.book.volumes.furniture, before);
        assert!(p.cabinet_step().is_none());
    }
    let mut a = a.piece.asset.unwrap();
    for n in [1, 10] {
        a.bays.resize(n, a.bays[0].clone());
        let original = a.clone();
        assert!(BayLayout::NachLinks.apply(&mut a, 0).is_none());
        assert!(BayLayout::NachRechts.apply(&mut a, n - 1).is_none());
        let op = if n == 1 {
            BayLayout::Entfernen
        } else {
            BayLayout::KopieRechts
        };
        assert!(op.apply(&mut a, 0).is_none());
        assert_eq!(original, a);
    }
    Ok(())
}
