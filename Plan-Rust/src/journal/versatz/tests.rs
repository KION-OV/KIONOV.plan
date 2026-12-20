use super::*;
fn house() -> Plan {
    let mut p = Plan::new(&Context::default());
    let (d, b) = crate::wohnhaus::project().unwrap();
    p.show_residence(d, b);
    p
}
#[test]
fn mausklicks_auftrag_und_transkript_ergeben_identische_aenderungen() {
    let mut p = house();
    let (d, b) = (p.doc.clone(), p.book.clone());
    let mut order = Sheet::open(&p, "").unwrap();
    order.voice = true;
    order.voice_received(Ok(EXAMPLE.into()));
    assert!(!order.voice && order.expanded && order.rows[0].number.is_empty());
    assert!(multiple(&order.text));
    order.read_order();
    assert!(order.error.is_empty(), "{}", order.error);
    let lines = vec![
        Line {
            take: true,
            id: "125".into(),
            number: "125".into(),
        },
        Line {
            take: true,
            id: "57".into(),
            number: "175".into(),
        },
    ];
    assert_eq!(lines, order.rows);
    for input in ["#125 +125 mm; #57 +17,5 cm","Sposta la finestra 125 di 0,125 m verso fine parete e la finestra 57 di 175 millimetri verso fine parete."]{
        assert!(multiple(input));
        assert_eq!(sprache::parse(input,&order.base).unwrap(),lines);
    }
    let a = order.base.run(&order.rows).unwrap();
    assert_eq!(a.step.row_count(), 2);
    assert_eq!(a.step.levels.len(), 2);
    let (target, info) = (a.doc.clone(), a.book.clone());
    assert_eq!(a.apply(&order.base, &mut p, &lines).unwrap(), 2);
    assert_eq!(p.doc, target);
    assert_eq!(p.book, info);
    assert_eq!(p.back.len(), 1);
    p.history(false);
    assert_eq!(p.doc, d);
    assert_eq!(p.book, b);
    p.history(true);
    assert_eq!(p.doc, target);
    assert_eq!(p.book, info);
    p.history(false);
    super::super::probe::windows(&mut p, 0.175).unwrap();
    assert_eq!(p.doc, target);
    assert_eq!(p.book, info);
    assert!(order.base.check(&p).is_err());
}
#[test]
fn nicht_raten_bei_fehlenden_richtungen_einheiten_oder_falschen_arten() {
    let p = house();
    let src = Basis::scan(&p);
    for text in [
        "Fenster 125 um 125 mm",
        "Tür 125 um 125 mm zum Wandanfang",
        "Wand 125 um 125 mm zum Wandende",
        "#125 +125",
        "#125 -125 mm zum Wandende",
        "#125 +125 mm und #125 -125 mm",
        "#125 +125 mm aber nicht wenn es regnet",
        "#125 +0,0001 mm",
        "#125 +0 mm",
        "#125 +2 mm und",
        "#125 +1e4 mm",
        "#122 +1 mm",
        "#9999999 -2 mm",
    ] {
        assert!(sprache::parse(text, &src).is_err(), "{text}")
    }
    let row = sprache::parse(
        "Bitte verschiebe das Fenster #125 um 1,25 cm zum Wandanfang.",
        &src,
    )
    .unwrap();
    assert_eq!(row[0].number, "-12,5");
}
#[test]
fn abwahl_neupruefung_und_veralteter_stand_schuetzen_vor_teilaenderung() {
    let mut p = house();
    let start = p.record();
    let mut s = Sheet::open(&p, EXAMPLE).unwrap();
    let r = s.base.run(&s.rows).unwrap();
    s.rows[1].number = "10000".into();
    assert!(s.base.run(&s.rows).is_err());
    assert!(r.apply(&s.base, &mut p, &s.rows).is_err());
    assert_eq!(p.doc, start.doc);
    assert_eq!(p.book, start.book);
    s.rows[1].take = false;
    let a = s.base.run(&s.rows).unwrap();
    let stale = s.base.run(&s.rows).unwrap();
    assert_eq!(a.step.row_count(), 1);
    assert_eq!(a.step.levels.len(), 1);
    assert_eq!(a.apply(&s.base, &mut p, &s.rows).unwrap(), 1);
    assert_eq!(p.book.plan(&p.doc, 57), start.book.plan(&start.doc, 57));
    p.history(false);
    assert_eq!(p.doc, start.doc);
    assert!(stale.apply(&s.base, &mut p, &s.rows).is_err());
    assert_eq!(p.revision.current(), 0);
    s.rows[0].take = false;
    assert!(s.base.run(&s.rows).is_err());
}
#[test]
fn neue_eingabe_ueberschreibt_keine_handeingaben() {
    let p = house();
    let mut s = Sheet::open(&p, EXAMPLE).unwrap();
    let before = s.rows.clone();
    s.text = "#57 -5 mm".into();
    s.read_order();
    assert_eq!(s.rows, before);
    assert_eq!(s.ask_replace.unwrap().1[0].number, "-5");
}
