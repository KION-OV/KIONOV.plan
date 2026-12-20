use super::*;
#[test]
fn schrank_rueckwand_alle_korpusse() {
    let mut total = 0;
    for spec in ALL.iter().filter(|s| !s.layout.is_empty()) {
        total += 1;
        let mut f = Piece::preset(spec, String::new());
        let size = f.size.map(|v| 1000. * v);
        let a = f.asset.as_mut().unwrap();
        let n = a.bays.len();
        a.set_back(Request::JeSpalte, size).unwrap();
        let list = f.board_list().unwrap();
        let backs = list
            .iter()
            .filter(|r| r.tag.0 == "Rückwand")
            .collect::<Vec<_>>();
        assert_eq!(backs.len(), n);
        let mut x = 0.;
        for (i, b) in backs.iter().enumerate() {
            assert_eq!(b.xyz[0], x);
            x += b.uvt[0];
            if i + 1 < n {
                let t = list
                    .iter()
                    .find(|r| r.tag.0 == "Trennwand links" && r.tag.2 == i + 2)
                    .unwrap();
                assert!((x - t.xyz[0] - t.uvt[2] / 2.).abs() < 1e-7, "{}", spec.key);
            }
        }
        assert!((size[0] - x).abs() < 1e-7);
        werkstatt::Design::from_asset(&f).unwrap();
    }
    assert!(total >= 35);
}
#[test]
fn schrank_rueckwand_anordnung() {
    let spec = ALL.iter().find(|s| s.key == "K01").unwrap();
    let mut f = Piece::preset(spec, String::new());
    let size = [1800., 600., 2250.];
    let a = f.asset.as_mut().unwrap();
    a.boards.case_mm = Some(22);
    a.boards.back_mm = Some(8);
    a.set_back(Request::Garnica, size).unwrap();
    assert_eq!(a.back, Back::After(vec![1]));
    let before = a.clone();
    for invalid in [vec![], vec![0], vec![3], vec![1, 1], vec![2, 1]] {
        assert!(a.set_back(Request::Nach(invalid), size).is_err());
        assert_eq!(&before, a);
    }
    BayLayout::SchrankSpiegeln.apply(a, 1).unwrap();
    assert_eq!(a.back, Back::After(vec![2]));
    BayLayout::SchrankSpiegeln.apply(a, 1).unwrap();
    assert_eq!(&before, a);
    BayLayout::LeerLinks.apply(a, 0).unwrap();
    assert_eq!(a.back, Back::After(vec![2]));
    BayLayout::Entfernen.apply(a, 0).unwrap();
    assert_eq!(&before, a);
    assert!(a.set_back(Request::Garnica, [1800., 600., 3000.]).is_err());
    assert!(a.set_back(Request::Garnica, [4000., 600., 2250.]).is_err());
    assert_eq!(&before, a);
    assert!(a.set_back(Request::Wisa, size).is_err());
    a.boards.back_mm = Some(9);
    a.set_back(Request::Wisa, [1840., 600., 2250.]).unwrap();
    assert_eq!(a.back, Back::After(vec![1]));
    a.set_back(Request::Garnica, [1840., 600., 2250.]).unwrap();
    assert_eq!(a.back, Back::After(vec![1, 2]));
    a.set_back(Request::Garnica, [1200., 600., 2250.]).unwrap();
    assert!(a.back.whole());
    a.set_back(Request::Garnica, [2000., 600., 2250.]).unwrap();
    assert_eq!(a.back, Back::After(vec![1, 2]));
    BayLayout::Entfernen.apply(a, 1).unwrap();
    assert_eq!(a.back, Back::After(vec![1]));
    BayLayout::Entfernen.apply(a, 0).unwrap();
    assert!(a.back.whole());
}
