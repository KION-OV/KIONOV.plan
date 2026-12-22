use super::*;

#[test]
fn schrank_einzel_kurzlesung_bleibt_streng() {
    for (it, text, wrong) in [
        (
            false,
            "Kopiere diese Schublade nach oben.",
            "Kopiere diese Schublade nach unten.",
        ),
        (
            true,
            "Copia questo cassetto sopra.",
            "Copia questo cassetto sotto.",
        ),
    ] {
        assert!(fast_command([text.into(), text.into(), text.into()], it));
        assert!(!fast_command([text.into(), text.into(), wrong.into()], it));
    }
    for text in [
        "Entferne diese Schublade.",
        "Kopiere diese Schublade nicht nach oben.",
        "Kopiere diese Schublade nach oben?",
    ] {
        assert!(!fast_command(
            [text.into(), text.into(), text.into()],
            false
        ));
    }
    let raw = "Dieser Schublade, Auszugsmeg 50%.";
    let a = "Dieser Schublade, Auszugsweg 50%.";
    let b = "Dieser Schublade, Auszugsweg 50 Prozent.";
    assert!(pointed(a));
    assert!(fast_command([raw.into(), a.into(), b.into()], false));
    for (from, to) in [
        ("50", "60"),
        ("50", "5,0"),
        ("Schublade", "Schrank"),
        ("Auszugsweg", "Griffhöhe"),
        ("Prozent", "mm"),
        ("50", "nicht 50"),
    ] {
        assert!(!fast_command(
            [raw.into(), a.into(), b.replace(from, to)],
            false
        ));
    }
    assert!(!fast_command(
        [raw.replace("50", "60"), a.into(), b.into()],
        false
    ));
}

fn send(p: &mut Plan, s: &str) -> R<String> {
    let Some(Task::Done(out)) = p.cabinet_task(s, false) else {
        panic!("Kein Auftrag {s}")
    };
    out.map_err(|e| format!("{s} · {e}"))
}
fn focus(p: &Plan) -> &Target {
    p.furnishing.cabinet.focus.as_ref().unwrap()
}
fn house() -> R<Box<Plan>> {
    let c = eframe::egui::Context::default();
    let mut p = Box::new(Plan::new(&c));
    p.cabinet_perspective(false)?;
    send(&mut p,"In dieser Spalte vier Regalböden und drei Schubladen unten und Fuge 1 auf 160 mm und Boden 2 auf 800 mm von oben")?;
    Ok(p)
}
#[test]
fn schrank_rueckwand_dialog() -> R<()> {
    let mut p = house()?;
    send(&mut p, "Plattenstärken Korpus 22 mm und Rückwand 8 mm")?;
    let orig = focus(&p).piece.clone();
    assert!(serde_json::to_value(&orig).unwrap()["asset"]
        .get("back")
        .is_none());
    let Some(Task::Agent(target)) = p.cabinet_task("Teile die Rückwand nach Spalte 1 und 2.", true)
    else {
        panic!()
    };
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&target.payload()).unwrap()["art"],
        "rueckwand"
    );
    for bad in [
        json!({"rueckwand":"garnica"}),
        json!({"rueckwand":{"nach":[2]}}),
        json!({"rueckwand":{"nach":[1,2]},"schubladen":1}),
    ] {
        assert!(target
            .apply(&mut p, serde_json::from_value(bad).unwrap())
            .is_err());
        assert!(target.valid(&p).is_ok());
    }
    let actual = target.apply(
        &mut p,
        serde_json::from_value(json!({"rueckwand":{"nach":[1,2]}})).unwrap(),
    )?;
    assert!(actual.contains("603,67 + 592,67 + 603,67 mm"), "{actual}");
    assert_eq!(p.cabinet_step().unwrap().1, 0);
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let loaded = crate::modellkern::load(&file);
    std::fs::remove_file(file).unwrap();
    assert_eq!(loaded?.1.volumes.furniture, p.book.volumes.furniture);
    p.undo_cabinet(false)?;
    assert_eq!(focus(&p).piece, orig);
    let report = send(&mut p, "Dividi lo schienale per Garnica")?;
    assert!(report.contains("603,67 + 1196,33 mm"), "{report}");
    let split = focus(&p).piece.clone();
    send(&mut p, "Schienale intero")?;
    assert_eq!(focus(&p).piece, orig);
    send(&mut p, "Rückwand nach Spalte 1 teilen")?;
    assert_eq!(focus(&p).piece, split);
    send(&mut p, "Rückwand je Spalte")?;
    assert!(send(&mut p, "Spessori pannelli?")?.contains("38 pannelli"));
    Ok(())
}
#[test]
fn schrank_platten_im_haus() -> R<()> {
    let mut p = house()?;
    send(&mut p, "Den dritten Regalboden Rücksprung 4 cm")?;
    let orig = focus(&p).piece.clone();
    assert!(!serde_json::to_string(&orig).unwrap().contains("\"boards\""));
    let order =
        "Plattenstärken Korpus 22 mm und Front 20 mm und Rückwand 8 mm und Regalböden 25 mm";
    let Some(Task::Agent(target)) = p.cabinet_task(order, true) else {
        panic!()
    };
    let payload: serde_json::Value = serde_json::from_str(&target.payload()).unwrap();
    assert_eq!(
        payload,
        json!({"art":"platten","auftrag":order.to_lowercase()})
    );
    for bad in [
        json!({"platten_mm":{"case_mm":22}}),
        json!({"platten_mm":{},"boeden":1}),
        json!({"boeden":1}),
    ] {
        assert!(target
            .apply(&mut p, serde_json::from_value(bad).unwrap())
            .is_err());
        assert_eq!(
            p.book.volumes.furniture.iter().find(|f| f.id == orig.id),
            Some(&orig)
        );
    }
    let c = serde_json::from_value(
        json!({"platten_mm":{"case_mm":22,"front_mm":20,"shelf_mm":25,"back_mm":8}}),
    )
    .unwrap();
    target.apply(&mut p, c)?;
    let edited = focus(&p).piece.clone();
    assert_eq!(edited.size, orig.size);
    assert!(target.valid(&p).is_err());
    assert_eq!(p.cabinet_step().unwrap().1, 0);
    assert!(send(&mut p, "In dieser Spalte Maße?")?.contains("570.7 mm"));
    assert!(send(&mut p, "Plattenstärken?")?.contains("Front 20 mm"));
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let loaded = crate::modellkern::load(&file);
    std::fs::remove_file(file).unwrap();
    assert_eq!(loaded?.1.volumes.furniture, p.book.volumes.furniture);
    send(&mut p, "Spessori pannelli automatici")?;
    assert_eq!(focus(&p).piece, orig);
    p.undo_cabinet(false)?;
    assert_eq!(focus(&p).piece, edited);
    p.undo_cabinet(false)?;
    assert_eq!(focus(&p).piece, orig);
    for bad in [
        "Plattenstärken Korpus 52 mm",
        "Plattenstärken Front 0 mm",
        "Plattenstärken Front 20 mm und Front 18 mm",
        "Plattenstärken nicht Front 20 mm",
        "Plattenstärken Rückwand 10 mm?",
        "In dieser Spalte Plattenstärken Korpus 20 mm",
    ] {
        assert!(send(&mut p, bad).is_err(), "{bad}");
        assert!(p.book.volumes.furniture.contains(&orig));
    }
    Ok(())
}
#[test]
fn schrank_reihen_zeigen_und_zuordnung() -> R<()> {
    let mut p = house()?;
    send(&mut p, "Schublade 2 Griff Knopf und Auszugsweg 45 Prozent")?;
    send(&mut p, "Schublade 3 Griff senkrecht")?;
    send(&mut p, "Regalboden 3 Rücksprung 4 cm")?;
    let before = focus(&p).piece.clone();
    let original = focus(&p).bay().clone();
    let pick = p.drawer_pick(2).unwrap();
    let text = "Kopiere diese Schublade nach oben.";
    assert!(pointed(text));
    let Some(Task::Agent(t)) = p.cabinet_task_at(text, true, Some(pick.clone())) else {
        panic!()
    };
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&t.payload()).unwrap(),
        json!({"art":"reihe","auftrag":"schublade 2 darüber kopieren"})
    );
    for wrong in [
        json!({"reihe":{"nr":1,"teil":"schublade","aktion":"kopie_oben"}}),
        json!({"reihe":{"nr":2,"teil":"schublade","aktion":"unten"}}),
        json!({"reihe":{"nr":2,"teil":"schublade","aktion":"kopie_oben"},"schubladen":5}),
        json!({"schubladen":4}),
    ] {
        assert!(t
            .apply(&mut p, serde_json::from_value(wrong).unwrap())
            .is_err());
        assert!(t.valid(&p).is_ok());
    }
    t.apply(
        &mut p,
        serde_json::from_value(json!({"reihe":{"nr":2,"teil":"schublade","aktion":"kopie_oben"}}))
            .unwrap(),
    )?;
    let b = focus(&p).bay();
    assert_eq!(b.counts(), (4, 4));
    assert_eq!(b.drawer(3), original.drawer(2));
    assert_eq!(b.drawer(2), original.drawer(2));
    assert_eq!(b.drawer(4), original.drawer(3));
    let joints = &b.stack.as_ref().unwrap().stops;
    assert_eq!(joints[0], Stop::Bottom { mm: 160 });
    assert_eq!(joints[2], original.stack.as_ref().unwrap().stops[1]);
    assert_eq!(
        focus(&p).piece.board_list()?.len(),
        before.board_list()?.len() + 5
    );
    assert!(t.valid(&p).is_err());
    assert!(matches!(
        p.cabinet_task_at("Entferne diese Schublade", false, Some(pick)),
        Some(Task::Done(Err(_)))
    ));
    p.undo_cabinet(false)?;
    assert_eq!(focus(&p).piece, before);
    send(&mut p, "Die zweite Schublade darunter einfügen")?;
    assert_eq!(focus(&p).bay().drawer(2), Drawer::default());
    assert_eq!(focus(&p).bay().drawer(3), original.drawer(2));
    send(&mut p, "Elimina il secondo cassetto")?;
    assert_eq!(focus(&p).piece, before);
    send(&mut p, "Il terzo ripiano inserisci sotto")?;
    let b = focus(&p).bay();
    assert_eq!(b.counts(), (5, 3));
    assert_eq!(b.stops[1], Stop::Top { top_mm: 800 });
    assert_eq!(b.stops[3], original.stops[2]);
    assert_eq!((b.setback(3), b.setback(4)), (0, 40));
    send(&mut p, "Entferne den dritten Regalboden")?;
    assert_eq!(focus(&p).piece, before);
    send(&mut p, "Copia il terzo ripiano sopra")?;
    assert_eq!(focus(&p).bay().setback(4), 40);
    let path = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&path, &p.doc, &p.book, None)?;
    let loaded = crate::modellkern::load(&path);
    std::fs::remove_file(path).unwrap();
    assert_eq!(loaded?.1.volumes.furniture, p.book.volumes.furniture);
    Ok(())
}
#[test]
fn schrank_reihen_grenzen() {
    use reihen::{Action::*, Edit, Space};
    let dims = Space {
        t: 20.,
        low: 40.,
        high: 1040.,
        shelf: 20.,
    };
    for mut b in [Bay::new(Front::Drawers, 12), Bay::new(Front::Left, 12)] {
        let drawer = b.front == Front::Drawers;
        let orig = b.clone();
        assert!(Edit::new((drawer, 1), Oben)
            .apply(&mut b, dims, false)
            .is_err());
        assert_eq!(b, orig);
        Edit::new((drawer, 12), Entfernen)
            .apply(&mut b, dims, false)
            .unwrap();
        assert_eq!(b.rows(), 11);
    }
    let mut b = Bay::new(Front::Drawers, 3);
    b.stops = vec![Stop::Bottom { mm: 50 }, Stop::Top { top_mm: 200 }];
    let orig = b.clone();
    for (n, action) in [
        (0, Oben),
        (4, Unten),
        (1, Oben),
        (1, Entfernen),
        (2, Entfernen),
        (3, Entfernen),
    ] {
        assert!(Edit::new((true, n), action)
            .apply(&mut b, dims, false)
            .is_err());
        assert_eq!(b, orig);
    }
    let mut b = Bay::new(Front::Left, 1);
    b.stops = vec![Stop::Bottom { mm: 90 }];
    let thick = Space { shelf: 50., ..dims };
    assert!(Edit::new((false, 1), Unten)
        .apply(&mut b, thick, false)
        .is_err());
    Edit::new((false, 1), Unten)
        .apply(&mut b, dims, false)
        .unwrap();
    assert_eq!(b.stops, vec![Stop::Ratio(45), Stop::Bottom { mm: 90 }]);
}
#[test]
fn schrank_einzel_vererbung_datei_undo() -> R<()> {
    let mut p = house()?;
    let original = focus(&p).piece.clone();
    let mut before = focus(&p).bay().clone();
    assert!(matches!(before.stops[1], Stop::Top { top_mm: 800 }));
    let msg = send(
        &mut p,
        "Die zweite Schublade Griff Knopf und Auszugsweg 45 Prozent",
    )?;
    assert!(msg.contains("Schublade 2 Auszug 45 % Knopf"));
    let step = focus(&p).piece.clone();
    let mut expected = before.clone();
    expected.set_drawer(
        2,
        Drawer {
            style: Some(Grip::Knopf),
            pull: Some(45),
            ..Default::default()
        },
    );
    assert_eq!(focus(&p).bay(), &expected);
    send(
        &mut p,
        "Il secondo cassetto posizione maniglia 25 % da sinistra e maniglia 55 %",
    )?;
    send(&mut p, "Den dritten Regalboden Rücksprung 4 cm")?;
    let now = focus(&p).piece.clone();
    let b = focus(&p).bay();
    assert_eq!(b.setback(3), 40);
    assert_eq!(b.drawer(2).height(b), 55);
    assert_eq!(b.drawer(2).x(b), Some(25));
    assert_eq!(b.stops, before.stops);
    assert_eq!(b.stack, before.stack);
    assert_eq!(b.front, before.front);
    let mut diffs = vec![];
    for (old, new) in original.solids(None).iter().zip(now.solids(None)) {
        if old.bounds != new.bounds {
            diffs.push(new.row);
            if new.row == Some((1, false, 3)) {
                assert!((old.bounds[4] - new.bounds[4] - 40.).abs() < 1e-8);
            }
        }
    }
    assert_eq!(diffs, vec![Some((1, true, 2)), Some((1, false, 3))]);
    let travel: Vec<_> = now
        .solids(None)
        .into_iter()
        .filter_map(|s| match s.motion {
            Some((1, Motion::Slide(v))) => Some(v.round() as u16),
            _ => None,
        })
        .collect();
    assert_eq!(travel, [403, 403, 279, 279, 403, 403]);
    let file = std::env::temp_dir().join(format!("{}.kplan", crate::baukoerper::uid()));
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let loaded = crate::modellkern::load(&file);
    std::fs::remove_file(file).unwrap();
    assert_eq!(loaded?.1.volumes.furniture, p.book.volumes.furniture);
    send(
        &mut p,
        "In dieser Spalte Griff senkrecht und Auszugsweg 50 Prozent und oben und vier Schubladen",
    )?;
    let b = focus(&p).bay();
    assert_eq!(b.drawer(2).travel(b), 45);
    assert_eq!(b.drawer(2).style(b), Some(Grip::Knopf));
    assert_eq!(b.drawer(4).travel(b), 50);
    assert_eq!(b.drawer(4).style(b), Some(Grip::Senkrecht));
    assert!(b.stack.as_ref().unwrap().above);
    assert_eq!(b.stack.as_ref().unwrap().stops[0], Stop::Bottom { mm: 160 });
    p.undo_cabinet(false)?;
    assert_eq!(focus(&p).piece, now);
    send(&mut p, "Schublade 2 wie Spalte")?;
    send(&mut p, "Ripiano 3 arretramento 0 mm")?;
    assert_eq!(focus(&p).piece, original);
    for _ in 0..4 {
        p.undo_cabinet(false)?;
    }
    assert_eq!(focus(&p).piece, step);
    p.undo_cabinet(true)?;
    assert_eq!(focus(&p).piece, original);
    before.set_drawer(
        3,
        Drawer {
            pull: Some(64),
            ..Default::default()
        },
    );
    assert_eq!(before.min_rows(true), 3);
    Ok(())
}

#[test]
fn schrank_einzel_keine_verwechslung() -> R<()> {
    let mut p = house()?;
    send(&mut p, "Schublade drei Griff waagrecht")?;
    send(&mut p, "Fachboden vier Rücksprung 50 mm")?;
    let before = focus(&p).piece.clone();
    let undo = p.cabinet_step();
    for cmd in [
        "Schublade 2 keine Änderung",
        "Schublade 3 Auszugsweg 95 Prozent",
        "Schublade 3 Anschlag links",
        "Schublade 0 Griff senkrecht",
        "Schublade 4 Griff Knopf",
        "Schublade 3 Griff Knopf und Schublade 2 Griff waagrecht",
        "Schublade 2 Griffposition 60 % von links?",
        "Regalboden 5 Rücksprung 20 mm",
        "Regalboden 1 Rücksprung 999 mm",
        "2 Schubladen",
        "3 Regalböden",
    ] {
        let prompt = format!("Schrank im EG Schlafen eins Spalte zwei {cmd}");
        assert!(send(&mut p, &prompt).is_err(), "{prompt}");
        assert!(p.book.volumes.furniture.contains(&before));
        assert_eq!(p.cabinet_step(), undo);
    }
    let Some(Task::Agent(t)) = p.cabinet_task(
        "Schrank im EG Schlafen eins Spalte zwei Schublade zwei Griff senkrecht",
        true,
    ) else {
        panic!()
    };
    assert!(!t.payload().contains("schlafen"));
    for response in [
        r#"{"griffform":"senkrecht"}"#,
        r#"{"schublade_nr":1,"griffform":"senkrecht"}"#,
        r#"{"schublade_nr":2,"griffform":"senkrecht","front":"rechts"}"#,
    ] {
        assert!(t.apply(&mut p, Change::decode(response)?).is_err());
    }
    assert_eq!(p.cabinet_step(), undo);
    let change = Change::decode(r#"{"schublade_nr":2,"griffform":"senkrecht"}"#)?;
    t.apply(&mut p, change)?;
    assert!(t.valid(&p).is_err());
    Ok(())
}
#[test]
fn schrank_einzel_mesh_und_sprachzeiger() -> R<()> {
    let mut p = house()?;
    let f = focus(&p).piece.clone();
    let mut first = 0;
    for part in f.solids(None) {
        let mut count = 0;
        part.triangles(|_, _| count += 1);
        assert_eq!(count, part.face_count());
        if let Some((1, drawer, n)) = part.row {
            let pick = Pick::mesh(&f, f.centre, first, first + count - 1);
            let line = if drawer {
                "Diese Schublade Griff Knopf"
            } else {
                "Questo ripiano arretramento di 3 cm"
            };
            let bad = if drawer {
                "Dieser Regalboden Rücksprung 3 cm"
            } else {
                "Questo cassetto maniglia verticale"
            };
            for target in [
                Pick::surface(&f, f.centre),
                Pick::mesh(&f, f.centre, first, first + count),
            ] {
                assert!(matches!(
                    p.cabinet_task_at(line, true, Some(target)),
                    Some(Task::Done(Err(_)))
                ));
            }
            assert!(matches!(
                p.cabinet_task_at(bad, true, Some(pick.clone())),
                Some(Task::Done(Err(_)))
            ));
            let Some(Task::Done(out)) = p.cabinet_task_at(line, false, Some(pick)) else {
                panic!()
            };
            out?;
            let b = focus(&p).bay();
            if drawer {
                assert_eq!(b.drawer(n).style, Some(Grip::Knopf));
            } else {
                assert_eq!(b.setback(n), 30);
            }
            p.undo_cabinet(false)?;
            assert_eq!(focus(&p).piece, f);
        }
        first += count;
    }
    assert_eq!(f.asset_mesh(0., None).len(), first);
    Ok(())
}
