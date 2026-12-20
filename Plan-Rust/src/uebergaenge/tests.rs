use super::*;
#[test]
fn punktliste_und_kommazahlen() {
    let a = Atlas::example();
    let text = liste::manual(&a).unwrap();
    assert_eq!(a, liste::parse(&text).unwrap());
    assert_eq!(a, liste::parse(&text.replace('.', ",")).unwrap());
    assert_eq!(liste::parse(&text).unwrap().solve(&[]).unwrap().controls, 6);
    for wrong in [
        text.replacen(";Projekt;", ";Quittung;", 1),
        text.replacen(";Passpunkt;", ";Kontrolle;", 1),
        text.replace(";F01;", ";=F01;"),
        text.replace(";m;", ";mm;"),
        text.replacen(";F02;", ";f01;", 1),
    ] {
        assert!(liste::parse(&wrong).is_err());
    }
}
#[test]
fn ungueltige_marke_aendert_entwurf_nicht() {
    let a = Atlas::example();
    let mut edit = a.clone();
    let t = edit.nodes[1].ties[0].clone();
    assert!(edit.put(1, None, t).is_err());
    assert!(edit.drop_station(0).is_err());
    assert_eq!(edit, a);
    let mut bad = a.clone();
    bad.bindings[1] = Binding::Scan {
        hash: "a".repeat(64),
        unit: Unit::Metre,
    };
    assert!(bad.validate().is_err());
}
#[test]
fn relative_bildquelle_zeigt_geaenderte_lage_und_fehlen() {
    let mut a = Atlas::example();
    let mut m = BTreeMap::new();
    for (i, t) in a.nodes[1].ties.iter_mut().enumerate() {
        t.point = Some(i as u32 + 1);
        m.insert(i as u32 + 1, t.at);
    }
    let src = InputSet {
        binding: Binding::Photo {
            id: "1".repeat(64),
            state: "3".repeat(64),
        },
        points: Points::Photo(Arc::new(m)),
        title: "Fotos".into(),
        relative: true,
    };
    a.bindings[1] = src.binding.clone();
    a.validate().unwrap();
    assert_eq!(a.solve(&[]).unwrap().open, vec![1, 2, 3]);
    assert!(a.solve(std::slice::from_ref(&src)).unwrap().complete());
    let previous = a.clone();
    a.nodes[1].ties[0].at[0] += 0.001;
    assert_eq!(
        a.solve(std::slice::from_ref(&src)).unwrap().open,
        vec![1, 2, 3]
    );
    let alt = InputSet {
        binding: Binding::Photo {
            id: "1".repeat(64),
            state: "5".repeat(64),
        },
        ..src
    };
    assert_eq!(previous.solve(&[alt]).unwrap().open, vec![1, 2, 3]);
}
#[test]
fn ohne_uebergang_kein_ausgabeobjekt_und_leere_koordinaten() {
    let mut a = Atlas::example();
    a.drop_station(1).unwrap();
    let output = a
        .files(&Book::default(), None, &Progress::default())
        .unwrap();
    assert!(!output.iter().any(|(n, _)| n.ends_with(".ply")));
    let data = &output
        .iter()
        .find(|(n, _)| n == "Beobachtungen.csv")
        .unwrap()
        .1;
    let text = std::str::from_utf8(data).unwrap();
    assert!(text
        .lines()
        .filter(|l| l.starts_with("Keller;"))
        .all(|s| s.ends_with(";;;")));
}
